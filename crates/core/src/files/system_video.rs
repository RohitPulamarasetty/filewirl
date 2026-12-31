//! H.264, HEVC and AAC through what the computer already has.
//!
//! Filewirl's bundled media engine is the open-formats build: it has no H.264,
//! HEVC or AAC decoder and no H.264 or AAC encoder of its own. Phone video is
//! H.264 or HEVC with AAC sound, so these routes fill the gap without
//! bundling anything patent-encumbered:
//!
//! - **macOS**: AVFoundation, the decoders macOS provides, for opening
//!   (`avf.rs`), and the system converter (`avconvert`, `afconvert`) for the
//!   Convert video presets and AAC output, wired up in `media.rs`.
//! - **Windows**: Media Foundation, the decoders Windows provides (`mf.rs`).
//!   On both, frames and sound are decoded to uncompressed data and handed to
//!   the bundled engine. The bundled engine writes H.264 and AAC through Media
//!   Foundation's own encoders where its build has the wrappers.
//! - **Anywhere**: an FFmpeg the person has installed (`apt install ffmpeg`,
//!   `brew install ffmpeg`, a winget or Chocolatey package). It is found by
//!   asking the system for it, never shipped, and used for a job only when the
//!   bundled engine cannot do that job. It is run as a separate program, the
//!   same way the bundled engine is.
//!
//! When none of these can do what was asked, the tool says exactly what is
//! missing on this computer.
use super::display_name;
use crate::system_frames::Span;
use crate::{Cancellation, Error};
use serde::Serialize;
use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::{Duration, Instant},
};

/// One codec's routes on this computer, for Settings and the capability
/// report. Each route names what does the work.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CodecSupport {
    pub codec: &'static str,
    /// Ways this computer can open the codec, best first. Empty: none.
    pub decode: Vec<String>,
    /// Ways this computer can write the codec. Empty: none.
    pub encode: Vec<String>,
    /// What to know about the routes above, in plain words.
    pub notes: Vec<String>,
}

/// The codec names the engine reports for the first picture and sound tracks
/// of a file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Streams {
    pub video: Option<String>,
    pub audio: Option<String>,
}

/// Reads the first picture and sound codec from a header summary: lines such
/// as `Stream #0:0: Video: h264 (High) ...` and `Stream #0:1: Audio: aac ...`.
/// Cover art stored as a picture stream is not the video.
pub(crate) fn streams(header: &str) -> Streams {
    let mut found = Streams::default();
    for line in header.lines().map(str::trim_start) {
        if !line.starts_with("Stream #") {
            continue;
        }
        let codec_after = |marker: &str| {
            line.split_once(marker)
                .and_then(|(_, rest)| rest.split([' ', ',', '(']).next())
                .map(str::to_string)
                .filter(|c| !c.is_empty())
        };
        if line.contains("Video: ") && !line.contains("(attached pic)") {
            if found.video.is_none() {
                found.video = codec_after("Video: ");
            }
        } else if line.contains("Audio: ") && found.audio.is_none() {
            found.audio = codec_after("Audio: ");
        }
    }
    found
}

/// The first picture's size in a header summary, as the file stores it:
/// `Video: hevc (Main) (hvc1 / 0x31637668), yuv420p(tv), 1920x1080 [SAR 1:1 …`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn picture_size(header: &str) -> Option<(u32, u32)> {
    let line = header
        .lines()
        .find(|l| l.contains("Video: ") && !l.contains("(attached pic)"))?;
    line.split([' ', ',']).find_map(|word| {
        let (w, h) = word.split_once('x')?;
        // `0x31637668` is the codec's tag, not a size.
        let (w, h) = (w.parse().ok()?, h.parse().ok()?);
        (w > 0 && h > 0).then_some((w, h))
    })
}

/// The turn a file's display matrix asks for, in degrees counter-clockwise, as
/// FFmpeg reports it (`displaymatrix: rotation of -90.00 degrees` in older
/// versions, `Display Matrix: rotation of -90.00 degrees` in newer ones).
pub(crate) fn display_degrees(header: &str) -> Option<f64> {
    header.lines().find_map(|line| {
        let line = line.trim_start().to_ascii_lowercase();
        let rest = line
            .strip_prefix("displaymatrix: rotation of ")
            .or_else(|| line.strip_prefix("display matrix: rotation of "))?;
        rest.split(' ').next()?.parse().ok()
    })
}

/// A filter that turns a picture upright when the file stores it sideways
/// with a display matrix, as phones do. `-90` is a quarter turn clockwise.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn upright_filter(header: &str) -> Option<&'static str> {
    let turn = (display_degrees(header)?.round() as i64).rem_euclid(360);
    match turn {
        270 => Some("transpose=1"),
        90 => Some("transpose=2"),
        180 => Some("hflip,vflip"),
        _ => None,
    }
}

/// Whether the file is stored sideways: width and height swap when shown.
pub(crate) fn stored_sideways(header: &str) -> bool {
    display_degrees(header).is_some_and(|d| (d.round() as i64).rem_euclid(180) == 90)
}

// FFmpeg that the person installed ---------------------------------------------

/// An FFmpeg found on this computer, with the codecs it was built with.
#[derive(Debug)]
pub(crate) struct SystemFfmpeg {
    pub path: PathBuf,
    decoders: HashSet<String>,
    encoders: HashSet<String>,
}

/// Encoders to prefer, best first. x264 comes before Windows' encoder, which
/// can't hold a low bitrate: 300 kbps asked at 720p came out at 900 to 4,900
/// in the rate modes measured. Hardware encoders that need a device (VAAPI,
/// NVENC) are left out: they fail on computers without that hardware.
const H264_ENCODERS: [&str; 4] = ["h264_videotoolbox", "libx264", "h264_mf", "libopenh264"];
const AAC_ENCODERS: [&str; 3] = ["aac", "aac_at", "aac_mf"];

pub(crate) fn pick_h264(encoders: &[String]) -> Option<&'static str> {
    H264_ENCODERS
        .into_iter()
        .find(|name| encoders.iter().any(|e| e == name))
}

/// The HEVC encoder to use. Windows' is listed by any FFmpeg with the wrapper,
/// so it counts only when Windows really has one.
pub(crate) fn pick_hevc(encoders: &[String]) -> Option<&'static str> {
    ["hevc_videotoolbox", "libx265", "hevc_mf"]
        .into_iter()
        .find(|name| {
            encoders.iter().any(|e| e == name)
                && (*name != "hevc_mf" || media_foundation_hevc().is_some())
        })
}

