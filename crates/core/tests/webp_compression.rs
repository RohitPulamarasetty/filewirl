use filewirl_core::{Cancellation, Error, Format, Options, Request, WebpCompression, convert};
use image::{ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, path::Path};
fn run(
    input: &Path,
    mode: Option<WebpCompression>,
    quality: Option<u8>,
) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: input.into(),
            to: Format::Webp,
            options: Options {
                webp_compression: mode,
                quality,
                ..Default::default()
            },
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
#[test]
fn lossless_default_is_byte_identical_and_lossy_preserves_every_alpha_sample() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("rgba.png");
    let raster = RgbaImage::from_fn(128, 96, |x, y| {
        Rgba([
            (x * 2) as u8,
            (y * 2) as u8,
            ((x + y) / 2) as u8,
            ((x * 3 + y * 5) % 256) as u8,
        ])
    });
    raster.save(&input).unwrap();
    let before = fs::read(&input).unwrap();
    let default = run(&input, None, None).unwrap();
    let explicit = run(&input, Some(WebpCompression::Lossless), None).unwrap();
    assert_eq!(default.webp_compression, Some(WebpCompression::Lossless));
    assert_eq!(default.quality, None);
    assert_eq!(
        fs::read(default.output).unwrap(),
        fs::read(&explicit.output).unwrap()
    );
    assert_eq!(image::open(explicit.output).unwrap().into_rgba8(), raster);
    let collision = dir.path().join("rgba.webp");
    let retained = fs::read(&collision).unwrap();
    for quality in [1, 35, 80, 100] {
        let result = run(&input, Some(WebpCompression::Lossy), Some(quality)).unwrap();
        assert_eq!(result.webp_compression, Some(WebpCompression::Lossy));
        assert_eq!(result.quality, Some(quality));
        assert_eq!(
            result.output_bytes,
            fs::metadata(&result.output).unwrap().len()
        );
        let decoded = image::open(result.output).unwrap().into_rgba8();
        let mut error = 0u64;
        let mut samples = 0u64;
        for (original, actual) in raster.pixels().zip(decoded.pixels()) {
            assert_eq!(original[3], actual[3]);
            if original[3] > 100 {
                for channel in 0..3 {
                    error += u64::from(original[channel].abs_diff(actual[channel]));
                    samples += 1;
                }
            }
        }
        if quality == 100 {
            assert!(
                error < samples * 5,
                "Mean visible channel error: {}",
                error as f64 / samples as f64
            );
        }
    }
    let default_lossy = run(&input, Some(WebpCompression::Lossy), None).unwrap();
    assert_eq!(default_lossy.quality, Some(80));
    assert_eq!(fs::read(collision).unwrap(), retained);
    assert_eq!(fs::read(input).unwrap(), before);
}
#[test]
fn lossy_mux_keeps_supported_icc_selected_authorship_and_normalized_orientation() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("profile.png");
    let raster = RgbaImage::from_pixel(8, 4, Rgba([180, 130, 90, 128]));
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let mut exif = b"II\x2a\0\x08\0\0\0\x02\0".to_vec();
    exif.extend_from_slice(&[0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0]);
    exif.extend_from_slice(&[0x3b, 1, 2, 0, 13, 0, 0, 0, 38, 0, 0, 0]);
    exif.extend_from_slice(&[0; 4]);
    exif.extend_from_slice(b"WebP encoder\0");
    let mut png = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut png);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder.set_exif_metadata(exif).unwrap();
    encoder
        .write_image(raster.as_raw(), 8, 4, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&input, &png).unwrap();
    let mut options = Options {
        webp_compression: Some(WebpCompression::Lossy),
        quality: Some(95),
        ..Default::default()
    };
    options.metadata.authorship = true;
    let result = convert(
        &Request {
            protocol: 1,
            input: input.clone(),
            to: Format::Webp,
            options,
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
    .unwrap();
    assert_eq!((result.width, result.height), (4, 8));
    assert!(result.icc_preserved);
    assert_eq!(result.metadata_retained, ["Artist"]);
    let mut decoder = image::ImageReader::open(&result.output)
        .unwrap()
        .into_decoder()
        .unwrap();
    assert_eq!(decoder.icc_profile().unwrap(), Some(profile));
    let exif = exif::Reader::new()
        .read_raw(decoder.exif_metadata().unwrap().unwrap())
        .unwrap();
    assert_eq!(
        exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
            .unwrap()
            .value
            .get_uint(0),
        Some(1)
    );
    let artist = exif
        .get_field(exif::Tag::Artist, exif::In::PRIMARY)
        .unwrap();
    assert!(artist.display_value().to_string().contains("WebP encoder"));
    let decoded = image::open(result.output).unwrap().into_rgba8();
    for pixel in decoded.pixels() {
        assert_eq!(pixel[3], 128);
        for (actual, expected) in pixel.0[..3].iter().zip([180u8, 130, 90]) {
            assert!(actual.abs_diff(expected) <= 5);
        }
    }
    assert_eq!(fs::read(input).unwrap(), png);
}
#[test]
fn settings_are_scoped_and_odd_sizes_and_transparent_edges_decode_independently() {
    for (mode, quality, target) in [
        (Some(WebpCompression::Lossless), Some(80), None),
        (Some(WebpCompression::Lossy), Some(0), None),
        (Some(WebpCompression::Lossy), Some(101), None),
        (Some(WebpCompression::Lossless), None, Some(1000)),
    ] {
        let options = Options {
            webp_compression: mode,
            quality,
            target_bytes: target,
            ..Default::default()
        };
        assert!(matches!(
            options.validate(Format::Webp),
            Err(Error::InvalidOptions(_))
        ));
    }
    for format in [Format::Jpeg, Format::Png, Format::Gif] {
        assert!(
            Options {
                webp_compression: Some(WebpCompression::Lossy),
                ..Default::default()
            }
            .validate(format)
            .is_err()
        );
    }
    let dir = tempfile::tempdir().unwrap();
    for (width, height) in [(1, 1), (1, 17), (17, 1), (15, 15)] {
        let input = dir.path().join(format!("{width}x{height}.png"));
        let original = RgbaImage::from_fn(width, height, |x, y| {
            Rgba([17, 75, 130, ((x + 3 * y) * 17) as u8])
        });
        original.save(&input).unwrap();
        let before = fs::read(&input).unwrap();
        let result = run(&input, Some(WebpCompression::Lossy), Some(80)).unwrap();
        let decoded = image::open(result.output).unwrap().into_rgba8();
        assert_eq!(decoded.dimensions(), (width, height));
        assert!(
            original
                .pixels()
                .zip(decoded.pixels())
                .all(|(a, b)| a[3] == b[3])
        );
        assert_eq!(fs::read(input).unwrap(), before);
    }
}
