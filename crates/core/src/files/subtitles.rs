//! The subtitle tools: convert and retime subtitle files, take the subtitle
//! tracks out of a video, and add subtitle files to a video without
//! re-encoding it.
use super::subtitle_text::{self as text, Format, Subtitles};
use super::system_video::system_ffmpeg;
use super::video::{self, Job};
use super::{
    Context, FileToolCompleted, decode_text, detect_format, display_name, media_engine, stem,
};
use crate::Error;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub(crate) const READS: &[&str] = &["srt", "vtt", "ass", "ssa"];
pub(crate) const WRITES: &[&str] = &["srt", "vtt", "ass"];
/// Videos subtitles can be taken from or added to.
pub(crate) const VIDEO_READS: &[&str] = &["mkv", "webm", "mp4", "mov", "m4v"];
pub(crate) const ADD_READS: &[&str] = &[
    "mkv", "webm", "mp4", "mov", "m4v", "srt", "vtt", "ass", "ssa",
];
pub(crate) const ADD_WRITES: &[&str] = &["mkv", "webm", "mp4", "mov", "m4v"];
/// The largest timing move, in seconds.
const MAX_SHIFT: f64 = 24.0 * 3600.0;

fn format_of(path: &Path) -> Option<Format> {
    Format::named(&super::extension(path))
}

fn shift(ctx: &Context) -> Result<f64, Error> {
    let offset = ctx.options().offset.unwrap_or(0.0);
    if !offset.is_finite() || offset.abs() > MAX_SHIFT {
        return Err(Error::InvalidOptions(
            "Move the times by at most 24 hours either way.".into(),
        ));
    }
    Ok(offset)
}

/// Read one subtitle file and move its times.
fn load(ctx: &Context, input: &Path, done: &mut FileToolCompleted) -> Result<Subtitles, Error> {
    let format = format_of(input).ok_or_else(|| {
        Error::InvalidInput(format!(
            "{} isn't an SRT, VTT, ASS or SSA subtitle file.",
            display_name(input)
        ))
    })?;
    let file = crate::open_regular(input)?;
    if file.metadata()?.len() > text::MAX_BYTES {
        return Err(Error::InvalidInput(format!(
            "{} is larger than 20 MB, too large for a subtitle file.",
            display_name(input)
        )));
    }
    let mut bytes = Vec::new();
    file.take(text::MAX_BYTES).read_to_end(&mut bytes)?;
    let encoding = ctx.options().encoding.as_deref().filter(|e| *e != "auto");
    if encoding.is_none()
        && encoding_rs::Encoding::for_bom(&bytes).is_none()
        && std::str::from_utf8(&bytes).is_err()
    {
        done.notices.push(format!(
            "{} isn't UTF-8 and was read as Western European (Windows-1252). If letters look wrong, choose its encoding.",
            display_name(input)
        ));
    }
    let decoded = decode_text(&bytes, encoding)?;
    let mut subtitles = text::parse(&decoded, format).map_err(|e| match e {
        Error::InvalidInput(m) => Error::InvalidInput(format!("{}: {m}", display_name(input))),
        other => other,
    })?;
    let removed = subtitles.shift(shift(ctx)?)?;
    if removed > 0 {
        done.notices.push(format!(
            "{removed} subtitle{} ending before the start {} removed.",
            if removed == 1 { "" } else { "s" },
            if removed == 1 { "was" } else { "were" }
        ));
    }
    Ok(subtitles)
}

/// Write `subtitles` as `to` and read the result back before it is saved.
fn render(
    subtitles: &Subtitles,
    to: Format,
    done: &mut FileToolCompleted,
) -> Result<Vec<u8>, Error> {
    let (out, lost) = subtitles.write(to);
    let check = text::parse(&out, to).map_err(|_| Error::InvalidOutput)?;
    if check.cues.len() != subtitles.cues.len() {
        return Err(Error::InvalidOutput);
    }
    if let Some(lost) = lost
        && !done.notices.iter().any(|n| n == lost)
    {
        done.notices.push(lost.into());
    }
    Ok(out.into_bytes())
}

pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let chosen = ctx.target();
    if chosen.as_deref().is_some_and(|t| !WRITES.contains(&t)) {
        return Err(Error::InvalidOptions(
            "Subtitles save as SRT, VTT or ASS.".into(),
        ));
    }
    let offset = shift(ctx)?;
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Converting subtitles", i, ctx.inputs().len());
        let subtitles = load(ctx, input, done)?;
        let to = chosen
            .as_deref()
            .and_then(Format::named)
            .unwrap_or(subtitles.format);
        let bytes = render(&subtitles, to, done)?;
        let suffix = if offset != 0.0 { " retimed" } else { "" };
        let name = ctx.name_or(format!("{}{suffix}", stem(input)));
        ctx.publish(done, &bytes, input, to.extension(), Some(&name))?;
    }
    Ok(())
}

