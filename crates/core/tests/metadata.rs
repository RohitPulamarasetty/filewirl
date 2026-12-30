use exif::{Context, Field, In, Rational, Tag, Value};
use filewirl_core::{
    Cancellation, Error, Format, MetadataPolicy, Options, Request, convert, inspect_metadata,
};
use image::{ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};
fn ascii(tag: Tag, text: &str) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![text.as_bytes().to_vec()]),
    }
}
fn rational(tag: Tag, values: &[(u32, u32)]) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value: Value::Rational(
            values
                .iter()
                .map(|&(num, denom)| Rational { num, denom })
                .collect(),
        ),
    }
}
fn fixture(path: &Path) -> Vec<u8> {
    let mut fields = vec![
        ascii(Tag::Artist, "Original artist"),
        ascii(Tag::Copyright, "Original copyright"),
        ascii(Tag::ImageDescription, "Original description"),
        ascii(Tag::Make, "Fixture camera"),
        ascii(Tag::Model, "Fixture model"),
        ascii(Tag::DateTimeOriginal, "2020:01:02 03:04:05"),
        ascii(Tag::OffsetTimeOriginal, "+01:00"),
        ascii(Tag::GPSLatitudeRef, "N"),
        ascii(Tag::GPSLongitudeRef, "E"),
        ascii(Tag::GPSDateStamp, "2020:01:02"),
        rational(Tag::GPSLatitude, &[(12, 1), (30, 1), (0, 1)]),
        rational(Tag::GPSLongitude, &[(45, 1), (15, 1), (0, 1)]),
        rational(Tag::ExposureTime, &[(1, 125)]),
        Field {
            tag: Tag::Orientation,
            ifd_num: In::PRIMARY,
            value: Value::Short(vec![6]),
        },
        Field {
            tag: Tag::PixelXDimension,
            ifd_num: In::PRIMARY,
            value: Value::Long(vec![9999]),
        },
        Field {
            tag: Tag::MakerNote,
            ifd_num: In::PRIMARY,
            value: Value::Undefined(b"PRIVATE camera note".to_vec(), 0),
        },
    ];
    fields.push(Field {
        tag: Tag::Artist,
        ifd_num: In::THUMBNAIL,
        value: Value::Ascii(vec![b"Private thumbnail artist".to_vec()]),
    });
    let mut writer = exif::experimental::Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    let mut metadata = Cursor::new(Vec::new());
    writer.write(&mut metadata, true).unwrap();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_exif_metadata(metadata.into_inner()).unwrap();
    encoder
        .set_icc_profile(moxcms::ColorProfile::new_adobe_rgb().encode().unwrap())
        .unwrap();
    let raster = RgbaImage::from_pixel(12, 8, Rgba([20, 40, 60, 77]));
    encoder
        .write_image(raster.as_raw(), 12, 8, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}
fn request(input: &Path, to: Format, metadata: MetadataPolicy) -> Request {
    Request {
        protocol: 1,
        input: input.into(),
        to,
        options: Options {
            metadata,
            width: Some(4),
            ..Options::default()
        },
        output_dir: None,
        watermark_input: None,
    }
}
fn parsed(path: &Path) -> exif::Exif {
    exif::Reader::new()
        .read_from_container(&mut Cursor::new(fs::read(path).unwrap()))
        .unwrap()
}
#[test]
fn inspection_reports_gps_and_profiles_without_changing_input_or_writing_images() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let before = fixture(&input);
    let report = inspect_metadata(&input, &Cancellation::default()).unwrap();
    assert!(report.has_gps && report.has_icc_profile && !report.truncated);
    assert!(
        report
            .fields
            .iter()
            .any(|f| f.name == "Artist" && f.ifd == 0 && f.value.contains("Original artist"))
    );
    assert!(
        report
            .fields
            .iter()
            .any(|f| f.name == "GPSLatitude" && f.group.is_some())
    );
    assert_eq!(fs::read(input).unwrap(), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[test]
fn selective_retention_keeps_only_chosen_primary_fields_and_normalizes_orientation() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let before = fixture(&input);
    for to in [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff] {
        let output = convert(
            &request(
                &input,
                to,
                MetadataPolicy {
                    authorship: true,
                    capture_time: true,
                    ..MetadataPolicy::default()
                },
            ),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!((output.width, output.height), (4, 6));
        assert!(!output.metadata_removed);
        assert!(output.metadata_retained.iter().any(|name| name == "Artist"));
        assert!(output.icc_preserved);
        let fields = parsed(&output.output);
        assert!(fields.get_field(Tag::Artist, In::PRIMARY).is_some());
        assert!(
            fields
                .get_field(Tag::DateTimeOriginal, In::PRIMARY)
                .is_some()
        );
        assert_eq!(
            fields
                .get_field(Tag::Orientation, In::PRIMARY)
                .unwrap()
                .value
                .get_uint(0),
            Some(1)
        );
        for tag in [
            Tag::Make,
            Tag::Model,
            Tag::GPSLatitude,
            Tag::GPSLongitude,
            Tag::GPSDateStamp,
            Tag::MakerNote,
            Tag::PixelXDimension,
        ] {
            assert!(
                fields.get_field(tag, In::PRIMARY).is_none(),
                "{to:?}: {tag:?}"
            );
        }
        assert!(fields.fields().all(|field| field.ifd_num == In::PRIMARY));
        let pixels = image::open(&output.output).unwrap();
        assert_eq!((pixels.width(), pixels.height()), (4, 6));
    }
    assert_eq!(fs::read(input).unwrap(), before);
}
#[test]
fn camera_and_gps_retention_is_explicit_and_round_trips_through_all_exif_encoders() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let before = fixture(&input);
    for to in [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff] {
        let output = convert(
            &request(
                &input,
                to,
                MetadataPolicy {
                    camera: true,
                    location: true,
                    ..MetadataPolicy::default()
                },
            ),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        let fields = parsed(&output.output);
        assert!(fields.get_field(Tag::Artist, In::PRIMARY).is_none());
        assert!(
            fields
                .get_field(Tag::DateTimeOriginal, In::PRIMARY)
                .is_none()
        );
        assert!(fields.get_field(Tag::Make, In::PRIMARY).is_some());
        assert!(fields.get_field(Tag::ExposureTime, In::PRIMARY).is_some());
        assert!(fields.get_field(Tag::GPSLatitude, In::PRIMARY).is_some());
        assert!(fields.get_field(Tag::GPSDateStamp, In::PRIMARY).is_some());
        assert!(fields.get_field(Tag::MakerNote, In::PRIMARY).is_none());
        let report = inspect_metadata(&output.output, &Cancellation::default()).unwrap();
        assert!(report.has_gps && report.has_icc_profile);
    }
    assert_eq!(fs::read(input).unwrap(), before);
}
#[test]
fn default_removal_and_bmp_retention_refusal_preserve_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let before = fixture(&input);
    for to in [Format::Jpeg, Format::Png, Format::Webp, Format::Tiff] {
        let output = convert(
            &request(&input, to, MetadataPolicy::default()),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert!(output.metadata_removed && output.metadata_retained.is_empty());
        let report = inspect_metadata(&output.output, &Cancellation::default()).unwrap();
        assert!(!report.has_gps);
        assert!(report.fields.iter().all(|f| f.group.is_none()));
    }
    let count = fs::read_dir(dir.path()).unwrap().count();
    let error = convert(
        &request(
            &input,
            Format::Bmp,
            MetadataPolicy {
                authorship: true,
                ..MetadataPolicy::default()
            },
        ),
        &Cancellation::default(),
        &|_| {},
    );
    assert!(matches!(error, Err(Error::InvalidOptions(_))));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), count);
    assert_eq!(fs::read(input).unwrap(), before);
}
#[test]
fn metadata_row_and_text_limits_are_reported_without_unbounded_response_values() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("many.png");
    let mut fields: Vec<_> = (0..300)
        .map(|i| Field {
            tag: Tag(Context::Tiff, 0xc000 + i),
            ifd_num: In::PRIMARY,
            value: Value::Long(vec![u32::from(i)]),
        })
        .collect();
    fields.push(ascii(Tag::Artist, &"a".repeat(4096)));
    let mut writer = exif::experimental::Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    let mut packet = Cursor::new(Vec::new());
    writer.write(&mut packet, true).unwrap();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_exif_metadata(packet.into_inner()).unwrap();
    encoder
        .write_image(&[0; 12], 2, 2, image::ExtendedColorType::Rgb8)
        .unwrap();
    fs::write(&input, bytes).unwrap();
    let report = inspect_metadata(&input, &Cancellation::default()).unwrap();
    assert!(report.truncated);
    assert_eq!(report.total_fields, 301);
    assert_eq!(report.fields.len(), 256);
    let artist = report.fields.iter().find(|f| f.name == "Artist").unwrap();
    assert!(artist.value_truncated);
    assert!(artist.value.ends_with('…'));
    assert!(artist.value.len() <= 259);
}
#[test]
fn damaged_exif_is_left_out_with_a_notice() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let mut bytes = fixture(&input);
    let at = bytes.windows(4).position(|value| value == b"eXIf").unwrap();
    let size = u32::from_be_bytes(bytes[at - 4..at].try_into().unwrap()) as usize;
    bytes[at + 4 + size] ^= 1;
    fs::write(&input, &bytes).unwrap();
    assert!(inspect_metadata(&input, &Cancellation::default()).is_err());
    let result = convert(
        &request(
            &input,
            Format::Png,
            MetadataPolicy {
                authorship: true,
                ..MetadataPolicy::default()
            },
        ),
        &Cancellation::default(),
        &|_| {},
    );
    // The picture itself is fine: it is saved without the damaged details.
    let done = result.unwrap();
    assert!(done.metadata_retained.is_empty());
    assert!(done.notices.iter().any(|n| n.contains("damaged")));
    let saved = fs::read(&done.output).unwrap();
    assert!(!saved.windows(4).any(|value| value == b"eXIf"));
    assert_eq!(fs::read(input).unwrap(), bytes);
}

