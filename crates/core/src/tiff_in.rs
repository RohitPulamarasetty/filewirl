//! What a TIFF holds, read before any pixels, and the kinds of TIFF picture the
//! shared decoder doesn't take: indexed colour, print colour, Lab and scans
//! with 2 or 4 bits a pixel.
use crate::{Error, colour, decode_bytes, modern::LazyDecoder};
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageResult, RgbImage, RgbaImage, metadata::Orientation,
};
use std::io::Cursor;
use tiff::decoder::{Decoder, DecodingResult};

const BLACK_IS_ZERO: u16 = 1;
const RGB: u16 = 2;
const PALETTE: u16 = 3;
const CMYK: u16 = 5;
const LAB: u16 = 8;

/// Whether the bytes start like a BigTIFF, the kind made for files over 4 GB.
pub(crate) fn is_big(bytes: &[u8]) -> bool {
    bytes.starts_with(b"II+\0\x08\0\0\0") || bytes.starts_with(b"MM\0+\0\x08\0\0")
}

/// The directories of a TIFF, or a refusal when the file ends inside one.
struct File<'a> {
    bytes: &'a [u8],
    little: bool,
    /// Counts and positions take 8 bytes instead of 4.
    big: bool,
}
impl File<'_> {
    fn at<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        at.checked_add(N)
            .and_then(|end| self.bytes.get(at..end))
            .map(|b| b.try_into().unwrap())
            .ok_or_else(truncated)
    }
    fn u16(&self, at: usize) -> Result<u16, Error> {
        let b = self.at(at)?;
        Ok(if self.little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    }
    fn u32(&self, at: usize) -> Result<u32, Error> {
        let b = self.at(at)?;
        Ok(if self.little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    }
    /// A count or a position.
    fn word(&self, at: usize) -> Result<usize, Error> {
        if !self.big {
            return Ok(self.u32(at)? as usize);
        }
        let b = self.at(at)?;
        let value = if self.little {
            u64::from_le_bytes(b)
        } else {
            u64::from_be_bytes(b)
        };
        usize::try_from(value).map_err(|_| truncated())
    }
    /// The entries of the directory at this position, and the next directory.
    fn directory(&self, at: usize) -> Result<(Vec<Entry>, usize), Error> {
        let (first, count, size) = if self.big {
            (at.checked_add(8), self.word(at)?, 20)
        } else {
            (at.checked_add(2), usize::from(self.u16(at)?), 12)
        };
        let first = first.ok_or_else(truncated)?;
        let end = count
            .checked_mul(size)
            .and_then(|n| n.checked_add(first))
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(truncated)?;
        let entries = (first..end)
            .step_by(size)
            .map(|p| {
                Ok(Entry {
                    tag: self.u16(p)?,
                    kind: self.u16(p + 2)?,
                    count: self.word(p + 4)?,
                    value: p + if self.big { 12 } else { 8 },
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok((entries, self.word(end)?))
    }
    /// Where an entry's 16-bit values are: in the entry itself when they fit.
    fn shorts(&self, entry: &Entry) -> Result<usize, Error> {
        if entry.count > if self.big { 4 } else { 2 } {
            self.word(entry.value)
        } else {
            Ok(entry.value)
        }
    }
}

struct Entry {
    tag: u16,
    kind: u16,
    count: usize,
    /// Where its value or the value's position is stored.
    value: usize,
}

fn truncated() -> Error {
    Error::InvalidInput("Truncated TIFF directory.".into())
}

#[derive(Default)]
pub(crate) struct Facts<'a> {
    pub icc: Option<&'a [u8]>,
    /// Full-size pictures in the file.
    pub pictures: u32,
    photometric: u16,
    /// Where the photometric value itself is stored.
    photometric_at: usize,
    bits: u16,
    orientation: u16,
    /// Where the colour map starts, and how many values it has.
    map: Option<(usize, usize)>,
    /// What the first channel after the colours holds.
    extra: Option<u16>,
}

impl Facts<'_> {
    /// Whether the picture is stored as inks.
    pub fn is_print(&self) -> bool {
        self.photometric == CMYK
    }
    pub fn is_lab(&self) -> bool {
        self.photometric == LAB
    }
    /// A channel beside the inks that isn't transparency, such as a spot ink.
    pub fn has_spare_channel(&self) -> bool {
        matches!(self.photometric, CMYK | LAB) && self.extra == Some(0)
    }
}

pub(crate) fn facts(bytes: &[u8]) -> Result<Facts<'_>, Error> {
    let big = is_big(bytes);
    let little = match bytes.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ if big => bytes[0] == b'I',
        _ => return Err(Error::Unsupported),
    };
    let file = File { bytes, little, big };
    let mut found = Facts {
        bits: 1,
        orientation: 1,
        ..Default::default()
    };
    let (entries, mut next) = file.directory(file.word(if big { 8 } else { 4 })?)?;
    for e in &entries {
        match e.tag {
            // A camera's raw file, whose first picture is only a small preview.
            50706 => return Err(Error::Unsupported),
            258 => found.bits = file.u16(file.shorts(e)?)?,
            262 => {
                found.photometric = file.u16(e.value)?;
                found.photometric_at = e.value;
            }
            274 => found.orientation = file.u16(e.value)?,
            320 => found.map = Some((file.word(e.value)?, e.count)),
            338 if e.count > 0 => found.extra = Some(file.u16(file.shorts(e)?)?),
            34675 if matches!(e.kind, 1 | 7) => {
                let at = file.word(e.value)?;
                found.icc = at.checked_add(e.count).and_then(|end| bytes.get(at..end));
            }
            _ => {}
        }
    }
    found.pictures = 1;
    // Later directories are pages, unless marked as a smaller copy or a mask.
    // The bound ends a chain that points back into itself.
    for _ in 0..10_000 {
        if next == 0 {
            break;
        }
        let Ok((entries, after)) = file.directory(next) else {
            break;
        };
        let copy = entries
            .iter()
            .find(|e| e.tag == 254)
            .is_some_and(|e| file.u32(e.value).is_ok_and(|v| v & 5 != 0));
        found.pictures += u32::from(!copy);
        next = after;
    }
    Ok(found)
}

/// A decoder for the kinds listed above, or `None` when the shared one does it.
pub(crate) fn decoder(bytes: &[u8]) -> Result<Option<LazyDecoder<'_>>, Error> {
    let facts = facts(bytes)?;
    let bits = facts.bits;
    let supported = match facts.photometric {
        PALETTE => matches!(bits, 1 | 2 | 4 | 8),
        0 | 1 => matches!(bits, 2 | 4),
        CMYK | LAB => matches!(bits, 8 | 16),
        _ => false,
    };
    if !supported {
        return Ok(None);
    }
    // The tiff crate names these as kinds it can't show. Told that the samples
    // are grey or RGB it hands them over as stored, which is all that is needed.
    let stand_in = match facts.photometric {
        PALETTE | 0 => BLACK_IS_ZERO,
        LAB => RGB,
        other => other,
    };
    let mut copy = bytes.to_vec();
    let value = if bytes[0] == b'I' {
        stand_in.to_le_bytes()
    } else {
        stand_in.to_be_bytes()
    };
    if facts.photometric_at != 0 {
        copy[facts.photometric_at..facts.photometric_at + 2].copy_from_slice(&value);
    }
    let damaged = |_| Error::InvalidInput("This TIFF is damaged and can't be read.".into());
    let mut limits = tiff::decoder::Limits::default();
    limits.decoding_buffer_size = decode_bytes() as usize;
    limits.intermediate_buffer_size = decode_bytes() as usize;
    limits.ifd_value_size = bytes.len();
    let mut reader = Decoder::new(Cursor::new(copy))
        .map_err(damaged)?
        .with_limits(limits);
    let (width, height) = reader.dimensions().map_err(damaged)?;
    let kind = reader.colortype().map_err(damaged)?;
    let samples = match (facts.photometric, kind) {
        (CMYK, tiff::ColorType::CMYK(_)) => 4,
        (CMYK, tiff::ColorType::CMYKA(_)) => 5,
        (LAB, tiff::ColorType::RGB(_)) => 3,
        (LAB, tiff::ColorType::RGBA(_)) => 4,
        (0 | 1 | PALETTE, tiff::ColorType::Gray(_)) => 1,
        _ => return Ok(None),
    };
    let palette = match facts.photometric {
        PALETTE => palette(bytes, &facts)?,
        mode => {
            let last = (1u32 << bits.min(8)) - 1;
            (0..=last)
                .map(|v| {
                    let v = if mode == 0 { last - v } else { v };
                    [(v * 255 / last) as u8; 3]
                })
                .collect()
        }
    };
    let turn = Orientation::from_exif(facts.orientation.min(255) as u8)
        .unwrap_or(Orientation::NoTransforms);
    let icc = facts.icc;
    let photometric = facts.photometric;
    // Transparency stored after the colours: 1 when they were multiplied by it.
    let alpha = facts
        .extra
        .filter(|kind| matches!(photometric, CMYK | LAB) && matches!(kind, 1 | 2))
        .filter(|_| samples == if photometric == CMYK { 5 } else { 4 });
    Ok(Some(LazyDecoder::maybe_clear(
        width,
        height,
        turn,
        alpha.is_some(),
        move || {
            let pixels = width as usize * height as usize;
            let mut result = DecodingResult::U8(vec![]);
            let layout = reader.read_image_to_buffer(&mut result).map_err(damaged)?;
            if layout.planes > 1 {
                result = interleave(result, layout.planes, pixels)?;
            }
            let clear: Option<Vec<u8>> = alpha.map(|_| match &result {
                DecodingResult::U8(v) => v.chunks_exact(samples).map(|p| p[samples - 1]).collect(),
                DecodingResult::U16(v) => v
                    .chunks_exact(samples)
                    .map(|p| (p[samples - 1] >> 8) as u8)
                    .collect(),
                _ => vec![],
            });
            let rgb = match photometric {
                CMYK | LAB => {
                    let count = pixels * samples;
                    let wide = match &result {
                        DecodingResult::U8(v) if v.len() >= count => None,
                        DecodingResult::U16(v) if v.len() >= count => Some(v),
                        _ => return Err(Error::InvalidInput("This TIFF is incomplete.".into())),
                    };
                    if photometric == CMYK {
                        let mut inks: Vec<u8> = match (&result, wide) {
                            (DecodingResult::U8(v), _) if samples == 4 => v[..count].to_vec(),
                            (DecodingResult::U8(v), _) => v
                                .chunks_exact(samples)
                                .flat_map(|p| &p[..4])
                                .copied()
                                .collect(),
                            (_, Some(v)) => v
                                .chunks_exact(samples)
                                .flat_map(|p| [p[0], p[1], p[2], p[3]])
                                .map(|v| (v >> 8) as u8)
                                .collect(),
                            _ => return Err(Error::InvalidOutput),
                        };
                        drop(result);
                        if let (Some(1), Some(clear)) = (alpha, &clear) {
                            for (ink, a) in inks.as_chunks_mut::<4>().0.iter_mut().zip(clear) {
                                let a = u32::from((*a).max(1));
                                *ink = ink.map(|v| (u32::from(v) * 255 / a).min(255) as u8);
                            }
                        }
                        colour::inks_to_screen(&inks, icc)?
                    } else {
                        match (&result, wide) {
                            (DecodingResult::U8(v), _) => v[..count]
                                .chunks_exact(samples)
                                .flat_map(|p| {
                                    colour::lab_to_screen(
                                        f32::from(p[0]) * 100. / 255.,
                                        f32::from(p[1] as i8),
                                        f32::from(p[2] as i8),
                                    )
                                })
                                .collect(),
                            (_, Some(v)) => v[..count]
                                .chunks_exact(samples)
                                .flat_map(|p| {
                                    colour::lab_to_screen(
                                        f32::from(p[0]) * 100. / 65535.,
                                        f32::from(p[1] as i16) / 256.,
                                        f32::from(p[2] as i16) / 256.,
                                    )
                                })
                                .collect(),
                            _ => return Err(Error::InvalidOutput),
                        }
                    }
                }
                _ => {
                    let DecodingResult::U8(packed) = &result else {
                        return Err(Error::InvalidInput("This TIFF is incomplete.".into()));
                    };
                    let row = (width as usize * usize::from(bits)).div_ceil(8);
                    if packed.len() < row * height as usize {
                        return Err(Error::InvalidInput("This TIFF is incomplete.".into()));
                    }
                    let (per, mask) = (8 / usize::from(bits), ((1u16 << bits) - 1) as u8);
                    let mut rgb = Vec::with_capacity(pixels * 3);
                    for line in packed.chunks_exact(row).take(height as usize) {
                        for x in 0..width as usize {
                            let shift = 8 - usize::from(bits) * (x % per + 1);
                            let index = (line[x / per] >> shift) & mask;
                            rgb.extend(palette.get(usize::from(index)).copied().unwrap_or([0; 3]));
                        }
                    }
                    rgb
                }
            };
            if let Some(clear) = clear {
                let rgba = rgb
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .zip(clear)
                    .flat_map(|(p, a)| [p[0], p[1], p[2], a])
                    .collect();
                return RgbaImage::from_raw(width, height, rgba)
                    .map(DynamicImage::ImageRgba8)
                    .ok_or(Error::InvalidOutput);
            }
            RgbImage::from_raw(width, height, rgb)
                .map(DynamicImage::ImageRgb8)
                .ok_or(Error::InvalidOutput)
        },
    )))
}

