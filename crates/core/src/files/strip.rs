//! Remove metadata from audio and video without re-encoding.
//!
//! MP3, AAC, FLAC, WAV, AIFF, CAF and the MP4 family are rewritten here: the
//! coded sound and picture are copied byte for byte and only the parts that
//! describe them are left behind. MKV, WebM, Ogg and Opus are copied by the
//! media engine without re-encoding. Every result is read again and must hold
//! nothing beyond what was asked to be kept.
//!
//! What lives inside the coded stream itself (an encoder's settings string in
//! H.264 or AAC data) is part of the sound and picture and is not touched.
use super::video_mute::{self, Node, Source};
use super::{Context, FileToolCompleted, display_name, stem};
use crate::{Cancellation, Error};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};

pub(crate) const READS: &[&str] = &[
    "mp3", "aac", "flac", "wav", "aiff", "caf", "ogg", "opus", "m4a", "mp4", "mov", "m4v", "3gp",
    "mkv", "webm",
];

/// The largest block of metadata read into memory.
const MAX_BLOCK: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Keep {
    /// Title and artist.
    text: bool,
    cover: bool,
}

/// The names of what one file lost and what it kept.
#[derive(Default, Debug)]
struct Found {
    removed: BTreeSet<String>,
    kept: BTreeSet<String>,
}
impl Found {
    fn note(&mut self, name: impl Into<String>, keep: bool) -> bool {
        let set = if keep {
            &mut self.kept
        } else {
            &mut self.removed
        };
        set.insert(name.into());
        keep
    }
}

fn damaged() -> Error {
    Error::InvalidInput("This file is damaged, so its metadata can't be removed safely.".into())
}

fn read_at(file: &mut File, at: u64, len: u64) -> Result<Vec<u8>, Error> {
    if len > MAX_BLOCK {
        return Err(Error::InvalidInput(
            "This file has a metadata block too large to read.".into(),
        ));
    }
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = vec![0; len as usize];
    file.read_exact(&mut bytes).map_err(|_| damaged())?;
    Ok(bytes)
}

/// Copy `len` bytes of `from` starting at `at`.
fn copy(
    from: &mut File,
    at: u64,
    len: u64,
    out: &mut dyn Write,
    cancel: &Cancellation,
) -> Result<(), Error> {
    from.seek(SeekFrom::Start(at))?;
    let mut buf = vec![0u8; 1 << 20];
    let mut left = len;
    while left > 0 {
        cancel.check()?;
        let n = left.min(buf.len() as u64) as usize;
        from.read_exact(&mut buf[..n]).map_err(|_| damaged())?;
        out.write_all(&buf[..n])?;
        left -= n as u64;
    }
    Ok(())
}

fn label(id: &[u8]) -> String {
    match id {
        b"TIT2" | b"TT2" | b"\xa9nam" | b"INAM" | b"NAME" => "Title",
        b"TPE1" | b"TP1" | b"\xa9ART" | b"IART" | b"AUTH" => "Artist",
        b"APIC" | b"PIC" | b"covr" => "Cover art",
        b"TALB" | b"TAL" | b"\xa9alb" | b"IPRD" => "Album",
        b"TDRC" | b"TYER" | b"TDAT" | b"\xa9day" | b"ICRD" => "Date",
        b"COMM" | b"COM" | b"\xa9cmt" | b"ICMT" => "Comment",
        b"TSSE" | b"TENC" | b"\xa9too" | b"ISFT" => "Encoder",
        b"TCON" | b"\xa9gen" | b"IGNR" => "Genre",
        b"TRCK" | b"trkn" => "Track number",
        b"TCOM" | b"\xa9wrt" => "Composer",
        b"TPE2" | b"aART" => "Album artist",
        b"USLT" | b"\xa9lyr" => "Lyrics",
        b"GEOB" => "Embedded object",
        b"PRIV" => "Private data",
        b"\xa9xyz" | b"loci" => "Location",
        b"\xa9mak" => "Camera make",
        b"\xa9mod" => "Camera model",
        b"\xa9swr" => "Software",
        b"cprt" | b"TCOP" | b"ICOP" => "Copyright",
        other => return String::from_utf8_lossy(other).trim().to_string(),
    }
    .into()
}

// ID3 -----------------------------------------------------------------------------

fn syncsafe(b: &[u8]) -> u32 {
    b.iter().fold(0, |n, &x| (n << 7) | u32::from(x & 0x7f))
}

/// An ID3v2 tag at `at`: its version and whole length.
fn id3_header(file: &mut File, at: u64, len: u64) -> Result<Option<(u8, u8, u64)>, Error> {
    if at + 10 > len {
        return Ok(None);
    }
    let h = read_at(file, at, 10)?;
    if &h[..3] != b"ID3" || !(2..=4).contains(&h[3]) || h[6..10].iter().any(|b| *b >= 0x80) {
        return Ok(None);
    }
    let footer = if h[3] == 4 && h[5] & 0x10 != 0 { 10 } else { 0 };
    let total = 10 + u64::from(syncsafe(&h[6..10])) + footer;
    if at + total > len {
        return Err(damaged());
    }
    Ok(Some((h[3], h[5], total)))
}

/// Undo ID3's unsynchronisation: every `FF 00` stands for `FF`.
fn resync(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut previous = 0;
    for &b in data {
        if !(previous == 0xff && b == 0) {
            out.push(b);
        }
        previous = b;
    }
    out
}

/// The frames of one tag: identifier and the whole frame as stored.
fn id3_frames(tag: &[u8], version: u8, flags: u8) -> Vec<(Vec<u8>, Vec<u8>)> {
    let body = &tag[10..];
    let body = if version < 4 && flags & 0x80 != 0 {
        resync(body)
    } else {
        body.to_vec()
    };
    let mut at = 0;
    if version > 2 && flags & 0x40 != 0 && body.len() >= 4 {
        // The extended header: its size includes itself only in 2.4.
        at = if version == 4 {
            syncsafe(&body[..4]) as usize
        } else {
            u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize + 4
        };
    }
    let (id_len, head) = if version == 2 { (3, 6) } else { (4, 10) };
    let mut frames = Vec::new();
    while at + head <= body.len() && body[at] != 0 {
        let size = &body[at + id_len..];
        let size = match version {
            2 => u32::from_be_bytes([0, size[0], size[1], size[2]]),
            3 => u32::from_be_bytes([size[0], size[1], size[2], size[3]]),
            _ => syncsafe(&size[..4]),
        } as usize;
        let Some(frame) = body.get(at..at + head + size) else {
            break;
        };
        frames.push((body[at..at + id_len].to_vec(), frame.to_vec()));
        at += head + size;
    }
    frames
}

