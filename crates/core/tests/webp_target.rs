use filewirl_core::{
    Cancellation, Error, Format, Options, Request, Stage, WebpCompression, convert,
};
use image::{ImageDecoder, ImageEncoder, Rgba, RgbaImage};
use std::{fs, path::Path};

fn request(input: &Path, target: Option<u64>, downscale: bool) -> Request {
    Request {
        protocol: 1,
        input: input.into(),
        to: Format::Webp,
        options: Options {
            webp_compression: Some(WebpCompression::Lossy),
            quality: Some(80),
            min_quality: 70,
            target_bytes: target,
            allow_downscale: downscale,
            ..Default::default()
        },
        output_dir: None,
        watermark_input: None,
    }
}
fn run(request: &Request) -> filewirl_core::Completed {
    convert(request, &Cancellation::default(), &|_| {}).unwrap()
}
fn contents(path: &Path) -> Vec<String> {
    let mut files: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    files
}
#[test]
fn target_uses_actual_bytes_and_the_highest_fitting_discrete_quality() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("alpha.png");
    let raster = RgbaImage::from_fn(127, 93, |x, y| {
        Rgba([
            (x * 17 + y * 31) as u8,
            (x * 29 + y * 3) as u8,
            (x * 11 + y * 23) as u8,
            ((x + y * 5) % 256) as u8,
        ])
    });
    raster.save(&input).unwrap();
    let original = fs::read(&input).unwrap();
    let mut sizes = Vec::new();
    for quality in 70..=80 {
        let mut options = request(&input, None, false);
        options.options.quality = Some(quality);
        let result = run(&options);
        sizes.push((quality, result.output_bytes));
    }
    let budget = sizes.iter().map(|(_, size)| *size).min().unwrap();
    let best = sizes
        .iter()
        .filter(|(_, size)| *size <= budget)
        .map(|(quality, _)| *quality)
        .max()
        .unwrap();
    let result = run(&request(&input, Some(budget), false));
    assert_eq!(result.quality, Some(best));
    assert!(result.output_bytes <= budget);
    assert_eq!(
        result.output_bytes,
        fs::metadata(&result.output).unwrap().len()
    );
    assert_eq!((result.width, result.height), raster.dimensions());
    let decoded = image::open(result.output).unwrap().into_rgba8();
    for (expected, actual) in raster.pixels().zip(decoded.pixels()) {
        assert_eq!(expected[3], actual[3]);
    }
    assert_eq!(fs::read(input).unwrap(), original);
}
#[test]
fn downscaling_is_explicit_can_go_below_64_pixels_and_keeps_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("small.png");
    RgbaImage::from_fn(113, 77, |x, y| {
        Rgba([
            (x * 43 + y * 7) as u8,
            (y * 61 + x * 17) as u8,
            (x * y) as u8,
            128,
        ])
    })
    .save(&input)
    .unwrap();
    let original = fs::read(&input).unwrap();
    let before = contents(dir.path());
    let mut job = request(&input, Some(200), false);
    job.options.min_quality = 80;
    assert!(matches!(
        convert(&job, &Cancellation::default(), &|_| {}),
        Err(Error::TargetTooSmall)
    ));
    assert_eq!(contents(dir.path()), before);
    job.options.allow_downscale = true;
    let done = run(&job);
    assert!(done.width < 64 && done.height < 64 && done.output_bytes <= 200);
    assert!(
        image::open(&done.output)
            .unwrap()
            .into_rgba8()
            .pixels()
            .all(|p| p[3] == 128)
    );
    let retained = fs::read(&done.output).unwrap();
    let duplicate = run(&job);
    assert_ne!(done.output, duplicate.output);
    assert_eq!(fs::read(done.output).unwrap(), retained);
    assert_eq!(fs::read(&input).unwrap(), original);
    let before = contents(dir.path());
    job.options.target_bytes = Some(1);
    assert!(matches!(
        convert(&job, &Cancellation::default(), &|_| {}),
        Err(Error::TargetTooSmall)
    ));
    assert_eq!(contents(dir.path()), before);
}
#[test]
fn retained_profile_counts_towards_the_budget_and_cancel_does_not_commit() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("profile.png");
    let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    let raster = RgbaImage::from_pixel(13, 7, Rgba([110, 130, 160, 128]));
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_icc_profile(profile.clone()).unwrap();
    encoder
        .write_image(raster.as_raw(), 13, 7, image::ExtendedColorType::Rgba8)
        .unwrap();
    fs::write(&input, &bytes).unwrap();
    let job = request(&input, Some(profile.len() as u64), true);
    assert!(matches!(
        convert(&job, &Cancellation::default(), &|_| {}),
        Err(Error::TargetTooSmall)
    ));
    assert_eq!(contents(dir.path()), vec!["profile.png"]);
    let job = request(&input, Some(10000), false);
    let done = run(&job);
    let mut decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(
        fs::read(&done.output).unwrap(),
    ))
    .unwrap();
    assert_eq!(decoder.icc_profile().unwrap().unwrap(), profile);
    let before = contents(dir.path());
    let cancel = Cancellation::default();
    assert!(matches!(
        convert(&job, &cancel, &|stage| if stage == Stage::Encoding {
            cancel.cancel()
        }),
        Err(Error::Cancelled)
    ));
    assert_eq!(contents(dir.path()), before);
    assert_eq!(fs::read(input).unwrap(), bytes);
}
#[test]
fn all_static_input_formats_use_the_same_target_contract() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("original.png");
    RgbaImage::from_fn(31, 23, |x, y| {
        Rgba([(x * 7) as u8, (y * 11) as u8, 80, 255])
    })
    .save(&original)
    .unwrap();
    for format in Format::outputs() {
        let mut source = request(&original, None, false);
        source.to = format;
        source.options = Options::default();
        let converted = run(&source);
        let snapshot = fs::read(&converted.output).unwrap();
        let done = run(&request(&converted.output, Some(10000), false));
        assert_eq!(done.webp_compression, Some(WebpCompression::Lossy));
        assert!(done.output_bytes <= 10000 && done.quality == Some(80));
        let decoded = image::open(done.output).unwrap();
        assert_eq!(
            (decoded.width(), decoded.height()),
            (converted.width, converted.height)
        );
        assert_eq!(fs::read(converted.output).unwrap(), snapshot);
    }
}

