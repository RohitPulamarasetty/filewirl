use filewirl_core::{
    Cancellation, Error, extract_animation_frame, inspect, inspect_animation,
    preview_animation_frame,
};
use std::{borrow::Cow, fs};
fn fixture() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(
        &mut bytes,
        4,
        3,
        &[0, 0, 0, 200, 20, 30, 10, 40, 220, 20, 190, 60],
    )
    .unwrap();
    encoder.set_repeat(gif::Repeat::Infinite).unwrap();
    for (width, height, left, top, colour, disposal, delay) in [
        (4, 3, 0, 0, 1, gif::DisposalMethod::Keep, 0),
        (2, 1, 1, 1, 2, gif::DisposalMethod::Previous, 1),
        (1, 1, 3, 2, 3, gif::DisposalMethod::Background, 2),
        (1, 1, 0, 0, 2, gif::DisposalMethod::Keep, 3),
    ] {
        encoder
            .write_frame(&gif::Frame {
                width,
                height,
                left,
                top,
                transparent: Some(0),
                dispose: disposal,
                delay,
                buffer: Cow::Owned(vec![colour; width as usize * height as usize]),
                ..Default::default()
            })
            .unwrap();
    }
    encoder.into_inner().unwrap();
    bytes
}
#[test]
fn explicit_frame_extraction_composites_offsets_previous_and_background_disposal() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let bytes = fixture();
    fs::write(&input, &bytes).unwrap();
    let cancel = Cancellation::default();
    assert!(inspect(&input, &cancel).unwrap().animated);
    let info = inspect_animation(&input, &cancel).unwrap();
    assert_eq!(
        (
            info.width,
            info.height,
            info.frames.len(),
            info.loop_count,
            info.duration_ms
        ),
        (4, 3, 4, Some(0), 60)
    );
    assert_eq!(
        info.frames.iter().map(|f| f.delay_ms).collect::<Vec<_>>(),
        [0, 10, 20, 30]
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    for n in 0..4 {
        let result = extract_animation_frame(&input, n, None, &cancel).unwrap();
        let image = image::open(&result.output).unwrap().into_rgba8();
        assert_eq!(result.bytes, fs::metadata(&result.output).unwrap().len());
        assert!(
            result
                .output
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains(&format!("frame-{:03}", n + 1))
        );
        for (x, y, pixel) in image.enumerate_pixels() {
            let expected = if n == 1 && y == 1 && (1..3).contains(&x) || n == 3 && x == 0 && y == 0
            {
                [10, 40, 220, 255]
            } else if n == 2 && x == 3 && y == 2 {
                [20, 190, 60, 255]
            } else if n == 3 && x == 3 && y == 2 {
                [0, 0, 0, 0]
            } else {
                [200, 20, 30, 255]
            };
            assert_eq!(pixel.0, expected, "frame{n} {x},{y}");
        }
    }
    let collision = dir.path().join("motion-frame-001.png");
    let original = fs::read(&collision).unwrap();
    let second = extract_animation_frame(&input, 0, None, &cancel).unwrap();
    assert_ne!(second.output, collision);
    assert_eq!(fs::read(collision).unwrap(), original);
    let preview = preview_animation_frame(&input, 1, 2, &cancel).unwrap();
    assert_eq!(
        (
            preview.width,
            preview.height,
            preview.source_width,
            preview.source_height
        ),
        (2, 2, 4, 3)
    );
    assert_eq!(fs::read(input).unwrap(), bytes);
}
#[test]
fn invalid_frame_cancel_malformed_and_resource_limits_leave_no_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let bytes = fixture();
    fs::write(&input, &bytes).unwrap();
    let cancel = Cancellation::default();
    assert!(matches!(
        extract_animation_frame(&input, 4, None, &cancel),
        Err(Error::InvalidOptions(_))
    ));
    assert!(preview_animation_frame(&input, 0, 2049, &cancel).is_err());
    let stopped = Cancellation::default();
    stopped.cancel();
    assert!(matches!(
        extract_animation_frame(&input, 0, None, &stopped),
        Err(Error::Cancelled)
    ));
    // Whole frames without the end marker still play; a cut frame does not.
    let mut unmarked = bytes.clone();
    unmarked.pop();
    fs::write(&input, &unmarked).unwrap();
    assert_eq!(inspect_animation(&input, &cancel).unwrap().frames.len(), 4);
    unmarked.truncate(unmarked.len() - 2);
    fs::write(&input, unmarked).unwrap();
    assert!(inspect_animation(&input, &cancel).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_long_recording_is_read_and_every_frame_is_numbered_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("long.gif");
    let cancel = Cancellation::default();
    let mut long = Vec::new();
    let mut encoder = gif::Encoder::new(&mut long, 1, 1, &[0, 0, 0, 255, 255, 255]).unwrap();
    for _ in 0..1001 {
        encoder
            .write_frame(&gif::Frame {
                width: 1,
                height: 1,
                buffer: Cow::Borrowed(&[1]),
                ..Default::default()
            })
            .unwrap();
    }
    encoder.into_inner().unwrap();
    fs::write(&input, long).unwrap();
    assert_eq!(
        inspect_animation(&input, &cancel).unwrap().frames.len(),
        1001
    );
    let done = filewirl_core::extract_animation_frames(&input, None, &cancel).unwrap();
    assert_eq!(done.frames, 1001);
    let mut names: Vec<_> = fs::read_dir(&done.output)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".png"))
        .collect();
    names.sort();
    assert_eq!(names[0], "frame-0001.png");
    assert_eq!(names[1000], "frame-1001.png");
}