#[test]
fn retained_tiff_metadata_preserves_gray_rgb_and_alpha_samples() {
    let dir = tempfile::tempdir().unwrap();
    let images = [
        image::DynamicImage::ImageLuma8(image::GrayImage::from_pixel(4, 3, image::Luma([80]))),
        image::DynamicImage::ImageLumaA8(image::GrayAlphaImage::from_pixel(
            4,
            3,
            image::LumaA([80, 91]),
        )),
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 3, image::Rgb([20, 40, 60]))),
        image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 3, Rgba([20, 40, 60, 91]))),
    ];
    for (index, raster) in images.into_iter().enumerate() {
        let input = dir.path().join(format!("mode-{index}.png"));
        let field = ascii(Tag::Artist, "Fixture author");
        let mut writer = exif::experimental::Writer::new();
        writer.push_field(&field);
        let mut packet = Cursor::new(Vec::new());
        writer.write(&mut packet, true).unwrap();
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        encoder.set_exif_metadata(packet.into_inner()).unwrap();
        encoder
            .write_image(raster.as_bytes(), 4, 3, raster.color().into())
            .unwrap();
        fs::write(&input, bytes).unwrap();
        let mut req = request(
            &input,
            Format::Tiff,
            MetadataPolicy {
                authorship: true,
                ..MetadataPolicy::default()
            },
        );
        req.options.width = None;
        let output = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
        let decoded = image::open(output.output).unwrap();
        assert_eq!(decoded.to_rgba8(), raster.to_rgba8());
    }
}
#[test]
fn target_jpeg_budget_includes_retained_exif_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    let field = ascii(Tag::Artist, &"a".repeat(4096));
    let mut writer = exif::experimental::Writer::new();
    writer.push_field(&field);
    let mut packet = Cursor::new(Vec::new());
    writer.write(&mut packet, true).unwrap();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_exif_metadata(packet.into_inner()).unwrap();
    encoder
        .write_image(
            &vec![80; 128 * 128 * 3],
            128,
            128,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    fs::write(&input, &bytes).unwrap();
    let mut req = request(
        &input,
        Format::Jpeg,
        MetadataPolicy {
            authorship: true,
            ..MetadataPolicy::default()
        },
    );
    req.options.width = None;
    req.options.target_bytes = Some(2000);
    assert!(convert(&req, &Cancellation::default(), &|_| {}).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    req.options.metadata = MetadataPolicy::default();
    let output = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert!(output.output_bytes <= 2000);
    assert_eq!(fs::read(input).unwrap(), bytes);
}
