//! Pictures embedded in a PDF, saved as they are where possible.
//!
//! JPEG and JPEG 2000 pictures are copied byte for byte. Other pictures in
//! common colour spaces are decoded and saved as PNG, keeping a soft mask as
//! transparency. Pictures in colour spaces Filewirl can't reproduce faithfully
//! are counted and skipped rather than saved with wrong colours.
use crate::Error;
use image::{DynamicImage, GrayAlphaImage, GrayImage, RgbImage, RgbaImage};
use lopdf::{Document, Object, ObjectId, Stream};
use std::collections::HashSet;

/// One decoded picture can't exceed this many pixels.
const MAX_PIXELS: u64 = crate::MAX_PIXELS;

/// A picture found in a PDF: its suggested file extension and bytes.
pub(crate) struct Picture {
    pub ext: &'static str,
    pub bytes: Vec<u8>,
}

/// Every embedded picture in document order, plus how many were skipped.
pub(crate) fn pictures(bytes: &[u8]) -> Result<(Vec<Picture>, usize), Error> {
    let doc = Document::load_mem(bytes).map_err(|_| unreadable())?;
    let doc = if doc.is_encrypted() || doc.was_encrypted() {
        // Files restricted only against editing open with an empty password.
        Document::load_mem_with_options(bytes, lopdf::LoadOptions::with_password("")).map_err(
            |_| {
                Error::InvalidInput(
                    "This PDF needs a password. Unlock it first with Unlock PDF.".into(),
                )
            },
        )?
    } else {
        doc
    };
    // Soft masks are transparency for another picture, not pictures themselves.
    let masks: HashSet<ObjectId> = doc
        .objects
        .values()
        .filter_map(|o| match o {
            Object::Stream(s) if is_image(s) => s.dict.get(b"SMask").ok()?.as_reference().ok(),
            _ => None,
        })
        .collect();
    let mut found = Vec::new();
    let mut skipped = 0;
    for (id, object) in &doc.objects {
        let Object::Stream(stream) = object else {
            continue;
        };
        if !is_image(stream) || masks.contains(id) {
            continue;
        }
        match picture(&doc, stream) {
            Some(p) => found.push(p),
            None => skipped += 1,
        }
    }
    Ok((found, skipped))
}

fn unreadable() -> Error {
    Error::InvalidInput("This file isn't a PDF Filewirl can read.".into())
}

fn is_image(stream: &Stream) -> bool {
    stream
        .dict
        .get(b"Subtype")
        .and_then(Object::as_name)
        .is_ok_and(|n| n == b"Image")
}

fn int(doc: &Document, stream: &Stream, key: &[u8]) -> Option<u64> {
    let value = stream.dict.get_deref(key, doc).ok()?.as_i64().ok()?;
    u64::try_from(value).ok()
}

/// The stream's filters, outermost first.
fn filters(stream: &Stream) -> Vec<Vec<u8>> {
    stream
        .filters()
        .map(|f| f.into_iter().map(<[u8]>::to_vec).collect())
        .unwrap_or_default()
}

/// Decodes all but the last filter, for pictures whose last filter is an
/// image codec (DCTDecode, JPXDecode).
fn undo_outer(stream: &Stream, keep_last: bool) -> Option<Vec<u8>> {
    let all = filters(stream);
    let outer = if keep_last {
        &all[..all.len().saturating_sub(1)]
    } else {
        &all[..]
    };
    let mut copy = stream.clone();
    if outer.is_empty() {
        copy.dict.remove(b"Filter");
        copy.dict.remove(b"DecodeParms");
    } else {
        copy.dict.set(
            "Filter",
            Object::Array(outer.iter().map(|f| Object::Name(f.clone())).collect()),
        );
        if keep_last && let Ok(Object::Array(params)) = stream.dict.get(b"DecodeParms") {
            copy.dict.set(
                "DecodeParms",
                Object::Array(params[..outer.len().min(params.len())].to_vec()),
            );
        }
    }
    copy.decompressed_content_with_limit(crate::MAX_DECODE_BYTES as usize)
        .ok()
}

