//! Audio editing beyond conversion: removing silent stretches, changing
//! playback speed, cutting a recording into equal parts and editing tags.
use super::*;
use crate::files::FileToolRequest;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use symphonia::core::meta::{StandardTag, Tag};

/// The most parts one split writes.
const MAX_PARTS: u64 = 5_000;

/// Settings that only make sense for a single recording.
pub(super) fn refuse_single_only(ctx: &Context) -> Result<(), Error> {
    let o = ctx.options();
    if o.speed.is_some() || o.remove_silence == Some(true) {
        return Err(Error::InvalidOptions(
            "Speed and silence removal work on one recording at a time, not on a join.".into(),
        ));
    }
    Ok(())
}

pub(super) fn validate(ctx: &Context) -> Result<(), Error> {
    let o = ctx.options();
    if o.speed.is_some_and(|s| !(0.5..=3.0).contains(&s)) {
        return Err(Error::InvalidOptions(
            "Choose a speed from 0.5 to 3 times.".into(),
        ));
    }
    if o.speed.is_some() && media_engine().is_none() {
        return Err(Error::CodecUnavailable(
            "Changing speed needs Filewirl's media engine, which isn't installed.".into(),
        ));
    }
    if o.silence_db.is_some_and(|d| !(-80.0..=-20.0).contains(&d)) {
        return Err(Error::InvalidOptions(
            "Count as silence anything from -80 to -20 dB.".into(),
        ));
    }
    if o.silence_seconds
        .is_some_and(|s| !(0.2..=10.0).contains(&s))
    {
        return Err(Error::InvalidOptions(
            "Shorten pauses of 0.2 to 10 seconds or longer.".into(),
        ));
    }
    Ok(())
}