fn id3_wanted(id: &[u8], keep: Keep) -> bool {
    match id {
        b"TIT2" | b"TT2" | b"TPE1" | b"TP1" => keep.text,
        b"APIC" | b"PIC" => keep.cover,
        _ => false,
    }
}

/// Where the coded audio of an MP3, AAC or FLAC file lies, and the ID3 frames
/// around it.
struct Span {
    start: u64,
    end: u64,
    version: u8,
    frames: Vec<Vec<u8>>,
}

fn id3_span(file: &mut File, keep: Keep, found: &mut Found) -> Result<Span, Error> {
    let len = file.metadata()?.len();
    let mut span = Span {
        start: 0,
        end: len,
        version: 3,
        frames: Vec::new(),
    };
    let mut have = BTreeSet::new();
    while let Some((version, flags, total)) = id3_header(file, span.start, len)? {
        let tag = read_at(file, span.start, total)?;
        for (id, frame) in id3_frames(&tag, version, flags) {
            let wanted =
                id3_wanted(&id, keep) && (span.frames.is_empty() || version == span.version);
            if found.note(label(&id), wanted) {
                span.version = version;
                have.insert(label(&id));
                span.frames.push(frame);
            }
        }
        span.start += total;
    }
    // Tags after the audio, outermost last.
    loop {
        let end = span.end;
        if end >= span.start + 128 && read_at(file, end - 128, 3)? == b"TAG" {
            let v1 = read_at(file, end - 128, 128)?;
            span.end -= 128;
            for (id, name, range) in [(b"TIT2", "Title", 3..33), (b"TPE1", "Artist", 33..63)] {
                let text: Vec<u8> = v1[range].iter().copied().take_while(|b| *b != 0).collect();
                let text = text.trim_ascii_end();
                if text.is_empty() {
                    continue;
                }
                // The old tag only stands in when there is no newer one.
                if keep.text && span.version == 3 && have.insert(name.into()) {
                    let mut frame = id.to_vec();
                    frame.extend((text.len() as u32 + 1).to_be_bytes());
                    frame.extend([0, 0, 0]);
                    frame.extend_from_slice(text);
                    span.frames.push(frame);
                    found.note(name, true);
                }
            }
            found.note("ID3v1 tag", false);
            if span.end >= span.start + 227 && read_at(file, span.end - 227, 4)? == b"TAG+" {
                span.end -= 227;
            }
        } else if end >= span.start + 32 && read_at(file, end - 32, 8)? == b"APETAGEX" {
            let footer = read_at(file, end - 32, 32)?;
            let size = u64::from(u32::from_le_bytes([
                footer[12], footer[13], footer[14], footer[15],
            ]));
            // The size covers the items and footer; a header adds 32.
            let total = size + if footer[23] & 0x80 != 0 { 32 } else { 0 };
            if total < 32 || total > end - span.start {
                return Err(damaged());
            }
            span.end -= total;
            found.note("APE tag", false);
        } else if end >= span.start + 15 && read_at(file, end - 9, 9)? == b"LYRICS200" {
            let digits = read_at(file, end - 15, 6)?;
            let size: u64 = std::str::from_utf8(&digits)
                .ok()
                .and_then(|s| s.parse().ok())
                .ok_or_else(damaged)?;
            if size + 15 > end - span.start {
                return Err(damaged());
            }
            span.end -= size + 15;
            found.note("Lyrics", false);
        } else if end >= span.start + 10 && read_at(file, end - 10, 3)? == b"3DI" {
            let footer = read_at(file, end - 10, 10)?;
            let total = u64::from(syncsafe(&footer[6..10])) + 20;
            if total > end - span.start {
                return Err(damaged());
            }
            span.end -= total;
            found.note("Appended ID3 tag", false);
        } else {
            return Ok(span);
        }
    }
}

fn mpeg(
    file: &mut File,
    out: &mut dyn Write,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    let mut found = Found::default();
    let span = id3_span(file, keep, &mut found)?;
    if span.end <= span.start {
        return Err(damaged());
    }
    // Something that is not MPEG audio must not be copied out as a clean one.
    let head = read_at(file, span.start, (span.end - span.start).min(64 * 1024))?;
    let framed = head.windows(2).any(|w| w[0] == 0xff && w[1] & 0xe0 == 0xe0);
    if !framed && !head.starts_with(b"ADIF") {
        return Err(damaged());
    }
    if !span.frames.is_empty() {
        let size: usize = span.frames.iter().map(Vec::len).sum();
        if size >= 1 << 28 {
            return Err(damaged());
        }
        out.write_all(&[b'I', b'D', b'3', span.version, 0, 0])?;
        out.write_all(&[21, 14, 7, 0].map(|shift| ((size >> shift) & 0x7f) as u8))?;
        for frame in &span.frames {
            out.write_all(frame)?;
        }
    }
    copy(file, span.start, span.end - span.start, out, cancel)?;
    Ok(found)
}

// FLAC ----------------------------------------------------------------------------

