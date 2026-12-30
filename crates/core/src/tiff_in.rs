//! What a TIFF holds, read before any pixels, and the kinds of TIFF picture the
//! shared decoder doesn't take: indexed colour, print colour, Lab and scans
//! with 2 or 4 bits a pixel.
use crate::{Error, MAX_DECODE_BYTES, colour, modern::LazyDecoder};
use image::{DynamicImage, RgbImage, metadata::Orientation};
use std::io::Cursor;
use tiff::decoder::{Decoder, DecodingResult};

const BLACK_IS_ZERO: u16 = 1;
const RGB: u16 = 2;
const PALETTE: u16 = 3;
const CMYK: u16 = 5;
const LAB: u16 = 8;

/// A directory of a classic TIFF, or a refusal when the file ends inside it.
struct File<'a> {
    bytes: &'a [u8],
    little: bool,
}
impl File<'_> {
    fn at<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        at.checked_add(N)
            .and_then(|end| self.bytes.get(at..end))
            .map(|b| b.try_into().unwrap())
            .ok_or_else(|| Error::InvalidInput("Truncated TIFF directory.".into()))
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
    /// The first entry's position, how many there are and the next directory.
    fn directory(&self, at: usize) -> Result<(usize, usize, usize), Error> {
        let entries = usize::from(self.u16(at)?);
        let next = self.u32(at + 2 + entries * 12)? as usize;
        Ok((at + 2, entries, next))
    }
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
}

impl Facts<'_> {
    /// Whether the picture is stored as inks.
    pub fn is_print(&self) -> bool {
        self.photometric == CMYK
    }
}

pub(crate) fn facts(bytes: &[u8]) -> Result<Facts<'_>, Error> {
    let little = match bytes.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(Error::Unsupported),
    };
    let file = File { bytes, little };
    let mut found = Facts {
        bits: 1,
        orientation: 1,
        ..Default::default()
    };
    let (first, entries, mut next) = file.directory(file.u32(4)? as usize)?;
    for p in (0..entries).map(|n| first + n * 12) {
        let kind = file.u16(p + 2)?;
        let count = file.u32(p + 4)? as usize;
        match file.u16(p)? {
            // A camera's raw file, whose first picture is only a small preview.
            50706 => return Err(Error::Unsupported),
            258 => {
                // Up to two values fit in the entry itself.
                let at = if count > 2 {
                    file.u32(p + 8)? as usize
                } else {
                    p + 8
                };
                found.bits = file.u16(at)?;
            }
            262 => {
                found.photometric = file.u16(p + 8)?;
                found.photometric_at = p + 8;
            }
            274 => found.orientation = file.u16(p + 8)?,
            320 => found.map = Some((file.u32(p + 8)? as usize, count)),
            34675 if matches!(kind, 1 | 7) => {
                let at = file.u32(p + 8)? as usize;
                found.icc = at.checked_add(count).and_then(|end| bytes.get(at..end));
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
        let Ok((first, entries, after)) = file.directory(next) else {
            break;
        };
        let copy = (0..entries)
            .map(|n| first + n * 12)
            .find(|p| file.u16(*p).is_ok_and(|tag| tag == 254))
            .is_some_and(|p| file.u32(p + 8).is_ok_and(|v| v & 5 != 0));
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
    limits.decoding_buffer_size = MAX_DECODE_BYTES as usize;
    limits.intermediate_buffer_size = MAX_DECODE_BYTES as usize;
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
    Ok(Some(LazyDecoder::new(width, height, turn, move || {
        let pixels = width as usize * height as usize;
        let mut result = DecodingResult::U8(vec![]);
        let layout = reader.read_image_to_buffer(&mut result).map_err(damaged)?;
        if layout.planes > 1 {
            result = interleave(result, usize::from(layout.planes), pixels)?;
        }
        let rgb = match photometric {
            CMYK | LAB => {
                let count = pixels * samples;
                let wide = match &result {
                    DecodingResult::U8(v) if v.len() >= count => None,
                    DecodingResult::U16(v) if v.len() >= count => Some(v),
                    _ => return Err(Error::InvalidInput("This TIFF is incomplete.".into())),
                };
                if photometric == CMYK {
                    let inks: Vec<u8> = match (&result, wide) {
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
        RgbImage::from_raw(width, height, rgb)
            .map(DynamicImage::ImageRgb8)
            .ok_or(Error::InvalidOutput)
    })))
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