/// Writes RGB with its transparency named as such. The shared encoder leaves
/// the fourth channel unexplained, and strict programs then don't use it.
pub(crate) fn write_clear(
    image: &DynamicImage,
    icc: Option<&[u8]>,
    out: impl std::io::Write + std::io::Seek,
) -> Result<(), Error> {
    use tiff::{
        encoder::{TiffEncoder, colortype::RGB8},
        tags::{ExtraSamples, Tag},
    };
    let write = || -> Result<(), tiff::TiffError> {
        let mut file = TiffEncoder::new(out)?;
        let mut picture = file.new_image::<RGB8>(image.width(), image.height())?;
        picture.extra_samples(&[ExtraSamples::UnassociatedAlpha])?;
        if let Some(icc) = icc {
            picture.encoder().write_tag(Tag::IccProfile, icc)?;
        }
        picture.write_data(image.as_bytes())
    };
    write().map_err(|error| match error {
        tiff::TiffError::IoError(error) => Error::Io(error),
        _ => Error::InvalidOutput,
    })
}

/// Whether the shared decoder hands the colours over multiplied by their own
/// transparency, which would show clear edges too dark.
pub(crate) fn is_multiplied(bytes: &[u8]) -> bool {
    facts(bytes).is_ok_and(|f| f.extra == Some(1) && matches!(f.photometric, 0..=RGB))
}

