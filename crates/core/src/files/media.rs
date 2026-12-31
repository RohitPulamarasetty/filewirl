//! Audio and video.
//!
//! Audio is decoded in pure Rust (symphonia: MP3, AAC, ALAC, FLAC, Vorbis,
//! WAV, AIFF, CAF and the audio of MP4, MOV, MKV and WebM), processed in
//! streaming blocks (trim, channels, a windowed-sinc resampler, gain, peak
//! normalisation and fades) and written as WAV or FLAC everywhere. On macOS
//! the system's own `afconvert` encodes AAC, ALAC, AIFF and CAF, and
//! `avconvert` re-encodes video with Apple's presets. Both run locally,
//! write only to a private staging file, and their output is checked before
//! it is published.
use super::video_colour::Movie;
use super::{Context, FileReport, FileToolCompleted, detect_format, display_name, stem};
use crate::{Cancellation, Error};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use symphonia::core::{
    codecs::{CodecParameters, audio::AudioDecoderOptions},
    errors::Error as SymError,
    formats::{FormatOptions, TrackType, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

mod add_audio;
mod edit;
mod gapless;
mod high_band;
mod loudness;
pub(crate) use add_audio::run as add_audio;
pub(crate) use edit::{Parts, split as audio_split, tags as audio_tags};

pub(crate) const AUDIO_READS: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "aiff", "caf", "mp4", "mov", "m4v", "mkv", "webm",
];
pub(crate) const AUDIO_WRITES: &[&str] = &[
    "wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf",
];
pub(crate) const VIDEO_READS: &[&str] = &["mp4", "mov", "m4v", "3gp"];
pub(crate) const VIDEO_WRITES: &[&str] = &["mp4", "mov", "m4v"];

/// The system encoders are present: macOS with afconvert and avconvert.
pub fn system_media_available() -> bool {
    cfg!(target_os = "macos")
        && Path::new("/usr/bin/afconvert").exists()
        && Path::new("/usr/bin/avconvert").exists()
}

/// Recent macOS installations can include afconvert while omitting its AAC
/// and ALAC encoders. Check the actual encoder before advertising a route.
pub(crate) fn system_audio_encoder_available(to: &str) -> bool {
    use std::sync::OnceLock;
    static AAC: OnceLock<bool> = OnceLock::new();
    static ALAC: OnceLock<bool> = OnceLock::new();
    let probe = || {
        if !system_media_available() {
            return false;
        }
        let Ok(dir) = tempfile::tempdir() else {
            return false;
        };
        let input = dir.path().join("probe.wav");
        let output = dir.path().join("probe.m4a");
        // A tenth of a second of silent PCM, long enough for encoders that
        // reject empty or single-frame recordings.
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&8_856u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&44_100u32.to_le_bytes());
        wav.extend_from_slice(&88_200u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&8_820u32.to_le_bytes());
        wav.resize(wav.len() + 8_820, 0);
        if std::fs::write(&input, wav).is_err() {
            return false;
        }
        Command::new("/usr/bin/afconvert")
            .args(["-f", "m4af", "-d", to])
            .arg(&input)
            .arg(&output)
            .output()
            .is_ok_and(|result| {
                result.status.success()
                    && output.metadata().is_ok_and(|file| file.len() > 0)
                    && open_audio(&output).is_ok()
            })
    };
    match to {
        "aac" => *AAC.get_or_init(probe),
        "alac" => *ALAC.get_or_init(probe),
        _ => system_media_available(),
    }
}

/// Filewirl's own media engine (a minimal LGPL FFmpeg build), shipped beside
/// this program. Nothing on PATH is ever used.
pub fn media_engine() -> Option<PathBuf> {
    // Development builds and tests may point at a locally built engine.
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("FILEWIRL_MEDIA_ENGINE") {
        return Some(PathBuf::from(path)).filter(|p| p.is_file());
    }
    let name = if cfg!(windows) {
        "filewirl-media.exe"
    } else {
        "filewirl-media"
    };
    Some(std::env::current_exe().ok()?.with_file_name(name)).filter(|p| p.is_file())
}

/// A command for the media engine, when it is installed.
pub(crate) fn engine_command() -> Option<Command> {
    media_engine().map(Command::new)
}

/// The encoders an engine was built with. Builds differ, so ask it once.
pub(crate) fn engine_encoders(engine: &Path) -> Vec<String> {
    engine_codecs(engine, "-encoders")
}

/// The decoders an engine was built with.
pub(crate) fn engine_decoders(engine: &Path) -> Vec<String> {
    engine_codecs(engine, "-decoders")
}

fn engine_codecs(engine: &Path, flag: &'static str) -> Vec<String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Asked = Mutex<HashMap<(PathBuf, &'static str), Vec<String>>>;
    static ASKED: OnceLock<Asked> = OnceLock::new();
    let asked = ASKED.get_or_init(Mutex::default);
    if let Some(found) = asked
        .lock()
        .ok()
        .and_then(|a| a.get(&(engine.to_path_buf(), flag)).cloned())
    {
        return found;
    }
    let found = super::system_video::list_codecs(engine, flag);
    if !found.is_empty()
        && let Ok(mut asked) = asked.lock()
    {
        asked.insert((engine.to_path_buf(), flag), found.clone());
    }
    found
}

/// The audio formats this computer can actually write.
pub fn available_audio_outputs() -> Vec<&'static str> {
    audio_outputs_with(media_engine().as_deref())
}

/// As above, for a host that knows where its worker's media engine is.
pub fn audio_outputs_with(engine: Option<&Path>) -> Vec<&'static str> {
    let system = system_media_available();
    let encoders = engine.map(engine_encoders).unwrap_or_default();
    let has = |name: &str| encoders.iter().any(|e| e == name);
    AUDIO_WRITES
        .iter()
        .copied()
        .filter(|to| match *to {
            "wav" | "flac" => true,
            "mp3" => has("libmp3lame"),
            "opus" => has("libopus"),
            "m4a" | "aac" => {
                system_audio_encoder_available("aac")
                    || super::system_video::pick_aac(&encoders).is_some()
                    || super::system_video::system_ffmpeg()
                        .is_some_and(|f| super::system_video::pick_aac(&f.encoders()).is_some())
            }
            "alac" => system_audio_encoder_available("alac") || has("alac"),
            "aiff" => system || has("pcm_s16be"),
            "caf" => system || has("pcm_s16le"),
            _ => false,
        })
        .collect()
}

/// The program that writes `to` where macOS's own tools don't: the bundled
/// engine, or for AAC an FFmpeg the person installed when the engine has no
/// AAC encoder. The second value names the AAC encoder to use.
fn audio_encoder(to: &str) -> Result<(PathBuf, Option<&'static str>), Error> {
    if !matches!(to, "m4a" | "aac") {
        let engine = media_engine().ok_or_else(|| {
            Error::CodecUnavailable("Filewirl's media engine isn't installed.".into())
        })?;
        return Ok((engine, None));
    }
    aac_encoder(media_engine().as_deref())
        .map(|(program, name)| (program, Some(name)))
        .ok_or_else(|| {
            Error::CodecUnavailable(
                "Saving AAC needs an AAC encoder, and this computer has none Filewirl can use. Installing FFmpeg with AAC encoding can add it.".into(),
            )
        })
}

fn aac_encoder(engine: Option<&Path>) -> Option<(PathBuf, &'static str)> {
    use super::system_video::{pick_aac, system_ffmpeg};
    engine
        .and_then(|e| Some((e.to_owned(), pick_aac(&engine_encoders(e))?)))
        .or_else(|| system_ffmpeg().and_then(|f| Some((f.path.clone(), pick_aac(&f.encoders())?))))
}

/// The only bitrates, in kbps, at which this computer saves M4A and AAC, in
/// mono and in stereo. Empty when it takes any: only Windows' own encoder has a fixed list.
pub fn aac_bitrates_with(engine: Option<&Path>) -> [Vec<u32>; 2] {
    if system_audio_encoder_available("aac") {
        return Default::default();
    }
    match aac_encoder(engine) {
        Some((_, "aac_mf")) => super::system_video::windows_aac_lists(),
        _ => Default::default(),
    }
}

fn engine_args(to: &str, bits: u16, bitrate: Option<u32>, aac: &str) -> Vec<String> {
    let rate = |default: u32| format!("{}k", bitrate.unwrap_or(default));
    let codec: Vec<String> = match to {
        "mp3" => vec!["libmp3lame".into(), "-b:a".into(), rate(192)],
        // Constrained VBR holds the file to the chosen rate within a few percent.
        // libopus' default (unconstrained VBR) ran 16% over at 32 kbps on a tone
        // and noise mix and 12% under at 256 kbps on white noise.
        "opus" => vec![
            "libopus".into(),
            "-b:a".into(),
            rate(128),
            "-vbr".into(),
            "constrained".into(),
        ],
        "m4a" | "aac" => vec![aac.into(), "-b:a".into(), rate(256)],
        "alac" => vec!["alac".into()],
        "aiff" => vec![if bits == 24 { "pcm_s24be" } else { "pcm_s16be" }.into()],
        "caf" => vec![if bits == 24 { "pcm_s24le" } else { "pcm_s16le" }.into()],
        _ => return Vec::new(),
    };
    std::iter::once("-c:a".to_string()).chain(codec).collect()
}

/// Run the media engine on local files only. Paths are passed as separate
/// arguments with a `file:` prefix, so a name can't be read as an option or URL.
pub(crate) fn run_engine(
    input: &Path,
    options: &[String],
    output: Option<&Path>,
    cancel: &Cancellation,
) -> Result<(), Error> {
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("Filewirl's media engine isn't installed.".into())
    })?;
    run_program(&engine, input, options, output, cancel)
}

/// As `run_engine`, for any FFmpeg-compatible program: the bundled engine, or
/// an FFmpeg installed on this computer.
pub(crate) fn run_program(
    engine: &Path,
    input: &Path,
    options: &[String],
    output: Option<&Path>,
    cancel: &Cancellation,
) -> Result<(), Error> {
    let local = |path: &Path| {
        let mut value = std::ffi::OsString::from("file:");
        value.push(path);
        value
    };
    let mut args: Vec<std::ffi::OsString> = ["-hide_banner", "-nostdin", "-v", "error", "-y"]
        .map(Into::into)
        .to_vec();
    args.extend(["-protocol_whitelist".into(), "file".into(), "-i".into()]);
    args.push(local(input));
    args.extend(options.iter().map(Into::into));
    match output {
        Some(path) => args.push(local(path)),
        // Decode everything and discard it, to check a file.
        None => args.extend(["-f".into(), "null".into(), "-".into()]),
    }
    let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    run_tool(engine, &refs, cancel)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaInfo {
    pub seconds: f64,
    pub sample_rate: u32,
    pub channels: u16,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub video_codec: String,
}

// Decoding ------------------------------------------------------------------------

struct Decoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::audio::AudioDecoder>,
    track: u32,
    rate: u32,
    channels: usize,
    bits: u32,
    frames: Option<u64>,
    codec: String,
    scratch: Vec<f32>,
    /// Encoder priming still to drop from the start, in frames.
    skip: u64,
    /// Playable frames still to deliver, when the file records its length.
    left: Option<u64>,
}

/// Opens a file's sound, unless the decoder would read only part of it.
fn open_audio(path: &Path) -> Result<Decoder, Error> {
    let decoder = open_partly(path)?;
    if decoder.codec == "aac" && high_band::present(path) {
        return Err(Error::CodecUnavailable(format!(
            "The sound of {} is HE-AAC. Without a decoder for all of it, its highest tones would be lost. {} and try again.",
            display_name(path),
            super::video::INSTALL_FFMPEG
        )));
    }
    Ok(decoder)
}

/// Opens a file's sound even when the decoder reads only the lower half of it.
fn open_partly(path: &Path) -> Result<Decoder, Error> {
    let file = crate::open_regular(path)?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    hint.with_extension(&super::extension(path));
    let unreadable = |e: SymError| match e {
        SymError::IoError(io) => Error::Io(io),
        SymError::Unsupported(_) => Error::CodecUnavailable(format!(
            "{} uses an audio format Filewirl can't decode.",
            display_name(path)
        )),
        other => Error::InvalidInput(format!("{} can't be read: {other}", display_name(path))),
    };
    let format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(unreadable)?;
    let track = format
        .default_track(TrackType::Audio)
        .or_else(|| format.first_track(TrackType::Audio))
        .ok_or_else(|| {
            Error::InvalidInput(format!("{} has no audio track.", display_name(path)))
        })?;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err(Error::InvalidInput(format!(
            "{} has no audio track.",
            display_name(path)
        )));
    };
    let id = track.id;
    let frames = track.num_frames;
    let registry = symphonia::default::get_codecs();
    let codec = registry
        .get_audio_decoder(params.codec)
        .map(|d| d.codec.info.short_name.to_string())
        .unwrap_or_else(|| params.codec.to_string());
    let decoder = registry
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(unreadable)?;
    let rate = params.sample_rate.unwrap_or(44_100);
    let channels = params.channels.as_ref().map_or(2, |c| c.count()).max(1);
    // Lossy codecs have no bit depth of their own; a container may still declare
    // one (Matroska does), which would make a 24-bit WAV from a Vorbis or AAC track.
    let bits = if matches!(
        codec.as_str(),
        "vorbis" | "aac" | "mp3" | "mp2" | "mp1" | "opus"
    ) {
        16
    } else {
        params.bits_per_sample.unwrap_or(16)
    };
    // AAC in MP4 carries encoder delay and padding that players trim.
    let trim = (codec == "aac").then(|| gapless::read(path, id)).flatten();
    let frames = trim.map_or(frames, |t| Some(t.frames));
    Ok(Decoder {
        format,
        decoder,
        track: id,
        rate,
        channels,
        bits,
        frames,
        codec,
        scratch: Vec::new(),
        skip: trim.map_or(0, |t| t.delay),
        left: trim.map(|t| t.frames),
    })
}