fn flac(
    file: &mut File,
    out: &mut dyn Write,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    let mut found = Found::default();
    // ID3 has no place in FLAC, so none of it is carried over.
    let none = Keep {
        text: false,
        cover: false,
    };
    let span = id3_span(file, none, &mut found)?;
    let mut at = span.start;
    if read_at(file, at, 4)? != b"fLaC" {
        return Err(damaged());
    }
    at += 4;
    let mut blocks: Vec<(u8, Vec<u8>)> = Vec::new();
    loop {
        let head = read_at(file, at, 4)?;
        let (last, kind) = (head[0] & 0x80 != 0, head[0] & 0x7f);
        let size = u64::from(u32::from_be_bytes([0, head[1], head[2], head[3]]));
        at += 4;
        match kind {
            0 | 3 => blocks.push((kind, read_at(file, at, size)?)),
            1 => {}
            2 => {
                found.note("Application data", false);
            }
            4 => {
                let comments = vorbis_comments(&read_at(file, at, size)?, keep, &mut found)?;
                blocks.push((4, comments));
            }
            5 => {
                found.note("Cue sheet", false);
            }
            6 => {
                if found.note("Cover art", keep.cover) {
                    blocks.push((6, read_at(file, at, size)?));
                }
            }
            _ => {
                found.note("Unknown block", false);
            }
        }
        at += size;
        if last {
            break;
        }
    }
    if blocks.first().map(|b| b.0) != Some(0) || at > span.end {
        return Err(damaged());
    }
    out.write_all(b"fLaC")?;
    for (i, (kind, body)) in blocks.iter().enumerate() {
        let last = if i + 1 == blocks.len() { 0x80 } else { 0 };
        out.write_all(&[kind | last])?;
        out.write_all(&(body.len() as u32).to_be_bytes()[1..])?;
        out.write_all(body)?;
    }
    copy(file, at, span.end - at, out, cancel)?;
    Ok(found)
}

/// The comment block with only the wanted entries and no vendor string.
fn vorbis_comments(body: &[u8], keep: Keep, found: &mut Found) -> Result<Vec<u8>, Error> {
    let mut at = 0;
    let mut take = |n: usize| -> Result<&[u8], Error> {
        let part = body.get(at..at + n).ok_or_else(damaged)?;
        at += n;
        Ok(part)
    };
    let le = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let vendor = le(take(4)?);
    take(vendor)?;
    let count = le(take(4)?);
    let mut kept: Vec<&[u8]> = Vec::new();
    for _ in 0..count {
        let size = le(take(4)?);
        let entry = take(size)?;
        let key = entry.split(|b| *b == b'=').next().unwrap_or_default();
        let key = String::from_utf8_lossy(key).to_ascii_uppercase();
        // Which speaker each channel is for: needed to play it.
        if key == "WAVEFORMATEXTENSIBLE_CHANNEL_MASK" {
            kept.push(entry);
            continue;
        }
        let wanted = keep.text && matches!(key.as_str(), "TITLE" | "ARTIST");
        if found.note(capitalised(&key), wanted) {
            kept.push(entry);
        }
    }
    let mut out = vec![0, 0, 0, 0];
    out.extend((kept.len() as u32).to_le_bytes());
    for entry in kept {
        out.extend((entry.len() as u32).to_le_bytes());
        out.extend_from_slice(entry);
    }
    Ok(out)
}

fn capitalised(word: &str) -> String {
    let lower = word.to_lowercase().replace('_', " ");
    let mut chars = lower.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

// WAV, AIFF and CAF ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Chunked {
    Wav,
    Aiff,
    Caf,
}

fn chunked(
    file: &mut File,
    out: &mut (impl Write + Seek),
    kind: Chunked,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    let mut found = Found::default();
    let len = file.metadata()?.len();
    let head_len: u64 = if kind == Chunked::Caf { 8 } else { 12 };
    let head = read_at(file, 0, head_len)?;
    let fine = match kind {
        Chunked::Wav => &head[..4] == b"RIFF" && &head[8..] == b"WAVE",
        Chunked::Aiff => &head[..4] == b"FORM" && matches!(&head[8..], b"AIFF" | b"AIFC"),
        Chunked::Caf => &head[..4] == b"caff",
    };
    if !fine {
        return Err(damaged());
    }
    out.write_all(&head)?;
    let field: u64 = if kind == Chunked::Caf { 12 } else { 8 };
    let mut at = head_len;
    let mut sound = false;
    while at + field <= len {
        cancel.check()?;
        let h = read_at(file, at, field)?;
        let id: [u8; 4] = [h[0], h[1], h[2], h[3]];
        let size = match kind {
            Chunked::Wav => u64::from(u32::from_le_bytes([h[4], h[5], h[6], h[7]])),
            Chunked::Aiff => u64::from(u32::from_be_bytes([h[4], h[5], h[6], h[7]])),
            Chunked::Caf => {
                let mut b = [0; 8];
                b.copy_from_slice(&h[4..12]);
                match i64::from_be_bytes(b) {
                    // The data chunk may run to the end of the file.
                    -1 if &id == b"data" => len - at - field,
                    n => u64::try_from(n).map_err(|_| damaged())?,
                }
            }
        };
        let start = at + field;
        if size > len - start {
            return Err(damaged());
        }
        // RIFF and IFF chunks are padded to even lengths.
        let pad = if kind == Chunked::Caf { 0 } else { size & 1 };
        let playback = match kind {
            Chunked::Wav => matches!(&id, b"fmt " | b"data" | b"fact" | b"cue " | b"smpl"),
            Chunked::Aiff => matches!(&id, b"COMM" | b"SSND" | b"FVER" | b"MARK" | b"INST"),
            Chunked::Caf => matches!(&id, b"desc" | b"data" | b"chan" | b"pakt" | b"kuki"),
        };
        sound |= matches!(&id, b"data" | b"SSND");
        let wanted_text = keep.text && kind == Chunked::Aiff && matches!(&id, b"NAME" | b"AUTH");
        if playback || wanted_text {
            if wanted_text {
                found.note(label(&id), true);
            }
            out.write_all(&h)?;
            copy(file, start, size, out, cancel)?;
            out.write_all(&[0][..pad as usize])?;
        } else {
            match (kind, &id) {
                (Chunked::Wav, b"LIST") => {
                    wav_list(&read_at(file, start, size)?, out, keep, &mut found)?;
                }
                (Chunked::Caf, b"info") => {
                    caf_info(&read_at(file, start, size)?, out, keep, &mut found)?;
                }
                (_, b"JUNK" | b"junk" | b"PAD " | b"FLLR" | b"free") => {}
                _ => {
                    found.note(chunk_name(&id), false);
                }
            }
        }
        at = start + size + pad;
    }
    if !sound {
        return Err(damaged());
    }
    if at < len {
        found.note("Data after the sound", false);
    }
    if kind != Chunked::Caf {
        let total = out.stream_position()?;
        let size = u32::try_from(total - 8).map_err(|_| damaged())?;
        out.seek(SeekFrom::Start(4))?;
        out.write_all(&if kind == Chunked::Wav {
            size.to_le_bytes()
        } else {
            size.to_be_bytes()
        })?;
        out.seek(SeekFrom::Start(total))?;
    }
    Ok(found)
}

