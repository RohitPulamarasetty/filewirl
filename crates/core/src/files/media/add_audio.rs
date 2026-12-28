//! Replace a video's sound with another recording, or mix the two. The
//! picture is copied without re-encoding; only the sound track is new.
use super::{
    Decoder, Resampler, WavWriter, afconvert_args, decodable, mix, open_audio, run_tool,
    system_media_available, verify_audio,
};
use crate::files::system_video::{pick_aac, streams, system_ffmpeg};
use crate::files::video::{self, Job};
use crate::files::{Context, FileToolCompleted, detect_format, display_name, stem};
use crate::{Cancellation, Error};
use std::{
    collections::VecDeque,
    io::BufWriter,
    path::{Path, PathBuf},
};

const RATE: u32 = 48_000;
/// Stereo frames mixed at a time.
const BLOCK: usize = 4096;
/// Longest sound track written: the most a 16-bit stereo WAV holds, roughly.
const MAX_SECONDS: f64 = 6.0 * 3600.0 - 60.0;

/// One recording as a stream of 48 kHz stereo.
struct Track {
    path: PathBuf,
    decoder: Option<Decoder>,
    resampler: Option<Resampler>,
    ready: VecDeque<f32>,
    looping: bool,
    /// Frames of silence before the recording starts.
    lead: u64,
    /// Frames of the recording still to pass over.
    skip: u64,
    /// Frames heard from the current pass, so an empty file can't loop forever.
    heard: u64,
    gain: f32,
}

impl Track {
    fn new(path: PathBuf, gain_db: f64, offset: f64, looping: bool) -> Result<Self, Error> {
        Ok(Track {
            decoder: Some(open_audio(&path)?),
            path,
            resampler: None,
            ready: VecDeque::new(),
            looping,
            lead: (offset.max(0.0) * f64::from(RATE)) as u64,
            skip: (-offset.min(0.0) * f64::from(RATE)) as u64,
            heard: 0,
            gain: 10f32.powf(gain_db as f32 / 20.0),
        })
    }

    /// Decode until `frames` stereo frames are ready or the recording ends.
    fn fill(&mut self, frames: usize, cancel: &Cancellation) -> Result<(), Error> {
        let mut mixed = Vec::new();
        let mut resampled = Vec::new();
        while self.ready.len() < frames * 2 {
            cancel.check()?;
            let Some(d) = self.decoder.as_mut() else {
                break;
            };
            let (rate, channels) = (d.rate, d.channels);
            mixed.clear();
            match d.next()? {
                Some(block) => mix(block, channels, 2, &mut mixed),
                None => {
                    if let Some(r) = self.resampler.as_mut() {
                        resampled.clear();
                        r.finish(&mut resampled);
                        // The padding that flushes the filter is not sound.
                        let tail = 2 * (r.taps as u64 * u64::from(RATE) / u64::from(rate)) as usize;
                        resampled.truncate(tail.min(resampled.len()));
                        self.ready.extend(&resampled);
                    }
                    self.resampler = None;
                    self.decoder = if self.looping && self.heard > 0 {
                        self.heard = 0;
                        Some(open_audio(&self.path)?)
                    } else {
                        None
                    };
                    continue;
                }
            }
            let samples = if rate == RATE {
                &mixed
            } else {
                let r = self
                    .resampler
                    .get_or_insert_with(|| Resampler::new(rate, RATE, 2));
                resampled.clear();
                r.push(&mixed, &mut resampled);
                &resampled
            };
            let count = (samples.len() / 2) as u64;
            self.heard += count;
            let skipped = self.skip.min(count);
            self.skip -= skipped;
            self.ready.extend(&samples[skipped as usize * 2..]);
        }
        Ok(())
    }