impl Decoder {
    /// The next block of interleaved samples, or None at the end.
    fn next(&mut self) -> Result<Option<&[f32]>, Error> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(None),
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(SymError::ResetRequired) => return Ok(None),
                Err(e) => return Err(Error::InvalidInput(format!("The audio is damaged: {e}"))),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(buffer) => {
                    let spec_channels = buffer.spec().channels().count().max(1);
                    if buffer.frames() == 0 {
                        continue;
                    }
                    self.scratch.clear();
                    buffer.copy_to_vec_interleaved(&mut self.scratch);
                    self.rate = buffer.spec().rate();
                    self.channels = spec_channels;
                    if self.skip > 0 || self.left.is_some() {
                        let have = (self.scratch.len() / spec_channels) as u64;
                        let dropped = self.skip.min(have);
                        self.skip -= dropped;
                        let mut keep = have - dropped;
                        if let Some(left) = &mut self.left {
                            keep = keep.min(*left);
                            *left -= keep;
                        }
                        if keep == 0 {
                            if self.left == Some(0) {
                                return Ok(None);
                            }
                            continue;
                        }
                        let from = dropped as usize * spec_channels;
                        self.scratch.truncate(from + keep as usize * spec_channels);
                        self.scratch.drain(..from);
                    }
                    return Ok(Some(&self.scratch));
                }
                // A damaged packet is skipped, as players do.
                Err(SymError::DecodeError(_)) => continue,
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(e) => {
                    return Err(Error::InvalidInput(format!(
                        "The audio can't be decoded: {e}"
                    )));
                }
            }
        }
    }
}

// Processing ----------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Plan {
    start: u64,
    end: Option<u64>,
    out_channels: usize,
    out_rate: u32,
    gain: f32,
    fade_in: u64,
    fade_out: u64,
    /// Output frames in total, when known (needed for fade-out).
    total_out: Option<u64>,
}

/// Windowed-sinc sample-rate converter working on interleaved blocks.
struct Resampler {
    step: f64,
    cutoff: f64,
    taps: usize,
    channels: usize,
    history: Vec<f32>,
    pos: f64,
}
impl Resampler {
    fn new(from: u32, to: u32, channels: usize) -> Self {
        let taps = 24;
        Resampler {
            step: f64::from(from) / f64::from(to),
            cutoff: (f64::from(to) / f64::from(from)).min(1.0) * 0.95,
            taps,
            channels,
            history: vec![0.0; taps * channels],
            pos: taps as f64,
        }
    }
    fn kernel(&self, x: f64) -> f64 {
        let t = x / self.taps as f64;
        if t.abs() >= 1.0 {
            return 0.0;
        }
        let window = 0.42
            + 0.5 * (std::f64::consts::PI * t).cos()
            + 0.08 * (2.0 * std::f64::consts::PI * t).cos();
        let arg = std::f64::consts::PI * x * self.cutoff;
        let sinc = if arg.abs() < 1e-9 {
            1.0
        } else {
            arg.sin() / arg
        };
        self.cutoff * sinc * window
    }
    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.history.extend_from_slice(input);
        let frames = self.history.len() / self.channels;
        while (self.pos.floor() as usize) + self.taps < frames {
            let centre = self.pos.floor() as isize;
            let frac = self.pos - centre as f64;
            for c in 0..self.channels {
                let mut acc = 0.0f64;
                for k in -(self.taps as isize) + 1..=self.taps as isize {
                    let i = centre + k;
                    if i < 0 {
                        continue;
                    }
                    acc += f64::from(self.history[i as usize * self.channels + c])
                        * self.kernel(k as f64 - frac);
                }
                out.push(acc as f32);
            }
            self.pos += self.step;
        }
        // Drop input no longer needed, keeping the kernel's left context.
        let keep_from = (self.pos.floor() as usize).saturating_sub(self.taps);
        if keep_from > 0 {
            self.history.drain(..keep_from * self.channels);
            self.pos -= keep_from as f64;
        }
    }
    fn finish(&mut self, out: &mut Vec<f32>) {
        let pad = vec![0.0; self.taps * self.channels * 2];
        self.push(&pad, out);
    }
}

fn mix(block: &[f32], channels: usize, out_channels: usize, out: &mut Vec<f32>) {
    for frame in block.chunks(channels) {
        match (channels, out_channels) {
            (a, b) if a == b => out.extend_from_slice(frame),
            (_, 1) => out.push(frame.iter().sum::<f32>() / channels as f32),
            (1, n) => out.extend(std::iter::repeat_n(frame[0], n)),
            (_, 2) => {
                // Front left and right, with centre and surrounds folded in.
                let at = |c: usize| frame.get(c).copied().unwrap_or(0.0) * 0.707;
                let (centre, left, right) = match channels {
                    3 => (at(2), 0.0, 0.0),
                    // Four channels are front and rear pairs.
                    4 => (0.0, at(2), at(3)),
                    5 => (at(2), at(3), at(4)),
                    // The fourth of six or more is the subwoofer.
                    _ => (at(2), at(4), at(5)),
                };
                out.push(frame[0] + centre + left);
                out.push(frame[1] + centre + right);
            }
            (_, n) => out.extend((0..n).map(|c| frame.get(c).copied().unwrap_or(0.0))),
        }
    }
}

/// Write audio as PCM WAV, streaming; the header sizes are patched at the end.
struct WavWriter<W: Write + Seek> {
    out: W,
    bits: u16,
    channels: u16,
    rate: u32,
    data: u64,
    peak: f32,
}
impl<W: Write + Seek> WavWriter<W> {
    fn new(mut out: W, rate: u32, channels: u16, bits: u16) -> Result<Self, Error> {
        out.write_all(&[0u8; 44])?;
        Ok(WavWriter {
            out,
            bits,
            channels,
            rate,
            data: 0,
            peak: 0.0,
        })
    }
    fn write(&mut self, samples: &[f32]) -> Result<(), Error> {
        let mut buf = Vec::with_capacity(samples.len() * 3);
        for s in samples {
            let v = s.clamp(-1.0, 1.0);
            self.peak = self.peak.max(v.abs());
            if self.bits == 24 {
                let i = (v * 8_388_607.0).round() as i32;
                buf.extend_from_slice(&i.to_le_bytes()[..3]);
            } else {
                let i = (v * 32_767.0).round() as i16;
                buf.extend_from_slice(&i.to_le_bytes());
            }
        }
        self.data += buf.len() as u64;
        if self.data > u64::from(u32::MAX) - 44 {
            return Err(Error::InvalidInput(
                "The result is longer than a WAV file can hold (4 GB). Choose FLAC or M4A instead."
                    .into(),
            ));
        }
        self.out.write_all(&buf)?;
        Ok(())
    }
    fn finish(mut self) -> Result<(W, f32), Error> {
        let block = self.channels * (self.bits / 8);
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&((36 + self.data) as u32).to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&self.channels.to_le_bytes());
        h.extend_from_slice(&self.rate.to_le_bytes());
        h.extend_from_slice(&(self.rate * u32::from(block)).to_le_bytes());
        h.extend_from_slice(&block.to_le_bytes());
        h.extend_from_slice(&self.bits.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&(self.data as u32).to_le_bytes());
        self.out.flush()?;
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&h)?;
        self.out.flush()?;
        Ok((self.out, self.peak))
    }
}

struct Source {
    path: PathBuf,
}

/// Where to decode `input` from. The pure-Rust decoder reads most soundtracks;
/// for the rest, such as Opus or surround AAC, the media engine (or macOS)
/// first writes the first audio track to a private temporary file that lives as long as the returned guard.
fn decodable(
    input: &Path,
    cancel: &Cancellation,
) -> Result<(PathBuf, Option<tempfile::TempPath>), Error> {
    let original = match open_audio(input) {
        Ok(_) => return Ok((input.to_owned(), None)),
        Err(e) => e,
    };
    // CAF has 64-bit sizes, so long recordings fit.
    let temp = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("audio"))
        .suffix(".caf")
        .tempfile()?
        .into_temp_path();
    let options = [
        "-map",
        "0:a:0",
        "-vn",
        "-sn",
        "-dn",
        "-c:a",
        "pcm_s16le",
        "-f",
        "caf",
    ]
    .map(String::from);
    let mut decoded = match media_engine() {
        Some(_) => run_engine(input, &options, Some(&temp), cancel),
        None => Err(Error::InvalidOutput),
    };
    // The open-formats engine has no AAC decoder; macOS does.
    if !matches!(decoded, Ok(()) | Err(Error::Cancelled)) && system_media_available() {
        let args = ["-f", "caff", "-d", "LEI16"].map(std::ffi::OsStr::new);
        let mut args = args.to_vec();
        args.extend([input.as_os_str(), temp.as_os_str()]);
        decoded = run_tool("/usr/bin/afconvert", &args, cancel);
    }
    if !matches!(decoded, Ok(()) | Err(Error::Cancelled)) {
        // Sound the others can't open (HE-AAC, for one): Windows' decoders or
        // an FFmpeg the person installed.
        let wav = tempfile::Builder::new()
            .prefix(&crate::scratch::temporary_prefix("audio"))
            .suffix(".wav")
            .tempfile()?
            .into_temp_path();
        match super::system_video::decode_sound_to_wav(input, &wav, cancel) {
            Ok(true) => return Ok((wav.to_path_buf(), Some(wav))),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            _ => {}
        }
    }
    match decoded {
        Ok(()) => Ok((temp.to_path_buf(), Some(temp))),
        Err(Error::Cancelled) => Err(Error::Cancelled),
        Err(_) => Err(original),
    }
}

/// Measure a source for normalisation and fades: its length in frames, and
/// the peak of the part and channel layout that will be saved.
fn measure(
    path: &Path,
    start: Option<f64>,
    end: Option<f64>,
    out_channels: Option<usize>,
    cancel: &Cancellation,
) -> Result<(u64, f32), Error> {
    let mut d = open_audio(path)?;
    let mut frames = 0u64;
    let mut peak = 0.0f32;
    let mut mixed = Vec::new();
    loop {
        cancel.check()?;
        let (rate, channels) = (d.rate, d.channels);
        let Some(block) = d.next()? else { break };
        let count = (block.len() / channels) as u64;
        let first = seconds_to_frames(start, rate)?.unwrap_or(0);
        let last = seconds_to_frames(end, rate)?.unwrap_or(u64::MAX);
        let from = first.saturating_sub(frames).min(count) as usize;
        let to = last.saturating_sub(frames).min(count) as usize;
        if from < to {
            mixed.clear();
            mix(
                &block[from * channels..to * channels],
                channels,
                out_channels.unwrap_or(channels.min(8)),
                &mut mixed,
            );
            peak = mixed.iter().fold(peak, |p, s| p.max(s.abs()));
        }
        frames += count;
    }
    Ok((frames, peak))
}

/// Decode, process and write sources one after another into one WAV.
fn render(
    sources: &[Source],
    ctx: &Context,
    out: &mut WavWriter<BufWriter<File>>,
    plan_for: &dyn Fn(&Decoder, u64) -> Plan,
    total_frames: &[u64],
) -> Result<(), Error> {
    let opts = ctx.options();
    let _ = opts;
    for (index, source) in sources.iter().enumerate() {
        let mut d = open_audio(&source.path)?;
        let plan = plan_for(&d, total_frames.get(index).copied().unwrap_or(0));
        let mut resampler: Option<Resampler> = None;
        let mut position = 0u64; // source frames consumed
        let mut written = 0u64; // output frames written
        let mut mixed = Vec::new();
        let mut resampled = Vec::new();
        let mut last_report = 0u64;
        let mut done = false;
        while !done {
            ctx.cancel.check()?;
            let (rate, channels) = (d.rate, d.channels);
            let Some(block) = d.next()? else { break };
            let frames = (block.len() / channels) as u64;
            // Trim on the source timeline.
            let from = plan.start.saturating_sub(position).min(frames) as usize;
            let mut to = frames as usize;
            if let Some(end) = plan.end {
                if position >= end {
                    break;
                }
                to = (end - position).min(frames) as usize;
                done = position + frames >= end;
            }
            position += frames;
            if from >= to {
                continue;
            }
            let slice = &block[from * channels..to * channels];
            mixed.clear();
            mix(slice, channels, plan.out_channels, &mut mixed);
            let samples: &[f32] = if rate != plan.out_rate {
                let r = resampler
                    .get_or_insert_with(|| Resampler::new(rate, plan.out_rate, plan.out_channels));
                resampled.clear();
                r.push(&mixed, &mut resampled);
                &resampled
            } else {
                &mixed
            };
            let shaped = shape(samples, &plan, &mut written);
            out.write(&shaped)?;
            if position - last_report > u64::from(rate) * 5 {
                last_report = position;
                let total = total_frames.get(index).copied().unwrap_or(0).max(1);
                ctx.step(
                    "encoding",
                    (position.min(total) * 1000 / total) as usize,
                    1000,
                );
            }
        }
        if let Some(r) = resampler.as_mut() {
            resampled.clear();
            r.finish(&mut resampled);
            // Keep only what corresponds to the source; padding adds a tail.
            let shaped = shape(&resampled, &plan, &mut written);
            let keep = plan.total_out.map_or(shaped.len(), |t| {
                ((t.saturating_sub(written - (shaped.len() / plan.out_channels) as u64)) as usize
                    * plan.out_channels)
                    .min(shaped.len())
            });
            out.write(&shaped[..keep])?;
        }
    }
    Ok(())
}

/// Apply gain and fades given the running output frame position.
fn shape(samples: &[f32], plan: &Plan, written: &mut u64) -> Vec<f32> {
    let ch = plan.out_channels;
    let mut out = Vec::with_capacity(samples.len());
    for frame in samples.chunks(ch) {
        let n = *written;
        let mut g = plan.gain;
        if plan.fade_in > 0 && n < plan.fade_in {
            g *= n as f32 / plan.fade_in as f32;
        }
        if let Some(total) = plan.total_out
            && plan.fade_out > 0
        {
            let remaining = total.saturating_sub(n);
            if remaining < plan.fade_out {
                g *= remaining as f32 / plan.fade_out as f32;
            }
        }
        out.extend(frame.iter().map(|s| s * g));
        *written += 1;
    }
    out
}

fn seconds_to_frames(s: Option<f64>, rate: u32) -> Result<Option<u64>, Error> {
    match s {
        None => Ok(None),
        Some(v) if v.is_finite() && (0.0..1e7).contains(&v) => {
            Ok(Some((v * f64::from(rate)).round() as u64))
        }
        Some(_) => Err(Error::InvalidOptions(
            "Times must be zero or more seconds.".into(),
        )),
    }
}

