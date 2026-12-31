use filewirl_core::{
    Cancellation, Error, Format, GifTransparency, Options, Request, convert, inspect,
};
use image::{ImageEncoder, Rgba, RgbaImage};
use std::{fs, path::Path};
fn run(
    path: &Path,
    to: Format,
    mode: Option<GifTransparency>,
) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to,
            options: Options {
                gif_transparency: mode,
                ..Options::default()
            },
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
fn gif(frames: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = ::gif::Encoder::new(&mut bytes, 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
    for _ in 0..frames {
        encoder
            .write_frame(&::gif::Frame {
                width: 2,
                height: 1,
                buffer: std::borrow::Cow::Borrowed(&[0, 1]),
                ..::gif::Frame::default()
            })
            .unwrap();
    }
    encoder.into_inner().unwrap();
    bytes
}
#[test]
fn partial_alpha_needs_an_explicit_threshold_or_matte() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    RgbaImage::from_fn(2, 1, |x, _| {
        Rgba(if x == 0 {
            [255, 0, 0, 127]
        } else {
            [0, 0, 255, 128]
        })
    })
    .save(&input)
    .unwrap();
    let before = fs::read(&input).unwrap();
    assert!(matches!(
        run(&input, Format::Gif, None),
        Err(Error::InvalidOptions(_))
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let output = run(
        &input,
        Format::Gif,
        Some(GifTransparency::Threshold { cutoff: 128 }),
    )
    .unwrap();
    assert_eq!(
        output.gif_transparency,
        Some(GifTransparency::Threshold { cutoff: 128 })
    );
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.get_pixel(0, 0)[3], 0);
    assert_eq!(image.get_pixel(1, 0).0, [0, 0, 255, 255]);
    assert_eq!(fs::read(&input).unwrap(), before);
    RgbaImage::from_pixel(1, 1, Rgba([0, 0, 0, 128]))
        .save(&input)
        .unwrap();
    let output = run(&input, Format::Gif, Some(GifTransparency::Matte {})).unwrap();
    assert_eq!(
        image::open(output.output)
            .unwrap()
            .into_rgba8()
            .get_pixel(0, 0)
            .0,
        [127, 127, 127, 255]
    );
}
#[test]
fn binary_alpha_survives_colour_quantization_without_punching_opaque_holes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("colours.png");
    let raster = RgbaImage::from_fn(128, 96, |x, y| {
        Rgba([
            x as u8,
            (y * 2) as u8,
            (x * 7 + y * 13) as u8,
            if (x + y * 128) % 997 == 0 { 0 } else { 255 },
        ])
    });
    raster.save(&input).unwrap();
    let before = fs::read(&input).unwrap();
    let output = run(&input, Format::Gif, None).unwrap();
    let image = image::open(&output.output).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), raster.dimensions());
    for (source, target) in raster.pixels().zip(image.pixels()) {
        assert_eq!(source[3], target[3]);
    }
    assert_eq!(
        output.output_bytes,
        fs::metadata(output.output).unwrap().len()
    );
    assert_eq!(fs::read(input).unwrap(), before);
}
#[test]
fn still_gifs_keep_their_pixels_and_moving_ones_give_their_first_frame() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.gif");
    let original = gif(1);
    fs::write(&input, &original).unwrap();
    assert_eq!(
        inspect(&input, &Cancellation::default()).unwrap().format,
        Format::Gif
    );
    let output = run(&input, Format::Png, None).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(image.get_pixel(1, 0).0, [0, 0, 255, 255]);
    assert_eq!(fs::read(&input).unwrap(), original);
    fs::write(&input, gif(2)).unwrap();
    assert!(inspect(&input, &Cancellation::default()).unwrap().animated);
    // A still format holds the first frame, and the result says so.
    let still = run(&input, Format::Png, None).unwrap();
    assert!(
        still.notices[0].contains("first frame"),
        "{:?}",
        still.notices
    );
    let image = image::open(still.output).unwrap().into_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
    // A new GIF would silently stop moving.
    let count = fs::read_dir(dir.path()).unwrap().count();
    assert!(matches!(
        run(&input, Format::Gif, None),
        Err(Error::Animation)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), count);
}
#[test]
fn damaged_gifs_create_no_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("bad.gif");
    let original = gif(1);
    let mut cases = vec![original[..original.len() - 3].to_vec()];
    let mut bad = original.clone();
    bad[6..8].copy_from_slice(&u16::MAX.to_le_bytes());
    bad[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
    cases.push(bad);
    for block in [
        b"\x21\x01\x0c".as_slice(),
        b"\x21\xff\x0bICCRGBG1012\x05".as_slice(),
    ] {
        let mut bad = original.clone();
        let end = bad.len() - 1;
        bad.splice(end..end, block.iter().copied());
        cases.push(bad);
    }
    for bytes in cases {
        fs::write(&input, &bytes).unwrap();
        assert!(inspect(&input, &Cancellation::default()).is_err());
        assert!(run(&input, Format::Png, None).is_err());
        assert_eq!(fs::read(&input).unwrap(), bytes);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    for mode in [
        GifTransparency::Threshold { cutoff: 0 },
        GifTransparency::Matte {},
    ] {
        assert!(
            Options {
                gif_transparency: Some(mode),
                ..Options::default()
            }
            .validate(Format::Png)
            .is_err()
        );
    }
    assert!(
        Options {
            gif_transparency: Some(GifTransparency::Threshold { cutoff: 0 }),
            ..Options::default()
        }
        .validate(Format::Gif)
        .is_err()
    );
}
#[test]
fn profiled_exports_convert_to_srgb_and_keep_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("profile.png");
    let image = RgbaImage::from_pixel(4, 2, Rgba([180, 130, 90, 255]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder
        .set_icc_profile(moxcms::ColorProfile::new_display_p3().encode().unwrap())
        .unwrap();
    encoder
        .write_image(image.as_raw(), 4, 2, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&input, &bytes).unwrap();
    let output = run(&input, Format::Gif, None).unwrap();
    assert!(output.colour_converted);
    let pixel = image::open(output.output)
        .unwrap()
        .into_rgba8()
        .get_pixel(0, 0)
        .0;
    for (actual, expected) in pixel.into_iter().zip([189u8, 127, 83, 255]) {
        assert!(actual.abs_diff(expected) <= 2, "{pixel:?}");
    }
    assert_eq!(fs::read(input).unwrap(), bytes);
}

#[test]
fn comments_are_structured_offsets_are_clipped_and_cancellation_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("comment.gif");
    let mut bytes = gif(1);
    // Payload looks like extension/trailer markers but belongs to a comment.
    let comment = [0x21, 0xfe, 5, 0x21, 0xff, 0x3b, 0x2c, 0x00, 0x00];
    let insert = 13 + 6;
    bytes.splice(insert..insert, comment);
    fs::write(&input, &bytes).unwrap();
    assert_eq!(inspect(&input, &Cancellation::default()).unwrap().width, 2);
    let cancel = Cancellation::default();
    cancel.cancel();
    let request = Request {
        protocol: 1,
        input: input.clone(),
        to: Format::Png,
        options: Options::default(),
        output_dir: None,
        watermark_input: None,
    };
    assert!(matches!(
        convert(&request, &cancel, &|_| {}),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read(&input).unwrap(), bytes);
    let mut offset = gif(1);
    let descriptor = offset[19..].iter().position(|b| *b == 0x2c).unwrap() + 19;
    offset[descriptor + 1] = 1; // first image left offset
    fs::write(&input, &offset).unwrap();
    // Drawn where the file says, as browsers do: the left column stays empty
    // and what falls past the right edge is cut off.
    let output = run(&input, Format::Png, None).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.width(), 2);
    assert_eq!(image.get_pixel(0, 0)[3], 0);
    assert_eq!(image.get_pixel(1, 0).0, [255, 0, 0, 255]);
}

#[test]
fn settings_no_viewer_honours_do_not_stop_a_gif() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("odd.gif");
    let original = gif(1);
    let mut shape = original.clone();
    shape[12] = 1; // pixel aspect ratio
    let mut cases = vec![shape];
    for block in [
        b"\x21\xff\x0bICCRGBG1012\x01a\0".as_slice(),
        b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0".as_slice(),
    ] {
        let mut extra = original.clone();
        let end = extra.len() - 1;
        extra.splice(end..end, block.iter().copied());
        cases.push(extra);
    }
    cases.push(original[..original.len() - 1].to_vec()); // no end marker
    for bytes in cases {
        fs::write(&input, &bytes).unwrap();
        let output = run(&input, Format::Png, None).unwrap();
        let image = image::open(output.output).unwrap().into_rgba8();
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(image.get_pixel(1, 0).0, [0, 0, 255, 255]);
    }
}

#[test]
fn small_interlaced_images_use_full_frame_lzw_buffers_and_restore_row_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("interlaced.gif");
    let mut bytes = Vec::new();
    let mut encoder = ::gif::Encoder::new(&mut bytes, 25, 17, &[180, 50, 90, 10, 20, 30]).unwrap();
    let mut order = Vec::new();
    for (start, step) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
        for y in (start..17).step_by(step) {
            order.extend(std::iter::repeat_n((y % 2) as u8, 25));
        }
    }
    encoder
        .write_frame(&::gif::Frame {
            width: 25,
            height: 17,
            interlaced: true,
            buffer: std::borrow::Cow::Owned(order),
            ..Default::default()
        })
        .unwrap();
    encoder.into_inner().unwrap();
    fs::write(&path, &bytes).unwrap();
    let output = run(&path, Format::Png, None).unwrap();
    let raster = image::open(output.output).unwrap().into_rgba8();
    for (x, y, pixel) in raster.enumerate_pixels() {
        assert_eq!(
            pixel.0,
            if y % 2 == 0 {
                [180, 50, 90, 255]
            } else {
                [10, 20, 30, 255]
            },
            "{x},{y}"
        );
    }
    assert_eq!(fs::read(path).unwrap(), bytes);
}
