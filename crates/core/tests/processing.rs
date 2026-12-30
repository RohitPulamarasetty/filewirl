use filewirl_core::{
    Cancellation, Error, Format, Options, Request, Stage, checksum, convert, inspect,
};
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Rgba, RgbaImage};
use std::{
    collections::HashSet,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, Barrier},
};
fn fixture(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
    let file = dir.join(name);
    let im = RgbaImage::from_fn(w, h, |x, y| {
        Rgba([
            (x * 13 + y * 7) as u8,
            (x * 3 + y * 19) as u8,
            (x * 37 + y * 11) as u8,
            255,
        ])
    });
    im.save(&file).unwrap();
    file
}
fn request(input: &Path, to: Format) -> Request {
    Request {
        protocol: 1,
        input: input.to_owned(),
        to,
        options: Options::default(),
        output_dir: None,
        watermark_input: None,
    }
}
fn run(request: &Request) -> filewirl_core::Completed {
    convert(request, &Cancellation::default(), &|_| {}).unwrap()
}
/// Opens any output format. AVIF, JPEG XL and HEIC are decoded through
/// Filewirl itself, because the `image` crate is built here without them.
fn open(path: &Path) -> DynamicImage {
    if path
        .extension()
        .is_some_and(|e| e == "avif" || e == "jxl" || e == "heic")
    {
        let scratch = tempfile::tempdir().unwrap();
        let mut req = request(path, Format::Png);
        req.output_dir = Some(scratch.path().to_owned());
        image::open(run(&req).output).unwrap()
    } else {
        image::open(path).unwrap()
    }
}
fn outputs(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}
#[test]
fn conversion_is_decodable_and_original_is_byte_identical() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "original.png", 97, 61);
    let before = fs::read(&src).unwrap();
    let out = run(&request(&src, Format::Webp));
    let img = image::open(&out.output).unwrap();
    assert_eq!((img.width(), img.height()), (97, 61));
    assert_eq!(img.to_rgba8(), image::open(&src).unwrap().to_rgba8());
    assert_eq!(fs::read(src).unwrap(), before);
    assert_eq!(out.output_bytes, fs::metadata(out.output).unwrap().len());
}
#[test]
fn same_format_reencoding_keeps_the_source() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let a = run(&request(&src, Format::Png));
    assert_eq!(a.output.file_name().unwrap(), "photo-1.png");
    assert!(src.exists());
}
#[test]
fn existing_output_is_never_replaced() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let protected = d.path().join("photo.webp");
    fs::write(&protected, b"keep me").unwrap();
    let out = run(&request(&src, Format::Webp));
    assert_eq!(out.output.file_name().unwrap(), "photo-1.webp");
    assert_eq!(fs::read(protected).unwrap(), b"keep me");
}
#[test]
fn existing_directory_is_a_collision_too() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    fs::create_dir(d.path().join("photo.webp")).unwrap();
    let out = run(&request(&src, Format::Webp));
    assert_eq!(out.output.file_name().unwrap(), "photo-1.webp");
}
#[test]
fn concurrent_writers_get_unique_valid_outputs() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "racing.png", 90, 60);
    let barrier = Arc::new(Barrier::new(8));
    let jobs: Vec<_> = (0..8)
        .map(|_| {
            let src = src.clone();
            let b = barrier.clone();
            std::thread::spawn(move || {
                b.wait();
                run(&request(&src, Format::Webp)).output
            })
        })
        .collect();
    let paths: HashSet<_> = jobs.into_iter().map(|j| j.join().unwrap()).collect();
    assert_eq!(paths.len(), 8);
    for p in paths {
        assert_eq!(image::open(p).unwrap().width(), 90)
    }
    assert!(
        !outputs(d.path())
            .iter()
            .any(|n| n.starts_with(".filewirl-"))
    );
}
#[test]
fn unicode_filename_and_uppercase_extension_work() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "फोटो café.PNG", 29, 23);
    let out = run(&request(&src, Format::Webp));
    assert_eq!(out.output.file_name().unwrap(), "फोटो café.webp");
}
#[test]
fn corrupt_input_produces_no_output() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("bad.png");
    fs::write(&src, b"not an image").unwrap();
    assert!(
        convert(
            &request(&src, Format::Webp),
            &Cancellation::default(),
            &|_| {}
        )
        .is_err()
    );
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn missing_input_has_a_typed_error() {
    let d = tempfile::tempdir().unwrap();
    assert!(matches!(
        inspect(&d.path().join("missing.png"), &Cancellation::default()),
        Err(Error::Io(_))
    ));
}
#[test]
fn a_wrong_file_name_ending_does_not_stop_the_picture() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "real.png", 10, 10);
    let renamed = d.path().join("fake.jpg");
    fs::rename(src, &renamed).unwrap();
    assert_eq!(
        inspect(&renamed, &Cancellation::default()).unwrap().format,
        Format::Png
    );
    let done = convert(
        &request(&renamed, Format::Webp),
        &Cancellation::default(),
        &|_| {},
    )
    .unwrap();
    assert_eq!((done.width, done.height), (10, 10));
}
#[test]
fn cancellation_before_work_creates_nothing() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let c = Cancellation::default();
    c.cancel();
    assert!(matches!(
        convert(&request(&src, Format::Webp), &c, &|_| {}),
        Err(Error::Cancelled)
    ));
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn cancellation_before_commit_creates_nothing() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let c = Cancellation::default();
    assert!(matches!(
        convert(
            &request(&src, Format::Webp),
            &c,
            &|s| if s == Stage::Committing {
                c.cancel()
            }
        ),
        Err(Error::Cancelled)
    ));
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn changed_input_aborts_before_commit() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let result = convert(
        &request(&src, Format::Webp),
        &Cancellation::default(),
        &|s| {
            if s == Stage::Validating {
                fs::write(&src, b"changed independently").unwrap()
            }
        },
    );
    assert!(matches!(result, Err(Error::InputChanged)));
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn target_size_is_measured_after_encoding() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 640, 480);
    let mut req = request(&src, Format::Jpeg);
    req.options.target_bytes = Some(30_000);
    req.options.allow_downscale = true;
    let out = run(&req);
    assert!(fs::metadata(&out.output).unwrap().len() <= 30_000);
    assert!(image::open(out.output).is_ok());
    assert!(out.quality.is_some());
}
#[test]
fn impossible_target_does_not_leave_a_misleading_file() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 150, 110);
    let mut req = request(&src, Format::Jpeg);
    req.options.target_bytes = Some(1);
    req.options.allow_downscale = true;
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::TargetTooSmall)
    ));
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn resize_preserves_proportions() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 101, 51);
    let mut req = request(&src, Format::Png);
    req.options.width = Some(50);
    let out = run(&req);
    assert_eq!((out.width, out.height), (50, 25));
}
#[test]
fn resize_does_not_upscale_by_default() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 31, 17);
    let mut req = request(&src, Format::Png);
    req.options.width = Some(300);
    let out = run(&req);
    assert_eq!((out.width, out.height), (31, 17));
}
#[test]
fn rotation_changes_geometry_once() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 37, 19);
    let mut req = request(&src, Format::Png);
    req.options.rotate = 90;
    let out = run(&req);
    assert_eq!((out.width, out.height), (19, 37));
}
#[test]
fn jpeg_alpha_flattening_has_an_explicit_background() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("alpha.png");
    RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]))
        .save(&src)
        .unwrap();
    let mut req = request(&src, Format::Jpeg);
    req.options.background = [255, 255, 255];
    let out = run(&req);
    let pixel = image::open(out.output).unwrap().to_rgb8().get_pixel(5, 5).0;
    assert!(pixel.iter().all(|&v| v >= 250));
}
#[test]
fn alpha_resize_does_not_bleed_hidden_rgb_into_edges() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("alpha.png");
    let im = RgbaImage::from_fn(8, 8, |x, _| {
        if x < 4 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 255, 0, 0])
        }
    });
    im.save(&src).unwrap();
    let mut req = request(&src, Format::Png);
    req.options.width = Some(4);
    let out = run(&req);
    let im = image::open(out.output).unwrap().to_rgba8();
    for p in im.pixels().filter(|p| p[3] > 10) {
        assert!(p[1] < 8, "transparent green leaked into visible red");
    }
}
#[test]
fn exif_orientation_is_normalized_and_exif_is_removed() {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("rotated.jpg");
    let im = DynamicImage::new_rgb8(42, 21);
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
    encoder
        .set_exif_metadata(vec![
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ])
        .unwrap();
    encoder.encode_image(&im).unwrap();
    fs::write(&src, bytes).unwrap();
    assert!(
        inspect(&src, &Cancellation::default())
            .unwrap()
            .orientation_normalized
    );
    let out = run(&request(&src, Format::Png));
    assert_eq!((out.width, out.height), (21, 42));
    let mut cropped = request(&src, Format::Png);
    cropped.options.crop = Some(filewirl_core::Crop {
        x: 10,
        y: 30,
        width: 11,
        height: 12,
    });
    let region = run(&cropped);
    assert_eq!((region.width, region.height), (11, 12));
    assert_eq!(
        image::open(region.output).unwrap().to_rgba8(),
        image::open(&out.output)
            .unwrap()
            .crop_imm(10, 30, 11, 12)
            .to_rgba8()
    );
    let mut decoder = ImageReader::new(Cursor::new(fs::read(out.output).unwrap()))
        .with_guessed_format()
        .unwrap()
        .into_decoder()
        .unwrap();
    assert!(decoder.exif_metadata().unwrap().is_none());
}
#[test]
fn nondefault_quality_is_rejected_for_lossless_webp() {
    let options = Options {
        quality: Some(80),
        ..Options::default()
    };
    assert!(matches!(
        options.validate(Format::Webp),
        Err(Error::InvalidOptions(_))
    ));
}
#[test]
fn invalid_dimensions_and_rotation_are_rejected() {
    for opt in [
        Options {
            width: Some(0),
            ..Options::default()
        },
        Options {
            rotate: 45,
            ..Options::default()
        },
        Options {
            quality: Some(0),
            ..Options::default()
        },
    ] {
        assert!(opt.validate(Format::Jpeg).is_err());
    }
}
#[test]
fn missing_output_directory_is_not_created() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let mut req = request(&src, Format::Webp);
    req.output_dir = Some(d.path().join("missing"));
    assert!(convert(&req, &Cancellation::default(), &|_| {}).is_err());
    assert!(!req.output_dir.unwrap().exists());
}
#[test]
fn explicit_output_folder_is_used() {
    let d = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let mut req = request(&src, Format::Webp);
    req.output_dir = Some(dst.path().to_owned());
    assert_eq!(
        run(&req).output.parent().unwrap(),
        fs::canonicalize(dst.path()).unwrap()
    );
    assert_eq!(outputs(d.path()).len(), 1);
}
#[test]
fn sha256_known_vector_and_empty_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("text");
    fs::write(&p, b"abc").unwrap();
    assert_eq!(
        checksum(&p, &Cancellation::default()).unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    fs::write(&p, b"").unwrap();
    assert_eq!(
        checksum(&p, &Cancellation::default()).unwrap(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}
#[test]
fn truncated_jpeg_is_not_accepted_as_a_complete_image() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let out = run(&request(&src, Format::Jpeg));
    let mut bytes = fs::read(&out.output).unwrap();
    bytes.truncate(bytes.len() - 2);
    fs::write(&out.output, bytes).unwrap();
    assert!(inspect(&out.output, &Cancellation::default()).is_err());
}
#[cfg(unix)]
#[test]
fn existing_symlink_output_is_not_followed_or_replaced() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let sentinel = d.path().join("sentinel");
    fs::write(&sentinel, b"keep me").unwrap();
    std::os::unix::fs::symlink(&sentinel, d.path().join("photo.webp")).unwrap();
    let out = run(&request(&src, Format::Webp));
    assert_eq!(out.output.file_name().unwrap(), "photo-1.webp");
    assert_eq!(fs::read(sentinel).unwrap(), b"keep me");
    assert!(
        fs::symlink_metadata(d.path().join("photo.webp"))
            .unwrap()
            .is_symlink()
    );
}
#[cfg(unix)]
#[test]
fn read_only_destination_fails_without_partial_output() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "photo.png", 20, 20);
    let mut req = request(&src, Format::Webp);
    req.output_dir = Some(dst.path().to_owned());
    fs::set_permissions(dst.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let outcome = convert(&req, &Cancellation::default(), &|_| {});
    fs::set_permissions(dst.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(outcome.is_err());
    assert!(outputs(dst.path()).is_empty());
}

#[test]
fn oversized_sparse_input_is_rejected_before_reading() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("large.png");
    let f = fs::File::create(&p).unwrap();
    f.set_len(filewirl_core::max_input_bytes() + 1).unwrap();
    assert!(matches!(
        inspect(&p, &Cancellation::default()),
        Err(Error::OverLimit(_))
    ));
}
fn crc(bytes: &[u8]) -> u32 {
    let mut value = !0u32;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 {
            value = (value >> 1) ^ if value & 1 != 0 { 0xedb88320 } else { 0 };
        }
    }
    !value
}
#[test]
fn hostile_dimensions_are_rejected_before_raster_allocation() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "huge-header.png", 2, 2);
    let mut bytes = fs::read(&p).unwrap();
    bytes[16..20].copy_from_slice(&60_000u32.to_be_bytes());
    bytes[20..24].copy_from_slice(&60_000u32.to_be_bytes());
    let checksum = crc(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&checksum.to_be_bytes());
    fs::write(&p, bytes).unwrap();
    assert!(matches!(
        inspect(&p, &Cancellation::default()),
        Err(Error::OverLimit(_))
    ));
}
#[test]
fn an_animated_png_is_recognised_as_moving() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "animation.png", 2, 2);
    let mut bytes = fs::read(&p).unwrap();
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&8u32.to_be_bytes());
    chunk.extend_from_slice(b"acTL");
    chunk.extend_from_slice(&1u32.to_be_bytes());
    chunk.extend_from_slice(&0u32.to_be_bytes());
    chunk.extend_from_slice(&crc(&chunk[4..]).to_be_bytes());
    bytes.splice(33..33, chunk);
    fs::write(&p, bytes).unwrap();
    assert!(matches!(
        inspect(&p, &Cancellation::default()),
        Ok(info) if info.animated
    ));
}
#[test]
fn unsupported_signature_is_not_inferred_from_a_friendly_extension() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("image.png");
    fs::write(&p, b"%PDF-1.7\n").unwrap();
    assert!(matches!(
        inspect(&p, &Cancellation::default()),
        Err(Error::Unsupported)
    ));
}

