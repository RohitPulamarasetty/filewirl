//! Remove the soundtrack from MP4, MOV, M4V and 3GP movies without
//! re-encoding.
//!
//! The movie's index (`moov`) is rewritten without its audio tracks and every
//! remaining chunk of picture (or subtitle) data is copied byte for byte into
//! a new `mdat`, so the sound is really gone from the file and not merely
//! hidden. Chunk offsets are rebuilt and the result is read back and compared
//! with the source before it is published. Fragmented movies (`moof`) and
//! compact sample tables (`stz2`) are refused rather than guessed at.
use super::{Context, FileToolCompleted, display_name, stem};
use crate::{Cancellation, Error};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

pub(crate) const READS: &[&str] = &["mp4", "mov", "m4v", "3gp", "webm", "mkv"];
/// Containers the media engine copies; the rest are rewritten here.
const BY_ENGINE: &[&str] = &["webm", "mkv"];

/// The index of one movie may not exceed this size.
const MAX_MOOV: u64 = 256 * 1024 * 1024;
/// Other top-level boxes kept after the media data stay under this size.
const MAX_EXTRA: u64 = 64 * 1024 * 1024;
const CONTAINERS: &[&[u8; 4]] = &[b"moov", b"trak", b"mdia", b"minf", b"stbl"];

fn unsupported(why: &str) -> Error {
    Error::InvalidInput(format!("This movie can't be muted here: {why}."))
}

pub(super) enum Node {
    Leaf([u8; 4], Vec<u8>),
    Container([u8; 4], Vec<Node>),
}
impl Node {
    pub(super) fn kind(&self) -> &[u8; 4] {
        match self {
            Node::Leaf(k, _) | Node::Container(k, _) => k,
        }
    }
    pub(super) fn children(&self) -> &[Node] {
        match self {
            Node::Container(_, c) => c,
            Node::Leaf(..) => &[],
        }
    }
    pub(super) fn child(&self, kind: &[u8; 4]) -> Option<&Node> {
        self.children().iter().find(|c| c.kind() == kind)
    }
    pub(super) fn child_mut(&mut self, kind: &[u8; 4]) -> Option<&mut Node> {
        match self {
            Node::Container(_, c) => c.iter_mut().find(|c| c.kind() == kind),
            Node::Leaf(..) => None,
        }
    }
    pub(super) fn body(&self) -> &[u8] {
        match self {
            Node::Leaf(_, b) => b,
            Node::Container(..) => &[],
        }
    }
    pub(super) fn write(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend_from_slice(&[0; 8]);
        match self {
            Node::Leaf(k, body) => {
                out[start + 4..start + 8].copy_from_slice(k);
                out.extend_from_slice(body);
            }
            Node::Container(k, children) => {
                out[start + 4..start + 8].copy_from_slice(k);
                for c in children {
                    c.write(out);
                }
            }
        }
        let size = (out.len() - start) as u64;
        if size <= u64::from(u32::MAX) {
            out[start..start + 4].copy_from_slice(&(size as u32).to_be_bytes());
        } else {
            // A child above 4 GB takes the 64-bit header form.
            let mut header = Vec::with_capacity(16);
            header.extend_from_slice(&1u32.to_be_bytes());
            header.extend_from_slice(&out[start + 4..start + 8]);
            header.extend_from_slice(&(size + 8).to_be_bytes());
            out.splice(start..start + 8, header);
        }
    }
}

/// Header of the box at `data[at..]`: (kind, header length, total size).
fn header(data: &[u8], at: usize) -> Option<([u8; 4], usize, usize)> {
    let h = data.get(at..at + 8)?;
    let size = u32::from_be_bytes(h[0..4].try_into().ok()?) as u64;
    let kind: [u8; 4] = h[4..8].try_into().ok()?;
    let (head, total) = match size {
        1 => {
            let big = u64::from_be_bytes(data.get(at + 8..at + 16)?.try_into().ok()?);
            (16, big)
        }
        0 => (8, (data.len() - at) as u64),
        n => (8, n),
    };
    if total < head as u64 || at as u64 + total > data.len() as u64 {
        return None;
    }
    Some((kind, head, total as usize))
}

pub(super) fn parse(data: &[u8], depth: u8) -> Result<Vec<Node>, Error> {
    if depth > 8 {
        return Err(unsupported("its index is nested too deeply"));
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let (kind, head, total) = header(data, at)
            .ok_or_else(|| Error::InvalidInput("This movie's index is damaged.".into()))?;
        let body = &data[at + head..at + total];
        out.push(if CONTAINERS.contains(&&kind) {
            Node::Container(kind, parse(body, depth + 1)?)
        } else {
            Node::Leaf(kind, body.to_vec())
        });
        at += total;
    }
    Ok(out)
}