fn validate(ctx: &Context) -> Result<(), Error> {
    let o = ctx.options();
    // A negative or non-numeric time used to be ignored without a word.
    for time in [o.start, o.end].into_iter().flatten() {
        if !time.is_finite() || !(0.0..1e7).contains(&time) {
            return Err(Error::InvalidOptions(
                "Times must be zero or more seconds.".into(),
            ));
        }
    }
    if let (Some(s), Some(e)) = (o.start, o.end)
        && e <= s
    {
        return Err(Error::InvalidOptions(
            "The end time must come after the start.".into(),
        ));
    }
    if let Some(target) = o.loudness {
        if !(-36.0..=-8.0).contains(&target) {
            return Err(Error::InvalidOptions(
                "Choose a loudness target from -36 to -8 LUFS.".into(),
            ));
        }
        if o.normalize == Some(true) || o.gain_db.is_some_and(|g| g != 0.0) {
            return Err(Error::InvalidOptions(
                "A loudness target sets the volume itself: turn off peak normalising and the volume change.".into(),
            ));
        }
    }
    if o.gain_db.is_some_and(|g| !(-60.0..=30.0).contains(&g)) {
        return Err(Error::InvalidOptions(
            "Choose a volume change between -60 and +30 dB.".into(),
        ));
    }
    if o.channels.is_some_and(|c| !(1..=8).contains(&c)) {
        return Err(Error::InvalidOptions(
            "Choose 1 (mono) to 8 channels.".into(),
        ));
    }
    if o.sample_rate
        .is_some_and(|r| !(8_000..=192_000).contains(&r))
    {
        return Err(Error::InvalidOptions(
            "Choose a sample rate from 8,000 to 192,000 Hz.".into(),
        ));
    }
    if o.bitrate.is_some_and(|b| !(32..=512).contains(&b)) {
        return Err(Error::InvalidOptions(
            "Choose a bitrate from 32 to 512 kbps.".into(),
        ));
    }
    for f in [o.fade_in, o.fade_out].into_iter().flatten() {
        if !(0.0..=600.0).contains(&f) {
            return Err(Error::InvalidOptions(
                "Fades can be up to 10 minutes long.".into(),
            ));
        }
    }
    Ok(())
}

// Encoding ------------------------------------------------------------------------

fn extension_for(to: &str) -> &str {
    match to {
        "alac" => "m4a",
        other => other,
    }
}

/// The sample rates an encoder writes as asked. Others are silently resampled.
fn check_sample_rate(rate: Option<u32>, to: &str) -> Result<(), Error> {
    let allowed: &[u32] = match to {
        "mp3" => &[
            8_000, 11_025, 12_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
        ],
        "opus" => &[8_000, 12_000, 16_000, 24_000, 48_000],
        _ => return Ok(()),
    };
    match rate {
        Some(r) if !allowed.contains(&r) => Err(Error::InvalidOptions(format!(
            "{} can't be saved at {r} Hz. Keep the sample rate or choose 48 kHz.",
            to.to_uppercase()
        ))),
        _ => Ok(()),
    }
}

/// Reads a child's error stream to its end, keeping only the first `limit`
/// bytes. A pipe nobody drains fills up and stalls the program for good.
pub(crate) fn drain_head(mut from: impl Read, limit: usize) -> String {
    let mut head = Vec::new();
    let _ = (&mut from).take(limit as u64).read_to_end(&mut head);
    let _ = std::io::copy(&mut from, &mut std::io::sink());
    String::from_utf8_lossy(&head).into_owned()
}

/// Run a system tool, cancellable, with no inherited input or output.
fn run_tool(
    program: impl AsRef<std::ffi::OsStr>,
    args: &[&std::ffi::OsStr],
    cancel: &Cancellation,
) -> Result<(), Error> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| {
            Error::CodecUnavailable("The media encoder isn't available on this computer.".into())
        })?;
    // Drained while it runs: a damaged file can report every bad frame.
    let errors = child
        .stderr
        .take()
        .map(|err| std::thread::spawn(move || drain_head(err, 4000)));
    loop {
        if cancel.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(());
            }
            if crate::ran_out_of_memory(status) {
                return Err(Error::OutOfMemory);
            }
            let err = errors.and_then(|t| t.join().ok()).unwrap_or_default();
            let line = err
                .lines()
                .find(|l| !l.trim().is_empty())
                .map_or("it stopped unexpectedly", plain_reason);
            return Err(Error::InvalidInput(format!(
                "This file couldn't be processed. It may be damaged. ({line})"
            )));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn afconvert_args(
    to: &str,
    bits: u16,
    bitrate: Option<u32>,
    pin: Option<u32>,
    auto_bitrate: bool,
) -> Vec<String> {
    // `aac@44100` fixes the sample rate the encoder writes.
    let aac = |container: &str| -> Vec<String> {
        let mut args = vec![
            "-f".to_string(),
            container.to_string(),
            "-d".into(),
            pin.map_or("aac".to_string(), |r| format!("aac@{r}")),
        ];
        if !auto_bitrate {
            args.extend(["-b".into(), (bitrate.unwrap_or(256) * 1000).to_string()]);
        }
        args.extend(["-q".into(), "127".into()]);
        args
    };
    match to {
        "m4a" => aac("m4af"),
        "aac" => aac("adts"),
        "alac" => vec!["-f".into(), "m4af".into(), "-d".into(), "alac".into()],
        "aiff" => vec![
            "-f".into(),
            "AIFF".into(),
            "-d".into(),
            if bits == 24 {
                "BEI24".into()
            } else {
                "BEI16".into()
            },
        ],
        "caf" => vec![
            "-f".into(),
            "caff".into(),
            "-d".into(),
            if bits == 24 {
                "LEI24".into()
            } else {
                "LEI16".into()
            },
        ],
        _ => Vec::new(),
    }
}

const FLAC_BLOCK: usize = 4096;

/// Losslessly encode one of our staged PCM WAV files (44-byte header, 16 or
/// 24 bit) as FLAC, one block at a time so long recordings stay out of memory.
fn write_flac(wav: &Path, out: &mut File, cancel: &Cancellation) -> Result<(), Error> {
    use flacenc::{
        bitsink::ByteSink,
        component::{BitRepr, StreamInfo},
        error::Verify,
        source::{Context as Digest, Fill, FrameBuf},
    };
    let failed = |_| Error::CodecUnavailable("This audio can't be saved as FLAC.".into());
    let mut input = std::io::BufReader::new(File::open(wav)?);
    let mut header = [0u8; 44];
    input.read_exact(&mut header)?;
    let channels = usize::from(u16::from_le_bytes([header[22], header[23]]));
    let rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]) as usize;
    let bits = usize::from(u16::from_le_bytes([header[34], header[35]]));
    let width = bits / 8;

    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|_| Error::InvalidOutput)?;
    let mut info = StreamInfo::new(rate, channels, bits).map_err(|_| {
        Error::InvalidOptions("FLAC can't hold this sample rate or channel count.".into())
    })?;
    info.set_block_sizes(FLAC_BLOCK, FLAC_BLOCK)
        .map_err(|_| Error::InvalidOutput)?;
    let mut buffer = FrameBuf::with_size(channels, FLAC_BLOCK).map_err(|_| Error::InvalidOutput)?;
    let mut digest = Digest::new(bits, channels);

    let mut out = BufWriter::new(out);
    // "fLaC", then a final STREAMINFO block of 34 bytes, filled in afterwards.
    out.write_all(b"fLaC\x80\x00\x00\x22")?;
    out.write_all(&[0u8; 34])?;
    let mut bytes = vec![0u8; FLAC_BLOCK * channels * width];
    let (mut smallest, mut largest) = (usize::MAX, 0usize);
    let mut number = 0usize;
    loop {
        cancel.check()?;
        let mut filled = 0;
        while filled < bytes.len() {
            match input.read(&mut bytes[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        if filled == 0 {
            break;
        }
        buffer
            .fill_le_bytes(&bytes[..filled], width)
            .map_err(|_| Error::InvalidOutput)?;
        digest
            .fill_le_bytes(&bytes[..filled], width)
            .map_err(|_| Error::InvalidOutput)?;
        let frame =
            flacenc::encode_fixed_size_frame(&config, &buffer, number, &info).map_err(failed)?;
        let mut sink = ByteSink::new();
        frame.write(&mut sink).map_err(|_| Error::InvalidOutput)?;
        smallest = smallest.min(sink.as_slice().len());
        largest = largest.max(sink.as_slice().len());
        out.write_all(sink.as_slice())?;
        number += 1;
    }
    if number == 0 {
        return Err(Error::InvalidOutput);
    }
    info.set_md5_digest(&digest.md5_digest());
    info.set_total_samples(digest.total_samples());
    info.set_frame_sizes(smallest, largest)
        .map_err(|_| Error::InvalidOutput)?;
    let mut sink = ByteSink::new();
    info.write(&mut sink).map_err(|_| Error::InvalidOutput)?;
    out.seek(SeekFrom::Start(8))?;
    out.write_all(sink.as_slice())?;
    out.flush()?;
    Ok(())
}

/// Check a written audio file decodes.
fn verify_audio(path: &Path, cancel: &Cancellation) -> Result<(), Error> {
    let (from, _decoded) = decodable(path, cancel).map_err(|e| match e {
        Error::Cancelled => Error::Cancelled,
        _ => Error::InvalidOutput,
    })?;
    let mut d = open_audio(&from).map_err(|_| Error::InvalidOutput)?;
    match d.next() {
        Ok(Some(_)) => Ok(()),
        _ => Err(Error::InvalidOutput),
    }
}

/// Media engine settings that carry a recording's tags, and its cover art
/// where the target holds one, into a new copy. None when there is nothing to
/// carry them from or with.
fn carried(source: Option<&Path>, to: &str) -> Option<Vec<String>> {
    let source = source?;
    let format = detect_format(source).ok()?;
    if !matches!(format.as_str(), "mp3" | "m4a" | "flac" | "ogg" | "opus")
        || !matches!(to, "mp3" | "m4a" | "alac" | "flac" | "opus")
        || media_engine().is_none()
    {
        return None;
    }
    let mut options: Vec<String> = [
        "-protocol_whitelist",
        "file",
        "-i",
        &format!("file:{}", source.to_str()?),
        "-map",
        "0:a",
    ]
    .map(String::from)
    .to_vec();
    // Ogg keeps tags on the audio stream, and has no place for a cover here.
    let ogg = matches!(format.as_str(), "ogg" | "opus");
    if !ogg && to != "opus" {
        options.extend(
            [
                "-map",
                "1:v?",
                "-c:v",
                "copy",
                "-disposition:v:0",
                "attached_pic",
            ]
            .map(String::from),
        );
    }
    options.extend([
        "-map_metadata".into(),
        if ogg { "1:s:a:0" } else { "1" }.into(),
    ]);
    Some(options)
}

fn container_for(to: &str) -> &str {
    match to {
        "m4a" | "alac" => "ipod",
        "aac" => "adts",
        "mp3" | "opus" | "flac" | "caf" => to,
        _ => "aiff",
    }
}

/// Copy a finished audio file with the source's tags added, without
/// re-encoding. The untagged file is kept if that can't be done.
fn with_tags(
    ctx: &Context,
    input: &Path,
    encoded: tempfile::NamedTempFile,
    source: Option<&Path>,
    to: &str,
) -> Result<tempfile::NamedTempFile, Error> {
    let Some(mut options) = carried(source, to) else {
        return Ok(encoded);
    };
    options.extend(["-c:a", "copy", "-f", container_for(to)].map(String::from));
    let tagged = ctx.stage(input)?;
    match run_engine(encoded.path(), &options, Some(tagged.path()), ctx.cancel)
        .and_then(|()| verify_audio(tagged.path(), ctx.cancel))
    {
        Ok(()) => Ok(tagged),
        Err(Error::Cancelled) => Err(Error::Cancelled),
        Err(_) => Ok(encoded),
    }
}

/// Bring a staged WAV to the loudness target if one was asked for, encode and
/// publish it, and report what the finished file measures.
fn finish_audio(
    ctx: &Context,
    done: &mut FileToolCompleted,
    wav: tempfile::NamedTempFile,
    input: &Path,
    to: &str,
    bits: u16,
    name: Option<&str>,
) -> Result<(), Error> {
    let Some(target) = ctx.options().loudness else {
        return encode_audio(ctx, done, wav, input, to, bits, name);
    };
    let before = loudness::apply(wav.path(), target, ctx.cancel)?;
    encode_audio(ctx, done, wav, input, to, bits, name)?;
    let written = done.outputs.last().ok_or(Error::InvalidOutput)?;
    let after = loudness::measure(&written.path, ctx.cancel)?;
    done.notices.push(format!(
        "{}: {before} Saved file: {}.",
        display_name(input),
        loudness::describe(after)
    ));
    Ok(())
}

/// Encode a staged WAV into the target and publish it.
fn encode_audio(
    ctx: &Context,
    done: &mut FileToolCompleted,
    wav: tempfile::NamedTempFile,
    input: &Path,
    to: &str,
    bits: u16,
    name: Option<&str>,
) -> Result<(), Error> {
    // A join has several sources, so none of their tags describes it.
    let tags_from = (ctx.request.tool != "audio-merge" && !ctx.options().combine.unwrap_or(false))
        .then_some(input);
    if to == "wav" {
        verify_audio(wav.path(), ctx.cancel)?;
        ctx.publish_stage(done, wav, input, "wav", name)?;
        return Ok(());
    }
    if to == "flac" {
        // Pure Rust, so FLAC is the same on every platform.
        let mut staged = ctx.stage(input)?;
        write_flac(wav.path(), staged.as_file_mut(), ctx.cancel)?;
        verify_audio(staged.path(), ctx.cancel)?;
        let staged = with_tags(ctx, input, staged, tags_from, "flac")?;
        ctx.publish_stage(done, staged, input, "flac", name)?;
        return Ok(());
    }
    if !available_audio_outputs().contains(&to) {
        let more = if matches!(to, "m4a" | "aac") {
            " For AAC, install FFmpeg."
        } else {
            ""
        };
        return Err(Error::CodecUnavailable(format!(
            "Saving {} isn't available on this computer. WAV and FLAC work everywhere.{more}",
            to.to_uppercase()
        )));
    }
    if to == "mp3"
        && let Some(asked) = ctx.options().bitrate
    {
        let rate = open_audio(wav.path())?.rate;
        let most = if rate <= 12_000 {
            64
        } else if rate <= 24_000 {
            160
        } else {
            320
        };
        if asked > most {
            done.notices.push(format!(
                "{}: MP3 at {rate} Hz holds at most {most} kbps, so it was saved at {most}.",
                display_name(input)
            ));
        }
    }
    // macOS keeps using its own encoders; the engine fills the gaps.
    if !system_media_available()
        || (matches!(to, "m4a" | "aac") && !system_audio_encoder_available("aac"))
        || (to == "alac" && !system_audio_encoder_available("alac"))
        || matches!(to, "mp3" | "opus")
    {
        let mut staged = ctx.stage(input)?;
        let extension = extension_for(to);
        // The staged name has no extension, so name the container explicitly.
        let container = container_for(to);
        let (program, aac) = audio_encoder(to)?;
        let asked = ctx.options().bitrate;
        let windows = aac == Some("aac_mf");
        let from = open_audio(wav.path()).map(|d| (d.channels as u16, d.rate))?;
        let form = super::system_video::windows_aac_form(from.0, from.1);
        let bitrate = if windows {
            Some(super::system_video::windows_aac_kbps(
                asked.unwrap_or(256),
                form,
            ))
        } else {
            asked
        };
        if let (Some(asked), Some(used)) = (asked, bitrate)
            && asked != used
        {
            done.notices.push(format!(
                "{}: Windows' AAC encoder has no {asked} kbps here, so it was saved at {used}, the nearest it has.",
                display_name(input)
            ));
        }
        let mut codec = engine_args(to, bits, bitrate, aac.unwrap_or("aac"));
        if windows {
            let (channels, rate) = form;
            codec.extend(["-ar".into(), rate.to_string()]);
            codec.extend(["-ac".into(), channels.to_string()]);
            if rate != from.1 {
                done.notices.push(format!(
                    "{}: Windows' AAC encoder has 44.1 and 48 kHz only, so {} Hz was saved at {rate} Hz.",
                    display_name(input),
                    from.1
                ));
            }
            if channels != from.0 {
                done.notices.push(format!(
                    "{}: Windows' AAC encoder has one or two channels here, so {} were saved as stereo.",
                    display_name(input),
                    from.0
                ));
            }
        }
        let plain = ["-map_metadata", "-1", "-f", container].map(String::from);
        let mut tagged = false;
        if let Some(mut options) = carried(tags_from, to) {
            options.extend(codec.iter().cloned());
            options.extend(["-f".into(), container.into()]);
            match run_program(
                &program,
                wav.path(),
                &options,
                Some(staged.path()),
                ctx.cancel,
            ) {
                Ok(()) => tagged = true,
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                // An unusual tag or cover must not stop the conversion.
                Err(_) => {}
            }
        }
        if !tagged {
            let mut options = codec;
            options.extend(plain);
            run_program(
                &program,
                wav.path(),
                &options,
                Some(staged.path()),
                ctx.cancel,
            )?;
        }
        if staged.as_file_mut().metadata()?.len() == 0 {
            return Err(Error::InvalidOutput);
        }
        if aac.is_some() {
            // The open engine has no AAC decoder; Filewirl's own decodes it.
            verify_audio(staged.path(), ctx.cancel)?;
        } else {
            let check = ["-map", "0:a"].map(String::from);
            run_engine(staged.path(), &check, None, ctx.cancel)
                .map_err(|_| Error::InvalidOutput)?;
        }
        ctx.publish_stage(done, staged, input, extension, name)?;
        return Ok(());
    }
    let ext = extension_for(to);
    let directory = std::fs::canonicalize(ctx.directory(input)?)?;
    let target = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(&format!(".{ext}"))
        .tempfile_in(&directory)?;
    // Left alone, Apple's AAC encoder lowers the sample rate when the bitrate
    // is low for it (64 kbps stereo at 44.1 kHz is saved at 32 kHz, 32 kbps at
    // 12 kHz) and caps it at 48 kHz. Pin the recording's rate instead.
    let aac = matches!(to, "m4a" | "aac");
    let wav_rate = open_audio(wav.path()).map(|d| d.rate).ok();
    let pin = wav_rate.filter(|r| aac && (8_000..=48_000).contains(r));
    let asked = ctx.options().bitrate;
    let encode = |pin: Option<u32>, auto_bitrate: bool| -> Result<(), Error> {
        let mut args: Vec<std::ffi::OsString> = afconvert_args(to, bits, asked, pin, auto_bitrate)
            .into_iter()
            .map(Into::into)
            .collect();
        args.push(wav.path().as_os_str().to_owned());
        args.push(target.path().as_os_str().to_owned());
        let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_os_str()).collect();
        run_tool("/usr/bin/afconvert", &refs, ctx.cancel)
    };
    ctx.step("encoding", 999, 1000);
    if let Err(error) = encode(pin, false) {
        // Apple's AAC encoder refuses bitrates that don't suit the sample rate
        // and channel count (256 kbps for 8 kHz mono, 32 kbps for 44.1 kHz
        // stereo, for example).
        if !aac {
            return Err(error);
        }
        ctx.cancel.check()?;
        let mut result = encode(pin, true);
        if result.is_err() && pin.is_some() {
            ctx.cancel.check()?;
            result = encode(None, true);
        }
        result?;
        if let Some(asked) = asked {
            done.notices.push(format!(
                "{}: AAC can't be saved at {asked} kbps with this recording's sample rate and channels, so the encoder chose its own bitrate.",
                display_name(input)
            ));
        }
    }
    if aac && let Some(rate) = wav_rate.filter(|r| *r > 48_000) {
        done.notices.push(format!(
            "{}: AAC holds at most 48 kHz, so {rate} Hz was saved at 48 kHz.",
            display_name(input)
        ));
    }
    drop(wav);
    verify_audio(target.path(), ctx.cancel)?;
    let target = with_tags(ctx, input, target, tags_from, to)?;
    ctx.publish_stage(done, target, input, ext, name)?;
    Ok(())
}

pub(crate) fn audio_convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    validate(ctx)?;
    edit::validate(ctx)?;
    let to = ctx.target().unwrap_or_else(|| "wav".into());
    if !AUDIO_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(if to == "mp3" {
            "MP3 saving needs Filewirl's media engine, which this copy doesn't have. Choose WAV or FLAC instead."
                .into()
        } else {
            format!("Audio can be saved as {}.", AUDIO_WRITES.join(", "))
        }));
    }
    check_sample_rate(ctx.options().sample_rate, &to)?;
    if ctx.options().combine.unwrap_or(false) && ctx.inputs().len() > 1 {
        return audio_merge(ctx, done);
    }
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("decoding", i, total);
        let o = ctx.options().clone();
        let (from, _decoded) = decodable(input, ctx.cancel)?;
        let needs_measure = o.normalize.unwrap_or(false) || o.fade_out.is_some();
        let (frames, peak) = if needs_measure {
            let (f, p) = measure(
                &from,
                o.start,
                o.end,
                o.channels.map(usize::from),
                ctx.cancel,
            )?;
            (Some(f), p)
        } else {
            (None, 1.0)
        };
        let probe = open_audio(&from)?;
        let bits: u16 = if probe.bits > 16 && to != "m4a" && to != "aac" {
            24
        } else {
            16
        };
        let out_rate = o.sample_rate.unwrap_or(probe.rate);
        let out_channels = o.channels.map_or(probe.channels.min(8), usize::from);
        let known = frames.or(probe.frames);
        drop(probe);
        let mut stage = ctx.stage(input)?;
        let file = BufWriter::new(stage.reopen()?);
        let mut wav = WavWriter::new(file, out_rate, out_channels as u16, bits)?;
        let plan_for = |d: &Decoder, _: u64| -> Plan {
            let start = seconds_to_frames(o.start, d.rate)
                .ok()
                .flatten()
                .unwrap_or(0);
            let end = seconds_to_frames(o.end, d.rate).ok().flatten();
            let src_frames = known.map(|k| end.unwrap_or(k).min(k).saturating_sub(start));
            let ratio = f64::from(out_rate) / f64::from(d.rate);
            let mut gain = 10f32.powf(o.gain_db.unwrap_or(0.0) as f32 / 20.0);
            if o.normalize.unwrap_or(false) && peak > 0.0 {
                gain = 0.891 / peak;
            }
            Plan {
                start,
                end,
                out_channels,
                out_rate,
                gain,
                // Fades are heard at the final speed, so scale them before it.
                fade_in: (o.fade_in.unwrap_or(0.0) * o.speed.unwrap_or(1.0) * f64::from(out_rate))
                    as u64,
                fade_out: (o.fade_out.unwrap_or(0.0) * o.speed.unwrap_or(1.0) * f64::from(out_rate))
                    as u64,
                total_out: src_frames.map(|f| (f as f64 * ratio).round() as u64),
            }
        };
        render(
            &[Source { path: from.clone() }],
            ctx,
            &mut wav,
            &plan_for,
            &[known.unwrap_or(0)],
        )?;
        if wav.data == 0 && o.start.is_some() {
            return Err(Error::InvalidOptions(format!(
                "{}: the start time is past the end of the recording.",
                display_name(input)
            )));
        }
        let (writer, out_peak) = wav.finish()?;
        drop(writer);
        if o.normalize == Some(true) && o.gain_db.is_some_and(|g| g != 0.0) {
            done.notices.push(
                "Normalising sets the loudness, so the volume change wasn't applied as well."
                    .into(),
            );
        }
        if out_peak == 0.0 && o.start.is_some() {
            done.notices.push(format!(
                "{}: the chosen part is silent.",
                display_name(input)
            ));
        }
        if o.remove_silence == Some(true) {
            let mut trimmed = ctx.stage(input)?;
            let removed = edit::remove_silence(
                stage.path(),
                trimmed.as_file_mut(),
                o.silence_db.unwrap_or(-45.0),
                o.silence_seconds.unwrap_or(0.7),
                ctx.cancel,
            )?;
            done.notices.push(format!(
                "{}: {removed:.1} seconds of silence removed.",
                display_name(input)
            ));
            stage = trimmed;
        }
        if let Some(speed) = o.speed {
            let mut changed = ctx.stage(input)?;
            edit::change_speed(ctx, stage.path(), changed.as_file_mut(), speed, bits)?;
            stage = changed;
        }
        let name = if total == 1 {
            ctx.options().name.clone()
        } else {
            None
        };
        let same = super::extension(input) == extension_for(&to);
        let name = name.or_else(|| same.then(|| format!("{} converted", stem(input))));
        finish_audio(ctx, done, stage, input, &to, bits, name.as_deref())?;
    }
    ctx.step("encoding", 1000, 1000);
    Ok(())
}