/// One subtitle track the engine reports.
#[derive(Debug, Clone, PartialEq)]
struct Track {
    codec: String,
    language: Option<String>,
}

fn tracks(header: &str) -> Vec<Track> {
    header
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("Stream #"))
        .filter_map(|line| {
            let (before, rest) = line.split_once("Subtitle: ")?;
            let codec = rest.split([' ', ',', '(']).next()?.to_string();
            let language = before
                .split_once('(')
                .and_then(|(_, l)| l.split_once(')'))
                .map(|(l, _)| l.to_string())
                .filter(|l| l != "und" && l.chars().all(|c| c.is_ascii_alphabetic()));
            Some(Track { codec, language })
        })
        .collect()
}

/// Subtitle codecs that are words; the others are pictures of words.
fn is_text(codec: &str) -> bool {
    matches!(
        codec,
        "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "mov_text" | "text"
    )
}

/// The engine's description of a video, after checking it is one.
fn describe(input: &Path) -> Result<String, Error> {
    if media_engine().is_none() {
        return Err(Error::CodecUnavailable(
            "This needs Filewirl's media engine, which isn't installed.".into(),
        ));
    }
    let format = detect_format(input)?;
    if !VIDEO_READS.contains(&format.as_str()) {
        return Err(Error::InvalidInput(format!(
            "{} isn't an MKV, WebM, MP4, MOV or M4V video.",
            display_name(input)
        )));
    }
    let header = video::header(input).unwrap_or_default();
    if !header.contains("Stream #") {
        return Err(Error::InvalidInput(format!(
            "{} couldn't be read. It may be damaged.",
            display_name(input)
        )));
    }
    Ok(header)
}

/// The bundled engine when it can do the job, else an installed FFmpeg.
fn job(input: &Path, decode: &[&str], encode: Option<&str>) -> Result<Job, Error> {
    let engine = media_engine().ok_or_else(|| {
        Error::CodecUnavailable("This needs Filewirl's media engine, which isn't installed.".into())
    })?;
    let decoders = super::media::engine_decoders(&engine);
    let encoders = super::media::engine_encoders(&engine);
    if decode.iter().all(|c| decoders.iter().any(|d| d == c))
        && encode.is_none_or(|c| encoders.iter().any(|e| e == c))
    {
        return Ok(Job::bundled(engine, &[input]));
    }
    if let Some(ffmpeg) = system_ffmpeg()
        && decode.iter().all(|c| ffmpeg.can_decode(c))
        && encode.is_none_or(|c| ffmpeg.encoders().iter().any(|e| e == c))
    {
        return Ok(Job::system(ffmpeg, &[input]));
    }
    Err(Error::CodecUnavailable(if encode == Some("mov_text") {
        "Adding subtitles to MP4 or MOV needs an encoder Filewirl's media engine doesn't include. Save as MKV instead, or install FFmpeg.".into()
    } else {
        format!(
            "Filewirl's media engine can't read the {} subtitles in this video. Installing FFmpeg adds them.",
            decode.join(" and ")
        )
    }))
}

/// A private folder for the engine's text files.
fn workspace() -> Result<tempfile::TempDir, Error> {
    Ok(tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("subs"))
        .tempdir()?)
}

/// Extract text track `index` of `input` into `dir`.
fn extract_track(
    ctx: &Context,
    input: &Path,
    index: usize,
    codec: &str,
    dir: &Path,
) -> Result<Subtitles, Error> {
    let job = job(input, &[codec], Some("subrip"))?;
    let out = dir.join(format!("track{index}.srt"));
    let map = format!("0:s:{index}");
    let options = ["-map", map.as_str(), "-c:s", "subrip", "-f", "srt"].map(String::from);
    video::encode(
        ctx,
        &job,
        input,
        &[(Vec::new(), input)],
        &options,
        &out,
        0.0,
    )?;
    let bytes = std::fs::read(&out)?;
    if bytes.len() as u64 > text::MAX_BYTES {
        return Err(Error::InvalidOutput);
    }
    text::parse(&decode_text(&bytes, None)?, Format::Srt).map_err(|_| {
        Error::InvalidInput(format!(
            "Subtitle track {} of {} is empty or damaged.",
            index + 1,
            display_name(input)
        ))
    })
}