/// Shorten every silent stretch of one of our staged PCM WAV files to a brief
/// pause, copying the audible samples unchanged. Returns the seconds removed.
pub(super) fn remove_silence(
    wav: &Path,
    out: &mut File,
    db: f64,
    seconds: f64,
    cancel: &Cancellation,
) -> Result<f64, Error> {
    let mut input = BufReader::new(File::open(wav)?);
    let mut header = [0u8; 44];
    input.read_exact(&mut header)?;
    let channels = usize::from(u16::from_le_bytes([header[22], header[23]]));
    let rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]);
    let width = usize::from(u16::from_le_bytes([header[34], header[35]]) / 8);
    // Work in hundredths of a second.
    let window = (rate as usize / 100).max(1) * channels * width;
    let limit = 10f64.powf(db / 20.0);
    let minimum = ((seconds * 100.0).round() as usize).max(2);
    // A tenth of a second stays at each side, so words aren't clipped.
    let keep = 10.min(minimum / 2);
    let mut out = BufWriter::new(out);
    out.write_all(&header)?;
    let (mut written, mut dropped, mut audible) = (0u64, 0u64, false);
    let mut quiet: std::collections::VecDeque<Vec<u8>> = Default::default();
    let mut long = false;
    let mut emit = |out: &mut BufWriter<&mut File>, block: &[u8]| -> Result<(), Error> {
        written += block.len() as u64;
        out.write_all(block)?;
        Ok(())
    };
    loop {
        cancel.check()?;
        let mut block = vec![0u8; window];
        let mut filled = 0;
        while filled < window {
            match input.read(&mut block[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        if filled == 0 {
            break;
        }
        block.truncate(filled);
        let peak = block
            .chunks_exact(width)
            .map(|s| {
                let v = if width == 3 {
                    f64::from(i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) / 8_388_607.0
                } else {
                    f64::from(i16::from_le_bytes([s[0], s[1]])) / 32_767.0
                };
                v.abs()
            })
            .fold(0.0, f64::max);
        if peak < limit {
            quiet.push_back(block);
            if !long && quiet.len() >= minimum {
                long = true;
                // Nothing precedes an opening silence, so none of it is kept.
                for _ in 0..if audible { keep } else { 0 } {
                    if let Some(b) = quiet.pop_front() {
                        emit(&mut out, &b)?;
                    }
                }
            }
            while long && quiet.len() > keep {
                dropped += quiet.pop_front().map_or(0, |b| b.len() as u64);
            }
        } else {
            audible = true;
            for b in quiet.drain(..) {
                emit(&mut out, &b)?;
            }
            long = false;
            emit(&mut out, &block)?;
        }
    }
    // A short quiet ending stays; a long one keeps only its first moment.
    if long {
        dropped += quiet.iter().map(|b| b.len() as u64).sum::<u64>();
    } else {
        for b in quiet.drain(..) {
            emit(&mut out, &b)?;
        }
    }
    if !audible {
        return Err(Error::InvalidInput(
            "Everything is below the silence level, so nothing would be left. Choose a lower level."
                .into(),
        ));
    }
    out.flush()?;
    let file = out.into_inner().map_err(|e| e.into_error())?;
    file.seek(SeekFrom::Start(4))?;
    file.write_all(&((36 + written) as u32).to_le_bytes())?;
    file.seek(SeekFrom::Start(40))?;
    file.write_all(&(written as u32).to_le_bytes())?;
    Ok(dropped as f64 / (f64::from(rate) * (channels * width) as f64))
}

/// Play a staged WAV faster or slower without changing its pitch, writing the
/// result as one of our own PCM WAV files again.
pub(super) fn change_speed(
    ctx: &Context,
    wav: &Path,
    out: &File,
    speed: f64,
    bits: u16,
) -> Result<(), Error> {
    let temp = tempfile::Builder::new()
        .prefix(&crate::scratch::temporary_prefix("speed"))
        .suffix(".wav")
        .tempfile()?
        .into_temp_path();
    let codec = if bits == 24 { "pcm_s24le" } else { "pcm_s16le" };
    let options = [
        "-af".into(),
        format!("atempo={speed:.4}"),
        "-c:a".into(),
        codec.into(),
        "-f".into(),
        "wav".into(),
    ];
    run_engine(wav, &options, Some(&temp), ctx.cancel)?;
    let mut d = open_audio(&temp)?;
    let mut writer = WavWriter::new(
        BufWriter::new(out.try_clone()?),
        d.rate,
        d.channels as u16,
        bits,
    )?;
    while let Some(block) = d.next()? {
        ctx.cancel.check()?;
        writer.write(block)?;
    }
    writer.finish()?;
    Ok(())
}

/// Cut each recording into parts of a chosen length, in a new folder.
pub(crate) fn split(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let chosen = Parts::chosen(ctx)?;
    let to = ctx.target().unwrap_or_else(|| "wav".into());
    if !available_audio_outputs().contains(&to.as_str()) {
        return Err(Error::InvalidOptions(format!(
            "Audio can be saved as {} on this computer.",
            available_audio_outputs().join(", ")
        )));
    }
    if ctx
        .options()
        .bitrate
        .is_some_and(|b| !(32..=512).contains(&b))
    {
        return Err(Error::InvalidOptions(
            "Choose a bitrate from 32 to 512 kbps.".into(),
        ));
    }
    check_sample_rate(ctx.options().sample_rate, &to)?;
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let (from, _decoded) = decodable(input, ctx.cancel)?;
        // Only a decode tells how long some recordings really are.
        let starts = if let Parts::Every(_) = chosen {
            Vec::new()
        } else {
            let mut d = open_audio(&from)?;
            let mut frames = 0u64;
            while let Some(samples) = d.next()?.map(<[f32]>::len) {
                ctx.cancel.check()?;
                frames += (samples / d.channels) as u64;
            }
            chosen.starts(&display_name(input), frames as f64 / f64::from(d.rate))?
        };
        let mut d = open_audio(&from)?;
        let bits: u16 = if d.bits > 16 && to != "m4a" && to != "aac" {
            24
        } else {
            16
        };
        let folder = ctx.stage_directory(input)?;
        let request = FileToolRequest {
            output_dir: Some(folder.path().to_path_buf()),
            ..ctx.request.clone()
        };
        let inner = Context {
            request: &request,
            cancel: ctx.cancel,
            progress: ctx.progress,
        };
        let mut parts = FileToolCompleted::default();
        let mut number = 0u64;
        let mut current: Option<(WavWriter<BufWriter<File>>, tempfile::NamedTempFile)> = None;
        let (mut room, mut total) = (0u64, 0u64);
        let mut close = |writer: WavWriter<BufWriter<File>>,
                         stage: tempfile::NamedTempFile,
                         number: u64|
         -> Result<(), Error> {
            writer.finish()?;
            let name = format!("{} part {number:03}", stem(input));
            finish_audio(&inner, &mut parts, stage, input, &to, bits, Some(&name))
        };
        while let Some(block) = d.next()? {
            ctx.cancel.check()?;
            let block = block.to_vec();
            let (rate, channels) = (d.rate, d.channels);
            let frame = |seconds: f64| (seconds * f64::from(rate)).round() as u64;
            let mut at = 0;
            while at < block.len() {
                if current.is_none() {
                    number += 1;
                    if number > MAX_PARTS {
                        return Err(Error::InvalidOptions(format!(
                            "That would make more than {MAX_PARTS} parts. Choose longer parts."
                        )));
                    }
                    let stage = inner.stage(input)?;
                    let writer = WavWriter::new(
                        BufWriter::new(stage.reopen()?),
                        rate,
                        channels as u16,
                        bits,
                    )?;
                    current = Some((writer, stage));
                    room = match &chosen {
                        Parts::Every(length) => frame(*length),
                        _ => starts
                            .get(number as usize)
                            .map_or(u64::MAX, |next| frame(*next) - total),
                    };
                }
                let frames = (((block.len() - at) / channels) as u64).min(room);
                let end = at + frames as usize * channels;
                if let Some((writer, _)) = current.as_mut() {
                    writer.write(&block[at..end])?;
                }
                at = end;
                room -= frames;
                total += frames;
                if room == 0
                    && let Some((writer, stage)) = current.take()
                {
                    close(writer, stage, number)?;
                    ctx.step("encoding", number as usize, number as usize + 1);
                }
            }
        }
        if let Some((writer, stage)) = current.take() {
            close(writer, stage, number)?;
        }
        if total == 0 {
            return Err(Error::InvalidOutput);
        }
        done.notices.append(&mut parts.notices);
        ctx.publish_directory(done, folder, input, &format!("{} parts", stem(input)))?;
    }
    Ok(())
}

/// How a recording or video is divided.
pub(crate) enum Parts {
    /// Parts of this many seconds; the last holds what remains.
    Every(f64),
    /// This many parts of equal length.
    Equal(u16),
    /// A new part at each of these times.
    At(Vec<f64>),
}

impl Parts {
    /// The one way of splitting that was asked for.
    pub(crate) fn chosen(ctx: &Context) -> Result<Self, Error> {
        let o = ctx.options();
        match (o.segment, o.parts, &o.cuts) {
            (Some(s), None, None) if (1.0..=36_000.0).contains(&s) => Ok(Self::Every(s)),
            (Some(_), None, None) => Err(Error::InvalidOptions(
                "Choose parts of 1 second to 10 hours.".into(),
            )),
            (None, Some(n), None) if (2..=100).contains(&n) => Ok(Self::Equal(n)),
            (None, Some(_), None) => Err(Error::InvalidOptions("Choose 2 to 100 parts.".into())),
            (None, None, Some(cuts)) => {
                let mut before = 0.0;
                for &cut in cuts {
                    if !(cut.is_finite() && cut - before >= 0.1 - 1e-9) {
                        return Err(Error::InvalidOptions(
                            "Put the split points in order, at least a tenth of a second apart."
                                .into(),
                        ));
                    }
                    before = cut;
                }
                if cuts.is_empty() || cuts.len() as u64 >= MAX_PARTS {
                    return Err(Error::InvalidOptions(format!(
                        "Choose 1 to {} split points.",
                        MAX_PARTS - 1
                    )));
                }
                Ok(Self::At(cuts.clone()))
            }
            _ => Err(Error::InvalidOptions(
                "Split by length, by number of parts, or at chosen times.".into(),
            )),
        }
    }

    /// Where each part starts in something this many seconds long.
    pub(crate) fn starts(&self, name: &str, seconds: f64) -> Result<Vec<f64>, Error> {
        let starts: Vec<f64> = match self {
            // A last sliver under a tenth of a second isn't worth a file.
            Self::Every(length) => {
                let parts = ((seconds - 0.1) / length).ceil().max(1.0);
                if parts > MAX_PARTS as f64 {
                    return Err(Error::InvalidOptions(format!(
                        "That would make more than {MAX_PARTS} parts. Choose longer parts."
                    )));
                }
                (0..parts as u32).map(|n| f64::from(n) * length).collect()
            }
            Self::Equal(parts) => {
                let length = seconds / f64::from(*parts);
                if length < 0.1 {
                    return Err(Error::InvalidOptions(format!(
                        "{name} is too short for {parts} parts."
                    )));
                }
                (0..*parts).map(|n| f64::from(n) * length).collect()
            }
            Self::At(cuts) => {
                if let Some(late) = cuts.iter().find(|c| **c > seconds - 0.05) {
                    return Err(Error::InvalidOptions(format!(
                        "{name} is {seconds:.1} seconds long, so it can't be split at {late:.1} seconds."
                    )));
                }
                std::iter::once(0.0).chain(cuts.iter().copied()).collect()
            }
        };
        Ok(starts)
    }
}

// Tags ----------------------------------------------------------------------------

/// The tags offered for editing, named as the media engine names them.
const TAGS: [&str; 9] = [
    "title",
    "artist",
    "album",
    "album_artist",
    "genre",
    "date",
    "track",
    "composer",
    "comment",
];
const TAG_READS: &[&str] = &["mp3", "m4a", "flac", "ogg", "opus"];

fn named(tag: &Tag) -> Option<(&'static str, String)> {
    // Three places the reader files under another name, or none: a comment in FLAC,
    // Ogg and Opus, a composer in M4A, and a comment in an MP3's own-named field.
    let key = tag.raw.key.as_str();
    if key.eq_ignore_ascii_case("description") {
        return Some(("comment", tag.raw.value.to_string()));
    }
    if key == "\u{a9}wrt" {
        return Some(("composer", tag.raw.value.to_string()));
    }
    if key == "TXXX" {
        let fields = tag.raw.sub_fields.iter().flatten();
        let comment = fields
            .map(|f| f.value.to_string())
            .any(|v| v.eq_ignore_ascii_case("comment"));
        return comment.then(|| ("comment", tag.raw.value.to_string()));
    }
    Some(match tag.std.as_ref()? {
        StandardTag::TrackTitle(v) => ("title", v.to_string()),
        StandardTag::Artist(v) => ("artist", v.to_string()),
        StandardTag::Album(v) => ("album", v.to_string()),
        StandardTag::AlbumArtist(v) => ("album_artist", v.to_string()),
        StandardTag::Genre(v) => ("genre", v.to_string()),
        StandardTag::RecordingDate(v) | StandardTag::ReleaseDate(v) => ("date", v.to_string()),
        StandardTag::RecordingYear(v) | StandardTag::ReleaseYear(v) => ("date", v.to_string()),
        StandardTag::TrackNumber(v) => ("track", v.to_string()),
        StandardTag::Composer(v) => ("composer", v.to_string()),
        StandardTag::Comment(v) => ("comment", v.to_string()),
        _ => return None,
    })
}

/// The tags a file carries, without decoding its audio.
fn read_tags(path: &Path) -> Result<Vec<(String, String)>, Error> {
    let file = crate::open_regular(path)?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    hint.with_extension(&crate::files::extension(path));
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| Error::InvalidInput(format!("{} can't be read.", display_name(path))))?;
    let mut found: Vec<(String, String)> = TAGS
        .iter()
        .map(|t| (t.to_string(), String::new()))
        .collect();
    let mut metadata = format.metadata();
    loop {
        if let Some(revision) = metadata.current() {
            let tracks = revision.per_track.iter().flat_map(|t| &t.metadata.tags);
            for (name, value) in revision.media.tags.iter().chain(tracks).filter_map(named) {
                if let Some(slot) = found.iter_mut().find(|(n, _)| n == name) {
                    slot.1 = value;
                }
            }
        }
        if metadata.pop().is_none() {
            break;
        }
    }
    Ok(found)
}

