use crate::{Cancellation, Error, GifTransparency, MAX_DIMENSION, MAX_GIF_PIXELS};
use image::{DynamicImage, GenericImageView};

fn invalid() -> Error {
    Error::InvalidInput(
        "The GIF is malformed or uses an unsupported graphic control/layout.".into(),
    )
}
fn u16_at(bytes: &[u8], offset: usize) -> Result<u32, Error> {
    Ok(u32::from(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or_else(invalid)?
            .try_into()
            .unwrap(),
    )))
}
fn take<'a>(bytes: &'a [u8], at: &mut usize, size: usize) -> Result<&'a [u8], Error> {
    let end = at
        .checked_add(size)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(invalid)?;
    let data = &bytes[*at..end];
    *at = end;
    Ok(data)
}
fn blocks(bytes: &[u8], at: &mut usize) -> Result<(), Error> {
    loop {
        let size = usize::from(take(bytes, at, 1)?[0]);
        if size == 0 {
            return Ok(());
        }
        take(bytes, at, size)?;
    }
}

/// Frames an index can number. Frames are read one at a time, so their count
/// costs time and not memory.
const MAX_FRAMES: usize = u16::MAX as usize;

/// Whether the GIF moves.
pub(crate) fn check(bytes: &[u8]) -> Result<bool, Error> {
    scan(bytes).map(|info| info.frames.len() > 1)
}
/// Reads all framing before a decoder can allocate from logical dimensions.
/// Settings no viewer honours (pixel shape, reserved bits, text drawn over the
/// picture, a colour profile) are passed over, as viewers do.
pub(crate) fn scan(bytes: &[u8]) -> Result<crate::AnimationInfo, Error> {
    if bytes.len() < 13 || !matches!(&bytes[..6], b"GIF87a" | b"GIF89a") {
        return Err(invalid());
    }
    let width = u16_at(bytes, 6)?;
    let height = u16_at(bytes, 8)?;
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_GIF_PIXELS
    {
        return Err(Error::OverLimit(format!(
            "This GIF is {width} × {height} pixels. Filewirl works with GIFs of up to {} million pixels.",
            MAX_GIF_PIXELS / 1_000_000
        )));
    }
    let mut at = 13;
    let global = if bytes[10] & 0x80 != 0 {
        1usize << ((bytes[10] & 7) + 1)
    } else {
        0
    };
    take(bytes, &mut at, global * 3)?;
    let mut frames = Vec::new();
    let mut duration_ms = 0u64;
    let mut loop_count = None;
    let mut delay_ms = 0;
    let mut disposal = 0;
    let mut transparency = None;
    loop {
        // A file that ends right after a whole frame only lacks its end marker.
        let marker = if at == bytes.len() && !frames.is_empty() {
            0x3b
        } else {
            take(bytes, &mut at, 1)?[0]
        };
        match marker {
            // Anything after the end marker is padding no viewer reads.
            0x3b => {
                return if !frames.is_empty() {
                    Ok(crate::AnimationInfo {
                        width,
                        height,
                        bytes: bytes.len() as u64,
                        loop_count,
                        duration_ms,
                        frames,
                    })
                } else {
                    Err(invalid())
                };
            }
            0x2c => {
                let descriptor = take(bytes, &mut at, 9)?;
                let left = u16_at(descriptor, 0)?;
                let top = u16_at(descriptor, 2)?;
                let frame_width = u16_at(descriptor, 4)?;
                let frame_height = u16_at(descriptor, 6)?;
                if frame_width == 0 || frame_height == 0 {
                    return Err(invalid());
                }
                let colours = if descriptor[8] & 0x80 != 0 {
                    let count = 1usize << ((descriptor[8] & 7) + 1);
                    take(bytes, &mut at, count * 3)?;
                    count
                } else {
                    global
                };
                if colours == 0 || !(2..=8).contains(&take(bytes, &mut at, 1)?[0]) {
                    return Err(invalid());
                }
                blocks(bytes, &mut at)?;
                if frames.len() >= MAX_FRAMES {
                    return Err(Error::OverLimit(format!(
                        "This GIF has more than {MAX_FRAMES} frames, the most Filewirl can number."
                    )));
                }
                frames.push(crate::AnimationFrameInfo {
                    index: frames.len() as u16,
                    left,
                    top,
                    width: frame_width,
                    height: frame_height,
                    delay_ms,
                    disposal,
                    transparent: transparency.is_some(),
                    interlaced: descriptor[8] & 0x40 != 0,
                });
                duration_ms += u64::from(delay_ms);
                delay_ms = 0;
                disposal = 0;
                transparency = None;
            }
            0x21 => match take(bytes, &mut at, 1)?[0] {
                0xf9 => {
                    let control = take(bytes, &mut at, 6)?;
                    if control[0] != 4 || control[5] != 0 {
                        return Err(invalid());
                    }
                    delay_ms = u16_at(control, 2)? * 10;
                    // Values above 3 were never given a meaning.
                    disposal = Some((control[1] >> 2) & 7).filter(|v| *v <= 3).unwrap_or(0);
                    transparency = if control[1] & 1 != 0 {
                        Some(control[4])
                    } else {
                        None
                    };
                }
                0xff => {
                    if take(bytes, &mut at, 1)?[0] != 11 {
                        return Err(invalid());
                    }
                    let identifier = take(bytes, &mut at, 11)?;
                    if matches!(identifier, b"NETSCAPE2.0" | b"ANIMEXTS1.0")
                        && loop_count.is_none()
                        && bytes.get(at..at + 2) == Some(&[3, 1])
                    {
                        loop_count = Some(u16_at(bytes, at + 2)? as u16);
                    }
                    blocks(bytes, &mut at)?;
                }
                _ => blocks(bytes, &mut at)?,
            },
            _ => return Err(invalid()),
        }
    }
}

