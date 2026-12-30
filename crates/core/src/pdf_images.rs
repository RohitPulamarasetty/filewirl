//! Lossy picture compression inside PDFs.
//!
//! Only plain 8-bit grey and RGB pictures are re-saved: JPEG, Flate-compressed
//! and uncompressed ones. Masks, colour-keyed, CMYK, indexed and specially
//! decoded pictures are left exactly as they are. A picture is replaced only
//! when the new JPEG is clearly smaller.
use crate::{Cancellation, Error, PdfImageQuality};
use image::{DynamicImage, GrayImage, ImageReader, RgbImage, codecs::jpeg::JpegEncoder};
use lopdf::{Document, Object, ObjectId, Stream};
use std::io::Cursor;

/// Pictures with more pixels than this are left alone to bound memory.
const MAX_PIXELS: u64 = crate::MAX_PIXELS;
/// Pictures smaller than this (in stored bytes) aren't worth re-saving.
const MIN_BYTES: usize = 8 * 1024;

pub(crate) fn validate(quality: &PdfImageQuality) -> Result<(), Error> {
    if !(20..=95).contains(&quality.quality) || !(256..=10_000).contains(&quality.max_edge) {
        return Err(Error::InvalidOptions(
            "Picture quality must be 20–95 and the longest side 256–10000 pixels.".into(),
        ));
    }
    Ok(())
}

/// Number of colour channels for a colour space the encoder can keep, or `None`.
fn channels(doc: &Document, space: &Object) -> Option<u8> {
    let (_, space) = doc.dereference(space).ok()?;
    match space {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" => Some(1),
            b"DeviceRGB" => Some(3),
            _ => None,
        },
        Object::Array(items) if items.len() == 2 => {
            if items[0].as_name().ok()? != b"ICCBased" {
                return None;
            }
            let (_, profile) = doc.dereference(&items[1]).ok()?;
            let n = profile
                .as_stream()
                .ok()?
                .dict
                .get(b"N")
                .ok()?
                .as_i64()
                .ok()?;
            matches!(n, 1 | 3).then_some(n as u8)
        }
        _ => None,
    }
}

fn integer(doc: &Document, stream: &Stream, key: &[u8]) -> Option<i64> {
    let value = stream.dict.get(key).ok()?;
    doc.dereference(value).ok()?.1.as_i64().ok()
}

/// Decodes a picture the encoder can re-save, or `None` to leave it alone.
fn decode(doc: &Document, stream: &Stream) -> Option<DynamicImage> {
    let dict = &stream.dict;
    if dict.get(b"Subtype").and_then(Object::as_name).ok()? != b"Image"
        || dict
            .get(b"ImageMask")
            .and_then(Object::as_bool)
            .unwrap_or(false)
        || dict.has(b"Decode")
        || dict.has(b"Mask")
        || dict.has(b"Alternates")
        || stream.content.len() < MIN_BYTES
    {
        return None;
    }
    let n = channels(doc, dict.get(b"ColorSpace").ok()?)?;
    let width = u32::try_from(integer(doc, stream, b"Width")?).ok()?;
    let height = u32::try_from(integer(doc, stream, b"Height")?).ok()?;
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let filters: Vec<&[u8]> = match dict.get(b"Filter").ok() {
        None => Vec::new(),
        Some(Object::Name(name)) => vec![name.as_slice()],
        Some(Object::Array(items)) => items
            .iter()
            .map(|f| f.as_name().ok())
            .collect::<Option<_>>()?,
        Some(_) => return None,
    };
    let image = match filters.as_slice() {
        [b"DCTDecode"] => {
            let mut reader = ImageReader::with_format(
                Cursor::new(stream.content.as_slice()),
                image::ImageFormat::Jpeg,
            );
            reader.no_limits();
            let image = reader.decode().ok()?;
            // CMYK and other unusual JPEGs decode to a different layout.
            let expected = if n == 1 {
                image::ColorType::L8
            } else {
                image::ColorType::Rgb8
            };
            if image.color() != expected || image.width() != width || image.height() != height {
                return None;
            }
            image
        }
        [] | [b"FlateDecode"] => {
            if integer(doc, stream, b"BitsPerComponent")? != 8 {
                return None;
            }
            let size = u64::from(width) * u64::from(height) * u64::from(n);
            let raw = if filters.is_empty() {
                stream.content.clone()
            } else {
                stream
                    // PNG predictors add one filter byte per row before
                    // they are removed.
                    .decompressed_content_with_limit(
                        usize::try_from(size + u64::from(height) + 1).ok()?,
                    )
                    .ok()?
            };
            if raw.len() as u64 != size {
                return None;
            }
            if flat(&raw, n) {
                return None;
            }
            if n == 1 {
                DynamicImage::ImageLuma8(GrayImage::from_raw(width, height, raw)?)
            } else {
                DynamicImage::ImageRgb8(RgbImage::from_raw(width, height, raw)?)
            }
        }
        _ => return None,
    };
    Some(image)
}