fn chunk_name(id: &[u8; 4]) -> String {
    match id {
        b"bext" => "Broadcast information".into(),
        b"iXML" | b"axml" => "Production notes".into(),
        b"_PMX" => "XMP".into(),
        b"id3 " | b"ID3 " => "ID3 tag".into(),
        b"ANNO" | b"COMT" => "Comment".into(),
        other => label(other),
    }
}

/// Keep only the title and artist of an INFO list.
fn wav_list(body: &[u8], out: &mut dyn Write, keep: Keep, found: &mut Found) -> Result<(), Error> {
    if body.get(..4) != Some(b"INFO") {
        found.note("Marker labels", false);
        return Ok(());
    }
    let mut kept = b"INFO".to_vec();
    let mut at = 4;
    while at + 8 <= body.len() {
        let id = &body[at..at + 4];
        let size = u32::from_le_bytes([body[at + 4], body[at + 5], body[at + 6], body[at + 7]]);
        let end = at + 8 + size as usize;
        if end > body.len() {
            return Err(damaged());
        }
        let wanted = keep.text && matches!(id, b"INAM" | b"IART");
        if found.note(label(id), wanted) {
            kept.extend_from_slice(&body[at..end]);
            if size & 1 == 1 {
                kept.push(0);
            }
        }
        at = end + (size & 1) as usize;
    }
    if kept.len() > 4 {
        out.write_all(b"LIST")?;
        out.write_all(&(kept.len() as u32).to_le_bytes())?;
        out.write_all(&kept)?;
    }
    Ok(())
}

/// Keep only the title and artist of a CAF information chunk.
fn caf_info(body: &[u8], out: &mut dyn Write, keep: Keep, found: &mut Found) -> Result<(), Error> {
    let mut parts = body.get(4..).ok_or_else(damaged)?.split(|b| *b == 0);
    let mut kept = Vec::new();
    let mut count = 0u32;
    while let (Some(key), Some(value)) = (parts.next(), parts.next()) {
        if key.is_empty() {
            break;
        }
        let name = String::from_utf8_lossy(key).to_ascii_lowercase();
        let wanted = keep.text && matches!(name.as_str(), "title" | "artist");
        if found.note(capitalised(&name), wanted) {
            for part in [key, value] {
                kept.extend_from_slice(part);
                kept.push(0);
            }
            count += 1;
        }
    }
    if count > 0 {
        out.write_all(b"info")?;
        out.write_all(&(kept.len() as u64 + 4).to_be_bytes())?;
        out.write_all(&count.to_be_bytes())?;
        out.write_all(&kept)?;
    }
    Ok(())
}

// MP4, MOV, M4V, M4A and 3GP -------------------------------------------------------

/// Child boxes of a box body; None when it isn't a list of boxes.
fn boxes(body: &[u8]) -> Option<Vec<Node>> {
    video_mute::parse(body, 7).ok()
}

/// Every metadata item in a `udta` or `meta` box, gathered into `items` when
/// it is to be kept (as iTunes-style items).
fn scan_metadata(node: &Node, keep: Keep, found: &mut Found, items: &mut Vec<Node>) {
    let body = node.body();
    match node.kind() {
        b"meta" => {
            // ISO files put a version before the children, QuickTime does not.
            let skip = if body.get(4..8) == Some(b"hdlr") {
                0
            } else {
                4
            };
            let Some(children) = boxes(body.get(skip..).unwrap_or_default()) else {
                found.note("Metadata", false);
                return;
            };
            let keys: Vec<String> = children
                .iter()
                .find(|c| c.kind() == b"keys")
                .map(|k| key_names(k.body()))
                .unwrap_or_default();
            for list in children.iter().filter(|c| c.kind() == b"ilst") {
                for item in boxes(list.body()).unwrap_or_default() {
                    scan_item(&item, &keys, keep, found, items);
                }
            }
            for child in &children {
                if child.kind() == b"XML_" || child.kind() == b"bxml" {
                    found.note("XML metadata", false);
                }
            }
        }
        b"free" | b"skip" => {}
        // QuickTime's own title and artist sit directly in udta, as a length,
        // a language and the text.
        kind @ (b"\xa9nam" | b"\xa9ART")
            if body.len() >= 4 && found.note(label(kind), keep.text) =>
        {
            let size = usize::from(u16::from_be_bytes([body[0], body[1]]));
            if let Some(text) = body.get(4..4 + size) {
                items.push(item(kind, 1, text));
            }
        }
        b"\xa9nam" | b"\xa9ART" => {}
        kind => {
            found.note(label(kind), false);
        }
    }
}

/// The names in a QuickTime `keys` box.
fn key_names(body: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = 8;
    while let Some(size) = video_mute::be32(body, at) {
        let Some(name) = body.get(at + 8..at + size as usize) else {
            break;
        };
        names.push(String::from_utf8_lossy(name).into_owned());
        at += size as usize;
    }
    names
}