    /// Add this recording's next block to `out`, which is stereo.
    fn add_to(&mut self, out: &mut [f32], cancel: &Cancellation) -> Result<(), Error> {
        let frames = out.len() / 2;
        let quiet = self.lead.min(frames as u64) as usize;
        self.lead -= quiet as u64;
        self.fill(frames - quiet, cancel)?;
        for sample in &mut out[quiet * 2..] {
            let Some(next) = self.ready.pop_front() else {
                break;
            };
            *sample += next * self.gain;
        }
        Ok(())
    }
}

/// Mix `tracks` into a stereo WAV exactly `seconds` long. Returns whether the
/// sum went past full scale.
fn render(
    ctx: &Context,
    tracks: &mut [Track],
    seconds: f64,
    out: &tempfile::NamedTempFile,
) -> Result<bool, Error> {
    let total = (seconds * f64::from(RATE)).round() as u64;
    let mut wav = WavWriter::new(BufWriter::new(out.reopen()?), RATE, 2, 16)?;
    let mut block = vec![0.0f32; BLOCK * 2];
    let mut done = 0u64;
    let mut clipped = false;
    while done < total {
        ctx.cancel.check()?;
        let frames = (total - done).min(BLOCK as u64) as usize;
        let part = &mut block[..frames * 2];
        part.fill(0.0);
        for track in tracks.iter_mut() {
            track.add_to(part, ctx.cancel)?;
        }
        clipped |= part.iter().any(|s| s.abs() > 1.0);
        wav.write(part)?;
        done += frames as u64;
    }
    wav.finish()?;
    Ok(clipped)
}

/// Whether `container` holds a picture coded with `codec` as it is.
fn holds(container: &str, codec: &str) -> bool {
    match container {
        "mkv" => true,
        "webm" => matches!(codec, "vp8" | "vp9" | "av1"),
        "mov" => matches!(codec, "h264" | "hevc" | "mpeg4" | "mjpeg" | "prores"),
        _ => matches!(codec, "h264" | "hevc" | "mpeg4" | "vp9" | "av1"),
    }
}

