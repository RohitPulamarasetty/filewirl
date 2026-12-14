//! Video through Filewirl's media engine: convert, compress, trim, resize,
//! crop, rotate, flip, GIF, thumbnails and frames. Every filter value is a
//! validated number, so nothing typed by a person reaches the engine's syntax.
use super::media::{engine_decoders, engine_encoders, media_engine, mp4_info, run_program};
use super::system_video::{
    self, SystemFfmpeg, clean_command, pick_aac, pick_h264, streams, system_ffmpeg,
};
use super::{Context, FileToolCompleted, display_name, stem};
use crate::Error;
use image::AnimationDecoder;
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

pub(crate) const ENGINE_READS: &[&str] = &["mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi"];
pub(crate) const ENGINE_WRITES: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv", "gif"];
pub(crate) const JOIN_WRITES: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv"];
pub(crate) const FRAME_WRITES: &[&str] = &["jpg", "png"];
/// The most pictures one "every frame" run writes.
const MAX_FRAMES: u32 = 3000;

#[derive(Clone, Copy, PartialEq)]
enum Quality {
    Smaller,
    Balanced,
    High,
}

struct Plan {
    height: Option<u32>,
    quality: Quality,
}

/// The size menu is shared with the macOS system presets.
fn plan(preset: Option<&str>, quality: Option<&str>) -> Result<Plan, Error> {
    let (height, implied) = match preset.unwrap_or("best") {
        "best" => (None, Quality::High),
        "medium" => (None, Quality::Balanced),
        "small" => (Some(480), Quality::Smaller),
        "2160p" | "4k" => (Some(2160), Quality::Balanced),
        "1080p" => (Some(1080), Quality::Balanced),
        "720p" => (Some(720), Quality::Balanced),
        "540p" => (Some(540), Quality::Balanced),
        "480p" => (Some(480), Quality::Balanced),
        other => {
            return Err(Error::InvalidOptions(format!(
                "{other} isn't a video size Filewirl offers here."
            )));
        }
    };
    let quality = match quality {
        None => implied,
        Some("smaller") => Quality::Smaller,
        Some("balanced") => Quality::Balanced,
        Some("high") => Quality::High,
        Some(_) => {
            return Err(Error::InvalidOptions(
                "Quality is smaller, balanced or high.".into(),
            ));
        }
    };
    Ok(Plan { height, quality })
}

/// Crop, rotate, flip, frame rate and size, in the order people expect.
fn filters(ctx: &Context, height: Option<u32>) -> Result<Vec<String>, Error> {
    let o = ctx.options();
    let mut chain = Vec::new();
    if let Some(crop) = &o.crop {
        let [top, right, bottom, left] = crop[..] else {
            return Err(Error::InvalidOptions(
                "Cropping needs top, right, bottom and left.".into(),
            ));
        };
        if crop.iter().any(|v| *v > 16_000) {
            return Err(Error::InvalidOptions("That crop is too large.".into()));
        }
        if crop.iter().any(|v| *v > 0) {
            chain.push(format!(
                "crop=iw-{}:ih-{}:{left}:{top}",
                left + right,
                top + bottom
            ));
        }
    }
    match o.rotate.unwrap_or(0) {
        0 => {}
        90 => chain.push("transpose=1".into()),
        180 => chain.push("hflip,vflip".into()),
        270 => chain.push("transpose=2".into()),
        _ => {
            return Err(Error::InvalidOptions(
                "Rotate by 90, 180 or 270 degrees.".into(),
            ));
        }
    }
    match o.flip.as_deref() {
        None | Some("none") => {}
        Some("horizontal") => chain.push("hflip".into()),
        Some("vertical") => chain.push("vflip".into()),
        Some(_) => {
            return Err(Error::InvalidOptions("Flip horizontal or vertical.".into()));
        }
    }
    if let Some(aspect) = o.aspect.as_deref() {
        let (w, h): (u32, u32) = match aspect {
            "16:9" => (16, 9),
            "9:16" => (9, 16),
            "1:1" => (1, 1),
            "4:3" => (4, 3),
            "4:5" => (4, 5),
            "21:9" => (21, 9),
            _ => {
                return Err(Error::InvalidOptions(
                    "Choose 16:9, 9:16, 1:1, 4:3, 4:5 or 21:9.".into(),
                ));
            }
        };
        // Square the pixels first so the ratio is the one that is seen.
        chain.push("scale=trunc(iw*sar/2)*2:ih,setsar=1".into());
        chain.push(match o.fit.as_deref() {
            None | Some("crop") => {
                format!("crop=trunc(min(iw\\,ih*{w}/{h})/2)*2:trunc(min(ih\\,iw*{h}/{w})/2)*2")
            }
            Some("pad") => format!(
                "pad=ceil(max(iw\\,ih*{w}/{h})/2)*2:ceil(max(ih\\,iw*{h}/{w})/2)*2:(ow-iw)/2:(oh-ih)/2"
            ),
            Some(_) => {
                return Err(Error::InvalidOptions(
                    "Fit the shape by cropping or by adding bars.".into(),
                ));
            }
        });
    }
    if let Some(fps) = o.fps {
        if !(1.0..=120.0).contains(&fps) {
            return Err(Error::InvalidOptions(
                "Choose 1 to 120 frames per second.".into(),
            ));
        }
        chain.push(format!("fps={fps}"));
    }
    // Never enlarge, and keep both sides even as the encoders require. The
    // size names the shorter side, so "1080p" suits upright video too.
    chain.push(match height {
        Some(h) => format!(
            "scale=trunc(iw*min(1\\,{h}/min(iw\\,ih))/2)*2:trunc(ih*min(1\\,{h}/min(iw\\,ih))/2)*2"
        ),
        None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".into(),
    });
    Ok(chain)
}

/// Which H.264 encoder a program has: the operating system's, or an installed
/// FFmpeg's. The bundled open-formats engine has none of its own.
fn h264(encoders: &[String]) -> Option<&'static str> {
    pick_h264(encoders)
}

pub(crate) fn engine_video_outputs(engine: &Path) -> Vec<&'static str> {
    outputs_for(&engine_encoders(engine))
}