/// Join audio files end to end at the first file's sample rate and channels.
pub(crate) fn audio_merge(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    validate(ctx)?;
    edit::refuse_single_only(ctx)?;
    let to = ctx.target().unwrap_or_else(|| "wav".into());
    if !AUDIO_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(format!(
            "Audio can be saved as {}.",
            AUDIO_WRITES.join(", ")
        )));
    }
    check_sample_rate(ctx.options().sample_rate, &to)?;
    let o = ctx.options();
    if o.start.is_some()
        || o.end.is_some()
        || o.normalize == Some(true)
        || o.fade_in.is_some_and(|f| f > 0.0)
        || o.fade_out.is_some_and(|f| f > 0.0)
    {
        return Err(Error::InvalidOptions(
            "Trimming, fades and normalising work on one recording at a time, not on a join."
                .into(),
        ));
    }
    let first = &ctx.inputs()[0];
    let mut sources = Vec::new();
    let mut decoded = Vec::new();
    for input in ctx.inputs() {
        let (path, guard) = decodable(input, ctx.cancel)?;
        sources.push(Source { path });
        decoded.push(guard);
    }
    let probe = open_audio(&sources[0].path)?;
    let out_rate = ctx.options().sample_rate.unwrap_or(probe.rate);
    let out_channels = ctx
        .options()
        .channels
        .map_or(probe.channels.min(8), usize::from);
    drop(probe);
    let mut bits = 16;
    if to != "m4a" && to != "aac" {
        for source in &sources {
            if open_audio(&source.path)?.bits > 16 {
                bits = 24;
            }
        }
    }
    let gain = 10f32.powf(ctx.options().gain_db.unwrap_or(0.0) as f32 / 20.0);
    let stage = ctx.stage(first)?;
    let mut wav = WavWriter::new(
        BufWriter::new(stage.reopen()?),
        out_rate,
        out_channels as u16,
        bits,
    )?;
    let plan_for = |_: &Decoder, _: u64| Plan {
        start: 0,
        end: None,
        out_channels,
        out_rate,
        gain,
        fade_in: 0,
        fade_out: 0,
        total_out: None,
    };
    render(&sources, ctx, &mut wav, &plan_for, &[])?;
    wav.finish()?;
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} combined", stem(first)));
    finish_audio(ctx, done, stage, first, &to, bits, Some(&name))?;
    Ok(())
}

// Video ---------------------------------------------------------------------------

pub(crate) fn preset(name: Option<&str>, to: &str) -> Result<&'static str, Error> {
    Ok(match name.unwrap_or("1080p") {
        "2160p" | "4k" => "Preset3840x2160",
        "1080p" => "Preset1920x1080",
        "720p" => "Preset1280x720",
        "540p" => "Preset960x540",
        "480p" => "Preset640x480",
        "hevc-1080p" => "PresetHEVC1920x1080",
        "hevc-2160p" => "PresetHEVC3840x2160",
        "hevc-best" => "PresetHEVCHighestQuality",
        "best" => "PresetHighestQuality",
        "medium" => "PresetMediumQuality",
        "small" => "PresetLowQuality",
        "prores" if to == "mov" => "PresetAppleProRes422LPCM",
        "prores" => return Err(Error::InvalidOptions("ProRes is saved as MOV.".into())),
        other => {
            return Err(Error::InvalidOptions(format!(
                "{other} isn't a video size Filewirl offers."
            )));
        }
    })
}

/// Whether Apple's converter would shift the colours of a film it can open, so
/// that it needs the engine's movie first. It takes the Motion JPEG of older
/// cameras for BT.709, and some Macs save full-range films too bright as ProRes.
pub(crate) fn needs_movie(ctx: &Context, input: &Path, preset: Option<&str>) -> bool {
    let Some(text) = super::video::header(input) else {
        return false;
    };
    if super::system_video::streams(&text).video.as_deref() == Some("mjpeg") {
        return true;
    }
    preset == Some("prores")
        && super::video_colour::says_full_range(&text)
        && ctx
            .directory(input)
            .is_ok_and(|directory| apple_movie(ctx, directory.as_ref(), preset) != Movie::Plain)
}

/// The Motion JPEG movie from which Apple's converter saves the right colours with
/// `preset`. It depends on the Mac, so this one is asked, with a film of one light
/// grey, once for each preset.
pub(crate) fn apple_movie(ctx: &Context, directory: &Path, preset: Option<&str>) -> Movie {
    #[cfg(target_os = "macos")]
    {
        static KNOWN: std::sync::Mutex<Vec<(&str, Movie)>> = std::sync::Mutex::new(Vec::new());
        let Ok(preset) = self::preset(preset, "mov") else {
            return Movie::Plain;
        };
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, movie)) = known.iter().find(|(name, _)| *name == preset) {
            return *movie;
        }
        let Some(movie) = measured_movie(ctx, directory, preset) else {
            return Movie::Plain;
        };
        known.push((preset, movie));
        movie
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (ctx, directory, preset);
        Movie::Plain
    }
}