/// A decoder whose colours are divided by their transparency again.
pub(crate) struct Divided<D>(pub D);

impl<D: ImageDecoder> ImageDecoder for Divided<D> {
    fn dimensions(&self) -> (u32, u32) {
        self.0.dimensions()
    }
    fn color_type(&self) -> ColorType {
        self.0.color_type()
    }
    fn original_color_type(&self) -> image::ExtendedColorType {
        self.0.original_color_type()
    }
    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        self.0.icc_profile()
    }
    fn exif_metadata(&mut self) -> ImageResult<Option<Vec<u8>>> {
        self.0.exif_metadata()
    }
    fn orientation(&mut self) -> ImageResult<Orientation> {
        self.0.orientation()
    }
    fn set_limits(&mut self, limits: image::Limits) -> ImageResult<()> {
        self.0.set_limits(limits)
    }
    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        let kind = self.0.color_type();
        self.0.read_image(buf)?;
        let count = usize::from(kind.channel_count());
        match kind {
            ColorType::La8 | ColorType::Rgba8 => {
                for pixel in buf.chunks_exact_mut(count) {
                    let (colours, alpha) = pixel.split_at_mut(count - 1);
                    let a = u32::from(alpha[0].max(1));
                    for v in colours {
                        *v = ((u32::from(*v) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
            ColorType::La16 | ColorType::Rgba16 => {
                for pixel in buf.chunks_exact_mut(count * 2) {
                    let (colours, alpha) = pixel.split_at_mut(count * 2 - 2);
                    let a = u64::from(u16::from_ne_bytes([alpha[0], alpha[1]]).max(1));
                    for v in colours.as_chunks_mut::<2>().0 {
                        let whole = (u64::from(u16::from_ne_bytes(*v)) * 65_535 + a / 2) / a;
                        *v = (whole.min(65_535) as u16).to_ne_bytes();
                    }
                }
            }
            ColorType::Rgba32F => {
                for pixel in buf.as_chunks_mut::<16>().0 {
                    let (colours, alpha) = pixel.split_at_mut(12);
                    let a = f32::from_ne_bytes([alpha[0], alpha[1], alpha[2], alpha[3]]);
                    if a > 0. {
                        for v in colours.as_chunks_mut::<4>().0 {
                            *v = (f32::from_ne_bytes(*v) / a).to_ne_bytes();
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> ImageResult<()> {
        (*self).read_image(buf)
    }
}

/// Planes stored one after another, turned into whole pixels.
fn interleave(
    planes: DecodingResult,
    count: usize,
    pixels: usize,
) -> Result<DecodingResult, Error> {
    fn mix<T: Copy>(v: &[T], count: usize, pixels: usize) -> Option<Vec<T>> {
        (v.len() >= count * pixels).then(|| {
            (0..pixels)
                .flat_map(|n| (0..count).map(move |c| v[c * pixels + n]))
                .collect()
        })
    }
    match planes {
        DecodingResult::U8(v) => mix(&v, count, pixels).map(DecodingResult::U8),
        DecodingResult::U16(v) => mix(&v, count, pixels).map(DecodingResult::U16),
        _ => None,
    }
    .ok_or_else(|| Error::InvalidInput("This TIFF is incomplete.".into()))
}

/// The colour map: all reds, then all greens, then all blues.
fn palette(bytes: &[u8], facts: &Facts) -> Result<Vec<[u8; 3]>, Error> {
    let broken = || Error::InvalidInput("This TIFF has no usable colour map.".into());
    let file = File {
        bytes,
        little: bytes[0] == b'I',
        big: is_big(bytes),
    };
    let size = 1usize << facts.bits;
    let (at, count) = facts.map.ok_or_else(broken)?;
    if count < size * 3 {
        return Err(broken());
    }
    let values = (0..size * 3)
        .map(|n| file.u16(at + n * 2))
        .collect::<Result<Vec<_>, _>>()?;
    // Some writers store 8-bit values in the 16-bit fields.
    let narrow = values.iter().all(|v| *v < 256);
    let eight = |v: u16| if narrow { v as u8 } else { (v >> 8) as u8 };
    Ok((0..size)
        .map(|n| [0, 1, 2].map(|c| eight(values[c * size + n])))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TIFF of one row, little endian, classic or BigTIFF.
    fn row(big: bool, photometric: u16, samples: u16, extra: Option<u16>, data: &[u8]) -> Vec<u8> {
        let mut fields: Vec<(u16, u16, u64, u64)> = vec![
            (256, 4, 1, (data.len() / usize::from(samples)) as u64),
            (257, 4, 1, 1),
            (258, 3, 1, 8),
            (259, 3, 1, 1),
            (262, 3, 1, photometric.into()),
            (273, 4, 1, 0),
            (277, 3, 1, samples.into()),
            (278, 4, 1, 1),
            (279, 4, 1, data.len() as u64),
        ];
        if let Some(extra) = extra {
            fields.push((338, 3, 1, extra.into()));
        }
        let (start, directory) = if big {
            (16, 8 + fields.len() * 20 + 8)
        } else {
            (8, 2 + fields.len() * 12 + 4)
        };
        // One size for each sample doesn't fit in the entry of a classic file.
        let sizes = start + directory;
        let pixels = sizes + usize::from(samples) * 2;
        fields[2].2 = samples.into();
        fields[2].3 = if big && samples <= 4 {
            (0..samples).fold(0, |all, n| all | 8 << (16 * n))
        } else if samples == 1 {
            8
        } else {
            sizes as u64
        };
        fields[5].3 = pixels as u64;
        let mut out = b"II".to_vec();
        if big {
            out.extend([43, 0, 8, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0]);
            out.extend((fields.len() as u64).to_le_bytes());
        } else {
            out.extend([42, 0, 8, 0, 0, 0]);
            out.extend((fields.len() as u16).to_le_bytes());
        }
        for (tag, kind, count, value) in fields {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            if big {
                out.extend(count.to_le_bytes());
                out.extend(value.to_le_bytes());
            } else {
                out.extend((count as u32).to_le_bytes());
                out.extend((value as u32).to_le_bytes());
            }
        }
        out.resize(sizes, 0);
        out.extend([8, 0].repeat(samples.into()));
        out.extend(data);
        out
    }
    fn read(bytes: &[u8]) -> DynamicImage {
        crate::codec::srgb_from_bytes(bytes, &crate::Cancellation::default())
            .unwrap()
            .0
    }

    #[test]
    fn big_tiffs_are_read_like_classic_ones() {
        let data = [200, 30, 40, 10, 220, 90];
        for big in [false, true] {
            let picture = read(&row(big, RGB, 3, None, &data));
            assert_eq!(picture.as_bytes(), data, "{big}");
            let print = row(big, CMYK, 4, None, &[0, 0, 0, 0, 0, 0, 0, 255]);
            assert!(facts(&print).unwrap().is_print());
            let picture = read(&print).into_rgb8();
            assert!(picture[(0, 0)][0] > 240 && picture[(1, 0)][0] < 60, "{big}");
        }
    }

    #[test]
    fn transparency_beside_print_inks_is_kept_and_a_spot_ink_is_not_mistaken_for_it() {
        let data = [0, 200, 0, 0, 0, 0, 200, 0, 0, 255];
        let clear = read(&row(false, CMYK, 5, Some(2), &data)).into_rgba8();
        assert_eq!((clear[(0, 0)][3], clear[(1, 0)][3]), (0, 255));
        let spot = row(false, CMYK, 5, Some(0), &data);
        assert!(facts(&spot).unwrap().has_spare_channel());
        assert!(!read(&spot).color().has_alpha());
    }

    #[test]
    fn colours_multiplied_by_their_transparency_are_divided_again() {
        let data = [100, 50, 0, 128, 0, 0, 0, 0];
        let multiplied = read(&row(false, RGB, 4, Some(1), &data)).into_rgba8();
        assert_eq!(multiplied[(0, 0)].0, [199, 100, 0, 128]);
        assert_eq!(multiplied[(1, 0)].0, [0, 0, 0, 0]);
        let plain = read(&row(false, RGB, 4, Some(2), &data)).into_rgba8();
        assert_eq!(plain[(0, 0)].0, [100, 50, 0, 128]);
    }

    #[test]
    fn saved_transparency_is_named_for_other_programs() {
        let picture =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(3, 2, image::Rgba([200, 100, 50, 90])));
        let mut out = Cursor::new(vec![]);
        write_clear(&picture, None, &mut out).unwrap();
        let bytes = out.into_inner();
        assert_eq!(facts(&bytes).unwrap().extra, Some(2));
        assert_eq!(read(&bytes).as_bytes(), picture.as_bytes());
    }
}
