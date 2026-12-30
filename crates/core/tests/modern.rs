// AVIF, JPEG XL and JPEG 2000 inputs through the shared decode path, with
// real encoder output from tests/fixtures/modern.
use exif::{Field, In, Rational, Tag, Value};
use filewirl_core::{
    Cancellation, Error, Format, Options, Request, SplitOperation, SplitOptions, SplitRequest,
    convert, inspect, inspect_metadata, split_image,
};
#[cfg_attr(not(target_os = "macos"), allow(unused_imports))]
use image::{GenericImageView, RgbaImage};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/modern")
        .join(name)
}
/// A private copy, so outputs land beside it and the fixture stays untouched.
fn copy(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::copy(fixture(name), &path).unwrap();
    path
}
fn run(path: &Path, to: Format) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to,
            options: Options::default(),
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
fn rgba(path: &Path) -> RgbaImage {
    image::open(path).unwrap().to_rgba8()
}
fn source() -> RgbaImage {
    rgba(&fixture("source.png"))
}
fn max_colour_error(a: &RgbaImage, b: &RgbaImage) -> u8 {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels()
        .zip(b.pixels())
        .flat_map(|(p, q)| (0..3).map(move |c| p.0[c].abs_diff(q.0[c])))
        .max()
        .unwrap()
}
fn alpha_rows(image: &RgbaImage) -> (Vec<u8>, Vec<u8>) {
    let half = image.height() / 2;
    let mut top: Vec<u8> = image
        .rows()
        .take(half as usize)
        .flatten()
        .map(|p| p.0[3])
        .collect();
    let mut bottom: Vec<u8> = image
        .rows()
        .skip(half as usize)
        .flatten()
        .map(|p| p.0[3])
        .collect();
    top.dedup();
    bottom.dedup();
    (top, bottom)
}

#[test]
fn apple_avif_keeps_its_transparency_and_colour() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "apple-alpha.avif");
    let before = fs::read(&input).unwrap();
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Avif, 24, 16)
    );
    assert!(info.has_alpha && info.colour_editable);
    let done = run(&input, Format::Png).unwrap();
    let out = rgba(&done.output);
    // Apple labels AVIF alpha with the HEVC name; it must not be dropped.
    assert_eq!(alpha_rows(&out), (vec![255], vec![128]));
    assert!(max_colour_error(&out, &source()) <= 16);
    assert_eq!(fs::read(&input).unwrap(), before);
}

#[test]
fn avif_location_is_reported_and_removed_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "gps.avif");
    let report = inspect_metadata(&input, &Cancellation::default()).unwrap();
    assert!(report.has_gps);
    assert!(report.fields.iter().any(|f| f.name == "Make"));
    // HEIF ignores EXIF orientation; irot 0 means the stored pixels are upright.
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.width, info.height, info.orientation_normalized),
        (24, 16, false)
    );
    let done = run(&input, Format::Jpeg).unwrap();
    assert_eq!((done.width, done.height), (24, 16));
    assert!(
        !inspect_metadata(&done.output, &Cancellation::default())
            .unwrap()
            .has_gps
    );
}

#[test]
fn jpeg_2000_keeps_alpha_and_profile() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "alpha.jp2");
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height),
        (Format::Jp2, 24, 16)
    );
    assert!(info.has_alpha && info.has_icc_profile);
    let out = rgba(&run(&input, Format::Png).unwrap().output);
    assert_eq!(alpha_rows(&out), (vec![255], vec![128]));
    assert!(max_colour_error(&out, &source()) <= 3);
}

fn uuid_exif_box() -> Vec<u8> {
    let latitude = Field {
        tag: Tag::GPSLatitude,
        ifd_num: In::PRIMARY,
        value: Value::Rational(vec![
            Rational { num: 12, denom: 1 },
            Rational { num: 30, denom: 1 },
            Rational { num: 0, denom: 1 },
        ]),
    };
    let reference = Field {
        tag: Tag::GPSLatitudeRef,
        ifd_num: In::PRIMARY,
        value: Value::Ascii(vec![b"N".to_vec()]),
    };
    let mut writer = exif::experimental::Writer::new();
    writer.push_field(&latitude);
    writer.push_field(&reference);
    let mut tiff = std::io::Cursor::new(Vec::new());
    writer.write(&mut tiff, false).unwrap();
    let body = [b"JpgTiffExif->JP2".as_slice(), &tiff.into_inner()].concat();
    [
        ((body.len() + 8) as u32).to_be_bytes().as_slice(),
        b"uuid",
        &body,
    ]
    .concat()
}