fn number(value: Option<f64>, low: f64, high: f64, message: &str) -> Result<f64, Error> {
    let value = value.unwrap_or(0.0);
    if value.is_finite() && (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(Error::InvalidOptions(message.into()))
    }
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let o = ctx.options();
    let [picture, sound] = ctx.inputs() else {
        return Err(Error::InvalidInput(
            "Choose two files: the video first, then the audio to add.".into(),
        ));
    };
    let mix_in = match o.audio_mode.as_deref() {
        None | Some("replace") => false,
        Some("mix") => true,
        Some(_) => {
            return Err(Error::InvalidOptions(
                "Added audio can replace the video's sound or mix with it.".into(),
            ));
        }
    };
    let volume = "Choose a volume change between -60 and +30 dB.";
    let gain = number(o.gain_db, -60.0, 30.0, volume)?;
    let original_gain = number(o.original_gain_db, -60.0, 30.0, volume)?;
    let offset = number(
        o.offset,
        -36_000.0,
        36_000.0,
        "Choose an offset in seconds.",
    )?;
    if !mix_in && o.original_gain_db.is_some() {
        return Err(Error::InvalidOptions(
            "The video's own volume only matters when mixing.".into(),
        ));
    }

    let format = detect_format(picture)?;
    if !video::ENGINE_READS.contains(&format.as_str()) {
        return Err(Error::InvalidInput(format!(
            "{} isn't a video. Choose the video first, then the audio.",
            display_name(picture)
        )));
    }
    let engine = super::media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let text = video::header(picture).unwrap_or_default();
    let found = streams(&text);
    let codec = found
        .video
        .ok_or_else(|| Error::InvalidInput(format!("{} has no picture.", display_name(picture))))?;
    let seconds = video::duration(&text).ok_or_else(|| {
        Error::InvalidInput(format!(
            "{} doesn't say how long it is.",
            display_name(picture)
        ))
    })?;
    if seconds > MAX_SECONDS {
        return Err(Error::InvalidInput(
            "Sound can be added to videos under six hours long.".into(),
        ));
    }
    if offset >= seconds {
        return Err(Error::InvalidOptions(
            "The offset is past the end of the video.".into(),
        ));
    }
    let to = ctx.target().unwrap_or_else(|| {
        let own = super::super::extension(picture);
        if video::JOIN_WRITES.contains(&own.as_str()) {
            own
        } else {
            "mkv".into()
        }
    });
    if !video::JOIN_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Save as MP4, MOV, M4V, WebM or MKV.".into(),
        ));
    }
    if !holds(&to, &codec) {
        return Err(Error::InvalidOptions(format!(
            "{} can't hold this video's {} picture without re-encoding it. Save as MKV, or convert the video first.",
            to.to_uppercase(),
            codec.to_uppercase()
        )));
    }

    // Which program muxes, and how the new sound is coded.
    let mut job = Job::bundled(engine, &[picture.as_path()]);
    let has = |job: &Job, name: &str| job.encoders.iter().any(|e| e == name);
    let mut apple = false;
    let audio_codec: Vec<String> = if to == "webm" || (to == "mkv" && has(&job, "libopus")) {
        if !has(&job, "libopus") {
            return Err(Error::CodecUnavailable(
                "This copy of Filewirl can't write Opus sound.".into(),
            ));
        }
        ["-c:a", "libopus", "-b:a", "160k"]
            .map(String::from)
            .to_vec()
    } else if to == "mkv" {
        ["-c:a", "flac"].map(String::from).to_vec()
    } else {
        let mut name = pick_aac(&job.encoders);
        if name.is_none()
            && let Some(ffmpeg) = system_ffmpeg()
            && let Some(found) = pick_aac(&ffmpeg.encoders())
        {
            job = Job::system(ffmpeg, &[picture.as_path()]);
            name = Some(found);
        }
        match name {
            Some(name) => ["-c:a", name, "-b:a", "192k"].map(String::from).to_vec(),
            None if system_media_available() => {
                apple = true;
                ["-c:a", "copy"].map(String::from).to_vec()
            }
            None => {
                return Err(Error::CodecUnavailable(format!(
                    "{} needs AAC sound, and this computer has no AAC encoder Filewirl can use. Save as MKV or WebM (where the picture allows), or install FFmpeg.",
                    to.to_uppercase()
                )));
            }
        }
    };

    ctx.step("decoding", 0, 1000);
    let (added, _added) = decodable(sound, ctx.cancel)?;
    let mut tracks = vec![Track::new(
        added,
        gain,
        offset,
        o.loop_audio.unwrap_or(false),
    )?];
    let mut _original = None;
    if mix_in {
        if found.audio.is_some() {
            let (own, guard) = decodable(picture, ctx.cancel)?;
            _original = guard;
            tracks.push(Track::new(own, original_gain, 0.0, false)?);
        } else {
            done.notices.push(format!(
                "{} has no sound of its own, so there was nothing to mix with.",
                display_name(picture)
            ));
        }
    }
    let mixed = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("mix"))
        .suffix(".wav")
        .tempfile()?;
    if render(ctx, &mut tracks, seconds, &mixed)? {
        done.notices.push(
            "The mixed sound reached full scale and was clipped in places. Lower one of the volumes.".into(),
        );
    }
    let encoded = if apple {
        let target = tempfile::Builder::new()
            .prefix(&crate::scratch::temporary_prefix("mix"))
            .suffix(".m4a")
            .tempfile()?;
        let mut args: Vec<std::ffi::OsString> = afconvert_args("m4a", 16, Some(192), None, false)
            .into_iter()
            .map(Into::into)
            .collect();
        args.push(mixed.path().into());
        args.push(target.path().into());
        let refs: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_os_str()).collect();
        run_tool("/usr/bin/afconvert", &refs, ctx.cancel)?;
        Some(target)
    } else {
        None
    };
    let audio: &Path = encoded.as_ref().unwrap_or(&mixed).path();

    let mut options: Vec<String> = [
        "-map",
        "0:V:0",
        "-map",
        "1:a:0",
        "-c:v",
        "copy",
        "-map_metadata",
        "0",
    ]
    .map(String::from)
    .to_vec();
    options.extend(audio_codec);
    if matches!(to.as_str(), "mp4" | "mov" | "m4v") {
        // Apple players need this name for HEVC.
        if codec == "hevc" {
            options.extend(["-tag:v", "hvc1"].map(String::from));
        }
        options.extend(["-movflags", "+faststart"].map(String::from));
    }
    options.extend(["-f".into(), video::container(&to).into()]);
    let staged = ctx.stage(picture)?;
    video::encode(
        ctx,
        &job,
        picture,
        &[(Vec::new(), picture.as_path()), (Vec::new(), audio)],
        &options,
        staged.path(),
        seconds,
    )?;

    // The result has the same picture, a sound track and the same length.
    let written = video::header(staged.path()).ok_or(Error::InvalidOutput)?;
    let after = streams(&written);
    if after.video.as_deref() != Some(codec.as_str())
        || after.audio.is_none()
        || video::duration(&written).is_none_or(|d| (d - seconds).abs() > 0.5)
    {
        return Err(Error::InvalidOutput);
    }
    verify_audio(staged.path(), ctx.cancel)?;
    let name = o
        .name
        .clone()
        .unwrap_or_else(|| format!("{} with audio", stem(picture)));
    ctx.publish_stage(done, staged, picture, &to, Some(&name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::{request, run, tone};

    /// The loudness of one frequency in a stretch of decoded sound, 0 to 1.
    fn level(path: &Path, hertz: f64, from: f64, to: f64) -> f64 {
        let (read, _guard) = decodable(path, &Cancellation::default()).unwrap();
        let mut d = open_audio(&read).unwrap();
        let (mut at, mut sin, mut cos, mut n) = (0u64, 0.0, 0.0, 0u64);
        while let Some(block) = d.next().unwrap() {
            let block = block.to_vec();
            for frame in block.chunks(d.channels) {
                let t = at as f64 / f64::from(d.rate);
                if (from..to).contains(&t) {
                    let phase = t * hertz * std::f64::consts::TAU;
                    sin += f64::from(frame[0]) * phase.sin();
                    cos += f64::from(frame[0]) * phase.cos();
                    n += 1;
                }
                at += 1;
            }
        }
        2.0 * (sin * sin + cos * cos).sqrt() / n.max(1) as f64
    }

    /// Only the picture packets, as the engine reads them.
    fn picture(engine: &Path, path: &Path, dir: &Path) -> Vec<u8> {
        let out = dir.join("picture.mkv");
        assert!(
            std::process::Command::new(engine)
                .args(["-v", "error", "-y", "-i"])
                .arg(path)
                .args(["-map", "0:v", "-c", "copy", "-map_metadata", "-1"])
                .args(["-fflags", "+bitexact"])
                .arg(&out)
                .status()
                .unwrap()
                .success()
        );
        std::fs::read(out).unwrap()
    }

    fn make(engine: &Path, dir: &Path, name: &str, codecs: &[&str]) -> PathBuf {
        let frame = dir.join("frame.png");
        image::RgbImage::from_pixel(64, 64, image::Rgb([40, 40, 200]))
            .save(&frame)
            .unwrap();
        let wav = dir.join("own.wav");
        tone(&wav, 400.0, 4.0);
        let out = dir.join(name);
        assert!(
            std::process::Command::new(engine)
                .args([
                    "-v",
                    "error",
                    "-loop",
                    "1",
                    "-framerate",
                    "25",
                    "-t",
                    "4",
                    "-i"
                ])
                .arg(&frame)
                .arg("-i")
                .arg(&wav)
                .args(codecs)
                .arg("-shortest")
                .arg(&out)
                .status()
                .unwrap()
                .success()
        );
        out
    }

    #[test]
    fn replaces_mixes_offsets_and_loops_without_touching_the_picture() {
        let Some(engine) = super::super::media_engine() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let video = make(
            &engine,
            dir.path(),
            "clip.webm",
            &["-c:v", "libvpx-vp9", "-c:a", "libopus"],
        );
        let music = dir.path().join("music.wav");
        tone(&music, 1000.0, 1.0);
        let before = std::fs::read(&video).unwrap();
        let packets = picture(&engine, &video, dir.path());
        let go = |name: &str, options: FileToolOptions| {
            let done = run(&request(
                "video-add-audio",
                vec![video.clone(), music.clone()],
                FileToolOptions {
                    name: Some(name.into()),
                    ..options
                },
            ))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            let out = done.outputs[0].path.clone();
            assert_eq!(picture(&engine, &out, dir.path()), packets, "{name}");
            out
        };

        // Replaced: the video's own tone is gone, and one second of music
        // is followed by silence.
        let out = go("replace", Default::default());
        assert!(level(&out, 400.0, 0.2, 0.8) < 0.02);
        assert!(level(&out, 1000.0, 0.2, 0.8) > 0.35);
        assert!(level(&out, 1000.0, 2.0, 3.0) < 0.02);
        let seconds = video::duration(&video::header(&out).unwrap()).unwrap();
        assert!((seconds - 4.0).abs() < 0.2, "{seconds}");

        // Looped to the end.
        let out = go(
            "loop",
            FileToolOptions {
                loop_audio: Some(true),
                ..Default::default()
            },
        );
        assert!(level(&out, 1000.0, 3.1, 3.8) > 0.35);

        // Offset, and mixed with the original at a lower volume.
        let out = go(
            "mix",
            FileToolOptions {
                audio_mode: Some("mix".into()),
                offset: Some(2.0),
                original_gain_db: Some(-6.0),
                gain_db: Some(-6.0),
                ..Default::default()
            },
        );
        assert!(level(&out, 1000.0, 0.5, 1.5) < 0.02);
        let music_level = level(&out, 1000.0, 2.2, 2.8);
        let own_level = level(&out, 400.0, 2.2, 2.8);
        assert!((0.19..0.30).contains(&music_level), "{music_level}");
        assert!((0.19..0.30).contains(&own_level), "{own_level}");
        assert_eq!(std::fs::read(&video).unwrap(), before);

        // VP9 into MOV would need re-encoding.
        let refused = run(&request(
            "video-add-audio",
            vec![video.clone(), music.clone()],
            FileToolOptions {
                to: Some("mov".into()),
                ..Default::default()
            },
        ));
        assert!(matches!(refused, Err(Error::InvalidOptions(_))));
    }

    /// MP4 with the picture copied: AAC comes from macOS or an installed FFmpeg.
    #[test]
    fn writes_mp4_with_new_aac_sound_where_an_encoder_exists() {
        let Some(engine) = super::super::media_engine() else {
            return;
        };
        if !system_media_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let video = make(
            &engine,
            dir.path(),
            "clip.mp4",
            &["-c:v", "libvpx-vp9", "-c:a", "alac"],
        );
        let music = dir.path().join("music.wav");
        tone(&music, 1000.0, 4.0);
        let done = run(&request(
            "video-add-audio",
            vec![video.clone(), music],
            Default::default(),
        ))
        .unwrap();
        let out = &done.outputs[0].path;
        assert!(video::header(out).unwrap().contains("Audio: aac"));
        assert!(level(out, 1000.0, 1.0, 3.0) > 0.35);
        assert_eq!(
            picture(&engine, out, dir.path()),
            picture(&engine, &video, dir.path())
        );
    }
}