#[cfg(unix)]
#[test]
fn fifo_is_rejected_without_waiting_for_a_writer() {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("not-an-image.png");
    let name = CString::new(path.as_os_str().as_bytes()).unwrap();
    // Fresh private fixture path; no writer is ever attached.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(matches!(
        inspect(&path, &Cancellation::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        checksum(&path, &Cancellation::default()),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        convert(
            &request(&path, Format::Webp),
            &Cancellation::default(),
            &|_| {}
        ),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(outputs(dir.path()), vec!["not-an-image.png"]);
}

#[test]
fn checksum_streams_progress_and_cancels_at_a_read_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("archive.bin");
    let bytes = vec![0xab; 200_000];
    fs::write(&path, &bytes).unwrap();
    let cancel = Cancellation::default();
    let mut frames = Vec::new();
    let result = filewirl_core::checksum_with_progress(&path, &cancel, |done, total| {
        frames.push((done, total))
    })
    .unwrap();
    assert_eq!(result.bytes, bytes.len() as u64);
    assert_eq!(frames.first(), Some(&(0, 200_000)));
    assert_eq!(frames.last(), Some(&(200_000, 200_000)));
    assert!(frames.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(matches!(
        filewirl_core::checksum_with_progress(&path, &cancel, |done, _| {
            if done > 0 {
                cancel.cancel();
            }
        }),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn checksum_rejects_changed_or_replaced_sources() {
    for replace in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.bin");
        fs::write(&path, vec![7; 140_000]).unwrap();
        let mut changed = false;
        let result =
            filewirl_core::checksum_with_progress(&path, &Cancellation::default(), |done, _| {
                if done > 0 && !changed {
                    changed = true;
                    if replace {
                        fs::rename(&path, dir.path().join("original.bin")).unwrap();
                    }
                    fs::write(&path, b"replacement").unwrap();
                }
            });
        assert!(matches!(result, Err(Error::InputChanged)));
    }
}

#[test]
fn crop_routes_decode_and_lossless_routes_keep_exact_pixels() {
    use filewirl_core::Crop;
    let d = tempfile::tempdir().unwrap();
    let source = fixture(d.path(), "original.png", 41, 29);
    let crop = Crop {
        x: 5,
        y: 7,
        width: 23,
        height: 13,
    };
    for from in Format::outputs() {
        let source = run(&request(&source, from)).output;
        let before = fs::read(&source).unwrap();
        let original = open(&source);
        let expected = original.crop_imm(crop.x, crop.y, crop.width, crop.height);
        for to in Format::outputs() {
            let mut req = request(&source, to);
            req.options.crop = Some(crop);
            let out = run(&req);
            assert_eq!((out.width, out.height), (23, 13));
            let actual = open(&out.output);
            assert_eq!((actual.width(), actual.height()), (23, 13));
            if !matches!(to, Format::Jpeg | Format::Gif | Format::Avif | Format::Heif) {
                assert_eq!(actual.to_rgba8(), expected.to_rgba8());
            }
            assert_eq!(fs::read(&source).unwrap(), before);
        }
    }
}

#[test]
fn crop_preserves_transparency_then_applies_rotation_and_flip() {
    use filewirl_core::Crop;
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("透明.png");
    let original = RgbaImage::from_fn(17, 11, |x, y| Rgba([x as u8, y as u8, 77, (x * 13) as u8]));
    original.save(&src).unwrap();
    let mut req = request(&src, Format::Webp);
    req.options.crop = Some(Crop {
        x: 2,
        y: 3,
        width: 7,
        height: 5,
    });
    req.options.rotate = 90;
    req.options.flip_horizontal = true;
    let out = run(&req);
    let expected = DynamicImage::ImageRgba8(original)
        .crop_imm(2, 3, 7, 5)
        .rotate90()
        .fliph();
    assert_eq!(
        image::open(out.output).unwrap().to_rgba8(),
        expected.to_rgba8()
    );
}

#[test]
fn crop_is_applied_before_resize() {
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "large.png", 100, 80);
    let mut req = request(&src, Format::Png);
    req.options.crop = Some(filewirl_core::Crop {
        x: 10,
        y: 20,
        width: 60,
        height: 40,
    });
    req.options.width = Some(30);
    let out = run(&req);
    assert_eq!((out.width, out.height), (30, 20));
}

#[test]
fn invalid_crops_write_nothing_and_preserve_input() {
    use filewirl_core::Crop;
    let d = tempfile::tempdir().unwrap();
    let src = fixture(d.path(), "safe.png", 20, 10);
    let before = fs::read(&src).unwrap();
    for crop in [
        Crop {
            x: 0,
            y: 0,
            width: 0,
            height: 1,
        },
        Crop {
            x: 0,
            y: 0,
            width: 1,
            height: 0,
        },
        Crop {
            x: 20,
            y: 0,
            width: 1,
            height: 1,
        },
        Crop {
            x: 0,
            y: 10,
            width: 1,
            height: 1,
        },
        Crop {
            x: 19,
            y: 0,
            width: 2,
            height: 1,
        },
        Crop {
            x: 0,
            y: 9,
            width: 1,
            height: 2,
        },
        Crop {
            x: u32::MAX,
            y: 0,
            width: 2,
            height: 1,
        },
        Crop {
            x: 0,
            y: 0,
            width: u32::MAX,
            height: 1,
        },
    ] {
        let mut req = request(&src, Format::Png);
        req.options.crop = Some(crop);
        assert!(matches!(
            convert(&req, &Cancellation::default(), &|_| {}),
            Err(Error::InvalidOptions(_))
        ));
        assert_eq!(fs::read(&src).unwrap(), before);
        assert_eq!(outputs(d.path()), vec!["safe.png"]);
    }
    let mut req = request(&src, Format::Png);
    req.options.crop = Some(Crop {
        x: 0,
        y: 0,
        width: 20,
        height: 10,
    });
    let cancel = Cancellation::default();
    cancel.cancel();
    assert!(matches!(
        convert(&req, &cancel, &|_| {}),
        Err(Error::Cancelled)
    ));
    assert_eq!(outputs(d.path()), vec!["safe.png"]);
}

#[test]
fn percentage_and_exact_resize_decode_on_every_conversion_route() {
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(dir.path(), "source.png", 80, 50);
    for from in Format::outputs() {
        let source = run(&request(&original, from)).output;
        let before = fs::read(&source).unwrap();
        for to in Format::outputs() {
            let mut req = request(&source, to);
            req.options.resize_percent = Some(25);
            let out = run(&req);
            let decoded = open(&out.output);
            assert_eq!((decoded.width(), decoded.height()), (20, 13));
            assert_eq!((out.width, out.height), (20, 13));
            req.options.resize_percent = None;
            req.options.width = Some(19);
            req.options.height = Some(11);
            req.options.keep_aspect = false;
            let out = run(&req);
            let decoded = open(&out.output);
            assert_eq!((decoded.width(), decoded.height()), (19, 11));
            assert_eq!(fs::read(&source).unwrap(), before);
        }
    }
}

#[test]
fn resizing_uses_crop_dimensions_then_rotates_and_preserves_alpha() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("transparent.png");
    RgbaImage::from_pixel(80, 60, Rgba([255, 0, 0, 128]))
        .save(&source)
        .unwrap();
    let mut req = request(&source, Format::Webp);
    req.options.crop = Some(filewirl_core::Crop {
        x: 10,
        y: 10,
        width: 40,
        height: 20,
    });
    req.options.resize_percent = Some(50);
    req.options.rotate = 90;
    let out = run(&req);
    let image = image::open(out.output).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (10, 20));
    assert!(image.pixels().all(|p| p.0 == [255, 0, 0, 128]));
    req.options.resize_percent = Some(100);
    req.options.rotate = 0;
    let out = run(&req);
    assert_eq!(
        image::open(out.output).unwrap().to_rgba8(),
        image::open(source)
            .unwrap()
            .crop_imm(10, 10, 40, 20)
            .to_rgba8()
    );
}

