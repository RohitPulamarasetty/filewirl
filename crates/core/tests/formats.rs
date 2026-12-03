use filewirl_core::{
    Cancellation, ColourPolicy, Error, Format, Options, Request, convert, inspect,
};
use image::{DynamicImage, ImageEncoder, LumaA, Rgba, RgbaImage};
use std::{fs, io::Cursor, path::Path};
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
fn tiff_bytes() -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(RgbaImage::from_fn(3, 2, |x, y| {
        Rgba([
            (12 + x * 40) as u8,
            (34 + y * 30) as u8,
            56,
            (78 + x * 20 + y * 5) as u8,
        ])
    }))
    .write_to(&mut out, image::ImageFormat::Tiff)
    .unwrap();
    out.into_inner()
}
fn ifd(bytes: &[u8]) -> (usize, usize) {
    assert_eq!(&bytes[..2], b"II");
    let at = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let count = u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) as usize;
    (at, count)
}
fn add_tag(mut bytes: Vec<u8>, tag: u16, value: u16) -> Vec<u8> {
    let (at, count) = ifd(&bytes);
    let mut entries = bytes[at + 2..at + 2 + count * 12]
        .as_chunks::<12>()
        .0
        .iter()
        .map(|entry| entry.to_vec())
        .collect::<Vec<_>>();
    let mut entry = Vec::new();
    entry.extend(tag.to_le_bytes());
    entry.extend(3u16.to_le_bytes());
    entry.extend(1u32.to_le_bytes());
    entry.extend(value.to_le_bytes());
    entry.extend([0, 0]);
    entries.push(entry);
    entries.sort_by_key(|entry| u16::from_le_bytes(entry[..2].try_into().unwrap()));
    let offset = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&offset.to_le_bytes());
    bytes.extend((entries.len() as u16).to_le_bytes());
    for entry in entries {
        bytes.extend(entry);
    }
    bytes.extend([0; 4]);
    bytes
}
#[test]
fn tiff_orientation_is_applied_once_and_rgb_alpha_pixels_are_lossless() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("oriented.tif");
    let bytes = add_tag(tiff_bytes(), 274, 6);
    fs::write(&path, &bytes).unwrap();
    let info = inspect(&path, &Cancellation::default()).unwrap();
    assert_eq!((info.width, info.height), (2, 3));
    assert!(info.orientation_normalized);
    let output = run(&path, Format::Png, Options::default()).unwrap();
    let pixels = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(pixels.dimensions(), (2, 3));
    for (x, y, pixel) in pixels.enumerate_pixels() {
        let original_x = y;
        let original_y = 1 - x;
        assert_eq!(
            pixel.0,
            [
                (12 + original_x * 40) as u8,
                (34 + original_y * 30) as u8,
                56,
                (78 + original_x * 20 + original_y * 5) as u8
            ]
        );
    }
    assert_eq!(fs::read(path).unwrap(), bytes);
}
#[test]
fn multipage_subimage_and_unmanaged_tiff_colour_are_not_silently_flattened() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("input.tiff");
    let mut multi = tiff_bytes();
    let (at, count) = ifd(&multi);
    multi[at + 2 + count * 12..at + 6 + count * 12].copy_from_slice(&(at as u32).to_le_bytes());
    for (bytes, animation) in [
        (multi, true),
        (add_tag(tiff_bytes(), 330, 8), true),
        (add_tag(tiff_bytes(), 301, 1), false),
    ] {
        fs::write(&path, &bytes).unwrap();
        let error = run(&path, Format::Png, Options::default()).unwrap_err();
        if animation {
            assert!(matches!(error, Error::Animation));
        } else {
            assert!(matches!(error, Error::Colour));
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}
#[test]
fn bmp_requires_explicit_srgb_conversion_for_icc_images_and_preserves_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiled.png");
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let source = RgbaImage::from_pixel(3, 2, Rgba([180, 130, 90, 123]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile).unwrap();
    encoder
        .write_image(source.as_raw(), 3, 2, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        run(&path, Format::Bmp, Options::default()),
        Err(Error::InvalidOptions(_))
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let output = run(
        &path,
        Format::Bmp,
        Options {
            colour_policy: ColourPolicy::Srgb,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(output.colour_converted && !output.icc_preserved);
    let image = image::open(output.output).unwrap().into_rgba8();
    for p in image.pixels() {
        for (actual, expected) in p.0[..3].iter().zip([189u8, 127, 83]) {
            assert!(actual.abs_diff(expected) <= 2);
        }
        assert_eq!(p[3], 123);
    }
    assert_eq!(fs::read(&path).unwrap(), bytes);
}
#[test]
fn gray_alpha_png_survives_all_lossless_format_routes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gray-alpha.png");
    let source = image::ImageBuffer::from_fn(5, 3, |x, y| {
        LumaA([(20 + x * 40 + y * 20) as u8, (x * 20 + y * 30) as u8])
    });
    source.save(&path).unwrap();
    let original = image::open(&path).unwrap().into_rgba8();
    for format in [Format::Png, Format::Webp, Format::Tiff, Format::Bmp] {
        let output = run(&path, format, Options::default()).unwrap();
        assert_eq!(
            image::open(output.output).unwrap().into_rgba8().as_raw(),
            original.as_raw()
        );
    }
}
#[test]
fn linked_or_custom_bmp_profiles_are_rejected_without_touching_a_profile_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("custom.bmp");
    let sentinel = dir.path().join("must-not-open.icc");
    fs::write(&sentinel, b"untouched").unwrap();
    let mut bytes = Vec::new();
    image::codecs::bmp::BmpEncoder::new(&mut bytes)
        .write_image(&[1, 2, 3, 4], 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    bytes[70..74].copy_from_slice(&0x4c494e4bu32.to_le_bytes());
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        run(&path, Format::Png, Options::default()),
        Err(Error::Colour)
    ));
    assert_eq!(fs::read(sentinel).unwrap(), b"untouched");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
#[test]
fn big_endian_classic_tiff_has_the_same_rgb_samples() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("big-endian.tiff");
    let mut bytes = b"MM\0*\0\0\0\x08".to_vec();
    let entries = [
        (256, 4, 1, 1u32.to_be_bytes()),
        (257, 4, 1, 1u32.to_be_bytes()),
        (258, 3, 3, 122u32.to_be_bytes()),
        (259, 3, 1, [0, 1, 0, 0]),
        (262, 3, 1, [0, 2, 0, 0]),
        (273, 4, 1, 128u32.to_be_bytes()),
        (277, 3, 1, [0, 3, 0, 0]),
        (278, 4, 1, 1u32.to_be_bytes()),
        (279, 4, 1, 3u32.to_be_bytes()),
    ];
    bytes.extend(9u16.to_be_bytes());
    for (tag, kind, count, value) in entries {
        bytes.extend((tag as u16).to_be_bytes());
        bytes.extend((kind as u16).to_be_bytes());
        bytes.extend((count as u32).to_be_bytes());
        bytes.extend(value);
    }
    bytes.extend([0; 4]);
    bytes.extend([0, 8, 0, 8, 0, 8]);
    bytes.extend([12, 34, 56]);
    fs::write(&path, &bytes).unwrap();
    let output = run(&path, Format::Png, Options::default()).unwrap();
    assert_eq!(
        image::open(output.output)
            .unwrap()
            .into_rgb8()
            .get_pixel(0, 0)
            .0,
        [12, 34, 56]
    );
}
