use filewirl_core::{
    Cancellation, ColourPolicy, Error, Format, Options, Request, convert, inspect, make_preview,
};
use image::{DynamicImage, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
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
fn ico(images: &[(Vec<u8>, u32, u32, image::ExtendedColorType)]) -> Vec<u8> {
    let frames: Vec<_> = images
        .iter()
        .map(|(bytes, w, h, colour)| {
            image::codecs::ico::IcoFrame::with_encoded(bytes.clone(), *w, *h, *colour).unwrap()
        })
        .collect();
    let mut bytes = Vec::new();
    image::codecs::ico::IcoEncoder::new(&mut bytes)
        .encode_images(&frames)
        .unwrap();
    bytes
}
fn png(raster: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            raster.as_raw(),
            raster.width(),
            raster.height(),
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    bytes
}
#[test]
fn imports_choose_largest_area_before_colour_depth_and_keep_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed.ico");
    let small = png(&RgbaImage::from_pixel(16, 16, Rgba([240, 20, 40, 120])));
    let mut bmp = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(RgbImage::from_pixel(32, 32, Rgb([20, 70, 140])))
        .write_to(&mut bmp, image::ImageFormat::Bmp)
        .unwrap();
    let mut dib = bmp.into_inner()[14..].to_vec();
    dib[8..12].copy_from_slice(&64u32.to_le_bytes());
    dib.extend([0; 128]);
    let original = ico(&[
        (small, 16, 16, image::ExtendedColorType::Rgba8),
        (dib, 32, 32, image::ExtendedColorType::Rgb8),
    ]);
    fs::write(&path, &original).unwrap();
    let info = inspect(&path, &Cancellation::default()).unwrap();
    assert_eq!((info.width, info.height), (32, 32));
    assert_eq!(info.icon_images.len(), 2);
    assert!(info.icon_images[1].selected);
    let output = run(&path, Format::Png, Options::default()).unwrap();
    let raster = image::open(output.output).unwrap().into_rgba8();
    assert!(raster.pixels().all(|p| p.0 == [20, 70, 140, 255]));
    let preview = make_preview(&path, 20, 20, &Cancellation::default()).unwrap();
    assert_eq!((preview.width, preview.height), (20, 20));
    assert_eq!(fs::read(path).unwrap(), original);
}
#[test]
fn icon_sets_contain_the_image_at_each_requested_size_without_implicit_enlargement() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.png");
    let raster = RgbaImage::from_pixel(64, 32, Rgba([40, 80, 120, 128]));
    raster.save(&source).unwrap();
    let before = fs::read(&source).unwrap();
    let result = run(
        &source,
        Format::Ico,
        Options {
            icon_sizes: vec![64, 16, 32],
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!((result.width, result.height), (64, 64));
    assert_eq!(
        result
            .icon_images
            .iter()
            .map(|image| image.width)
            .collect::<Vec<_>>(),
        [16, 32, 64]
    );
    let bytes = fs::read(&result.output).unwrap();
    for index in 0..3 {
        let offset = 6 + index * 16;
        let width = bytes[offset] as u32;
        let length =
            u32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap()) as usize;
        let start =
            u32::from_le_bytes(bytes[offset + 12..offset + 16].try_into().unwrap()) as usize;
        let image = image::load_from_memory(&bytes[start..start + length])
            .unwrap()
            .into_rgba8();
        assert_eq!(image.dimensions(), (width, width));
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(image.get_pixel(width / 2, width / 2).0, [40, 80, 120, 128]);
    }
    assert_eq!(fs::read(&source).unwrap(), before);
    RgbaImage::from_pixel(2, 1, Rgba([100, 120, 140, 255]))
        .save(&source)
        .unwrap();
    for (enlarge, expected) in [(false, 2), (true, 8)] {
        let result = run(
            &source,
            Format::Ico,
            Options {
                icon_sizes: vec![8],
                allow_upscale: enlarge,
                ..Options::default()
            },
        )
        .unwrap();
        let image = image::open(result.output).unwrap().into_rgba8();
        let visible = image.pixels().filter(|p| p[3] > 0).count();
        assert_eq!(visible, expected * expected / 2);
    }
}
#[test]
fn png_icon_profiles_are_read_and_srgb_exports_are_explicit() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("profile.ico");
    let raster = RgbaImage::from_pixel(20, 10, Rgba([180, 130, 90, 127]));
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile).unwrap();
    encoder
        .write_image(raster.as_raw(), 20, 10, image::ExtendedColorType::Rgba8)
        .unwrap();
    let original = ico(&[(bytes, 20, 10, image::ExtendedColorType::Rgba8)]);
    fs::write(&source, &original).unwrap();
    assert!(
        inspect(&source, &Cancellation::default())
            .unwrap()
            .has_icc_profile
    );
    assert!(matches!(
        run(&source, Format::Ico, Options::default()),
        Err(Error::InvalidOptions(_))
    ));
    let retained = run(&source, Format::Png, Options::default()).unwrap();
    assert!(retained.icc_preserved);
    let output = run(
        &source,
        Format::Ico,
        Options {
            colour_policy: ColourPolicy::Srgb,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(output.colour_converted && !output.icc_preserved);
    let image = image::open(output.output).unwrap().into_rgba8();
    let pixel = image.get_pixel(0, 0).0;
    for (actual, expected) in pixel.into_iter().zip([189u8, 127, 83, 127]) {
        assert!(actual.abs_diff(expected) <= 2, "{pixel:?}");
    }
    assert_eq!(fs::read(source).unwrap(), original);
}
#[test]
fn hostile_directories_and_invalid_sizes_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.ico");
    let good = ico(&[(
        png(&RgbaImage::from_pixel(16, 16, Rgba([30, 40, 50, 60]))),
        16,
        16,
        image::ExtendedColorType::Rgba8,
    )]);
    let mut cases = vec![vec![0, 0, 1, 0, 65, 0], good[..20].to_vec()];
    let mut bad = good.clone();
    bad[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
    cases.push(bad);
    let mut bad = good.clone();
    bad[6] = 1;
    cases.push(bad);
    let mut bad = good.clone();
    bad[22 + 16..22 + 20].copy_from_slice(&512u32.to_be_bytes());
    cases.push(bad);
    for bytes in cases {
        fs::write(&path, &bytes).unwrap();
        assert!(inspect(&path, &Cancellation::default()).is_err());
        assert!(run(&path, Format::Png, Options::default()).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    for sizes in [vec![0], vec![257], vec![16, 16], (1..=17).collect()] {
        assert!(matches!(
            Options {
                icon_sizes: sizes,
                ..Options::default()
            }
            .validate(Format::Ico),
            Err(Error::InvalidOptions(_))
        ));
    }
    assert!(
        Options {
            icon_sizes: vec![16],
            ..Options::default()
        }
        .validate(Format::Png)
        .is_err()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn dib_alpha_uses_windows_legacy_fallback_or_real_alpha_and_refuses_xor_inversion() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("alpha.ico");
    fn bitmap(pixels: &[[u8; 4]], mask: u8) -> Vec<u8> {
        let mut data = vec![0u8; 40];
        data[..4].copy_from_slice(&40u32.to_le_bytes());
        data[4..8].copy_from_slice(&(pixels.len() as u32).to_le_bytes());
        data[8..12].copy_from_slice(&2u32.to_le_bytes());
        data[12..14].copy_from_slice(&1u16.to_le_bytes());
        data[14..16].copy_from_slice(&32u16.to_le_bytes());
        for pixel in pixels {
            data.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
        data.extend([mask, 0, 0, 0]);
        data
    }
    // All-zero alpha is 0RGB: the AND mask controls opaque/transparent pixels.
    let bytes = ico(&[(
        bitmap(&[[0, 0, 0, 0], [20, 60, 100, 0]], 0x80),
        2,
        1,
        image::ExtendedColorType::Rgba8,
    )]);
    fs::write(&input, &bytes).unwrap();
    let output = run(&input, Format::Png, Options::default()).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 0]);
    assert_eq!(image.get_pixel(1, 0).0, [20, 60, 100, 255]);
    // Meaningful alpha ignores the legacy compatibility mask, even if it conflicts.
    let bytes = ico(&[(
        bitmap(&[[50, 70, 90, 0], [20, 60, 100, 128]], 0xc0),
        2,
        1,
        image::ExtendedColorType::Rgba8,
    )]);
    fs::write(&input, &bytes).unwrap();
    let output = run(&input, Format::Png, Options::default()).unwrap();
    let image = image::open(output.output).unwrap().into_rgba8();
    assert_eq!(image.get_pixel(0, 0).0, [50, 70, 90, 0]);
    assert_eq!(image.get_pixel(1, 0).0, [20, 60, 100, 128]);
    let bytes = ico(&[(
        bitmap(&[[255, 255, 255, 0], [20, 60, 100, 0]], 0x80),
        2,
        1,
        image::ExtendedColorType::Rgba8,
    )]);
    fs::write(&input, &bytes).unwrap();
    let count = fs::read_dir(dir.path()).unwrap().count();
    assert!(run(&input, Format::Png, Options::default()).is_err());
    assert_eq!(fs::read(&input).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), count);
}
/// Common libraries store opaque icon pictures as PNG without an alpha channel.
#[test]
fn png_icons_without_an_alpha_channel_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("opaque.ico");
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            RgbImage::from_pixel(16, 11, Rgb([200, 60, 30])).as_raw(),
            16,
            11,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    // The directory says 32 bits, as those writers do.
    let mut original = ico(&[(bytes, 16, 11, image::ExtendedColorType::Rgba8)]);
    original[12..14].copy_from_slice(&32u16.to_le_bytes());
    fs::write(&source, &original).unwrap();
    let output = run(&source, Format::Png, Options::default()).unwrap();
    let image = image::open(output.output).unwrap().into_rgb8();
    assert_eq!(image.dimensions(), (16, 11));
    assert!(image.pixels().all(|p| p.0 == [200, 60, 30]));
    assert_eq!(fs::read(source).unwrap(), original);
}
