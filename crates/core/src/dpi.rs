//! Print resolution (pixels per inch) written into JPEG and PNG headers.
//! Pixels are never resampled: DPI only tells printers and layout software how
//! large to print the image.
use crate::{Error, Format};

pub const MIN_DPI: u16 = 1;
pub const MAX_DPI: u16 = 10_000;

/// Sets the resolution of an encoded JPEG or PNG. Other formats are refused
/// earlier, when options are validated.
pub(crate) fn apply(bytes: Vec<u8>, format: Format, dpi: u16) -> Result<Vec<u8>, Error> {
    match format {
        Format::Jpeg => jpeg(bytes, dpi),
        Format::Png => png(bytes, dpi),
        _ => Err(Error::InvalidOptions(
            "Print resolution can be set on JPEG and PNG files.".into(),
        )),
    }
}

/// Reads the resolution of a JPEG (JFIF) or PNG (pHYs) file, if it states one in inches
/// or metres.
pub fn read(bytes: &[u8]) -> Option<(f32, f32)> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff, 0xe0]) && bytes.get(6..11) == Some(b"JFIF\0") {
        let x = u16::from_be_bytes([*bytes.get(14)?, *bytes.get(15)?]) as f32;
        let y = u16::from_be_bytes([*bytes.get(16)?, *bytes.get(17)?]) as f32;
        return match bytes.get(13)? {
            1 => Some((x, y)),
            2 => Some((x * 2.54, y * 2.54)),
            _ => None,
        };
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut at = 8;
        while at + 12 <= bytes.len() {
            let length = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
            let kind = &bytes[at + 4..at + 8];
            if kind == b"pHYs" && length == 9 && at + 17 <= bytes.len() {
                let x = u32::from_be_bytes(bytes[at + 8..at + 12].try_into().ok()?) as f32;
                let y = u32::from_be_bytes(bytes[at + 12..at + 16].try_into().ok()?) as f32;
                return (bytes[at + 16] == 1).then_some((x * 0.0254, y * 0.0254));
            }
            if kind == b"IDAT" {
                return None;
            }
            at = at.checked_add(12 + length)?;
        }
    }
    None
}

fn jpeg(mut bytes: Vec<u8>, dpi: u16) -> Result<Vec<u8>, Error> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return Err(Error::InvalidOutput);
    }
    let [hi, lo] = dpi.to_be_bytes();
    if bytes.get(2..4) == Some(&[0xff, 0xe0])
        && bytes.get(6..11) == Some(b"JFIF\0")
        && bytes.len() > 18
    {
        bytes[13] = 1;
        bytes[14..18].copy_from_slice(&[hi, lo, hi, lo]);
        return Ok(bytes);
    }
    // No JFIF header: add one directly after the start-of-image marker.
    let app0 = [
        0xff, 0xe0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x01, hi, lo, hi, lo,
        0x00, 0x00,
    ];
    bytes.splice(2..2, app0);
    Ok(bytes)
}

fn png(bytes: Vec<u8>, dpi: u16) -> Result<Vec<u8>, Error> {
    const IHDR_END: usize = 8 + 25;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.get(12..16) != Some(b"IHDR")
        || bytes.len() < IHDR_END
    {
        return Err(Error::InvalidOutput);
    }
    let per_metre = (f64::from(dpi) / 0.0254).round() as u32;
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    let start = chunk.len();
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.push(1);
    let crc = crc32(&chunk[start..]);
    chunk.extend_from_slice(&crc.to_be_bytes());
    // Copy every chunk, dropping an existing pHYs and inserting ours after IHDR.
    let mut out = Vec::with_capacity(bytes.len() + 21);
    out.extend_from_slice(&bytes[..IHDR_END]);
    out.extend_from_slice(&chunk);
    let mut at = IHDR_END;
    while at < bytes.len() {
        let length = bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize)
            .ok_or(Error::InvalidOutput)?;
        let end = at
            .checked_add(12 + length)
            .filter(|&e| e <= bytes.len())
            .ok_or(Error::InvalidOutput)?;
        if &bytes[at + 4..at + 8] != b"pHYs" {
            out.extend_from_slice(&bytes[at..end]);
        }
        at = end;
    }
    Ok(out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, RgbImage};

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        RgbImage::from_fn(17, 9, |x, y| image::Rgb([x as u8 * 10, y as u8 * 20, 90]))
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn png_gains_a_valid_phys_chunk_and_keeps_pixels() {
        let before = encoded(image::ImageFormat::Png);
        let after = apply(before.clone(), Format::Png, 300).unwrap();
        let (x, y) = read(&after).unwrap();
        assert!((x - 300.).abs() < 0.1 && (y - 300.).abs() < 0.1);
        let a = image::load_from_memory(&before).unwrap();
        let b = image::load_from_memory(&after).unwrap();
        assert_eq!(a.to_rgb8(), b.to_rgb8());
        // Applying twice keeps a single pHYs chunk.
        let twice = apply(after.clone(), Format::Png, 72).unwrap();
        assert_eq!(twice.len(), after.len());
        assert!((read(&twice).unwrap().0 - 72.).abs() < 0.1);
        // The png crate checks chunk CRCs while decoding.
        image::load_from_memory(&twice).unwrap();
    }

    #[test]
    fn jpeg_density_is_written_in_inches() {
        let before = encoded(image::ImageFormat::Jpeg);
        let after = apply(before.clone(), Format::Jpeg, 600).unwrap();
        assert_eq!(read(&after), Some((600., 600.)));
        let a = image::load_from_memory(&before).unwrap();
        let b = image::load_from_memory(&after).unwrap();
        assert_eq!(a.to_rgb8(), b.to_rgb8());
    }

    #[test]
    fn jpeg_without_jfif_gets_one() {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .write_image(&[200; 12], 2, 2, image::ExtendedColorType::Rgb8)
            .unwrap();
        // Strip the APP0 segment the encoder wrote, if any.
        if bytes[2..4] == [0xff, 0xe0] {
            let length = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
            bytes.drain(2..4 + length);
        }
        let after = apply(bytes, Format::Jpeg, 150).unwrap();
        assert_eq!(read(&after), Some((150., 150.)));
        image::load_from_memory(&after).unwrap();
    }

    #[test]
    fn other_formats_and_damaged_bytes_are_refused() {
        assert!(apply(vec![1, 2, 3], Format::Png, 72).is_err());
        assert!(apply(vec![1, 2, 3], Format::Jpeg, 72).is_err());
        assert!(apply(encoded(image::ImageFormat::Png), Format::Webp, 72).is_err());
    }
}