/// The media engine writes an MP3's comment into a field of its own naming, which
/// Apple Music and Windows do not show. This turns it into the standard comment
/// frame, in place: that is shorter, and zeros after the last frame are padding.
fn standard_comment(path: &Path) -> Result<(), Error> {
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let mut head = [0; 10];
    file.read_exact(&mut head)?;
    // What the engine writes: version 2.4, without flags.
    if head[..3] != *b"ID3" || head[3] != 4 || head[5] != 0 {
        return Ok(());
    }
    let size = |b: &[u8]| b.iter().fold(0, |n, &x| (n << 7) | usize::from(x & 0x7f));
    let mut old = vec![0; size(&head[6..])];
    file.read_exact(&mut old)?;
    let mut new = Vec::with_capacity(old.len());
    let mut at = 0;
    while at + 10 <= old.len() && old[at] != 0 {
        let Some(frame) = old.get(at..at + 10 + size(&old[at + 4..at + 8])) else {
            return Ok(());
        };
        at += frame.len();
        // One byte for the encoding (Latin-1 or UTF-8), then the name, a zero and the text.
        let text = (frame[..4] == *b"TXXX" && matches!(frame.get(10), Some(0 | 3)))
            .then(|| &frame[11..])
            .filter(|rest| rest.len() > 8 && rest[..7].eq_ignore_ascii_case(b"comment"))
            .and_then(|rest| rest[7..].strip_prefix(b"\0"));
        let Some(text) = text else {
            new.extend_from_slice(frame);
            continue;
        };
        let length = 5 + text.len();
        new.extend_from_slice(b"COMM");
        new.extend([21, 14, 7, 0].map(|shift| (length >> shift) as u8 & 0x7f));
        new.extend_from_slice(&frame[8..11]);
        new.extend_from_slice(b"eng\0");
        new.extend_from_slice(text);
    }
    new.resize(old.len(), 0);
    if new != old {
        file.seek(SeekFrom::Start(10))?;
        file.write_all(&new)?;
    }
    Ok(())
}