pub(crate) fn extract(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "srt".into());
    let to = Format::named(&to)
        .ok_or_else(|| Error::InvalidOptions("Subtitles save as SRT, VTT or ASS.".into()))?;
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Reading subtitles", i, ctx.inputs().len());
        let found = tracks(&describe(input)?);
        if found.is_empty() {
            return Err(Error::InvalidInput(format!(
                "{} has no subtitle tracks. Words drawn into the picture can't be extracted.",
                display_name(input)
            )));
        }
        let pictures = found.iter().filter(|t| !is_text(&t.codec)).count();
        if pictures == found.len() {
            return Err(Error::InvalidInput(format!(
                "The subtitles in {} are pictures (from a disc or broadcast), which can't be turned into text here.",
                display_name(input)
            )));
        }
        if pictures > 0 {
            done.notices.push(format!(
                "{pictures} picture subtitle track{} skipped; only text subtitles can be extracted.",
                if pictures == 1 { " was" } else { "s were" }
            ));
        }
        let dir = workspace()?;
        let text_tracks = found.len() - pictures;
        // Every track is read before the first is saved, so a file that fails
        // half way leaves nothing behind.
        let mut ready = Vec::new();
        for (index, track) in found.iter().enumerate() {
            if !is_text(&track.codec) {
                continue;
            }
            let subtitles = extract_track(ctx, input, index, &track.codec, dir.path())?;
            if matches!(track.codec.as_str(), "ass" | "ssa") {
                let note = "ASS styles and positions aren't kept when extracting; the words and timing are.";
                if !done.notices.iter().any(|n| n == note) {
                    done.notices.push(note.into());
                }
            }
            let bytes = render(&subtitles, to, done)?;
            let mut name = stem(input);
            if let Some(language) = &track.language {
                name.push('.');
                name.push_str(language);
            }
            if text_tracks > 1 {
                name.push_str(&format!(" track {}", index + 1));
            }
            let name = if text_tracks == 1 {
                ctx.name_or(name)
            } else {
                name
            };
            ready.push((bytes, name));
        }
        for (bytes, name) in ready {
            ctx.publish(done, &bytes, input, to.extension(), Some(&name))?;
        }
    }
    Ok(())
}

fn language(ctx: &Context) -> Result<Option<String>, Error> {
    let Some(code) = ctx.options().language.as_deref().filter(|l| !l.is_empty()) else {
        return Ok(None);
    };
    if code.len() == 3 && code.bytes().all(|b| b.is_ascii_lowercase()) {
        Ok(Some(code.into()))
    } else {
        Err(Error::InvalidOptions(
            "A language is a three-letter code such as eng, spa or hin.".into(),
        ))
    }
}