pub(crate) fn pick_prores(encoders: &[String]) -> Option<&'static str> {
    ["prores_ks", "prores_aw"]
        .into_iter()
        .find(|name| encoders.iter().any(|e| e == name))
}

pub(crate) fn pick_aac(encoders: &[String]) -> Option<&'static str> {
    AAC_ENCODERS
        .into_iter()
        .find(|name| encoders.iter().any(|e| e == name))
}

/// The bitrate Windows' AAC encoder is given for the one asked: the nearest at
/// which it makes plain AAC, which everything can read.
pub(crate) fn windows_aac_kbps(asked: u32, (channels, rate): (u16, u32)) -> u32 {
    nearest_aac(asked, &windows_aac_offered(channels, rate))
}

/// The channels and sample rate Windows' AAC encoder is given for a recording
/// with these: its own where the encoder takes them, or else the nearest. The
/// encoder takes one or two channels here, at 44.1 or 48 kHz.
pub(crate) fn windows_aac_form(channels: u16, rate: u32) -> (u16, u32) {
    let rate = if rate.is_multiple_of(11_025) {
        44_100
    } else {
        48_000
    };
    (channels.clamp(1, 2), rate)
}

/// The bitrates Windows' AAC encoder has for one of those forms. Every version
/// has the four used when it doesn't say.
#[cfg_attr(not(windows), allow(unused_variables))]
fn windows_aac_offered(channels: u16, rate: u32) -> Vec<u32> {
    #[cfg(windows)]
    {
        static OFFERED: OnceLock<[Vec<u32>; 4]> = OnceLock::new();
        let offered = OFFERED.get_or_init(|| {
            WINDOWS_AAC_FORMS.map(|(c, r)| crate::mf::aac_bitrates(u32::from(c), r))
        });
        let form = WINDOWS_AAC_FORMS
            .iter()
            .position(|f| *f == (channels, rate));
        if let Some(list) = form.map(|i| &offered[i]).filter(|l| !l.is_empty()) {
            return list.clone();
        }
    }
    vec![96, 128, 160, 192]
}

#[cfg(windows)]
const WINDOWS_AAC_FORMS: [(u16, u32); 4] = [(1, 44_100), (1, 48_000), (2, 44_100), (2, 48_000)];

/// The bitrates Windows' AAC encoder has in mono and in stereo, at either rate.
pub(crate) fn windows_aac_lists() -> [Vec<u32>; 2] {
    [1, 2].map(|channels| {
        let at_48 = windows_aac_offered(channels, 48_000);
        let mut both = windows_aac_offered(channels, 44_100);
        both.retain(|kbps| at_48.contains(kbps));
        both
    })
}

/// The nearest offered bitrate, the higher of two equally near.
fn nearest_aac(asked: u32, offered: &[u32]) -> u32 {
    offered
        .iter()
        .copied()
        .min_by_key(|kbps| (kbps.abs_diff(asked), std::cmp::Reverse(*kbps)))
        .unwrap_or(asked)
}

impl SystemFfmpeg {
    pub(crate) fn can_decode(&self, codec: &str) -> bool {
        self.decoders.contains(codec)
    }

    /// Whether it can read `input`'s picture and, when it is kept, its sound.
    pub(crate) fn opens(&self, input: &Path, sound: bool) -> bool {
        let found = streams(&super::video::header(input).unwrap_or_default());
        found.video.is_some_and(|c| self.can_decode(&c))
            && (!sound || found.audio.is_none_or(|c| self.can_decode(&c)))
    }

    pub(crate) fn encoders(&self) -> Vec<String> {
        self.encoders.iter().cloned().collect()
    }

    /// Whether this FFmpeg can write `to`, and so be used instead of the bundled
    /// engine for a job that ends in it.
    pub(crate) fn writes(&self, to: &str) -> bool {
        let has = |name: &str| self.encoders.contains(name);
        let encoders = self.encoders();
        let mpeg = pick_h264(&encoders).is_some() || has("mpeg4");
        match to {
            "webm" => has("libvpx-vp9"),
            "mkv" => mpeg || has("libvpx-vp9"),
            "gif" => has("gif"),
            "jpg" => has("mjpeg"),
            "png" => has("png"),
            "mp4" | "mov" | "m4v" => mpeg && pick_aac(&encoders).is_some(),
            _ => false,
        }
    }

    /// A command that sees nothing of the caller's environment.
    pub(crate) fn command(&self) -> Command {
        clean_command(&self.path)
    }
}

/// A program started with an empty environment, keeping only what Windows
/// needs to find its own libraries.
pub(crate) fn clean_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.env_clear();
    #[cfg(windows)]
    for name in ["SystemRoot", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// Every codec name a program lists under `-decoders` or `-encoders`.
pub(crate) fn list_codecs(program: &Path, flag: &str) -> Vec<String> {
    let Ok(mut child) = clean_command(program)
        .args(["-hide_banner", flag])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let Some(mut out) = child.stdout.take() else {
        return Vec::new();
    };
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut out).take(4 * 1024 * 1024).read_to_end(&mut text);
        text
    });
    // A program that never answers must not hold the app up.
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < Duration::from_secs(15) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let text = reader.join().unwrap_or_default();
    names_after_rule(&String::from_utf8_lossy(&text))
}

/// The second word of each line after the `------` rule.
pub(crate) fn names_after_rule(text: &str) -> Vec<String> {
    text.split("------")
        .nth(1)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(str::to_string)
        .collect()
}

fn candidates() -> Vec<PathBuf> {
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    // Apps started from a desktop launcher don't get the shell's PATH.
    for fixed in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
        "/snap/bin",
        "/var/lib/flatpak/exports/bin",
    ] {
        dirs.push(fixed.into());
    }
    if cfg!(windows) {
        for (variable, rest) in [
            ("LOCALAPPDATA", r"Microsoft\WinGet\Links"),
            ("ProgramData", r"chocolatey\bin"),
            ("USERPROFILE", r"scoop\shims"),
        ] {
            if let Some(base) = std::env::var_os(variable) {
                dirs.push(PathBuf::from(base).join(rest));
            }
        }
    }
    let mut seen = HashSet::new();
    dirs.into_iter()
        // A relative directory would make the result depend on where the
        // program was started from.
        .filter(|d| d.is_absolute() && seen.insert(d.clone()))
        .map(|d| d.join(name))
        .filter(|p| p.is_file())
        .collect()
}