fn scan_item(node: &Node, keys: &[String], keep: Keep, found: &mut Found, items: &mut Vec<Node>) {
    let mut kind = *node.kind();
    // With a `keys` box, an item's type is the number of its key.
    let number = u32::from_be_bytes(kind) as usize;
    if kind[0] == 0 && number >= 1 && number <= keys.len() {
        let key = keys[number - 1].as_str();
        let short = key.rsplit('.').next().unwrap_or(key);
        kind = match short {
            "title" => *b"\xa9nam",
            "artist" => *b"\xa9ART",
            "artwork" => *b"covr",
            _ => {
                let name = if key.contains("location") {
                    "Location".to_string()
                } else {
                    capitalised(short)
                };
                found.note(name, false);
                return;
            }
        };
    }
    let children = boxes(node.body()).unwrap_or_default();
    if &kind == b"----" {
        let name = children
            .iter()
            .find(|c| c.kind() == b"name")
            .and_then(|c| c.body().get(4..))
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .unwrap_or_default();
        // The encoder's lead-in and padding, which players trim: playback.
        if name == "iTunSMPB" {
            items.push(Node::Leaf(kind, node.body().to_vec()));
        } else {
            found.note(
                if name.is_empty() {
                    "Custom tag".into()
                } else {
                    name
                },
                false,
            );
        }
        return;
    }
    let wanted = match &kind {
        b"\xa9nam" | b"\xa9ART" => keep.text,
        b"covr" => keep.cover,
        _ => false,
    };
    if found.note(label(&kind), wanted)
        && let Some(data) = children.iter().find(|c| c.kind() == b"data")
        && !items.iter().any(|i| i.kind() == &kind)
    {
        let mut body = Vec::new();
        data.write(&mut body);
        items.push(Node::Leaf(kind, body));
    }
}

/// An iTunes item holding one value of the given data type.
fn item(kind: &[u8], data_type: u32, value: &[u8]) -> Node {
    let mut body = data_type.to_be_bytes().to_vec();
    body.extend([0; 4]);
    body.extend_from_slice(value);
    let mut data = Vec::new();
    Node::Leaf(*b"data", body).write(&mut data);
    Node::Leaf([kind[0], kind[1], kind[2], kind[3]], data)
}

/// `udta/meta/ilst` holding the kept items.
fn kept_udta(items: Vec<Node>) -> Node {
    let mut meta = vec![0; 4];
    let mut handler = vec![0; 8];
    handler.extend(b"mdirappl");
    handler.extend([0; 9]);
    Node::Leaf(*b"hdlr", handler).write(&mut meta);
    Node::Container(*b"ilst", items).write(&mut meta);
    Node::Container(*b"udta", vec![Node::Leaf(*b"meta", meta)])
}

/// Clear the creation and modification times of an `mvhd`, `tkhd` or `mdhd`.
fn clear_times(node: &mut Node, found: &mut Found) {
    let Node::Leaf(_, body) = node else { return };
    let end = if body.first() == Some(&1) { 20 } else { 12 };
    if let Some(times) = body.get_mut(4..end)
        && times.iter().any(|b| *b != 0)
    {
        times.fill(0);
        found.note("Creation date", false);
    }
}

fn track_id(trak: &Node) -> Option<u32> {
    let tkhd = trak.child(b"tkhd")?.body();
    video_mute::be32(tkhd, if tkhd.first() == Some(&1) { 20 } else { 12 })
}

/// The tracks named as chapter lists by other tracks.
fn chapter_tracks(traks: &[Node]) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    for trak in traks {
        let Some(tref) = trak.child(b"tref") else {
            continue;
        };
        for reference in boxes(tref.body()).unwrap_or_default() {
            if reference.kind() == b"chap" {
                ids.extend(
                    (0..reference.body().len() / 4)
                        .filter_map(|i| video_mute::be32(reference.body(), i * 4)),
                );
            }
        }
    }
    ids
}

/// The index without its metadata, and without tracks that only carry it.
fn clean_index(top: &Source, keep: Keep, found: &mut Found) -> Result<Node, Error> {
    let mut children = video_mute::parse(&top.moov, 1)?;
    if children.iter().any(|c| c.kind() == b"mvex") {
        return Err(Error::InvalidInput(
            "This is a fragmented movie, whose metadata can't be removed safely here.".into(),
        ));
    }
    let chapters = chapter_tracks(&children);
    let mut items = Vec::new();
    let mut dropped = false;
    let mut out = Vec::new();
    for mut child in children.drain(..) {
        match child.kind() {
            b"udta" => {
                for node in boxes(child.body()).unwrap_or_default() {
                    scan_metadata(&node, keep, found, &mut items);
                }
            }
            b"meta" => scan_metadata(&child, keep, found, &mut items),
            b"uuid" => {
                found.note("XMP or vendor data", false);
            }
            b"iods" | b"free" | b"skip" => {}
            b"trak" => {
                let handler = video_mute::handler(&child).unwrap_or_default();
                if track_id(&child).is_some_and(|id| chapters.contains(&id)) {
                    found.note("Chapter titles", false);
                    dropped = true;
                } else if matches!(
                    &handler,
                    b"vide" | b"soun" | b"sbtl" | b"subt" | b"clcp" | b"text" | b"tmcd"
                ) {
                    out.push(child);
                } else {
                    found.note("Timed metadata track", false);
                    dropped = true;
                }
            }
            b"mvhd" => {
                clear_times(&mut child, found);
                out.push(child);
            }
            _ => out.push(child),
        }
    }
    for trak in out.iter_mut() {
        let Node::Container(kind, parts) = trak else {
            continue;
        };
        if kind != b"trak" {
            continue;
        }
        parts.retain(|part| {
            match part.kind() {
                b"udta" => {
                    for node in boxes(part.body()).unwrap_or_default() {
                        // Track names and the like are never kept.
                        let mut none = Vec::new();
                        let nothing = Keep {
                            text: false,
                            cover: false,
                        };
                        scan_metadata(&node, nothing, found, &mut none);
                    }
                    false
                }
                b"meta" | b"uuid" => {
                    found.note("Track metadata", false);
                    false
                }
                // A reference to a track that is gone would dangle.
                b"tref" => !dropped,
                _ => true,
            }
        });
        for part in parts.iter_mut() {
            if part.kind() == b"tkhd" {
                clear_times(part, found);
            }
        }
        if let Some(Node::Container(_, media)) = trak.child_mut(b"mdia") {
            for part in media.iter_mut().filter(|p| p.kind() == b"mdhd") {
                clear_times(part, found);
            }
        }
    }
    if !items.is_empty() {
        out.push(kept_udta(items));
    }
    Ok(Node::Container(*b"moov", out))
}