#[test]
fn enlargement_is_explicit_and_output_resource_bounds_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture(dir.path(), "small.png", 80, 50);
    let before = fs::read(&src).unwrap();
    let mut req = request(&src, Format::Png);
    req.options.resize_percent = Some(200);
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    assert_eq!(outputs(dir.path()).len(), 1);
    req.options.allow_upscale = true;
    let out = run(&req);
    assert_eq!((out.width, out.height), (160, 100));
    req.options.resize_percent = Some(u16::MAX);
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::OverLimit(_))
    ));
    req.options.resize_percent = None;
    req.options.keep_aspect = false;
    req.options.width = Some(65_535);
    req.options.height = Some(65_535);
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::OverLimit(_))
    ));
    assert_eq!(fs::read(src).unwrap(), before);
    assert_eq!(
        outputs(dir.path()).len(),
        2,
        "Rejected enlargement must leave no partial output"
    );
}

#[test]
fn percentage_minimum_rounding_and_two_dimensional_fit_are_predictable() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture(dir.path(), "wide.png", 80, 50);
    let mut req = request(&src, Format::Png);
    req.options.resize_percent = Some(1);
    let out = run(&req);
    assert_eq!((out.width, out.height), (1, 1));
    req.options.resize_percent = None;
    req.options.width = Some(60);
    req.options.height = Some(10);
    let out = run(&req);
    assert_eq!((out.width, out.height), (16, 10));
    req.options.width = None;
    req.options.height = Some(100);
    let out = run(&req);
    assert_eq!((out.width, out.height), (80, 50));
    req.options.allow_upscale = true;
    let out = run(&req);
    assert_eq!((out.width, out.height), (160, 100));
}