fn outputs_for(encoders: &[String]) -> Vec<&'static str> {
    let has = |name: &str| encoders.iter().any(|e| e == name);
    let mpeg = h264(encoders).is_some() || has("mpeg4");
    ENGINE_WRITES
        .iter()
        .copied()
        .filter(|to| match *to {
            "webm" => has("libvpx-vp9"),
            "mkv" => mpeg || has("libvpx-vp9"),
            "gif" => has("gif"),
            _ => mpeg && pick_aac(encoders).is_some(),
        })
        .collect()
}

/// The formats the bundled engine writes, plus those an installed FFmpeg adds.
fn engine_or_ffmpeg_outputs(engine: &Path) -> Vec<&'static str> {
    let own = engine_video_outputs(engine);
    ENGINE_WRITES
        .iter()
        .copied()
        .filter(|to| own.contains(to) || system_ffmpeg().is_some_and(|f| f.writes(to)))
        .collect()
}

/// The video formats this computer can write: with the engine, an installed
/// FFmpeg and the system.
pub fn video_outputs_with(engine: Option<&Path>) -> Vec<&'static str> {
    let own = engine.map(engine_or_ffmpeg_outputs).unwrap_or_default();
    let system = super::system_media_available();
    ENGINE_WRITES
        .iter()
        .copied()
        .filter(|to| own.contains(to) || (system && matches!(*to, "mp4" | "mov" | "m4v")))
        .collect()
}

/// The formats macOS converts itself, because neither the engine nor an
/// installed FFmpeg can write them. Only size presets apply to these.
pub fn system_video_outputs_with(engine: Option<&Path>) -> Vec<&'static str> {
    let own = engine.map(engine_or_ffmpeg_outputs).unwrap_or_default();
    video_outputs_with(engine)
        .into_iter()
        .filter(|to| !own.contains(to))
        .collect()
}

/// Whether the engine, or an FFmpeg the person installed, writes `to`.
pub(crate) fn writes_with_engine_or_ffmpeg(engine: &Path, to: &str) -> bool {
    engine_or_ffmpeg_outputs(engine).contains(&to)
}

fn encoder_args(
    ctx: &Context,
    encoders: &[String],
    to: &str,
    plan: &Plan,
    source_height: u32,
) -> Result<Vec<String>, Error> {
    let bitrate = ctx.options().video_bitrate;
    if bitrate.is_some_and(|b| !(100..=100_000).contains(&b)) {
        return Err(Error::InvalidOptions(
            "Choose a video bitrate from 100 to 100,000 kbps.".into(),
        ));
    }
    let pick = |a: &'static str, b: &'static str, c: &'static str| match plan.quality {
        Quality::Smaller => a,
        Quality::Balanced => b,
        Quality::High => c,
    };
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| (*s).to_string()));
    let mpeg = h264(encoders).is_some() || encoders.iter().any(|e| e == "mpeg4");
    // MKV holds either family; without the MPEG one it is VP9 and Opus.
    // Where the only H.264 encoder is Windows' (whose output the bundled engine
    // cannot read back to check), MKV stays on VP9 so it can be validated.
    let vp9 = encoders.iter().any(|e| e == "libvpx-vp9");
    let mkv_mpeg = mpeg && !(vp9 && h264(encoders) == Some("h264_mf"));
    if to == "webm" || (to == "mkv" && !mkv_mpeg) {
        add(&[
            "-c:v",
            "libvpx-vp9",
            "-deadline",
            "good",
            "-cpu-used",
            "4",
            "-row-mt",
            "1",
            // FFmpeg's default keyframe every 12 frames wastes much of the bitrate.
            "-g",
            "240",
        ]);
        match bitrate {
            Some(b) => add(&["-b:v", &format!("{b}k")]),
            None => add(&["-crf", pick("40", "33", "26"), "-b:v", "0"]),
        }
        add(&["-c:a", "libopus", "-b:a", "96k"]);
    } else {
        if !mpeg {
            return Err(Error::CodecUnavailable(format!(
                "This copy of Filewirl can't write {}. WebM, MKV and GIF are available.",
                to.to_uppercase()
            )));
        }
        match h264(encoders) {
            // x264 (in an FFmpeg the person installed) works from a quality
            // number unless a bitrate was chosen.
            Some("libx264") => {
                add(&["-c:v", "libx264", "-preset", "medium"]);
                match bitrate {
                    Some(b) => add(&["-b:v", &format!("{b}k")]),
                    None => add(&["-crf", pick("28", "23", "18")]),
                }
            }
            // The system encoders work from a bitrate, scaled to the picture.
            Some(encoder) => {
                let lines = plan.height.map_or(source_height, |h| h.min(source_height));
                let full: f64 = match plan.quality {
                    Quality::Smaller => 2500.0,
                    Quality::Balanced => 5000.0,
                    Quality::High => 10_000.0,
                };
                let scaled = full * (f64::from(lines) / 1080.0).powf(1.5);
                let b = bitrate.unwrap_or_else(|| scaled.clamp(300.0, 40_000.0) as u32);
                add(&["-c:v", encoder, "-b:v", &format!("{b}k")]);
                if encoder == "h264_videotoolbox" {
                    add(&["-allow_sw", "1"]);
                }
            }
            // No system H.264 encoder (Linux): MPEG-4 Part 2, which most
            // players open.
            None => {
                add(&["-c:v", "mpeg4"]);
                match bitrate {
                    // The default tolerance (4,000 kbit) lets a short clip
                    // run at several times the chosen rate; allow one second.
                    Some(b) => add(&["-b:v", &format!("{b}k"), "-bt", &format!("{b}k")]),
                    None => add(&["-q:v", pick("8", "5", "3")]),
                }
            }
        }
        let aac = pick_aac(encoders).unwrap_or("aac");
        add(&["-c:a", aac, "-b:a", pick("96k", "128k", "192k")]);
        if aac == "aac_mf" {
            // Windows' AAC encoder takes 44.1 or 48 kHz, in one or two channels.
            add(&["-ar", "48000", "-ac", "2"]);
        }
        if to != "mkv" {
            add(&["-movflags", "+faststart"]);
        }
    }
    Ok(args)
}