fn movie(
    file: &mut File,
    out: &mut File,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    let mut found = Found::default();
    let top = video_mute::read_top(file)?;
    // Top-level boxes besides the index and the media are all descriptions.
    for node in boxes(&top.extra).unwrap_or_default() {
        match node.kind() {
            b"uuid" => {
                found.note("XMP or vendor data", false);
            }
            b"meta" => scan_metadata(&node, keep, &mut found, &mut Vec::new()),
            b"pdin" => {}
            other => {
                found.note(label(other), false);
            }
        }
    }
    let index = clean_index(&top, keep, &mut found)?;
    video_mute::write_movie(file, &top, index, &[], out, cancel)?;
    Ok(found)
}

// MKV, WebM, Ogg and Opus ----------------------------------------------------------

/// The metadata keys the engine reports for a file, lower case.
fn engine_tags(path: &Path) -> Result<BTreeMap<String, String>, Error> {
    let text = super::video::header(path).ok_or(Error::InvalidOutput)?;
    let mut tags = BTreeMap::new();
    let mut inside = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let line = line.trim_start();
        if line == "Metadata:" {
            inside = Some(indent);
            continue;
        }
        match inside {
            Some(at) if indent > at => {
                if let Some((key, value)) = line.split_once(':') {
                    let key = key.trim().to_ascii_lowercase();
                    // A continuation of a long value has no key.
                    if !key.is_empty() {
                        let value = value.strip_prefix(' ').unwrap_or(value);
                        tags.entry(key).or_insert_with(|| value.to_string());
                    }
                }
            }
            _ => inside = None,
        }
        if line.starts_with("Chapter #") {
            tags.insert("chapters".into(), String::new());
        }
        if line.starts_with("Stream #") && line.contains("Attachment:") {
            tags.insert("attachments".into(), String::new());
        }
        if line.starts_with("Stream #") && line.contains("(attached pic)") {
            tags.insert("cover art".into(), String::new());
        }
    }
    Ok(tags)
}

/// Written by every muxer and telling nothing about the person or the source.
const TECHNICAL: &[&str] = &["duration", "encoder"];

fn engine_strip(
    input: &Path,
    format: &str,
    output: &Path,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    let ogg = matches!(format, "ogg" | "opus");
    let before = engine_tags(input)?;
    let mut found = Found::default();
    let mut options: Vec<String> = if ogg {
        ["-map", "0:a"].map(String::from).to_vec()
    } else {
        ["-map", "0:V?", "-map", "0:a?", "-map", "0:s?"]
            .map(String::from)
            .to_vec()
    };
    options.extend(["-map_metadata", "-1", "-map_chapters", "-1", "-c", "copy"].map(String::from));
    options.extend(["-fflags", "+bitexact"].map(String::from));
    let mut wanted = BTreeSet::new();
    if keep.text {
        for key in ["title", "artist"] {
            if let Some(value) = before.get(key) {
                let target = if ogg { "-metadata:s:a:0" } else { "-metadata" };
                options.extend([target.into(), format!("{key}={value}")]);
                wanted.insert(key.to_string());
            }
        }
    }
    let container = match format {
        "webm" => "webm",
        "mkv" => "matroska",
        "opus" => "opus",
        _ => "ogg",
    };
    options.extend(["-f".into(), container.into()]);
    super::media::run_engine(input, &options, Some(output), cancel)?;
    let after = engine_tags(output)?;
    if after
        .keys()
        .any(|k| !wanted.contains(k) && !TECHNICAL.contains(&k.as_str()))
    {
        return Err(Error::InvalidOutput);
    }
    super::media::run_engine(
        output,
        &["-map", "0", "-c", "copy"].map(String::from),
        None,
        cancel,
    )
    .map_err(|_| Error::InvalidOutput)?;
    for key in before.into_keys() {
        if !TECHNICAL.contains(&key.as_str()) {
            found.note(capitalised(&key), wanted.contains(&key));
        }
    }
    Ok(found)
}

// The tool -------------------------------------------------------------------------

fn strip_file(
    input: &Path,
    format: &str,
    stage: &mut tempfile::NamedTempFile,
    keep: Keep,
    cancel: &Cancellation,
) -> Result<Found, Error> {
    if matches!(format, "mkv" | "webm" | "ogg" | "opus") {
        return engine_strip(input, format, stage.path(), keep, cancel);
    }
    let mut source = crate::open_regular(input)?;
    if matches!(format, "mp4" | "mov" | "m4v" | "m4a" | "3gp") {
        return movie(&mut source, stage.as_file_mut(), keep, cancel);
    }
    let mut out = BufWriter::new(stage.as_file_mut());
    let found = match format {
        "mp3" | "aac" => mpeg(&mut source, &mut out, keep, cancel),
        "flac" => flac(&mut source, &mut out, keep, cancel),
        "wav" => chunked(&mut source, &mut out, Chunked::Wav, keep, cancel),
        "aiff" => chunked(&mut source, &mut out, Chunked::Aiff, keep, cancel),
        _ => chunked(&mut source, &mut out, Chunked::Caf, keep, cancel),
    }?;
    out.flush()?;
    Ok(found)
}