fn picture(doc: &Document, stream: &Stream) -> Option<Picture> {
    let last = filters(stream).pop().unwrap_or_default();
    match last.as_slice() {
        b"DCTDecode" | b"DCT" => {
            let bytes = undo_outer(stream, true)?;
            // A JPEG has no transparency of its own, so a masked one is
            // combined with its mask; otherwise the JPEG is kept as it is.
            if let Some(png) = with_mask(doc, stream, &bytes) {
                return Some(Picture {
                    ext: "png",
                    bytes: png,
                });
            }
            return Some(Picture { ext: "jpg", bytes });
        }
        b"JPXDecode" => {
            return Some(Picture {
                ext: "jp2",
                bytes: undo_outer(stream, true)?,
            });
        }
        b"CCITTFaxDecode" | b"CCF" | b"JBIG2Decode" => return None,
        _ => {}
    }
    let width = int(doc, stream, b"Width")?;
    let height = int(doc, stream, b"Height")?;
    if width == 0 || height == 0 || width * height > MAX_PIXELS {
        return None;
    }
    let data = undo_outer(stream, false)?;
    let image_mask = stream
        .dict
        .get(b"ImageMask")
        .and_then(Object::as_bool)
        .unwrap_or(false);
    let bits = if image_mask {
        1
    } else {
        int(doc, stream, b"BitsPerComponent")?
    };
    let space = if image_mask {
        Space::Gray
    } else {
        space(doc, stream.dict.get(b"ColorSpace").ok()?)?
    };
    let indexed = matches!(space, Space::Indexed { .. });
    let mut pixels = samples(&data, width, height, bits, space.components(), !indexed)?;
    if image_mask {
        // Painted where the sample is 0 unless /Decode flips it.
        let flipped = matches!(stream.dict.get(b"Decode"), Ok(Object::Array(a)) if a.first().and_then(|v| v.as_float().ok()) == Some(1.0));
        for v in &mut pixels {
            *v = if (*v == 0) != flipped { 0 } else { 255 };
        }
    }
    // /Decode can remap each channel, most often to store a negative.
    if !image_mask && !indexed {
        decode(doc, stream, space.components() as usize, &mut pixels);
    }
    let rgb_or_gray = space.expand(&pixels)?;
    let alpha = soft_mask(doc, stream, width, height);
    let (w, h) = (width as u32, height as u32);
    let image = match (rgb_or_gray, alpha) {
        (Expanded::Gray(g), None) => DynamicImage::ImageLuma8(GrayImage::from_raw(w, h, g)?),
        (Expanded::Gray(g), Some(a)) => DynamicImage::ImageLumaA8(GrayAlphaImage::from_raw(
            w,
            h,
            g.iter().zip(&a).flat_map(|(g, a)| [*g, *a]).collect(),
        )?),
        (Expanded::Rgb(c), None) => DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, c)?),
        (Expanded::Rgb(c), Some(a)) => DynamicImage::ImageRgba8(RgbaImage::from_raw(
            w,
            h,
            c.as_chunks::<3>()
                .0
                .iter()
                .zip(&a)
                .flat_map(|(c, a)| [c[0], c[1], c[2], *a])
                .collect(),
        )?),
    };
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(Picture { ext: "png", bytes })
}