#[test]
fn jpeg_2000_exif_location_is_found_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("located.jp2");
    let mut bytes = fs::read(fixture("alpha.jp2")).unwrap();
    assert!(
        inspect_metadata(&fixture("alpha.jp2"), &Cancellation::default())
            .unwrap()
            .fields
            .is_empty()
    );
    // Writers place the box before the codestream, which may run to the end.
    let at = bytes.windows(4).position(|w| w == b"jp2c").unwrap() - 4;
    bytes.splice(at..at, uuid_exif_box());
    fs::write(&input, &bytes).unwrap();
    assert!(
        inspect_metadata(&input, &Cancellation::default())
            .unwrap()
            .has_gps
    );
    let done = run(&input, Format::Webp).unwrap();
    assert!(
        !inspect_metadata(&done.output, &Cancellation::default())
            .unwrap()
            .has_gps
    );
    assert_eq!(fs::read(&input).unwrap(), bytes);
}

#[test]
fn jpeg_xl_decodes_to_the_expected_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "tiny.jxl");
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height, info.has_alpha),
        (Format::Jxl, 240, 135, false)
    );
    let out = rgba(&run(&input, Format::Png).unwrap().output);
    assert_eq!(out.get_pixel(0, 0).0, [6, 6, 6, 255]);
    assert_eq!(out.get_pixel(1, 0).0, [12, 12, 12, 255]);
}

#[test]
fn modern_inputs_work_with_other_operations() {
    let dir = tempfile::tempdir().unwrap();
    let names: &[&str] = if cfg!(target_os = "macos") {
        &["apple-alpha.avif", "alpha.jp2", "tiny.jxl", "alpha.heic"]
    } else {
        &["apple-alpha.avif", "alpha.jp2", "tiny.jxl"]
    };
    for &name in names {
        let input = copy(dir.path(), name);
        let done = split_image(
            &SplitRequest {
                protocol: 1,
                operation: SplitOperation::SplitImage,
                input: input.clone(),
                options: SplitOptions::default(),
                output_dir: None,
            },
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(done.tiles, 4, "{name}");
        assert_eq!(fs::read_dir(&done.output).unwrap().count(), 4);
    }
}

#[test]
fn animated_avif_and_compressed_jxl_metadata_are_refused_not_guessed() {
    let dir = tempfile::tempdir().unwrap();
    // The same still image, declared as an image sequence.
    let mut bytes = fs::read(fixture("apple-alpha.avif")).unwrap();
    let ftyp = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
    let at = bytes[..ftyp].windows(4).position(|w| w == b"mif1").unwrap();
    bytes[at..at + 4].copy_from_slice(b"avis");
    let path = dir.path().join("sequence.avif");
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        inspect(&path, &Cancellation::default()),
        Err(Error::Animation)
    ));
    // A JPEG XL container whose EXIF is Brotli-compressed.
    let codestream = fs::read(fixture("tiny.jxl")).unwrap();
    let boxed = |kind: &[u8], body: &[u8]| {
        [
            ((body.len() + 8) as u32).to_be_bytes().as_slice(),
            kind,
            body,
        ]
        .concat()
    };
    let container = [
        b"\x00\x00\x00\x0cJXL \r\n\x87\n".as_slice(),
        &boxed(b"ftyp", b"jxl \0\0\0\0jxl "),
        &boxed(b"brob", b"Exif\x06"),
        &boxed(b"jxlc", &codestream),
    ]
    .concat();
    let path = dir.path().join("compressed.jxl");
    fs::write(&path, &container).unwrap();
    assert_eq!(inspect(&path, &Cancellation::default()).unwrap().width, 240);
    assert!(inspect_metadata(&path, &Cancellation::default()).is_err());
    // Removing metadata needs no reading of it.
    run(&path, Format::Png).unwrap();
}