fn trim_args(ctx: &Context) -> Vec<String> {
    let o = ctx.options();
    let mut args = Vec::new();
    if let Some(start) = o.start {
        args.extend(["-ss".into(), format!("{start:.3}")]);
    }
    if let Some(end) = o.end {
        args.extend(["-t".into(), format!("{:.3}", end - o.start.unwrap_or(0.0))]);
    }
    args
}

/// What runs one video job, and what it reads.
struct Job {
    /// The bundled engine, or an FFmpeg installed on this computer.
    program: PathBuf,
    encoders: Vec<String>,
    /// What to read in place of each input: the input itself, or a temporary
    /// copy that Windows decoded first.
    reads: Vec<PathBuf>,
    _temps: Vec<tempfile::TempPath>,
}

impl Job {
    fn bundled(engine: PathBuf, inputs: &[&Path]) -> Self {
        let encoders = engine_encoders(&engine);
        Self {
            program: engine,
            encoders,
            reads: inputs.iter().map(|i| i.to_path_buf()).collect(),
            _temps: Vec::new(),
        }
    }

    fn system(ffmpeg: &SystemFfmpeg, inputs: &[&Path]) -> Self {
        Self {
            program: ffmpeg.path.clone(),
            encoders: ffmpeg.encoders(),
            reads: inputs.iter().map(|i| i.to_path_buf()).collect(),
            _temps: Vec::new(),
        }
    }
}

/// The codecs a job's inputs use that `decoders` can't open. Sound counts
/// only when the result keeps it.
fn missing_codecs(input: &Path, decoders: &[String], sound: bool) -> Vec<String> {
    let found = streams(&header(input).unwrap_or_default());
    [found.video, if sound { found.audio } else { None }]
        .into_iter()
        .flatten()
        .filter(|codec| !decoders.contains(codec))
        .collect()
}

