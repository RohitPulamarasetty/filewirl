use filewirl_core::{Cancellation, Error, Format, Options, Request, convert, inspect};
use image::{DynamicImage, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use moxcms::ColorProfile;
use std::{fs, io::Cursor, path::Path};

fn fixture(path: &Path, pixels: &RgbaImage, profile: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.to_vec()).unwrap();
    encoder
        .write_image(
            pixels.as_raw(),
            pixels.width(),
            pixels.height(),
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}
fn run(path: &Path, to: Format, options: Options) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to,
            options,
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
fn decoded(path: &Path) -> (RgbaImage, Vec<u8>) {
    let bytes = fs::read(path).unwrap();
    let mut decoder = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .unwrap()
        .into_decoder()
        .unwrap();
    let profile = if image::guess_format(&bytes).unwrap() == image::ImageFormat::Tiff {
        image::codecs::tiff::TiffDecoder::new(Cursor::new(&bytes))
            .unwrap()
            .icc_profile()
            .unwrap()
            .unwrap()
    } else {
        decoder.icc_profile().unwrap().unwrap()
    };
    (
        DynamicImage::from_decoder(decoder).unwrap().into_rgba8(),
        profile,
    )
}

#[test]
fn profiled_resampling_uses_the_original_transfer_curve_and_keeps_the_icc() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("adobe.png");
    let profile = ColorProfile::new_adobe_rgb().encode().unwrap();
    let original = fixture(
        &path,
        &RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        }),
        &profile,
    );
    assert!(
        inspect(&path, &Cancellation::default())
            .unwrap()
            .colour_editable
    );
    for format in Format::outputs()
        .into_iter()
        .filter(|format| format.supports_icc())
    {
        let output = run(
            &path,
            format,
            Options {
                width: Some(1),
                ..Options::default()
            },
        )
        .unwrap();
        let (image, retained) = decoded(&output.output);
        assert_eq!(image.dimensions(), (1, 1));
        // Equal amounts of linear black/white, encoded with Adobe RGB gamma ≈2.2.
        for channel in &image.get_pixel(0, 0).0[..3] {
            assert!(channel.abs_diff(186) <= 2, "{channel}");
        }
        assert_eq!(retained, profile);
        assert!(output.icc_preserved);
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn profiled_alpha_resampling_does_not_mix_hidden_rgb() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alpha.png");
    let profile = ColorProfile::new_display_p3().encode().unwrap();
    fixture(
        &path,
        &RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 255, 0, 0])
            }
        }),
        &profile,
    );
    let output = run(
        &path,
        Format::Png,
        Options {
            resize_percent: Some(50),
            ..Options::default()
        },
    )
    .unwrap();
    let (image, retained) = decoded(&output.output);
    let p = image.get_pixel(0, 0);
    assert!(p[0] > 250 && p[1] < 3 && p[2] < 3);
    assert!((126..=129).contains(&p[3]));
    assert_eq!(retained, profile);
}

#[test]
fn see_through_parts_look_the_same_on_a_jpeg_background() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alpha.png");
    let profile = ColorProfile::new_adobe_rgb().encode().unwrap();
    let original = fixture(
        &path,
        &RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 128])),
        &profile,
    );
    let output = run(
        &path,
        Format::Jpeg,
        Options {
            quality: Some(100),
            ..Options::default()
        },
    )
    .unwrap();
    let (image, retained) = decoded(&output.output);
    for channel in &image.get_pixel(8, 8).0[..3] {
        assert!(channel.abs_diff(127) <= 2);
    }
    assert_eq!(retained, profile);
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn target_size_can_downscale_profiled_images_without_dropping_the_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("noise.png");
    let profile = ColorProfile::new_display_p3().encode().unwrap();
    let original = fixture(
        &path,
        &RgbaImage::from_fn(256, 256, |x, y| {
            Rgba([
                (x * 19 + y * 37) as u8,
                (x * 53 + y * 11) as u8,
                (x * 71 + y * 17) as u8,
                255,
            ])
        }),
        &profile,
    );
    let output = run(
        &path,
        Format::Jpeg,
        Options {
            target_bytes: Some(4000),
            allow_downscale: true,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(output.output_bytes <= 4000 && output.width < 256);
    let (image, retained) = decoded(&output.output);
    assert_eq!(image.dimensions(), (output.width, output.height));
    assert_eq!(retained, profile);
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn a_damaged_profile_does_not_stop_the_picture() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("damaged.png");
    let mut profile = ColorProfile::new_srgb();
    profile.green_colorant = profile.red_colorant;
    let original = fixture(
        &path,
        &RgbaImage::from_pixel(16, 16, Rgba([180, 130, 90, 255])),
        &profile.encode().unwrap(),
    );
    assert!(
        inspect(&path, &Cancellation::default())
            .unwrap()
            .colour_editable
    );
    // Colours are read as sRGB, as browsers do with a profile that can't work.
    let done = run(
        &path,
        Format::Png,
        Options {
            width: Some(8),
            ..Options::default()
        },
    )
    .unwrap();
    let image = image::open(done.output).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (8, 8));
    assert_eq!(image.get_pixel(4, 4).0, [180, 130, 90, 255]);
    run(&path, Format::Jpeg, Options::default()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn coloured_jpeg_background_is_mapped_from_srgb_to_the_retained_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transparent.png");
    let profile = ColorProfile::new_adobe_rgb().encode().unwrap();
    fixture(
        &path,
        &RgbaImage::from_pixel(16, 16, Rgba([0, 0, 0, 0])),
        &profile,
    );
    let output = run(
        &path,
        Format::Jpeg,
        Options {
            quality: Some(100),
            background: [180, 130, 90],
            ..Options::default()
        },
    )
    .unwrap();
    let (image, retained) = decoded(&output.output);
    // Independent LittleCMS relative-colorimetric sRGB → Adobe RGB reference.
    for (actual, expected) in image.get_pixel(8, 8).0[..3].iter().zip([166u8, 129, 92]) {
        assert!(actual.abs_diff(expected) <= 3, "{actual} != {expected}");
    }
    assert_eq!(retained, profile);
}
