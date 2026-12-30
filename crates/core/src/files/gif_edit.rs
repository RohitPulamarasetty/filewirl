//! Resize, retime or reduce an animated GIF, in Rust on every platform.
//! Frames are composited, scaled and given their own palette one at a time, so
//! a long animation never sits in memory. The loop count is kept.
use super::{Context, FileToolCompleted, detect_format, display_name, stem};
use crate::Error;
use image::{AnimationDecoder, ImageDecoder, RgbaImage, codecs::gif::GifDecoder, imageops};
use std::{
    io::{BufReader, BufWriter, Write},
    path::Path,
};

/// The widest a new GIF can be asked to be.
const MAX_SIDE: u32 = 4096;
/// Canvas pixels times frames: about ten minutes of 1080p at 15 frames a
/// second. Memory doesn't grow with it; it only stops work that would run for
/// hours from a file made for that.
const MAX_WORK: u64 = 20_000_000_000;
/// Players slow down frames shorter than this many milliseconds.
const MIN_DELAY: f64 = 20.0;

fn invalid(input: &Path) -> Error {
    Error::InvalidInput(format!(
        "{} isn't a GIF Filewirl can read.",
        display_name(input)
    ))
}

type Frames<'a> = image::Frames<'a>;

fn frames(input: &Path) -> Result<(u32, u32, Frames<'static>), Error> {
    let file = BufReader::new(crate::open_regular(input)?);
    let decoder = GifDecoder::new(file).map_err(|_| invalid(input))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > crate::MAX_GIF_PIXELS {
        return Err(Error::OverLimit(format!(
            "This GIF is {width} × {height} pixels. Filewirl edits GIFs of up to {} million pixels.",
            crate::MAX_GIF_PIXELS / 1_000_000
        )));
    }
    Ok((width, height, decoder.into_frames()))
}

fn repeat(input: &Path) -> Result<gif::Repeat, Error> {
    let file = BufReader::new(crate::open_regular(input)?);
    let mut decoder = gif::DecodeOptions::new()
        .read_info(file)
        .map_err(|_| invalid(input))?;
    // The loop setting comes before the first picture.
    decoder.next_frame_info().map_err(|_| invalid(input))?;
    Ok(decoder.repeat())
}

struct Settings {
    width: Option<u32>,
    speed: f64,
    fps: Option<f64>,
    colors: u16,
}

/// One quantised picture covering `area` of the canvas.
fn picture(
    image: &RgbaImage,
    previous: Option<&RgbaImage>,
    colors: u16,
) -> Result<gif::Frame<'static>, Error> {
    let (width, height) = image.dimensions();
    // Only the part that changed since the previous picture is stored.
    let (mut left, mut top, mut right, mut bottom) = (0, 0, width, height);
    if let Some(previous) = previous {
        (left, top, right, bottom) = (width, height, 0, 0);
        for (x, y, pixel) in image.enumerate_pixels() {
            if previous.get_pixel(x, y) != pixel {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
        if right == 0 {
            (left, top, right, bottom) = (0, 0, 1, 1);
        }
    }
    let (w, h) = (right - left, bottom - top);
    let mut pixels = Vec::with_capacity((w * h) as usize * 4);
    for y in top..bottom {
        for x in left..right {
            let p = image.get_pixel(x, y).0;
            let same = previous.is_some_and(|q| q.get_pixel(x, y).0 == p);
            if p[3] < 128 || same {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                pixels.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
    }
    // One palette slot is reserved for transparency.
    let slots = usize::from(colors) - 1;
    let opaque: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] != 0)
        .flatten()
        .copied()
        .collect();
    let mut exact: Vec<[u8; 3]> = Vec::new();
    let mut few = true;
    for p in opaque.as_chunks::<4>().0 {
        let c = [p[0], p[1], p[2]];
        if !exact.contains(&c) {
            if exact.len() == slots {
                few = false;
                break;
            }
            exact.push(c);
        }
    }
    let quant = (!few).then(|| color_quant::NeuQuant::new(10, slots, &opaque));
    let mut palette: Vec<u8> = match &quant {
        Some(q) => q.color_map_rgb(),
        None => exact.iter().flatten().copied().collect(),
    };
    let clear = (palette.len() / 3) as u8;
    palette.extend_from_slice(&[0, 0, 0]);
    let indices: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| match &quant {
            _ if p[3] == 0 => clear,
            Some(q) => q.index_of(p) as u8,
            None => exact
                .iter()
                .position(|c| c[..] == p[..3])
                .map_or(clear, |i| i as u8),
        })
        .collect();
    Ok(gif::Frame {
        left: u16::try_from(left).map_err(|_| Error::TooLarge)?,
        top: u16::try_from(top).map_err(|_| Error::TooLarge)?,
        width: w as u16,
        height: h as u16,
        buffer: indices.into(),
        palette: Some(palette),
        transparent: Some(clear),
        dispose: gif::DisposalMethod::Keep,
        ..Default::default()
    })
}