/// Whether a losslessly stored picture is a chart, a screenshot or line art:
/// few shades, in even areas. JPEG would smudge its edges and rarely save much.
/// A grey photo also has few shades, 256 at most, however it is stored.
fn flat(raw: &[u8], channels: u8) -> bool {
    let mut shades = std::collections::HashSet::new();
    let (mut grey, mut same, mut before) = (true, 0, None);
    for pixel in raw.chunks_exact(usize::from(channels)) {
        if before == Some(pixel) {
            same += 1;
            continue;
        }
        before = Some(pixel);
        grey &= pixel.iter().all(|v| *v == pixel[0]);
        shades.insert(pixel);
        if shades.len() > if grey { 16 } else { 256 } {
            return false;
        }
    }
    same * 2 >= raw.len() / usize::from(channels)
}

fn encode(image: DynamicImage, settings: &PdfImageQuality) -> Option<(Vec<u8>, u32, u32)> {
    let edge = image.width().max(image.height());
    let image = if edge > settings.max_edge {
        let scale = f64::from(settings.max_edge) / f64::from(edge);
        let w = ((f64::from(image.width()) * scale).round() as u32).max(1);
        let h = ((f64::from(image.height()) * scale).round() as u32).max(1);
        image.resize_exact(w, h, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, settings.quality)
        .encode_image(&image)
        .ok()?;
    Some((bytes, image.width(), image.height()))
}

/// Re-saves eligible pictures in place and returns how many changed.
pub(crate) fn recompress(
    doc: &mut Document,
    settings: &PdfImageQuality,
    cancel: &Cancellation,
) -> Result<u32, Error> {
    // Transparency masks stay lossless; JPEG edges would show as halos.
    let masks: std::collections::HashSet<ObjectId> = doc
        .objects
        .values()
        .filter_map(|o| {
            o.as_stream()
                .ok()?
                .dict
                .get(b"SMask")
                .ok()?
                .as_reference()
                .ok()
        })
        .collect();
    let ids: Vec<ObjectId> = doc
        .objects
        .iter()
        .filter(|(id, o)| {
            !masks.contains(id) && {
                o.as_stream().is_ok_and(|s| {
                    s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image")
                })
            }
        })
        .map(|(id, _)| *id)
        .collect();
    let mut changed = 0;
    for id in ids {
        cancel.check()?;
        let Some(image) = doc
            .get_object(id)
            .ok()
            .and_then(|o| o.as_stream().ok())
            .and_then(|s| decode(doc, s))
        else {
            continue;
        };
        let Some((bytes, width, height)) = encode(image, settings) else {
            continue;
        };
        let Ok(Object::Stream(stream)) = doc.get_object_mut(id) else {
            continue;
        };
        if bytes.len() * 10 > stream.content.len() * 9 {
            continue;
        }
        stream.dict.set("Filter", "DCTDecode");
        stream.dict.remove(b"DecodeParms");
        stream.dict.set("Width", i64::from(width));
        stream.dict.set("Height", i64::from(height));
        stream.dict.set("BitsPerComponent", 8);
        stream.set_content(bytes);
        // The JPEG is final; whole-file compression must not wrap it again.
        stream.allows_compression = false;
        changed += 1;
    }
    Ok(changed)
}

/// Full name for an inline-image abbreviation, as listed in ISO 32000-1 8.9.7.
fn inline_key(key: &[u8]) -> &[u8] {
    match key {
        b"W" => b"Width",
        b"H" => b"Height",
        b"BPC" => b"BitsPerComponent",
        b"CS" => b"ColorSpace",
        b"D" => b"Decode",
        b"DP" => b"DecodeParms",
        b"F" => b"Filter",
        b"IM" => b"ImageMask",
        b"I" => b"Interpolate",
        other => other,
    }
}

/// Converts an inline picture's dictionary, or `None` if it isn't a plain
/// grey or RGB picture with a filter this module understands.
fn inline_dictionary(inline: &lopdf::Dictionary) -> Option<lopdf::Dictionary> {
    let mut dict = lopdf::Dictionary::new();
    for (key, value) in inline.iter() {
        let key = inline_key(key);
        let value = match (key, value) {
            (b"ColorSpace", Object::Name(name)) => Object::Name(match name.as_slice() {
                b"G" | b"DeviceGray" => b"DeviceGray".to_vec(),
                b"RGB" | b"DeviceRGB" => b"DeviceRGB".to_vec(),
                _ => return None,
            }),
            (b"ColorSpace", _) => return None,
            (b"Filter", Object::Name(name)) => Object::Name(match name.as_slice() {
                b"Fl" | b"FlateDecode" => b"FlateDecode".to_vec(),
                b"DCT" | b"DCTDecode" => b"DCTDecode".to_vec(),
                _ => return None,
            }),
            (b"Filter", _) => return None,
            _ => value.clone(),
        };
        dict.set(key.to_vec(), value);
    }
    dict.has(b"ColorSpace").then_some(())?;
    dict.set("Type", "XObject");
    dict.set("Subtype", "Image");
    Some(dict)
}

/// The page's whole content, or `None` if any part can't be read.
fn page_content(doc: &Document, page: ObjectId) -> Option<Vec<u8>> {
    let contents = doc.get_dictionary(page).ok()?.get(b"Contents").ok()?;
    let parts = match doc.dereference(contents).ok()?.1 {
        Object::Array(items) => items.clone(),
        _ => vec![contents.clone()],
    };
    let mut bytes = Vec::new();
    for part in &parts {
        let stream = doc.dereference(part).ok()?.1.as_stream().ok()?;
        let data = if stream.dict.has(b"Filter") {
            stream
                .decompressed_content_with_limit(64 * 1024 * 1024)
                .ok()?
        } else {
            stream.content.clone()
        };
        bytes.extend_from_slice(&data);
        bytes.push(b'\n');
    }
    Some(bytes)
}

/// Moves large inline pictures out of page content into picture objects drawn
/// the same way, so they can be re-saved. Pages whose content can't be fully
/// read are left alone. Returns how many pictures moved.
pub(crate) fn externalize_inline(doc: &mut Document, cancel: &Cancellation) -> Result<u32, Error> {
    use lopdf::content::{Content, Operation};
    let mut moved = 0;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for page in pages {
        cancel.check()?;
        let Some(bytes) = page_content(doc, page) else {
            continue;
        };
        if !bytes.windows(2).any(|w| w == b"BI") {
            continue;
        }
        let Ok(mut content) = Content::decode(&bytes) else {
            continue;
        };
        let inline = |op: &Operation| op.operator == "BI";
        // A picture the parser had to skip has no operand; rewriting the page
        // would lose it.
        if content
            .operations
            .iter()
            .any(|op| inline(op) && !matches!(op.operands.as_slice(), [Object::Stream(_)]))
        {
            continue;
        }
        let mut added = Vec::new();
        for op in content.operations.iter_mut().filter(|op| inline(op)) {
            let Some(Object::Stream(image)) = op.operands.first() else {
                continue;
            };
            if image.content.len() < MIN_BYTES {
                continue;
            }
            let Some(dict) = inline_dictionary(&image.dict) else {
                continue;
            };
            let name = format!("FwInline{}", added.len() + 1);
            let id = doc.add_object(Stream::new(dict, image.content.clone()));
            added.push((name.clone(), id));
            *op = Operation::new("Do", vec![Object::Name(name.into_bytes())]);
        }
        if added.is_empty() {
            continue;
        }
        let Ok(encoded) = content.encode() else {
            continue;
        };
        // Give the page its own resources so shared ones stay untouched.
        let resources = doc
            .get_dictionary(page)
            .ok()
            .and_then(|p| p.get(b"Resources").ok())
            .and_then(|r| doc.dereference(r).ok())
            .and_then(|(_, r)| r.as_dict().ok().cloned());
        let Some(mut resources) = resources else {
            continue;
        };
        let mut xobjects = resources
            .get(b"XObject")
            .ok()
            .and_then(|x| doc.dereference(x).ok())
            .and_then(|(_, x)| x.as_dict().ok().cloned())
            .unwrap_or_default();
        for (name, id) in &added {
            xobjects.set(name.as_bytes().to_vec(), *id);
        }
        resources.set("XObject", xobjects);
        let contents = doc.add_object(Stream::new(lopdf::Dictionary::new(), encoded));
        let Ok(dict) = doc.get_object_mut(page).and_then(Object::as_dict_mut) else {
            continue;
        };
        dict.set("Resources", resources);
        dict.set("Contents", contents);
        moved += added.len() as u32;
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grey_photo_is_not_taken_for_a_chart() {
        // A photo's shades, stored as grey and as colour.
        let grey: Vec<u8> = (0..4000u32).map(|i| (i * 97 % 251) as u8).collect();
        let colour: Vec<u8> = grey.iter().flat_map(|v| [*v; 3]).collect();
        assert!(!flat(&grey, 1) && !flat(&colour, 3));
        // Two colours, but never two alike side by side: a dithered photo.
        let two = [[250, 20, 20], [20, 20, 250]];
        let dithered: Vec<u8> = (0..4000).flat_map(|i| two[i % 2]).collect();
        assert!(!flat(&dithered, 3));
        let chart: Vec<u8> = (0..4000).flat_map(|i| two[i / 500 % 2]).collect();
        assert!(flat(&chart, 3));
    }
}