/// The FFmpeg installed on this computer, if there is one that lists codecs.
/// Looked up once per process.
pub(crate) fn system_ffmpeg() -> Option<&'static SystemFfmpeg> {
    static FOUND: OnceLock<Option<SystemFfmpeg>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            // Tests and debug builds can name a program, or turn the route off.
            #[cfg(debug_assertions)]
            let chosen = match std::env::var_os("FILEWIRL_SYSTEM_FFMPEG") {
                Some(value) if value == "off" => return None,
                Some(value) => Some(vec![PathBuf::from(value)]),
                None => None,
            };
            #[cfg(not(debug_assertions))]
            let chosen: Option<Vec<PathBuf>> = None;
            chosen
                .unwrap_or_else(candidates)
                .into_iter()
                .find_map(|path| {
                    let decoders: HashSet<String> =
                        list_codecs(&path, "-decoders").into_iter().collect();
                    let encoders: HashSet<String> =
                        list_codecs(&path, "-encoders").into_iter().collect();
                    // A program that is not an FFmpeg lists neither.
                    (!decoders.is_empty() && !encoders.is_empty()).then_some(SystemFfmpeg {
                        path,
                        decoders,
                        encoders,
                    })
                })
        })
        .as_ref()
}

// The system's own decoders ------------------------------------------------------

/// Whether macOS or Windows has a decoder for the codec that Filewirl can use.
/// A decoder may still refuse a particular file.
pub(crate) fn system_decodes(codec: &str) -> bool {
    #[cfg(windows)]
    {
        use crate::mf::{Kind, can_decode};
        static CACHE: OnceLock<[bool; 3]> = OnceLock::new();
        if cfg!(debug_assertions)
            && std::env::var_os("FILEWIRL_MEDIA_FOUNDATION").is_some_and(|v| v == "off")
        {
            return false;
        }
        let known = CACHE.get_or_init(|| {
            [
                can_decode(Kind::H264),
                can_decode(Kind::Hevc),
                can_decode(Kind::Aac),
            ]
        });
        match codec {
            "h264" => known[0],
            "hevc" => known[1],
            "aac" => known[2],
            _ => false,
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Every supported macOS has these.
        matches!(codec, "h264" | "hevc" | "aac" | "prores" | "mpeg4")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = codec;
        false
    }
}

/// How Windows encodes HEVC on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum WindowsHevc {
    /// Microsoft's own encoder.
    Software,
    /// The graphics chip's encoder.
    Hardware,
}