#[test]
fn repeat_counts_are_read_and_a_large_canvas_with_many_frames_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("timing.gif");
    let cancel = Cancellation::default();
    for repeat in [None, Some(gif::Repeat::Finite(17))] {
        let mut bytes = Vec::new();
        let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[0, 0, 0, 255, 255, 255]).unwrap();
        if let Some(repeat) = repeat {
            encoder.set_repeat(repeat).unwrap();
        }
        encoder
            .write_frame(&gif::Frame {
                width: 2,
                height: 2,
                delay: u16::MAX,
                buffer: Cow::Borrowed(&[1; 4]),
                ..Default::default()
            })
            .unwrap();
        encoder.into_inner().unwrap();
        fs::write(&path, bytes).unwrap();
        let info = inspect_animation(&path, &cancel).unwrap();
        assert_eq!(info.loop_count, repeat.map(|_| 17));
        assert_eq!(info.duration_ms, 655350);
        assert_eq!(info.frames[0].delay_ms, 655350);
    }
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(&mut bytes, 1000, 1000, &[0, 0, 0, 255, 255, 255]).unwrap();
    for _ in 0..101 {
        encoder
            .write_frame(&gif::Frame {
                width: 1,
                height: 1,
                buffer: Cow::Borrowed(&[1]),
                ..Default::default()
            })
            .unwrap();
    }
    encoder.into_inner().unwrap();
    fs::write(&path, bytes).unwrap();
    assert_eq!(inspect_animation(&path, &cancel).unwrap().frames.len(), 101);
}

