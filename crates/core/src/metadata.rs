use crate::{
    Cancellation, Error, Format, MetadataField, MetadataGroup, MetadataPolicy, MetadataReport,
};
use exif::{Context, Field, In, Tag, Value};
use std::{collections::HashSet, fmt::Write as _};
const MAX_RAW: usize = 4 * 1024 * 1024;
fn malformed() -> Error {
    Error::InvalidInput("The image metadata is malformed or exceeds its supported bounds.".into())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320_u32.wrapping_mul(crc & 1));
        }
    }
    !crc
}

pub(crate) fn raw(bytes: &[u8], format: Format) -> Result<Option<&[u8]>, Error> {
    let mut found = None;
    fn record<'a>(found: &mut Option<&'a [u8]>, value: &'a [u8]) -> Result<(), Error> {
        if found.is_some() || value.len() > MAX_RAW {
            return Err(malformed());
        }
        *found = Some(value.strip_prefix(b"Exif\0\0").unwrap_or(value));
        Ok(())
    }
    match format {
        Format::Bmp | Format::Gif | Format::Svg => return Ok(None),
        Format::Avif | Format::Jxl | Format::Jp2 | Format::Heif => {
            return crate::modern::exif(bytes, format);
        }
        Format::Ico => {
            let directory = crate::ico::directory(bytes)?;
            let entry = &directory.entries[directory.selected];
            return if entry.png {
                raw(entry.data, Format::Png)
            } else {
                Ok(None)
            };
        }
        Format::Tiff if crate::tiff_in::is_big(bytes) => {
            return Err(Error::InvalidInput(
                "The details in a BigTIFF file can't be read. Turn off keeping details to convert it."
                    .into(),
            ));
        }
        Format::Tiff => return Ok(Some(bytes)),
        Format::Png => {
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(malformed());
            }
            let mut at = 8usize;
            while at + 12 <= bytes.len() {
                let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
                let end = at
                    .checked_add(12)
                    .and_then(|v| v.checked_add(size))
                    .filter(|v| *v <= bytes.len())
                    .ok_or_else(malformed)?;
                if &bytes[at + 4..at + 8] == b"eXIf" {
                    record(&mut found, &bytes[at + 8..end - 4])?;
                    if crc32(&bytes[at + 4..end - 4])
                        != u32::from_be_bytes(bytes[end - 4..end].try_into().unwrap())
                    {
                        return Err(malformed());
                    }
                }
                if &bytes[at + 4..at + 8] == b"IEND" {
                    break;
                }
                at = end;
            }
        }
        Format::Webp => {
            if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
                return Err(malformed());
            }
            let extent = (u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize)
                .checked_add(8)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(malformed)?;
            let mut at = 12usize;
            while at + 8 <= extent {
                let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                let end = at
                    .checked_add(8)
                    .and_then(|v| v.checked_add(size))
                    .filter(|v| *v <= extent)
                    .ok_or_else(malformed)?;
                if &bytes[at..at + 4] == b"EXIF" {
                    record(&mut found, &bytes[at + 8..end])?;
                }
                at = end
                    .checked_add(size % 2)
                    .filter(|v| *v <= extent)
                    .ok_or_else(malformed)?;
            }
        }
        Format::Jpeg => {
            if !bytes.starts_with(b"\xff\xd8") {
                return Err(malformed());
            }
            let mut at = 2usize;
            while at < bytes.len() {
                if bytes[at] != 0xff {
                    return Err(malformed());
                }
                while at < bytes.len() && bytes[at] == 0xff {
                    at += 1;
                }
                let marker = *bytes.get(at).ok_or_else(malformed)?;
                at += 1;
                if matches!(marker, 0xda | 0xd9) {
                    break;
                }
                if marker == 1 || (0xd0..=0xd8).contains(&marker) {
                    continue;
                }
                let len = bytes
                    .get(at..at.checked_add(2).ok_or_else(malformed)?)
                    .ok_or_else(malformed)?;
                let size = u16::from_be_bytes(len.try_into().unwrap()) as usize;
                if size < 2 {
                    return Err(malformed());
                }
                let end = at
                    .checked_add(size)
                    .filter(|v| *v <= bytes.len())
                    .ok_or_else(malformed)?;
                let value = &bytes[at + 2..end];
                if marker == 0xe1 && value.starts_with(b"Exif\0\0") {
                    record(&mut found, value)?;
                }
                at = end;
            }
        }
    }
    Ok(found)
}
fn fields(raw: &[u8], cancel: &Cancellation) -> Result<Vec<Field>, Error> {
    let little = match raw.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(malformed()),
    };
    let u16at = |at: usize| -> Result<u16, Error> {
        let value = raw
            .get(at..at.checked_add(2).ok_or_else(malformed)?)
            .ok_or_else(malformed)?
            .try_into()
            .unwrap();
        Ok(if little {
            u16::from_le_bytes(value)
        } else {
            u16::from_be_bytes(value)
        })
    };
    let u32at = |at: usize| -> Result<u32, Error> {
        let value = raw
            .get(at..at.checked_add(4).ok_or_else(malformed)?)
            .ok_or_else(malformed)?
            .try_into()
            .unwrap();
        Ok(if little {
            u32::from_le_bytes(value)
        } else {
            u32::from_be_bytes(value)
        })
    };
    let mut queue = vec![(u32at(4)? as usize, Context::Tiff)];
    let mut seen = HashSet::new();
    let mut entries = 0usize;
    let mut allocation = 0usize;
    while let Some((at, context)) = queue.pop() {
        cancel.check()?;
        if at == 0 {
            continue;
        }
        if at < 8 || !seen.insert(at) || seen.len() > 8 {
            return Err(malformed());
        }
        let count = usize::from(u16at(at)?);
        entries = entries.checked_add(count).ok_or_else(malformed)?;
        if count > 512 || entries > 1024 {
            return Err(malformed());
        }
        let end = at.checked_add(2 + count * 12).ok_or_else(malformed)?;
        raw.get(at..end + 4).ok_or_else(malformed)?;
        let mut tags = HashSet::new();
        for index in 0..count {
            let entry = at + 2 + index * 12;
            let tag = u16at(entry)?;
            let kind = u16at(entry + 2)?;
            let count = u32at(entry + 4)? as usize;
            if !tags.insert(tag) {
                return Err(malformed());
            }
            let width = match kind {
                1 | 2 | 6 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 11 => 4,
                5 | 10 | 12 => 8,
                _ => 0,
            };
            let size = count.checked_mul(width).ok_or_else(malformed)?;
            // ASCII can split into many separately allocated strings. Account
            // for their vector overhead before asking the parser to allocate.
            let cost = size
                .checked_mul(if kind == 2 { 25 } else { 1 })
                .ok_or_else(malformed)?;
            allocation = allocation.checked_add(cost).ok_or_else(malformed)?;
            if size > MAX_RAW || allocation > 8 * 1024 * 1024 {
                return Err(malformed());
            }
            if size > 4 {
                let offset = u32at(entry + 8)? as usize;
                raw.get(offset..offset.checked_add(size).ok_or_else(malformed)?)
                    .ok_or_else(malformed)?;
            }
            let child = match Tag(context, tag) {
                Tag::ExifIFDPointer => Some(Context::Exif),
                Tag::GPSInfoIFDPointer => Some(Context::Gps),
                Tag::InteropIFDPointer => Some(Context::Interop),
                _ => None,
            };
            if let Some(child) = child {
                if kind != 4 || count != 1 {
                    return Err(malformed());
                }
                let offset = u32at(entry + 8)? as usize;
                // A child pointer of zero is interpreted by the parser as an
                // IFD at the TIFF signature, not as the end of an IFD chain.
                if offset < 8 {
                    return Err(malformed());
                }
                queue.push((offset, child));
            }
        }
        let next = u32at(end)? as usize;
        if next != 0 {
            queue.push((next, Context::Tiff));
        }
    }
    cancel.check()?;
    exif::parse_exif(raw)
        .map(|(fields, _)| fields)
        .map_err(|_| malformed())
}
fn group(tag: Tag) -> Option<MetadataGroup> {
    match tag {
        Tag::Artist | Tag::Copyright | Tag::ImageDescription => Some(MetadataGroup::Authorship),
        Tag::Make
        | Tag::Model
        | Tag::LensMake
        | Tag::LensModel
        | Tag::ExposureTime
        | Tag::FNumber
        | Tag::PhotographicSensitivity
        | Tag::ExposureProgram
        | Tag::ShutterSpeedValue
        | Tag::ApertureValue
        | Tag::ExposureBiasValue
        | Tag::MeteringMode
        | Tag::LightSource
        | Tag::Flash
        | Tag::FocalLength
        | Tag::ExposureMode
        | Tag::WhiteBalance
        | Tag::FocalLengthIn35mmFilm => Some(MetadataGroup::Camera),
        Tag::DateTimeOriginal
        | Tag::DateTimeDigitized
        | Tag::OffsetTimeOriginal
        | Tag::OffsetTimeDigitized
        | Tag::SubSecTimeOriginal
        | Tag::SubSecTimeDigitized => Some(MetadataGroup::CaptureTime),
        Tag(Context::Gps, 0..=31) => Some(MetadataGroup::Location),
        _ => None,
    }
}
fn enabled(group: MetadataGroup, policy: &MetadataPolicy) -> bool {
    match group {
        MetadataGroup::Authorship => policy.authorship,
        MetadataGroup::Camera => policy.camera,
        MetadataGroup::CaptureTime => policy.capture_time,
        MetadataGroup::Location => policy.location,
    }
}
struct DisplayValue(String);
impl std::fmt::Write for DisplayValue {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        for c in value.chars() {
            if self.0.len() + c.len_utf8() > 256 {
                return Err(std::fmt::Error);
            }
            if !c.is_control() {
                self.0.push(c);
            }
        }
        Ok(())
    }
}
pub(crate) fn report(
    bytes: &[u8],
    format: Format,
    icc: bool,
    cancel: &Cancellation,
) -> Result<MetadataReport, Error> {
    let fields = raw(bytes, format)?
        .map(|raw| fields(raw, cancel))
        .transpose()?
        .unwrap_or_default();
    let has_gps = fields.iter().any(|f| f.tag.context() == Context::Gps);
    let total_fields = fields.len() as u32;
    let mut rows = Vec::new();
    for field in fields.into_iter().take(256) {
        cancel.check()?;
        let mut display = DisplayValue(String::new());
        let value_truncated = match &field.value {
            Value::Undefined(value, _) if value.len() > 32 => {
                write!(display, "Binary data ({} bytes)", value.len())
            }
            _ => write!(display, "{}", field.display_value()),
        }
        .is_err();
        if value_truncated {
            display.0.push('…');
        }
        rows.push(MetadataField {
            value_truncated,
            id: format!(
                "{:?}:{:04X}:{}",
                field.tag.context(),
                field.tag.number(),
                field.ifd_num.index()
            ),
            name: field.tag.to_string(),
            value: display.0,
            group: group(field.tag),
            ifd: field.ifd_num.index(),
        });
    }
    Ok(MetadataReport {
        fields: rows,
        total_fields,
        has_gps,
        has_icc_profile: icc,
        truncated: total_fields > 256,
    })
}
pub(crate) struct Packet {
    pub bytes: Vec<u8>,
    pub retained: Vec<String>,
    /// Some chosen details could not be written.
    pub partial: bool,
}
pub(crate) fn selected(
    bytes: &[u8],
    format: Format,
    policy: &MetadataPolicy,
    cancel: &Cancellation,
) -> Result<Option<Packet>, Error> {
    if !policy.any() {
        return Ok(None);
    }
    let Some(raw) = raw(bytes, format)? else {
        return Ok(None);
    };
    let fields = fields(raw, cancel)?;
    let mut keep = Vec::new();
    let mut partial = false;
    for field in fields.into_iter().filter(|field| {
        field.ifd_num == In::PRIMARY && group(field.tag).is_some_and(|g| enabled(g, policy))
    }) {
        let valid = match &field.value {
            Value::Ascii(values) => {
                values.len() <= 8 && values.iter().map(Vec::len).sum::<usize>() <= 4096
            }
            Value::Byte(values) | Value::Undefined(values, _) => values.len() <= 4096,
            Value::Short(values) => values.len() <= 32,
            Value::Long(values) => values.len() <= 32,
            Value::Rational(values) => values.len() <= 32 && values.iter().all(|v| v.denom != 0),
            Value::SRational(values) => values.len() <= 32 && values.iter().all(|v| v.denom != 0),
            _ => false,
        };
        if !valid {
            partial = true;
            continue;
        }
        keep.push(field);
    }
    if keep.is_empty() && !partial {
        return Ok(None);
    }
    keep.sort_by_key(|field| field.tag);
    let retained = keep.iter().map(|field| field.tag.to_string()).collect();
    keep.push(Field {
        tag: Tag::Orientation,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![1]),
    });
    let mut writer = exif::experimental::Writer::new();
    for field in &keep {
        writer.push_field(field);
    }
    let mut buffer = crate::codec::BoundedBytes::with_limit(60 * 1024);
    writer.write(&mut buffer, true).map_err(|_| {
        Error::InvalidOptions("Selected metadata exceeds the supported EXIF output size.".into())
    })?;
    Ok(Some(Packet {
        bytes: buffer.into_inner(),
        retained,
        partial,
    }))
}
pub(crate) fn write_tiff(
    img: &image::DynamicImage,
    icc: Option<&[u8]>,
    packet: &[u8],
    buffer: &mut crate::codec::BoundedBytes,
) -> Result<(), Error> {
    let channels = img.color().channel_count();
    let short = |tag, value| Field {
        tag,
        ifd_num: In::PRIMARY,
        value: Value::Short(vec![value]),
    };
    let long = |tag, value| Field {
        tag,
        ifd_num: In::PRIMARY,
        value: Value::Long(vec![value]),
    };
    let mut fields = vec![
        long(Tag::ImageWidth, img.width()),
        long(Tag::ImageLength, img.height()),
        Field {
            tag: Tag::BitsPerSample,
            ifd_num: In::PRIMARY,
            value: Value::Short(vec![8; usize::from(channels)]),
        },
        short(Tag::Compression, 1),
        short(
            Tag::PhotometricInterpretation,
            if channels == 1 { 1 } else { 2 },
        ),
        short(Tag::SamplesPerPixel, u16::from(channels)),
        long(Tag::RowsPerStrip, img.height()),
        short(Tag::PlanarConfiguration, 1),
    ];
    if channels == 4 {
        fields.push(short(Tag(Context::Tiff, 338), 2));
    }
    if let Some(icc) = icc {
        fields.push(Field {
            tag: Tag(Context::Tiff, 34675),
            ifd_num: In::PRIMARY,
            value: Value::Undefined(icc.to_vec(), 0),
        });
    }
    fields.extend(
        exif::parse_exif(packet)
            .map_err(|_| Error::InvalidOutput)?
            .0,
    );
    let strips = [img.as_bytes()];
    let mut writer = exif::experimental::Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    writer.set_strips(&strips, In::PRIMARY);
    writer.write(buffer, true).map_err(|_| Error::InvalidOutput)
}
pub(crate) fn validate_output(
    bytes: &[u8],
    format: Format,
    policy: &MetadataPolicy,
    expected: Option<&Packet>,
    cancel: &Cancellation,
) -> Result<(), Error> {
    if format != Format::Tiff {
        if raw(bytes, format)? != expected.map(|packet| packet.bytes.as_slice()) {
            return Err(Error::InvalidOutput);
        }
    } else {
        let output_fields = fields(bytes, cancel)?;
        let expected_tags: HashSet<_> = expected
            .map(|packet| fields(&packet.bytes, cancel))
            .transpose()?
            .unwrap_or_default()
            .into_iter()
            .map(|field| field.tag)
            .collect();
        for field in output_fields {
            let structural = field.tag.context() == Context::Tiff
                && matches!(
                    field.tag.number(),
                    256 | 257
                        | 258
                        | 259
                        | 262
                        | 273
                        | 274
                        | 277
                        | 278
                        | 279
                        | 282
                        | 283
                        | 284
                        | 296
                        | 317
                        | 322
                        | 323
                        | 324
                        | 325
                        | 338
                        | 339
                        | 34675
                );
            if field.ifd_num != In::PRIMARY
                || (!structural && !expected_tags.contains(&field.tag))
                || (field.tag == Tag::Orientation && field.value.get_uint(0) != Some(1))
            {
                return Err(Error::InvalidOutput);
            }
        }
        let actual = selected(bytes, format, policy, cancel)?;
        if actual.as_ref().map(|p| p.bytes.as_slice()) != expected.map(|p| p.bytes.as_slice()) {
            return Err(Error::InvalidOutput);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cyclic_ifds_and_referenced_allocation_bombs_fail_before_value_parsing() {
        let mut cycle = vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x69, 0x87, 4, 0, 1, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0,
            0,
        ];
        assert!(fields(&cycle, &Cancellation::default()).is_err());
        let mut zero_pointer = vec![0; 500_000];
        zero_pointer[..26].copy_from_slice(&cycle);
        zero_pointer[18..22].copy_from_slice(&0u32.to_le_bytes());
        assert!(fields(&zero_pointer, &Cancellation::default()).is_err());
        cycle[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(fields(&cycle, &Cancellation::default()).is_err());
        let payload = 1024 * 1024;
        let mut bomb = vec![0u8; 8 + 2 + 3 * 12 + 4 + payload];
        bomb[..8].copy_from_slice(&[b'I', b'I', 42, 0, 8, 0, 0, 0]);
        bomb[8..10].copy_from_slice(&3u16.to_le_bytes());
        for index in 0..3 {
            let at = 10 + index * 12;
            bomb[at..at + 2].copy_from_slice(&(0xc000 + index as u16).to_le_bytes());
            bomb[at + 2..at + 4].copy_from_slice(&2u16.to_le_bytes());
            bomb[at + 4..at + 8].copy_from_slice(&(payload as u32).to_le_bytes());
            bomb[at + 8..at + 12].copy_from_slice(&50u32.to_le_bytes());
        }
        assert!(fields(&bomb, &Cancellation::default()).is_err());
    }
    #[test]
    fn metadata_writer_limit_applies_to_writes_and_seeks_before_allocation() {
        use std::io::{Seek, SeekFrom, Write};
        let mut buffer = crate::codec::BoundedBytes::with_limit(8);
        buffer.write_all(&[0; 8]).unwrap();
        assert!(buffer.write_all(&[1]).is_err());
        assert!(buffer.seek(SeekFrom::Start(9)).is_err());
        assert_eq!(buffer.into_inner().len(), 8);
    }
}