/// Chooses who does the work for `inputs` that end as `to` (`None`: pictures
/// or sound only, nothing is encoded to video).
///
/// 1. The bundled engine, when it can open every input and write the result.
/// 2. Windows' own decoders feeding the bundled engine, for H.264 and HEVC.
/// 3. An FFmpeg the person installed, when it can open every input and write
///    the result.
///
/// When none can, the error says what is missing on this computer.
fn job(ctx: &Context, inputs: &[&Path], to: Option<&str>) -> Result<Job, Error> {
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let decoders = engine_decoders(&engine);
    let writable = engine_video_outputs(&engine);
    let video_container = matches!(to, Some("mp4" | "mov" | "m4v" | "webm" | "mkv"));
    let sound = video_container && ctx.options().mute != Some(true);
    let bundled_writes = to.is_none_or(|t| matches!(t, "jpg" | "png") || writable.contains(&t));
    let missing: Vec<Vec<String>> = inputs
        .iter()
        .map(|i| missing_codecs(i, &decoders, sound))
        .collect();
    if missing.iter().all(Vec::is_empty) && bundled_writes {
        return Ok(Job::bundled(engine, inputs));
    }
    let first = missing.iter().position(|m| !m.is_empty());
    let mut bridge_error = None;
    // Windows' decoders, for what Filewirl's engine can't read.
    let windows_opens = |i: usize| {
        let streams = streams(&header(inputs[i]).unwrap_or_default());
        missing[i].is_empty()
            || streams.video.as_deref().is_some_and(|c| {
                missing[i].iter().any(|m| m == c)
                    && matches!(c, "h264" | "hevc")
                    && system_video::media_foundation_decodes(c)
            })
    };
    if first.is_some() && bundled_writes && (0..inputs.len()).all(windows_opens) {
        let mut job = Job::bundled(engine.clone(), inputs);
        let mut failure = None;
        for (i, input) in inputs.iter().enumerate() {
            if missing[i].is_empty() {
                continue;
            }
            let text = header(input).unwrap_or_default();
            match system_video::bridge_with_media_foundation(&engine, input, &text, ctx.cancel) {
                Ok(copy) => {
                    job.reads[i] = copy.to_path_buf();
                    job._temps.push(copy);
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        match failure {
            None => return Ok(job),
            Some(e) => bridge_error = Some(e),
        }
    }
    // An FFmpeg installed on this computer does the whole job.
    if let Some(ffmpeg) = system_ffmpeg() {
        let opens = missing.iter().flatten().all(|c| ffmpeg.can_decode(c));
        if opens && to.is_none_or(|t| ffmpeg.writes(t)) {
            return Ok(Job::system(ffmpeg, inputs));
        }
    }
    if let Some(e) = bridge_error {
        return Err(e);
    }
    if let Some(i) = first {
        return Err(Error::CodecUnavailable(system_video::cannot_open(
            inputs[i],
            &missing[i][0],
        )));
    }
    let to = to.unwrap_or_default();
    Err(Error::CodecUnavailable(format!(
        "This computer can't save {} video yet: the bundled engine has no H.264 or AAC encoder and none was found on this computer. {}",
        to.to_uppercase(),
        if cfg!(windows) {
            "WebM, MKV and GIF are available; installing FFmpeg (for example `winget install ffmpeg`) adds MP4."
        } else {
            "WebM, MKV and GIF are available; installing FFmpeg adds MP4."
        }
    )))
}

/// Copy a WebM or MKV without its sound; the picture is not re-encoded.
pub(crate) fn drop_sound(ctx: &Context, input: &Path, output: &Path) -> Result<(), Error> {
    // The staged file has no extension, so the container is named.
    let container = match super::detect_format(input)?.as_str() {
        "webm" => "webm",
        _ => "matroska",
    };
    let options = ["-map", "0", "-map", "-0:a", "-c", "copy", "-f", container].map(String::from);
    if describe(input).is_some_and(|f| f.iter().all(|(label, _)| label != "Audio")) {
        return Err(Error::InvalidInput(format!(
            "{} has no sound to remove.",
            display_name(input)
        )));
    }
    let (seconds, _) = source(input);
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let job = Job::bundled(engine, &[input]);
    encode(
        ctx,
        &job,
        input,
        &[(Vec::new(), input)],
        &options,
        output,
        seconds,
    )?;
    let facts = describe(output).ok_or(Error::InvalidOutput)?;
    let has = |what: &str| facts.iter().any(|(label, _)| label.starts_with(what));
    if !has("Video") || has("Audio") {
        return Err(Error::InvalidOutput);
    }
    Ok(())
}

/// Run an encode, reporting how far through the source it is.
fn encode(
    ctx: &Context,
    job: &Job,
    shown: &Path,
    inputs: &[(Vec<String>, &Path)],
    options: &[String],
    output: &Path,
    seconds: f64,
) -> Result<(), Error> {
    let mut command = clean_command(&job.program);
    let local = |path: &Path| {
        let mut value = std::ffi::OsString::from("file:");
        value.push(path);
        value
    };
    command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-nostats", "-progress", "pipe:1"]);
    for (before, path) in inputs {
        command
            .args(before)
            .args(["-protocol_whitelist", "file,pipe", "-i"])
            .arg(local(path));
    }
    command
        .args(options)
        .arg(local(output))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let done = Arc::new(AtomicU64::new(0));
    let reader = child.stdout.take().map(|out| {
        let done = done.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(us) = line.strip_prefix("out_time_us=")
                    && let Ok(us) = us.parse::<u64>()
                {
                    done.store(us, Ordering::Relaxed);
                }
            }
        })
    });
    // Drain errors so a chatty encoder can't fill the pipe and stall.
    let errors = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            BufReader::new(err)
                .lines()
                .map_while(Result::ok)
                .find(|l| !l.trim().is_empty())
        })
    });
    let status = loop {
        if ctx.cancel.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if seconds > 0.0 {
            let part = done.load(Ordering::Relaxed) as f64 / 1e6 / seconds;
            ctx.step("encoding", (part.clamp(0.0, 1.0) * 1000.0) as usize, 1000);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if let Some(reader) = reader {
        let _ = reader.join();
    }
    let first = errors.and_then(|t| t.join().ok()).flatten();
    if status.success() {
        return Ok(());
    }
    if first.as_deref().is_some_and(missing_decoder) {
        let codec = streams(&header(shown).unwrap_or_default())
            .video
            .unwrap_or_else(|| "a video format".into());
        return Err(Error::CodecUnavailable(system_video::cannot_open(
            shown, &codec,
        )));
    }
    // A sound file given to a picture tool is not a damaged file.
    if first.as_deref().is_some_and(|line| {
        line.contains("matches no streams") || line.contains("does not contain any stream")
    }) {
        return Err(Error::InvalidInput(format!(
            "{} has no picture, so this tool can't use it. For sound, use the audio tools.",
            display_name(shown)
        )));
    }
    Err(Error::InvalidInput(format!(
        "{} couldn't be processed. It may be damaged. ({})",
        display_name(shown),
        first.as_deref().map_or(
            "the encoder stopped unexpectedly",
            super::media::plain_reason
        )
    )))
}

/// The engine's two ways of saying it has no decoder for a stream.
fn missing_decoder(line: &str) -> bool {
    line.contains("no decoder found") || (line.contains("Decoder") && line.contains("not found"))
}

/// Length and picture height of the source: from the MP4 boxes, or from the
/// engine's header summary for MKV, WebM, AVI and anything else it reads.
/// A length of 0 means unknown, so no percentage is reported.
pub(crate) fn source(input: &Path) -> (f64, u32) {
    if let Ok(i) = mp4_info(input)
        && i.seconds > 0.0
        && i.height > 0
    {
        return (i.seconds, i.height);
    }
    let text = header(input).unwrap_or_default();
    let height = summary(&text)
        .iter()
        .find(|(name, _)| name == "Video")
        .and_then(|(_, v)| v.split_once(" × "))
        .and_then(|(_, rest)| rest.split(' ').next()?.parse().ok());
    (duration(&text).unwrap_or(0.0), height.unwrap_or(1080))
}

/// Seconds from the summary's `Duration: 00:01:02.50` line.
pub(crate) fn duration(text: &str) -> Option<f64> {
    let line = text
        .lines()
        .find_map(|l| l.trim_start().strip_prefix("Duration: "))?;
    let mut parts = line.split(',').next()?.split(':');
    let mut total = 0.0;
    for _ in 0..3 {
        total = total * 60.0 + parts.next()?.trim().parse::<f64>().ok()?;
    }
    Some(total).filter(|t| t.is_finite() && *t > 0.0)
}

/// Say plainly when the chosen start is beyond the end of the video.
fn check_start(ctx: &Context, input: &Path, seconds: f64) -> Result<(), Error> {
    match ctx.options().start {
        Some(start) if seconds > 0.0 && start >= seconds => Err(Error::InvalidOptions(format!(
            "{}: the start time is past the end of the video.",
            display_name(input)
        ))),
        _ => Ok(()),
    }
}

/// Tell the person when a source has more than the one picture and sound
/// track a converted copy carries.
fn note_dropped_tracks(done: &mut FileToolCompleted, input: &Path, to: &str) {
    let text = header(input).unwrap_or_default();
    let streams = |kind: &str| {
        text.lines()
            .map(str::trim_start)
            .filter(|l| l.starts_with("Stream #") && l.contains(kind))
            .count()
    };
    let mut lost = Vec::new();
    if to != "gif" && streams("Audio: ") > 1 {
        lost.push("only the first sound track was kept");
    }
    if streams("Subtitle: ") > 0 {
        lost.push("subtitles weren't carried over");
    }
    if !lost.is_empty() {
        done.notices
            .push(format!("{}: {}.", display_name(input), lost.join(" and ")));
    }
}

/// Pictures have square pixels, so stretch the video's own shape into them.
const SQUARE_PIXELS: &str = "scale=trunc(iw*sar/2)*2:ih,setsar=1";

pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted, to: &str) -> Result<(), Error> {
    if !ENGINE_WRITES.contains(&to) {
        return Err(Error::InvalidOptions(
            "Video can be saved as MP4, MOV, M4V, WebM, MKV or GIF.".into(),
        ));
    }
    let o = ctx.options();
    let plan = plan(o.preset.as_deref(), o.quality.as_deref())?;
    let total = ctx.inputs().len();
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let job = job(ctx, &[input.as_path()], Some(to))?;
        let read = &job.reads[0];
        let (seconds, lines) = source(read);
        check_start(ctx, input, seconds)?;
        let seconds = o.end.unwrap_or(seconds) - o.start.unwrap_or(0.0);
        let mut options = trim_args(ctx);
        let staged = ctx.stage(input)?;
        if to == "gif" {
            let mut chain = filters(ctx, Some(plan.height.unwrap_or(480)))?;
            chain.insert(0, SQUARE_PIXELS.into());
            if o.fps.is_none() {
                chain.insert(0, "fps=12".into());
            }
            options.extend([
                "-an".into(),
                "-filter_complex".into(),
                format!(
                    "[0:v:0]{},split[a][b];[a]palettegen[p];[b][p]paletteuse",
                    chain.join(",")
                ),
                "-loop".into(),
                "0".into(),
                "-f".into(),
                "gif".into(),
            ]);
        } else {
            options.extend(video_args(ctx, &job, to, &plan, lines)?);
        }
        encode(
            ctx,
            &job,
            input,
            &[(Vec::new(), read.as_path())],
            &options,
            staged.path(),
            seconds,
        )?;
        verify(ctx, staged.path(), to)?;
        note_dropped_tracks(done, input, to);
        let name = if total == 1 { o.name.clone() } else { None };
        ctx.publish_stage(done, staged, input, to, name.as_deref())?;
    }
    Ok(())
}