pub(crate) fn add(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let (subtitle_files, videos): (Vec<&PathBuf>, Vec<&PathBuf>) =
        ctx.inputs().iter().partition(|p| format_of(p).is_some());
    let [video_file] = videos[..] else {
        return Err(Error::InvalidInput(
            "Choose one video and at least one SRT, VTT or ASS subtitle file.".into(),
        ));
    };
    if subtitle_files.is_empty() || subtitle_files.len() > 16 {
        return Err(Error::InvalidInput(
            "Choose one video and 1 to 16 subtitle files.".into(),
        ));
    }
    let header = describe(video_file)?;
    let streams = super::system_video::streams(&header);
    if streams.video.is_none() {
        return Err(Error::InvalidInput(format!(
            "{} has no picture.",
            display_name(video_file)
        )));
    }
    let source = detect_format(video_file)?;
    let to = ctx
        .target()
        .unwrap_or_else(|| if source == "webm" { "webm" } else { "mkv" }.into());
    if !ADD_WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Videos with subtitles save as MKV, WebM, MP4, MOV or M4V.".into(),
        ));
    }
    if to == "webm"
        && !(matches!(streams.video.as_deref(), Some("vp8" | "vp9" | "av1"))
            && matches!(streams.audio.as_deref(), None | Some("opus" | "vorbis")))
    {
        return Err(Error::InvalidOptions(
            "WebM can't hold this video's picture or sound without re-encoding. Save as MKV instead."
                .into(),
        ));
    }
    let language = language(ctx)?;
    let apple = matches!(to.as_str(), "mp4" | "mov" | "m4v");

    // Existing subtitle tracks that the new container can carry unchanged, and
    // those that are converted.
    let existing = tracks(&header);
    let carries = |codec: &str| match to.as_str() {
        "mkv" => matches!(
            codec,
            "subrip" | "ass" | "ssa" | "webvtt" | "hdmv_pgs_subtitle" | "dvd_subtitle"
        ),
        "webm" => codec == "webvtt",
        _ => codec == "mov_text",
    };
    let kept: Vec<usize> = (0..existing.len())
        .filter(|&i| carries(&existing[i].codec))
        .collect();
    if kept.len() < existing.len() {
        done.notices.push(format!(
            "{} existing subtitle track(s) can't be copied into {} and were left out.",
            existing.len() - kept.len(),
            to.to_uppercase()
        ));
    }

    // Each new file is rewritten with its times moved, in a form the engine
    // reads and the container holds.
    let dir = workspace()?;
    let mut prepared = Vec::new();
    for (i, file) in subtitle_files.iter().enumerate() {
        let subtitles = load(ctx, file, done)?;
        let form = match to.as_str() {
            "webm" => Format::Vtt,
            "mkv" if subtitles.format == Format::Ass => Format::Ass,
            _ => Format::Srt,
        };
        let bytes = render(&subtitles, form, done)?;
        let path = dir.path().join(format!("new{i}.{}", form.extension()));
        std::fs::File::create(&path)?.write_all(&bytes)?;
        let codec = match form {
            Format::Srt => "subrip",
            Format::Vtt => "webvtt",
            Format::Ass => "ass",
        };
        prepared.push((path, codec, subtitles.cues.len()));
    }

    // Copying needs no codec; MP4 text does, and so does reading each new file.
    let decode: Vec<&str> = if apple {
        prepared.iter().map(|p| p.1).collect()
    } else {
        Vec::new()
    };
    let job = job(video_file, &decode, apple.then_some("mov_text"))?;
    let mut inputs: Vec<(Vec<String>, &Path)> = vec![(Vec::new(), video_file.as_path())];
    inputs.extend(prepared.iter().map(|p| (Vec::new(), p.0.as_path())));
    let mut options: Vec<String> = ["-map", "0:v", "-map", "0:a?"].map(String::from).into();
    for i in &kept {
        options.extend(["-map".into(), format!("0:s:{i}")]);
    }
    for i in 0..prepared.len() {
        options.extend(["-map".into(), format!("{}:s:0", i + 1)]);
    }
    options.extend(["-c", "copy"].map(String::from));
    for n in kept.len()..kept.len() + prepared.len() {
        options.push(format!("-c:s:{n}"));
        options.push(if apple {
            "mov_text".into()
        } else {
            "copy".into()
        });
        if let Some(language) = &language {
            options.extend([format!("-metadata:s:s:{n}"), format!("language={language}")]);
        }
    }
    let muxer = match to.as_str() {
        "mkv" => "matroska",
        "webm" => "webm",
        "mov" => "mov",
        _ => "mp4",
    };
    options.extend(["-f".into(), muxer.into()]);

    let stage = ctx.stage(video_file)?;
    let (seconds, _) = video::source(video_file);
    ctx.step("Adding subtitles", 0, 1);
    video::encode(
        ctx,
        &job,
        video_file,
        &inputs,
        &options,
        stage.path(),
        seconds,
    )?;

    // Read the result back: the picture is there, every track is there, and the
    // new tracks hold what was put in.
    let written = video::header(stage.path()).ok_or(Error::InvalidOutput)?;
    let after = tracks(&written);
    let now = super::system_video::streams(&written);
    if now.video != streams.video
        || now.audio != streams.audio
        || after.len() != kept.len() + prepared.len()
    {
        return Err(Error::InvalidOutput);
    }
    if !apple {
        for (i, (_, _, cues)) in prepared.iter().enumerate() {
            let index = kept.len() + i;
            let back = extract_track(ctx, stage.path(), index, &after[index].codec, dir.path())?;
            if back.cues.len() != *cues {
                return Err(Error::InvalidOutput);
            }
        }
    }
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} subtitled", stem(video_file)));
    ctx.publish_stage(done, stage, video_file, &to, Some(&name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_stream_lines_are_read() {
        let header = "  Stream #0:0: Video: vp9\n  Stream #0:2(eng): Subtitle: subrip (srt) (default)\n  Stream #0:3[0x4](und): Subtitle: hdmv_pgs_subtitle\n";
        assert_eq!(
            tracks(header),
            [
                Track {
                    codec: "subrip".into(),
                    language: Some("eng".into())
                },
                Track {
                    codec: "hdmv_pgs_subtitle".into(),
                    language: None
                }
            ]
        );
    }
}