/// A decoder should turn a JPEG's full range into the limited one that most
/// encoders ask for. Intel Macs hand the full range on unchanged. The converter
/// saves that as limited, so 235 becomes 255, but HEVC as full range, which is
/// right, and ProRes with the right brightness and the matrix of BT.601. On Apple
/// silicon, macOS 15 and 26 save ProRes 255/219 times too bright.
#[cfg(target_os = "macos")]
fn measured_movie(ctx: &Context, directory: &Path, preset: &str) -> Option<Movie> {
    let film = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(".mov")
        .tempfile_in(directory)
        .ok()?;
    // Every pixel is 235 of 255, which is 218 in limited range.
    std::fs::write(
        film.path(),
        include_bytes!("../../../../assets/light-grey.mov"),
    )
    .ok()?;
    let go = &mut || ctx.cancel.check().is_ok();
    let unchanged = crate::avf::brightness(film.path(), go)? > 226;
    let prores = preset.contains("ProRes");
    if prores && unchanged {
        return Some(Movie::Bt601);
    }
    if !prores && !unchanged {
        return Some(Movie::Plain);
    }
    let ext = if prores { "mov" } else { "mp4" };
    let made = avconvert_range(ctx, film.path(), preset, ext, None, None).ok()?;
    if prores {
        return Some(if crate::avf::brightness(made.path(), go)? > 226 {
            Movie::Dark
        } else {
            Movie::Plain
        });
    }
    let says = super::video::header(made.path())?;
    Some(if super::video_colour::says_full_range(&says) {
        Movie::Plain
    } else {
        Movie::Limited
    })
}

fn avconvert(
    ctx: &Context,
    input: &Path,
    preset: &str,
    ext: &str,
    trim: bool,
) -> Result<tempfile::NamedTempFile, Error> {
    let o = ctx.options();
    // A copy the engine already trimmed must not be trimmed twice.
    let start = o.start.filter(|_| trim);
    let length = o
        .end
        .filter(|_| trim)
        .map(|end| end - o.start.unwrap_or(0.0));
    avconvert_range(ctx, input, preset, ext, start, length)
}

/// Apple's converter on `input`, from `start` seconds for `length` seconds.
pub(crate) fn avconvert_range(
    ctx: &Context,
    input: &Path,
    preset: &str,
    ext: &str,
    start: Option<f64>,
    length: Option<f64>,
) -> Result<tempfile::NamedTempFile, Error> {
    if !system_media_available() {
        return Err(Error::CodecUnavailable(
            "Video conversion uses the system video engine, available on macOS today.".into(),
        ));
    }
    let directory = std::fs::canonicalize(ctx.directory(input)?)?;
    let target = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(&format!(".{ext}"))
        .tempfile_in(&directory)?;
    let mut args: Vec<std::ffi::OsString> = vec![
        "--source".into(),
        input.as_os_str().to_owned(),
        "--preset".into(),
        preset.into(),
        "--output".into(),
        target.path().as_os_str().to_owned(),
        "--replace".into(),
    ];
    if let Some(start) = start {
        args.push("--start".into());
        args.push(format!("{start:.3}").into());
    }
    if let Some(length) = length {
        args.push("--duration".into());
        args.push(format!("{length:.3}").into());
    }
    let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    let outcome = run_tool("/usr/bin/avconvert", &refs, ctx.cancel);
    // avconvert can report success and leave the picture out. Never pass such
    // a file on.
    let has_picture = |p: &Path| mp4_info(p).is_ok_and(|i| !i.video_codec.is_empty());
    if preset != "PresetAppleM4A"
        && outcome.is_ok()
        && has_picture(input)
        && !has_picture(target.path())
    {
        return Err(Error::InvalidInput(
            "Apple's video converter saved this video without its picture, so nothing was kept. Save it as WebM or MKV instead, or install FFmpeg (for example `brew install ffmpeg`).".into(),
        ));
    }
    if outcome.is_err() {
        // Stopped part-way, avconvert leaves the safe-save file it was writing
        // (`<output>.sb-<id>`) beside the output. It is ours; remove it.
        remove_safe_save_leftovers(&directory, target.path());
    }
    outcome.map_err(|e| match e {
        Error::InvalidInput(reason) if preset != "PresetAppleM4A" => {
            Error::InvalidInput(avconvert_failure(input, preset, &reason))
        }
        other => other,
    })?;
    Ok(target)
}

/// Removes the `<output>.sb-*` files Apple's converter leaves when it is
/// stopped before it finishes. Only names that start with this run's own output
/// name are touched.
fn remove_safe_save_leftovers(directory: &Path, output: &Path) {
    let Some(name) = output.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let prefix = format!("{name}.sb-");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// What to tell a person when Apple's converter refuses a file. It says why it
/// stopped, not that the file is damaged: the converter reports the same thing
/// for a healthy HEVC file stored with the `hev1` tag, which it does not open.
fn avconvert_failure(input: &Path, preset: &str, reason: &str) -> String {
    let name = display_name(input);
    let reason = reason
        .strip_prefix("This file couldn't be processed. It may be damaged. (")
        .and_then(|r| r.strip_suffix(')'))
        .unwrap_or(reason);
    let codec = mp4_info(input).map(|i| i.video_codec).unwrap_or_default();
    if codec == "hev1" {
        return format!(
            "{name} holds HEVC video stored with the sample tag \"hev1\", which Apple's converter on this Mac does not open (it opens \"hvc1\"). The file is not necessarily damaged and other players may play it. Install FFmpeg (for example `brew install ffmpeg`) and Filewirl will convert it, or re-save it with the hvc1 tag (for example `ffmpeg -i in.mp4 -c copy -tag:v hvc1 out.mp4`) and convert that. Apple's message: {reason}"
        );
    }
    let kind = if codec.is_empty() {
        String::new()
    } else {
        format!(" ({codec} video)")
    };
    format!(
        "Apple's video converter on this Mac could not convert {name}{kind} with the {} setting, so Filewirl has no result for it. That does not prove the file is damaged: the converter does not open every variant of a codec. Try another size setting, or install FFmpeg (for example `brew install ffmpeg`) for another route. Apple's message: {reason}",
        preset.trim_start_matches("Preset")
    )
}

/// What decides whether Convert video runs on the engine or on Apple's converter.
struct Route {
    engine: bool,
    /// An HEVC or ProRes preset, which the bundled engine can't encode itself.
    special: bool,
    /// An FFmpeg installed on this computer encodes that preset.
    special_with_ffmpeg: bool,
    /// The bundled engine can write the target.
    writes: bool,
    system: bool,
    /// The bundled engine or an installed FFmpeg can write the target.
    writes_with_ffmpeg: bool,
    /// Crop, rotate, frame rate and the other settings only the engine applies.
    wants_settings: bool,
    /// Apple's converter can open every input.
    system_reads: bool,
}

fn engine_does_it(r: &Route) -> bool {
    if r.special {
        // Apple's converter has these presets; elsewhere, and for settings or
        // files Apple's can't take, an encoder on this computer does the work.
        return r.engine
            && (!r.system || (r.special_with_ffmpeg && (r.wants_settings || !r.system_reads)));
    }
    r.engine
        && (r.writes
            || !r.system
            || (r.writes_with_ffmpeg && (r.wants_settings || !r.system_reads)))
}

pub(crate) fn video_convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    validate(ctx)?;
    let to = ctx.target().unwrap_or_else(|| "mp4".into());
    let o = ctx.options();
    let special = super::video::special_preset(o.preset.as_deref());
    let special_with_ffmpeg =
        special && super::video::ffmpeg_writes_preset(o.preset.as_deref(), &to);
    // An engine without that format leaves it to macOS, which has its own
    // encoder for the same codec; elsewhere the engine explains the refusal.
    // Settings only the engine applies go to it (and to an FFmpeg installed
    // on this computer, which writes MP4 where the open engine cannot).
    let engine = media_engine();
    let writes = engine
        .as_deref()
        .is_some_and(|e| super::video::engine_video_outputs(e).contains(&to.as_str()));
    let writes_with_ffmpeg = engine
        .as_deref()
        .is_some_and(|e| super::video::writes_with_engine_or_ffmpeg(e, &to));
    let wants_settings = o.crop.is_some()
        || o.rotate.is_some()
        || o.flip.is_some()
        || o.fps.is_some()
        || o.video_bitrate.is_some()
        || o.target_bytes.is_some()
        || o.quality.is_some()
        || o.mute == Some(true)
        || o.aspect.is_some()
        || o.speed.is_some_and(|s| s != 1.0);
    // Apple's converter opens only MP4, MOV, M4V and 3GP; a WebM, MKV or AVI
    // needs the engine (with an installed FFmpeg writing the result).
    let system_reads = ctx
        .inputs()
        .iter()
        .all(|i| detect_format(i).is_ok_and(|f| VIDEO_READS.contains(&f.as_str())));
    if engine_does_it(&Route {
        engine: engine.is_some(),
        special,
        special_with_ffmpeg,
        writes,
        system: system_media_available(),
        writes_with_ffmpeg,
        wants_settings,
        system_reads,
    }) {
        return super::video::convert(ctx, done, &to);
    }
    // A WebM, MKV or AVI that Apple's converter cannot open, and any video with
    // settings it cannot apply, goes through the engine first: it writes a temporary Motion JPEG movie (applying trim,
    // crop, rotate, flip, shape, frame rate and mute), which Apple's converter
    // then saves as H.264 and AAC. `quality` and `video_bitrate` are Apple's
    // presets' business, so they are not applied on this route.
    let quality_or_bitrate =
        o.video_bitrate.is_some() || o.quality.is_some() || o.target_bytes.is_some();
    let engine_settings = o.crop.is_some()
        || o.rotate.is_some()
        || o.flip.is_some()
        || o.fps.is_some()
        || o.mute == Some(true)
        || o.aspect.is_some()
        || o.speed.is_some_and(|s| s != 1.0);
    let shifts = |input: &Path| needs_movie(ctx, input, o.preset.as_deref());
    let shifted = engine.is_some() && ctx.inputs().iter().any(|i| shifts(i));
    let bridge =
        engine.is_some() && (!system_reads || engine_settings || shifted) && !quality_or_bitrate;
    if wants_settings && !bridge {
        return Err(Error::CodecUnavailable(if engine.is_some() {
            // The engine is here; it just has no encoder for this container.
            format!(
                "This computer saves {} with Apple's video converter, which has no quality, bitrate or target size setting. Choose a size preset instead, save as WebM or MKV, or install FFmpeg.",
                to.to_uppercase()
            )
        } else {
            "Those video settings need Filewirl's media engine and, for MP4, MOV or M4V on a Mac, an installed FFmpeg too.".into()
        }));
    }
    if !VIDEO_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Video can be saved as MP4, MOV or M4V.".into(),
        ));
    }
    let preset = preset(ctx.options().preset.as_deref(), &to)?;
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("encoding", i, total);
        let format = detect_format(input)?;
        let mut copy = None;
        if !VIDEO_READS.contains(&format.as_str()) || engine_settings || (bridge && shifts(input)) {
            if !bridge {
                return Err(Error::CodecUnavailable(format!(
                    "{} is {}; the system video engine reads MP4, MOV and M4V.",
                    display_name(input),
                    format.to_uppercase()
                )));
            }
            copy = Some(super::video::movie_for_apple(ctx, input)?);
        }
        #[cfg(target_os = "macos")]
        let holder = match copy {
            None => super::system_video::relabelled(input, ctx.cancel)?,
            Some(_) => None,
        };
        let read = copy.as_ref().map_or(input.as_path(), |c| c.path());
        #[cfg(target_os = "macos")]
        let read = holder.as_ref().map_or(read, |h| h.path.as_path());
        let target = match avconvert(ctx, read, preset, &to, copy.is_none()) {
            Ok(target) => target,
            // Apple's converter refuses some files that are fine (HEVC stored as
            // hev1, for one). An FFmpeg installed on this computer can still do
            // that one, so it gets the chance before the person is told no.
            Err(Error::InvalidInput(_))
                if copy.is_none() && writes_with_ffmpeg && (!special || special_with_ffmpeg) =>
            {
                let request = super::FileToolRequest {
                    inputs: vec![input.clone()],
                    ..ctx.request.clone()
                };
                let inner = Context {
                    request: &request,
                    cancel: ctx.cancel,
                    progress: ctx.progress,
                };
                super::video::convert(&inner, done, &to)?;
                continue;
            }
            Err(e) => return Err(e),
        };
        drop(copy);
        super::video::note_dropped_tracks(ctx, done, input, &to);
        let info = mp4_info(target.path()).map_err(|_| Error::InvalidOutput)?;
        if info.seconds <= 0.0 {
            return Err(Error::InvalidOutput);
        }
        let name = if total == 1 {
            ctx.options().name.clone()
        } else {
            None
        };
        let name = name.or_else(|| {
            (super::extension(input) == to).then(|| format!("{} converted", stem(input)))
        });
        ctx.publish_stage(done, target, input, &to, name.as_deref())?;
    }
    ctx.step("encoding", total, total);
    Ok(())
}

/// Whether macOS's own M4A export can do what was asked: it trims, and
/// changes nothing else about the sound.
fn system_export_honours(o: &super::FileToolOptions) -> bool {
    o.speed.is_none()
        && o.loudness.is_none()
        && o.remove_silence != Some(true)
        && o.normalize != Some(true)
        && o.gain_db.is_none_or(|g| g == 0.0)
        && o.channels.is_none()
        && o.sample_rate.is_none()
        && o.fade_in.is_none_or(|f| f == 0.0)
        && o.fade_out.is_none_or(|f| f == 0.0)
}

/// An engine message without its `[reader @ 0x…]` prefix.
pub(crate) fn plain_reason(line: &str) -> &str {
    let mut rest = line.trim();
    while rest.starts_with('[')
        && let Some(end) = rest.find(']')
    {
        rest = rest[end + 1..].trim_start();
    }
    rest.trim_end_matches('.')
}

/// Whether a video certainly has no sound; false when that cannot be told.
pub fn silent(input: &Path) -> bool {
    match mp4_info(input) {
        Ok(info) => info.width > 0 && info.codec.is_empty() && info.sample_rate == 0,
        Err(_) => super::video::describe(input).is_some_and(|tracks| {
            !tracks.is_empty() && tracks.iter().all(|(label, _)| label != "Audio")
        }),
    }
}