/// Everything after the input for one converted video.
fn video_args(
    ctx: &Context,
    job: &Job,
    to: &str,
    plan: &Plan,
    lines: u32,
) -> Result<Vec<String>, Error> {
    let o = ctx.options();
    let mut chain = filters(ctx, plan.height)?;
    chain.push("format=yuv420p".into());
    let mut options: Vec<String> = vec!["-map".into(), "0:v:0".into()];
    if o.mute != Some(true) {
        options.extend(["-map".into(), "0:a:0?".into()]);
    }
    options.extend(["-sn", "-dn", "-map_metadata", "-1"].map(String::from));
    options.extend(["-vf".into(), chain.join(",")]);
    options.extend(encoder_args(ctx, &job.encoders, to, plan, lines)?);
    options.extend(["-f".into(), container(to).into()]);
    Ok(options)
}

fn container(to: &str) -> &'static str {
    match to {
        "mkv" => "matroska",
        "webm" => "webm",
        "mov" => "mov",
        _ => "mp4",
    }
}

fn join_target(ctx: &Context) -> Result<String, Error> {
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let writes = engine_or_ffmpeg_outputs(&engine);
    let to = ctx.target().unwrap_or_else(|| {
        if writes.contains(&"mp4") {
            "mp4".into()
        } else {
            "webm".into()
        }
    });
    if !JOIN_WRITES.contains(&to.as_str()) || !writes.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Choose a video format this computer can write.".into(),
        ));
    }
    Ok(to)
}

/// Cut each video into parts of a chosen length. Every part is re-encoded, so
/// the cuts fall exactly on time.
pub(crate) fn split(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = join_target(ctx)?;
    let length = super::media::segment(ctx)?;
    let o = ctx.options();
    if o.start.is_some() || o.end.is_some() {
        return Err(Error::InvalidOptions(
            "Splitting uses the whole video.".into(),
        ));
    }
    let plan = plan(o.preset.as_deref(), o.quality.as_deref())?;
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let job = job(ctx, &[input.as_path()], Some(&to))?;
        let read = job.reads[0].clone();
        let (seconds, lines) = source(&read);
        if seconds <= 0.0 {
            return Err(Error::InvalidInput(format!(
                "{} doesn't say how long it is, so it can't be split.",
                display_name(input)
            )));
        }
        // A last sliver under a tenth of a second isn't worth a file.
        let parts = ((seconds - 0.1) / length).ceil().max(1.0) as u32;
        if parts > 500 {
            return Err(Error::InvalidOptions(
                "That would make more than 500 parts. Choose longer parts.".into(),
            ));
        }
        let folder = ctx.stage_directory(input)?;
        for n in 0..parts {
            ctx.cancel.check()?;
            let path = folder
                .path()
                .join(format!("{} part {:03}.{to}", stem(input), n + 1));
            let seek = vec!["-ss".to_string(), format!("{:.3}", f64::from(n) * length)];
            let mut options = vec!["-t".to_string(), format!("{length:.3}")];
            options.extend(video_args(ctx, &job, &to, &plan, lines)?);
            encode(
                ctx,
                &job,
                input,
                &[(seek, read.as_path())],
                &options,
                &path,
                0.0,
            )?;
            verify(ctx, &path, &to)?;
            ctx.step("encoding", (n + 1) as usize, parts as usize);
        }
        ctx.publish_directory(done, folder, input, &format!("{} parts", stem(input)))?;
    }
    Ok(())
}

pub(super) struct Clip {
    pub(super) seconds: f64,
    pub(super) width: u32,
    pub(super) height: u32,
    fps: Option<f64>,
    pub(super) sound: bool,
}

pub(super) fn clip(input: &Path, shown: &Path) -> Result<Clip, Error> {
    let text = header(input).unwrap_or_default();
    let found = summary(&text);
    let value = |name: &str| found.iter().find(|(n, _)| n == name).map(|(_, v)| v);
    let size = value("Video")
        .and_then(|v| v.split_once(" × "))
        .and_then(|(w, rest)| {
            Some((
                w.parse::<u32>().ok()?,
                rest.split(' ').next()?.parse::<u32>().ok()?,
            ))
        });
    let Some((mut width, mut height)) = size else {
        return Err(Error::InvalidInput(format!(
            "{} has no picture Filewirl can read.",
            display_name(shown)
        )));
    };
    // Phones store sideways video with a turn to apply when playing.
    if system_video::stored_sideways(&text) {
        std::mem::swap(&mut width, &mut height);
    }
    Ok(Clip {
        seconds: duration(&text).unwrap_or(0.0),
        width,
        height,
        fps: value("Frame rate").and_then(|v| v.split(' ').next()?.parse().ok()),
        sound: value("Audio").is_some(),
    })
}