/// Mean absolute difference per channel. System HEVC decoders upsample
/// chroma differently between macOS releases, which moves single pixels at
/// sharp edges a lot but the image as a whole very little; a wrong
/// orientation, colour space or alpha moves the mean by tens of levels.
fn mean_difference(a: &RgbaImage, b: &RgbaImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions());
    let total: u64 = a
        .pixels()
        .zip(b.pixels())
        .flat_map(|(p, q)| (0..4).map(move |c| u64::from(p.0[c].abs_diff(q.0[c]))))
        .sum();
    total as f64 / (a.width() * a.height() * 4) as f64
}

/// The fixtures are only 24 × 16, so edge pixels are a large share of the
/// image: macOS 15 differs from the reference by about 4 levels on average.
/// Wrong orientation, colour space or alpha differ by tens of levels, and the
/// alpha rows and dimensions are checked exactly below.
const HEIC_TOLERANCE: f64 = 8.0;

/// Every Mac opens HEIC. Elsewhere it depends on what is installed, so a runner
/// known to have the codec says so in `FILEWIRL_REQUIRE_HEIC`.
fn heic_opens_here() -> bool {
    let required = cfg!(target_os = "macos") || std::env::var_os("FILEWIRL_REQUIRE_HEIC").is_some();
    match inspect(&fixture("gps.heic"), &Cancellation::default()) {
        Ok(_) => true,
        Err(Error::CodecUnavailable(why)) if !required => {
            assert!(why.contains("Install"), "a way forward: {why}");
            false
        }
        Err(e) => panic!("HEIC must open here: {e}"),
    }
}

#[test]
fn heic_matches_the_system_decoder_upright_and_with_alpha() {
    if !heic_opens_here() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "alpha.heic");
    let before = fs::read(&input).unwrap();
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height, info.has_alpha),
        (Format::Heif, 24, 16, true)
    );
    let out = rgba(&run(&input, Format::Png).unwrap().output);
    let difference = mean_difference(&out, &rgba(&fixture("alpha-heic-apple.png")));
    assert!(
        difference <= HEIC_TOLERANCE,
        "differs by {difference:.2} on average"
    );
    let (top, bottom) = alpha_rows(&out);
    assert!(
        top.iter().all(|a| *a >= 253) && bottom.iter().all(|a| a.abs_diff(128) <= 2),
        "transparency is {top:?} over {bottom:?}"
    );
    assert_eq!(fs::read(&input).unwrap(), before);
    // `irot` turns the stored 24 × 16 pixels upright.
    let input = copy(dir.path(), "gps.heic");
    let info = inspect(&input, &Cancellation::default()).unwrap();
    assert_eq!((info.width, info.height), (16, 24));
    let out = rgba(&run(&input, Format::Png).unwrap().output);
    let difference = mean_difference(&out, &rgba(&fixture("gps-heic-apple.png")));
    assert!(
        difference <= HEIC_TOLERANCE,
        "differs by {difference:.2} on average"
    );
    assert!(
        inspect_metadata(&input, &Cancellation::default())
            .unwrap()
            .has_gps
    );
    let jpeg = run(&input, Format::Jpeg).unwrap();
    assert!(
        !inspect_metadata(&jpeg.output, &Cancellation::default())
            .unwrap()
            .has_gps
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn heic_explains_that_the_platform_codec_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "gps.heic");
    // A computer with libheif and its HEVC plugin reads the file; one without
    // must say the codec is missing, never call the file damaged.
    match inspect(&input, &Cancellation::default()) {
        Ok(_) | Err(Error::CodecUnavailable(_)) => {}
        Err(other) => panic!("unexpected: {other}"),
    }
}

#[test]
fn heic_sequences_are_refused_not_reduced_to_a_still() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = fs::read(fixture("alpha.heic")).unwrap();
    let ftyp = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
    // Rewrite every brand as a sequence brand.
    for at in (8..ftyp).step_by(4).filter(|&at| at != 12) {
        bytes[at..at + 4].copy_from_slice(b"msf1");
    }
    let path = dir.path().join("sequence.heic");
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(
        inspect(&path, &Cancellation::default()),
        Err(Error::Animation)
    ));
}