fn decode(doc: &Document, stream: &Stream, components: usize, pixels: &mut [u8]) {
    let Some(ranges) = stream
        .dict
        .get_deref(b"Decode", doc)
        .ok()
        .and_then(|o| o.as_array().ok())
        .and_then(|a| {
            a.iter()
                .map(|v| v.as_float().ok())
                .collect::<Option<Vec<f32>>>()
        })
        .filter(|a| a.len() == components * 2)
    else {
        return;
    };
    for (i, v) in pixels.iter_mut().enumerate() {
        let c = i % components;
        let (low, high) = (ranges[c * 2], ranges[c * 2 + 1]);
        *v = ((low + f32::from(*v) / 255.0 * (high - low)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
}

/// The picture's transparency, resized to the picture when its mask is stored
/// at another size.
fn soft_mask(doc: &Document, stream: &Stream, width: u64, height: u64) -> Option<Vec<u8>> {
    let id = stream.dict.get(b"SMask").ok()?.as_reference().ok()?;
    let mask = doc.get_object(id).ok()?.as_stream().ok()?;
    let (w, h) = (int(doc, mask, b"Width")?, int(doc, mask, b"Height")?);
    if w == 0 || h == 0 || w.checked_mul(h)? > MAX_PIXELS {
        return None;
    }
    let values = if matches!(filters(mask).last().map(Vec::as_slice), Some(b"DCTDecode")) {
        let jpeg =
            image::load_from_memory_with_format(&undo_outer(mask, true)?, image::ImageFormat::Jpeg)
                .ok()?;
        if (u64::from(jpeg.width()), u64::from(jpeg.height())) != (w, h) {
            return None;
        }
        jpeg.into_luma8().into_raw()
    } else {
        let bits = int(doc, mask, b"BitsPerComponent")?;
        samples(&undo_outer(mask, false)?, w, h, bits, 1, true)?
    };
    if (w, h) == (width, height) {
        return Some(values);
    }
    let values = GrayImage::from_raw(w as u32, h as u32, values)?;
    Some(
        image::imageops::resize(
            &values,
            width as u32,
            height as u32,
            image::imageops::FilterType::Triangle,
        )
        .into_raw(),
    )
}

/// A PNG of a JPEG picture combined with its transparency mask. `None` when it
/// has no mask or uses colours the JPEG reader can't show faithfully.
fn with_mask(doc: &Document, stream: &Stream, jpeg: &[u8]) -> Option<Vec<u8>> {
    stream.dict.get(b"SMask").ok()?;
    let width = int(doc, stream, b"Width")?;
    let height = int(doc, stream, b"Height")?;
    if width.checked_mul(height)? > MAX_PIXELS {
        return None;
    }
    let colour = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).ok()?;
    if (u64::from(colour.width()), u64::from(colour.height())) != (width, height) {
        return None;
    }
    let alpha = soft_mask(doc, stream, width, height)?;
    let mut image = colour.into_rgba8();
    for (pixel, a) in image.pixels_mut().zip(alpha) {
        pixel[3] = a;
    }
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(bytes)
}

/// Unpacks rows of `bits`-per-sample data into one byte per sample. `scale`
/// stretches low depths to 0–255; palette positions are left as they are.
fn samples(
    data: &[u8],
    width: u64,
    height: u64,
    bits: u64,
    components: u64,
    scale: bool,
) -> Option<Vec<u8>> {
    if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
        return None;
    }
    let per_row = width * components;
    let row_bytes = (per_row * bits).div_ceil(8) as usize;
    if data.len() < row_bytes * height as usize {
        return None;
    }
    let mut out = Vec::with_capacity((per_row * height) as usize);
    for row in data.chunks_exact(row_bytes).take(height as usize) {
        match bits {
            8 => out.extend_from_slice(&row[..per_row as usize]),
            16 => out.extend(row.as_chunks::<2>().0.iter().map(|p| p[0])),
            _ => {
                let max = (1u16 << bits) - 1;
                for i in 0..per_row {
                    let bit = i * bits;
                    let byte = row[(bit / 8) as usize];
                    let shift = 8 - bits - (bit % 8);
                    let v = (u16::from(byte) >> shift) & max;
                    out.push(if scale { v * 255 / max } else { v } as u8);
                }
            }
        }
    }
    Some(out)
}

enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// Index into an RGB or grey palette.
    Indexed {
        rgb: bool,
        palette: Vec<u8>,
    },
}

enum Expanded {
    Gray(Vec<u8>),
    Rgb(Vec<u8>),
}

impl Space {
    fn components(&self) -> u64 {
        match self {
            Space::Gray | Space::Indexed { .. } => 1,
            Space::Rgb => 3,
            Space::Cmyk => 4,
        }
    }
    fn expand(&self, samples: &[u8]) -> Option<Expanded> {
        Some(match self {
            Space::Gray => Expanded::Gray(samples.to_vec()),
            Space::Rgb => Expanded::Rgb(samples.to_vec()),
            Space::Cmyk => Expanded::Rgb(
                samples
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| {
                        let k = 255 - u16::from(p[3]);
                        [0, 1, 2].map(|i| ((255 - u16::from(p[i])) * k / 255) as u8)
                    })
                    .collect(),
            ),
            Space::Indexed { rgb, palette } => {
                let n = if *rgb { 3 } else { 1 };
                let mut out = Vec::with_capacity(samples.len() * n);
                for &i in samples {
                    let at = usize::from(i) * n;
                    out.extend_from_slice(palette.get(at..at + n)?);
                }
                if *rgb {
                    Expanded::Rgb(out)
                } else {
                    Expanded::Gray(out)
                }
            }
        })
    }
}