/// Decodes the next frame onto the canvas. Indices are read into one bounded
/// buffer before interlaced rows are placed: small row-sized LZW buffers in gif
/// 0.14.2 can incorrectly report truncation. Parts outside the canvas are cut
/// off, as browsers do.
pub(crate) fn draw_next(
    reader: &mut ::gif::Decoder<std::io::Cursor<&[u8]>>,
    canvas: &mut image::RgbaImage,
    cancel: &Cancellation,
) -> Result<Placed, Error> {
    let broken = |error: &dyn std::fmt::Display| {
        Error::InvalidInput(format!("The GIF could not be decoded: {error}"))
    };
    let frame = reader
        .next_frame_info()
        .map_err(|e| broken(&e))?
        .ok_or_else(|| broken(&"Missing GIF frame."))?;
    let placed = Placed {
        left: u32::from(frame.left),
        top: u32::from(frame.top),
        width: u32::from(frame.width),
        height: u32::from(frame.height),
        disposal: frame.dispose,
    };
    let (transparent, interlaced) = (frame.transparent, frame.interlaced);
    let palette = reader.palette().map_err(|e| broken(&e))?.to_vec();
    let width = placed.width as usize;
    let pixels = width as u64 * u64::from(placed.height);
    if pixels > MAX_GIF_PIXELS {
        return Err(Error::TooLarge);
    }
    let mut indices = vec![0; pixels as usize];
    if !reader.fill_buffer(&mut indices).map_err(|e| broken(&e))? {
        return Err(broken(&"Truncated GIF frame."));
    }
    let passes: &[(u32, usize)] = if interlaced {
        &[(0, 8), (4, 8), (2, 4), (1, 2)]
    } else {
        &[(0, 1)]
    };
    let rows = passes
        .iter()
        .flat_map(|&(start, step)| (start..placed.height).step_by(step));
    let shown = canvas.width().saturating_sub(placed.left).min(placed.width);
    for (row, y) in indices.chunks_exact(width).zip(rows) {
        cancel.check()?;
        let y = placed.top + y;
        if y >= canvas.height() {
            continue;
        }
        for (x, &index) in (0..shown).zip(row) {
            if Some(index) == transparent {
                continue;
            }
            let at = usize::from(index) * 3;
            // Browsers show an index past the palette as black.
            let rgb = palette.get(at..at + 3).unwrap_or(&[0; 3]);
            canvas.put_pixel(
                placed.left + x,
                y,
                image::Rgba([rgb[0], rgb[1], rgb[2], 255]),
            );
        }
    }
    Ok(placed)
}
/// Where a frame was drawn, and what happens to it before the next one.
pub(crate) struct Placed {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub disposal: ::gif::DisposalMethod,
}

