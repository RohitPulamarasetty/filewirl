use filewirl_core::{
    Anchor, Cancellation, Error, Format, Options, Request, TextWatermark, convert,
};
use image::{ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};
fn mark(text: &str, opacity: u8, anchor: Anchor) -> TextWatermark {
    TextWatermark {
        text: text.into(),
        font_size: 32,
        opacity,
        anchor,
        margin: 4,
        colour: [255, 255, 255],
        layout: Default::default(),
    }
}
fn run(path: &Path, mark: TextWatermark) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to: Format::Png,
            options: Options {
                text_watermark: Some(mark),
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
fn text_watermark_uses_linear_alpha_compositing_and_preserves_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("black.png");
    RgbaImage::from_pixel(256, 96, Rgba([0, 0, 0, 255]))
        .save(&path)
        .unwrap();
    let original = fs::read(&path).unwrap();
    let output = run(&path, mark("H", 50, Anchor::Center)).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert!(
        image
            .pixels()
            .any(|p| p[0].abs_diff(188) <= 1 && p[1] == p[0] && p[2] == p[0])
    );
    assert!(image.pixels().all(|p| p[3] == 255 && p[0] <= 189));
    assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 255]);
    assert_eq!(fs::read(path).unwrap(), original);
}
#[test]
fn transparent_watermark_keeps_straight_rgb_and_has_the_requested_opacity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transparent.png");
    RgbaImage::from_pixel(256, 96, Rgba([12, 34, 56, 0]))
        .save(&path)
        .unwrap();
    let output = run(&path, mark("H", 50, Anchor::BottomRight)).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert!(
        image
            .pixels()
            .any(|p| p[3].abs_diff(128) <= 1 && p[0] == 255 && p[1] == 255 && p[2] == 255)
    );
    assert!(image.pixels().all(|p| p[3] <= 128));
    assert_eq!(image.get_pixel(0, 0).0, [12, 34, 56, 0]);
}
#[test]
fn all_anchor_positions_keep_the_entire_ink_inside_the_margin() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::from_pixel(256, 128, Rgba([0, 0, 0, 255]))
        .save(&path)
        .unwrap();
    for anchor in [
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
        Anchor::Left,
        Anchor::Center,
        Anchor::Right,
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
    ] {
        let output = run(&path, mark("Test", 100, anchor)).unwrap();
        let image = image::open(output.output).unwrap().into_rgba8();
        let changed: Vec<_> = image
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] != 0)
            .collect();
        assert!(!changed.is_empty());
        assert!(
            changed
                .iter()
                .all(|(x, y, _)| *x >= 4 && *y >= 4 && *x < 252 && *y < 124)
        );
    }
}
#[test]
fn shaping_renders_canonical_unicode_equivalents_identically() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::from_pixel(256, 96, Rgba([1, 2, 3, 255]))
        .save(&path)
        .unwrap();
    let first = run(&path, mark("Café", 100, Anchor::Center)).unwrap();
    let second = run(&path, mark("Cafe\u{301}", 100, Anchor::Center)).unwrap();
    assert_eq!(
        image::open(first.output).unwrap().into_rgba8().as_raw(),
        image::open(second.output).unwrap().into_rgba8().as_raw()
    );
}
#[test]
fn missing_glyph_or_clipped_text_fails_without_writing_an_output() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::new(16, 16).save(&path).unwrap();
    let original = fs::read(&path).unwrap();
    for settings in [
        mark("HUGE", 100, Anchor::Center),
        mark("🦄", 100, Anchor::Center),
        mark("", 100, Anchor::Center),
        mark("H", 0, Anchor::Center),
    ] {
        assert!(matches!(
            run(&path, settings),
            Err(Error::InvalidOptions(_))
        ));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}
#[test]
fn watermark_colour_is_mapped_to_the_retained_rgb_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiled.png");
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let source = RgbaImage::from_pixel(256, 96, Rgba([0, 0, 0, 255]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder
        .write_image(source.as_raw(), 256, 96, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    let mut settings = mark("H", 100, Anchor::Center);
    settings.colour = [180, 130, 90];
    let output = run(&path, settings).unwrap();
    let bytes = fs::read(output.output).unwrap();
    let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes)).unwrap();
    assert_eq!(decoder.icc_profile().unwrap().unwrap(), profile);
    let image = image::DynamicImage::from_decoder(decoder)
        .unwrap()
        .into_rgba8();
    assert!(
        image
            .pixels()
            .any(|p| p[0].abs_diff(166) <= 2 && p[1].abs_diff(129) <= 2 && p[2].abs_diff(92) <= 2)
    );
    assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 255]);
}