#[test]
fn jpeg_uses_the_same_explicit_small_image_downscaling_contract() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("jpeg-target.png");
    RgbaImage::from_fn(113, 77, |x, y| {
        Rgba([
            (x * 43 + y * 7) as u8,
            (y * 61 + x * 17) as u8,
            (x * y) as u8,
            255,
        ])
    })
    .save(&input)
    .unwrap();
    let original = fs::read(&input).unwrap();
    let mut job = request(&input, Some(800), true);
    job.to = Format::Jpeg;
    job.options.webp_compression = None;
    job.options.min_quality = 80;
    let done = run(&job);
    assert!(done.width < 64 && done.height < 64 && done.output_bytes <= 800);
    assert_eq!(
        image::open(done.output).unwrap().into_rgb8().dimensions(),
        (done.width, done.height)
    );
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
fn explicit_target_downscaling_admits_larger_sources_within_the_encoder_budget() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("large-source.png");
    RgbaImage::from_pixel(3000, 3000, Rgba([90, 130, 180, 128]))
        .save(&input)
        .unwrap();
    let before = fs::read(&input).unwrap();
    let mut job = request(&input, Some(100000), false);
    job.options.min_quality = 80;
    assert!(matches!(
        convert(&job, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    assert_eq!(contents(dir.path()), vec!["large-source.png"]);
    job.options.allow_downscale = true;
    let done = run(&job);
    assert!(u64::from(done.width) * u64::from(done.height) <= filewirl_core::MAX_LOSSY_WEBP_PIXELS);
    assert_eq!(done.width, done.height);
    assert!(done.width < 3000 && done.output_bytes <= 100000);
    let decoded = image::open(done.output).unwrap().into_rgba8();
    assert!(decoded.pixels().all(|pixel| pixel[3] == 128));
    assert_eq!(fs::read(input).unwrap(), before);
}