/// The HEVC encoder Windows really has. Windows can list an encoder that then
/// refuses every frame, so each kind counts only after it has encoded a few.
/// Done once per run of the program, and only when HEVC is asked about.
pub(crate) fn media_foundation_hevc() -> Option<WindowsHevc> {
    #[cfg(windows)]
    {
        static CACHE: OnceLock<Option<WindowsHevc>> = OnceLock::new();
        if cfg!(debug_assertions)
            && std::env::var_os("FILEWIRL_MEDIA_FOUNDATION").is_some_and(|v| v == "off")
        {
            return None;
        }
        *CACHE.get_or_init(|| {
            let program =
                super::media_engine().or_else(|| system_ffmpeg().map(|f| f.path.clone()))?;
            [WindowsHevc::Software, WindowsHevc::Hardware]
                .into_iter()
                .find(|kind| {
                    let hardware = *kind == WindowsHevc::Hardware;
                    crate::mf::lists_hevc_encoder(hardware) && encodes_hevc(&program, hardware)
                })
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether `program` can encode five plain frames with Windows' HEVC encoder.
#[cfg(windows)]
fn encodes_hevc(program: &Path, hardware: bool) -> bool {
    use std::io::Write;
    use std::time::{Duration, Instant};
    let mut command = clean_command(program);
    command
        .args(["-hide_banner", "-nostdin", "-loglevel", "error"])
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", "640x360"])
        .args(["-r", "30", "-i", "pipe:0", "-c:v", "hevc_mf"]);
    if hardware {
        command.args(["-hw_encoding", "1"]);
    }
    let Ok(mut child) = command
        .args(["-b:v", "1000k", "-f", "null", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    // Mid-grey 4:2:0 frames. A refusal closes the pipe, which ends the write.
    if let Some(mut input) = child.stdin.take() {
        std::thread::spawn(move || {
            let _ = input.write_all(&vec![128u8; 640 * 360 * 3 / 2 * 5]);
        });
    }
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(windows)]
const SYSTEM: &str = "Windows";
#[cfg(target_os = "macos")]
const SYSTEM: &str = "macOS";

/// Decodes a file with the system's own decoders into a Matroska file of
/// high-quality JPEG pictures and 16-bit sound that the bundled engine can read.
/// The copy is temporary: it is deleted when the returned path is dropped.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn bridge_with_system_decoder(
    engine: &Path,
    input: &Path,
    header: &str,
    span: Span,
    cancel: &Cancellation,
) -> Result<tempfile::TempPath, Error> {
    #[cfg(windows)]
    let made = bridge_once(engine, input, header, span, cancel);
    #[cfg(target_os = "macos")]
    let made = again_if_let_go(cancel, || bridge_once(engine, input, header, span, cancel));
    #[cfg(target_os = "macos")]
    if let Err(Error::CodecUnavailable(why)) = &made
        && let Some(why) = beyond_apple(input, header, why)
    {
        return Err(Error::CodecUnavailable(why));
    }
    made
}

/// macOS sometimes lets go of a sound film, and says the same as for a damaged
/// one. In 1,150 conversions it happened 28 times and twice again on the next
/// try, never a third time; it can take seconds. So a few tries, further and
/// further apart, but no long film more than twice.
#[cfg(target_os = "macos")]
fn again_if_let_go<T>(
    cancel: &Cancellation,
    mut run: impl FnMut() -> Result<T, Error>,
) -> Result<T, Error> {
    let began = std::time::Instant::now();
    let mut made = run();
    for (tried, pause) in [0, 250, 500, 1000].into_iter().enumerate() {
        let let_go = matches!(&made, Err(Error::CodecUnavailable(why) | Error::InvalidInput(why)) if why.contains(crate::avf::LET_GO));
        if !let_go || (tried > 0 && began.elapsed() > std::time::Duration::from_secs(30)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(pause));
        cancel.check()?;
        made = run();
    }
    made
}

/// What to say when Apple's MPEG-4 decoder gives up. It reads the simpler kind
/// only, and calls the rest damaged or gives a number (-8969).
#[cfg(target_os = "macos")]
fn beyond_apple(input: &Path, header: &str, why: &str) -> Option<String> {
    let mpeg4 = streams(header).video.as_deref() == Some("mpeg4");
    (mpeg4 && (why.contains(crate::avf::LET_GO) || why.contains("-8969"))).then(|| {
        format!(
            "{} couldn't be opened: macOS reads only the simpler kind of MPEG-4 video, and many DivX and Xvid films use another. Installing FFmpeg (for example `brew install ffmpeg`) adds a decoder for them.",
            display_name(input)
        )
    })
}

#[cfg(any(windows, target_os = "macos"))]
fn bridge_once(
    engine: &Path,
    input: &Path,
    header: &str,
    span: Span,
    cancel: &Cancellation,
) -> Result<tempfile::TempPath, Error> {
    #[cfg(target_os = "macos")]
    use crate::avf::{VideoReader, decode_audio};
    #[cfg(windows)]
    use crate::mf::{VideoReader, decode_audio};
    use crate::system_frames::Stop;
    use std::io::{BufWriter, Write};

    let unavailable = |why: String| {
        Error::CodecUnavailable(format!(
            "{} couldn't be opened with {SYSTEM}'s own decoders: {}. Installing FFmpeg (for example `{}`) adds another way.",
            display_name(input),
            why.trim_end_matches('.'),
            if cfg!(windows) {
                "winget install ffmpeg"
            } else {
                "brew install ffmpeg"
            }
        ))
    };
    let go_on = || cancel.check().is_ok();
    // Sound the engine reads itself (Opus, MP3 and so on) comes from the file.
    let own_decoders = super::media::engine_decoders(engine);
    let Streams {
        video: picture,
        audio: sound,
    } = streams(header);
    let own_sound = !span.single
        && sound
            .as_ref()
            .is_some_and(|codec| own_decoders.contains(codec));
    let own_picture = picture.is_some_and(|codec| own_decoders.contains(&codec));
    #[cfg(target_os = "macos")]
    let holder = apple_container(
        engine,
        input,
        header,
        !own_picture,
        sound.is_some() && !own_sound && !span.single,
        cancel,
    )?;
    #[cfg(target_os = "macos")]
    let source: &Path = holder.as_ref().map_or(input, |h| h.path.as_path());
    #[cfg(windows)]
    let source = input;
    // Other sound first, into a raw file, so the picture can be streamed after it.
    let mut audio: Option<(tempfile::TempPath, u32, u32)> = None;
    if sound.is_some() && !own_sound && !span.single {
        let raw = tempfile::Builder::new()
            .prefix(&crate::scratch::temporary_prefix("sound"))
            .suffix(".raw")
            .tempfile()?;
        let mut writer = BufWriter::with_capacity(1 << 20, raw.reopen()?);
        let result = decode_audio(source, span, &mut writer, &mut || go_on());
        let flushed = writer.flush();
        match result {
            Ok(Some((rate, channels))) => {
                flushed?;
                audio = Some((raw.into_temp_path(), rate, channels));
            }
            // Never drop the sound without a word.
            Ok(None) => return Err(unavailable("it can't open the sound".into())),
            Err(Stop::Stopped) if !go_on() => return Err(Error::Cancelled),
            Err(Stop::Stopped) => return Err(Error::Io(std::io::Error::other("write failed"))),
            Err(Stop::Failed(why)) => return Err(unavailable(why)),
        }
    }
    // Only the sound needed the system: keep the picture as it is.
    if own_picture {
        return join_sound(engine, input, audio.as_ref(), cancel);
    }
    #[cfg(target_os = "macos")]
    let opened = VideoReader::open(source, span, &mut || go_on()).map_err(|stop| match stop {
        Stop::Failed(why) => why,
        Stop::Stopped => "stopped".into(),
    });
    #[cfg(windows)]
    let opened = VideoReader::open(source, span);
    cancel.check()?;
    let mut reader = opened.map_err(unavailable)?;
    #[cfg(windows)]
    if let Some(size) = picture_size(header) {
        reader.trim_to(size);
    }
    // Windows' H.264 decoder hands full-range pictures on as they are, in packed
    // rows too, whatever it says about them.
    #[cfg(windows)]
    if super::video_colour::says_full_range(header) {
        reader.full_range = true;
    }
    // JPEG pictures take up to about 0.4 bytes a pixel, and 4K video is long.
    let seconds = if span.single {
        0.1
    } else {
        span.end
            .unwrap_or_else(|| super::video::source(input).0)
            .max(span.from())
            - span.from()
    };
    let need = (seconds * f64::from(reader.rate.0) / f64::from(reader.rate.1)
        * f64::from(reader.width)
        * f64::from(reader.height)
        * 0.4) as u64;
    if let Some(free) = crate::resources::free_space(&std::env::temp_dir())
        && free < need.saturating_add(1 << 30)
    {
        return Err(Error::InvalidInput(format!(
            "{} needs about {} MB of free space for a temporary copy while it is decoded, and only {} MB is free. Free some space, or choose a shorter part of the video.",
            display_name(input),
            need / 1_000_000,
            free / 1_000_000
        )));
    }
    let out = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("video"))
        .suffix(".mkv")
        .tempfile()?
        .into_temp_path();
    let mut command = clean_command(engine);
    command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file,pipe"])
        .args([
            "-f",
            "rawvideo",
            "-pixel_format",
            reader.layout.pixel_format(),
        ])
        .args([
            "-video_size",
            &format!("{}x{}", reader.width, reader.height),
        ])
        .args([
            "-framerate",
            &format!("{}/{}", reader.rate.0, reader.rate.1),
        ])
        .args(["-i", "pipe:0"]);
    if let Some((raw, rate, channels)) = &audio {
        command
            .args(["-protocol_whitelist", "file,pipe"])
            .args([
                "-f",
                "s16le",
                "-ar",
                &rate.to_string(),
                "-ac",
                &channels.to_string(),
            ])
            .arg("-i")
            .arg(file_url(raw));
    } else if own_sound {
        command
            .args(span_args(span))
            .args(["-protocol_whitelist", "file,pipe", "-i"])
            .arg(file_url(input));
    }
    let mut chain = Vec::new();
    if let Some(turn) = upright_filter(header) {
        chain.push(turn.to_string());
    }
    // JPEG pictures are BT.601, so HD and HDR colours are converted on the way in.
    chain.push(format!(
        "scale=in_color_matrix={}:out_color_matrix=bt601:in_range={}",
        reader.matrix,
        if reader.full_range { "pc" } else { "tv" }
    ));
    chain.push(format!("setsar={}/{}", reader.aspect.0, reader.aspect.1));
    command.args(["-map", "0:v:0"]);
    if audio.is_some() || own_sound {
        command.args(["-map", "1:a:0"]);
    }
    // Close to lossless: this copy is only a stepping stone to the real output.
    command
        .args(["-vf", &chain.join(",")])
        .args(["-c:v", "mjpeg", "-q:v", "2", "-pix_fmt", "yuvj422p"])
        .args(["-c:a", "pcm_s16le", "-f", "matroska"])
        .arg(file_url(&out))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|_| Error::CodecUnavailable("Filewirl's media engine isn't installed.".into()))?;
    let errors = child
        .stderr
        .take()
        .map(|err| std::thread::spawn(move || super::media::drain_head(err, 8000)));
    let mut sink =
        BufWriter::with_capacity(4 << 20, child.stdin.take().ok_or(Error::InvalidOutput)?);
    let pumped = reader.pump(&mut sink, &mut || go_on());
    // Closing the pipe tells the engine the picture has ended.
    let flushed = sink.flush();
    drop(sink);
    if !go_on() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::Cancelled);
    }
    let status = child.wait()?;
    if crate::ran_out_of_memory(status) {
        return Err(Error::OutOfMemory);
    }
    let text = errors.and_then(|t| t.join().ok()).unwrap_or_default();
    let reason = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .map_or(
            "the engine stopped unexpectedly",
            super::media::plain_reason,
        )
        .to_string();
    match pumped {
        Err(Stop::Failed(why)) => return Err(unavailable(why)),
        Err(Stop::Stopped) => {
            return Err(Error::InvalidInput(format!(
                "{} couldn't be processed. ({reason})",
                display_name(input)
            )));
        }
        Ok(0) => {
            return Err(unavailable(format!(
                "it has no pictures {SYSTEM} can decode"
            )));
        }
        Ok(_) => {}
    }
    // A closed pipe only means the engine stopped reading: say why it did.
    if flushed.is_err() || !status.success() || std::fs::metadata(&out)?.len() == 0 {
        return Err(Error::InvalidInput(format!(
            "{} couldn't be processed. ({reason})",
            display_name(input)
        )));
    }
    Ok(out)
}

/// A Matroska file with the picture of `input`, untouched, and decoded sound.
#[cfg(any(windows, target_os = "macos"))]
fn join_sound(
    engine: &Path,
    input: &Path,
    audio: Option<&(tempfile::TempPath, u32, u32)>,
    cancel: &Cancellation,
) -> Result<tempfile::TempPath, Error> {
    let out = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("video"))
        .suffix(".mkv")
        .tempfile()?
        .into_temp_path();
    let mut command = clean_command(engine);
    command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file", "-i"])
        .arg(file_url(input));
    if let Some((raw, rate, channels)) = audio {
        command
            .args(["-protocol_whitelist", "file", "-f", "s16le"])
            .args(["-ar", &rate.to_string(), "-ac", &channels.to_string()])
            .arg("-i")
            .arg(file_url(raw));
    }
    command.args(["-map", "0:v:0"]);
    if audio.is_some() {
        command.args(["-map", "1:a:0"]);
    }
    command
        .args(["-c", "copy", "-f", "matroska"])
        .arg(file_url(&out));
    if finishes(&mut command, cancel)? {
        Ok(out)
    } else {
        Err(Error::InvalidInput(format!(
            "{} couldn't be processed. It may be damaged.",
            display_name(input)
        )))
    }
}

