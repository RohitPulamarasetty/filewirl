use crate::{Cancellation, Error, IconImage};
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageReader, Limits, RgbaImage,
};
use std::io::Cursor;

pub(crate) struct Entry<'a> {
    pub info: IconImage,
    pub data: &'a [u8],
    pub png: bool,
    header: [u8; 16],
    dib: Option<DibLayout>,
}
#[derive(Clone)]
struct DibLayout {
    pixels: std::ops::Range<usize>,
    mask: std::ops::Range<usize>,
    legacy: bool,
    promote_alpha: bool,
}
fn dib_layout(data: &[u8], width: u32, height: u32, bits: u16) -> Result<DibLayout, Error> {
    let size = u32_at(data, 0)? as usize;
    let compression = u32_at(data, 16)?;
    let colours = u32_at(data, 32)?;
    let palette = if bits <= 8 {
        if colours > 1u32 << bits {
            return Err(invalid());
        }
        (if colours == 0 { 1u32 << bits } else { colours }) as usize * 4
    } else {
        if colours != 0 {
            return Err(invalid());
        }
        0
    };
    let start =
        size + if size == 40 && compression == 3 {
            12
        } else {
            0
        } + palette;
    let stride = (width * u32::from(bits)).div_ceil(32) * 4;
    let end = start + stride as usize * height as usize;
    if end > data.len() {
        return Err(invalid());
    }
    let mask_size = (width.div_ceil(32) * 4 * height) as usize;
    let mask = if data.len() == end {
        end..end
    } else if data.len() == end + mask_size {
        end..data.len()
    } else {
        return Err(invalid());
    };
    let alpha = if bits == 32 {
        if compression == 3 {
            if [u32_at(data, 40)?, u32_at(data, 44)?, u32_at(data, 48)?]
                != [0x00ff0000, 0x0000ff00, 0x000000ff]
            {
                return Err(invalid());
            }
            if size >= 56 {
                let mask = u32_at(data, 52)?;
                if !matches!(mask, 0 | 0xff000000) {
                    return Err(invalid());
                }
                mask != 0
            } else {
                false
            }
        } else {
            true
        }
    } else {
        if bits == 16 && size >= 56 && u32_at(data, 52)? != 0 {
            return Err(invalid());
        }
        false
    };
    let meaningful_alpha = alpha
        && data[start..end]
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] != 0);
    Ok(DibLayout {
        pixels: start..end,
        mask,
        legacy: !meaningful_alpha,
        promote_alpha: bits == 32 && !meaningful_alpha,
    })
}
struct DibDecoder {
    inner: Box<dyn ImageDecoder>,
    legacy: bool,
}
impl ImageDecoder for DibDecoder {
    fn dimensions(&self) -> (u32, u32) {
        self.inner.dimensions()
    }
    fn color_type(&self) -> image::ColorType {
        self.inner.color_type()
    }
    fn read_image(self, buf: &mut [u8]) -> image::ImageResult<()> {
        self.inner.read_image_boxed(buf)?;
        if self.legacy
            && buf
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] == 0 && p[..3] != [0, 0, 0])
        {
            return Err(image::ImageError::Unsupported(image::error::UnsupportedError::from_format_and_kind(
                image::ImageFormat::Ico.into(), image::error::UnsupportedErrorKind::GenericFeature(
                    "Legacy XOR/inverting icon masks cannot be represented as fixed RGBA pixels.".into()))));
        }
        Ok(())
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> image::ImageResult<()> {
        (*self).read_image(buf)
    }
}
pub(crate) struct Directory<'a> {
    pub entries: Vec<Entry<'a>>,
    pub selected: usize,
}
fn invalid() -> Error {
    Error::InvalidInput("The ICO directory or image exceeds its supported bounds.".into())
}
fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, Error> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .ok_or_else(invalid)?
            .try_into()
            .unwrap(),
    ))
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, Error> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or_else(invalid)?
            .try_into()
            .unwrap(),
    ))
}
pub(crate) fn directory(bytes: &[u8]) -> Result<Directory<'_>, Error> {
    if u16_at(bytes, 0)? != 0 || u16_at(bytes, 2)? != 1 {
        return Err(invalid());
    }
    let count = usize::from(u16_at(bytes, 4)?);
    if !(1..=64).contains(&count) {
        return Err(invalid());
    }
    let end = 6 + count * 16;
    if bytes.len() < end {
        return Err(invalid());
    }
    let mut entries = Vec::with_capacity(count);
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::with_capacity(count);
    for index in 0..count {
        let header: [u8; 16] = bytes[6 + index * 16..6 + (index + 1) * 16]
            .try_into()
            .unwrap();
        let width = if header[0] == 0 {
            256
        } else {
            u32::from(header[0])
        };
        let height = if header[1] == 0 {
            256
        } else {
            u32::from(header[1])
        };
        if !matches!(header[3], 0 | 255) || u16_at(&header, 4)? > 1 {
            return Err(invalid());
        }
        let offset = u32_at(&header, 12)? as usize;
        let length = u32_at(&header, 8)? as usize;
        if !(8..=8 * 1024 * 1024).contains(&length) || offset < end {
            return Err(invalid());
        }
        let stop = offset
            .checked_add(length)
            .filter(|stop| *stop <= bytes.len())
            .ok_or_else(invalid)?;
        if ranges
            .iter()
            .any(|range| offset < range.end && stop > range.start)
        {
            return Err(invalid());
        }
        ranges.push(offset..stop);
        let data = &bytes[offset..stop];
        let png = data.starts_with(b"\x89PNG\r\n\x1a\n");
        let bits = if png {
            if data.len() < 33
                || data[8..16] != [0, 0, 0, 13, b'I', b'H', b'D', b'R']
                || u32::from_be_bytes(data[16..20].try_into().unwrap()) != width
                || u32::from_be_bytes(data[20..24].try_into().unwrap()) != height
                || data[24] != 8
                || !matches!(data[25], 2 | 6)
                || !matches!(u16_at(&header, 6)?, 0 | 32)
            {
                return Err(invalid());
            }
            32
        } else {
            let size = u32_at(data, 0)? as usize;
            if !matches!(size, 40 | 52 | 56 | 108 | 124)
                || data.len() < size
                || u32_at(data, 4)? != width
                || u32_at(data, 8)? != height * 2
                || u16_at(data, 12)? != 1
                || !matches!(u32_at(data, 16)?, 0 | 3)
            {
                return Err(invalid());
            }
            let bits = u16_at(data, 14)?;
            if !matches!(bits, 1 | 4 | 8 | 16 | 24 | 32)
                || !matches!(u16_at(&header, 6)?, 0) && u16_at(&header, 6)? != bits
            {
                return Err(invalid());
            }
            if size >= 108 && u32_at(data, 56)? != 0x73524742 {
                return Err(Error::Colour);
            }
            if size >= 124 && data[112..120].iter().any(|byte| *byte != 0) {
                return Err(Error::Colour);
            }
            bits
        };
        entries.push(Entry {
            info: IconImage {
                width,
                height,
                bit_depth: bits,
                encoding: if png { "png" } else { "dib" }.into(),
                selected: false,
            },
            data,
            png,
            header,
            dib: if png {
                None
            } else {
                Some(dib_layout(data, width, height, bits)?)
            },
        });
    }
    let mut selected = 0;
    for index in 1..entries.len() {
        let score =
            |entry: &Entry<'_>| (entry.info.width * entry.info.height, entry.info.bit_depth);
        if score(&entries[index]) > score(&entries[selected]) {
            selected = index;
        }
    }
    entries[selected].info.selected = true;
    Ok(Directory { entries, selected })
}

