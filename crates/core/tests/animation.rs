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
    assert!(matches!(inspect(&input, &cancel), Err(Error::Animation)));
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
    let mut broken = bytes.clone();
    broken.pop();
    fs::write(&input, broken).unwrap();
    assert!(inspect_animation(&input, &cancel).is_err());
    let mut excessive = Vec::new();
    let mut encoder = gif::Encoder::new(&mut excessive, 1, 1, &[0, 0, 0, 255, 255, 255]).unwrap();
    for _ in 0..201 {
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
    fs::write(&input, excessive).unwrap();
    assert!(matches!(
        inspect_animation(&input, &cancel),
        Err(Error::TooLarge)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn raw_repeat_absence_finite_counts_and_total_canvas_work_are_bounded() {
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
    assert!(matches!(
        inspect_animation(&path, &cancel),
        Err(Error::TooLarge)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}
