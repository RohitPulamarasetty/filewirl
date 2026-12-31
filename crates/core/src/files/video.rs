//! Video through Filewirl's media engine: convert, compress, trim, resize,
//! crop, rotate, flip, GIF, thumbnails and frames. Every filter value is a
//! validated number, so nothing typed by a person reaches the engine's syntax.
use super::media::{engine_decoders, engine_encoders, media_engine, mp4_info, run_program};
use super::system_video::{
    self, SystemFfmpeg, clean_command, pick_aac, pick_h264, pick_hevc, pick_prores, streams,
    system_ffmpeg,
};
use super::video_colour::{
    APPLE_LABEL, Colour, Goal, Tools, colour, for_apple, into, label, usual,
};
use super::{Context, FileToolCompleted, display_name, stem};
use crate::system_frames::Span;
use crate::{Cancellation, Error};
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
pub(crate) const INSTALL_FFMPEG: &str = if cfg!(windows) {
    "Install FFmpeg (for example `winget install ffmpeg`)"
} else if cfg!(target_os = "macos") {
    "Install FFmpeg (for example `brew install ffmpeg`)"
} else {
    "Install FFmpeg from your distribution (for example `sudo apt install ffmpeg`)"
};
/// The most pictures one "every frame" run writes.
/// The pictures are numbered with five digits.
const MAX_FRAMES: u32 = 99_999;

#[derive(Clone, Copy, PartialEq)]
enum Quality {
    Smaller,
    Balanced,
    High,
}

/// What the picture is saved as. `Usual` is the container's own choice: H.264
/// (or MPEG-4) in MP4, MOV and M4V, VP9 in WebM.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Codec {
    Usual,
    Hevc,
    ProRes,
}

impl Codec {
    /// Whether a program with these encoders can write the codec into `to`.
    fn written_by(self, encoders: &[String], to: &str) -> bool {
        match self {
            Self::Usual => true,
            Self::Hevc => {
                matches!(to, "mp4" | "mov" | "m4v")
                    && pick_hevc(encoders).is_some()
                    && pick_aac(encoders).is_some()
            }
            Self::ProRes => to == "mov" && pick_prores(encoders).is_some(),
        }
    }

    fn of(preset: Option<&str>) -> Self {
        match preset {
            Some(p) if p.starts_with("hevc") => Self::Hevc,
            Some("prores") => Self::ProRes,
            _ => Self::Usual,
        }
    }
}

/// Whether the preset names HEVC or ProRes.
pub(crate) fn special_preset(preset: Option<&str>) -> bool {
    Codec::of(preset) != Codec::Usual
}

/// Whether an FFmpeg installed on this computer writes this preset into `to`.
pub(crate) fn ffmpeg_writes_preset(preset: Option<&str>, to: &str) -> bool {
    system_ffmpeg().is_some_and(|f| f.writes(to) && Codec::of(preset).written_by(&f.encoders(), to))
}

/// The extra picture codecs Convert video can save here (`hevc`, `prores`),
/// through the system's encoders or an FFmpeg the person installed.
pub fn video_codecs_with(engine: Option<&Path>) -> Vec<&'static str> {
    // Without the engine only Apple's own converter runs.
    let system = super::system_media_available();
    let own = engine.map(engine_encoders).unwrap_or_default();
    [("hevc", Codec::Hevc), ("prores", Codec::ProRes)]
        .into_iter()
        .filter(|(preset, codec)| {
            system
                || (engine.is_some()
                    && (codec.written_by(&own, "mov") || ffmpeg_writes_preset(Some(preset), "mov")))
        })
        .map(|(preset, _)| preset)
        .collect()
}

struct Plan {
    codec: Codec,
    height: Option<u32>,
    quality: Quality,
    /// Picture and sound rates in kilobits per second, worked out from a
    /// target size.
    rates: Option<(u32, u32)>,
}

/// A plan for a tool that writes the container's usual codec.
fn plan(preset: Option<&str>, quality: Option<&str>) -> Result<Plan, Error> {
    if special_preset(preset) {
        return Err(Error::InvalidOptions(
            "HEVC and ProRes are offered by Convert video.".into(),
        ));
    }
    convert_plan(preset, quality)
}