/// The engine's options for reading only a span of a file.
#[cfg(any(windows, target_os = "macos"))]
fn span_args(span: Span) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(start) = span.start {
        args.extend(["-ss".into(), format!("{start:.3}")]);
    }
    if let Some(end) = span.end {
        args.extend(["-t".into(), format!("{:.3}", end - span.from())]);
    }
    args
}

/// A path the media engine can't mistake for another protocol.
#[cfg(any(windows, target_os = "macos"))]
fn file_url(path: &Path) -> std::ffi::OsString {
    let mut value = std::ffi::OsString::from("file:");
    value.push(path);
    value
}

/// Runs a program quietly, stopping it if the job is cancelled.
#[cfg(any(windows, target_os = "macos"))]
fn finishes(command: &mut Command, cancel: &Cancellation) -> Result<bool, Error> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    loop {
        if cancel.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if let Some(status) = child.try_wait()? {
            if crate::ran_out_of_memory(status) {
                return Err(Error::OutOfMemory);
            }
            return Ok(status.success());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A file AVFoundation can open, made from one it can't.
#[cfg(target_os = "macos")]
pub(crate) struct Holder {
    pub(crate) path: PathBuf,
    _folder: tempfile::TempDir,
}

/// A copy of HEVC labelled `hev1` under the label Apple's converter opens.
/// Nothing is re-encoded. `None` for every other file.
#[cfg(target_os = "macos")]
pub(crate) fn relabelled(input: &Path, cancel: &Cancellation) -> Result<Option<Holder>, Error> {
    let text = super::video::header(input).unwrap_or_default();
    match super::media_engine() {
        Some(engine) if text.contains("(hev1 /") => {
            let sound = streams(&text).audio.is_some();
            apple_container(&engine, input, &text, true, sound, cancel)
        }
        _ => Ok(None),
    }
}

/// AVFoundation goes by the file's extension and opens only QuickTime and MP4.
/// The tracks of an MKV or AVI are copied, undecoded, into a temporary MOV; a
/// misnamed MP4 gets a link with the right ending. `None`: open it as it is.
#[cfg(target_os = "macos")]
fn apple_container(
    engine: &Path,
    input: &Path,
    header: &str,
    picture: bool,
    sound: bool,
    cancel: &Cancellation,
) -> Result<Option<Holder>, Error> {
    let quicktime = header
        .lines()
        .any(|l| l.starts_with("Input #0") && l.contains("mov,mp4"));
    let named = input.extension().is_some_and(|e| {
        ["mp4", "mov", "m4v", "3gp", "3g2", "qt"]
            .iter()
            .any(|known| e.eq_ignore_ascii_case(known))
    });
    // HEVC labelled `hev1` is the same video under a name Apple doesn't open.
    let relabel = picture && header.contains("(hev1 /");
    if quicktime && named && !relabel {
        return Ok(None);
    }
    let folder = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("open"))
        .tempdir()?;
    let path = folder.path().join("video.mov");
    if quicktime && !relabel {
        std::os::unix::fs::symlink(std::path::absolute(input)?, &path)?;
        return Ok(Some(Holder {
            path,
            _folder: folder,
        }));
    }
    let mut command = clean_command(engine);
    command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file", "-i"])
        .arg(file_url(input));
    if picture {
        command.args(["-map", "0:v:0"]);
    }
    if sound {
        command.args(["-map", "0:a:0"]);
    }
    command.args(["-c", "copy"]);
    if streams(header).video.as_deref() == Some("hevc") {
        // The only spelling of HEVC that AVFoundation opens.
        command.args(["-tag:v", "hvc1"]);
    }
    command.args(["-f", "mov"]).arg(file_url(&path));
    // If it can't be copied, let AVFoundation say why it won't open.
    Ok(finishes(&mut command, cancel)?.then_some(Holder {
        path,
        _folder: folder,
    }))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn bridge_with_system_decoder(
    _engine: &Path,
    input: &Path,
    _header: &str,
    _span: Span,
    _cancel: &Cancellation,
) -> Result<tempfile::TempPath, Error> {
    Err(Error::CodecUnavailable(format!(
        "{} can't be opened here.",
        display_name(input)
    )))
}

/// Reads every picture and sound sample of `path` through the system's decoders,
/// to prove a file the system's own encoder wrote can be played back.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn verify_with_system_decoder(path: &Path, cancel: &Cancellation) -> Result<(), Error> {
    #[cfg(target_os = "macos")]
    use crate::avf::{VideoReader, decode_audio};
    #[cfg(windows)]
    use crate::mf::{VideoReader, decode_audio};
    use crate::system_frames::Stop;
    let said = |what: &str, why: String| {
        Error::InvalidInput(format!(
            "The converted file could not be played back by {SYSTEM} ({what}: {why})."
        ))
    };
    let fail = |what: &'static str| {
        move |stop: Stop| match stop {
            Stop::Stopped if cancel.check().is_err() => Error::Cancelled,
            Stop::Stopped => said(what, "stopped".into()),
            Stop::Failed(why) => said(what, why),
        }
    };
    // Media Foundation opens files for reading only, which Windows refuses
    // (error 0x80070020) while the program that wrote the result still holds
    // it open for writing. Check a private copy instead; it is deleted after.
    let copy = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("check"))
        .suffix(
            path.extension()
                .map_or(String::new(), |e| format!(".{}", e.to_string_lossy()))
                .as_str(),
        )
        .tempfile()?
        .into_temp_path();
    std::fs::copy(path, &copy)?;
    let path: &Path = &copy;
    let read = || {
        #[cfg(target_os = "macos")]
        let opened = VideoReader::open(path, Span::default(), &mut || cancel.check().is_ok())
            .map_err(fail("opening the picture"));
        #[cfg(windows)]
        let opened = VideoReader::open(path, Span::default())
            .map_err(|why| said("opening the picture", why));
        let frames = opened?
            .pump(&mut std::io::sink(), &mut || cancel.check().is_ok())
            .map_err(fail("reading the picture"))?;
        if frames == 0 {
            return Err(said("reading the picture", "no pictures".into()));
        }
        if streams(&super::video::header(path).unwrap_or_default())
            .audio
            .is_some()
        {
            let sound = decode_audio(path, Span::default(), &mut std::io::sink(), &mut || {
                cancel.check().is_ok()
            })
            .map_err(fail("reading the sound"))?;
            if sound.is_none() {
                return Err(said("reading the sound", "no sound found".into()));
            }
        }
        Ok(())
    };
    #[cfg(target_os = "macos")]
    return again_if_let_go(cancel, read);
    #[cfg(windows)]
    read()
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn verify_with_system_decoder(
    _path: &Path,
    _cancel: &Cancellation,
) -> Result<(), Error> {
    Err(Error::InvalidOutput)
}

