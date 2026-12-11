use crate::{
    Cancellation, Error, GifTransparency, MAX_DECODE_BYTES, MAX_DIMENSION, MAX_GIF_PIXELS,
};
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

// Validate all framing before a decoder can allocate from logical dimensions.
// Static operations deliberately reject animation, text graphics and ICC data.
pub(crate) fn check(bytes: &[u8]) -> Result<(), Error> {
    scan(bytes, false).map(|_| ())
}
pub(crate) fn scan(bytes: &[u8], animated: bool) -> Result<crate::AnimationInfo, Error> {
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
        return Err(Error::TooLarge);
    }
    if !matches!(bytes[12], 0 | 49) {
        return Err(invalid());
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
        let marker = take(bytes, &mut at, 1)?[0];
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
                if !animated && !frames.is_empty() {
                    return Err(Error::Animation);
                }
                let descriptor = take(bytes, &mut at, 9)?;
                let left = u16_at(descriptor, 0)?;
                let top = u16_at(descriptor, 2)?;
                let frame_width = u16_at(descriptor, 4)?;
                let frame_height = u16_at(descriptor, 6)?;
                if frame_width == 0
                    || frame_height == 0
                    || left + frame_width > width
                    || top + frame_height > height
                    || descriptor[8] & 0x18 != 0
                    || (!animated
                        && (left != 0
                            || top != 0
                            || frame_width != width
                            || frame_height != height))
                {
                    return Err(invalid());
                }
                let colours = if descriptor[8] & 0x80 != 0 {
                    let count = 1usize << ((descriptor[8] & 7) + 1);
                    take(bytes, &mut at, count * 3)?;
                    count
                } else {
                    global
                };
                if colours == 0
                    || transparency.is_some_and(|index: u8| usize::from(index) >= colours)
                {
                    return Err(invalid());
                }
                if !(2..=8).contains(&take(bytes, &mut at, 1)?[0]) {
                    return Err(invalid());
                }
                blocks(bytes, &mut at)?;
                if frames.len() >= 200
                    || u64::from(width) * u64::from(height) * (frames.len() as u64 + 1)
                        > 100_000_000
                {
                    return Err(Error::TooLarge);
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
                    if control[0] != 4
                        || control[5] != 0
                        || control[1] & 0xe2 != 0
                        || ((control[1] >> 2) & 7) > 3
                    {
                        return Err(invalid());
                    }
                    delay_ms = u16_at(control, 2)? * 10;
                    disposal = (control[1] >> 2) & 7;
                    transparency = if control[1] & 1 != 0 {
                        Some(control[4])
                    } else {
                        None
                    };
                }
                0xfe => blocks(bytes, &mut at)?,
                0xff => {
                    if take(bytes, &mut at, 1)?[0] != 11 {
                        return Err(invalid());
                    }
                    let identifier = take(bytes, &mut at, 11)?;
                    if identifier == b"ICCRGBG1012" {
                        return Err(Error::Colour);
                    }
                    if animated && matches!(identifier, b"NETSCAPE2.0" | b"ANIMEXTS1.0") {
                        let data = take(bytes, &mut at, 5)?;
                        if data[0] != 3 || data[1] != 1 || data[4] != 0 || loop_count.is_some() {
                            return Err(invalid());
                        }
                        loop_count = Some(u16::from_le_bytes([data[2], data[3]]));
                    } else {
                        blocks(bytes, &mut at)?;
                    }
                }
                // Plain text is a visual graphic, not removable metadata.
                _ => return Err(invalid()),
            },
            _ => return Err(invalid()),
        }
    }
}

// Decode indices as one bounded buffer before placing interlaced rows. Small
// row-sized LZW buffers in gif 0.14.2 can incorrectly report truncation.
struct StaticDecoder<'a> {
    reader: ::gif::Decoder<std::io::Cursor<&'a [u8]>>,
    width: u32,
    height: u32,
}
fn image_error(error: impl std::fmt::Display) -> image::ImageError {
    image::ImageError::Decoding(image::error::DecodingError::new(
        image::ImageFormat::Gif.into(),
        error.to_string(),
    ))
}
pub(crate) fn decoder(bytes: &[u8]) -> Result<Box<dyn image::ImageDecoder + '_>, Error> {
    check(bytes)?;
    let reader = ::gif::DecodeOptions::new()
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let width = u32::from(reader.width());
    let height = u32::from(reader.height());
    Ok(Box::new(StaticDecoder {
        reader,
        width,
        height,
    }))
}
impl image::ImageDecoder for StaticDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn color_type(&self) -> image::ColorType {
        image::ColorType::Rgba8
    }
    fn read_image(mut self, buf: &mut [u8]) -> image::ImageResult<()> {
        let frame = self
            .reader
            .next_frame_info()
            .map_err(image_error)?
            .ok_or_else(|| image_error("Missing GIF image."))?;
        let interlaced = frame.interlaced;
        let transparent = frame.transparent;
        let palette = self.reader.palette().map_err(image_error)?.to_vec();
        let pixels = self.width as usize * self.height as usize;
        if buf.len() != pixels * 4 {
            return Err(image_error("Incorrect GIF output buffer."));
        }
        let mut indices = vec![0; pixels];
        if !self.reader.fill_buffer(&mut indices).map_err(image_error)? {
            return Err(image_error("Truncated GIF image."));
        }
        let width = self.width as usize;
        let height = self.height as usize;
        let passes: &[(usize, usize)] = if interlaced {
            &[(0, 8), (4, 8), (2, 4), (1, 2)]
        } else {
            &[(0, 1)]
        };
        let mut source_row = 0;
        for &(start, step) in passes {
            for y in (start..height).step_by(step) {
                let input = &indices[source_row * width..(source_row + 1) * width];
                let output = &mut buf[y * width * 4..(y + 1) * width * 4];
                for (&index, pixel) in input.iter().zip(output.as_chunks_mut::<4>().0) {
                    let offset = usize::from(index) * 3;
                    let rgb = palette
                        .get(offset..offset + 3)
                        .ok_or_else(|| image_error("GIF colour index exceeds its palette."))?;
                    pixel[..3].copy_from_slice(rgb);
                    pixel[3] = if Some(index) == transparent { 0 } else { 255 };
                }
                source_row += 1;
            }
        }
        Ok(())
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> image::ImageResult<()> {
        (*self).read_image(buf)
    }
}

pub(crate) fn prepare(
    image: DynamicImage,
    mode: Option<GifTransparency>,
    background: [u8; 3],
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels > MAX_GIF_PIXELS || pixels * 9 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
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
    if pixels > MAX_GIF_PIXELS || pixels * 9 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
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
