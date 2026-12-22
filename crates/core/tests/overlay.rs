use filewirl_core::{
    Anchor, Cancellation, Error, Format, ImageWatermark, Options, Request, Stage, convert,
};
use image::{ImageEncoder, Rgba, RgbaImage};
use std::{fs, path::Path};
fn settings() -> ImageWatermark {
    ImageWatermark {
        width_percent: 50,
        opacity: 50,
        anchor: Anchor::BottomRight,
        margin: 2,
        allow_upscale: false,
        layout: Default::default(),
    }
}
fn request(base: &Path, overlay: &Path) -> Request {
    Request {
        protocol: 1,
        input: base.into(),
        to: Format::Png,
        options: Options {
            image_watermark: Some(settings()),
            ..Options::default()
        },
        output_dir: None,
        watermark_input: Some(overlay.into()),
    }
}
#[test]
fn opacity_and_alpha_are_composited_in_linear_light_and_both_sources_are_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    RgbaImage::from_pixel(20, 16, Rgba([0, 0, 0, 255]))
        .save(&base)
        .unwrap();
    RgbaImage::from_pixel(4, 3, Rgba([255, 255, 255, 128]))
        .save(&overlay)
        .unwrap();
    let before = [fs::read(&base).unwrap(), fs::read(&overlay).unwrap()];
    let output = convert(&request(&base, &overlay), &Cancellation::default(), &|_| {}).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    for (x, y, p) in image.enumerate_pixels() {
        if (14..18).contains(&x) && (11..14).contains(&y) {
            assert!(
                p[0].abs_diff(137) <= 1 && p[0] == p[1] && p[1] == p[2] && p[3] == 255,
                "{p:?}"
            );
        } else {
            assert_eq!(p.0, [0, 0, 0, 255]);
        }
    }
    assert_eq!(
        before,
        [fs::read(base).unwrap(), fs::read(overlay).unwrap()]
    );
}
#[test]
fn resizing_does_not_bleed_hidden_rgb_into_transparent_edges() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    RgbaImage::new(10, 10).save(&base).unwrap();
    RgbaImage::from_fn(2, 1, |x, _| {
        if x == 0 {
            Rgba([255, 0, 0, 0])
        } else {
            Rgba([0, 0, 255, 255])
        }
    })
    .save(&overlay)
    .unwrap();
    let mut req = request(&base, &overlay);
    let mark = req.options.image_watermark.as_mut().unwrap();
    mark.width_percent = 10;
    mark.opacity = 100;
    mark.margin = 0;
    mark.anchor = Anchor::TopLeft;
    let output = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(&image.get_pixel(0, 0).0[..3], &[0, 0, 255]);
    assert!(image.get_pixel(0, 0)[3].abs_diff(128) <= 1);
    assert_eq!(image.get_pixel(1, 0).0, [0, 0, 0, 0]);
}
#[test]
fn selected_overlay_is_oriented_and_normalized_to_srgb_before_blending() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    RgbaImage::new(20, 20).save(&base).unwrap();
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let source = RgbaImage::from_pixel(4, 2, Rgba([166, 129, 92, 255]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile).unwrap();
    // Classic little-endian EXIF orientation 6.
    encoder
        .set_exif_metadata(vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
    encoder
        .write_image(source.as_raw(), 4, 2, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&overlay, bytes).unwrap();
    let mut req = request(&base, &overlay);
    let mark = req.options.image_watermark.as_mut().unwrap();
    mark.opacity = 100;
    mark.anchor = Anchor::TopLeft;
    let output = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    for (x, y, p) in image.enumerate_pixels() {
        if (2..4).contains(&x) && (2..6).contains(&y) {
            assert!(
                p[0].abs_diff(180) <= 2
                    && p[1].abs_diff(130) <= 2
                    && p[2].abs_diff(90) <= 2
                    && p[3] == 255,
                "{p:?}"
            );
        } else {
            assert_eq!(p[3], 0);
        }
    }
}
#[test]
fn margins_and_explicit_enlargement_keep_all_nine_anchors_inside_the_image() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    RgbaImage::new(20, 20).save(&base).unwrap();
    RgbaImage::from_pixel(2, 2, Rgba([255, 255, 255, 255]))
        .save(&overlay)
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
        let mut req = request(&base, &overlay);
        let mark = req.options.image_watermark.as_mut().unwrap();
        mark.allow_upscale = true;
        mark.anchor = anchor;
        mark.opacity = 100;
        let out = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
        let image = image::open(out.output).unwrap().into_rgba8();
        let changed: Vec<_> = image
            .enumerate_pixels()
            .filter(|(_, _, p)| p[3] > 0)
            .collect();
        assert_eq!(changed.len(), 100);
        assert!(
            changed
                .iter()
                .all(|(x, y, _)| *x >= 2 && *y >= 2 && *x < 18 && *y < 18)
        );
    }
}
#[test]
fn invalid_attachments_settings_and_changed_overlay_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    RgbaImage::new(20, 20).save(&base).unwrap();
    RgbaImage::new(2, 2).save(&overlay).unwrap();
    let mut req = request(&base, &overlay);
    req.watermark_input = None;
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    let mut req = request(&base, &overlay);
    req.options.image_watermark = None;
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    let mut req = request(&base, &overlay);
    req.options.image_watermark.as_mut().unwrap().margin = 10;
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    let req = request(&base, &overlay);
    let result = convert(&req, &Cancellation::default(), &|stage| {
        if matches!(stage, Stage::Encoding) {
            fs::write(&overlay, b"changed").unwrap();
        }
    });
    assert!(matches!(result, Err(Error::InputChanged)), "{result:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn untagged_overlay_maps_to_the_retained_base_profile() {
    use image::ImageDecoder;
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let overlay = dir.path().join("mark.png");
    let profile = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
    let source = RgbaImage::new(20, 20);
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder
        .write_image(source.as_raw(), 20, 20, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&base, bytes).unwrap();
    RgbaImage::from_pixel(2, 2, Rgba([180, 130, 90, 255]))
        .save(&overlay)
        .unwrap();
    let mut req = request(&base, &overlay);
    req.options.image_watermark.as_mut().unwrap().opacity = 100;
    let out = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    let bytes = fs::read(out.output).unwrap();
    let mut decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(decoder.icc_profile().unwrap().unwrap(), profile);
    let image = image::DynamicImage::from_decoder(decoder)
        .unwrap()
        .into_rgba8();
    let p = image.get_pixel(16, 16);
    assert!(
        p[0].abs_diff(166) <= 2 && p[1].abs_diff(129) <= 2 && p[2].abs_diff(92) <= 2 && p[3] == 255,
        "{p:?}"
    );
}