pub(super) fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn handler(trak: &Node) -> Option<[u8; 4]> {
    let hdlr = trak.child(b"mdia")?.child(b"hdlr")?.body();
    hdlr.get(8..12)?.try_into().ok()
}

/// Where each chunk of a track lies in the source file.
struct Chunks {
    offsets: Vec<u64>,
    sizes: Vec<u64>,
}

fn chunks(trak: &Node) -> Result<Chunks, Error> {
    let stbl = trak
        .child(b"mdia")
        .and_then(|m| m.child(b"minf"))
        .and_then(|m| m.child(b"stbl"))
        .ok_or_else(|| unsupported("a track has no sample table"))?;
    if stbl.child(b"stz2").is_some() {
        return Err(unsupported("it uses compact sample sizes"));
    }
    let bad = || unsupported("a sample table is damaged");
    let offsets: Vec<u64> = if let Some(stco) = stbl.child(b"stco") {
        let b = stco.body();
        let n = be32(b, 4).ok_or_else(bad)? as usize;
        (0..n)
            .map(|i| be32(b, 8 + i * 4).map(u64::from))
            .collect::<Option<_>>()
            .ok_or_else(bad)?
    } else if let Some(co64) = stbl.child(b"co64") {
        let b = co64.body();
        let n = be32(b, 4).ok_or_else(bad)? as usize;
        (0..n)
            .map(|i| {
                b.get(8 + i * 8..16 + i * 8)
                    .map(|s| u64::from_be_bytes(s.try_into().unwrap()))
            })
            .collect::<Option<_>>()
            .ok_or_else(bad)?
    } else {
        return Err(bad());
    };
    let stsc = stbl.child(b"stsc").ok_or_else(bad)?.body();
    let runs: Vec<(u32, u32)> = (0..be32(stsc, 4).ok_or_else(bad)? as usize)
        .map(|i| Some((be32(stsc, 8 + i * 12)?, be32(stsc, 12 + i * 12)?)))
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let stsz = stbl.child(b"stsz").ok_or_else(bad)?.body();
    let uniform = u64::from(be32(stsz, 4).ok_or_else(bad)?);
    let samples = be32(stsz, 8).ok_or_else(bad)? as usize;
    let size_of = |i: usize| -> Option<u64> {
        if uniform != 0 {
            (i < samples).then_some(uniform)
        } else {
            be32(stsz, 12 + i * 4).map(u64::from)
        }
    };
    let mut sizes = Vec::with_capacity(offsets.len());
    let mut sample = 0usize;
    for chunk in 1..=offsets.len() as u32 {
        let per = runs
            .iter()
            .rev()
            .find(|(first, _)| *first <= chunk)
            .map(|(_, per)| *per as usize)
            .ok_or_else(bad)?;
        let mut total = 0;
        for _ in 0..per {
            total += size_of(sample).ok_or_else(bad)?;
            sample += 1;
        }
        sizes.push(total);
    }
    Ok(Chunks { offsets, sizes })
}