/// Show a file's tags, or save copies with edited tags. The audio is copied
/// unchanged, never re-encoded.
pub(crate) fn tags(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    for input in ctx.inputs() {
        let format = detect_format(input)?;
        if !TAG_READS.contains(&format.as_str()) {
            return Err(Error::InvalidInput(format!(
                "{}: tags can be edited in MP3, M4A, FLAC, Ogg and Opus files.",
                display_name(input)
            )));
        }
    }
    if ctx.options().preview.unwrap_or(false) {
        done.preview = read_tags(&ctx.inputs()[0])?
            .into_iter()
            .map(|(name, value)| (name, value.chars().take(4000).collect()))
            .collect();
        return Ok(());
    }
    let wanted = ctx.options().tags.clone().unwrap_or_default();
    if wanted.is_empty() {
        return Err(Error::InvalidOptions(
            "Change at least one tag first.".into(),
        ));
    }
    for (name, value) in &wanted {
        if !TAGS.contains(&name.as_str()) {
            return Err(Error::InvalidOptions(format!(
                "{name} isn't a tag Filewirl edits."
            )));
        }
        if value.len() > 4000 || value.contains('\0') {
            return Err(Error::InvalidOptions("That tag is too long.".into()));
        }
    }
    if media_engine().is_none() {
        return Err(Error::CodecUnavailable(
            "Editing tags needs Filewirl's media engine, which isn't installed.".into(),
        ));
    }
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("encoding", i, total);
        let format = detect_format(input)?;
        // Ogg keeps its tags on the audio stream.
        let ogg = matches!(format.as_str(), "ogg" | "opus");
        let (map, target) = if ogg {
            ("0:a", "-metadata:s:a:0")
        } else {
            ("0", "-metadata")
        };
        let mut options: Vec<String> = ["-map", map, "-c", "copy"].map(String::from).to_vec();
        for (name, value) in &wanted {
            options.extend([target.to_string(), format!("{name}={value}")]);
        }
        let container = match format.as_str() {
            "m4a" => "ipod",
            other => other,
        };
        options.extend(["-f".into(), container.into()]);
        let staged = ctx.stage(input)?;
        run_engine(input, &options, Some(staged.path()), ctx.cancel)?;
        if format == "mp3" {
            standard_comment(staged.path())?;
        }
        // The copy must open and report what was asked for.
        let written = read_tags(staged.path()).map_err(|_| Error::InvalidOutput)?;
        let lost: Vec<&str> = wanted
            .iter()
            .filter(|(name, value)| {
                !written.iter().any(|(n, v)| {
                    n == *name
                        && (v == *value
                            || (*name == "track" || *name == "date")
                                && !value.is_empty()
                                && !v.is_empty())
                })
            })
            .map(|(name, _)| name.as_str())
            .collect();
        if !lost.is_empty() {
            return Err(Error::CodecUnavailable(format!(
                "This file format didn't keep the {} tag, so nothing was saved.",
                lost.join(", ")
            )));
        }
        // An .ogg file may hold Opus, which only the engine decodes.
        if format == "ogg" {
            run_engine(staged.path(), &[], None, ctx.cancel).map_err(|_| Error::InvalidOutput)?;
        } else if format != "opus" {
            verify_audio(staged.path(), ctx.cancel)?;
        }
        let name = if total == 1 {
            ctx.options().name.clone()
        } else {
            None
        };
        let name = name.unwrap_or_else(|| format!("{} tagged", stem(input)));
        ctx.publish_stage(
            done,
            staged,
            input,
            &crate::files::extension(input),
            Some(&name),
        )?;
        if ogg {
            done.notices
                .push("Cover art inside Ogg and Opus files isn't carried over.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;

    /// Half-second bursts of tone with the silences given between them.
    fn bursts(dir: &Path, name: &str, pattern: &[(bool, f32)]) -> PathBuf {
        let path = dir.join(name);
        let mut w =
            WavWriter::new(BufWriter::new(File::create(&path).unwrap()), 8_000, 1, 16).unwrap();
        for (loud, seconds) in pattern {
            let samples: Vec<f32> = (0..(8000.0 * seconds) as usize)
                .map(|i| {
                    if *loud {
                        (i as f32 * 0.35).sin() * 0.5
                    } else {
                        0.0
                    }
                })
                .collect();
            w.write(&samples).unwrap();
        }
        w.finish().unwrap();
        path
    }
    fn length(path: &Path) -> f64 {
        let mut d = open_audio(path).unwrap();
        let mut frames = 0;
        while let Some(b) = d.next().unwrap() {
            frames += b.len() / d.channels;
        }
        frames as f64 / f64::from(d.rate)
    }
    fn wav() -> FileToolOptions {
        FileToolOptions {
            to: Some("wav".into()),
            ..Default::default()
        }
    }

    #[test]
    fn long_silences_shrink_and_short_pauses_stay() {
        let dir = tempfile::tempdir().unwrap();
        let src = bursts(
            dir.path(),
            "talk.wav",
            &[
                (false, 2.0),
                (true, 0.5),
                (false, 0.3),
                (true, 0.5),
                (false, 3.0),
                (true, 0.5),
                (false, 2.0),
            ],
        );
        let options = FileToolOptions {
            remove_silence: Some(true),
            silence_seconds: Some(1.0),
            ..wav()
        };
        let done = run(&request("audio-convert", vec![src.clone()], options)).unwrap();
        // 1.5 s of tone, the 0.3 s pause, and 0.1 s beside each long silence.
        let seconds = length(&done.outputs[0].path);
        assert!((seconds - 2.2).abs() < 0.05, "{seconds}");
        assert!(done.notices.iter().any(|n| n.contains("silence")));

        let quiet = bursts(dir.path(), "quiet.wav", &[(false, 2.0)]);
        let options = FileToolOptions {
            remove_silence: Some(true),
            ..wav()
        };
        assert!(run(&request("audio-convert", vec![quiet], options)).is_err());
    }

    #[test]
    fn splits_into_numbered_parts() {
        let dir = tempfile::tempdir().unwrap();
        let src = bursts(dir.path(), "long.wav", &[(true, 5.5)]);
        let options = FileToolOptions {
            segment: Some(2.0),
            ..wav()
        };
        let done = run(&request("audio-split", vec![src], options)).unwrap();
        let folder = &done.outputs[0].path;
        assert!(done.outputs[0].directory);
        let seconds: Vec<f64> = (1..=3)
            .map(|n| length(&folder.join(format!("long part {n:03}.wav"))))
            .collect();
        assert_eq!(seconds, [2.0, 2.0, 1.5]);
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 3);
    }

    #[test]
    fn splits_into_equal_parts_and_at_chosen_times() {
        let dir = tempfile::tempdir().unwrap();
        let src = bursts(dir.path(), "long.wav", &[(true, 6.0)]);
        let split = |options: FileToolOptions| {
            run(&request("audio-split", vec![src.clone()], options)).map(|done| {
                let folder = done.outputs[0].path.clone();
                let count = std::fs::read_dir(&folder).unwrap().count();
                (1..=count)
                    .map(|n| length(&folder.join(format!("long part {n:03}.wav"))))
                    .collect::<Vec<f64>>()
            })
        };
        let equal = FileToolOptions {
            parts: Some(4),
            ..wav()
        };
        assert_eq!(split(equal).unwrap(), [1.5; 4]);
        let at = |cuts: &[f64]| FileToolOptions {
            cuts: Some(cuts.to_vec()),
            ..wav()
        };
        assert_eq!(split(at(&[0.5, 4.0])).unwrap(), [0.5, 3.5, 2.0]);
        // Past the end, out of order, none, and two ways at once.
        for options in [
            at(&[1.0, 9.0]),
            at(&[4.0, 1.0]),
            at(&[0.0]),
            at(&[f64::NAN]),
            at(&[]),
            FileToolOptions {
                segment: Some(2.0),
                ..at(&[1.0])
            },
            FileToolOptions {
                parts: Some(1),
                ..wav()
            },
            wav(),
        ] {
            assert!(split(options).is_err());
        }
    }

    #[test]
    fn speed_changes_length_when_the_engine_is_available() {
        if media_engine().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = bursts(dir.path(), "a.wav", &[(true, 4.0)]);
        for (speed, expected) in [(2.0, 2.0), (0.5, 8.0)] {
            for to in ["wav", "flac"] {
                let options = FileToolOptions {
                    speed: Some(speed),
                    to: Some(to.into()),
                    name: Some(format!("{to} {speed}")),
                    ..Default::default()
                };
                let done = run(&request("audio-convert", vec![src.clone()], options)).unwrap();
                let seconds = length(&done.outputs[0].path);
                assert!((seconds - expected).abs() < 0.1, "{speed} {to} {seconds}");
            }
        }
    }

    #[test]
    fn tags_are_edited_in_copies_when_the_engine_is_available() {
        if media_engine().is_none() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let src = bursts(dir.path(), "song.wav", &[(true, 1.0)]);
        for to in ["mp3", "m4a", "flac", "opus"] {
            if !available_audio_outputs().contains(&to) {
                continue;
            }
            let made = run(&request(
                "audio-convert",
                vec![src.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    // Apple's AAC encoder refuses high bitrates at 8 kHz.
                    sample_rate: Some(if to == "opus" { 48_000 } else { 44_100 }),
                    ..Default::default()
                },
            ))
            .unwrap()
            .outputs[0]
                .path
                .clone();
            let before = std::fs::read(&made).unwrap();
            let set = |pairs: &[(&str, &str)]| FileToolOptions {
                tags: Some(
                    pairs
                        .iter()
                        .map(|(a, b)| (a.to_string(), b.to_string()))
                        .collect(),
                ),
                ..Default::default()
            };
            let tagged = run(&request(
                "audio-tags",
                vec![made.clone()],
                set(&[("title", "Rain; =x"), ("artist", "Ana"), ("track", "3")]),
            ))
            .unwrap_or_else(|e| panic!("{to}: {e}"))
            .outputs[0]
                .path
                .clone();
            assert_eq!(std::fs::read(&made).unwrap(), before, "{to}");
            let read = |path: &Path| {
                run(&request(
                    "audio-tags",
                    vec![path.to_path_buf()],
                    FileToolOptions {
                        preview: Some(true),
                        ..Default::default()
                    },
                ))
                .unwrap()
                .preview
            };
            let found = read(&tagged);
            assert!(
                found.contains(&("title".into(), "Rain; =x".into())),
                "{to}: {found:?}"
            );
            assert!(found.contains(&("artist".into(), "Ana".into())), "{to}");
            // An empty value removes a tag and leaves the others.
            let cleared = run(&request("audio-tags", vec![tagged], set(&[("artist", "")])))
                .unwrap_or_else(|e| panic!("{to}: {e}"))
                .outputs[0]
                .path
                .clone();
            let found = read(&cleared);
            assert!(
                found.contains(&("artist".into(), String::new())),
                "{to}: {found:?}"
            );
            assert!(found.contains(&("title".into(), "Rain; =x".into())), "{to}");

            // Every tag the form offers is kept, long and accented text too, and can be cleared.
            let long = "Zażółć 日本語 ".repeat(120);
            let all: Vec<(&str, &str)> = TAGS
                .iter()
                .map(|name| match *name {
                    "date" => ("date", "2024"),
                    "track" => ("track", "7"),
                    "comment" => ("comment", long.trim()),
                    other => (other, "Søren & Ana"),
                })
                .collect();
            let full = run(&request("audio-tags", vec![made.clone()], set(&all)))
                .unwrap_or_else(|e| panic!("{to}: {e}"))
                .outputs[0]
                .path
                .clone();
            for (name, value) in &all {
                let value = value.to_string();
                assert!(
                    read(&full).contains(&(name.to_string(), value)),
                    "{to} {name}: {:?}",
                    read(&full)
                );
            }
            if to == "mp3" {
                // Where Apple Music and Windows look for it.
                let bytes = std::fs::read(&full).unwrap();
                assert!(bytes.windows(4).any(|w| w == b"COMM"));
                assert!(!bytes.windows(4).any(|w| w == b"TXXX"));
            }
            for name in TAGS {
                let bare = run(&request(
                    "audio-tags",
                    vec![full.clone()],
                    set(&[(name, "")]),
                ))
                .unwrap_or_else(|e| panic!("{to} without {name}: {e}"))
                .outputs[0]
                    .path
                    .clone();
                let left = read(&bare);
                let empty: Vec<&str> = left
                    .iter()
                    .filter(|(_, v)| v.is_empty())
                    .map(|(n, _)| n.as_str())
                    .collect();
                assert_eq!(empty, [name], "{to}: {left:?}");
            }
        }
    }
}