/// Join videos end to end. Each is fitted into the first one's frame, with
/// bars where the shape differs, and everything is re-encoded.
pub(crate) fn merge(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = join_target(ctx)?;
    let inputs = ctx.inputs();
    if !(2..=50).contains(&inputs.len()) {
        return Err(Error::InvalidInput("Choose 2 to 50 videos to join.".into()));
    }
    let o = ctx.options();
    if o.start.is_some() || o.end.is_some() {
        return Err(Error::InvalidOptions("Joining uses whole videos.".into()));
    }
    let plan = plan(o.preset.as_deref(), o.quality.as_deref())?;
    let paths: Vec<&Path> = inputs.iter().map(|i| i.as_path()).collect();
    let job = job(ctx, &paths, Some(&to))?;
    let clips = job
        .reads
        .iter()
        .zip(inputs)
        .map(|(read, shown)| clip(read, shown))
        .collect::<Result<Vec<_>, _>>()?;
    let sound = o.mute != Some(true) && clips.iter().any(|c| c.sound);
    if sound && let Some(i) = clips.iter().position(|c| !c.sound) {
        return Err(Error::InvalidOptions(format!(
            "{} has no sound but other videos do. Turn on Remove sound to join them.",
            display_name(&inputs[i])
        )));
    }
    let first = &clips[0];
    let short = first.width.min(first.height).max(1);
    let factor = plan
        .height
        .map_or(1.0, |h| (f64::from(h) / f64::from(short)).min(1.0));
    let even = |v: f64| ((v / 2.0).round() as u32 * 2).max(2);
    let height = even(f64::from(first.height) * factor);
    let width = even(f64::from(first.width) * factor);
    let fps = o.fps.or(first.fps).unwrap_or(30.0);
    if !(1.0..=120.0).contains(&fps) {
        return Err(Error::InvalidOptions(
            "Choose 1 to 120 frames per second.".into(),
        ));
    }
    let mut graph = String::new();
    let mut pads = String::new();
    for i in 0..inputs.len() {
        graph.push_str(&format!(
            "[{i}:v:0]scale=trunc(iw*sar/2)*2:ih,scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p[v{i}];"
        ));
        pads.push_str(&format!("[v{i}]"));
        if sound {
            graph.push_str(&format!(
                "[{i}:a:0]aresample=48000,aformat=channel_layouts=stereo[a{i}];"
            ));
            pads.push_str(&format!("[a{i}]"));
        }
    }
    graph.push_str(&format!(
        "{pads}concat=n={}:v=1:a={}[v]{}",
        inputs.len(),
        u8::from(sound),
        if sound { "[a]" } else { "" }
    ));
    let mut options: Vec<String> =
        vec!["-filter_complex".into(), graph, "-map".into(), "[v]".into()];
    if sound {
        options.extend(["-map".into(), "[a]".into()]);
    }
    options.extend(["-map_metadata", "-1"].map(String::from));
    options.extend(encoder_args(ctx, &job.encoders, &to, &plan, height)?);
    options.extend(["-f".into(), container(&to).into()]);
    let sources: Vec<(Vec<String>, &Path)> = job
        .reads
        .iter()
        .map(|i| (Vec::new(), i.as_path()))
        .collect();
    let staged = ctx.stage(&inputs[0])?;
    let seconds = clips.iter().map(|c| c.seconds).sum();
    encode(
        ctx,
        &job,
        &inputs[0],
        &sources,
        &options,
        staged.path(),
        seconds,
    )?;
    verify(ctx, staged.path(), &to)?;
    let name = o
        .name
        .clone()
        .unwrap_or_else(|| format!("{} combined", stem(&inputs[0])));
    ctx.publish_stage(done, staged, &inputs[0], &to, Some(&name))?;
    Ok(())
}

/// The whole result must decode before it is published.
fn verify(ctx: &Context, path: &Path, to: &str) -> Result<(), Error> {
    if std::fs::metadata(path)?.len() == 0 {
        return Err(Error::InvalidOutput);
    }
    // Pictures and animations are checked with Filewirl's own decoders.
    if to == "png" || to == "jpg" {
        let reader = image::ImageReader::open(path)?.with_guessed_format()?;
        return reader
            .decode()
            .map(|_| ())
            .map_err(|_| Error::InvalidOutput);
    }
    if to == "gif" {
        let file = BufReader::new(std::fs::File::open(path)?);
        let decoder =
            image::codecs::gif::GifDecoder::new(file).map_err(|_| Error::InvalidOutput)?;
        let mut count = 0;
        for frame in decoder.into_frames() {
            ctx.cancel.check()?;
            frame.map_err(|_| Error::InvalidOutput)?;
            count += 1;
        }
        return if count > 0 {
            Ok(())
        } else {
            Err(Error::InvalidOutput)
        };
    }
    // Decode it with whichever program can: the bundled engine for open
    // formats, an installed FFmpeg, or Windows' own decoders for H.264 and
    // AAC that Windows' encoder wrote.
    let found = streams(&header(path).unwrap_or_default());
    let codecs: Vec<String> = [found.video, found.audio].into_iter().flatten().collect();
    let invalid = |e: Error| match e {
        Error::Cancelled => Error::Cancelled,
        // A reason that already says what failed is more use than a bare refusal.
        Error::InvalidInput(message) => Error::InvalidInput(message),
        _ => Error::InvalidOutput,
    };
    if let Some(engine) = media_engine()
        && codecs.iter().all(|c| engine_decoders(&engine).contains(c))
    {
        return run_program(&engine, path, &[], None, ctx.cancel).map_err(invalid);
    }
    if let Some(ffmpeg) = system_ffmpeg()
        && codecs.iter().all(|c| ffmpeg.can_decode(c))
    {
        return run_program(&ffmpeg.path, path, &[], None, ctx.cancel).map_err(invalid);
    }
    if codecs
        .iter()
        .all(|c| system_video::media_foundation_decodes(c))
    {
        return system_video::verify_with_media_foundation(path, ctx.cancel).map_err(invalid);
    }
    // Nothing on this computer can read the result back, so it is not
    // published unchecked.
    Err(Error::InvalidOutput)
}