#[test]
fn contradictory_resize_options_and_unsafe_exact_enlargement_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let src = fixture(dir.path(), "safe.png", 20, 10);
    let before = fs::read(&src).unwrap();
    for options in [
        Options {
            resize_percent: Some(0),
            ..Options::default()
        },
        Options {
            resize_percent: Some(50),
            width: Some(10),
            ..Options::default()
        },
        Options {
            resize_percent: Some(50),
            height: Some(10),
            ..Options::default()
        },
        Options {
            resize_percent: Some(50),
            keep_aspect: false,
            ..Options::default()
        },
        Options {
            width: Some(5),
            keep_aspect: false,
            ..Options::default()
        },
        Options {
            width: Some(30),
            height: Some(5),
            keep_aspect: false,
            ..Options::default()
        },
    ] {
        let mut req = request(&src, Format::Webp);
        req.options = options;
        assert!(matches!(
            convert(&req, &Cancellation::default(), &|_| {}),
            Err(Error::InvalidOptions(_))
        ));
        assert_eq!(fs::read(&src).unwrap(), before);
        assert_eq!(outputs(dir.path()).len(), 1);
    }
}

#[test]
fn phone_photos_and_deep_pictures_open() {
    let d = tempfile::tempdir().unwrap();
    // A second picture and a video appended after the photo.
    let photo = fixture(d.path(), "p.png", 40, 30);
    let jpg = d.path().join("phone.jpg");
    image::open(&photo).unwrap().to_rgb8().save(&jpg).unwrap();
    let mut bytes = fs::read(&jpg).unwrap();
    let mpf = [0xff, 0xe2, 0x00, 0x0a, b'M', b'P', b'F', 0, 1, 2, 3, 4];
    bytes.splice(2..2, mpf);
    bytes.extend_from_slice(b"trailing motion photo data");
    fs::write(&jpg, &bytes).unwrap();
    let out = run(&request(&jpg, Format::Png));
    assert_eq!((out.width, out.height), (40, 30));
    // Cut short, it is still refused.
    let cut = d.path().join("cut.jpg");
    fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    assert!(
        convert(
            &request(&cut, Format::Png),
            &Cancellation::default(),
            &|_| {}
        )
        .is_err()
    );

    let deep = d.path().join("deep.png");
    image::ImageBuffer::<image::Rgb<u16>, _>::from_pixel(8, 8, image::Rgb([65535, 32896, 0]))
        .save(&deep)
        .unwrap();
    let out = run(&request(&deep, Format::Webp));
    assert_eq!(
        image::open(out.output).unwrap().to_rgb8().get_pixel(0, 0).0,
        [255, 128, 0]
    );
    assert!(inspect(&deep, &Cancellation::default()).is_ok());
    // Formats that could hold 16 bits get 8, and the result says so.
    let out = run(&request(&deep, Format::Tiff));
    assert!(
        out.notices.iter().any(|n| n.contains("8")),
        "{:?}",
        out.notices
    );
}

