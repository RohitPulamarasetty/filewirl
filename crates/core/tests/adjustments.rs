use filewirl_core::{Adjustments, Cancellation, Error, Format, Options, Request, convert};
use image::{DynamicImage, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};
fn run(path: &Path, adjustments: Adjustments) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to: Format::Png,
            options: Options {
                adjustments,
                ..Options::default()
            },
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
#[test]
fn exposure_and_contrast_have_known_linear_light_results_and_preserve_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::from_pixel(3, 2, Rgba([128, 128, 128, 77]))
        .save(&path)
        .unwrap();
    let original = fs::read(&path).unwrap();
    for (adjustments, expected) in [
        (
            Adjustments {
                exposure: 10,
                ..Default::default()
            },
            176u8,
        ),
        (
            Adjustments {
                exposure: -10,
                ..Default::default()
            },
            92,
        ),
        (
            Adjustments {
                contrast: -100,
                ..Default::default()
            },
            118,
        ),
    ] {
        let result = run(&path, adjustments).unwrap();
        let image = image::open(result.output).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (3, 2));
        for pixel in image.pixels() {
            assert!(pixel[0].abs_diff(expected) <= 1);
            assert_eq!(pixel[0], pixel[1]);
            assert_eq!(pixel[1], pixel[2]);
            assert_eq!(pixel[3], 77);
        }
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}
#[test]
fn grayscale_and_desaturation_use_linear_luminance_and_keep_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("primaries.png");
    RgbaImage::from_fn(3, 1, |x, _| {
        let mut channels = [0, 0, 0, 123];
        channels[x as usize] = 255;
        Rgba(channels)
    })
    .save(&path)
    .unwrap();
    for settings in [
        Adjustments {
            grayscale: true,
            ..Default::default()
        },
        Adjustments {
            saturation: -100,
            ..Default::default()
        },
    ] {
        let output = run(&path, settings).unwrap();
        let image = image::open(output.output).unwrap().into_rgba8();
        // sRGB ICC PCS-Y luminance weights, encoded back to sRGB.
        for (pixel, expected) in image.pixels().zip([130u8, 220, 70]) {
            assert!(pixel[0].abs_diff(expected) <= 1, "{pixel:?}");
            assert_eq!(pixel[0], pixel[1]);
            assert_eq!(pixel[1], pixel[2]);
            assert_eq!(pixel[3], 123);
        }
    }
}
#[test]
fn neutral_adjustments_keep_exact_pixels_and_profiled_edits_retain_the_icc() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiled.png");
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let pixels = RgbaImage::from_pixel(4, 4, Rgba([128, 128, 128, 100]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder
        .write_image(pixels.as_raw(), 4, 4, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    for settings in [
        Adjustments::default(),
        Adjustments {
            exposure: 10,
            ..Default::default()
        },
    ] {
        let neutral = settings.is_neutral();
        let output = run(&path, settings).unwrap();
        let bytes = fs::read(output.output).unwrap();
        let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes)).unwrap();
        assert_eq!(decoder.icc_profile().unwrap().unwrap(), profile);
        let adjusted = DynamicImage::from_decoder(decoder).unwrap().into_rgba8();
        if neutral {
            assert_eq!(adjusted.as_raw(), pixels.as_raw());
        } else {
            let p = adjusted.get_pixel(0, 0);
            assert!(p[0].abs_diff(175) <= 1);
            assert_eq!(p[3], 100);
        }
    }
    assert_eq!(fs::read(path).unwrap(), bytes);
}
#[test]
fn invalid_adjustments_are_rejected_without_reading_or_writing_files() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.png");
    for settings in [
        Adjustments {
            exposure: 51,
            ..Default::default()
        },
        Adjustments {
            contrast: -101,
            ..Default::default()
        },
        Adjustments {
            saturation: 101,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            run(&missing, settings),
            Err(Error::InvalidOptions(_))
        ));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn straightening_trims_corners_and_follows_what_is_seen_after_a_flip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("level.png");
    // A light band across the middle, tilted by the straightening.
    RgbaImage::from_fn(300, 200, |_, y| {
        let v = if (95..105).contains(&y) { 250 } else { 40 };
        Rgba([v, v, v, 255])
    })
    .save(&path)
    .unwrap();
    let slope = |flip_horizontal, flip_vertical, rotate| {
        let done = convert(
            &Request {
                protocol: 1,
                input: path.clone(),
                to: Format::Png,
                options: Options {
                    straighten: 100,
                    flip_horizontal,
                    flip_vertical,
                    rotate,
                    ..Options::default()
                },
                output_dir: None,
                watermark_input: None,
            },
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        let image = image::open(done.output).unwrap().into_rgba8();
        let expected = filewirl_core::straightened(300, 200, 100);
        if rotate == 0 {
            assert_eq!(image.dimensions(), expected);
        }
        assert!(image.pixels().all(|p| p[3] == 255 && p[0] > 20));
        // Where the band sits near two opposite edges.
        let (w, h) = image.dimensions();
        let centre = |fixed: u32, along_rows: bool| {
            let line = if along_rows { h } else { w };
            let lit: Vec<f32> = (0..line)
                .filter(|&i| {
                    let p = if along_rows {
                        image.get_pixel(fixed, i)
                    } else {
                        image.get_pixel(i, fixed)
                    };
                    p[0] > 150
                })
                .map(|i| i as f32)
                .collect();
            lit.iter().sum::<f32>() / lit.len() as f32
        };
        if rotate == 0 {
            (centre(w - 20, true) - centre(20, true)) / (w - 40) as f32
        } else {
            // A quarter turn clockwise: what ran right now runs down.
            -(centre(h - 20, false) - centre(20, false)) / (h - 40) as f32
        }
    };
    let clockwise = 10f32.to_radians().tan();
    for (h, v, turn) in [
        (false, false, 0),
        (true, false, 0),
        (false, true, 0),
        (true, true, 0),
        (false, false, 90),
    ] {
        let found = slope(h, v, turn);
        assert!((found - clockwise).abs() < 0.02, "{h} {v} {turn}: {found}");
    }
}
