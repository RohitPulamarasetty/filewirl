//! What a person needs to see before and after a media task: the file's facts,
//! one still picture (for video the window can't play) and a small waveform.
//! Nothing is written next to the file.
use super::media::{engine_command, waveform};
use super::video_colour::{Goal, Tools, colour};
use super::{FileFamily, inspect_file, video};
use crate::system_frames::Span;
use crate::{Cancellation, Error};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

/// Longer soundtracks take too long to read for a decoration.
const WAVEFORM_SECONDS: f64 = 20.0 * 60.0;
const WAVEFORM_BUCKETS: usize = 400;
/// Keeps the worker reply well inside its size limit.
const MAX_FRAME_BYTES: u64 = 150 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaPreview {
    /// Length, when the file says.
    pub seconds: Option<f64>,
    pub details: Vec<(String, String)>,
    /// A JPEG at the requested time, base64; needs the media engine.
    pub frame: Option<String>,
    /// Loudness peaks from 0 to 255; empty when not asked for or too long.
    pub peaks: Vec<u8>,
}

pub fn media_preview(
    path: &Path,
    at: Option<f64>,
    want_waveform: bool,
    cancel: &Cancellation,
) -> Result<MediaPreview, Error> {
    if at.is_some_and(|t| !(0.0..1e7).contains(&t)) {
        return Err(Error::InvalidOptions(
            "Times must be zero or more seconds.".into(),
        ));
    }
    let report = inspect_file(path, cancel)?;
    if !matches!(report.family, FileFamily::Audio | FileFamily::Video) {
        // A GIF or picture result needs no facts from here.
        return Ok(MediaPreview::default());
    }
    let seconds = video::header(path)
        .and_then(|text| video::duration(&text))
        .or_else(|| {
            report
                .details
                .iter()
                .find(|d| d.0 == "Duration")
                .and_then(|(_, v)| {
                    v.split(':')
                        .try_fold(0.0, |t, p| Some(t * 60.0 + p.parse::<f64>().ok()?))
                })
        });
    let frame = match at {
        Some(at) if report.family == FileFamily::Video => still(path, at, cancel)?,
        _ => None,
    };
    let peaks = if want_waveform && seconds.is_some_and(|s| s <= WAVEFORM_SECONDS) {
        match waveform(path, WAVEFORM_BUCKETS, cancel) {
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            // A silent video or an unreadable track simply has no waveform.
            other => other.unwrap_or_default(),
        }
    } else {
        Vec::new()
    };
    Ok(MediaPreview {
        seconds,
        details: report.details,
        frame,
        peaks,
    })
}

/// One frame at `at` seconds, scaled to fit 640 × 360.
fn still(path: &Path, at: f64, cancel: &Cancellation) -> Result<Option<String>, Error> {
    let Some(command) = engine_command() else {
        return Ok(None);
    };
    // Phone video is decoded by the system first, just the picture wanted.
    let mut decoded = None;
    let text = super::video::header(path).unwrap_or_default();
    if let Some(codec) = super::system_video::streams(&text).video
        && let Some(engine) = super::media_engine()
        && !super::media::engine_decoders(&engine).contains(&codec)
    {
        // Without a system decoder, an FFmpeg the person installed makes the still.
        if !super::system_video::system_decodes(&codec) {
            return match super::system_video::system_ffmpeg().filter(|f| f.can_decode(&codec)) {
                Some(ffmpeg) => picture(ffmpeg.command(), false, path, at, &text, cancel),
                None => Ok(None),
            };
        }
        let span = Span {
            start: Some(at),
            end: None,
            single: true,
        };
        match super::system_video::bridge_with_system_decoder(&engine, path, &text, span, cancel) {
            Ok(copy) => decoded = Some(copy),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(_) => return Ok(None),
        }
    }
    let Some(copy) = decoded else {
        let ours = super::media_engine().is_some();
        return picture(command, ours, path, at, &text, cancel);
    };
    let text = super::video::header(&copy).unwrap_or_default();
    picture(command, true, &copy, 0.0, &text, cancel)
}

/// Runs an FFmpeg-style program that saves the picture at `at` seconds.
fn picture(
    mut command: std::process::Command,
    ours: bool,
    path: &Path,
    at: f64,
    header: &str,
    cancel: &Cancellation,
) -> Result<Option<String>, Error> {
    let tools = Tools {
        scale_labels: ours,
        encoder_labels: true,
    };
    let chain = colour(header, Goal::Jpeg, tools).around(vec![
        "scale=trunc(iw*min(1\\,min(640/iw\\,360/ih))/2)*2:-2".into(),
    ]);
    let output = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("still"))
        .suffix(".jpg")
        .tempfile()?
        .into_temp_path();
    let local = |p: &Path| {
        let mut value = std::ffi::OsString::from("file:");
        value.push(p);
        value
    };
    let mut child = command
        .args(["-hide_banner", "-nostdin", "-v", "error", "-y"])
        .args(["-protocol_whitelist", "file", "-ss"])
        .arg(format!("{at:.3}"))
        .arg("-i")
        .arg(local(path))
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf"])
        .arg(chain.join(","))
        .args(["-c:v", "mjpeg", "-q:v", "6", "-pix_fmt", "yuvj420p"])
        .args(["-update", "1", "-f", "image2"])
        .arg(local(&output))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let started = Instant::now();
    let status = loop {
        if cancel.check().is_err() || started.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            cancel.check()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let size = std::fs::metadata(&output).map_or(0, |m| m.len());
    if !status.success() || size == 0 || size > MAX_FRAME_BYTES {
        return Ok(None);
    }
    Ok(Some(STANDARD.encode(std::fs::read(&output)?)))
}