/// Decodes the first sound track of a file that the pure-Rust decoder and the
/// bundled engine could not read, into a WAV file at `out`, using Windows'
/// decoders or an installed FFmpeg. Returns `Ok(false)` when neither exists.
pub(crate) fn decode_sound_to_wav(
    input: &Path,
    out: &Path,
    cancel: &Cancellation,
) -> Result<bool, Error> {
    #[cfg(windows)]
    {
        use crate::{mf::decode_audio, system_frames::Stop};
        use std::io::{BufWriter, Write};
        if system_decodes("aac")
            && let Ok(file) = std::fs::File::create(out)
        {
            let mut writer = BufWriter::new(file);
            // A WAV header needs the length, so write the data first.
            let mut data = tempfile::tempfile()?;
            let result = decode_audio(input, Span::default(), &mut data, &mut || {
                cancel.check().is_ok()
            });
            match result {
                Ok(Some((rate, channels))) => {
                    use std::io::{Seek, SeekFrom};
                    let length = data.seek(SeekFrom::End(0))?;
                    data.seek(SeekFrom::Start(0))?;
                    let length = u32::try_from(length).map_err(|_| Error::TooLarge)?;
                    let block = (channels * 2) as u16;
                    writer.write_all(b"RIFF")?;
                    writer.write_all(&length.saturating_add(36).to_le_bytes())?;
                    writer.write_all(b"WAVEfmt ")?;
                    writer.write_all(&16u32.to_le_bytes())?;
                    writer.write_all(&1u16.to_le_bytes())?;
                    writer.write_all(&(channels as u16).to_le_bytes())?;
                    writer.write_all(&rate.to_le_bytes())?;
                    writer.write_all(&(rate * u32::from(block)).to_le_bytes())?;
                    writer.write_all(&block.to_le_bytes())?;
                    writer.write_all(&16u16.to_le_bytes())?;
                    writer.write_all(b"data")?;
                    writer.write_all(&length.to_le_bytes())?;
                    std::io::copy(&mut data, &mut writer)?;
                    writer.flush()?;
                    return Ok(true);
                }
                Err(Stop::Stopped) if cancel.check().is_err() => return Err(Error::Cancelled),
                _ => {}
            }
        }
    }
    let Some(ffmpeg) = system_ffmpeg() else {
        return Ok(false);
    };
    let mut local = std::ffi::OsString::from("file:");
    local.push(input);
    let mut target = std::ffi::OsString::from("file:");
    target.push(out);
    let mut child = ffmpeg
        .command()
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file", "-i"])
        .arg(local)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-sn",
            "-dn",
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
        ])
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    loop {
        if cancel.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if let Some(status) = child.try_wait()? {
            if crate::ran_out_of_memory(status) {
                return Err(Error::OutOfMemory);
            }
            return Ok(status.success());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// Reporting --------------------------------------------------------------------

/// What this computer can do with H.264, HEVC and AAC, route by route. `engine`
/// is the bundled media engine, if the caller knows where it is.
pub fn media_codecs(engine: Option<&Path>) -> Vec<CodecSupport> {
    let own_decoders = engine
        .map(|e| list_codecs(e, "-decoders"))
        .unwrap_or_default();
    let own_encoders = engine
        .map(|e| list_codecs(e, "-encoders"))
        .unwrap_or_default();
    let ffmpeg = system_ffmpeg();
    let ffmpeg_label =
        |f: &SystemFfmpeg| format!("FFmpeg installed on this computer ({})", f.path.display());
    let mut report = Vec::new();
    for (codec, id) in [("H.264", "h264"), ("HEVC (H.265)", "hevc"), ("AAC", "aac")] {
        let mut decode = Vec::new();
        let mut encode = Vec::new();
        let mut notes = Vec::new();
        if own_decoders.iter().any(|d| d == id) {
            decode.push("Filewirl's media engine (internal build)".to_string());
        }
        if id == "aac" {
            decode.push(
                "Filewirl (built-in AAC-LC decoder, for sound files and the sound in videos)"
                    .to_string(),
            );
        }
        if cfg!(target_os = "macos") && super::system_media_available() {
            match id {
                "aac" => {
                    decode.push("macOS (afconvert)".into());
                    if super::media::system_audio_encoder_available("aac") {
                        encode.push("macOS (afconvert)".into());
                    }
                }
                _ => {
                    decode.push("macOS (AVFoundation)".into());
                    encode.push(if id == "h264" {
                        "macOS (VideoToolbox)".to_string()
                    } else {
                        "macOS (VideoToolbox), in Convert video only, as an HEVC preset".to_string()
                    });
                }
            }
        }
        if cfg!(windows) {
            if system_decodes(id) {
                decode.push("Windows Media Foundation".into());
            } else if id == "hevc" {
                notes.push("Windows needs Microsoft's HEVC Video Extensions to open HEVC.".into());
            }
        }
        let encoder_names = |names: &[String]| match id {
            "h264" => pick_h264(names).is_some(),
            "aac" => pick_aac(names).is_some(),
            _ => pick_hevc(names).is_some(),
        };
        if encoder_names(&own_encoders) {
            let mut routes = Vec::new();
            if own_encoders
                .iter()
                .any(|e| matches!(e.as_str(), "h264_mf" | "aac_mf" | "hevc_mf"))
            {
                routes.push("Windows Media Foundation, through Filewirl's media engine");
            }
            if own_encoders.iter().any(|e| e == "h264_videotoolbox") {
                routes.push("macOS VideoToolbox, through Filewirl's media engine");
            }
            if own_encoders.iter().any(|e| e == "aac") {
                routes.push("Filewirl's media engine (internal build)");
            }
            encode.extend(routes.into_iter().map(String::from));
        }
        if let Some(f) = ffmpeg {
            let has_encoder = encoder_names(&f.encoders());
            if f.can_decode(id) {
                decode.push(ffmpeg_label(f));
            }
            if has_encoder {
                encode.push(ffmpeg_label(f));
            }
        }
        if decode.is_empty() || encode.is_empty() {
            notes.push(
                match (cfg!(windows), cfg!(target_os = "macos")) {
                    (true, _) => "Installing FFmpeg (for example with winget) adds more routes.",
                    (_, true) => "Installing FFmpeg (for example with Homebrew) adds more routes.",
                    _ => "Installing FFmpeg from your distribution adds more routes.",
                }
                .into(),
            );
        }
        if id == "hevc" {
            notes.push("Convert video saves HEVC as MP4, MOV or M4V.".into());
        }
        decode.dedup();
        report.push(CodecSupport {
            codec,
            decode,
            encode,
            notes,
        });
    }
    report
}

/// A sentence for a person whose file uses a codec this computer cannot open.
pub(crate) fn codec_name(codec: &str) -> &str {
    match codec {
        "h264" => "H.264",
        "hevc" => "HEVC",
        "aac" => "AAC",
        "mpeg4" => "MPEG-4",
        "prores" => "ProRes",
        "av1" => "AV1",
        other => other,
    }
}

pub(crate) fn cannot_open(input: &Path, codec: &str) -> String {
    let name = codec_name(codec);
    let help = if cfg!(windows) {
        if codec == "hevc" {
            "Install Microsoft's \"HEVC Video Extensions\" from the Microsoft Store, or install FFmpeg (for example `winget install ffmpeg`), and Filewirl will use it."
        } else {
            "Windows has no decoder for it that Filewirl can use. Installing FFmpeg (for example `winget install ffmpeg`) adds one."
        }
    } else if cfg!(target_os = "macos") {
        "macOS has no decoder for it that Filewirl can use. Installing FFmpeg (for example `brew install ffmpeg`) adds one."
    } else {
        "Install FFmpeg from your distribution (for example `sudo apt install ffmpeg`) and Filewirl will use it. Fedora's own build leaves this format out; the full one is in RPM Fusion."
    };
    format!(
        "{} uses {name}, which Filewirl's open media engine doesn't include. {help}",
        display_name(input)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_size_is_not_mistaken_for_a_codec_tag() {
        let line = "  Stream #0:0[0x1](und): Video: hevc (hvc1 / 0x31637668), none(tv, bt709), 1920x1080, 12 kb/s, 25 fps";
        assert_eq!(super::picture_size(line), Some((1920, 1080)));
        assert_eq!(super::picture_size("  Stream #0:0: Audio: aac"), None);
    }

    const HEADER: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'file:a.mov':
  Duration: 00:00:02.00, start: 0.000000, bitrate: 900 kb/s
  Stream #0:0[0x1](und): Video: hevc (Main) (hvc1 / 0x31637668), yuv420p(tv), 1920x1080, 800 kb/s, 30 fps (default)
    Side data:
      displaymatrix: rotation of -90.00 degrees
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, stereo, fltp, 96 kb/s (default)
";

    #[cfg(target_os = "macos")]
    #[test]
    fn a_film_let_go_of_is_read_again_and_other_failures_are_not() {
        let go = Cancellation::default();
        let run = |failures: usize, why: &'static str| {
            let mut tries = 0;
            let made = again_if_let_go(&go, || {
                tries += 1;
                if tries > failures {
                    Ok(())
                } else {
                    Err(Error::CodecUnavailable(format!("a.mp4: {why}.")))
                }
            });
            (made.is_ok(), tries)
        };
        assert_eq!(run(0, crate::avf::LET_GO), (true, 1));
        assert_eq!(run(2, crate::avf::LET_GO), (true, 3));
        assert_eq!(run(9, crate::avf::LET_GO), (false, 5));
        assert_eq!(run(9, "it has no pictures"), (false, 1));
        go.cancel();
        let made: Result<(), _> =
            again_if_let_go(&go, || Err(Error::InvalidInput(crate::avf::LET_GO.into())));
        assert!(matches!(made, Err(Error::Cancelled)));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_film_apple_cannot_read_is_not_called_damaged() {
        let film = Path::new("old.avi");
        let xvid = "  Stream #0:0: Video: mpeg4 (Advanced Simple Profile) (XVID / 0x44495658), yuv420p, 640x480, 25 fps";
        for why in [crate::avf::LET_GO, "An unknown error occurred (-8969)"] {
            let said = beyond_apple(film, xvid, why).unwrap();
            assert!(
                said.contains("old.avi") && !said.contains("damaged"),
                "{said}"
            );
            assert_eq!(beyond_apple(film, HEADER, why), None);
        }
        assert_eq!(beyond_apple(film, xvid, "every decoder is busy"), None);
    }

    #[test]
    fn reads_codecs_and_the_turn_from_a_header() {
        let found = streams(HEADER);
        assert_eq!(found.video.as_deref(), Some("hevc"));
        assert_eq!(found.audio.as_deref(), Some("aac"));
        assert_eq!(upright_filter(HEADER), Some("transpose=1"));
        assert_eq!(
            upright_filter("      Display Matrix: rotation of 90.00 degrees"),
            Some("transpose=2")
        );
        assert!(stored_sideways(HEADER));
        assert!(!stored_sideways(
            "      displaymatrix: rotation of 180.00 degrees"
        ));
        assert_eq!(
            upright_filter("      displaymatrix: rotation of 180.00 degrees"),
            Some("hflip,vflip")
        );
        assert_eq!(
            upright_filter("      displaymatrix: rotation of 0.00 degrees"),
            None
        );
        assert_eq!(upright_filter("no matrix here"), None);
    }

    #[test]
    fn cover_art_is_not_the_video_and_tags_are_not_streams() {
        let text = "  Metadata:
    comment : Stream #9:9: Video: fake, 1x1
  Stream #0:0: Audio: mp3, 44100 Hz, stereo
  Stream #0:1: Video: mjpeg (Baseline), yuvj420p, 300x300 (attached pic)
";
        let found = streams(text);
        assert_eq!(found.video, None);
        assert_eq!(found.audio.as_deref(), Some("mp3"));
    }

    #[test]
    fn windows_sound_keeps_its_channels_and_the_nearest_rate() {
        for (asked, given) in [
            ((1, 44_100), (1, 44_100)),
            ((2, 48_000), (2, 48_000)),
            ((1, 22_050), (1, 44_100)),
            ((2, 32_000), (2, 48_000)),
            ((6, 96_000), (2, 48_000)),
        ] {
            assert_eq!(windows_aac_form(asked.0, asked.1), given, "{asked:?}");
        }
        assert!(windows_aac_lists().iter().all(|list| list.contains(&192)));
    }

    #[test]
    fn picks_the_preferred_encoders() {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(pick_h264(&list(&["h264_mf", "libx264"])), Some("libx264"));
        assert_eq!(
            pick_h264(&list(&["libopenh264", "libx264"])),
            Some("libx264")
        );
        assert_eq!(pick_h264(&list(&["mpeg4", "aac"])), None);
        assert_eq!(pick_aac(&list(&["aac_mf", "aac"])), Some("aac"));
        assert_eq!(pick_aac(&list(&["libmp3lame"])), None);
        // Windows Server 2022, then 2025, as measured.
        let older = [96, 128, 160, 192];
        let newer = [96, 128, 160, 192, 256, 320];
        for (asked, on_older, on_newer) in [
            (32, 96, 96),
            (64, 96, 96),
            (96, 96, 96),
            (112, 128, 128),
            (256, 192, 256),
            (320, 192, 320),
        ] {
            assert_eq!(nearest_aac(asked, &older), on_older, "{asked}");
            assert_eq!(nearest_aac(asked, &newer), on_newer, "{asked}");
        }
        assert_eq!(pick_hevc(&list(&["hevc_mf", "libx265"])), Some("libx265"));
        assert_eq!(pick_hevc(&list(&["libx264"])), None);
        #[cfg(not(windows))]
        assert_eq!(pick_hevc(&list(&["hevc_mf"])), None);
        assert_eq!(
            pick_prores(&list(&["prores_aw", "prores_ks"])),
            Some("prores_ks")
        );
    }

    #[test]
    fn lists_codecs_after_the_rule() {
        let text = "Encoders:\n V..... = Video\n ------\n V....D libx264              libx264 H.264\n A....D aac                  AAC\n";
        assert_eq!(names_after_rule(text), ["libx264", "aac"]);
        assert!(names_after_rule("nothing").is_empty());
    }

    #[test]
    fn the_refusal_names_the_codec_and_a_way_forward() {
        let message = cannot_open(Path::new("/tmp/clip.mp4"), "hevc");
        assert!(
            message.contains("clip.mp4") && message.contains("HEVC"),
            "{message}"
        );
        assert!(message.contains("FFmpeg"), "{message}");
    }

    #[test]
    fn the_report_covers_the_three_codecs_without_an_engine() {
        let report = media_codecs(None);
        let names: Vec<_> = report.iter().map(|c| c.codec).collect();
        assert_eq!(names, ["H.264", "HEVC (H.265)", "AAC"]);
        // AAC sound files are always decodable: the decoder is built in.
        assert!(report[2].decode.iter().any(|r| r.contains("built-in")));
    }
}