#[test]
fn padded_gifs_and_linked_svgs_open() {
    let root = tempfile::tempdir().unwrap();
    let gif = root.path().join("padded.gif");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
        .save(&gif)
        .unwrap();
    let mut bytes = std::fs::read(&gif).unwrap();
    bytes.extend_from_slice(&[0; 16]);
    std::fs::write(&gif, bytes).unwrap();
    let svg = root.path().join("linked.svg");
    std::fs::write(
        &svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><a href="https://example.com/"><rect width="4" height="4"/></a></svg>"##,
    )
    .unwrap();
    for path in [gif, svg] {
        filewirl_core::inspect(&path, &filewirl_core::Cancellation::default()).unwrap();
    }
}

#[test]
fn tiled_avif_pictures_open_whole() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let folder = tempfile::tempdir().unwrap();
    for (name, alpha) in [("tiled.avif", false), ("tiled-alpha.avif", true)] {
        let input = folder.path().join(name);
        std::fs::copy(fixtures.join(name), &input).unwrap();
        let info = filewirl_core::inspect(&input, &Default::default()).unwrap();
        assert_eq!(
            (info.width, info.height, info.has_alpha),
            (1100, 800, alpha)
        );
        let png = folder.path().join(format!("{name}.preview.png"));
        let preview = filewirl_core::make_preview(&input, 1100, 800, &Default::default()).unwrap();
        std::fs::write(&png, preview.png).unwrap();
        let picture = image::open(&png).unwrap().into_rgba8();
        // Four quadrants cross the tile edges; each keeps its own colour.
        for (x, y, red, green) in [
            (200, 200, 255, 255),
            (900, 200, 0, 255),
            (200, 600, 255, 0),
            (900, 600, 0, 0),
        ] {
            let [r, g, b, a] = picture.get_pixel(x, y).0;
            assert!(
                r.abs_diff(red) < 12 && g.abs_diff(green) < 12 && b.abs_diff(128) < 12,
                "{name} at {x},{y}: {r} {g} {b}"
            );
            assert!(alpha || a == 255);
        }
        if alpha {
            let (left, right) = (
                picture.get_pixel(20, 400).0[3],
                picture.get_pixel(1080, 400).0[3],
            );
            assert!(left.abs_diff(right) > 150, "{left} {right}");
        }
    }
}

