//! Encoder delay and padding of AAC in MP4-family files.
//!
//! An AAC encoder starts with priming samples and ends with padding, so the
//! decoder's raw output is longer than the recording (afconvert adds 2112
//! frames in front, FFmpeg 1024). Players trim them using the file's own
//! record: an `iTunSMPB` tag (Apple) or an edit list (`elst`). symphonia 0.6
//! does not apply either, so this reads them and `Decoder` trims the output.
use super::boxes;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

/// Frames to drop at the start, and the number of playable frames after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gapless {
    pub delay: u64,
    pub frames: u64,
}

const MOOV_LIMIT: u64 = 64 * 1024 * 1024;

/// The trim recorded for track `track_id`, or `None` when the file is not an
/// MP4-family file or records nothing usable.
pub(super) fn read(path: &Path, track_id: u32) -> Option<Gapless> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut pos = 0u64;
    while pos + 8 <= len {
        file.seek(SeekFrom::Start(pos)).ok()?;
        let mut h = [0u8; 16];
        file.read_exact(&mut h[..8]).ok()?;
        let mut size = u64::from(u32::from_be_bytes(h[..4].try_into().ok()?));
        let mut header = 8;
        if size == 1 {
            file.read_exact(&mut h[8..16]).ok()?;
            size = u64::from_be_bytes(h[8..16].try_into().ok()?);
            header = 16;
        } else if size == 0 {
            size = len - pos;
        }
        if size < header || pos + size > len {
            return None;
        }
        if &h[4..8] == b"moov" {
            if size - header > MOOV_LIMIT {
                return None;
            }
            let mut body = vec![0u8; (size - header) as usize];
            file.read_exact(&mut body).ok()?;
            return from_moov(&body, track_id);
        }
        pos += size;
    }
    None
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// Timescale of an `mvhd` or `mdhd` box.
fn timescale(body: &[u8]) -> Option<u64> {
    let at = if *body.first()? == 1 { 20 } else { 12 };
    be32(body, at).map(u64::from).filter(|t| *t > 0)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Delay and length from the `iTunSMPB` text: hexadecimal fields, the first
/// always zero, then the priming, the padding and the length in frames.
fn smpb(moov: &[u8]) -> Option<Gapless> {
    let rest = &moov[find(moov, b"iTunSMPB")? + 8..];
    // The text follows the `data` box's type and locale (eight bytes).
    let start = find(rest, b"data")? + 4 + 8;
    let text = String::from_utf8_lossy(rest.get(start..(start + 120).min(rest.len()))?);
    let words: Vec<u64> = text
        .split_whitespace()
        .take(4)
        .map(|w| u64::from_str_radix(w, 16).ok())
        .collect::<Option<_>>()?;
    let [_, delay, _padding, length] = words[..] else {
        return None;
    };
    (length > 0).then_some(Gapless {
        delay,
        frames: length,
    })
}

fn from_moov(moov: &[u8], track_id: u32) -> Option<Gapless> {
    let movie_scale = boxes(moov)
        .iter()
        .find(|(k, _)| k == b"mvhd")
        .and_then(|(_, b)| timescale(b));
    for (kind, trak) in boxes(moov) {
        if &kind != b"trak" {
            continue;
        }
        let parts = boxes(trak);
        let id = parts
            .iter()
            .find(|(k, _)| k == b"tkhd")
            .and_then(|(_, b)| be32(b, if *b.first()? == 1 { 20 } else { 12 }));
        if id != Some(track_id) {
            continue;
        }
        let media = boxes(parts.iter().find(|(k, _)| k == b"mdia")?.1);
        let media_scale = media
            .iter()
            .find(|(k, _)| k == b"mdhd")
            .and_then(|(_, b)| timescale(b))?;
        // Apple's own record is the most exact.
        if let Some(found) = smpb(moov) {
            return Some(found);
        }
        let edits = boxes(parts.iter().find(|(k, _)| k == b"edts")?.1);
        let list = edits.iter().find(|(k, _)| k == b"elst")?.1;
        let version = *list.first()?;
        let count = be32(list, 4)? as usize;
        // One edit that starts inside the media: the encoder delay.
        if count != 1 {
            return None;
        }
        let (segment, start) = if version == 1 {
            (
                be64(list, 8)?,
                i64::from_be_bytes(list.get(16..24)?.try_into().ok()?),
            )
        } else {
            (
                u64::from(be32(list, 8)?),
                i64::from(i32::from_be_bytes(list.get(12..16)?.try_into().ok()?)),
            )
        };
        if start < 0 || segment == 0 {
            return None;
        }
        let frames = segment.checked_mul(media_scale)? / movie_scale?;
        return (frames > 0).then_some(Gapless {
            delay: start as u64,
            frames,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        out.extend(kind);
        out.extend(body);
        out
    }

    fn header(version_scale_at: usize, scale: u32) -> Vec<u8> {
        let mut body = vec![0u8; 24.max(version_scale_at + 4)];
        body[version_scale_at..version_scale_at + 4].copy_from_slice(&scale.to_be_bytes());
        body
    }

    fn moov(
        track: u32,
        movie_scale: u32,
        media_scale: u32,
        edits: Option<(u32, i32)>,
        tag: Option<&str>,
    ) -> Vec<u8> {
        let mut tkhd = vec![0u8; 24];
        tkhd[12..16].copy_from_slice(&track.to_be_bytes());
        let mut trak = make(b"tkhd", &tkhd);
        if let Some((segment, start)) = edits {
            let mut elst = vec![0u8; 4];
            elst.extend(1u32.to_be_bytes());
            elst.extend(segment.to_be_bytes());
            elst.extend(start.to_be_bytes());
            elst.extend([0, 1, 0, 0]);
            trak.extend(make(b"edts", &make(b"elst", &elst)));
        }
        trak.extend(make(b"mdia", &make(b"mdhd", &header(12, media_scale))));
        let mut out = make(b"mvhd", &header(12, movie_scale));
        out.extend(make(b"trak", &trak));
        if let Some(text) = tag {
            let mut data = vec![0, 0, 0, 1, 0, 0, 0, 0];
            data.extend(text.as_bytes());
            let mut item = make(b"mean", b"\0\0\0\0com.apple.iTunes");
            item.extend(make(b"name", b"\0\0\0\0iTunSMPB"));
            item.extend(make(b"data", &data));
            out.extend(make(b"udta", &make(b"----", &item)));
        }
        out
    }

    #[test]
    fn edit_list_gives_the_delay_and_length() {
        let found = from_moov(&moov(1, 1000, 44_100, Some((5000, 1024)), None), 1);
        // 5 seconds in a 1000 Hz movie is 220,500 frames at 44.1 kHz.
        assert_eq!(
            found,
            Some(Gapless {
                delay: 1024,
                frames: 220_500
            })
        );
    }

    #[test]
    fn itunes_tag_wins_over_the_edit_list() {
        let tag = " 00000000 00000840 000002C0 0000000000035D54 00000000 00000000";
        let found = from_moov(&moov(1, 1000, 44_100, Some((5000, 1024)), Some(tag)), 1);
        assert_eq!(
            found,
            Some(Gapless {
                delay: 0x840,
                frames: 0x35D54
            })
        );
    }

    #[test]
    fn other_tracks_and_empty_edits_are_left_alone() {
        assert_eq!(
            from_moov(&moov(1, 1000, 44_100, Some((5000, 1024)), None), 2),
            None
        );
        assert_eq!(
            from_moov(&moov(1, 1000, 44_100, Some((5000, -1)), None), 1),
            None
        );
        assert_eq!(from_moov(&moov(1, 1000, 44_100, None, None), 1), None);
    }
}