#[test]
fn all_frames_commit_as_one_folder_with_verified_pixels_timing_and_collisions() {
    use filewirl_core::extract_animation_frames;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let bytes = fixture();
    fs::write(&input, &bytes).unwrap();
    let cancel = Cancellation::default();
    let existing = dir.path().join("motion-frames");
    fs::create_dir(&existing).unwrap();
    // Even an empty directory belongs to its owner and must not be replaced.
    let result = extract_animation_frames(&input, None, &cancel).unwrap();
    assert_ne!(result.output, existing);
    assert!(existing.is_dir());
    assert_eq!(fs::read_dir(&existing).unwrap().count(), 0);
    let manifest_bytes = fs::read(result.output.join("frames.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes).unwrap();
    assert_eq!(manifest["protocol"], 1);
    assert_eq!(manifest["loop_count"], 0);
    assert_eq!(manifest["duration_ms"], 60);
    assert_eq!(manifest["canvas_policy"], "transparent_web");
    let mut total = manifest_bytes.len() as u64;
    for (n, record) in manifest["frames"].as_array().unwrap().iter().enumerate() {
        assert_eq!(record["index"], n);
        assert_eq!(record["delay_ms"], n * 10);
        let name = format!("frame-{:03}.png", n + 1);
        assert_eq!(record["file"], name);
        let path = result.output.join(name);
        let size = fs::metadata(&path).unwrap().len();
        total += size;
        assert_eq!(record["bytes"], size);
        let single = extract_animation_frame(&input, n as u16, None, &cancel).unwrap();
        assert_eq!(
            image::open(path).unwrap().into_rgba8(),
            image::open(single.output).unwrap().into_rgba8()
        );
    }
    assert_eq!(result.frames, 4);
    assert_eq!(result.bytes, total);
    assert_eq!(fs::read_dir(&result.output).unwrap().count(), 5);
    assert_eq!(fs::read(&input).unwrap(), bytes);
    assert!(!fs::read_dir(dir.path()).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".filewirl-frames-")
    }));
}
#[test]
fn cancellation_after_a_verified_frame_removes_the_whole_private_stage() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let bytes = fixture();
    fs::write(&input, &bytes).unwrap();
    let cancel = Cancellation::default();
    let mut observed = Vec::new();
    let result = filewirl_core::extract_animation_frames_with_progress(
        &input,
        None,
        &cancel,
        |completed, total| {
            observed.push((completed, total));
            if completed == 1 {
                cancel.cancel();
            }
        },
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(observed, [(1, 4)]);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read(input).unwrap(), bytes);
}
#[test]
fn concurrent_folder_exports_never_replace_each_other_or_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let bytes = fixture();
    fs::write(&input, &bytes).unwrap();
    fs::write(dir.path().join("motion-frames"), b"keep me").unwrap();
    let jobs = (0..4)
        .map(|_| {
            let path = input.clone();
            std::thread::spawn(move || {
                filewirl_core::extract_animation_frames(&path, None, &Cancellation::default())
                    .unwrap()
            })
        })
        .collect::<Vec<_>>();
    let results = jobs
        .into_iter()
        .map(|job| job.join().unwrap())
        .collect::<Vec<_>>();
    let mut paths = std::collections::HashSet::new();
    for result in results {
        assert!(paths.insert(result.output.clone()));
        assert_eq!(fs::read_dir(result.output).unwrap().count(), 5);
    }
    assert_eq!(
        fs::read(dir.path().join("motion-frames")).unwrap(),
        b"keep me"
    );
    assert_eq!(fs::read(input).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 6);
}

#[test]
fn a_late_decoder_failure_rolls_back_previously_verified_staged_frames() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("damaged.gif");
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[0, 0, 0, 255, 255, 255]).unwrap();
    encoder
        .write_frame(&gif::Frame {
            width: 2,
            height: 2,
            buffer: Cow::Borrowed(&[1; 4]),
            ..Default::default()
        })
        .unwrap();
    encoder.into_inner().unwrap();
    bytes.pop();
    // Valid second-frame framing with an invalid first LZW code.
    bytes.extend_from_slice(&[0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 1, 0xff, 0, 0x3b]);
    fs::write(&input, &bytes).unwrap();
    let cancel = Cancellation::default();
    assert_eq!(inspect_animation(&input, &cancel).unwrap().frames.len(), 2);
    let mut completed = Vec::new();
    let result =
        filewirl_core::extract_animation_frames_with_progress(&input, None, &cancel, |n, _| {
            completed.push(n)
        });
    assert!(result.is_err());
    assert_eq!(completed, [1]);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read(input).unwrap(), bytes);
}
#[cfg(unix)]
#[test]
fn a_dangling_symlink_collision_is_preserved_during_folder_commit() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    fs::write(&input, fixture()).unwrap();
    let existing = dir.path().join("motion-frames");
    std::os::unix::fs::symlink("absent-target", &existing).unwrap();
    let result =
        filewirl_core::extract_animation_frames(&input, None, &Cancellation::default()).unwrap();
    assert_ne!(result.output, existing);
    assert_eq!(
        fs::read_link(existing).unwrap(),
        std::path::PathBuf::from("absent-target")
    );
    assert!(!dir.path().join("absent-target").exists());
}