pub(crate) fn decoder(bytes: &[u8], limits: Limits) -> Result<Box<dyn ImageDecoder + '_>, Error> {
    let directory = directory(bytes)?;
    let entry = &directory.entries[directory.selected];
    if entry.png {
        // Preserve the selected PNG's ICC and orientation APIs instead of losing
        // them through the generic ICO decoder's metadata defaults.
        let mut reader = ImageReader::with_format(Cursor::new(entry.data), image::ImageFormat::Png);
        reader.limits(limits);
        Ok(Box::new(reader.into_decoder()?))
    } else {
        // One bounded representation avoids the library's depth-first selection.
        let mut bytes = Vec::with_capacity(22 + entry.data.len());
        bytes.extend([0, 0, 1, 0, 1, 0]);
        let mut header = entry.header;
        header[12..16].copy_from_slice(&22u32.to_le_bytes());
        bytes.extend(header);
        let mut data = entry.data.to_vec();
        let layout = entry.dib.as_ref().ok_or_else(invalid)?;
        if layout.promote_alpha {
            // All-zero 32-bit alpha means the legacy 0RGB + AND-mask format.
            for pixel in data[layout.pixels.clone()].as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
        } else if !layout.legacy {
            // True 32-bit alpha icons use alpha blending; the compatibility AND
            // mask must not override their alpha (DI_NORMAL rendering).
            // https://devblogs.microsoft.com/oldnewthing/20101021-00/?p=12483/
            data[layout.mask.clone()].fill(0);
        }
        bytes.extend(data);
        let mut reader = ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Ico);
        reader.limits(limits);
        Ok(Box::new(DibDecoder {
            inner: Box::new(reader.into_decoder()?),
            legacy: layout.legacy,
        }))
    }
}