#[test]
fn truncated_and_corrupted_modern_files_fail_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "apple-alpha.avif",
        "gps.avif",
        "alpha.jp2",
        "tiny.jxl",
        "alpha.heic",
        "gps.heic",
    ] {
        let bytes = fs::read(fixture(name)).unwrap();
        let ext = name.rsplit('.').next().unwrap();
        // AV1 and system-codec pixel decoding run in a worker process; see the CLI tests.
        let decode = !matches!(ext, "avif" | "heic");
        for cut in [bytes.len() / 3, bytes.len() * 2 / 3, bytes.len() - 1] {
            let path = dir.path().join(format!("cut-{cut}.{ext}"));
            fs::write(&path, &bytes[..cut]).unwrap();
            let _ = inspect(&path, &Cancellation::default());
            let _ = inspect_metadata(&path, &Cancellation::default());
            if decode {
                assert!(run(&path, Format::Png).is_err(), "{name} cut at {cut}");
            }
        }
        // Flipped bytes must fail or decode; never panic.
        for at in (16..bytes.len()).step_by(7) {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x5a;
            let path = dir.path().join(format!("damaged-{at}.{ext}"));
            fs::write(&path, &damaged).unwrap();
            let _ = inspect(&path, &Cancellation::default());
            let _ = inspect_metadata(&path, &Cancellation::default());
            if decode {
                let _ = run(&path, Format::Png);
            }
        }
        assert_eq!(
            filewirl_core::decodes_out_of_process(&fixture(name)),
            !decode
        );
    }
}

fn run_with(path: &Path, to: Format, options: Options) -> Result<filewirl_core::Completed, Error> {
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

#[test]
fn avif_output_round_trips_with_alpha_and_quality() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "source.png");
    let done = run(&input, Format::Avif).unwrap();
    assert_eq!(done.output.extension().unwrap(), "avif");
    assert_eq!(done.quality, Some(70));
    let info = inspect(&done.output, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height, info.has_alpha),
        (Format::Avif, 24, 16, true)
    );
    let back = rgba(&run(&done.output, Format::Png).unwrap().output);
    assert_eq!(alpha_rows(&back), (vec![255], vec![128]));
    assert!(max_colour_error(&back, &source()) <= 8);
    // Lower quality gives a smaller file.
    let low = run_with(
        &input,
        Format::Avif,
        Options {
            quality: Some(20),
            ..Options::default()
        },
    )
    .unwrap();
    assert!(low.output_bytes < done.output_bytes);
}

#[test]
fn avif_output_refuses_what_it_cannot_keep() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "source.png");
    let mut options = Options::default();
    options.metadata.location = true;
    assert!(matches!(
        run_with(&input, Format::Avif, options),
        Err(Error::InvalidOptions(_))
    ));
}

/// Decodes a JPEG XL output through Filewirl and back to PNG.
fn jxl_pixels(path: &Path) -> RgbaImage {
    rgba(&run(path, Format::Png).unwrap().output)
}

#[test]
fn jxl_output_is_lossless_for_colour_grey_alpha_and_many_groups() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "source.png");
    let done = run(&input, Format::Jxl).unwrap();
    assert_eq!(done.output.extension().unwrap(), "jxl");
    assert_eq!(done.quality, None);
    let info = inspect(&done.output, &Cancellation::default()).unwrap();
    assert_eq!(
        (info.format, info.width, info.height, info.has_alpha),
        (Format::Jxl, 24, 16, true)
    );
    assert_eq!(jxl_pixels(&done.output), source());

    // Noise across several 256-pixel groups, opaque, translucent and grey.
    let mut seed = 0x9e37_79b9_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let noisy = RgbaImage::from_fn(600, 300, |_, _| image::Rgba(next().to_le_bytes()));
    let path = dir.path().join("noise.png");
    noisy.save(&path).unwrap();
    let done = run(&path, Format::Jxl).unwrap();
    assert_eq!(jxl_pixels(&done.output), noisy);

    let grey = image::GrayImage::from_fn(300, 7, |x, y| image::Luma([((x * 7) ^ (y * 31)) as u8]));
    let path = dir.path().join("grey.png");
    grey.save(&path).unwrap();
    let done = run(&path, Format::Jxl).unwrap();
    let expected = image::DynamicImage::ImageLuma8(grey).to_rgba8();
    assert_eq!(jxl_pixels(&done.output), expected);
}