/// One thumbnail, or a folder of pictures at a chosen rate.
pub(crate) fn frames(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    if media_engine().is_none() {
        return Err(Error::CodecUnavailable(
            "Saving frames needs Filewirl's media engine, which isn't installed.".into(),
        ));
    }
    let to = ctx.target().unwrap_or_else(|| "jpg".into());
    if !FRAME_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Frames are saved as JPG or PNG.".into(),
        ));
    }
    let o = ctx.options();
    let height = plan(o.preset.as_deref(), None)?.height;
    let codec: &[&str] = if to == "png" {
        &["-c:v", "png"]
    } else {
        &["-c:v", "mjpeg", "-q:v", "3", "-pix_fmt", "yuvj420p"]
    };
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Saving frames", index, total);
        let job = job(ctx, &[input.as_path()], Some(&to))?;
        let read = job.reads[0].clone();
        let mut chain = filters(ctx, height)?;
        chain.insert(0, SQUARE_PIXELS.into());
        let (seconds, _) = source(&read);
        check_start(ctx, input, seconds)?;
        let mut options = trim_args(ctx);
        if o.fps.is_none() {
            // A single picture, taken at the start time.
            options.extend(["-an".into(), "-vf".into(), chain.join(",")]);
            options.extend(["-frames:v", "1", "-update", "1", "-f", "image2"].map(String::from));
            options.extend(codec.iter().map(|s| s.to_string()));
            let staged = ctx.stage(input)?;
            encode(
                ctx,
                &job,
                input,
                &[(Vec::new(), read.as_path())],
                &options,
                staged.path(),
                0.0,
            )?;
            verify(ctx, staged.path(), &to)?;
            let name = (ctx.inputs().len() == 1).then(|| o.name.clone()).flatten();
            ctx.publish_stage(done, staged, input, &to, name.as_deref())?;
            continue;
        }
        // `fps` is already in the chain.
        chain.push("format=rgb24".into());
        if to == "jpg" {
            chain.pop();
        }
        options.extend(["-an".into(), "-vf".into(), chain.join(",")]);
        options.extend(["-frames:v".into(), MAX_FRAMES.to_string()]);
        options.extend(["-f".into(), "image2".into()]);
        options.extend(codec.iter().map(|s| s.to_string()));
        let staged = ctx.stage_directory(input)?;
        // `%` in a folder name would be read as part of the numbering pattern.
        let folder = staged.path().to_string_lossy().replace('%', "%%");
        let pattern = Path::new(&folder).join(format!("frame-%05d.{to}"));
        encode(
            ctx,
            &job,
            input,
            &[(Vec::new(), read.as_path())],
            &options,
            &pattern,
            seconds,
        )?;
        let count = crate::output::staged_count(staged.path())?;
        if count == 0 {
            return Err(Error::InvalidOutput);
        }
        if count >= MAX_FRAMES as usize {
            done.notices.push(format!(
                "{}: stopped at {MAX_FRAMES} pictures. Choose a shorter range or fewer per second for the rest.",
                display_name(input)
            ));
        }
        let folder = ctx.name_or(format!("{} frames", stem(input)));
        ctx.publish_directory(done, staged, input, &folder)?;
    }
    Ok(())
}

/// Duration, picture and sound of any video the engine reads, from its header
/// summary. `None` when there is no engine or it can't read the file.
pub(crate) fn describe(path: &Path) -> Option<Vec<(String, String)>> {
    Some(summary(&header(path)?)).filter(|d| !d.is_empty())
}

