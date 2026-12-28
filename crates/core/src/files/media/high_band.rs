//! Finds HE-AAC, whose upper half of the sound the built-in decoder ignores.
//!
//! HE-AAC is plain AAC at half the sample rate plus a small "SBR" note in every
//! frame from which the high tones, and in version 2 the second channel, are
//! made. Files may leave that out of their headers, `.aac` files always do, so
//! only the frames tell. The note is a fill element next to the end of the
//! frame; reading backwards from the end finds it without decoding the frame.
use symphonia::core::{
    codecs::CodecParameters,
    formats::{FormatOptions, TrackType, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

const FILL: u32 = 0b110;
const END: u32 = 0b111;
/// Frames looked at. In HE-AAC all of them carry the note.
const FRAMES: usize = 48;

/// `count` bits from bit `at`, or None past the end.
fn bits(data: &[u8], at: usize, count: usize) -> Option<u32> {
    (at + count <= data.len() * 8).then(|| {
        (at..at + count).fold(0, |v, i| v << 1 | u32::from(data[i / 8] >> (7 - i % 8) & 1))
    })
}

/// The first bit after the fill element at `at`, and where its content starts.
fn fill(data: &[u8], at: usize) -> Option<(usize, usize)> {
    if bits(data, at, 3)? != FILL {
        return None;
    }
    let (mut length, mut start) = (bits(data, at + 3, 4)? as usize, at + 7);
    if length == 15 {
        length = bits(data, start, 8)? as usize + 14;
        start += 8;
    }
    Some((start + length * 8, start))
}

/// Whether one AAC frame ends with SBR data: a fill element of that type,
/// perhaps more fill, then the end mark and nothing but padding.
fn carries_sbr(frame: &[u8]) -> bool {
    let total = frame.len() * 8;
    (0..total).any(|at| {
        let Some((mut next, start)) = fill(frame, at) else {
            return false;
        };
        if next == start || !matches!(bits(frame, start, 4), Some(0b1101 | 0b1110)) {
            return false;
        }
        while let Some((after, _)) = fill(frame, next) {
            next = after;
        }
        bits(frame, next, 3) == Some(END)
            && total - next - 3 < 8
            && bits(frame, next + 3, total - next - 3) == Some(0)
    })
}

/// Whether the file's first AAC track is HE-AAC.
pub(super) fn present(path: &std::path::Path) -> bool {
    let Ok(file) = crate::open_regular(path) else {
        return false;
    };
    let mut hint = Hint::new();
    hint.with_extension(&crate::files::extension(path));
    let Ok(mut format) = symphonia::default::get_probe().probe(
        &hint,
        MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default()),
        FormatOptions::default(),
        MetadataOptions::default(),
    ) else {
        return false;
    };
    let track = format
        .default_track(TrackType::Audio)
        .or_else(|| format.first_track(TrackType::Audio));
    let Some((id, Some(CodecParameters::Audio(_)))) = track.map(|t| (t.id, t.codec_params.clone()))
    else {
        return false;
    };
    let (mut seen, mut found) = (0, 0);
    while seen < FRAMES {
        let Ok(Some(packet)) = format.next_packet() else {
            break;
        };
        if packet.track_id == id && !packet.data.is_empty() {
            seen += 1;
            found += usize::from(carries_sbr(&packet.data));
        }
    }
    // By chance a plain frame looks like one now and then.
    found * 2 > seen
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the numbers as bits, padded to whole bytes.
    fn frame(parts: &[(u32, usize)]) -> Vec<u8> {
        let all: Vec<u8> = parts
            .iter()
            .flat_map(|&(v, n)| (0..n).rev().map(move |i| (v >> i & 1) as u8))
            .collect();
        all.chunks(8)
            .map(|c| c.iter().enumerate().fold(0, |b, (i, v)| b | v << (7 - i)))
            .collect()
    }

    #[test]
    fn only_a_fill_element_with_sbr_before_the_end_counts() {
        let sound = [(0x15A5, 13), (0x0F0F, 16)];
        let sbr = [(FILL, 3), (4, 4), (0b1101, 4), (0x0123_4567, 28)];
        let more = [(FILL, 3), (1, 4), (0, 8)];
        let end = [(END, 3)];
        let join = |parts: &[&[(u32, usize)]]| frame(&parts.concat());
        assert!(carries_sbr(&join(&[&sound, &sbr, &end])));
        assert!(carries_sbr(&join(&[&sound, &sbr, &more, &end])));
        assert!(!carries_sbr(&join(&[&sound, &more, &end])));
        assert!(!carries_sbr(&join(&[&sound, &end])));
        assert!(!carries_sbr(&join(&[&sound, &sbr])));
        assert!(!carries_sbr(&[]));
        // The long form, for more than 14 bytes.
        let long = [
            &[(FILL, 3), (15, 4), (2, 8), (0b1110, 4)][..],
            &[(0xAAAA, 31); 4],
        ]
        .concat();
        assert!(carries_sbr(&join(&[&sound, &long, &end])));
    }
}