/// Save a video's soundtrack as audio.
pub(crate) fn video_audio(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "m4a".into());
    // Pure-Rust decoding handles AAC, ALAC, MP3, FLAC and Vorbis tracks; the
    // media engine decodes others such as Opus (see `decodable`). Without it,
    // macOS can still export M4A itself.
    let engine = media_engine().is_some();
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        if silent(input) {
            return Err(Error::InvalidInput(format!(
                "{} has no sound to save.",
                display_name(input)
            )));
        }
        let plain = system_export_honours(ctx.options());
        if engine || open_audio(input).is_ok() || (plain && to == "m4a" && system_media_available())
        {
            continue;
        }
        return Err(Error::CodecUnavailable(format!(
            "The soundtrack of {} can't be decoded here.",
            display_name(input)
        )));
    }
    let mut sub = Vec::new();
    for input in ctx.inputs() {
        super::video::note_first_sound(done, input);
        if engine || open_audio(input).is_ok() {
            sub.push(input.clone());
            continue;
        }
        let target = avconvert(ctx, input, "PresetAppleM4A", "m4a", true)?;
        verify_audio(target.path(), ctx.cancel)?;
        let name = (ctx.inputs().len() == 1)
            .then(|| ctx.options().name.clone())
            .flatten();
        ctx.publish_stage(done, target, input, "m4a", name.as_deref())?;
        if ctx.options().bitrate.is_some() {
            done.notices.push(format!(
                "{}: macOS exported this soundtrack at its own quality.",
                display_name(input)
            ));
        }
    }
    if sub.is_empty() {
        return Ok(());
    }
    let request = super::FileToolRequest {
        inputs: sub,
        tool: "audio-convert".into(),
        ..ctx.request.clone()
    };
    let mut opts = request.options.clone();
    opts.to = Some(to);
    let request = super::FileToolRequest {
        options: opts,
        ..request
    };
    let inner = Context {
        request: &request,
        cancel: ctx.cancel,
        progress: ctx.progress,
    };
    audio_convert(&inner, done)
}

// Inspection ----------------------------------------------------------------------

