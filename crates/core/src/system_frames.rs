//! What the two system video readers (`mf.rs` on Windows, `avf.rs` on macOS)
//! share: how decoded pictures are laid out, and how they are written at a
//! constant frame rate for the media engine to read.
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
use std::io::Write;

/// The part of a video a job needs, in seconds. Decoding only that keeps a
/// still or a short clip from a long recording quick, and its copy small.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Span {
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// Only the picture at the start is wanted.
    pub single: bool,
}

impl Span {
    /// Where to begin; zero is the beginning of the file.
    pub(crate) fn from(&self) -> f64 {
        self.start.unwrap_or(0.0).max(0.0)
    }

    pub(crate) fn whole(&self) -> bool {
        self.start.is_none() && self.end.is_none() && !self.single
    }
}

/// The reason a video stopped being read.
pub(crate) enum Stop {
    /// The reader asked to stop (cancelled, or its consumer went away).
    Stopped,
    Failed(String),
}

/// How decoded pictures are laid out. Apple's decoders, and Windows' H.264 one,
/// give packed rows on request; Windows' HEVC decoder only hands out the two
/// planar layouts, 8-bit (NV12) or, for HDR phone video, 10-bit (P010).
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum Layout {
    Yuy2,
    Nv12,
    P010,
}

impl Layout {
    /// The media engine's name for the same layout.
    pub(crate) fn pixel_format(self) -> &'static str {
        match self {
            Self::Yuy2 => "yuyv422",
            Self::Nv12 => "nv12",
            Self::P010 => "p010le",
        }
    }

    /// Bytes in one row of the first (or only) plane.
    pub(crate) fn row(self, width: u32) -> usize {
        match self {
            // Two pixels share their colour, so a row holds whole pairs.
            Self::Yuy2 => width.div_ceil(2) as usize * 4,
            Self::Nv12 => width as usize,
            Self::P010 => width as usize * 2,
        }
    }

    /// Bytes in a row of the colour plane, and how many rows it has.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn colour(self, width: u32, height: u32) -> (usize, usize) {
        let pairs = width.div_ceil(2) as usize * 2;
        match self {
            Self::Yuy2 => (0, 0),
            Self::Nv12 => (pairs, height.div_ceil(2) as usize),
            Self::P010 => (pairs * 2, height.div_ceil(2) as usize),
        }
    }
}

/// Writes pictures at a constant frame rate: a picture missing from the
/// timeline repeats the one before, and one that arrives early is dropped.
pub(crate) struct Timeline {
    fps: f64,
    previous: Vec<u8>,
    written: u64,
    start: Option<f64>,
}

impl Timeline {
    pub(crate) fn new(rate: (u32, u32)) -> Self {
        Self {
            fps: f64::from(rate.0) / f64::from(rate.1),
            previous: Vec::new(),
            written: 0,
            start: None,
        }
    }

    /// Places the picture shown `seconds` into the file. Its buffer is swapped
    /// for the last one, so the caller can fill it again.
    pub(crate) fn place(
        &mut self,
        seconds: f64,
        frame: &mut Vec<u8>,
        sink: &mut dyn Write,
    ) -> Result<(), Stop> {
        let first = self.start.is_none();
        let origin = *self.start.get_or_insert(seconds);
        let slot = ((seconds - origin).max(0.0) * self.fps).round() as u64;
        if !first && slot < self.written {
            return Ok(());
        }
        while !first && self.written < slot {
            sink.write_all(&self.previous).map_err(|_| Stop::Stopped)?;
            self.written += 1;
        }
        sink.write_all(frame).map_err(|_| Stop::Stopped)?;
        self.written += 1;
        std::mem::swap(&mut self.previous, frame);
        Ok(())
    }

    /// How many pictures were written.
    pub(crate) fn written(&self) -> u64 {
        self.written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_repeat_a_picture_and_crowded_ones_are_dropped() {
        let mut line = Timeline::new((10, 1));
        let mut out = Vec::new();
        // 0.02 s after the first is too early; 0.4 s leaves two gaps.
        for (seconds, picture) in [(5.0, b'a'), (5.02, b'x'), (5.1, b'b'), (5.4, b'c')] {
            let mut frame = vec![picture];
            assert!(line.place(seconds, &mut frame, &mut out).is_ok());
        }
        assert_eq!(out, b"abbbc");
        assert_eq!(line.written(), 5);
    }

    #[test]
    fn layouts_match_the_bytes_the_engine_reads() {
        assert_eq!(Layout::Yuy2.row(3), 8);
        assert_eq!(Layout::Nv12.row(1920), 1920);
        assert_eq!(Layout::Nv12.colour(1920, 1080), (1920, 540));
        assert_eq!(Layout::P010.colour(5, 3), (12, 2));
        assert_eq!(Layout::P010.pixel_format(), "p010le");
    }
}
