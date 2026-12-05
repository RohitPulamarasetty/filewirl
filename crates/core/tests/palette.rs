use filewirl_core::{Cancellation, Error, Format, palette};
use image::{ImageEncoder, Rgba, RgbaImage};
use std::fs;
#[test]
fn visible_colour_coverage_ignores_hidden_rgb_and_weights_opacity() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("colours.png");
    RgbaImage::from_fn(4, 1, |x, _| {
        Rgba(match x {
            0 => [255, 0, 0, 255],
            1 => [0, 0, 255, 128],
            _ => [0, 255, 0, 0],
        })
    })
    .save(&input)
    .unwrap();
    let before = fs::read(&input).unwrap();
    let result = palette(&input, 5, &Cancellation::default()).unwrap();
    assert_eq!(result.pixel_count, 4);
    assert_eq!(result.visible_pixels, 2);
    assert_eq!(result.colour_space, "srgb");
    assert_eq!(result.colours.len(), 2);
    assert_eq!(result.colours[0].hex, "#FF0000");
    assert_eq!(result.colours[1].hex, "#0000FF");
    assert!((result.colours[0].weight_percent - 255. / 383. * 100.).abs() < 0.000001);
    assert!((result.colours[1].weight_percent - 128. / 383. * 100.).abs() < 0.000001);
    assert_eq!(fs::read(&input).unwrap(), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
#[test]
fn transparent_and_uniform_inputs_do_not_invent_extra_colours() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("colour.png");
    RgbaImage::from_pixel(7, 3, Rgba([3, 4, 5, 0]))
        .save(&input)
        .unwrap();
    let result = palette(&input, 16, &Cancellation::default()).unwrap();
    assert!(result.colours.is_empty());
    assert_eq!(result.visible_pixels, 0);
    RgbaImage::from_pixel(7, 3, Rgba([12, 34, 56, 77]))
        .save(&input)
        .unwrap();
    let result = palette(&input, 16, &Cancellation::default()).unwrap();
    assert_eq!(result.colours.len(), 1);
    assert_eq!(result.colours[0].rgb, [12, 34, 56]);
    assert_eq!(result.colours[0].weight_percent, 100.);
}
#[test]
fn clusters_are_deterministic_bounded_and_cover_the_visible_image() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("gradient.png");
    RgbaImage::from_fn(256, 128, |x, y| {
        Rgba([x as u8, (y * 2) as u8, ((x + y) % 256) as u8, 255])
    })
    .save(&input)
    .unwrap();
    let first = palette(&input, 8, &Cancellation::default()).unwrap();
    let second = palette(&input, 8, &Cancellation::default()).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.colours.len(), 8);
    assert_eq!(first.visible_pixels, 32768);
    assert!((first.colours.iter().map(|c| c.weight_percent).sum::<f64>() - 100.).abs() < 0.00001);
    assert!(
        first
            .colours
            .windows(2)
            .all(|pair| pair[0].weight_percent >= pair[1].weight_percent)
    );
}
#[test]
fn profiled_palette_matches_independent_srgb_reference_without_changing_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("profile.png");
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let raster = RgbaImage::from_pixel(8, 8, Rgba([166, 129, 92, 100]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile).unwrap();
    encoder
        .write_image(raster.as_raw(), 8, 8, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&input, &bytes).unwrap();
    let result = palette(&input, 5, &Cancellation::default()).unwrap();
    assert_eq!(result.colours.len(), 1);
    let rgb = result.colours[0].rgb;
    assert!(
        rgb[0].abs_diff(180) <= 2 && rgb[1].abs_diff(130) <= 2 && rgb[2].abs_diff(90) <= 2,
        "{rgb:?}"
    );
    assert_eq!(fs::read(input).unwrap(), bytes);
}
#[test]
fn all_static_formats_are_supported_and_invalid_counts_or_cancellation_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    for format in Format::outputs() {
        let input = dir.path().join(format!("colour.{}", format.extension()));
        let source =
            image::DynamicImage::ImageRgba8(RgbaImage::from_pixel(8, 8, Rgba([180, 130, 90, 255])))
                .into_rgb8();
        if format == Format::Ico {
            image::DynamicImage::ImageRgb8(source)
                .into_rgba8()
                .save(&input)
                .unwrap();
        } else if matches!(format, Format::Jxl | Format::Heif) {
            // `image` cannot write these; Filewirl's own encoder makes the input.
            let scratch = tempfile::tempdir().unwrap();
            let png = scratch.path().join("colour.png");
            source.save(&png).unwrap();
            let done = filewirl_core::convert(
                &filewirl_core::Request {
                    protocol: 1,
                    input: png,
                    to: format,
                    options: Default::default(),
                    output_dir: None,
                    watermark_input: None,
                },
                &Cancellation::default(),
                &|_| {},
            )
            .unwrap();
            fs::copy(done.output, &input).unwrap();
        } else {
            source.save(&input).unwrap();
        }
        let before = fs::read(&input).unwrap();
        let result = palette(&input, 3, &Cancellation::default()).unwrap();
        assert!(!result.colours.is_empty());
        assert!(result.colours.len() <= 3);
        assert_eq!(fs::read(input).unwrap(), before);
    }
    let input = dir.path().join("colour.png");
    for count in [0, 17, 255] {
        assert!(matches!(
            palette(&input, count, &Cancellation::default()),
            Err(Error::InvalidOptions(_))
        ));
    }
    let cancel = Cancellation::default();
    cancel.cancel();
    assert!(matches!(palette(&input, 5, &cancel), Err(Error::Cancelled)));
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        Format::outputs().len()
    );
}