/// The engine's description of a file's container and streams.
pub(crate) fn header(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut input = std::ffi::OsString::from("file:");
    input.push(path);
    let program = media_engine().or_else(|| system_ffmpeg().map(|f| f.path.clone()))?;
    let mut child = clean_command(&program)
        .args([
            "-hide_banner",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(input)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .ok()?;
    // A file can carry any amount of text in its tags; read only so much.
    let mut text = Vec::new();
    let read = child.stderr.take()?.take(256 * 1024).read_to_end(&mut text);
    // With no output named the engine always exits unsuccessfully.
    let _ = child.kill();
    let _ = child.wait();
    read.ok()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

fn summary(text: &str) -> Vec<(String, String)> {
    let mut details: Vec<(String, String)> = Vec::new();
    for line in text.lines().map(str::trim_start) {
        let mut add = |name: &str, value: String| {
            // The first stream of each kind is the one the tools use.
            if !value.is_empty() && details.iter().all(|(n, _)| n != name) {
                details.push((name.into(), value));
            }
        };
        if let Some(rest) = line.strip_prefix("Duration: ") {
            let mut fields = rest.split(", ");
            if let Some(time) = fields.next().and_then(|t| t.split('.').next())
                && time != "N/A"
            {
                // Hours are dropped only when there are none: 00:02, 01:02:03.
                add("Duration", time.strip_prefix("00:").unwrap_or(time).into());
            }
            if let Some(rate) = fields.find_map(|f| f.strip_prefix("bitrate: "))
                && rate != "N/A"
            {
                add("Bitrate", rate.into());
            }
        } else if line.starts_with("Stream #") {
            if let Some((_, rest)) = line.split_once("Video: ") {
                // Cover art is stored as a picture stream; it isn't the video.
                if rest.contains("(attached pic)") {
                    continue;
                }
                let codec = rest.split([' ', ',']).next().unwrap_or_default();
                let size = rest.split([' ', ',']).find(|word| {
                    word.split_once('x').is_some_and(|(w, h)| {
                        w.parse::<u32>().is_ok_and(|w| w > 0) && h.parse::<u32>().is_ok()
                    })
                });
                let mut value = codec.to_uppercase();
                if let Some((w, h)) = size.and_then(|s| s.split_once('x')) {
                    value = format!("{w} × {h} · {value}");
                }
                add("Video", value);
                if let Some(fps) = rest.split(", ").find_map(|f| f.strip_suffix(" fps")) {
                    add("Frame rate", format!("{fps} fps"));
                }
            } else if let Some((_, rest)) = line.split_once("Audio: ") {
                let mut fields = rest.split(", ");
                let codec = fields.next().unwrap_or_default();
                let mut value = codec.split(' ').next().unwrap_or_default().to_uppercase();
                for field in fields.take(2) {
                    value = format!("{value} · {}", field.split(" (").next().unwrap_or(field));
                }
                add("Audio", value);
            }
        }
    }
    details
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::media::run_engine;
    use crate::files::tests_support::{request, run};
    use image::{Rgba, RgbaImage};
    use std::path::PathBuf;

    /// Two seconds of numbered pictures at the 25 per second they're read at.
    fn pictures(dir: &Path) -> PathBuf {
        for n in 0..50u32 {
            RgbaImage::from_fn(120, 80, |x, y| {
                Rgba([(x * 2) as u8, (y * 3) as u8, (n * 5) as u8, 255])
            })
            .save(dir.join(format!("p{n:02}.png")))
            .unwrap();
        }
        dir.join("p%02d.png")
    }

    #[test]
    fn videos_split_join_and_change_shape_when_the_engine_is_available() {
        let Some(engine) = media_engine() else {
            return;
        };
        let to = if engine_video_outputs(&engine).contains(&"mp4") {
            "mp4"
        } else {
            "webm"
        };
        let dir = tempfile::tempdir().unwrap();
        let source = pictures(dir.path());
        let options = || FileToolOptions {
            to: Some(to.into()),
            ..Default::default()
        };
        // A silent two-second clip.
        let video = dir.path().join(format!("clip.{to}"));
        let mut args = encoder_args_for_test(to);
        args.extend(["-an".into(), "-f".into(), container(to).into()]);
        run_engine(&source, &args, Some(&video), &Default::default()).unwrap();

        let done = run(&request(
            "video-split",
            vec![video.clone()],
            FileToolOptions {
                segment: Some(1.0),
                ..options()
            },
        ))
        .unwrap();
        let folder = &done.outputs[0].path;
        let mut parts: Vec<PathBuf> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        parts.sort();
        assert_eq!(parts.len(), 2, "{parts:?}");
        for part in &parts {
            let seconds = clip(part, part).unwrap().seconds;
            assert!((seconds - 1.0).abs() < 0.15, "{seconds}");
        }

        let done = run(&request(
            "video-merge",
            vec![video.clone(), parts[0].clone()],
            options(),
        ))
        .unwrap();
        let joined = clip(&done.outputs[0].path, &video).unwrap();
        assert_eq!((joined.width, joined.height), (120, 80));
        assert!((joined.seconds - 3.0).abs() < 0.2, "{}", joined.seconds);

        for (fit, size) in [("crop", (80, 80)), ("pad", (120, 120))] {
            let done = run(&request(
                "video-convert",
                vec![video.clone()],
                FileToolOptions {
                    aspect: Some("1:1".into()),
                    fit: Some(fit.into()),
                    name: Some(format!("square {fit}")),
                    ..options()
                },
            ))
            .unwrap();
            let shaped = clip(&done.outputs[0].path, &video).unwrap();
            assert_eq!((shaped.width, shaped.height), size, "{fit}");
        }
        assert!(
            run(&request(
                "video-split",
                vec![video],
                FileToolOptions {
                    segment: Some(0.0),
                    ..options()
                },
            ))
            .is_err()
        );
    }

    fn encoder_args_for_test(to: &str) -> Vec<String> {
        let encoders = engine_encoders(&media_engine().unwrap());
        let video = if to == "webm" {
            "libvpx-vp9"
        } else {
            h264(&encoders).unwrap_or("mpeg4")
        };
        ["-c:v", video, "-pix_fmt", "yuv420p", "-b:v", "400k"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn webm_loses_its_sound_without_re_encoding() {
        let Some(engine) = media_engine() else {
            return;
        };
        if !engine_encoders(&engine).iter().any(|e| e == "libvpx-vp9") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("clip.webm");
        let sound = dir.path().join("tone.wav");
        // One second of silence: 8 kHz, mono, 16-bit.
        let mut wav = b"RIFF\xa4\x3e\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x80\x3e\0\0".to_vec();
        wav.resize(wav.len() + 16_000, 0);
        std::fs::write(&sound, wav).unwrap();
        let frame = dir.path().join("frame.png");
        image::RgbImage::new(64, 64).save(&frame).unwrap();
        assert!(
            std::process::Command::new(&engine)
                .args(["-v", "error", "-loop", "1", "-t", "1", "-i"])
                .arg(&frame)
                .arg("-i")
                .arg(&sound)
                .args(["-c:v", "libvpx-vp9", "-c:a", "libopus", "-shortest"])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        use crate::files::tests_support::{request, run};
        let mut job = request("video-mute", vec![source.clone()], Default::default());
        job.output_dir = Some(dir.path().to_path_buf());
        let done = run(&job).unwrap();
        assert!(done.outputs[0].path != source);
        let facts = describe(&done.outputs[0].path).unwrap();
        assert!(facts.iter().any(|(n, _)| n == "Video"));
        assert!(!facts.iter().any(|(n, _)| n.starts_with("Audio")));
    }

    #[test]
    fn reads_the_engine_summary_and_ignores_tag_text() {
        let text = "Input #0, matroska,webm, from 'file:a.mkv':
  Metadata:
    title           : Duration: 99:00:00
                    : Stream #9:9: Video: fake, 1x1
  Duration: 00:01:02.50, start: 0.000000, bitrate: 812 kb/s
  Stream #0:0(eng): Video: vp9 (Profile 0), yuv420p(tv, progressive), 640x360, SAR 1:1 DAR 16:9, 29.97 fps, 29.97 tbr (default)
  Stream #0:1: Audio: opus, 48000 Hz, stereo, fltp (default)
  Stream #0:2: Video: png (png / 0x20676E70), rgba, 300x300 (attached pic)
";
        assert_eq!(duration(text), Some(62.5));
        assert_eq!(duration("  Duration: N/A, bitrate: N/A"), None);
        // Seconds alone would not read as a length.
        for (given, shown) in [("00:00:02.00", "00:02"), ("01:02:03.00", "01:02:03")] {
            assert_eq!(
                summary(&format!("  Duration: {given}, bitrate: N/A"))[0].1,
                shown
            );
        }
        let found = summary(text);
        let pairs: Vec<(&str, &str)> = found
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("Duration", "01:02"),
                ("Bitrate", "812 kb/s"),
                ("Video", "640 × 360 · VP9"),
                ("Frame rate", "29.97 fps"),
                ("Audio", "OPUS · 48000 Hz · stereo"),
            ]
        );
    }
}