#[test]
fn jxl_output_refuses_what_it_cannot_keep_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let input = copy(dir.path(), "source.png");
    let before = fs::read(&input).unwrap();
    let mut options = Options::default();
    options.metadata.location = true;
    for options in [
        options,
        Options {
            quality: Some(80),
            ..Options::default()
        },
        Options {
            target_bytes: Some(10_000),
            ..Options::default()
        },
    ] {
        assert!(matches!(
            run_with(&input, Format::Jxl, options),
            Err(Error::InvalidOptions(_))
        ));
    }
    // A single row or column cannot be written by the encoder.
    let thin = dir.path().join("thin.png");
    RgbaImage::new(1, 9).save(&thin).unwrap();
    assert!(matches!(
        run(&thin, Format::Jxl),
        Err(Error::InvalidOptions(_))
    ));
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["source.png", "thin.png"]);
    assert_eq!(fs::read(&input).unwrap(), before);
}

/// A smooth 256×192 gradient with a translucent lower half.
fn gradient(dir: &Path) -> (PathBuf, RgbaImage) {
    let image = RgbaImage::from_fn(256, 192, |x, y| {
        image::Rgba([
            x as u8,
            (y * 4 / 3) as u8,
            (255 - x) as u8,
            if y < 96 { 255 } else { 128 },
        ])
    });
    let path = dir.join("gradient.png");
    image.save(&path).unwrap();
    (path, image)
}

/// A system encoder may lose detail, but a flat colour has none to lose: it has
/// to come back as the same colour, not a little redder or darker.
#[test]
fn heic_output_keeps_flat_colours() {
    if !heic_opens_here() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("colours.png");
    let colours = [
        [255, 255, 255],
        [128, 128, 128],
        [16, 16, 16],
        [224, 172, 140],
        [200, 40, 40],
        [40, 160, 70],
        [40, 80, 200],
        [240, 200, 40],
    ];
    RgbaImage::from_fn(256, 128, |x, y| {
        let [r, g, b] = colours[(x / 64 + y / 64 * 4) as usize];
        image::Rgba([r, g, b, 255])
    })
    .save(&input)
    .unwrap();
    let mut worst: (f64, String) = (0.0, String::new());
    for quality in [40, 80, 90, 100] {
        let options = Options {
            quality: Some(quality),
            ..Options::default()
        };
        let done = match run_with(&input, Format::Heif, options) {
            Ok(done) => done,
            Err(Error::CodecUnavailable(_)) if cfg!(not(target_os = "macos")) => return,
            Err(e) => panic!("{e}"),
        };
        let back = rgba(&run(&done.output, Format::Png).unwrap().output);
        for (i, colour) in colours.iter().enumerate() {
            // The middle of a patch, away from the edges the encoder smooths.
            let (x, y) = (i as u32 % 4 * 64 + 16, i as u32 / 4 * 64 + 16);
            let patch = back.view(x, y, 32, 32).to_image();
            let shift = [0, 1, 2].map(|c| {
                patch
                    .pixels()
                    .map(|p| f64::from(p.0[c]) - f64::from(colour[c]))
                    .sum::<f64>()
                    / 1024.0
            });
            println!("HEIC quality {quality}, {colour:?}: {shift:.2?}");
            let most = shift.iter().fold(0.0, |m: f64, s| m.max(s.abs()));
            if most > worst.0 {
                worst = (most, format!("quality {quality}, {colour:?}: {shift:.2?}"));
            }
        }
    }
    assert!(worst.0 <= 3.0, "a colour shifted: {}", worst.1);
}

