use filewirl_core::{
    Anchor, Border, Cancellation, Canvas, Error, Format, MAX_DIMENSION, Options, Request, convert,
};
use image::{ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};
fn run(
    path: &Path,
    canvas: Option<Canvas>,
    border: Option<Border>,
) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to: Format::Png,
            options: Options {
                canvas,
                border,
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
fn canvas_anchors_position_exact_original_pixels_and_preserve_transparency() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    let source = RgbaImage::from_fn(2, 3, |x, y| {
        Rgba([x as u8 * 50, y as u8 * 30, 80, if y == 0 { 0 } else { 77 }])
    });
    source.save(&path).unwrap();
    let original = fs::read(&path).unwrap();
    for (anchor, (x, y)) in [
        (Anchor::TopLeft, (0, 0)),
        (Anchor::Top, (2, 0)),
        (Anchor::TopRight, (5, 0)),
        (Anchor::Left, (0, 3)),
        (Anchor::Center, (2, 3)),
        (Anchor::Right, (5, 3)),
        (Anchor::BottomLeft, (0, 6)),
        (Anchor::Bottom, (2, 6)),
        (Anchor::BottomRight, (5, 6)),
    ] {
        let output = run(
            &path,
            Some(Canvas {
                width: 7,
                height: 9,
                anchor,
                background: [0, 0, 0, 0],
            }),
            None,
        )
        .unwrap();
        let image = image::open(output.output).unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (7, 9));
        for (sx, sy, pixel) in source.enumerate_pixels() {
            assert_eq!(image.get_pixel(x + sx, y + sy), pixel);
        }
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}
#[test]
fn shrinking_canvas_clips_at_the_requested_anchor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    let source = RgbaImage::from_fn(3, 3, |x, y| Rgba([x as u8, y as u8, 0, 255]));
    source.save(&path).unwrap();
    let output = run(
        &path,
        Some(Canvas {
            width: 1,
            height: 1,
            anchor: Anchor::Center,
            background: [0, 0, 0, 0],
        }),
        None,
    )
    .unwrap();
    assert_eq!(
        image::open(output.output)
            .unwrap()
            .into_rgba8()
            .get_pixel(0, 0),
        source.get_pixel(1, 1)
    );
}
#[test]
fn canvas_composites_alpha_in_linear_light_then_adds_the_border() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 128]))
        .save(&path)
        .unwrap();
    let output = run(
        &path,
        Some(Canvas {
            width: 3,
            height: 3,
            anchor: Anchor::Center,
            background: [0, 0, 255, 255],
        }),
        Some(Border {
            width: 1,
            colour: [0, 255, 0, 255],
        }),
    )
    .unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (5, 5));
    assert_eq!(image.get_pixel(0, 0).0, [0, 255, 0, 255]);
    assert_eq!(image.get_pixel(1, 1).0, [0, 0, 255, 255]);
    let p = image.get_pixel(2, 2);
    assert!(p[0].abs_diff(188) <= 1 && p[2].abs_diff(187) <= 1);
    assert_eq!((p[1], p[3]), (0, 255));
}
#[test]
fn borders_keep_all_original_samples_and_map_colour_to_the_retained_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiled.png");
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let source = RgbaImage::from_pixel(2, 2, Rgba([23, 45, 67, 89]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder
        .write_image(source.as_raw(), 2, 2, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    let output = run(
        &path,
        None,
        Some(Border {
            width: 2,
            colour: [180, 130, 90, 255],
        }),
    )
    .unwrap();
    let bytes = fs::read(output.output).unwrap();
    let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(bytes)).unwrap();
    assert_eq!(decoder.icc_profile().unwrap().unwrap(), profile);
    let image = image::DynamicImage::from_decoder(decoder)
        .unwrap()
        .into_rgba8();
    assert_eq!(image.dimensions(), (6, 6));
    assert_eq!(image.get_pixel(2, 2), source.get_pixel(0, 0));
    for (actual, expected) in image.get_pixel(0, 0).0[..3].iter().zip([166u8, 129, 92]) {
        assert!(actual.abs_diff(expected) <= 2);
    }
}
#[test]
fn oversized_frames_and_invalid_canvas_settings_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    RgbaImage::new(32, 32).save(&path).unwrap();
    let original = fs::read(&path).unwrap();
    for (canvas, border) in [
        (
            Some(Canvas {
                width: 0,
                height: 1,
                anchor: Anchor::Center,
                background: [0; 4],
            }),
            None,
        ),
        (
            Some(Canvas {
                width: MAX_DIMENSION,
                height: MAX_DIMENSION,
                anchor: Anchor::Center,
                background: [0; 4],
            }),
            None,
        ),
        (
            None,
            Some(Border {
                width: MAX_DIMENSION / 2,
                colour: [255; 4],
            }),
        ),
    ] {
        assert!(run(&path, canvas, border).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    let missing = dir.path().join("missing.png");
    assert!(matches!(
        run(
            &missing,
            None,
            Some(Border {
                width: 0,
                colour: [0; 4]
            })
        ),
        Err(Error::InvalidOptions(_))
    ));
}
