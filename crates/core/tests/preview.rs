use filewirl_core::{Cancellation, DetailPoint, Error, make_detail, make_preview};
use image::{ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor};

#[test]
fn downsampling_is_linear_and_ignores_hidden_transparent_colours() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    for (pixels, expected) in [
        ([[255, 0, 0, 0], [0, 0, 255, 255]], [0, 0, 255, 128]),
        ([[0, 0, 0, 255], [255, 255, 255, 255]], [188, 188, 188, 255]),
        ([[255, 0, 0, 0], [0, 255, 0, 0]], [0, 0, 0, 0]),
    ] {
        RgbaImage::from_fn(2, 1, |x, _| Rgba(pixels[x as usize]))
            .save(&path)
            .unwrap();
        let before = fs::read(&path).unwrap();
        let result = make_preview(&path, 1, 1, &Cancellation::default()).unwrap();
        let image = image::load_from_memory(&result.png).unwrap().into_rgba8();
        assert_eq!(image.get_pixel(0, 0).0, expected);
        assert_eq!((result.source_width, result.source_height), (2, 1));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn fractional_area_weights_cover_the_entire_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::from_fn(3, 1, |x, _| Rgba([if x == 1 { 255 } else { 0 }; 4]))
        .save(&path)
        .unwrap();
    let result = make_preview(&path, 2, 1, &Cancellation::default()).unwrap();
    let raster = image::load_from_memory(&result.png).unwrap().into_rgba8();
    assert_eq!(raster.get_pixel(0, 0).0, [255, 255, 255, 85]);
    assert_eq!(raster.get_pixel(1, 0).0, [255, 255, 255, 85]);
}

#[test]
fn profiled_previews_are_oriented_metadata_free_and_never_upscaled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    let raster = RgbaImage::from_pixel(20, 10, Rgba([180, 130, 90, 127]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder
        .set_icc_profile(moxcms::ColorProfile::new_display_p3().encode().unwrap())
        .unwrap();
    encoder
        .set_exif_metadata(vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
    encoder
        .write_image(raster.as_raw(), 20, 10, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    for (bound, expected) in [(2048, (10, 20)), (8, (4, 8))] {
        let result = make_preview(&path, bound, bound, &Cancellation::default()).unwrap();
        assert_eq!((result.width, result.height), expected);
        assert_eq!((result.source_width, result.source_height), (10, 20));
        assert!(result.has_icc_profile);
        let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(&result.png)).unwrap();
        assert!(decoder.icc_profile().unwrap().is_none());
        assert!(decoder.exif_metadata().unwrap().is_none());
        let output = image::DynamicImage::from_decoder(decoder)
            .unwrap()
            .into_rgba8();
        let pixel = output.get_pixel(0, 0).0;
        for (actual, expected) in pixel.into_iter().zip([189u8, 127, 83, 127]) {
            assert!(actual.abs_diff(expected) <= 2, "{pixel:?}");
        }
    }
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn preview_bounds_and_cancellation_are_checked_before_reading() {
    let missing = std::path::Path::new("missing-preview-input");
    for bounds in [(0, 1), (1, 0), (2049, 10), (10, u32::MAX)] {
        assert!(matches!(
            make_preview(missing, bounds.0, bounds.1, &Cancellation::default()),
            Err(Error::InvalidOptions(_))
        ));
    }
    let cancel = Cancellation::default();
    cancel.cancel();
    assert!(matches!(
        make_preview(missing, 10, 10, &cancel),
        Err(Error::Cancelled)
    ));
}

#[test]
fn every_static_format_has_read_only_bounded_previews() {
    let dir = tempfile::tempdir().unwrap();
    for (extension, format) in [
        ("jpg", image::ImageFormat::Jpeg),
        ("png", image::ImageFormat::Png),
        ("webp", image::ImageFormat::WebP),
        ("tiff", image::ImageFormat::Tiff),
        ("bmp", image::ImageFormat::Bmp),
    ] {
        let input = dir.path().join(format!("source.{extension}"));
        image::RgbImage::from_pixel(91, 37, image::Rgb([45, 90, 135]))
            .save_with_format(&input, format)
            .unwrap();
        let before = fs::read(&input).unwrap();
        let result = make_preview(&input, 30, 10, &Cancellation::default()).unwrap();
        assert_eq!((result.width, result.height), (25, 10));
        let output = image::load_from_memory(&result.png).unwrap();
        assert_eq!((output.width(), output.height()), (25, 10));
        assert_eq!(fs::read(&input).unwrap(), before);
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 5);
}

#[test]
fn detail_is_the_same_part_of_the_picture_in_every_orientation() {
    let dir = tempfile::tempdir().unwrap();
    // Every pixel differs, so a wrong corner or a mirrored part can't pass.
    let raster = RgbaImage::from_fn(40, 24, |x, y| Rgba([x as u8 * 6, y as u8 * 10, 77, 255]));
    for tag in 1..=8u8 {
        let path = dir.path().join(format!("{tag}.png"));
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        encoder
            .set_exif_metadata(vec![
                b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, tag, 0, 0, 0, 0, 0,
                0, 0,
            ])
            .unwrap();
        encoder
            .write_image(raster.as_raw(), 40, 24, image::ExtendedColorType::Rgba8)
            .unwrap();
        fs::write(&path, &bytes).unwrap();
        let cancel = Cancellation::default();
        let whole = make_preview(&path, 2048, 2048, &cancel).unwrap();
        let whole = image::load_from_memory(&whole.png).unwrap().into_rgba8();
        for (x, y) in [(0, 0), (11, 5), (whole.width() - 3, whole.height() - 2)] {
            let part = make_detail(&path, DetailPoint { x, y }, 9, 7, &cancel).unwrap();
            assert_eq!((part.source_width, part.source_height), whole.dimensions());
            let got = image::load_from_memory(&part.png).unwrap().into_rgba8();
            let (w, h) = (9.min(whole.width() - x), 7.min(whole.height() - y));
            assert_eq!(got.dimensions(), (w, h));
            let same = got == image::imageops::crop_imm(&whole, x, y, w, h).to_image();
            assert!(same, "orientation {tag} at {x},{y}");
        }
        assert_eq!(
            make_detail(&path, DetailPoint { x: 0, y: 0 }, 900, 900, &cancel)
                .unwrap()
                .width,
            whole.width()
        );
        assert!(make_detail(&path, DetailPoint { x: 40, y: 40 }, 9, 9, &cancel).is_err());
    }
}