#[cfg(target_os = "macos")]
#[test]
fn heic_output_keeps_alpha_and_follows_quality() {
    let dir = tempfile::tempdir().unwrap();
    let (input, original) = gradient(dir.path());
    let before = fs::read(&input).unwrap();
    let done = run(&input, Format::Heif).unwrap();
    assert_eq!(done.output.extension().unwrap(), "heic");
    assert_eq!(done.quality, Some(80));
    let info = inspect(&done.output, &Cancellation::default()).unwrap();
    assert_eq!(
        (
            info.format,
            info.width,
            info.height,
            info.has_alpha,
            info.has_icc_profile
        ),
        (Format::Heif, 256, 192, true, false)
    );
    let back = rgba(&run(&done.output, Format::Png).unwrap().output);
    // Alpha survives within one level; colour within the HEVC encoder's loss.
    let alpha = back
        .pixels()
        .zip(original.pixels())
        .map(|(p, q)| p.0[3].abs_diff(q.0[3]))
        .max()
        .unwrap();
    assert!(alpha <= 1, "alpha differs by {alpha}");
    let opaque = |image: &RgbaImage| image.view(0, 0, 256, 96).to_image();
    assert!(max_colour_error(&opaque(&back), &opaque(&original)) <= 12);
    let low = run_with(
        &input,
        Format::Heif,
        Options {
            quality: Some(10),
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(low.quality, Some(10));
    assert!(low.output_bytes < done.output_bytes);
    assert_eq!(fs::read(&input).unwrap(), before);

    // HEVC codes even sizes; an odd image is kept through its clean aperture.
    let odd = dir.path().join("odd.png");
    original.view(3, 5, 31, 23).to_image().save(&odd).unwrap();
    let done = run(&odd, Format::Heif).unwrap();
    let info = inspect(&done.output, &Cancellation::default()).unwrap();
    assert_eq!((info.width, info.height), (31, 23));
    let back = rgba(&run(&done.output, Format::Png).unwrap().output);
    assert_eq!(back.dimensions(), (31, 23));
    let expected = original.view(3, 5, 31, 23).to_image();
    assert!(max_colour_error(&back, &expected) <= 16);
}

#[cfg(target_os = "macos")]
#[test]
fn heic_output_refuses_what_it_cannot_keep() {
    let dir = tempfile::tempdir().unwrap();
    let (input, _) = gradient(dir.path());
    let mut options = Options::default();
    options.metadata.location = true;
    for options in [
        options,
        Options {
            target_bytes: Some(10_000),
            ..Options::default()
        },
    ] {
        assert!(matches!(
            run_with(&input, Format::Heif, options),
            Err(Error::InvalidOptions(_))
        ));
    }
    // A profiled source needs an explicit conversion to sRGB first.
    let profiled = copy(dir.path(), "alpha.jp2");
    assert!(run(&profiled, Format::Heif).is_err());
    let srgb = Options {
        colour_policy: filewirl_core::ColourPolicy::Srgb,
        ..Options::default()
    };
    let done = run_with(&profiled, Format::Heif, srgb).unwrap();
    assert!(!done.icc_preserved && done.colour_converted);
}

#[test]
fn heic_output_works_or_names_the_missing_encoder() {
    let dir = tempfile::tempdir().unwrap();
    let (_, original) = gradient(dir.path());
    let opaque = |image: RgbaImage, name: &str| {
        let path = dir.path().join(name);
        let rgb = image::DynamicImage::ImageRgba8(image).to_rgb8();
        rgb.save(&path).unwrap();
        (path, image::DynamicImage::ImageRgb8(rgb).to_rgba8())
    };
    let (input, expected) = opaque(original.clone(), "opaque.png");
    let required = cfg!(target_os = "macos") || std::env::var_os("FILEWIRL_REQUIRE_HEIC").is_some();
    if !Format::outputs().contains(&Format::Heif) {
        assert!(!required, "HEIC must be saved on this runner");
        let files = fs::read_dir(dir.path()).unwrap().count();
        assert!(matches!(
            run(&input, Format::Heif),
            Err(Error::CodecUnavailable(_))
        ));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), files);
        return;
    }
    let done = run(&input, Format::Heif).unwrap();
    let back = rgba(&run(&done.output, Format::Png).unwrap().output);
    let error = max_colour_error(&back, &expected);
    assert!(error <= 16, "colour differs by {error}");
    let low = Options {
        quality: Some(10),
        ..Options::default()
    };
    let low = run_with(&input, Format::Heif, low).unwrap();
    assert!(low.output_bytes < done.output_bytes);
    // An odd size comes back as it was.
    let (odd, _) = opaque(original.view(3, 5, 31, 23).to_image(), "odd.png");
    let done = run(&odd, Format::Heif).unwrap();
    let back = rgba(&run(&done.output, Format::Png).unwrap().output);
    assert_eq!(back.dimensions(), (31, 23));
}