fn set_offsets(trak: &mut Node, new: &[u64]) -> Result<(), Error> {
    let stbl = trak
        .child_mut(b"mdia")
        .and_then(|m| m.child_mut(b"minf"))
        .and_then(|m| m.child_mut(b"stbl"))
        .ok_or(Error::InvalidOutput)?;
    let Node::Container(_, children) = stbl else {
        return Err(Error::InvalidOutput);
    };
    for child in children {
        match child {
            Node::Leaf(k, body) if k == b"stco" => {
                for (i, offset) in new.iter().enumerate() {
                    let value = u32::try_from(*offset).map_err(|_| {
                        unsupported("it needs 64-bit chunk offsets that its format doesn't use")
                    })?;
                    body[8 + i * 4..12 + i * 4].copy_from_slice(&value.to_be_bytes());
                }
            }
            Node::Leaf(k, body) if k == b"co64" => {
                for (i, offset) in new.iter().enumerate() {
                    body[8 + i * 8..16 + i * 8].copy_from_slice(&offset.to_be_bytes());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) struct Source {
    ftyp: Vec<u8>,
    pub(super) moov: Vec<u8>,
    /// Other top-level boxes, copied after the media data.
    pub(super) extra: Vec<u8>,
}

fn read_exact_at(file: &mut std::fs::File, at: u64, len: usize) -> Result<Vec<u8>, Error> {
    file.seek(SeekFrom::Start(at))?;
    let mut buf = vec![0; len];
    file.read_exact(&mut buf)
        .map_err(|_| Error::InvalidInput("This movie is shorter than its index says.".into()))?;
    Ok(buf)
}

pub(super) fn read_top(file: &mut std::fs::File) -> Result<Source, Error> {
    let len = file.metadata()?.len();
    let mut at = 0u64;
    let (mut ftyp, mut moov, mut extra) = (Vec::new(), Vec::new(), Vec::new());
    while at + 8 <= len {
        let head = read_exact_at(file, at, 16.min((len - at) as usize))?;
        let (kind, h, total) = {
            let size = u32::from_be_bytes(head[0..4].try_into().unwrap()) as u64;
            let kind: [u8; 4] = head[4..8].try_into().unwrap();
            match size {
                1 if head.len() >= 16 => (
                    kind,
                    16,
                    u64::from_be_bytes(head[8..16].try_into().unwrap()),
                ),
                0 => (kind, 8, len - at),
                n => (kind, 8, n),
            }
        };
        if total < h || at + total > len {
            return Err(Error::InvalidInput(
                "This movie is damaged or cut short.".into(),
            ));
        }
        match &kind {
            b"moof" | b"mfra" => return Err(unsupported("it is a fragmented movie")),
            b"ftyp" if total <= 4096 => ftyp = read_exact_at(file, at, total as usize)?,
            b"moov" => {
                if total > MAX_MOOV {
                    return Err(Error::InvalidInput(
                        "This movie's index is too large.".into(),
                    ));
                }
                moov = read_exact_at(file, at + h, (total - h) as usize)?;
            }
            b"mdat" | b"free" | b"skip" | b"wide" | b"ftyp" => {}
            _ => {
                if total > MAX_EXTRA {
                    return Err(unsupported("it holds a large unknown section"));
                }
                extra.extend(read_exact_at(file, at, total as usize)?);
            }
        }
        at += total;
    }
    if ftyp.is_empty() || moov.is_empty() {
        return Err(Error::InvalidInput(
            "This isn't a movie Filewirl can read (no ftyp or moov box).".into(),
        ));
    }
    Ok(Source { ftyp, moov, extra })
}

/// Copy `range` pieces of `from` to `out` in order, hashing what is copied.
fn copy_ranges(
    from: &mut std::fs::File,
    ranges: &[(u64, u64)],
    out: &mut dyn Write,
    cancel: &Cancellation,
) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    for &(offset, size) in ranges {
        cancel.check()?;
        from.seek(SeekFrom::Start(offset))?;
        let mut left = size;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            from.read_exact(&mut buf[..n])
                .map_err(|_| Error::InvalidInput("This movie is cut short.".into()))?;
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            left -= n as u64;
        }
    }
    Ok(hash.finalize().into())
}

fn hash_ranges(
    file: &mut std::fs::File,
    ranges: &[(u64, u64)],
    cancel: &Cancellation,
) -> Result<[u8; 32], Error> {
    copy_ranges(file, ranges, &mut std::io::sink(), cancel)
}

/// Write `input` without its audio tracks to `out`. Returns the number of
/// audio tracks removed.
pub(crate) fn mute_file(
    input: &Path,
    out: &mut std::fs::File,
    cancel: &Cancellation,
) -> Result<usize, Error> {
    let mut source = crate::open_regular(input)?;
    let top = read_top(&mut source)?;
    let mut moov = Node::Container(*b"moov", parse(&top.moov, 1)?);
    let Node::Container(_, children) = &mut moov else {
        unreachable!()
    };
    if children.iter().any(|c| c.kind() == b"mvex") {
        return Err(unsupported("it is a fragmented movie"));
    }
    let audio = children
        .iter()
        .filter(|c| c.kind() == b"trak" && handler(c) == Some(*b"soun"))
        .count();
    if audio == 0 {
        return Err(Error::InvalidInput(format!(
            "{} has no sound to remove.",
            display_name(input)
        )));
    }
    children
        .retain(|c| !(c.kind() == b"trak" && handler(c) == Some(*b"soun")) && c.kind() != b"iods");
    if !children
        .iter()
        .any(|c| c.kind() == b"trak" && handler(c) == Some(*b"vide"))
    {
        return Err(Error::InvalidInput(format!(
            "{} has no picture, only sound. Use Video to audio instead.",
            display_name(input)
        )));
    }
    write_movie(&mut source, &top, moov, &top.extra, out, cancel)?;
    Ok(audio)
}

/// Write a movie made of `top`'s file type, the index `moov` and every chunk
/// its remaining tracks refer to, copied from `source` and read back.
pub(super) fn write_movie(
    source: &mut std::fs::File,
    top: &Source,
    mut moov: Node,
    extra: &[u8],
    out: &mut std::fs::File,
    cancel: &Cancellation,
) -> Result<(), Error> {
    // Every remaining chunk, in the order it lies in the source.
    let mut all: Vec<(u64, u64, usize, usize)> = Vec::new();
    for (t, trak) in moov
        .children()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind() == b"trak")
    {
        let c = chunks(trak)?;
        for (i, (offset, size)) in c.offsets.iter().zip(&c.sizes).enumerate() {
            all.push((*offset, *size, t, i));
        }
    }
    all.sort_by_key(|c| (c.0, c.2, c.3));
    let source_len = source.metadata()?.len();
    let mut end = 0;
    for (offset, size, ..) in &all {
        if *offset < end || offset.saturating_add(*size) > source_len {
            return Err(unsupported(
                "its picture data overlaps or lies outside the file",
            ));
        }
        end = offset + size;
    }
    let data_total: u64 = all.iter().map(|c| c.1).sum();
    let mdat_head: u64 = if data_total + 8 <= u64::from(u32::MAX) {
        8
    } else {
        16
    };
    // Offsets don't change the index's size, so lay it out once to learn it.
    let mut probe = Vec::new();
    moov.write(&mut probe);
    let data_start = top.ftyp.len() as u64 + probe.len() as u64 + mdat_head;
    let mut fresh: Vec<Vec<u64>> = vec![Vec::new(); moov.children().len()];
    let mut ranges = Vec::with_capacity(all.len());
    let mut position = data_start;
    for (offset, size, t, i) in &all {
        if fresh[*t].len() <= *i {
            fresh[*t].resize(*i + 1, 0);
        }
        fresh[*t][*i] = position;
        ranges.push((*offset, *size));
        position += size;
    }
    let Node::Container(_, children) = &mut moov else {
        unreachable!()
    };
    for (t, offsets) in fresh.iter().enumerate() {
        if children[t].kind() == b"trak" {
            set_offsets(&mut children[t], offsets)?;
        }
    }
    let mut index = Vec::new();
    moov.write(&mut index);
    if index.len() != probe.len() {
        return Err(Error::InvalidOutput);
    }
    out.write_all(&top.ftyp)?;
    out.write_all(&index)?;
    if mdat_head == 8 {
        out.write_all(&((data_total + 8) as u32).to_be_bytes())?;
        out.write_all(b"mdat")?;
    } else {
        out.write_all(&1u32.to_be_bytes())?;
        out.write_all(b"mdat")?;
        out.write_all(&(data_total + 16).to_be_bytes())?;
    }
    let mut writer = std::io::BufWriter::with_capacity(1 << 20, &mut *out);
    let expected = copy_ranges(source, &ranges, &mut writer, cancel)?;
    writer.flush()?;
    drop(writer);
    out.write_all(extra)?;
    out.sync_all()?;
    // Read the new file's chunks back by the offsets it now declares.
    let written: Vec<(u64, u64)> = ranges
        .iter()
        .scan(data_start, |at, (_, size)| {
            let r = (*at, *size);
            *at += size;
            Some(r)
        })
        .collect();
    let mut again = out.try_clone()?;
    if hash_ranges(&mut again, &written, cancel)? != expected {
        return Err(Error::InvalidOutput);
    }
    Ok(())
}

pub(crate) fn mute(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Removing sound", index, total);
        let format = super::detect_format(input)?;
        if !READS.contains(&format.as_str()) {
            return Err(Error::CodecUnavailable(format!(
                "{} is {}; sound can be removed from MP4, MOV, M4V, 3GP, WebM and MKV movies.",
                display_name(input),
                format.to_uppercase()
            )));
        }
        let mut stage;
        let mut removed = 0;
        if BY_ENGINE.contains(&format.as_str()) {
            stage = ctx.stage(input)?;
            super::video::drop_sound(ctx, input, stage.path())?;
        } else {
            stage = ctx.stage(input)?;
            removed = mute_file(input, stage.as_file_mut(), ctx.cancel)?;
            let info = super::media::mp4_info(stage.path())?;
            if !info.codec.is_empty() || info.width == 0 || info.seconds <= 0.0 {
                return Err(Error::InvalidOutput);
            }
        }
        if removed > 1 {
            done.notices.push(format!(
                "{} had {removed} sound tracks; all were removed.",
                display_name(input)
            ));
        }
        let name = ctx
            .options()
            .name
            .clone()
            .filter(|_| total == 1)
            .unwrap_or_else(|| format!("{} muted", stem(input)));
        ctx.publish_stage(done, stage, input, &format, Some(&name))?;
    }
    ctx.step("Removing sound", total, total);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }
    fn be(n: u32) -> [u8; 4] {
        n.to_be_bytes()
    }
    /// A track whose chunks are `sizes` (one sample per chunk), at `offsets`.
    fn trak(
        handler: &[u8; 4],
        codec: &[u8; 4],
        offsets: &[u64],
        sizes: &[u32],
        wide: bool,
    ) -> Vec<u8> {
        let mut tkhd = vec![0u8; 84];
        tkhd[0] = 0;
        tkhd[3] = 7;
        // width and height as 16.16 fixed point
        tkhd[76..80].copy_from_slice(&(320u32 << 16).to_be_bytes());
        tkhd[80..84].copy_from_slice(&(240u32 << 16).to_be_bytes());
        let mut mdhd = vec![0u8; 24];
        mdhd[12..16].copy_from_slice(&be(1000));
        mdhd[16..20].copy_from_slice(&be(2000));
        let mut hdlr = vec![0u8; 8];
        hdlr.extend_from_slice(handler);
        hdlr.extend_from_slice(&[0; 13]);
        let mut stsd = vec![0, 0, 0, 0];
        stsd.extend_from_slice(&be(1));
        stsd.extend_from_slice(&be(16));
        stsd.extend_from_slice(codec);
        stsd.extend_from_slice(&[0; 8]);
        let mut stsc = vec![0, 0, 0, 0];
        stsc.extend_from_slice(&be(1));
        stsc.extend_from_slice(&[&be(1)[..], &be(1), &be(1)].concat());
        let mut stsz = vec![0u8; 4];
        stsz.extend_from_slice(&be(0));
        stsz.extend_from_slice(&be(sizes.len() as u32));
        for s in sizes {
            stsz.extend_from_slice(&be(*s));
        }
        let mut offs = vec![0u8; 4];
        offs.extend_from_slice(&be(offsets.len() as u32));
        for o in offsets {
            if wide {
                offs.extend_from_slice(&o.to_be_bytes());
            } else {
                offs.extend_from_slice(&be(*o as u32));
            }
        }
        let stbl = [
            bx(b"stsd", &stsd),
            bx(b"stsc", &stsc),
            bx(b"stsz", &stsz),
            bx(if wide { b"co64" } else { b"stco" }, &offs),
        ]
        .concat();
        let minf = bx(b"stbl", &stbl);
        let mdia = [bx(b"mdhd", &mdhd), bx(b"hdlr", &hdlr), bx(b"minf", &minf)].concat();
        bx(b"trak", &[bx(b"tkhd", &tkhd), bx(b"mdia", &mdia)].concat())
    }
    fn mvhd() -> Vec<u8> {
        let mut b = vec![0u8; 100];
        b[12..16].copy_from_slice(&be(1000));
        b[16..20].copy_from_slice(&be(2000));
        bx(b"mvhd", &b)
    }
    const V: [&[u8]; 2] = [b"VIDEO-CHUNK-ONE-0123456789", b"VIDEO-CHUNK-TWO"];
    const A: [&[u8]; 2] = [b"audio-chunk-one", b"audio-chunk-two-longer"];

    /// Interleaved V0 A0 V1 A1; `moov_last` mimics unoptimised files.
    fn movie(moov_last: bool, wide: bool) -> Vec<u8> {
        let ftyp = bx(b"ftyp", b"isom\0\0\x02\0isomiso2mp41");
        let data: Vec<u8> = [V[0], A[0], V[1], A[1]].concat();
        let build = |base: u64| {
            let v0 = base;
            let a0 = v0 + V[0].len() as u64;
            let v1 = a0 + A[0].len() as u64;
            let a1 = v1 + V[1].len() as u64;
            bx(
                b"moov",
                &[
                    mvhd(),
                    trak(
                        b"vide",
                        b"avc1",
                        &[v0, v1],
                        &[V[0].len() as u32, V[1].len() as u32],
                        wide,
                    ),
                    trak(
                        b"soun",
                        b"mp4a",
                        &[a0, a1],
                        &[A[0].len() as u32, A[1].len() as u32],
                        wide,
                    ),
                ]
                .concat(),
            )
        };
        let mdat = bx(b"mdat", &data);
        if moov_last {
            let base = ftyp.len() as u64 + 8;
            [ftyp, mdat, build(base)].concat()
        } else {
            let moov_len = build(0).len() as u64;
            let base = ftyp.len() as u64 + moov_len + 8;
            [ftyp, build(base), mdat].concat()
        }
    }

    fn muted_chunks(path: &std::path::Path) -> (Vec<Vec<u8>>, usize, Vec<u8>) {
        let bytes = std::fs::read(path).unwrap();
        let mut at = 0;
        let mut moov = None;
        while at < bytes.len() {
            let (kind, head, total) = header(&bytes, at).unwrap();
            if &kind == b"moov" {
                moov = Some(bytes[at + head..at + total].to_vec());
            }
            at += total;
        }
        let tree = parse(&moov.unwrap(), 1).unwrap();
        let traks: Vec<&Node> = tree.iter().filter(|n| n.kind() == b"trak").collect();
        let c = chunks(traks[0]).unwrap();
        let data = c
            .offsets
            .iter()
            .zip(&c.sizes)
            .map(|(o, s)| bytes[*o as usize..(*o + *s) as usize].to_vec())
            .collect();
        (data, traks.len(), bytes)
    }

    #[test]
    fn removes_the_sound_and_keeps_every_picture_byte() {
        for (moov_last, wide) in [(false, false), (true, false), (false, true)] {
            let dir = tempfile::tempdir().unwrap();
            let source = write(dir.path(), "clip.mp4", &movie(moov_last, wide));
            let original = std::fs::read(&source).unwrap();
            assert_eq!(
                super::super::media::mp4_info(&source).unwrap().codec,
                "mp4a"
            );
            let done = run(&request(
                "video-mute",
                vec![source.clone()],
                FileToolOptions::default(),
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            assert_eq!(out.file_name().unwrap(), "clip muted.mp4");
            let (chunks, tracks, bytes) = muted_chunks(out);
            assert_eq!(tracks, 1, "only the picture track remains");
            assert_eq!(
                chunks,
                vec![V[0].to_vec(), V[1].to_vec()],
                "moov_last={moov_last} wide={wide}"
            );
            for needle in A {
                assert!(
                    !bytes.windows(needle.len()).any(|w| w == needle),
                    "sound bytes remain"
                );
            }
            let info = super::super::media::mp4_info(out).unwrap();
            assert!(info.codec.is_empty() && info.video_codec == "avc1" && info.width == 320);
            assert!(bytes.len() < original.len());
            assert_eq!(std::fs::read(&source).unwrap(), original, "input untouched");
            // Running again never replaces the first result.
            let again = run(&request(
                "video-mute",
                vec![source],
                FileToolOptions::default(),
            ))
            .unwrap();
            assert_ne!(&again.outputs[0].path, out);
        }
    }

    #[test]
    fn refuses_movies_it_cannot_mute_honestly() {
        let dir = tempfile::tempdir().unwrap();
        // Already silent: nothing to remove, nothing written.
        let ftyp = bx(b"ftyp", b"isom\0\0\x02\0");
        let silent = [
            ftyp.clone(),
            bx(
                b"moov",
                &[mvhd(), trak(b"vide", b"avc1", &[200], &[4], false)].concat(),
            ),
            bx(b"mdat", b"data"),
        ]
        .concat();
        let silent = write(dir.path(), "silent.mp4", &silent);
        let error = run(&request(
            "video-mute",
            vec![silent],
            FileToolOptions::default(),
        ))
        .unwrap_err();
        assert!(error.to_string().contains("no sound"), "{error}");
        // Fragmented movies are refused, not mangled.
        let fragmented = write(
            dir.path(),
            "frag.mp4",
            &[ftyp.clone(), bx(b"moov", &mvhd()), bx(b"moof", b"")].concat(),
        );
        let error = run(&request(
            "video-mute",
            vec![fragmented],
            FileToolOptions::default(),
        ))
        .unwrap_err();
        assert!(error.to_string().contains("fragmented"), "{error}");
        // Not a movie at all.
        let text = write(dir.path(), "note.mp4", b"hello, not a movie");
        assert!(
            run(&request(
                "video-mute",
                vec![text],
                FileToolOptions::default()
            ))
            .is_err()
        );
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains("muted") || n.starts_with(".filewirl"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
