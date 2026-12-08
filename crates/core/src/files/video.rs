//! Video through Filewirl's media engine: convert, compress, trim, resize,
//! crop, rotate, flip, GIF, thumbnails and frames. Every filter value is a
//! validated number, so nothing typed by a person reaches the engine's syntax.
use super::media::{engine_command, engine_encoders, media_engine, mp4_info, run_engine};
use super::{Context, FileToolCompleted, display_name, stem};
use crate::Error;
use image::AnimationDecoder;
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

pub(crate) const ENGINE_READS: &[&str] = &["mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi"];
pub(crate) const ENGINE_WRITES: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv", "gif"];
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
    if let Some(fps) = o.fps {
        if !(1.0..=120.0).contains(&fps) {
            return Err(Error::InvalidOptions(
                "Choose 1 to 120 frames per second.".into(),
            ));
        }
        chain.push(format!("fps={fps}"));
    }
    // Never enlarge, and keep both sides even as the encoders require.
    chain.push(match height {
        Some(h) => format!("scale=trunc(iw*min(1\\,{h}/ih)/2)*2:trunc(min({h}\\,ih)/2)*2"),
        None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".into(),
    });
    Ok(chain)
}

/// Which H.264 encoder an engine has: the operating system's, if any.
fn h264(encoders: &[String]) -> Option<&'static str> {
    ["h264_videotoolbox", "h264_mf"]
        .into_iter()
        .find(|name| encoders.iter().any(|e| e == name))
}

pub(crate) fn engine_video_outputs(engine: &Path) -> Vec<&'static str> {
    let encoders = engine_encoders(engine);
    let has = |name: &str| encoders.iter().any(|e| e == name);
    let mpeg = h264(&encoders).is_some() || has("mpeg4");
    ENGINE_WRITES
        .iter()
        .copied()
        .filter(|to| match *to {
            "webm" => has("libvpx-vp9"),
            "mkv" => mpeg || has("libvpx-vp9"),
            "gif" => has("gif"),
            _ => mpeg && has("aac"),
        })
        .collect()
}

/// The video formats this computer can write, with the engine and the system.
pub fn video_outputs_with(engine: Option<&Path>) -> Vec<&'static str> {
    let own = engine.map(engine_video_outputs).unwrap_or_default();
    let system = super::system_media_available();
    ENGINE_WRITES
        .iter()
        .copied()
        .filter(|to| own.contains(to) || (system && matches!(*to, "mp4" | "mov" | "m4v")))
        .collect()
}

fn encoder_args(
    ctx: &Context,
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
    let encoders = media_engine()
        .map(|e| engine_encoders(&e))
        .unwrap_or_default();
    let mpeg = h264(&encoders).is_some() || encoders.iter().any(|e| e == "mpeg4");
    // MKV holds either family; without the MPEG one it is VP9 and Opus.
    if to == "webm" || (to == "mkv" && !mpeg) {
        add(&[
            "-c:v",
            "libvpx-vp9",
            "-deadline",
            "good",
            "-cpu-used",
            "4",
            "-row-mt",
            "1",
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
        match h264(&encoders) {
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
        add(&["-c:a", "aac", "-b:a", pick("96k", "128k", "192k")]);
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

/// Run an encode, reporting how far through the source it is.
fn encode(
    ctx: &Context,
    input: &Path,
    options: &[String],
    output: &Path,
    seconds: f64,
) -> Result<(), Error> {
    let mut command = engine_command().ok_or_else(|| {
        Error::CodecUnavailable("Filewirl's media engine isn't installed.".into())
    })?;
    let local = |path: &Path| {
        let mut value = std::ffi::OsString::from("file:");
        value.push(path);
        value
    };
    command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args([
            "-nostats",
            "-progress",
            "pipe:1",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(local(input))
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
    if first
        .as_deref()
        .is_some_and(|l| l.contains("Decoder") && l.contains("not found"))
    {
        return Err(Error::CodecUnavailable(format!(
            "This copy of Filewirl can't read the codec inside {}.",
            display_name(input)
        )));
    }
    Err(Error::InvalidInput(format!(
        "{} couldn't be processed: {}",
        display_name(input),
        first.unwrap_or_else(|| "the encoder stopped unexpectedly".into())
    )))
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
        let (seconds, lines) = source(input);
        let seconds = o.end.unwrap_or(seconds) - o.start.unwrap_or(0.0);
        let mut options = trim_args(ctx);
        let staged = ctx.stage(input)?;
        if to == "gif" {
            let mut chain = filters(ctx, Some(plan.height.unwrap_or(480)))?;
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
            let mut chain = filters(ctx, plan.height)?;
            chain.push("format=yuv420p".into());
            options.extend(["-map".into(), "0:v:0".into()]);
            if o.mute != Some(true) {
                options.extend(["-map".into(), "0:a:0?".into()]);
            }
            options.extend([
                "-sn".into(),
                "-dn".into(),
                "-map_metadata".into(),
                "-1".into(),
            ]);
            options.extend(["-vf".into(), chain.join(",")]);
            options.extend(encoder_args(ctx, to, &plan, lines)?);
            let container = match to {
                "mkv" => "matroska",
                "webm" => "webm",
                "mov" => "mov",
                _ => "mp4",
            };
            options.extend(["-f".into(), container.into()]);
        }
        encode(ctx, input, &options, staged.path(), seconds)?;
        verify(ctx, staged.path(), to)?;
        let name = if total == 1 { o.name.clone() } else { None };
        ctx.publish_stage(done, staged, input, to, name.as_deref())?;
    }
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
    run_engine(path, &[], None, ctx.cancel).map_err(|e| match e {
        Error::Cancelled => Error::Cancelled,
        _ => Error::InvalidOutput,
    })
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
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let mut chain = filters(ctx, height)?;
        let mut options = trim_args(ctx);
        if o.fps.is_none() {
            // A single picture, taken at the start time.
            options.extend(["-an".into(), "-vf".into(), chain.join(",")]);
            options.extend(["-frames:v", "1", "-update", "1", "-f", "image2"].map(String::from));
            options.extend(codec.iter().map(|s| s.to_string()));
            let staged = ctx.stage(input)?;
            encode(ctx, input, &options, staged.path(), 0.0)?;
            verify(ctx, staged.path(), &to)?;
            ctx.publish_stage(done, staged, input, &to, None)?;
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
        let (seconds, _) = source(input);
        encode(ctx, input, &options, &pattern, seconds)?;
        let count = std::fs::read_dir(staged.path())?.count();
        if count == 0 {
            return Err(Error::InvalidOutput);
        }
        ctx.publish_directory(done, staged, input, &format!("{} frames", stem(input)))?;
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
    let mut child = super::media::engine_command()?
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
                add("Duration", time.trim_start_matches("00:").into());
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