/// The colour spaces whose pictures can be saved with their real colours.
fn space(doc: &Document, object: &Object) -> Option<Space> {
    let (_, object) = doc.dereference(object).ok()?;
    match object {
        Object::Name(n) => match n.as_slice() {
            b"DeviceGray" | b"G" | b"CalGray" => Some(Space::Gray),
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(Space::Rgb),
            b"DeviceCMYK" | b"CMYK" => Some(Space::Cmyk),
            _ => None,
        },
        Object::Array(parts) => {
            let kind = parts.first()?.as_name().ok()?;
            match kind {
                b"ICCBased" => {
                    let (_, profile) = doc.dereference(parts.get(1)?).ok()?;
                    let n = profile
                        .as_stream()
                        .ok()?
                        .dict
                        .get(b"N")
                        .ok()?
                        .as_i64()
                        .ok()?;
                    match n {
                        1 => Some(Space::Gray),
                        3 => Some(Space::Rgb),
                        4 => Some(Space::Cmyk),
                        _ => None,
                    }
                }
                b"CalGray" => Some(Space::Gray),
                b"CalRGB" => Some(Space::Rgb),
                b"Indexed" | b"I" => {
                    let rgb = match space(doc, parts.get(1)?)? {
                        Space::Rgb => true,
                        Space::Gray => false,
                        _ => return None,
                    };
                    let (_, table) = doc.dereference(parts.get(3)?).ok()?;
                    let palette = match table {
                        Object::String(bytes, _) => bytes.clone(),
                        Object::Stream(s) => s.decompressed_content_with_limit(1 << 20).ok()?,
                        _ => return None,
                    };
                    Some(Space::Indexed { rgb, palette })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    #[test]
    fn saves_jpeg_as_is_and_raw_rgb_as_png_with_alpha() {
        let mut doc = Document::with_version("1.7");
        let jpeg = b"\xFF\xD8\xFF\xE0fake-jpeg\xFF\xD9".to_vec();
        doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" },
            jpeg.clone(),
        ));
        let mask = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
            vec![255, 0],
        ));
        let mut rgb = Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "SMask" => mask },
            vec![255, 0, 0, 0, 0, 255],
        );
        rgb.compress().unwrap();
        doc.add_object(rgb);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let (found, skipped) = pictures(&bytes).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(found.len(), 2, "the soft mask is not a picture of its own");
        assert_eq!(found[0].ext, "jpg");
        assert_eq!(found[0].bytes, jpeg);
        assert_eq!(found[1].ext, "png");
        let png = image::load_from_memory(&found[1].bytes).unwrap().to_rgba8();
        assert_eq!(png.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(png.get_pixel(1, 0).0, [0, 0, 255, 0]);
    }

    #[test]
    fn unpacks_low_bit_depths() {
        assert_eq!(
            samples(&[0b1010_0000], 4, 1, 1, 1, true).unwrap(),
            [255, 0, 255, 0]
        );
        assert_eq!(samples(&[0b1100_0000], 2, 1, 2, 1, true).unwrap(), [255, 0]);
    }

    #[test]
    fn keeps_palette_positions_and_resizes_masks() {
        let mut doc = Document::with_version("1.7");
        let mask = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 },
            vec![128],
        ));
        let palette = Object::string_literal(vec![10u8, 20, 30, 200, 100, 50]);
        doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
            "ColorSpace" => vec!["Indexed".into(), "DeviceRGB".into(), 1.into(), palette],
            "BitsPerComponent" => 4, "SMask" => mask },
            vec![0x10],
        ));
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let (found, skipped) = pictures(&bytes).unwrap();
        assert_eq!(skipped, 0);
        let png = image::load_from_memory(&found[0].bytes).unwrap().to_rgba8();
        assert_eq!(png.get_pixel(0, 0).0, [200, 100, 50, 128]);
        assert_eq!(png.get_pixel(1, 0).0, [10, 20, 30, 128]);
    }
}