#[test]
fn a_jpg_no_program_could_open_is_refused_with_other_choices() {
    let dir = tempfile::tempdir().unwrap();
    let input = fixture(dir.path(), "tall.png", 1, 65_501);
    let error = filewirl_core::convert(
        &request(&input, Format::Jpeg),
        &Cancellation::default(),
        &|_| {},
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("65,500") || error.contains("65500"),
        "{error}"
    );
    assert_eq!(outputs(dir.path()), ["tall.png"]);
    run(&request(&input, Format::Png));
    let fits = fixture(dir.path(), "fits.png", 1, 65_500);
    run(&request(&fits, Format::Jpeg));
}

#[test]
fn an_unusable_colour_profile_is_reported_and_the_picture_is_still_converted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("damaged.png");
    let mut encoder = image::codecs::png::PngEncoder::new(std::fs::File::create(&path).unwrap());
    encoder
        .set_icc_profile(b"not a profile".repeat(20))
        .unwrap();
    encoder
        .write_image(&[200, 40, 30], 1, 1, image::ExtendedColorType::Rgb8)
        .unwrap();
    let done = run(&request(&path, Format::Bmp));
    assert!(
        done.notices.iter().any(|n| n.contains("colour profile")),
        "{:?}",
        done.notices
    );
    assert_eq!(open(&done.output).to_rgb8()[(0, 0)].0, [200, 40, 30]);
}