/// The size menu is shared with the macOS system presets.
fn convert_plan(preset: Option<&str>, quality: Option<&str>) -> Result<Plan, Error> {
    let (height, implied) = match preset.unwrap_or("best") {
        "best" => (None, Quality::High),
        "medium" => (None, Quality::Balanced),
        "small" => (Some(480), Quality::Smaller),
        "2160p" | "4k" => (Some(2160), Quality::Balanced),
        "1080p" => (Some(1080), Quality::Balanced),
        "720p" => (Some(720), Quality::Balanced),
        "540p" => (Some(540), Quality::Balanced),
        "480p" => (Some(480), Quality::Balanced),
        "hevc-1080p" => (Some(1080), Quality::Balanced),
        "hevc-2160p" => (Some(2160), Quality::Balanced),
        "hevc-best" | "prores" => (None, Quality::High),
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
    Ok(Plan {
        codec: Codec::of(preset),
        height,
        quality,
        rates: None,
    })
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
    if let Some(speed) = speed(ctx)? {
        chain.push(format!("setpts=PTS/{speed}"));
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

/// The playback speed asked of a video, 0.5 to 2; None when unchanged.
fn speed(ctx: &Context) -> Result<Option<f64>, Error> {
    match ctx.options().speed {
        None | Some(1.0) => Ok(None),
        Some(s) if (0.5..=2.0).contains(&s) => Ok(Some(s)),
        Some(_) => Err(Error::InvalidOptions(
            "Choose a video speed from 0.5 to 2 times.".into(),
        )),
    }
}

/// The sound filter that goes with a changed speed: tempo without a change of
/// pitch. Muted results have no sound to filter.
fn tempo(ctx: &Context) -> Result<Vec<String>, Error> {
    Ok(match speed(ctx)? {
        Some(s) if ctx.options().mute != Some(true) => {
            vec!["-af".into(), format!("atempo={s}")]
        }
        _ => Vec::new(),
    })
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

/// Why HEVC or ProRes can't be saved, and what would add it.
fn cannot_write(codec: Codec, to: &str) -> Error {
    match codec {
        Codec::ProRes if to != "mov" => Error::InvalidOptions("ProRes is saved as MOV.".into()),
        Codec::Hevc if !matches!(to, "mp4" | "mov" | "m4v") => {
            Error::InvalidOptions("HEVC is saved as MP4, MOV or M4V.".into())
        }
        Codec::ProRes => Error::CodecUnavailable(format!(
            "Saving ProRes needs an encoder this computer doesn't have. {INSTALL_FFMPEG} to add it, or choose H.264."
        )),
        _ => Error::CodecUnavailable(if cfg!(windows) {
            format!(
                "Saving HEVC needs an encoder this computer doesn't have. Install Microsoft's \"HEVC Video Extensions\" from the Microsoft Store, or {}, or choose H.264.",
                "install FFmpeg (for example `winget install ffmpeg`)"
            )
        } else {
            format!(
                "Saving HEVC needs an encoder this computer doesn't have. {INSTALL_FFMPEG} to add it, or choose H.264."
            )
        }),
    }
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
    let bitrate = plan.rates.map(|r| r.0).or(bitrate);
    let sound = |kbps: &str| {
        plan.rates
            .map_or_else(|| kbps.to_string(), |r| format!("{}k", r.1))
    };
    let pick = |a: &'static str, b: &'static str, c: &'static str| match plan.quality {
        Quality::Smaller => a,
        Quality::Balanced => b,
        Quality::High => c,
    };
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|s| (*s).to_string()));
    if plan.codec == Codec::ProRes {
        let encoder = pick_prores(encoders).ok_or_else(|| cannot_write(Codec::ProRes, to))?;
        add(&["-c:v", encoder]);
        if encoder != "prores_aw" {
            // "standard" is ProRes 422, the kind Apple's converter saves.
            add(&["-profile:v", "standard"]);
        }
        add(&["-vendor", "apl0", "-c:a", "pcm_s16le"]);
        return Ok(args);
    }
    let lines = plan.height.map_or(source_height, |h| h.min(source_height));
    if plan.codec == Codec::Hevc {
        let encoder = pick_hevc(encoders).ok_or_else(|| cannot_write(Codec::Hevc, to))?;
        add(&["-c:v", encoder]);
        if encoder == "libx265" {
            add(&["-preset", "medium", "-x265-params", "log-level=error"]);
        }
        match bitrate {
            Some(b) => add(&[
                "-b:v",
                &format!("{b}k"),
                "-maxrate",
                &format!("{}k", b + b / 2),
                "-bufsize",
                &format!("{}k", b * 2),
            ]),
            None if encoder == "libx265" => add(&["-crf", pick("32", "27", "21")]),
            // System encoders work from a rate; HEVC needs about 60% of H.264's.
            None => {
                let full: f64 = match plan.quality {
                    Quality::Smaller => 1500.0,
                    Quality::Balanced => 3000.0,
                    Quality::High => 6000.0,
                };
                let b = (full * (f64::from(lines) / 1080.0).powf(1.5)).clamp(200.0, 30_000.0);
                add(&["-b:v", &format!("{}k", b as u32)]);
            }
        }
        if encoder == "hevc_videotoolbox" {
            add(&["-allow_sw", "1"]);
        }
        if encoder == "hevc_mf"
            && system_video::media_foundation_hevc() == Some(system_video::WindowsHevc::Hardware)
        {
            add(&["-hw_encoding", "1"]);
        }
        // Apple's players open HEVC only with this tag.
        add(&["-tag:v", "hvc1"]);
        let aac = pick_aac(encoders).unwrap_or("aac");
        add(&["-c:a", aac, "-b:a", &sound(pick("96k", "128k", "192k"))]);
        if aac == "aac_mf" {
            add(&["-ar", "48000", "-ac", "2"]);
        }
        add(&["-movflags", "+faststart"]);
        return Ok(args);
    }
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
        add(&["-c:a", "libopus", "-b:a", &sound("96k")]);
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
                    // Average rate alone ran 1.1x to 3x over on noisy footage
                    // (932 kbps at a 300 target); a cap at 1.5x the target with
                    // a two-second buffer held 295 to 3,602 kbps for targets
                    // of 300 to 3,000 (measured with Debian's FFmpeg).
                    Some(b) => add(&[
                        "-b:v",
                        &format!("{b}k"),
                        "-maxrate",
                        &format!("{}k", b + b / 2),
                        "-bufsize",
                        &format!("{}k", b * 2),
                    ]),
                    None => add(&["-crf", pick("28", "23", "18")]),
                }
            }
            // The system encoders work from a bitrate, scaled to the picture.
            Some(encoder) => {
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
                    // VideoToolbox's average-rate mode ran 193% over a 300 kbps
                    // target and 67% over 1,000 kbps on noisy 640x360 footage.
                    // A cap at the target holds it within 6% up to 1,500 kbps;
                    // above that the same cap starves the picture (30% under at
                    // 3,000), so there the cap sits at one and a half times it.
                    if bitrate.is_some() {
                        let cap = if b <= 1500 { b } else { b + b / 2 };
                        add(&["-maxrate", &format!("{cap}k")]);
                    }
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
        add(&["-c:a", aac, "-b:a", &sound(pick("96k", "128k", "192k"))]);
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

fn trim_args(ctx: &Context, job: &Job) -> Vec<String> {
    if job.trimmed {
        return Vec::new();
    }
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
pub(crate) struct Job {
    /// The bundled engine, or an FFmpeg installed on this computer.
    program: PathBuf,
    pub(crate) encoders: Vec<String>,
    /// What to read in place of each input: the input itself, or a temporary
    /// copy that the system decoded first.
    reads: Vec<PathBuf>,
    /// The copy already holds only the part asked for.
    trimmed: bool,
    _temps: Vec<tempfile::TempPath>,
}

impl Job {
    /// The colour steps for the film read in place of input `index`.
    fn colour(&self, index: usize, goal: Goal) -> Colour {
        colour(
            &header_by(&self.program, &self.reads[index]).unwrap_or_default(),
            goal,
            self.tools(""),
        )
    }

    /// As `colour`, for a film `encoder` writes.
    fn film_colour(&self, index: usize, encoder: &str) -> Colour {
        colour(
            &header_by(&self.program, &self.reads[index]).unwrap_or_default(),
            Goal::Film,
            self.tools(encoder),
        )
    }

    /// The first film's own pictures a second, for the `fps` filter. The one of
    /// FFmpeg 4.4, which Ubuntu 22.04 has, doesn't know `source_fps`.
    fn own_rate(&self) -> Option<String> {
        if media_engine().is_some_and(|ours| ours == self.program) {
            return Some("source_fps".into());
        }
        let text = header_by(&self.program, &self.reads[0])?;
        let found = summary(&text);
        let (_, rate) = found.iter().find(|(name, _)| name == "Frame rate")?;
        exact_rate(rate.split(' ').next()?.parse().ok()?)
    }

    fn tools(&self, encoder: &str) -> Tools {
        Tools {
            scale_labels: media_engine().is_some_and(|ours| ours == self.program),
            encoder_labels: !encoder.ends_with("_mf"),
        }
    }

    pub(crate) fn bundled(engine: PathBuf, inputs: &[&Path]) -> Self {
        let encoders = engine_encoders(&engine);
        Self {
            program: engine,
            encoders,
            reads: inputs.iter().map(|i| i.to_path_buf()).collect(),
            trimmed: false,
            _temps: Vec::new(),
        }
    }

    pub(crate) fn system(ffmpeg: &SystemFfmpeg, inputs: &[&Path]) -> Self {
        Self {
            program: ffmpeg.path.clone(),
            encoders: ffmpeg.encoders(),
            reads: inputs.iter().map(|i| i.to_path_buf()).collect(),
            trimmed: false,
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
/// 2. macOS' or Windows' own decoders feeding the bundled engine, for phone video.
/// 3. An FFmpeg the person installed, when it can open every input and write
///    the result.
///
/// When none can, the error says what is missing on this computer.
fn job(ctx: &Context, inputs: &[&Path], to: Option<&str>) -> Result<Job, Error> {
    job_for(ctx, inputs, to, Codec::Usual)
}

/// A job for the bundled engine whose `missing` codecs the system decodes
/// first. `None` when nothing is missing or the system lacks a decoder; the
/// inner error is why a decoder it has refused a file.
fn bridged(
    engine: &Path,
    inputs: &[&Path],
    missing: &[Vec<String>],
    span: Span,
    cancel: &Cancellation,
) -> Result<Option<Result<Job, Error>>, Error> {
    let opens = |(input, missing): (&&Path, &Vec<String>)| {
        // A picture the system opens may still have sound it refuses; opening
        // it says so. Otherwise only the sound needs the system.
        match streams(&header(input).unwrap_or_default()).video {
            Some(c) if missing.contains(&c) => system_video::system_decodes(&c),
            _ => missing.iter().all(|c| system_video::system_decodes(c)),
        }
    };
    if missing.iter().all(Vec::is_empty) || !inputs.iter().zip(missing).all(opens) {
        return Ok(None);
    }
    let mut job = Job::bundled(engine.to_path_buf(), inputs);
    let decoders = engine_decoders(engine);
    for (i, input) in inputs.iter().enumerate() {
        if missing[i].is_empty() {
            continue;
        }
        let text = header(input).unwrap_or_default();
        // An untouched picture can only be cut at a key picture, so a copy that
        // keeps it holds the whole video and the engine trims it.
        let kept = streams(&text)
            .video
            .is_some_and(|codec| decoders.contains(&codec));
        let span = if kept { Span::default() } else { span };
        match system_video::bridge_with_system_decoder(engine, input, &text, span, cancel) {
            Ok(copy) => {
                job.trimmed = !span.whole();
                job.reads[i] = copy.to_path_buf();
                job._temps.push(copy);
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => return Ok(Some(Err(e))),
        }
    }
    Ok(Some(Ok(job)))
}

/// The bundled engine reading `inputs`, through the system's decoders where it
/// has none of its own. For Mac jobs that end in Apple's converter.
fn readable(ctx: &Context, inputs: &[&Path], sound: bool) -> Result<Job, Error> {
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let decoders = engine_decoders(&engine);
    let missing: Vec<Vec<String>> = inputs
        .iter()
        .map(|i| missing_codecs(i, &decoders, sound))
        .collect();
    let Some(first) = missing.iter().position(|m| !m.is_empty()) else {
        return Ok(Job::bundled(engine, inputs));
    };
    let o = ctx.options();
    let span = Span {
        start: o.start,
        end: o.end,
        single: false,
    };
    bridged(&engine, inputs, &missing, span, ctx.cancel)?.unwrap_or_else(|| {
        Err(Error::CodecUnavailable(system_video::cannot_open(
            inputs[first],
            &missing[first][0],
        )))
    })
}

fn job_for(ctx: &Context, inputs: &[&Path], to: Option<&str>, codec: Codec) -> Result<Job, Error> {
    let o = ctx.options();
    let span = Span {
        start: o.start,
        end: o.end,
        // A picture without a rate is one still, taken at the start time.
        single: matches!(to, Some("jpg" | "png")) && o.fps.is_none(),
    };
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let decoders = engine_decoders(&engine);
    let writable = engine_video_outputs(&engine);
    let video_container = matches!(to, Some("mp4" | "mov" | "m4v" | "webm" | "mkv"));
    let sound = video_container && ctx.options().mute != Some(true);
    let bundled_writes = to.is_none_or(|t| {
        matches!(t, "jpg" | "png")
            || (writable.contains(&t) && codec.written_by(&engine_encoders(&engine), t))
    });
    let missing: Vec<Vec<String>> = inputs
        .iter()
        .map(|i| missing_codecs(i, &decoders, sound))
        .collect();
    // Windows' H.264 encoder can't go as low as a chosen quality, bitrate or
    // size may ask: Smaller and High come out nearly alike. An installed FFmpeg with x264 can, so it does those jobs.
    let rate_chosen = o.quality.is_some() || o.video_bitrate.is_some() || o.target_bytes.is_some();
    if rate_chosen
        && codec == Codec::Usual
        && let Some(t @ ("mp4" | "mov" | "m4v")) = to
        && h264(&engine_encoders(&engine)) == Some("h264_mf")
        && let Some(ffmpeg) = system_ffmpeg()
        && h264(&ffmpeg.encoders()) == Some("libx264")
        && ffmpeg.writes(t)
        && inputs.iter().all(|i| ffmpeg.opens(i, sound))
    {
        return Ok(Job::system(ffmpeg, inputs));
    }
    if missing.iter().all(Vec::is_empty) && bundled_writes {
        return Ok(Job::bundled(engine, inputs));
    }
    let first = missing.iter().position(|m| !m.is_empty());
    let mut bridge_error = None;
    if bundled_writes {
        match bridged(&engine, inputs, &missing, span, ctx.cancel)? {
            Some(Ok(job)) => return Ok(job),
            Some(Err(e)) => bridge_error = Some(e),
            None => {}
        }
    }
    // An FFmpeg installed on this computer does the whole job.
    if let Some(ffmpeg) = system_ffmpeg() {
        let opens = missing.iter().flatten().all(|c| ffmpeg.can_decode(c));
        if opens && to.is_none_or(|t| ffmpeg.writes(t) && codec.written_by(&ffmpeg.encoders(), t)) {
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
    if codec != Codec::Usual {
        return Err(cannot_write(codec, to));
    }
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
pub(crate) fn encode(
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
            super::media::drain_head(err, 8000)
                .lines()
                .find(|l| !l.trim().is_empty())
                .map(str::to_string)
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
    if crate::ran_out_of_memory(status) {
        return Err(Error::OutOfMemory);
    }
    if first.as_deref().is_some_and(missing_decoder) {
        let codec = streams(&header(shown).unwrap_or_default())
            .video
            .unwrap_or_else(|| "a video format".into());
        return Err(Error::CodecUnavailable(system_video::cannot_open(
            shown, &codec,
        )));
    }
    if first
        .as_deref()
        .is_some_and(|line| line.contains("Invalid too big or non positive size"))
    {
        return Err(Error::InvalidOptions(format!(
            "That crop leaves nothing of {}. Cut less from its edges.",
            display_name(shown)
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

/// How many tracks of a kind ("Audio: ", "Subtitle: ") an engine header lists.
fn track_count(header: &str, kind: &str) -> usize {
    header
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("Stream #") && l.contains(kind))
        .count()
}

/// Tell the person when only one of a video's sound tracks was saved as audio.
pub(crate) fn note_first_sound(done: &mut FileToolCompleted, input: &Path) {
    if track_count(&header(input).unwrap_or_default(), "Audio: ") > 1 {
        done.notices.push(format!(
            "{}: only the first sound track was saved.",
            display_name(input)
        ));
    }
}

/// Tell the person when a source has more than the one picture and sound
/// track a converted copy carries.
pub(crate) fn note_dropped_tracks(
    ctx: &Context,
    done: &mut FileToolCompleted,
    input: &Path,
    to: &str,
) {
    let text = header(input).unwrap_or_default();
    let streams = |kind: &str| track_count(&text, kind);
    let mut lost = Vec::new();
    if to != "gif" && ctx.options().mute != Some(true) && streams("Audio: ") > 1 {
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
    let mut plan = convert_plan(o.preset.as_deref(), o.quality.as_deref())?;
    match plan.codec {
        Codec::Hevc if !matches!(to, "mp4" | "mov" | "m4v") => {
            return Err(cannot_write(Codec::Hevc, to));
        }
        Codec::ProRes if to != "mov" => return Err(cannot_write(Codec::ProRes, to)),
        Codec::ProRes if o.target_bytes.is_some() || o.video_bitrate.is_some() => {
            return Err(Error::InvalidOptions(
                "ProRes has a fixed quality, so it takes no size or bitrate. Choose H.264 or HEVC for those.".into(),
            ));
        }
        _ => {}
    }
    if let Some(target) = o.target_bytes {
        if to == "gif" {
            return Err(Error::InvalidOptions(
                "A target size works for video, not for GIF.".into(),
            ));
        }
        if o.video_bitrate.is_some() || o.quality.is_some() {
            return Err(Error::InvalidOptions(
                "Choose a target size, or a quality or bitrate, not both.".into(),
            ));
        }
        if !(100_000..=100_000_000_000).contains(&target) {
            return Err(Error::InvalidOptions(
                "Choose a size from 100 KB to 100 GB.".into(),
            ));
        }
    }
    let total = ctx.inputs().len();
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let job = job_for(ctx, &[input.as_path()], Some(to), plan.codec)?;
        let read = &job.reads[0];
        let (seconds, lines) = source(input);
        check_start(ctx, input, seconds)?;
        let seconds =
            (o.end.unwrap_or(seconds) - o.start.unwrap_or(0.0)) / speed(ctx)?.unwrap_or(1.0);
        // Trim before the input is read, so times stay the source's own when
        // the speed changes.
        let (before, mut options) = if speed(ctx)?.is_some() {
            (trim_args(ctx, &job), Vec::new())
        } else {
            (Vec::new(), trim_args(ctx, &job))
        };
        let staged = ctx.stage(input)?;
        if let Some(target) = o.target_bytes {
            fit(
                ctx,
                done,
                &mut plan,
                &Fit {
                    job: &job,
                    input,
                    before: &before,
                    trim: &options,
                    output: staged.path(),
                    to,
                    lines,
                    seconds,
                    target,
                },
            )?;
            verify(ctx, staged.path(), to)?;
            note_dropped_tracks(ctx, done, input, to);
            let name = if total == 1 { o.name.clone() } else { None };
            ctx.publish_stage(done, staged, input, to, name.as_deref())?;
            continue;
        }
        if to == "gif" {
            let mut chain = filters(ctx, Some(plan.height.unwrap_or(480)))?;
            chain.insert(0, SQUARE_PIXELS.into());
            if o.fps.is_none() {
                // After a change of speed, so the GIF still runs at 12.
                match speed(ctx)? {
                    Some(_) => chain.push("fps=12".into()),
                    None => chain.insert(0, "fps=12".into()),
                }
            }
            let chain = job.colour(0, Goal::Rgb).around(chain);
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
            &[(before, read.as_path())],
            &options,
            staged.path(),
            seconds,
        )?;
        verify(ctx, staged.path(), to)?;
        note_dropped_tracks(ctx, done, input, to);
        if let Some(asked) = o.video_bitrate.filter(|_| to != "gif") {
            let bytes = std::fs::metadata(staged.path())?.len();
            let sound = o.mute != Some(true);
            if let Some(got) = overshoot(bytes, seconds, sound, asked) {
                let windows = plan.codec == Codec::Usual
                    && matches!(to, "mp4" | "mov" | "m4v")
                    && h264(&job.encoders) == Some("h264_mf");
                done.notices
                    .push(over_bitrate(&display_name(input), got, asked, windows));
            }
        }
        let name = if total == 1 { o.name.clone() } else { None };
        ctx.publish_stage(done, staged, input, to, name.as_deref())?;
    }
    Ok(())
}

/// The picture's rate in kbps, when it is well above the one asked for. Up to
/// 192 kbps of the file is taken to be sound, so a small miss is not reported.
fn overshoot(bytes: u64, seconds: f64, sound: bool, asked: u32) -> Option<u32> {
    if seconds <= 0.0 {
        return None;
    }
    let picture = bytes as f64 * 8.0 / seconds / 1000.0 - if sound { 192.0 } else { 0.0 };
    (picture > f64::from(asked) * 1.5).then_some(picture as u32)
}

fn over_bitrate(name: &str, got: u32, asked: u32, windows: bool) -> String {
    format!(
        "{name} came out at about {got} kbps, more than the {asked} you chose. {}",
        if windows {
            "Windows' video encoder doesn't go that low for this picture. A smaller resolution helps, or install FFmpeg (for example `winget install ffmpeg`)."
        } else {
            "A smaller resolution or fewer frames a second bring it down."
        }
    )
}

/// One video to be saved under a size.
struct Fit<'a> {
    job: &'a Job,
    input: &'a Path,
    before: &'a [String],
    trim: &'a [String],
    output: &'a Path,
    to: &'a str,
    lines: u32,
    seconds: f64,
    target: u64,
}

/// The least the picture gets; below this nothing is recognisable.
const LEAST_VIDEO_KBPS: f64 = 60.0;

/// Encode at the rate that fills `target`, then again at a lower one while the
/// file is still too large. A video is never saved over the size asked for.
fn fit(ctx: &Context, done: &mut FileToolCompleted, plan: &mut Plan, f: &Fit) -> Result<(), Error> {
    let name = display_name(f.input);
    if f.seconds <= 0.0 {
        return Err(Error::InvalidInput(format!(
            "{name} doesn't say how long it is, so a size can't be worked out. Choose a quality instead."
        )));
    }
    let o = ctx.options();
    let clip = clip(&f.job.reads[0], f.input).ok();
    let silent = o.mute == Some(true) || clip.as_ref().is_some_and(|c| !c.sound);
    // Filling a large target from a smaller file only adds weight.
    let whole = o.start.is_none() && o.end.is_none() && speed(ctx)?.is_none();
    let aim = if whole {
        f.target.min(std::fs::metadata(f.input)?.len())
    } else {
        f.target
    };
    // Two percent goes to the container.
    let kbps = |bytes: u64| bytes as f64 * 8.0 * 0.98 / f.seconds / 1000.0;
    let sound = if silent {
        0.0
    } else if pick_aac(&f.job.encoders) == Some("aac_mf") && matches!(f.to, "mp4" | "mov" | "m4v") {
        96.0 // the least Windows' AAC encoder takes
    } else {
        (kbps(aim) * 0.15).clamp(32.0, 128.0)
    };
    let least = ((LEAST_VIDEO_KBPS + sound) * 1000.0 * f.seconds / 8.0 / 0.98).ceil();
    let too_small = |least: f64| {
        Error::InvalidOptions(format!(
            "{name} is too long to fit in {}. The smallest it can be is about {}. Choose a larger size, or trim it.",
            size_text(f.target as f64),
            size_text(least)
        ))
    };
    if kbps(f.target) < LEAST_VIDEO_KBPS + sound {
        return Err(too_small(least));
    }
    let mut picture = (kbps(aim) - sound).clamp(LEAST_VIDEO_KBPS, 100_000.0);
    let mut size = 0;
    for _ in 0..5 {
        plan.rates = Some((picture as u32, sound.max(32.0) as u32));
        let mut options = f.trim.to_vec();
        options.extend(video_args(ctx, f.job, f.to, plan, f.lines)?);
        encode(
            ctx,
            f.job,
            f.input,
            &[(f.before.to_vec(), f.job.reads[0].as_path())],
            &options,
            f.output,
            f.seconds,
        )?;
        size = std::fs::metadata(f.output)?.len();
        if size <= f.target {
            if let Some(clip) = clip {
                let lines = f64::from(clip.width.min(clip.height));
                let shown = plan.height.map_or(lines, |h| lines.min(f64::from(h)));
                let pixels =
                    f64::from(clip.width) * f64::from(clip.height) * (shown / lines).powi(2);
                let rate = o.fps.or(clip.fps).unwrap_or(30.0);
                // Under a fiftieth of a bit per pixel, blocks are plain to see.
                if picture * 1000.0 / (pixels * rate) < 0.02 && shown > 360.0 {
                    done.notices.push(format!(
                        "{name} fits, but very little is left for each picture. A smaller resolution would look clearer at this size."
                    ));
                }
            }
            return Ok(());
        }
        if picture <= LEAST_VIDEO_KBPS {
            break;
        }
        // Take the overshoot off the picture, and a little more.
        let over = (size - f.target) as f64 * 8.0 / f.seconds / 1000.0;
        picture = (picture - over * 1.1)
            .min(picture * 0.93)
            .max(LEAST_VIDEO_KBPS);
    }
    Err(Error::InvalidOptions(format!(
        "{name} came out at {} at best, over the {} you chose. Choose a smaller resolution or a larger size.",
        size_text(size as f64),
        size_text(f.target as f64)
    )))
}

fn size_text(bytes: f64) -> String {
    if bytes >= 1e6 {
        format!("{:.1} MB", bytes / 1e6)
    } else {
        format!("{:.0} KB", (bytes / 1e3).ceil())
    }
}

/// The size, in short-side lines, a picture is brought to before Apple's
/// converter sees it. Apple's presets never enlarge, so nothing is lost by
/// reducing a 4K source first when the preset is 1080p or smaller.
fn apple_prescale(preset: Option<&str>) -> Option<u32> {
    match preset.unwrap_or("1080p") {
        "2160p" | "4k" | "best" | "hevc-2160p" | "hevc-best" | "prores" => None,
        _ => Some(1080),
    }
}

/// Bytes of free space a Motion JPEG copy of a clip needs, rounded up from
/// what was measured (about 0.27 bytes per pixel on noisy test footage).
fn movie_for_apple_bytes(seconds: f64, lines: u32, fps: f64) -> u64 {
    let pixels = f64::from(lines) * f64::from(lines) * 16.0 / 9.0;
    (seconds * (pixels * fps * 0.4 + 200_000.0)) as u64
}

/// A temporary MOV (Motion JPEG and 16-bit sound) made by the bundled engine
/// from any video this Mac opens, which Apple's converter then reads. It carries the
/// settings only the engine applies (trim, crop, rotate, flip, shape, frame
/// rate, no sound). It sits beside the output, is removed when dropped, and is
/// large: roughly 0.3 bytes per pixel, so free space is checked first.
pub(crate) fn movie_for_apple(
    ctx: &Context,
    input: &Path,
) -> Result<tempfile::NamedTempFile, Error> {
    let o = ctx.options();
    let (seconds, lines) = source(input);
    check_start(ctx, input, seconds)?;
    let seconds = (o.end.unwrap_or(seconds) - o.start.unwrap_or(0.0)) / speed(ctx)?.unwrap_or(1.0);
    let height = apple_prescale(o.preset.as_deref());
    let directory = std::fs::canonicalize(ctx.directory(input)?)?;
    if seconds > 0.0 {
        let shown = height.map_or(lines, |h| h.min(lines));
        let need = movie_for_apple_bytes(seconds, shown, o.fps.unwrap_or(30.0));
        if let Some(free) = crate::resources::free_space(&directory)
            && free < need.saturating_add(1 << 30)
        {
            return Err(Error::InvalidInput(format!(
                "{} needs about {} MB of free space for a temporary copy while it is converted for MP4, and only {} MB is free in the destination folder. Free some space or save to another folder.",
                display_name(input),
                need / 1_000_000,
                free / 1_000_000
            )));
        }
    }
    let job = readable(ctx, &[input], o.mute != Some(true))?;
    let target = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(".mov")
        .tempfile_in(&directory)?;
    let mut chain = filters(ctx, height)?;
    // MKV and AVI often don't say what shape their pixels are. The movie must:
    // on macOS 15 Apple's converter leaves the picture out when it doesn't.
    chain.push("setsar=r='if(sar,sar,1)':max=65535".into());
    let movie = super::media::apple_movie(ctx, &directory, o.preset.as_deref());
    let chain = job.colour(0, Goal::Apple(movie)).around(chain);
    let (before, mut options) = if speed(ctx)?.is_some() {
        (trim_args(ctx, &job), Vec::new())
    } else {
        (Vec::new(), trim_args(ctx, &job))
    };
    options.extend(["-map".into(), "0:v:0".into()]);
    if o.mute != Some(true) {
        options.extend(["-map".into(), "0:a:0?".into()]);
    }
    options.extend(["-sn", "-dn", "-map_metadata", "-1"].map(String::from));
    options.extend(["-vf".into(), chain.join(",")]);
    options.extend(frame_clock(ctx, &job, "mjpeg"));
    options.extend(tempo(ctx)?);
    options.extend(
        [
            "-c:v",
            "mjpeg",
            "-q:v",
            "3",
            "-c:a",
            "pcm_s16le",
            "-f",
            "mov",
        ]
        .map(String::from),
    );
    options.extend(APPLE_LABEL.map(String::from));
    encode(
        ctx,
        &job,
        input,
        &[(before, job.reads[0].as_path())],
        &options,
        target.path(),
        seconds,
    )?;
    Ok(target)
}

/// Time frames by the source's own clock. By default the encoder's clock ticks
/// once per guessed frame, and a recording whose rate varies (phones, screen
/// recorders) loses every frame that falls between two ticks.
///
/// Only for Filewirl's own engine and these encoders. An FFmpeg installed on
/// the computer may be a version that repeats frames to fill such a clock
/// (6.1 makes 147,456 of 288), and MPEG-4's rate control reads the clock as
/// the frame rate and overshoots its size many times.
fn frame_clock(ctx: &Context, job: &Job, encoder: &str) -> Vec<String> {
    let own = media_engine().is_some_and(|engine| engine == job.program);
    if ctx.options().fps.is_some() || !own || !matches!(encoder, "libvpx-vp9" | "mjpeg") {
        return Vec::new();
    }
    ["-enc_time_base:v", "-1"].map(String::from).into()
}

/// A rate as FFmpeg prints it, with two decimals, as the fraction it stands for.
fn exact_rate(printed: f64) -> Option<String> {
    if !(1.0..=1000.0).contains(&printed) {
        return None;
    }
    let broadcast = [24u32, 30, 48, 60, 120, 240]
        .into_iter()
        .find(|whole| (printed - f64::from(*whole) * 1000.0 / 1001.0).abs() < 0.006);
    Some(broadcast.map_or_else(|| printed.to_string(), |whole| format!("{whole}000/1001")))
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
    let encoding = encoder_args(ctx, &job.encoders, to, plan, lines)?;
    let encoder = encoder_of(&encoding);
    let clock = frame_clock(ctx, job, encoder);
    let mut chain = filters(ctx, plan.height)?;
    if speed(ctx)?.is_some() && o.fps.is_none() && clock.is_empty() {
        // Left to the encoder's clock, up to two pictures too many are written
        // and the film ends late: 26 for 24 at twice the speed.
        chain.extend(job.own_rate().map(|rate| format!("fps={rate}")));
    }
    let colour = job.film_colour(0, encoder);
    let label = colour.matrix.map_or_else(Vec::new, |m| label(encoder, m));
    let mut chain = colour.around(chain);
    chain.push(
        match plan.codec {
            Codec::ProRes => "format=yuv422p10le",
            _ => "format=yuv420p",
        }
        .into(),
    );
    let mut options: Vec<String> = vec!["-map".into(), "0:v:0".into()];
    if o.mute != Some(true) {
        options.extend(["-map".into(), "0:a:0?".into()]);
    }
    options.extend(["-sn", "-dn", "-map_metadata", "-1"].map(String::from));
    options.extend(["-vf".into(), chain.join(",")]);
    options.extend(clock);
    options.extend(tempo(ctx)?);
    options.extend(encoding);
    options.extend(label);
    options.extend(["-f".into(), container(to).into()]);
    Ok(options)
}

/// The video encoder named in a list of arguments.
fn encoder_of(encoding: &[String]) -> &str {
    encoding
        .iter()
        .skip_while(|a| *a != "-c:v")
        .nth(1)
        .map_or("", String::as_str)
}

pub(crate) fn container(to: &str) -> &'static str {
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
        let can: Vec<String> = writes
            .iter()
            .filter(|w| JOIN_WRITES.contains(w))
            .map(|w| w.to_uppercase())
            .collect();
        return Err(Error::InvalidOptions(format!(
            "This computer can't save {} when cutting or joining videos: that needs an H.264 encoder, and Filewirl's open media engine has none. {} Install FFmpeg (for example `brew install ffmpeg`) to add MP4, MOV and M4V.",
            to.to_uppercase(),
            if can.is_empty() {
                "No video format can be written here.".to_string()
            } else {
                format!("Available here: {}.", can.join(", "))
            }
        )));
    }
    Ok(to)
}

/// Cut each video into parts of a chosen length. Every part is re-encoded, so
/// the cuts fall exactly on time.
pub(crate) fn split(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    if let Some(to) = apple_target(ctx) {
        return split_with_apple(ctx, done, &to);
    }
    let to = join_target(ctx)?;
    let chosen = super::media::Parts::chosen(ctx)?;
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
        let starts = chosen.starts(&display_name(input), seconds)?;
        let folder = ctx.stage_directory(input)?;
        for (n, start) in starts.iter().enumerate() {
            ctx.cancel.check()?;
            let path = folder
                .path()
                .join(format!("{} part {:03}.{to}", stem(input), n + 1));
            let seek = vec!["-ss".to_string(), format!("{start:.3}")];
            // The last part runs to the end.
            let mut options = match starts.get(n + 1) {
                Some(next) => vec!["-t".to_string(), format!("{:.3}", next - start)],
                None => Vec::new(),
            };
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
            ctx.step("encoding", n + 1, starts.len());
        }
        note_dropped_tracks(ctx, done, input, &to);
        ctx.publish_directory(done, folder, input, &format!("{} parts", stem(input)))?;
    }
    Ok(())
}

/// The MP4, MOV or M4V a person asked for when only Apple's converter can write
/// it: macOS, the engine present, and no encoder for it in the engine or in an
/// installed FFmpeg.
fn apple_target(ctx: &Context) -> Option<String> {
    let to = ctx.target()?;
    let engine = media_engine()?;
    (super::media::VIDEO_WRITES.contains(&to.as_str())
        && super::system_media_available()
        && !engine_or_ffmpeg_outputs(&engine).contains(&to.as_str()))
    .then_some(to)
}

/// Cut into MP4, MOV or M4V parts with Apple's converter, which trims on time
/// and re-encodes only as its size preset needs. A WebM, MKV or AVI is first
/// copied by the engine to a temporary Motion JPEG movie that Apple's converter
/// opens. `quality`, `video_bitrate` and settings the engine applies to
/// a source Apple opens itself are refused: they cannot be honoured here.
fn split_with_apple(ctx: &Context, done: &mut FileToolCompleted, to: &str) -> Result<(), Error> {
    let chosen = super::media::Parts::chosen(ctx)?;
    let o = ctx.options();
    if o.start.is_some() || o.end.is_some() {
        return Err(Error::InvalidOptions(
            "Splitting uses the whole video.".into(),
        ));
    }
    if o.quality.is_some() || o.video_bitrate.is_some() {
        return Err(Error::CodecUnavailable(format!(
            "This computer saves {} with Apple's video converter, which has no quality or bitrate setting. Choose a size preset instead, save as WebM or MKV, or install FFmpeg.",
            to.to_uppercase()
        )));
    }
    let engine_settings = o.crop.is_some()
        || o.rotate.is_some()
        || o.flip.is_some()
        || o.fps.is_some()
        || o.mute == Some(true)
        || o.aspect.is_some();
    let preset = super::media::preset(o.preset.as_deref(), to)?;
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("encoding", i, total);
        let format = super::detect_format(input)?;
        let apple_reads = super::media::VIDEO_READS.contains(&format.as_str());
        let copy = if apple_reads
            && !engine_settings
            && !super::media::needs_movie(ctx, input, ctx.options().preset.as_deref())
        {
            None
        } else {
            Some(movie_for_apple(ctx, input)?)
        };
        #[cfg(target_os = "macos")]
        let holder = match copy {
            None => system_video::relabelled(input, ctx.cancel)?,
            Some(_) => None,
        };
        let read = copy.as_ref().map_or(input.as_path(), |c| c.path());
        #[cfg(target_os = "macos")]
        let read = holder.as_ref().map_or(read, |h| h.path.as_path());
        let seconds = super::media::mp4_info(read)
            .map_err(|_| Error::InvalidOutput)?
            .seconds;
        if seconds <= 0.0 {
            return Err(Error::InvalidInput(format!(
                "{} doesn't say how long it is, so it can't be split.",
                display_name(input)
            )));
        }
        let starts = chosen.starts(&display_name(input), seconds)?;
        let folder = ctx.stage_directory(input)?;
        for (n, start) in starts.iter().enumerate() {
            ctx.cancel.check()?;
            let part = super::media::avconvert_range(
                ctx,
                read,
                preset,
                to,
                Some(*start),
                Some(
                    starts
                        .get(n + 1)
                        .map_or(seconds - start, |next| next - start),
                ),
            )?;
            let info = super::media::mp4_info(part.path()).map_err(|_| Error::InvalidOutput)?;
            if info.seconds <= 0.0 {
                return Err(Error::InvalidOutput);
            }
            let path = folder
                .path()
                .join(format!("{} part {:03}.{to}", stem(input), n + 1));
            part.persist(&path).map_err(|e| Error::Io(e.error))?;
        }
        drop(copy);
        note_dropped_tracks(ctx, done, input, to);
        ctx.publish_directory(done, folder, input, &format!("{} parts", stem(input)))?;
    }
    ctx.step("encoding", total, total);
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
    // MP4, MOV or M4V on a Mac with no H.264 encoder besides Apple's: the
    // engine joins to a temporary Motion JPEG movie and Apple's converter
    // saves it.
    let apple = apple_target(ctx);
    let to = match &apple {
        Some(to) => to.clone(),
        None => join_target(ctx)?,
    };
    let inputs = ctx.inputs();
    if !(2..=50).contains(&inputs.len()) {
        return Err(Error::InvalidInput("Choose 2 to 50 videos to join.".into()));
    }
    let o = ctx.options();
    if o.start.is_some() || o.end.is_some() {
        return Err(Error::InvalidOptions("Joining uses whole videos.".into()));
    }
    let paths: Vec<&Path> = inputs.iter().map(|i| i.as_path()).collect();
    let (plan, job) = if apple.is_some() {
        if o.quality.is_some() || o.video_bitrate.is_some() {
            return Err(Error::CodecUnavailable(format!(
                "This computer saves {} with Apple's video converter, which has no quality or bitrate setting. Choose a size preset instead, save as WebM or MKV, or install FFmpeg.",
                to.to_uppercase()
            )));
        }
        let job = readable(ctx, &paths, o.mute != Some(true))?;
        let plan = Plan {
            codec: Codec::Usual,
            height: apple_prescale(o.preset.as_deref()),
            quality: Quality::Balanced,
            rates: None,
        };
        super::media::preset(o.preset.as_deref(), &to)?;
        (plan, job)
    } else {
        (
            plan(o.preset.as_deref(), o.quality.as_deref())?,
            job(ctx, &paths, Some(&to))?,
        )
    };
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
    // Films with different colours are joined in one kind.
    let one = if apple.is_some() {
        let directory = std::fs::canonicalize(ctx.directory(&inputs[0])?)?;
        let movie = super::media::apple_movie(ctx, &directory, o.preset.as_deref());
        for_apple(job.tools(""), movie)
    } else {
        into(usual(width, height), "tv", job.tools("")) + ",format=yuv420p"
    };
    for i in 0..inputs.len() {
        let before = job
            .colour(i, Goal::Rgb)
            .before
            .map_or(String::new(), |b| b + ",");
        graph.push_str(&format!(
            "[{i}:v:0]{before}scale=trunc(iw*sar/2)*2:ih,scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},{one}[v{i}];"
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
    if apple.is_some() {
        options.extend(
            [
                "-c:v",
                "mjpeg",
                "-q:v",
                "3",
                "-pix_fmt",
                "yuvj420p",
                "-c:a",
                "pcm_s16le",
                "-f",
                "mov",
            ]
            .map(String::from),
        );
        options.extend(APPLE_LABEL.map(String::from));
    } else {
        let encoding = encoder_args(ctx, &job.encoders, &to, &plan, height)?;
        let label = label(encoder_of(&encoding), usual(width, height));
        options.extend(encoding);
        options.extend(label);
        options.extend(["-f".into(), container(&to).into()]);
    }
    let sources: Vec<(Vec<String>, &Path)> = job
        .reads
        .iter()
        .map(|i| (Vec::new(), i.as_path()))
        .collect();
    let seconds = clips.iter().map(|c| c.seconds).sum();
    let staged = if apple.is_some() {
        let directory = std::fs::canonicalize(ctx.directory(&inputs[0])?)?;
        let shown = f64::from(width) * f64::from(height);
        let need = (seconds * (shown * fps * 0.4 + 200_000.0)) as u64;
        if let Some(free) = crate::resources::free_space(&directory)
            && free < need.saturating_add(1 << 30)
        {
            return Err(Error::InvalidInput(format!(
                "Joining needs about {} MB of free space for a temporary copy, and only {} MB is free in the destination folder. Free some space or save to another folder.",
                need / 1_000_000,
                free / 1_000_000
            )));
        }
        let copy = tempfile::Builder::new()
            .prefix(".filewirl-")
            .suffix(".mov")
            .tempfile_in(&directory)?;
        encode(
            ctx,
            &job,
            &inputs[0],
            &sources,
            &options,
            copy.path(),
            seconds,
        )?;
        let preset = super::media::preset(o.preset.as_deref(), &to)?;
        let made = super::media::avconvert_range(ctx, copy.path(), preset, &to, None, None)?;
        drop(copy);
        made
    } else {
        let staged = ctx.stage(&inputs[0])?;
        encode(
            ctx,
            &job,
            &inputs[0],
            &sources,
            &options,
            staged.path(),
            seconds,
        )?;
        staged
    };
    if apple.is_none() {
        verify(ctx, staged.path(), &to)?;
    } else if super::media::mp4_info(staged.path()).map_or(true, |i| i.seconds <= 0.0) {
        return Err(Error::InvalidOutput);
    }
    let name = o
        .name
        .clone()
        .unwrap_or_else(|| format!("{} combined", stem(&inputs[0])));
    for input in inputs {
        note_dropped_tracks(ctx, done, input, &to);
    }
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
        let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
        reader.limits(crate::codec::limits());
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
    // formats, an installed FFmpeg, or the system's own decoders for H.264 and
    // AAC that the system's encoder wrote.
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
    if codecs.iter().all(|c| system_video::system_decodes(c)) {
        return system_video::verify_with_system_decoder(path, ctx.cancel).map_err(invalid);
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
        let goal = if to == "jpg" { Goal::Jpeg } else { Goal::Rgb };
        let mut chain = job.colour(0, goal).around(chain);
        let (seconds, _) = source(input);
        check_start(ctx, input, seconds)?;
        let mut options = trim_args(ctx, &job);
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
    let program = media_engine().or_else(|| system_ffmpeg().map(|f| f.path.clone()))?;
    header_by(&program, path)
}

/// What `program` itself says of the file. An FFmpeg with more decoders than
/// the bundled engine also reads labels inside the picture.
fn header_by(program: &Path, path: &Path) -> Option<String> {
    use std::io::Read;
    let mut input = std::ffi::OsString::from("file:");
    input.push(path);
    let mut child = clean_command(program)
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

    #[test]
    fn a_printed_rate_becomes_the_exact_one() {
        for (printed, exact) in [
            (23.98, "24000/1001"),
            (29.97, "30000/1001"),
            (59.94, "60000/1001"),
            (25.0, "25"),
            (12.5, "12.5"),
        ] {
            assert_eq!(exact_rate(printed).as_deref(), Some(exact));
        }
        assert_eq!(exact_rate(0.0), None);
    }

    #[test]
    fn a_missed_bitrate_is_reported() {
        // 3 s at 3,038 kbps where 300 was asked, as Windows' encoder wrote it.
        assert_eq!(overshoot(1_139_413, 3.0, false, 300), Some(3038));
        assert_eq!(overshoot(1_139_413, 3.0, true, 300), Some(2846));
        // Within half as much again, or without a length, nothing is said.
        assert_eq!(overshoot(1_139_413, 3.0, false, 2100), None);
        assert_eq!(overshoot(1_139_413, 0.0, false, 300), None);
        let said = over_bitrate("clip.mp4", 3038, 300, true);
        assert!(said.contains("3038 kbps") && said.contains("300") && said.contains("Windows"));
        assert!(!over_bitrate("clip.mp4", 900, 300, false).contains("Windows"));
    }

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

        for (name, chosen, expected) in [
            (
                "equal",
                FileToolOptions {
                    parts: Some(4),
                    ..options()
                },
                vec![0.5; 4],
            ),
            (
                "points",
                FileToolOptions {
                    cuts: Some(vec![0.4, 1.6]),
                    ..options()
                },
                vec![0.4, 1.2, 0.4],
            ),
        ] {
            let done = run(&request("video-split", vec![video.clone()], chosen)).unwrap();
            let folder = &done.outputs[0].path;
            for (n, seconds) in expected.iter().enumerate() {
                let part = folder.join(format!("clip part {:03}.{to}", n + 1));
                let found = clip(&part, &part).unwrap().seconds;
                assert!((found - seconds).abs() < 0.1, "{name} {n}: {found}");
            }
            assert_eq!(std::fs::read_dir(folder).unwrap().count(), expected.len());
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

    #[test]
    fn apple_route_reduces_big_pictures_only_when_the_preset_allows_it() {
        assert_eq!(apple_prescale(None), Some(1080));
        assert_eq!(apple_prescale(Some("720p")), Some(1080));
        for keep in ["best", "2160p", "4k", "hevc-best", "hevc-2160p", "prores"] {
            assert_eq!(apple_prescale(Some(keep)), None, "{keep}");
        }
        // About 0.27 bytes a pixel measured; the guard asks for 0.4 plus sound.
        let one_minute_1080p = movie_for_apple_bytes(60.0, 1080, 30.0);
        assert!(
            (1_000_000_000..2_000_000_000).contains(&one_minute_1080p),
            "{one_minute_1080p}"
        );
        assert!(movie_for_apple_bytes(60.0, 360, 30.0) < one_minute_1080p / 8);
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
    fn a_target_size_is_never_exceeded() {
        let Some(engine) = media_engine() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        // Four seconds of moving noise, the hardest thing to compress.
        let mut seed = 7u32;
        for n in 0..100u32 {
            image::RgbImage::from_fn(320, 180, |x, y| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grain = (seed >> 25) as u8;
                image::Rgb([
                    grain + (x / 3) as u8,
                    grain + (y / 2) as u8,
                    grain + n as u8,
                ])
            })
            .save(dir.path().join(format!("n{n:03}.png")))
            .unwrap();
        }
        let to = if engine_encoders(&engine).iter().any(|e| e == "libvpx-vp9") {
            "webm"
        } else {
            "mp4"
        };
        let video = dir.path().join(format!("noise.{to}"));
        let mut args = encoder_args_for_test(to);
        args.truncate(4);
        args.extend(["-b:v", "8000k", "-an", "-f", container(to)].map(String::from));
        run_engine(
            &dir.path().join("n%03d.png"),
            &args,
            Some(&video),
            &Default::default(),
        )
        .unwrap();
        let original = std::fs::read(&video).unwrap();
        let fitted = |target: u64, more: FileToolOptions| {
            run(&request(
                "video-convert",
                vec![video.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    target_bytes: Some(target),
                    ..more
                },
            ))
        };
        for target in [400_000, 1_000_000] {
            let done = fitted(target, Default::default()).unwrap();
            let bytes = done.outputs[0].bytes;
            assert!(bytes <= target, "{bytes} for {target}");
            assert!(bytes > target / 2, "{bytes} leaves {target} mostly unused");
            let kept = clip(&done.outputs[0].path, &video).unwrap();
            assert_eq!((kept.width, kept.height), (320, 180));
            assert!((kept.seconds - 4.0).abs() < 0.2);
        }
        // Not possible, not both, and not for GIF.
        assert!(fitted(1_000, Default::default()).is_err());
        assert!(
            fitted(
                400_000,
                FileToolOptions {
                    quality: Some("high".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&video).unwrap(), original);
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
    fn video_speed_changes_the_length_of_picture_and_sound() {
        let Some(engine) = media_engine() else {
            return;
        };
        if !engine_encoders(&engine).iter().any(|e| e == "libvpx-vp9") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let source = clip_with_tone(&engine, dir.path(), "clip.webm", 4);
        let original = std::fs::read(&source).unwrap();
        for (speed, seconds, mute, to) in [
            (2.0, 2.0, false, "webm"),
            (0.5, 8.0, false, "webm"),
            (1.25, 3.2, true, "webm"),
            (2.0, 2.0, false, "gif"),
        ] {
            let done = run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    speed: Some(speed),
                    mute: mute.then_some(true),
                    name: Some(format!("{to} at {speed}")),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            if to == "gif" {
                let file = BufReader::new(std::fs::File::open(out).unwrap());
                let frames = image::codecs::gif::GifDecoder::new(file)
                    .unwrap()
                    .into_frames()
                    .count();
                assert!((22..=26).contains(&frames), "{frames}");
                continue;
            }
            let text = header(out).unwrap();
            let found = duration(&text).unwrap();
            assert!((found - seconds).abs() < 0.1, "{speed}: {found}");
            assert_eq!(text.contains("Audio: "), !mute, "{text}");
        }
        // A trim is in the source's own seconds.
        let done = run(&request(
            "video-convert",
            vec![source.clone()],
            FileToolOptions {
                to: Some("webm".into()),
                speed: Some(2.0),
                start: Some(1.0),
                end: Some(3.0),
                name: Some("trimmed".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let found = duration(&header(&done.outputs[0].path).unwrap()).unwrap();
        assert!((found - 1.0).abs() < 0.25, "{found}");
        assert!(
            run(&request(
                "video-convert",
                vec![source.clone()],
                FileToolOptions {
                    to: Some("webm".into()),
                    speed: Some(3.0),
                    ..Default::default()
                },
            ))
            .is_err()
        );
        assert_eq!(std::fs::read(&source).unwrap(), original);
    }

    /// A small VP9 clip with a tone, made by the engine.
    fn clip_with_tone(engine: &Path, dir: &Path, name: &str, seconds: u32) -> PathBuf {
        let frame = dir.join("frame.png");
        image::RgbImage::from_pixel(64, 64, image::Rgb([200, 40, 40]))
            .save(&frame)
            .unwrap();
        let sound = dir.join("tone.wav");
        crate::files::tests_support::tone(&sound, 440.0, seconds as f32);
        let out = dir.join(name);
        assert!(
            std::process::Command::new(engine)
                .args(["-v", "error", "-loop", "1", "-framerate", "25", "-t"])
                .arg(seconds.to_string())
                .arg("-i")
                .arg(&frame)
                .arg("-i")
                .arg(&sound)
                .args(["-c:v", "libvpx-vp9", "-c:a", "libopus", "-shortest"])
                .arg(&out)
                .status()
                .unwrap()
                .success()
        );
        out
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
