use filewirl_core::{
    Cancellation, Error, Format, MetadataPolicy, Options, PngCompression, Request, Stage, convert,
    inspect_metadata,
};
use image::{DynamicImage, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};

fn encode(
    path: &Path,
    effort: PngCompression,
    metadata: MetadataPolicy,
) -> filewirl_core::Completed {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to: Format::Png,
            options: Options {
                png_compression: Some(effort),
                metadata,
                ..Options::default()
            },
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
    .unwrap()
}

#[test]
fn every_effort_preserves_rgb_rgba_gray_and_gray_alpha_samples() {
    let dir = tempfile::tempdir().unwrap();
    let rasters = [
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(83, 57, |x, y| {
            image::Rgb([x as u8, y as u8, (x + y) as u8])
        })),
        DynamicImage::ImageRgba8(RgbaImage::from_fn(83, 57, |x, y| {
            Rgba([x as u8, y as u8, 255, (x * 3) as u8])
        })),
        DynamicImage::ImageLuma8(image::GrayImage::from_fn(83, 57, |x, y| {
            image::Luma([(x + y) as u8])
        })),
        DynamicImage::ImageLumaA8(image::GrayAlphaImage::from_fn(83, 57, |x, y| {
            image::LumaA([(x + y) as u8, (y * 4) as u8])
        })),
    ];
    for (index, raster) in rasters.into_iter().enumerate() {
        let input = dir.path().join(format!("source-{index}.png"));
        raster.save(&input).unwrap();
        let original = fs::read(&input).unwrap();
        let mut previous = Vec::new();
        for effort in [
            PngCompression::Fast,
            PngCompression::Balanced,
            PngCompression::High,
        ] {
            let result = encode(&input, effort, MetadataPolicy::default());
            assert_eq!(result.png_compression, Some(effort));
            assert_eq!(
                result.output_bytes,
                fs::metadata(&result.output).unwrap().len()
            );
            let decoded = image::open(&result.output).unwrap();
            assert_eq!(decoded.color(), raster.color());
            assert_eq!(decoded.as_bytes(), raster.as_bytes());
            assert_eq!(fs::read(&input).unwrap(), original);
            for (path, bytes) in &previous {
                assert_eq!(fs::read(path).unwrap(), *bytes);
            }
            previous.push((result.output.clone(), fs::read(result.output).unwrap()));
        }
    }
}

#[test]
fn higher_effort_has_a_measured_benefit_for_a_repetitive_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("flat.png");
    RgbaImage::from_pixel(512, 512, Rgba([50, 100, 150, 80]))
        .save(&input)
        .unwrap();
    let fast = encode(&input, PngCompression::Fast, MetadataPolicy::default());
    let high = encode(&input, PngCompression::High, MetadataPolicy::default());
    assert!(
        high.output_bytes < fast.output_bytes,
        "{} versus {}",
        high.output_bytes,
        fast.output_bytes
    );
    // This fixture demonstrates a benefit, not a monotonic-size guarantee for all inputs.
}

#[test]
fn all_efforts_keep_icc_selected_exif_and_normalize_orientation() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("profiled.png");
    let raster = RgbaImage::from_fn(3, 2, |x, y| {
        Rgba([
            (20 + x * 40) as u8,
            (40 + y * 50) as u8,
            80,
            (5 + x * 20 + y * 10) as u8,
        ])
    });
    let icc = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let mut exif = vec![b'I', b'I', 42, 0, 8, 0, 0, 0, 2, 0];
    exif.extend([0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    exif.extend([0x3b, 1, 2, 0, 7, 0, 0, 0, 38, 0, 0, 0]);
    exif.extend([0; 4]);
    exif.extend(b"Artist\0");
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(icc.clone()).unwrap();
    encoder.set_exif_metadata(exif).unwrap();
    encoder
        .write_image(raster.as_raw(), 3, 2, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&input, &bytes).unwrap();
    for effort in [
        PngCompression::Fast,
        PngCompression::Balanced,
        PngCompression::High,
    ] {
        let result = encode(
            &input,
            effort,
            MetadataPolicy {
                authorship: true,
                ..MetadataPolicy::default()
            },
        );
        assert!(result.icc_preserved && !result.metadata_removed);
        let output = fs::read(&result.output).unwrap();
        let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(output)).unwrap();
        assert_eq!(decoder.icc_profile().unwrap(), Some(icc.clone()));
        let decoded = DynamicImage::from_decoder(decoder).unwrap().into_rgba8();
        assert_eq!(decoded.dimensions(), (2, 3));
        for (x, y, pixel) in decoded.enumerate_pixels() {
            assert_eq!(*pixel, *raster.get_pixel(y, 1 - x));
        }
        let metadata = inspect_metadata(&result.output, &Cancellation::default()).unwrap();
        assert!(
            metadata
                .fields
                .iter()
                .any(|field| field.name == "Artist" && field.value.contains("Artist"))
        );
        assert_eq!(fs::read(&input).unwrap(), bytes);
    }
}

#[test]
fn invalid_routes_and_cancelled_encoding_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.png");
    for to in [Format::Jpeg, Format::Webp, Format::Tiff, Format::Bmp] {
        let result = convert(
            &Request {
                protocol: 1,
                input: missing.clone(),
                to,
                options: Options {
                    png_compression: Some(PngCompression::High),
                    ..Options::default()
                },
                output_dir: None,
                watermark_input: None,
            },
            &Cancellation::default(),
            &|_| {},
        );
        assert!(matches!(result, Err(Error::InvalidOptions(_))));
    }
    let input = dir.path().join("source.png");
    RgbaImage::from_pixel(30, 20, Rgba([20, 40, 60, 80]))
        .save(&input)
        .unwrap();
    let before = fs::read(&input).unwrap();
    let cancel = Cancellation::default();
    let result = convert(
        &Request {
            protocol: 1,
            input: input.clone(),
            to: Format::Png,
            options: Options {
                png_compression: Some(PngCompression::High),
                ..Options::default()
            },
            output_dir: None,
            watermark_input: None,
        },
        &cancel,
        &|stage| {
            if stage == Stage::Encoding {
                cancel.cancel()
            }
        },
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(fs::read(&input).unwrap(), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