fn list(set: &BTreeSet<String>) -> String {
    set.iter().cloned().collect::<Vec<_>>().join(", ")
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let o = ctx.options();
    let keep = Keep {
        text: o.keep_title_artist.unwrap_or(false),
        cover: o.keep_cover.unwrap_or(false),
    };
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Removing metadata", index, total);
        let format = super::detect_format(input)?;
        if !READS.contains(&format.as_str()) {
            return Err(Error::CodecUnavailable(format!(
                "{} is {}; metadata can't be removed from it and checked here. Supported: {}.",
                display_name(input),
                format.to_uppercase(),
                READS.join(", ")
            )));
        }
        let mut stage = ctx.stage(input)?;
        let found = strip_file(input, &format, &mut stage, keep, ctx.cancel)?;
        // Read the result again: nothing but what was kept may be left.
        if !matches!(format.as_str(), "mkv" | "webm" | "ogg" | "opus") {
            let mut again = ctx.stage(input)?;
            let left = strip_file(stage.path(), &format, &mut again, keep, ctx.cancel)?;
            if !left.removed.is_empty() {
                return Err(Error::InvalidOutput);
            }
        }
        let name = display_name(input);
        let mut notice = if found.removed.is_empty() {
            format!("{name}: no metadata to remove was found.")
        } else {
            format!("{name}: removed {}.", list(&found.removed))
        };
        if !found.kept.is_empty() {
            notice.push_str(&format!(" Kept {}.", list(&found.kept)));
        }
        if keep.cover
            && found
                .removed
                .iter()
                .any(|r| r == "Cover art" || r == "Attachments")
        {
            notice.push_str(" Cover art can't be kept in this format.");
        }
        done.notices.push(notice);
        let extension = super::extension(input);
        let extension = if extension.is_empty() {
            format.clone()
        } else {
            extension
        };
        let output = o
            .name
            .clone()
            .filter(|_| total == 1)
            .unwrap_or_else(|| format!("{} no metadata", stem(input)));
        ctx.publish_stage(done, stage, input, &extension, Some(&output))?;
    }
    ctx.step("Removing metadata", total, total);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::{request, run, tone, write};
    use std::path::PathBuf;

    fn strip(input: &Path, text: bool, cover: bool) -> (PathBuf, String) {
        let options = FileToolOptions {
            keep_title_artist: text.then_some(true),
            keep_cover: cover.then_some(true),
            ..Default::default()
        };
        let original = std::fs::read(input).unwrap();
        let done = run(&request("media-strip", vec![input.into()], options)).unwrap();
        assert_eq!(std::fs::read(input).unwrap(), original);
        (done.outputs[0].path.clone(), done.notices.join("\n"))
    }

    fn contains(path: &Path, needle: &str) -> bool {
        std::fs::read(path)
            .unwrap()
            .windows(needle.len())
            .any(|w| w == needle.as_bytes())
    }

    /// A tagged file made by the engine from a one-second tone.
    fn tagged(dir: &Path, name: &str, codec: &[&str], extra: &[&str]) -> Option<PathBuf> {
        let engine = crate::files::media::media_engine()?;
        let wav = dir.join("source.wav");
        tone(&wav, 440.0, 1.0);
        let out = dir.join(name);
        let status = std::process::Command::new(engine)
            .args(["-v", "error", "-y", "-i"])
            .arg(&wav)
            .args(codec)
            .args([
                "-metadata",
                "title=KeepTitle",
                "-metadata",
                "artist=KeepArtist",
            ])
            .args([
                "-metadata",
                "album=SecretAlbum",
                "-metadata",
                "comment=SecretComment",
            ])
            .args(extra)
            .arg(&out)
            .status()
            .unwrap();
        status.success().then_some(out)
    }

    /// The sound, decoded.
    fn samples(path: &Path) -> Vec<u8> {
        let engine = crate::files::media::media_engine().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("a.wav");
        assert!(
            std::process::Command::new(engine)
                .args(["-v", "error", "-i"])
                .arg(path)
                .args([
                    "-vn",
                    "-map_metadata",
                    "-1",
                    "-c:a",
                    "pcm_s16le",
                    "-fflags",
                    "+bitexact"
                ])
                .arg(&out)
                .status()
                .unwrap()
                .success()
        );
        std::fs::read(out).unwrap()
    }

    #[test]
    fn audio_formats_lose_their_tags_and_keep_their_sound() {
        let dir = tempfile::tempdir().unwrap();
        let mut ran = 0;
        for (name, codec) in [
            ("a.mp3", "libmp3lame"),
            ("a.flac", "flac"),
            ("a.wav", "pcm_s16le"),
            ("a.aiff", "pcm_s16be"),
            ("a.m4a", "alac"),
            ("a.ogg", "libopus"),
            ("a.opus", "libopus"),
            ("a.mkv", "flac"),
            ("a.webm", "libopus"),
        ] {
            let Some(input) = tagged(dir.path(), name, &["-c:a", codec], &[]) else {
                return;
            };
            ran += 1;
            let sound = samples(&input);
            let (clean, notice) = strip(&input, false, false);
            assert!(notice.contains("removed"), "{name}: {notice}");
            for secret in ["KeepTitle", "KeepArtist", "SecretAlbum", "SecretComment"] {
                assert!(!contains(&clean, secret), "{name}: {secret} in {notice}");
            }
            assert_eq!(samples(&clean), sound, "{name}");

            std::fs::remove_file(clean).unwrap();
            let (kept, notice) = strip(&input, true, false);
            // AIFF has no place the engine writes an artist to.
            assert!(contains(&kept, "KeepTitle"), "{name}: {notice}");
            assert!(!contains(&kept, "SecretAlbum"), "{name}: {notice}");
            assert!(!contains(&kept, "SecretComment"), "{name}: {notice}");
            assert_eq!(samples(&kept), sound, "{name}");
            std::fs::remove_file(kept).unwrap();
        }
        assert_eq!(ran, 9);
    }

    #[test]
    fn caf_information_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let chunk = |id: &[u8; 4], body: &[u8]| {
            let mut out = id.to_vec();
            out.extend((body.len() as u64).to_be_bytes());
            out.extend_from_slice(body);
            out
        };
        let mut caf = b"caff\0\x01\0\0".to_vec();
        caf.extend(chunk(b"desc", &[0; 32]));
        caf.extend(chunk(b"info", b"\0\0\0\x02title\0Kept\0comments\0Secret\0"));
        caf.extend(chunk(b"data", &[0; 16]));
        let input = write(dir.path(), "a.caf", &caf);
        let (clean, _) = strip(&input, false, false);
        assert!(!contains(&clean, "Kept") && !contains(&clean, "Secret"));
        std::fs::remove_file(clean).unwrap();
        let (kept, _) = strip(&input, true, false);
        assert!(contains(&kept, "Kept") && !contains(&kept, "Secret"));
    }

    #[test]
    fn mp3_cover_art_is_optional_and_unsupported_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let frame = |id: &str, body: &[u8]| {
            let mut out = id.as_bytes().to_vec();
            out.extend((body.len() as u32).to_be_bytes());
            out.extend([0, 0]);
            out.extend_from_slice(body);
            out
        };
        let frames = [
            frame("TIT2", b"\0Title"),
            frame("APIC", b"\0image/png\0\x03\0COVERBYTES"),
            frame("PRIV", b"owner\0PrivateData"),
        ]
        .concat();
        let mut mp3 = b"ID3\x03\0\0\0\0\0".to_vec();
        mp3.push(frames.len() as u8);
        mp3.extend(frames);
        let audio = [0xff, 0xfb, 0x90, 0x00, 1, 2, 3, 4];
        mp3.extend(audio);
        mp3.extend(b"TAG");
        mp3.extend([b'z'; 125]);
        let input = write(dir.path(), "a.mp3", &mp3);
        let (clean, notice) = strip(&input, false, false);
        assert_eq!(std::fs::read(&clean).unwrap(), audio, "{notice}");
        std::fs::remove_file(clean).unwrap();
        let (kept, _) = strip(&input, false, true);
        assert!(contains(&kept, "COVERBYTES") && !contains(&kept, "PrivateData"));
        assert!(std::fs::read(&kept).unwrap().ends_with(&audio));

        let avi = write(dir.path(), "a.avi", b"RIFF\0\0\0\0AVI LIST");
        assert!(run(&request("media-strip", vec![avi], Default::default())).is_err());
        let junk = write(dir.path(), "junk.mp3", b"\x00\x01not really");
        assert!(run(&request("media-strip", vec![junk], Default::default())).is_err());
    }

    /// A real H.264 and AAC movie from macOS, carrying a location.
    #[test]
    fn a_phone_style_movie_loses_its_location_and_keeps_every_picture_byte() {
        if !crate::files::media::system_media_available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let Some(source) = tagged(dir.path(), "tagged.m4a", &["-c:a", "alac"], &[]) else {
            return;
        };
        let m4a = dir.path().join("aac.m4a");
        assert!(
            std::process::Command::new("/usr/bin/afconvert")
                .args(["-f", "m4af", "-d", "aac"])
                .arg(dir.path().join("source.wav"))
                .arg(&m4a)
                .status()
                .unwrap()
                .success()
        );
        drop(source);
        let engine = crate::files::media::media_engine().unwrap();
        let frame = dir.path().join("frame.png");
        image::RgbImage::from_pixel(128, 72, image::Rgb([10, 200, 90]))
            .save(&frame)
            .unwrap();
        let mjpeg = dir.path().join("mjpeg.mov");
        assert!(
            std::process::Command::new(&engine)
                .args([
                    "-v",
                    "error",
                    "-loop",
                    "1",
                    "-framerate",
                    "25",
                    "-t",
                    "1",
                    "-i"
                ])
                .arg(&frame)
                .args(["-c:v", "mjpeg", "-pix_fmt", "yuvj420p"])
                .arg(&mjpeg)
                .status()
                .unwrap()
                .success()
        );
        let h264 = dir.path().join("h264.mov");
        assert!(
            std::process::Command::new("/usr/bin/avconvert")
                .args(["--preset", "PresetHighestQuality", "--source"])
                .arg(&mjpeg)
                .arg("--output")
                .arg(&h264)
                .status()
                .unwrap()
                .success()
        );
        let input = dir.path().join("phone.mov");
        assert!(
            std::process::Command::new(&engine)
                .args(["-v", "error", "-i"])
                .arg(&h264)
                .arg("-i")
                .arg(&m4a)
                .args(["-map", "0:v", "-map", "1:a", "-c", "copy"])
                .args(["-metadata", "location=+51.5000-000.1000/"])
                .args([
                    "-metadata",
                    "title=KeepTitle",
                    "-metadata",
                    "comment=SecretComment"
                ])
                .arg(&input)
                .status()
                .unwrap()
                .success()
        );
        assert!(contains(&input, "+51.5000-000.1000"));
        let payload = |path: &Path, stream: &str| {
            let out = dir.path().join("p.mkv");
            assert!(
                std::process::Command::new(&engine)
                    .args(["-v", "error", "-y", "-i"])
                    .arg(path)
                    .args(["-map", stream, "-c", "copy", "-map_metadata", "-1"])
                    .args(["-fflags", "+bitexact"])
                    .arg(&out)
                    .status()
                    .unwrap()
                    .success()
            );
            std::fs::read(out).unwrap()
        };
        let (clean, notice) = strip(&input, false, false);
        assert!(notice.contains("Location"), "{notice}");
        for secret in ["+51.5000-000.1000", "KeepTitle", "SecretComment"] {
            assert!(!contains(&clean, secret), "{secret}: {notice}");
        }
        for stream in ["0:v", "0:a"] {
            assert_eq!(payload(&clean, stream), payload(&input, stream), "{stream}");
        }
        std::fs::remove_file(clean).unwrap();
        let (kept, notice) = strip(&input, true, false);
        assert!(contains(&kept, "KeepTitle"), "{notice}");
        assert!(!contains(&kept, "+51.5000-000.1000"), "{notice}");

        // The newer QuickTime form, with named keys.
        let keyed = dir.path().join("keyed.mov");
        assert!(
            std::process::Command::new(&engine)
                .args(["-v", "error", "-i"])
                .arg(&input)
                .args(["-map", "0", "-c", "copy", "-map_metadata", "-1"])
                .args(["-movflags", "use_metadata_tags"])
                .args([
                    "-metadata",
                    "com.apple.quicktime.location.ISO6709=+12.3456+065.4321/"
                ])
                .args(["-metadata", "title=KeyedTitle"])
                .arg(&keyed)
                .status()
                .unwrap()
                .success()
        );
        assert!(contains(&keyed, "+12.3456+065.4321"));
        let (kept, notice) = strip(&keyed, true, false);
        assert!(!contains(&kept, "+12.3456+065.4321"), "{notice}");
        assert!(contains(&kept, "KeyedTitle"), "{notice}");
        assert!(notice.contains("Location"), "{notice}");
    }
}
