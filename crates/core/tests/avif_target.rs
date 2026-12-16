use filewirl_core::{Cancellation, Error, Format, Options, Request, convert, inspect};
use image::{Rgba, RgbaImage};
use std::{fs, path::Path};

fn request(input: &Path, target: u64, downscale: bool) -> Request {
    Request {
        protocol: 1,
        input: input.into(),
        to: Format::Avif,
        options: Options {
            target_bytes: Some(target),
            min_quality: 40,
            allow_downscale: downscale,
            ..Default::default()
        },
        output_dir: None,
        watermark_input: None,
    }
}

fn noisy(path: &Path) {
    RgbaImage::from_fn(160, 120, |x, y| {
        let n = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761);
        Rgba([(n >> 24) as u8, (n >> 16) as u8, (n >> 8) as u8, 255])
    })
    .save(path)
    .unwrap();
}

#[test]
fn avif_fits_a_byte_target_and_says_when_it_cannot() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("noise.png");
    noisy(&input);
    let original = fs::read(&input).unwrap();
    let cancel = Cancellation::default();

    let done = convert(&request(&input, 12_000, true), &cancel, &|_| {}).unwrap();
    assert!(done.output_bytes <= 12_000, "{}", done.output_bytes);
    assert_eq!(done.output_bytes, fs::metadata(&done.output).unwrap().len());
    let written = inspect(&done.output, &cancel).unwrap();
    assert_eq!(written.format, Format::Avif);
    assert_eq!((written.width, written.height), (done.width, done.height));
    assert!(done.quality.unwrap() >= 40);

    let count = fs::read_dir(dir.path()).unwrap().count();
    assert!(matches!(
        convert(&request(&input, 100, false), &cancel, &|_| {}),
        Err(Error::TargetTooSmall)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), count);
    assert_eq!(fs::read(&input).unwrap(), original);
}