/// Duration, size and codecs of MP4, MOV and M4V files from their boxes.
pub(crate) fn mp4_info(path: &Path) -> Result<MediaInfo, Error> {
    let mut file = crate::open_regular(path)?;
    let len = file.metadata()?.len();
    let mut pos = 0u64;
    let mut moov = None;
    while pos + 8 <= len {
        file.seek(SeekFrom::Start(pos))?;
        let mut h = [0u8; 16];
        file.read_exact(&mut h[..8])?;
        let mut size = u64::from(u32::from_be_bytes([h[0], h[1], h[2], h[3]]));
        let kind = [h[4], h[5], h[6], h[7]];
        let mut header = 8;
        if size == 1 {
            file.read_exact(&mut h[8..16])?;
            size = u64::from_be_bytes(h[8..16].try_into().unwrap());
            header = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < header || pos + size > len {
            break;
        }
        if &kind == b"moov" {
            if size > 256 * 1024 * 1024 {
                return Err(Error::InvalidInput(
                    "This movie's index is too large.".into(),
                ));
            }
            let mut body = vec![0u8; (size - header) as usize];
            file.read_exact(&mut body)?;
            moov = Some(body);
            break;
        }
        pos += size;
    }
    let moov =
        moov.ok_or_else(|| Error::InvalidInput("This movie has no index (moov box).".into()))?;
    let mut info = MediaInfo {
        seconds: 0.0,
        sample_rate: 0,
        channels: 0,
        codec: String::new(),
        width: 0,
        height: 0,
        video_codec: String::new(),
    };
    for (kind, body) in boxes(&moov) {
        match &kind {
            b"mvhd" if !body.is_empty() => {
                let (scale, duration) = if body[0] == 1 && body.len() >= 32 {
                    (
                        u32::from_be_bytes(body[20..24].try_into().unwrap()),
                        u64::from_be_bytes(body[24..32].try_into().unwrap()),
                    )
                } else if body.len() >= 20 {
                    (
                        u32::from_be_bytes(body[12..16].try_into().unwrap()),
                        u64::from(u32::from_be_bytes(body[16..20].try_into().unwrap())),
                    )
                } else {
                    (0, 0)
                };
                if scale > 0 {
                    info.seconds = duration as f64 / f64::from(scale);
                }
            }
            b"trak" => {
                let mut handler = [0u8; 4];
                let mut size = (0, 0);
                let mut codec = String::new();
                walk(body, &mut |k, b| match k {
                    b"tkhd" if b.len() >= 84 => {
                        let off = if b[0] == 1 { 88 } else { 76 };
                        if b.len() >= off + 8 {
                            size = (
                                u32::from_be_bytes(b[off..off + 4].try_into().unwrap()) >> 16,
                                u32::from_be_bytes(b[off + 4..off + 8].try_into().unwrap()) >> 16,
                            );
                        }
                    }
                    // QuickTime adds a second "data handler" box inside `minf`, which
                    // says nothing about what the track holds.
                    b"hdlr" if b.len() >= 12 && &b[4..8] != b"dhlr" => {
                        handler.copy_from_slice(&b[8..12])
                    }
                    b"stsd" if b.len() >= 16 => {
                        codec = String::from_utf8_lossy(&b[12..16]).trim().to_string()
                    }
                    _ => {}
                });
                if &handler == b"vide" {
                    info.width = size.0;
                    info.height = size.1;
                    info.video_codec = codec;
                } else if &handler == b"soun" {
                    info.codec = codec;
                }
            }
            _ => {}
        }
    }
    Ok(info)
}

fn boxes(data: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 <= data.len() {
        let size = u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        let kind: [u8; 4] = data[i + 4..i + 8].try_into().unwrap();
        if size < 8 || i + size > data.len() {
            break;
        }
        out.push((kind, &data[i + 8..i + size]));
        i += size;
    }
    out
}

fn walk(data: &[u8], f: &mut dyn FnMut(&[u8; 4], &[u8])) {
    for (kind, body) in boxes(data) {
        f(&kind, body);
        if matches!(&kind, b"mdia" | b"minf" | b"stbl" | b"edts" | b"dinf") {
            walk(body, f);
        }
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub(crate) fn inspect(path: &Path, format: &str, report: &mut FileReport) -> Result<(), Error> {
    if super::video::ENGINE_READS.contains(&format)
        && let Some(details) = super::video::describe(path)
    {
        report.details.extend(details);
        return Ok(());
    }
    // Without the engine, the MP4 family can still be read from its boxes.
    if VIDEO_READS.contains(&format)
        && let Ok(info) = mp4_info(path)
    {
        report
            .details
            .push(("Duration".into(), clock(info.seconds)));
        if info.width > 0 {
            report.details.push((
                "Video".into(),
                format!("{} × {} · {}", info.width, info.height, info.video_codec),
            ));
        }
        if !info.codec.is_empty() {
            report.details.push(("Audio".into(), info.codec));
        }
        return Ok(());
    }
    let mut d = open_partly(path)?;
    let seconds = match d.frames {
        Some(f) => f as f64 / f64::from(d.rate),
        None => {
            let mut frames = 0u64;
            while let Some(block) = d.next()? {
                frames += (block.len() / d.channels) as u64;
            }
            frames as f64 / f64::from(d.rate)
        }
    };
    report.details.push(("Duration".into(), clock(seconds)));
    if d.codec == "aac" && high_band::present(path) {
        let whole = format!("HE-AAC · {} Hz", d.rate * 2);
        report.details.push(("Audio".into(), whole));
        return Ok(());
    }
    report.details.push((
        "Audio".into(),
        format!(
            "{} · {} Hz · {}",
            d.codec.to_uppercase(),
            d.rate,
            match d.channels {
                1 => "mono".into(),
                2 => "stereo".into(),
                n => format!("{n} channels"),
            }
        ),
    ));
    Ok(())
}

/// At most `buckets` loudness peaks (0 to 255) across a whole soundtrack.
pub(crate) fn waveform(
    path: &Path,
    buckets: usize,
    cancel: &Cancellation,
) -> Result<Vec<u8>, Error> {
    let (from, _decoded) = decodable(path, cancel)?;
    let mut d = open_audio(&from)?;
    let mut fine = Vec::new();
    let (mut peak, mut count) = (0.0f32, 0usize);
    while let Some(block) = d.next()? {
        cancel.check()?;
        let block = block.to_vec();
        for frame in block.chunks(d.channels) {
            peak = frame.iter().fold(peak, |p, s| p.max(s.abs()));
            count += 1;
            if count == 2048 {
                fine.push(peak);
                (peak, count) = (0.0, 0);
            }
        }
    }
    if count > 0 {
        fine.push(peak);
    }
    let size = fine.len().div_ceil(buckets.max(1)).max(1);
    Ok(fine
        .chunks(size)
        .map(|c| (c.iter().copied().fold(0.0, f32::max).min(1.0) * 255.0) as u8)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// iPhone and other QuickTime movies name their data handler after the
    /// track's own, which once hid the picture.
    #[test]
    fn quicktime_data_handler_does_not_hide_the_picture() {
        let boxed = |kind: &[u8; 4], body: &[u8]| {
            let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            out
        };
        let hdlr = |component: &[u8; 4], kind: &[u8; 4]| {
            let mut body = vec![0u8; 4];
            body.extend_from_slice(component);
            body.extend_from_slice(kind);
            body.extend_from_slice(&[0; 12]);
            boxed(b"hdlr", &body)
        };
        let mut tkhd = vec![0u8; 84];
        tkhd[76..80].copy_from_slice(&(640u32 << 16).to_be_bytes());
        tkhd[80..84].copy_from_slice(&(360u32 << 16).to_be_bytes());
        let minf = boxed(b"minf", &hdlr(b"dhlr", b"url "));
        let mdia = boxed(b"mdia", &[hdlr(b"mhlr", b"vide"), minf].concat());
        let trak = boxed(b"trak", &[boxed(b"tkhd", &tkhd), mdia].concat());
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.mov");
        std::fs::write(&path, boxed(b"moov", &trak)).unwrap();
        let info = mp4_info(&path).unwrap();
        assert_eq!((info.width, info.height), (640, 360));
    }
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;

    fn tone(dir: &Path, name: &str, rate: u32, channels: u16, seconds: f32) -> PathBuf {
        let path = dir.join(name);
        let mut w = WavWriter::new(
            BufWriter::new(File::create(&path).unwrap()),
            rate,
            channels,
            16,
        )
        .unwrap();
        let frames = (rate as f32 * seconds) as usize;
        let mut s = Vec::new();
        for i in 0..frames {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5;
            for _ in 0..channels {
                s.push(v);
            }
        }
        w.write(&s).unwrap();
        w.finish().unwrap();
        path
    }
    fn wav_info(path: &Path) -> (u32, usize, f64, f32) {
        let mut d = open_audio(path).unwrap();
        let mut frames = 0;
        let mut peak = 0.0f32;
        while let Some(b) = d.next().unwrap() {
            peak = b.iter().fold(peak, |p, s| p.max(s.abs()));
            frames += b.len() / d.channels;
        }
        (d.rate, d.channels, frames as f64 / f64::from(d.rate), peak)
    }
    #[test]
    fn trims_resamples_mixes_and_normalises() {
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "tone.wav", 44_100, 2, 3.0);
        let opts = FileToolOptions {
            to: Some("wav".into()),
            start: Some(0.5),
            end: Some(2.5),
            sample_rate: Some(48_000),
            channels: Some(1),
            normalize: Some(true),
            fade_out: Some(0.2),
            ..Default::default()
        };
        let done = run(&request("audio-convert", vec![src.clone()], opts)).unwrap();
        let (rate, channels, seconds, peak) = wav_info(&done.outputs[0].path);
        assert_eq!((rate, channels), (48_000, 1));
        assert!((seconds - 2.0).abs() < 0.01, "{seconds}");
        assert!((peak - 0.891).abs() < 0.02, "{peak}");
        assert!(done.outputs[0].path.ends_with("tone converted.wav"));
    }
    #[test]
    fn saves_m4a_from_a_low_rate_recording() {
        if !system_audio_encoder_available("aac") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "low.wav", 8_000, 1, 1.0);
        let options = FileToolOptions {
            to: Some("m4a".into()),
            ..Default::default()
        };
        let done = run(&request("audio-convert", vec![src], options)).unwrap();
        assert!(done.outputs[0].path.extension().is_some_and(|e| e == "m4a"));
    }
    #[test]
    fn he_aac_is_read_whole_or_refused() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/he-aac");
        for plain in ["plain.aac", "plain-22050.aac"] {
            assert!(!high_band::present(&folder.join(plain)), "{plain}");
            assert!(open_audio(&folder.join(plain)).is_ok(), "{plain}");
        }
        for name in ["v1.aac", "v2.aac", "v1.m4a"] {
            let path = folder.join(name);
            assert!(high_band::present(&path), "{name}");
            match decodable(&path, &Cancellation::default()) {
                Ok((read, _guard)) => {
                    let mut d = open_audio(&read).unwrap();
                    let (mut last, mut steep, mut all) = (0.0, 0.0f64, 0.0f64);
                    while let Some(block) = d.next().unwrap() {
                        for frame in block.chunks(2) {
                            steep += f64::from(frame[0] - last).powi(2);
                            all += f64::from(frame[0]).powi(2);
                            last = frame[0];
                        }
                    }
                    assert_eq!((d.rate, d.channels), (44_100, 2), "{name}");
                    // Without the tones above 11 kHz the wave changes far more slowly.
                    println!("{name}: steepness {:.3}", steep / all);
                    assert!(steep / all > 0.2, "{name}: {}", steep / all);
                }
                Err(e) => {
                    assert!(!system_media_available(), "{name}: {e}");
                    assert!(e.to_string().contains("HE-AAC"), "{name}: {e}");
                }
            }
        }
    }

    #[test]
    fn m4a_keeps_the_sample_rate_at_low_bitrates() {
        // Apple's encoder, left alone, wrote 64 kbps stereo at 32 kHz and
        // 32 kbps at 12 kHz, with no word to the person.
        if !system_audio_encoder_available("aac") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "cd.wav", 44_100, 2, 2.0);
        for (kbps, notice) in [(64, false), (128, false), (32, true)] {
            let done = run(&request(
                "audio-convert",
                vec![src.clone()],
                FileToolOptions {
                    to: Some("m4a".into()),
                    bitrate: Some(kbps),
                    ..Default::default()
                },
            ))
            .unwrap();
            let (rate, channels, _, _) = wav_info(&done.outputs[0].path);
            assert_eq!((rate, channels), (44_100, 2), "{kbps} kbps");
            assert_eq!(
                !done.notices.is_empty(),
                notice,
                "{kbps} kbps: {:?}",
                done.notices
            );
        }
    }
    #[test]
    fn aac_above_48_khz_says_it_was_lowered() {
        if !system_audio_encoder_available("aac") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "hi.wav", 96_000, 2, 1.0);
        let done = run(&request(
            "audio-convert",
            vec![src],
            FileToolOptions {
                to: Some("m4a".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let (rate, _, _, _) = wav_info(&done.outputs[0].path);
        assert_eq!(rate, 48_000);
        assert!(
            done.notices.iter().any(|n| n.contains("48 kHz")),
            "{:?}",
            done.notices
        );
    }
    #[test]
    fn m4a_decodes_without_the_encoders_priming_and_padding() {
        // afconvert's file starts with 2,112 frames of priming and ends with
        // padding; its iTunSMPB tag says how long the recording really is.
        if !system_audio_encoder_available("aac") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "two.wav", 44_100, 2, 2.0);
        let done = run(&request(
            "audio-convert",
            vec![src],
            FileToolOptions {
                to: Some("m4a".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let mut d = open_audio(&done.outputs[0].path).unwrap();
        assert_eq!(d.frames, Some(88_200));
        let mut frames = 0;
        while let Some(b) = d.next().unwrap() {
            frames += b.len() / d.channels;
        }
        assert_eq!(frames, 88_200);
    }
    #[test]
    fn convert_video_routes_to_the_engine_when_apple_cannot_read_the_input() {
        let base = Route {
            engine: true,
            special: false,
            special_with_ffmpeg: false,
            writes: false,
            system: true,
            writes_with_ffmpeg: true,
            wants_settings: false,
            system_reads: true,
        };
        // An MP4 to MP4 with no settings stays with Apple's converter.
        assert!(!engine_does_it(&Route { ..base }));
        // WebM or MKV in, MP4 out: with an installed FFmpeg the engine does it
        // (this used to be refused with "the system video engine reads MP4").
        assert!(engine_does_it(&Route {
            system_reads: false,
            ..base
        }));
        // Without an FFmpeg that writes MP4 there is no engine route.
        assert!(!engine_does_it(&Route {
            system_reads: false,
            writes_with_ffmpeg: false,
            ..base
        }));
        // Settings only the engine applies.
        assert!(engine_does_it(&Route {
            wants_settings: true,
            ..base
        }));
        // Apple-only presets and a missing engine never use it.
        assert!(!engine_does_it(&Route {
            special: true,
            special_with_ffmpeg: false,
            system_reads: false,
            ..base
        }));
        assert!(!engine_does_it(&Route {
            engine: false,
            system_reads: false,
            ..base
        }));
        // No Apple converter (Windows, Linux): the engine does everything.
        assert!(engine_does_it(&Route {
            system: false,
            ..base
        }));
    }
    fn zero_crossing_hz(samples: &[f32], channel: usize, channels: usize, rate: u32) -> f64 {
        let ch: Vec<f32> = samples
            .iter()
            .skip(channel)
            .step_by(channels)
            .copied()
            .collect();
        let crossings = ch
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        crossings as f64 / 2.0 / (ch.len() as f64 / f64::from(rate))
    }

    /// Stereo libvorbis files (440 Hz left, 660 Hz right) decode with each
    /// channel intact in Ogg and in Matroska, and a lossy track is not given
    /// the 24-bit depth a container may declare. FFmpeg's decoder garbles the
    /// second channel of streams from its own experimental Vorbis encoder, so
    /// the fixture comes from libvorbis; see `tests/fixtures/vorbis/README.md`.
    #[test]
    fn vorbis_stereo_keeps_both_channels_in_ogg_and_matroska() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vorbis");
        for (name, frames) in [
            ("vorbis-stereo.ogg", 88_200..=88_200),
            ("vorbis-stereo.mkv", 88_200..=88_700),
        ] {
            let mut d = open_audio(&folder.join(name)).unwrap();
            assert_eq!((d.channels, d.rate, d.bits), (2, 44_100, 16), "{name}");
            let mut all = Vec::new();
            while let Some(block) = d.next().unwrap() {
                all.extend_from_slice(block);
            }
            assert!(
                frames.contains(&(all.len() / 2)),
                "{name}: {} frames",
                all.len() / 2
            );
            let left = zero_crossing_hz(&all, 0, 2, 44_100);
            let right = zero_crossing_hz(&all, 1, 2, 44_100);
            assert!((left - 440.0).abs() < 6.0, "{name} left {left}");
            assert!((right - 660.0).abs() < 6.0, "{name} right {right}");
            let peak = all.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            assert!(peak > 0.04, "{name} peak {peak}");
        }
    }

    #[test]
    fn opus_is_written_with_constrained_vbr_so_the_rate_is_held() {
        let args = engine_args("opus", 16, Some(64), "aac");
        let at = args.iter().position(|a| a == "-vbr").expect("-vbr is set");
        assert_eq!(args[at + 1], "constrained");
        assert!(args.windows(2).any(|w| w == ["-b:a", "64k"]));
    }

    /// Apple's converter says the same thing for a healthy HEVC file tagged
    /// `hev1` as for a broken one; Filewirl must not call the file damaged.
    #[test]
    fn safe_save_leftovers_of_a_stopped_converter_are_removed_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join(".filewirl-abc.mp4");
        let leftover = dir.path().join(".filewirl-abc.mp4.sb-1234-xyz");
        let other_run = dir.path().join(".filewirl-def.mp4.sb-5678-xyz");
        let unrelated = dir.path().join("movie.mp4.sb-keep");
        for f in [&output, &leftover, &other_run, &unrelated] {
            std::fs::write(f, b"x").unwrap();
        }
        remove_safe_save_leftovers(dir.path(), &output);
        assert!(!leftover.exists());
        assert!(output.exists() && other_run.exists() && unrelated.exists());
    }

    #[test]
    fn avconvert_failure_names_the_hev1_tag_and_does_not_blame_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codecs/hevc-aac.mp4");
        let mut bytes = std::fs::read(fixture).unwrap();
        let at = bytes
            .windows(4)
            .position(|w| w == b"hvc1")
            .expect("the fixture is hvc1");
        bytes[at..at + 4].copy_from_slice(b"hev1");
        let hev1 = folder.path().join("camera.mp4");
        std::fs::write(&hev1, bytes).unwrap();
        let text = avconvert_failure(
            &hev1,
            "Preset1920x1080",
            "This file couldn't be processed. It may be damaged. (avconvert:  invalid configuration (preset name Preset1920x1080) with file:///x.mp4)",
        );
        assert!(
            text.contains("hev1") && text.contains("hvc1") && text.contains("FFmpeg"),
            "{text}"
        );
        assert!(text.contains("not necessarily damaged"), "{text}");
        assert!(!text.contains("It may be damaged"), "{text}");
        assert!(
            text.contains("invalid configuration"),
            "keeps Apple's own words: {text}"
        );
        // Another codec: the cause is unknown, so it says so instead of blaming the file.
        let h264 = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codecs/h264-aac.mp4");
        let text = avconvert_failure(&h264, "PresetMediumQuality", "stopped");
        assert!(
            text.contains("avc1 video") && text.contains("does not prove the file is damaged"),
            "{text}"
        );
        assert!(
            text.contains("MediumQuality") && !text.contains("PresetMedium"),
            "{text}"
        );
    }

    #[test]
    fn negative_or_non_numeric_times_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let a = tone(dir.path(), "a.wav", 8_000, 1, 1.0);
        for (start, end) in [
            (Some(-1.0), None),
            (None, Some(-2.0)),
            (Some(f64::NAN), None),
        ] {
            let result = run(&request(
                "audio-convert",
                vec![a.clone()],
                FileToolOptions {
                    to: Some("wav".into()),
                    start,
                    end,
                    ..Default::default()
                },
            ));
            assert!(
                matches!(result, Err(Error::InvalidOptions(_))),
                "{start:?} {end:?}"
            );
        }
    }
    #[test]
    fn merges_files_of_different_rates() {
        let dir = tempfile::tempdir().unwrap();
        let a = tone(dir.path(), "a.wav", 44_100, 1, 1.0);
        let b = tone(dir.path(), "b.wav", 22_050, 2, 0.5);
        let done = run(&request(
            "audio-merge",
            vec![a, b],
            FileToolOptions {
                to: Some("wav".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let (rate, channels, seconds, _) = wav_info(&done.outputs[0].path);
        assert_eq!((rate, channels), (44_100, 1));
        assert!((seconds - 1.5).abs() < 0.01, "{seconds}");
    }
    #[test]
    fn rejects_bad_settings_and_unavailable_formats() {
        let dir = tempfile::tempdir().unwrap();
        let a = tone(dir.path(), "a.wav", 8_000, 1, 0.1);
        // MP3 needs the media engine; Ogg output is not offered at all.
        for to in ["mp3", "ogg"] {
            if to == "mp3" && media_engine().is_some() {
                continue;
            }
            assert!(
                run(&request(
                    "audio-convert",
                    vec![a.clone()],
                    FileToolOptions {
                        to: Some(to.into()),
                        ..Default::default()
                    }
                ))
                .is_err()
            );
        }
        assert!(
            run(&request(
                "audio-convert",
                vec![a.clone()],
                FileToolOptions {
                    to: Some("wav".into()),
                    start: Some(2.0),
                    end: Some(1.0),
                    ..Default::default()
                }
            ))
            .is_err()
        );
        assert!(
            run(&request(
                "audio-convert",
                vec![a],
                FileToolOptions {
                    to: Some("wav".into()),
                    gain_db: Some(99.0),
                    ..Default::default()
                }
            ))
            .is_err()
        );
    }
    /// Every sample of a file, as the decoder returns it.
    fn samples(path: &Path) -> Vec<f32> {
        let mut d = open_audio(path).unwrap();
        let mut all = Vec::new();
        while let Some(block) = d.next().unwrap() {
            all.extend_from_slice(block);
        }
        all
    }

    #[test]
    fn flac_is_lossless_on_every_platform() {
        let dir = tempfile::tempdir().unwrap();
        // Lengths around the block size, mono and stereo.
        for (name, rate, channels, seconds) in [
            ("a.wav", 44_100, 2, 1.0),
            ("b.wav", 48_000, 1, 0.3),
            ("c.wav", 96_000, 2, 0.01),
        ] {
            let src = tone(dir.path(), name, rate, channels, seconds);
            let done = run(&request(
                "audio-convert",
                vec![src.clone()],
                FileToolOptions {
                    to: Some("flac".into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            assert_eq!(out.extension().unwrap(), "flac");
            assert_eq!(&std::fs::read(out).unwrap()[..4], b"fLaC");
            assert_eq!(samples(out), samples(&src), "{name}");
        }
    }

    #[test]
    fn soundtrack_extraction_to_flac_needs_no_system_encoder() {
        let dir = tempfile::tempdir().unwrap();
        // A WAV stands in for a container whose audio the built-in decoder reads.
        let src = tone(dir.path(), "clip.wav", 44_100, 2, 0.5);
        let done = run(&request(
            "video-audio",
            vec![src.clone()],
            FileToolOptions {
                to: Some("flac".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(samples(&done.outputs[0].path), samples(&src));
    }

    #[test]
    fn a_video_without_sound_is_not_called_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let clips = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codecs");
        let silent = dir.path().join("silent.mp4");
        std::fs::copy(clips.join("h264-1080.mp4"), &silent).unwrap();
        let options = FileToolOptions {
            to: Some("wav".into()),
            ..Default::default()
        };
        let error = run(&request("video-audio", vec![silent], options)).unwrap_err();
        assert_eq!(error.to_string(), "silent.mp4 has no sound to save.");
        assert!(!super::silent(&clips.join("h264-aac.mp4")));
    }

    #[test]
    fn media_engine_formats_when_available() {
        if media_engine().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        // Names that would be taken for an option or a protocol without `file:`.
        // Windows has no colons in file names (one opens an NTFS data stream).
        let name = if cfg!(windows) {
            "-y concat [1] été.wav"
        } else {
            "-y concat:été.wav"
        };
        let src = tone(dir.path(), name, 44_100, 2, 1.0);
        for to in ["mp3", "opus"] {
            let done = run(&request(
                "audio-convert",
                vec![src.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    bitrate: Some(96),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            assert_eq!(out.extension().unwrap(), to);
            let size = std::fs::metadata(out).unwrap().len();
            // About 96 kbit/s for one second.
            assert!((4_000..30_000).contains(&size), "{to} {size}");
        }
    }

    #[test]
    fn open_profile_video_writes_open_formats_only() {
        let Some(engine) = media_engine() else {
            return;
        };
        if engine_encoders(&engine).contains(&"mpeg4".into()) {
            return;
        }
        use crate::files::video_outputs_with;
        let outputs = video_outputs_with(Some(&engine));
        assert!(["webm", "mkv", "gif"].iter().all(|f| outputs.contains(f)));
        // MP4 comes from the system's own converter or from an FFmpeg the
        // person installed that can write it; nothing else offers it.
        let installed =
            crate::files::system_video::system_ffmpeg().is_some_and(|f| f.writes("mp4"));
        // On Windows the engine itself carries the wrapper for Windows' encoder.
        let in_engine = crate::files::system_video::pick_h264(&engine_encoders(&engine)).is_some();
        let offered = system_media_available() || installed || in_engine;
        assert_eq!(outputs.contains(&"mp4"), offered);
        let dir = tempfile::tempdir().unwrap();
        for i in 0..30u32 {
            image::RgbImage::from_fn(160, 120, |x, y| {
                image::Rgb([(x + i * 4) as u8, y as u8, 90])
            })
            .save(dir.path().join(format!("f{i:02}.png")))
            .unwrap();
        }
        let source = dir.path().join("clip.webm");
        let status = engine_command()
            .unwrap()
            .args(["-v", "error", "-framerate", "15", "-i"])
            .arg(dir.path().join("f%02d.png"))
            .args(["-c:v", "libvpx-vp9"])
            .arg(&source)
            .status()
            .unwrap();
        assert!(status.success());
        let make = |to: &str| {
            run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    name: Some(format!("made-{to}")),
                    ..Default::default()
                },
            ))
        };
        for to in ["webm", "mkv", "gif"] {
            make(to).unwrap_or_else(|e| panic!("{to}: {e}"));
        }
        // Refused outright, not swapped for another codec.
        if !offered {
            assert!(matches!(make("mp4"), Err(Error::CodecUnavailable(_))));
        }
    }

    #[test]
    fn video_tools_when_the_engine_is_available() {
        if media_engine().is_none() {
            return;
        }
        // The open profile has no MPEG-4 to make this source with.
        if !engine_encoders(&media_engine().unwrap()).contains(&"mpeg4".into()) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        for i in 0..30u32 {
            image::RgbImage::from_fn(160, 120, |x, y| {
                image::Rgb([(x + i * 4) as u8, y as u8, 90])
            })
            .save(dir.path().join(format!("f{i:02}.png")))
            .unwrap();
        }
        let source = dir.path().join("clip 100%.mp4");
        let status = engine_command()
            .unwrap()
            .args(["-v", "error", "-framerate", "15", "-i"])
            .arg(dir.path().join("f%02d.png"))
            .args(["-c:v", "mpeg4", "-q:v", "3"])
            .arg(&source)
            .status()
            .unwrap();
        assert!(status.success());
        let make = |tool: &str, options: FileToolOptions| {
            run(&request(tool, vec![source.clone()], options))
                .unwrap_or_else(|e| panic!("{tool}: {e}"))
                .outputs[0]
                .path
                .clone()
        };
        for to in ["mp4", "webm", "mkv", "gif"] {
            let out = make(
                "video-convert",
                FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                },
            );
            assert_eq!(out.extension().unwrap(), to);
            if to != "gif" {
                let report = crate::files::inspect_file(&out, &Cancellation::default()).unwrap();
                let value = |name: &str| report.details.iter().find(|d| d.0 == name);
                assert!(
                    value("Video").unwrap().1.starts_with("160 × 120"),
                    "{report:?}"
                );
                assert!(value("Duration").is_some() && value("Frame rate").is_some());
            }
        }
        // Crop, turn, shrink, trim and mute together; the result has that size.
        let out = make(
            "video-convert",
            FileToolOptions {
                to: Some("mp4".into()),
                crop: Some(vec![0, 20, 0, 20]),
                rotate: Some(90),
                preset: Some("480p".into()),
                start: Some(0.5),
                end: Some(1.5),
                mute: Some(true),
                name: Some("turned".into()),
                ..Default::default()
            },
        );
        let info = mp4_info(&out).unwrap();
        assert_eq!((info.width, info.height), (120, 120));
        assert!((info.seconds - 1.0).abs() < 0.2, "{}", info.seconds);
        let thumbnail = make(
            "video-frames",
            FileToolOptions {
                to: Some("png".into()),
                start: Some(1.0),
                ..Default::default()
            },
        );
        assert_eq!(image::image_dimensions(&thumbnail).unwrap(), (160, 120));
        let folder = make(
            "video-frames",
            FileToolOptions {
                to: Some("jpg".into()),
                fps: Some(5.0),
                ..Default::default()
            },
        );
        let count = std::fs::read_dir(folder).unwrap().count();
        assert!((9..=11).contains(&count), "{count}");
        assert!(
            run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    rotate: Some(45),
                    ..Default::default()
                },
            ))
            .is_err()
        );
    }

    /// A silent Motion-JPEG AVI; the engine reads AVI but can't write it.
    fn avi(path: &Path, frames: u32, rate: u32) {
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 48, image::Rgb([60, 40, 90]))
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        let mut jpeg = jpeg.into_inner();
        if jpeg.len() % 2 == 1 {
            jpeg.push(0);
        }
        let chunk =
            |id: &[u8], body: &[u8]| [id, &(body.len() as u32).to_le_bytes(), body].concat();
        let list = |id: &[u8], kind: &[u8], body: &[u8]| chunk(id, &[kind, body].concat());
        let words = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        let size = jpeg.len() as u32;
        let avih = words(&[
            1_000_000 / rate,
            0,
            0,
            0,
            frames,
            0,
            1,
            size,
            64,
            48,
            0,
            0,
            0,
            0,
        ]);
        let mut strh = b"vidsMJPG".to_vec();
        strh.extend(words(&[0, 0, 0, 1, rate, 0, frames, size, 0, 0, 0, 0]));
        let mut strf = words(&[40, 64, 48, 0x0018_0001]);
        strf.extend(b"MJPG");
        strf.extend(words(&[64 * 48 * 3, 0, 0, 0, 0]));
        let strl = [chunk(b"strh", &strh), chunk(b"strf", &strf)].concat();
        let hdrl = [chunk(b"avih", &avih), list(b"LIST", b"strl", &strl)].concat();
        let movi: Vec<u8> = (0..frames).flat_map(|_| chunk(b"00dc", &jpeg)).collect();
        let body = [list(b"LIST", b"hdrl", &hdrl), list(b"LIST", b"movi", &movi)].concat();
        std::fs::write(path, list(b"RIFF", b"AVI ", &body)).unwrap();
    }

    /// On a Mac, Apple's converter reads only MP4, MOV and M4V. A WebM, MKV or
    /// AVI reaches MP4 through a temporary Motion JPEG movie made by the
    /// engine, with the engine's own settings (crop, rotate, mute) applied on
    /// the way, and splits and joins to MP4 work from the same route.
    #[test]
    fn webm_mkv_and_avi_become_mp4_through_the_system_converter() {
        if media_engine().is_none() || !system_media_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        for i in 0..10u8 {
            image::RgbImage::from_pixel(64, 48, image::Rgb([i * 20, 40, 90]))
                .save(dir.path().join(format!("f{i:02}.png")))
                .unwrap();
        }
        let sound = tone(dir.path(), "sound.wav", 48_000, 2, 2.0);
        let mut sources = Vec::new();
        for ext in ["webm", "mkv", "avi"] {
            let source = dir.path().join(format!("clip.{ext}"));
            if ext == "avi" {
                avi(&source, 10, 5);
            } else {
                let status = engine_command()
                    .unwrap()
                    .args(["-v", "error", "-framerate", "5", "-i"])
                    .arg(dir.path().join("f%02d.png"))
                    .arg("-i")
                    .arg(&sound)
                    .args(["-c:v", "libvpx-vp9", "-c:a", "libopus"])
                    .arg(&source)
                    .status()
                    .unwrap();
                assert!(status.success(), "{ext}");
            }
            sources.push(source);
        }
        let leftovers = |dir: &Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with(".filewirl"))
                .count()
        };
        for source in &sources {
            let done = run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    to: Some("mp4".into()),
                    ..Default::default()
                },
            ))
            .unwrap_or_else(|e| panic!("{}: {e}", source.display()));
            let info = mp4_info(&done.outputs[0].path).unwrap();
            assert_eq!(info.video_codec, "avc1", "{}", source.display());
            assert!(
                (info.seconds - 2.0).abs() < 0.4,
                "{}: {}",
                source.display(),
                info.seconds
            );
        }
        assert_eq!(
            leftovers(dir.path()),
            0,
            "no temporary movie is left behind"
        );
        // The engine's settings apply on this route.
        let done = run(&request(
            "video-convert",
            vec![sources[0].clone()],
            FileToolOptions {
                to: Some("mp4".into()),
                crop: Some(vec![4, 4, 8, 8]),
                rotate: Some(90),
                mute: Some(true),
                ..Default::default()
            },
        ))
        .unwrap();
        let info = mp4_info(&done.outputs.last().unwrap().path).unwrap();
        assert_eq!(
            (info.width, info.height),
            (36, 52),
            "cropped to 52x36, then turned"
        );
        assert!(info.codec.is_empty(), "muted: {}", info.codec);
        // Quality and bitrate cannot be applied by Apple's converter: refused, said so.
        let bitrate = run(&request(
            "video-convert",
            vec![sources[0].clone()],
            FileToolOptions {
                to: Some("mp4".into()),
                video_bitrate: Some(500),
                ..Default::default()
            },
        ));
        if crate::files::system_video::system_ffmpeg().is_none() {
            let error = bitrate.unwrap_err().to_string();
            assert!(
                error.contains("Apple's video converter") && error.contains("no quality, bitrate"),
                "{error}"
            );
        }
        // Splitting and joining to MP4.
        let parts = run(&request(
            "video-split",
            vec![sources[0].clone()],
            FileToolOptions {
                to: Some("mp4".into()),
                segment: Some(1.0),
                ..Default::default()
            },
        ))
        .unwrap();
        assert!(parts.outputs[0].directory);
        let made = std::fs::read_dir(&parts.outputs[0].path).unwrap().count();
        assert_eq!(made, 2, "2 s in 1 s parts");
        let joined = run(&request(
            "video-merge",
            vec![sources[0].clone(), sources[1].clone()],
            FileToolOptions {
                to: Some("mp4".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let info = mp4_info(&joined.outputs[0].path).unwrap();
        assert!((info.seconds - 4.0).abs() < 0.5, "{}", info.seconds);
        assert_eq!(
            leftovers(dir.path()),
            0,
            "no temporary movie is left behind"
        );
    }

    #[test]
    fn opus_soundtracks_and_progress_for_other_containers() {
        if media_engine().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        for i in 0..10u8 {
            image::RgbImage::from_pixel(64, 48, image::Rgb([i * 20, 40, 90]))
                .save(dir.path().join(format!("f{i:02}.png")))
                .unwrap();
        }
        let sound = tone(dir.path(), "sound.wav", 48_000, 2, 2.0);
        for ext in ["webm", "mkv", "avi"] {
            let source = dir.path().join(format!("clip.{ext}"));
            if ext == "avi" {
                avi(&source, 10, 5);
            } else {
                let status = engine_command()
                    .unwrap()
                    .args(["-v", "error", "-framerate", "5", "-i"])
                    .arg(dir.path().join("f%02d.png"))
                    .arg("-i")
                    .arg(&sound)
                    // Codecs every engine profile writes.
                    .args(["-c:v", "libvpx-vp9", "-c:a", "libopus"])
                    .arg(&source)
                    .status()
                    .unwrap();
                assert!(status.success(), "{ext}");
            }

            // The length and height drive the progress percentage and bitrate.
            let (seconds, lines) = crate::files::video::source(&source);
            assert!((1.5..2.5).contains(&seconds), "{ext} {seconds}");
            assert_eq!(lines, 48, "{ext}");
            run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    to: Some("webm".into()),
                    name: Some(format!("{ext} converted")),
                    ..Default::default()
                },
            ))
            .unwrap_or_else(|e| panic!("{ext}: {e}"));

            // Stills and waveforms for the preview.
            let preview =
                crate::files::media_preview(&source, Some(1.0), true, &Cancellation::default())
                    .unwrap();
            assert!(preview.seconds.is_some_and(|s| s > 1.5), "{ext}");
            assert!(preview.frame.is_some(), "{ext}");
            if ext == "avi" {
                assert!(preview.peaks.is_empty());
                continue;
            }
            assert!(preview.peaks.iter().any(|p| *p > 100), "{ext}");

            // WebM and MKV carry Opus here, which only the engine decodes.
            assert!(open_audio(&source).is_err(), "{ext}");
            let done = run(&request(
                "video-audio",
                vec![source],
                FileToolOptions {
                    to: Some("wav".into()),
                    name: Some(format!("{ext} sound")),
                    ..Default::default()
                },
            ))
            .unwrap_or_else(|e| panic!("{ext}: {e}"));
            let (rate, channels, seconds, peak) = wav_info(&done.outputs[0].path);
            assert_eq!((rate, channels), (48_000, 2), "{ext}");
            assert!((seconds - 2.0).abs() < 0.1 && peak > 0.3, "{ext} {seconds}");
        }
    }

    #[test]
    fn system_encoders_when_available() {
        if !system_media_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = tone(dir.path(), "tone.wav", 44_100, 2, 1.0);
        for to in ["m4a", "alac", "aiff", "caf", "aac"] {
            if matches!(to, "m4a" | "aac" | "alac")
                && !system_audio_encoder_available(if to == "alac" { "alac" } else { "aac" })
            {
                continue;
            }
            let done = run(&request(
                "audio-convert",
                vec![src.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            assert_eq!(
                done.outputs[0].path.extension().unwrap(),
                extension_for(to),
                "{to}"
            );
            let (rate, _, seconds, _) = wav_info(&done.outputs[0].path);
            assert_eq!(rate, 44_100, "{to}");
            // AAC adds encoder priming and padding frames.
            let slack = if matches!(to, "m4a" | "aac") {
                0.12
            } else {
                0.01
            };
            assert!((seconds - 1.0).abs() < slack, "{to} {seconds}");
        }
    }

    #[test]
    fn advertised_system_audio_formats_have_working_encoders() {
        if !system_media_available() {
            return;
        }
        let outputs = available_audio_outputs();
        for (format, encoder) in [("m4a", "aac"), ("aac", "aac"), ("alac", "alac")] {
            if outputs.contains(&format) {
                assert!(
                    system_audio_encoder_available(encoder) || audio_encoder(format).is_ok(),
                    "{format}"
                );
            } else {
                assert!(!system_audio_encoder_available(encoder), "{format}");
            }
        }
    }
}

#[cfg(test)]
mod system_export_tests {
    use super::system_export_honours;
    use crate::files::FileToolOptions;

    #[test]
    fn the_system_export_is_used_only_when_it_can_do_what_was_asked() {
        let ok = FileToolOptions {
            start: Some(1.0),
            bitrate: Some(256),
            ..Default::default()
        };
        assert!(system_export_honours(&ok));
        for asked in [
            FileToolOptions {
                gain_db: Some(3.0),
                ..ok.clone()
            },
            FileToolOptions {
                channels: Some(1),
                ..ok.clone()
            },
            FileToolOptions {
                normalize: Some(true),
                ..ok.clone()
            },
            FileToolOptions {
                fade_out: Some(1.0),
                ..ok.clone()
            },
        ] {
            assert!(!system_export_honours(&asked));
        }
    }
    #[test]
    fn loudness_is_measured_on_the_saved_part_and_surrounds_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        let file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        let mut wav = super::WavWriter::new(file, 8000, 1, 16).unwrap();
        wav.write(&vec![0.9; 8000]).unwrap();
        wav.write(&vec![0.25; 8000]).unwrap();
        wav.finish().unwrap();
        let cancel = crate::Cancellation::default();
        let (frames, peak) = super::measure(&path, Some(1.0), None, None, &cancel).unwrap();
        assert_eq!(frames, 16000);
        assert!((peak - 0.25).abs() < 0.001, "{peak}");

        let mut out = Vec::new();
        super::mix(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0], 6, 2, &mut out);
        assert!((out[0] - 0.707).abs() < 0.001 && out[1] == 0.0);
    }
}

#[cfg(all(test, unix))]
mod pipe_tests {
    use super::*;

    /// The file is fine: nobody should be told it may be damaged.
    #[test]
    fn a_tool_ended_for_memory_is_not_blamed_on_the_file() {
        let args = ["-c", "kill -9 $$"].map(std::ffi::OsStr::new);
        let error = run_tool("/bin/sh", &args, &Cancellation::default()).unwrap_err();
        assert!(matches!(error, Error::OutOfMemory), "{error}");
    }

    #[test]
    fn a_tool_that_reports_a_lot_of_errors_still_finishes() {
        let cancel = std::sync::Arc::new(Cancellation::default());
        let watchdog = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            watchdog.cancel();
        });
        let args = [
            "-c",
            "echo first >&2; head -c 1000000 /dev/zero >&2; exit 1",
        ]
        .map(std::ffi::OsStr::new);
        let error = run_tool("/bin/sh", &args, &cancel).unwrap_err().to_string();
        assert!(error.contains("first"), "{error}");
    }
}