pub(crate) fn encode(
    image: &DynamicImage,
    sizes: &[u16],
    enlarge: bool,
    cancel: &Cancellation,
) -> Result<(Vec<u8>, u32, u32), Error> {
    let mut sizes = sizes.to_vec();
    sizes.sort_unstable();
    let dimensions: Vec<(u32, u32)> = if sizes.is_empty() {
        if image.width() > 256 || image.height() > 256 {
            return Err(Error::InvalidOptions(
                "ICO images must fit within 256 pixels. Choose icon sizes or resize first.".into(),
            ));
        }
        vec![image.dimensions()]
    } else {
        sizes
            .iter()
            .map(|size| (u32::from(*size), u32::from(*size)))
            .collect()
    };
    let mut frames = Vec::with_capacity(dimensions.len());
    for &(width, height) in &dimensions {
        cancel.check()?;
        let scale = (f64::from(width) / f64::from(image.width()))
            .min(f64::from(height) / f64::from(image.height()))
            .min(if enlarge { f64::INFINITY } else { 1. });
        let w = (f64::from(image.width()) * scale)
            .round()
            .max(1.)
            .min(f64::from(width)) as u32;
        let h = (f64::from(image.height()) * scale)
            .round()
            .max(1.)
            .min(f64::from(height)) as u32;
        let resized = if w > image.width() || h > image.height() {
            crate::codec::resize(image, w, h, None, cancel)?
        } else {
            crate::preview::thumbnail(image, w, h, None, cancel)?
        };
        let mut raster = RgbaImage::new(width, height);
        image::imageops::replace(
            &mut raster,
            &resized.to_rgba8(),
            i64::from((width - w) / 2),
            i64::from((height - h) / 2),
        );
        let mut png = crate::codec::BoundedBytes::with_limit(2 * 1024 * 1024);
        image::codecs::png::PngEncoder::new(&mut png).write_image(
            raster.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?;
        frames.push(image::codecs::ico::IcoFrame::with_encoded(
            png.into_inner(),
            width,
            height,
            image::ExtendedColorType::Rgba8,
        )?);
    }
    let mut bytes = crate::codec::BoundedBytes::with_limit(16 * 1024 * 1024);
    image::codecs::ico::IcoEncoder::new(&mut bytes).encode_images(&frames)?;
    cancel.check()?;
    let &(width, height) = dimensions.last().ok_or_else(invalid)?;
    Ok((bytes.into_inner(), width, height))
}

pub(crate) fn validate_output(bytes: &[u8], cancel: &Cancellation) -> Result<(), Error> {
    for entry in directory(bytes)?.entries {
        cancel.check()?;
        if !entry.png {
            return Err(Error::InvalidOutput);
        }
        let mut limits = Limits::default();
        limits.max_image_width = Some(256);
        limits.max_image_height = Some(256);
        limits.max_alloc = Some(2 * 1024 * 1024);
        let mut reader = ImageReader::with_format(Cursor::new(entry.data), image::ImageFormat::Png);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        if decoder.icc_profile()?.is_some() || decoder.exif_metadata()?.is_some() {
            return Err(Error::InvalidOutput);
        }
        let image = DynamicImage::from_decoder(decoder)?;
        if image.dimensions() != (entry.info.width, entry.info.height)
            || image.color() != image::ColorType::Rgba8
        {
            return Err(Error::InvalidOutput);
        }
    }
    cancel.check()
}