fn edit(ctx: &Context, input: &Path, out: &Path, settings: &Settings) -> Result<(), Error> {
    // A first pass finds the size of the job and whether anything is see-through.
    let (width, height, source) = frames(input)?;
    let (mut count, mut transparent) = (0usize, false);
    for frame in source {
        ctx.cancel.check()?;
        let frame = frame.map_err(|_| invalid(input))?;
        count += 1;
        if u64::from(width) * u64::from(height) * count as u64 > MAX_WORK {
            return Err(Error::OverLimit(format!(
                "This GIF is too long to edit at {width} × {height} pixels. Cut it into shorter parts first."
            )));
        }
        transparent |= frame.buffer().pixels().any(|p| p[3] < 128);
    }
    if count == 0 {
        return Err(invalid(input));
    }
    let w = settings.width.map_or(width, |w| w.min(width));
    let h = ((u64::from(height) * u64::from(w) + u64::from(width) / 2) / u64::from(width)).max(1)
        as u32;
    let interval = settings
        .fps
        .map_or(MIN_DELAY, |f| (1000.0 / f).max(MIN_DELAY));

    let mut writer = BufWriter::new(std::fs::OpenOptions::new().write(true).open(out)?);
    let mut encoder = gif::Encoder::new(&mut writer, w as u16, h as u16, &[])
        .map_err(|_| Error::InvalidOutput)?;
    encoder
        .set_repeat(repeat(input)?)
        .map_err(|_| Error::InvalidOutput)?;
    // The picture waiting to be written, with the time it will be shown for.
    let mut held: Option<RgbaImage> = None;
    let mut shown: Option<RgbaImage> = None;
    let (mut clock, mut start, mut written) = (0.0f64, 0.0f64, 0u64);
    let mut flush =
        |image: &RgbaImage, shown: &mut Option<RgbaImage>, until: f64| -> Result<(), Error> {
            let previous = if transparent { None } else { shown.as_ref() };
            let mut frame = picture(image, previous, settings.colors)?;
            if transparent {
                frame.dispose = gif::DisposalMethod::Background;
            }
            // Rounding against the running total keeps the length exact.
            let end = (until / 10.0).round() as u64;
            frame.delay = end.saturating_sub(written).clamp(2, 65_535) as u16;
            written += u64::from(frame.delay);
            encoder
                .write_frame(&frame)
                .map_err(|_| Error::InvalidOutput)?;
            *shown = Some(image.clone());
            Ok(())
        };
    for (n, frame) in frames(input)?.2.enumerate() {
        ctx.cancel.check()?;
        ctx.step("encoding", n, count);
        let frame = frame.map_err(|_| invalid(input))?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let mut delay = f64::from(numerator) / f64::from(denominator.max(1));
        // A zero delay is shown for a tenth of a second by players.
        if delay < 11.0 {
            delay = 100.0;
        }
        let keep = held.is_none() || clock - start + 0.5 >= interval;
        if keep {
            if let Some(image) = held.take() {
                flush(&image, &mut shown, clock)?;
                start = clock;
            }
            let image = frame.into_buffer();
            held = Some(if (w, h) == (width, height) {
                image
            } else {
                imageops::resize(&image, w, h, imageops::FilterType::CatmullRom)
            });
        }
        clock += delay / settings.speed;
    }
    if let Some(image) = held {
        flush(&image, &mut shown, clock)?;
    }
    drop(encoder);
    writer.flush()?;
    Ok(())
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let o = ctx.options();
    let settings = Settings {
        width: o.size,
        speed: o.speed.unwrap_or(1.0),
        fps: o.fps,
        colors: o.colors.unwrap_or(256),
    };
    if !(0.25..=4.0).contains(&settings.speed) {
        return Err(Error::InvalidOptions(
            "Choose a speed from 0.25 to 4 times.".into(),
        ));
    }
    if settings
        .width
        .is_some_and(|w| !(16..=MAX_SIDE).contains(&w))
    {
        return Err(Error::InvalidOptions(
            "Choose a width from 16 to 4096 pixels.".into(),
        ));
    }
    if settings.fps.is_some_and(|f| !(1.0..=50.0).contains(&f)) {
        return Err(Error::InvalidOptions(
            "Choose 1 to 50 frames per second.".into(),
        ));
    }
    if !(16..=256).contains(&settings.colors) {
        return Err(Error::InvalidOptions("Choose 16 to 256 colours.".into()));
    }
    let total = ctx.inputs().len();
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        if detect_format(input)? != "gif" {
            return Err(invalid(input));
        }
        let staged = ctx.stage(input)?;
        edit(ctx, input, staged.path(), &settings)?;
        // The whole result must decode before it is published.
        for frame in frames(staged.path()).map_err(|_| Error::InvalidOutput)?.2 {
            ctx.cancel.check()?;
            frame.map_err(|_| Error::InvalidOutput)?;
        }
        if std::fs::metadata(staged.path())?.len() >= std::fs::metadata(input)?.len() {
            done.notices.push(format!(
                "{}: the new GIF isn't smaller. A smaller width, fewer colours or fewer frames helps most.",
                display_name(input)
            ));
        }
        let name = if total == 1 { o.name.clone() } else { None };
        let name = name.unwrap_or_else(|| format!("{} edited", stem(input)));
        ctx.publish_stage(done, staged, input, "gif", Some(&name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::files::{FileToolOptions, tests_support::*};
    use image::{AnimationDecoder, Frame, Rgba, RgbaImage, codecs::gif};
    use std::{
        io::BufReader,
        path::{Path, PathBuf},
    };

    /// A two-second animation: 20 frames of a moving block.
    fn animation(dir: &Path, name: &str, see_through: bool) -> PathBuf {
        let path = dir.join(name);
        let mut encoder = gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        encoder.set_repeat(gif::Repeat::Finite(3)).unwrap();
        for n in 0..20u32 {
            let image = RgbaImage::from_fn(120, 80, |x, y| {
                if x / 6 == n && y < 40 {
                    Rgba([220, 30, 40, 255])
                } else if see_through && y >= 40 {
                    Rgba([0, 0, 0, 0])
                } else {
                    Rgba([(x * 2) as u8, (y * 3) as u8, 90, 255])
                }
            });
            let delay = image::Delay::from_numer_denom_ms(100, 1);
            encoder
                .encode_frame(Frame::from_parts(image, 0, 0, delay))
                .unwrap();
        }
        drop(encoder);
        path
    }
    fn read(path: &Path) -> (Vec<Frame>, u32) {
        let decoder =
            gif::GifDecoder::new(BufReader::new(std::fs::File::open(path).unwrap())).unwrap();
        let frames = decoder.into_frames().collect_frames().unwrap();
        let milliseconds = frames
            .iter()
            .map(|f| {
                let (a, b) = f.delay().numer_denom_ms();
                a / b
            })
            .sum();
        (frames, milliseconds)
    }

    #[test]
    fn resizes_retimes_and_reduces_while_keeping_the_loop() {
        let dir = tempfile::tempdir().unwrap();
        for see_through in [false, true] {
            let src = animation(dir.path(), &format!("move {see_through}.gif"), see_through);
            let before = std::fs::read(&src).unwrap();
            let done = run(&request(
                "video-gif-edit",
                vec![src.clone()],
                FileToolOptions {
                    size: Some(60),
                    speed: Some(2.0),
                    colors: Some(32),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            let (frames, ms) = read(out);
            assert_eq!(frames[0].buffer().dimensions(), (60, 40));
            assert_eq!((frames.len(), ms), (20, 1000), "{see_through}");
            // The block has moved and the see-through half stays see-through.
            let last = frames[19].buffer();
            assert!(
                last.get_pixel(58, 10)[0] > 150,
                "{:?}",
                last.get_pixel(58, 10)
            );
            assert_eq!(last.get_pixel(10, 30)[3] == 0, see_through);
            let raw = std::fs::read(out).unwrap();
            let mut info = ::gif::DecodeOptions::new().read_info(&raw[..]).unwrap();
            info.next_frame_info().unwrap();
            assert_eq!(info.repeat(), ::gif::Repeat::Finite(3));
            assert_eq!(std::fs::read(&src).unwrap(), before);
        }

        let src = animation(dir.path(), "slow.gif", false);
        let done = run(&request(
            "video-gif-edit",
            vec![src],
            FileToolOptions {
                fps: Some(5.0),
                ..Default::default()
            },
        ))
        .unwrap();
        let (frames, ms) = read(&done.outputs[0].path);
        assert_eq!((frames.len(), ms), (10, 2000));
    }
}