/// The first frame on its canvas.
pub(crate) fn decoder(bytes: &[u8]) -> Result<Box<dyn image::ImageDecoder + '_>, Error> {
    check(bytes)?;
    let mut reader = ::gif::DecodeOptions::new()
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let (width, height) = (u32::from(reader.width()), u32::from(reader.height()));
    Ok(Box::new(crate::modern::LazyDecoder::with_alpha(
        width,
        height,
        move || {
            let mut canvas = image::RgbaImage::new(width, height);
            draw_next(&mut reader, &mut canvas, &Cancellation::default())?;
            Ok(DynamicImage::ImageRgba8(canvas))
        },
    )))
}

pub(crate) fn prepare(
    image: DynamicImage,
    mode: Option<GifTransparency>,
    background: [u8; 3],
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels > MAX_GIF_PIXELS {
        return Err(Error::OverLimit(format!(
            "A GIF of {} million pixels is more than Filewirl can make. Resize it to {} million or fewer, or save it as PNG.",
            pixels / 1_000_000,
            MAX_GIF_PIXELS / 1_000_000
        )));
    }
    match mode.unwrap_or(GifTransparency::Preserve {}) {
        GifTransparency::Matte {} => crate::codec::flatten(image, background, None, cancel),
        GifTransparency::Threshold { cutoff } => {
            let mut image = image.into_rgba8();
            for row in image.rows_mut() {
                cancel.check()?;
                for pixel in row {
                    if pixel[3] < cutoff {
                        pixel.0 = [0, 0, 0, 0];
                    } else {
                        pixel[3] = 255;
                    }
                }
            }
            Ok(DynamicImage::ImageRgba8(image))
        }
        GifTransparency::Preserve {} => {
            for y in 0..image.height() {
                cancel.check()?;
                for x in 0..image.width() {
                    if !matches!(image.get_pixel(x, y)[3], 0 | 255) {
                        return Err(Error::InvalidOptions("GIF supports only binary transparency. Choose a transparency threshold or a matte background.".into()));
                    }
                }
            }
            Ok(image)
        }
    }
}

pub(crate) fn encode(image: &DynamicImage, cancel: &Cancellation) -> Result<Vec<u8>, Error> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels > MAX_GIF_PIXELS {
        return Err(Error::OverLimit(format!(
            "A GIF of {} million pixels is more than Filewirl can make. Resize it to {} million or fewer, or save it as PNG.",
            pixels / 1_000_000,
            MAX_GIF_PIXELS / 1_000_000
        )));
    }
    cancel.check()?;
    let mut rgba = image.to_rgba8();
    // Quantization can reduce colours; speed 10 is the upstream documented
    // quality/performance compromise. Alpha has already been explicitly prepared.
    let mut frame = ::gif::Frame::from_rgba_speed(
        image.width() as u16,
        image.height() as u16,
        rgba.as_mut(),
        10,
    );
    if let Some(transparent) = frame.transparent {
        let mismatched = rgba
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(frame.buffer.iter())
            .any(|(pixel, index)| (pixel[3] == 0) != (*index == transparent));
        if mismatched {
            // NeuQuant may map an opaque colour to its transparent cluster.
            // Reserve that index for alpha only and remap its opaque pixels to
            // the nearest remaining palette colour; colour quantization is lossy.
            let palette = frame.palette.as_ref().ok_or(Error::InvalidOutput)?;
            let colours = palette.as_chunks::<3>().0;
            let selected = colours
                .get(usize::from(transparent))
                .ok_or(Error::InvalidOutput)?;
            let replacement = colours
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != usize::from(transparent))
                .min_by_key(|(_, colour)| {
                    colour
                        .iter()
                        .zip(selected)
                        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).pow(2))
                        .sum::<i32>()
                })
                .map(|(index, _)| index as u8)
                .ok_or(Error::InvalidOutput)?;
            for (pixel, index) in rgba
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(frame.buffer.to_mut())
            {
                if pixel[3] == 0 {
                    *index = transparent;
                } else if *index == transparent {
                    *index = replacement;
                }
            }
        }
    }
    cancel.check()?;
    let mut bytes = crate::codec::BoundedBytes::default();
    let mut encoder =
        ::gif::Encoder::new(&mut bytes, image.width() as u16, image.height() as u16, &[])
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
    encoder
        .write_frame(&frame)
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    encoder
        .into_inner()
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    cancel.check()?;
    Ok(bytes.into_inner())
}
