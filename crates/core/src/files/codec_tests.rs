//! Phone video (H.264, HEVC, AAC) through whatever routes this computer has.
//!
//! The bundled engine is the open-formats build, which opens none of these. So
//! each test asks the tool to do the work and accepts exactly two outcomes: it
//! works and the result is correct, or it refuses with a message that names
//! the codec and the way forward. A runner that is known to have a route says
//! so in `FILEWIRL_REQUIRE_CODEC_ROUTES` (for example `h264,hevc`); there a
//! refusal fails the test, so a route that silently stops working is caught.
//! Needs the media engine (`FILEWIRL_MEDIA_ENGINE`); without it the tests end
//! at once, as the other media tests do.
use super::tests_support::{request, run};
use super::{FileToolCompleted, FileToolOptions, media_engine, video, video_outputs_with};
use crate::Error;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/codecs")
        .join(name)
}

/// A copy of a fixture in a fresh folder, so results land beside the copy.
fn copy(dir: &Path, name: &str) -> PathBuf {
    let to = dir.join(name);
    std::fs::copy(fixture(name), &to).unwrap();
    to
}

fn required(codec: &str) -> bool {
    std::env::var("FILEWIRL_REQUIRE_CODEC_ROUTES")
        .is_ok_and(|v| v.split(',').any(|c| c.trim() == codec))
}

fn options(to: &str) -> FileToolOptions {
    FileToolOptions {
        to: Some(to.into()),
        ..Default::default()
    }
}

/// Runs a tool; `None` when this computer has no route for the codec and the
/// refusal is the accurate one.
fn attempt(
    codec: &str,
    tool: &str,
    inputs: Vec<PathBuf>,
    options: FileToolOptions,
) -> Option<FileToolCompleted> {
    match run(&request(tool, inputs, options)) {
        Ok(done) => Some(done),
        Err(Error::CodecUnavailable(message)) => {
            assert!(
                !required(codec),
                "{codec} must open on this runner, but {tool} refused: {message}"
            );
            let word = match codec {
                "h264" => "H.264",
                "hevc" => "HEVC",
                _ => codec,
            };
            assert!(
                message.contains(word) || message.contains("can't save"),
                "the refusal should name {word}: {message}"
            );
            assert!(message.contains("FFmpeg"), "and a way forward: {message}");
            None
        }
        Err(other) => panic!("{tool} on {codec} failed: {other:?}"),
    }
}

fn pixel(path: &Path, x: u32, y: u32) -> [u8; 3] {
    let image = image::open(path).unwrap().to_rgb8();
    image.get_pixel(x, y).0
}

fn red(p: [u8; 3]) -> bool {
    p[0] > 140 && p[1] < 120 && p[2] < 120
}

fn blue(p: [u8; 3]) -> bool {
    p[2] > 140 && p[0] < 120 && p[1] < 120
}

fn engine_present() -> bool {
    media_engine().is_some()
}

#[test]
fn a_still_from_phone_video_has_the_right_colours_and_size() {
    if !engine_present() {
        return;
    }
    for (codec, file) in [("h264", "h264-aac.mp4"), ("hevc", "hevc-aac.mp4")] {
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), file);
        let still = FileToolOptions {
            start: Some(0.0),
            ..options("png")
        };
        let Some(done) = attempt(codec, "video-frames", vec![source], still) else {
            continue;
        };
        let out = &done.outputs[0].path;
        assert_eq!(image::image_dimensions(out).unwrap(), (160, 96), "{codec}");
        // Left half red, right half blue, clear of the white square.
        assert!(red(pixel(out, 6, 6)), "{codec} {:?}", pixel(out, 6, 6));
        assert!(blue(pixel(out, 150, 6)), "{codec} {:?}", pixel(out, 150, 6));
    }
}

/// 1080 rows are stored as 1088 and HD colours use another matrix than small
/// video, and HDR is 10-bit: each has gone wrong separately from the tiny clips.
#[test]
fn hd_and_hdr_phone_video_keep_their_colours_to_the_last_row() {
    if !engine_present() {
        return;
    }
    for (codec, file, size) in [
        ("h264", "h264-1080.mp4", (1920, 1080)),
        ("hevc", "hevc-1080.mp4", (1920, 1080)),
        ("hevc", "hevc-hdr.mp4", (640, 360)),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), file);
        let still = FileToolOptions {
            start: Some(0.0),
            ..options("png")
        };
        let Some(done) = attempt(codec, "video-frames", vec![source.clone()], still) else {
            continue;
        };
        let picture = image::open(&done.outputs[0].path).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), size, "{file}");
        for y in [4, size.1 - 3] {
            let (left, right) = (
                picture.get_pixel(size.0 / 4, y).0,
                picture.get_pixel(size.0 * 3 / 4, y).0,
            );
            println!("{file} row {y}: {left:?} {right:?}");
            if file == "hevc-hdr.mp4" {
                // HDR is brought into ordinary range differently on each system.
                assert!(left[0] > left[2] + 60, "{file} row {y}: {left:?}");
                assert!(right[2] > right[0] + 60, "{file} row {y}: {right:?}");
                continue;
            }
            for (seen, wanted) in [(left, [200u8, 40, 40]), (right, [40, 40, 200])] {
                assert!(
                    seen.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 9),
                    "{file} row {y}: {seen:?} should be close to {wanted:?}"
                );
            }
        }
        let done = run(&request("video-convert", vec![source], options("webm"))).unwrap();
        let path = &done.outputs[0].path;
        let converted = video::clip(path, path).unwrap();
        assert_eq!((converted.width, converted.height), size, "{file}");
        assert!((converted.seconds - 1.0).abs() < 0.2, "{file}");
    }
}

/// Only the part asked for is decoded; it must be the right part.
#[test]
fn part_of_a_phone_video_is_the_right_part() {
    if !engine_present() {
        return;
    }
    // The white square's centre moves 2.8 pixels a frame, 25 frames a second.
    let square = |path: &Path| {
        let image = image::open(path).unwrap().to_rgb8();
        let lit: Vec<u32> = (0..image.width())
            .filter(|x| image.get_pixel(*x, 48).0.iter().all(|v| *v > 170))
            .collect();
        f64::from(lit.iter().sum::<u32>()) / lit.len() as f64
    };
    for (codec, file) in [("h264", "h264-aac.mp4"), ("hevc", "hevc-aac.mp4")] {
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), file);
        let still = FileToolOptions {
            start: Some(1.0),
            ..options("png")
        };
        let Some(done) = attempt(codec, "video-frames", vec![source.clone()], still) else {
            continue;
        };
        let at = square(&done.outputs[0].path);
        assert!((at - 80.0).abs() < 5.0, "{codec} still at 1 s: {at}");

        let clip_options = FileToolOptions {
            start: Some(0.8),
            end: Some(1.6),
            ..options("webm")
        };
        let done = run(&request(
            "video-convert",
            vec![source.clone()],
            clip_options,
        ))
        .unwrap();
        let path = done.outputs[0].path.clone();
        let part = video::clip(&path, &path).unwrap();
        assert!(
            (part.seconds - 0.8).abs() < 0.12,
            "{codec} {}",
            part.seconds
        );
        assert!(part.sound, "{codec}");
        let first = FileToolOptions {
            start: Some(0.0),
            ..options("png")
        };
        let done = run(&request("video-frames", vec![path], first)).unwrap();
        let at = square(&done.outputs[0].path);
        assert!((at - 66.0).abs() < 6.0, "{codec} clip from 0.8 s: {at}");

        let preview =
            super::media_preview::media_preview(&source, Some(1.0), false, &Default::default())
                .unwrap();
        assert!(preview.frame.is_some(), "{codec} has no preview picture");
    }
}

/// Phone video in, edited MP4 out: what most people do with it.
#[test]
fn phone_video_is_cropped_turned_muted_and_joined_as_mp4() {
    let Some(engine) = media_engine() else {
        return;
    };
    if !video_outputs_with(Some(&engine)).contains(&"mp4") {
        return;
    }
    for (codec, file) in [("h264", "h264-aac.mp4"), ("hevc", "hevc-aac.mp4")] {
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), file);
        let edited = FileToolOptions {
            rotate: Some(90),
            mute: Some(true),
            start: Some(0.5),
            end: Some(1.5),
            ..options("mp4")
        };
        let Some(done) = attempt(codec, "video-convert", vec![source.clone()], edited) else {
            continue;
        };
        let path = &done.outputs[0].path;
        let turned = video::clip(path, path).unwrap();
        assert_eq!((turned.width, turned.height), (96, 160), "{codec}");
        assert!(!turned.sound, "{codec} should be silent");
        assert!(
            (turned.seconds - 1.0).abs() < 0.15,
            "{codec} {}",
            turned.seconds
        );

        let done = run(&request(
            "video-merge",
            vec![source.clone(), source],
            options("mp4"),
        ))
        .unwrap();
        let path = &done.outputs[0].path;
        let joined = video::clip(path, path).unwrap();
        assert!(
            (joined.seconds - 4.0).abs() < 0.4,
            "{codec} {}",
            joined.seconds
        );
        assert!(joined.sound, "{codec}");
    }
}

/// Phone codecs also arrive in MKV, with sound the engine reads itself, beside
/// open video, and in files with the wrong ending.
#[test]
fn phone_codecs_open_in_other_containers_and_pairings() {
    let Some(engine) = media_engine() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let make = |name: &str, args: &[&str]| {
        let path = dir.path().join(name);
        let made = std::process::Command::new(&engine)
            .args(["-v", "error", "-y"])
            .args(args)
            .arg(&path)
            .status()
            .unwrap();
        assert!(made.success(), "{name}");
        path
    };
    let phone = copy(dir.path(), "h264-aac.mp4");
    let phone = phone.to_str().unwrap();
    let hevc = copy(dir.path(), "hevc-aac.mp4");
    let hevc = hevc.to_str().unwrap();
    // Any sound will do; it only has to survive.
    let opus = make(
        "two.wav",
        &["-f", "s16le", "-ar", "8000", "-ac", "1", "-i", phone],
    );
    let opus = opus.to_str().unwrap();
    let mut files = vec![
        ("h264", make("h264.mkv", &["-i", phone, "-c", "copy"])),
        ("hevc", make("hevc.mkv", &["-i", hevc, "-c", "copy"])),
        (
            "h264",
            make(
                "opus.mkv",
                &[
                    "-i", phone, "-i", opus, "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a",
                    "libopus",
                ],
            ),
        ),
    ];
    // VP9, which the engine opens, beside AAC, which it doesn't.
    let vp9 = run(&request(
        "video-convert",
        vec![PathBuf::from(phone)],
        options("webm"),
    ));
    if let Ok(vp9) = vp9 {
        let vp9 = vp9.outputs[0].path.to_str().unwrap().to_string();
        files.push((
            "aac",
            make(
                "vp9-aac.mkv",
                &[
                    "-i", &vp9, "-i", phone, "-map", "0:v", "-map", "1:a", "-c", "copy",
                ],
            ),
        ));
    }
    if cfg!(target_os = "macos") {
        let misnamed = dir.path().join("clip.video");
        std::fs::copy(phone, &misnamed).unwrap();
        files.push(("h264", misnamed));
    }
    for (codec, source) in files {
        let name = source.file_name().unwrap().to_string_lossy().into_owned();
        let Some(done) = attempt(codec, "video-convert", vec![source], options("webm")) else {
            continue;
        };
        let path = &done.outputs[0].path;
        let converted = video::clip(path, path).unwrap();
        assert_eq!((converted.width, converted.height), (160, 96), "{name}");
        assert!(converted.sound, "{name} lost its sound");
    }
}

#[test]
fn sideways_phone_video_is_turned_upright() {
    if !engine_present() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = copy(dir.path(), "h264-aac-portrait.mp4");
    let still = FileToolOptions {
        start: Some(0.0),
        ..options("png")
    };
    let Some(done) = attempt("h264", "video-frames", vec![source.clone()], still) else {
        return;
    };
    let out = &done.outputs[0].path;
    // Stored 160 × 96 with a quarter turn counter-clockwise to apply: the red
    // half ends up at the bottom.
    assert_eq!(image::image_dimensions(out).unwrap(), (96, 160));
    assert!(red(pixel(out, 6, 153)), "{:?}", pixel(out, 6, 153));
    assert!(blue(pixel(out, 6, 6)), "{:?}", pixel(out, 6, 6));
    // The converted video is upright too.
    let done = run(&request("video-convert", vec![source], options("webm"))).unwrap();
    let shaped = video::clip(&done.outputs[0].path, &done.outputs[0].path).unwrap();
    assert_eq!((shaped.width, shaped.height), (96, 160));
}

#[test]
fn phone_video_converts_splits_and_joins() {
    if !engine_present() {
        return;
    }
    for (codec, file) in [("h264", "h264-aac.mp4"), ("hevc", "hevc-aac.mp4")] {
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), file);
        let Some(done) = attempt(
            codec,
            "video-convert",
            vec![source.clone()],
            options("webm"),
        ) else {
            continue;
        };
        let path = &done.outputs[0].path;
        let converted = video::clip(path, path).unwrap();
        assert_eq!((converted.width, converted.height), (160, 96), "{codec}");
        assert!(
            (converted.seconds - 2.0).abs() < 0.3,
            "{codec} {}",
            converted.seconds
        );
        assert!(converted.sound, "{codec} lost its sound");

        let halves = FileToolOptions {
            segment: Some(1.0),
            ..options("webm")
        };
        let done = run(&request("video-split", vec![source.clone()], halves)).unwrap();
        let count = std::fs::read_dir(&done.outputs[0].path).unwrap().count();
        assert_eq!(count, 2, "{codec}");

        let done = run(&request(
            "video-merge",
            vec![source.clone(), source.clone()],
            options("webm"),
        ))
        .unwrap();
        let path = &done.outputs[0].path;
        let joined = video::clip(path, path).unwrap();
        assert!(
            (joined.seconds - 4.0).abs() < 0.4,
            "{codec} {}",
            joined.seconds
        );
        assert!(joined.sound, "{codec}");

        // MP4 is offered only where this computer can write it.
        let engine = media_engine().unwrap();
        if video_outputs_with(Some(&engine)).contains(&"mp4") {
            // A quality choice sends the job to the engine route. A Mac without
            // FFmpeg saves with Apple's presets, which have no quality setting.
            let engine_writes = video::writes_with_engine_or_ffmpeg(&engine, "mp4");
            let balanced = FileToolOptions {
                quality: engine_writes.then(|| "balanced".into()),
                ..options("mp4")
            };
            let done = run(&request("video-convert", vec![source], balanced)).unwrap();
            let path = &done.outputs[0].path;
            let mp4 = video::clip(path, path).unwrap();
            assert_eq!((mp4.width, mp4.height), (160, 96), "{codec}");
            assert!(mp4.sound, "{codec}");
            assert!((mp4.seconds - 2.0).abs() < 0.3, "{codec} {}", mp4.seconds);
        }
    }
}

#[test]
fn aac_sound_in_phone_video_is_decoded_by_filewirl_itself() {
    // No external route is involved: the AAC-LC decoder is built in.
    let dir = tempfile::tempdir().unwrap();
    let source = copy(dir.path(), "h264-aac.mp4");
    let done = run(&request("video-audio", vec![source], options("wav"))).unwrap();
    let bytes = std::fs::read(&done.outputs[0].path).unwrap();
    // 2 s of 44.1 kHz stereo 16-bit, give or take the encoder's priming.
    let data = &bytes[44..];
    assert!(
        (data.len() as f64 - 352_800.0).abs() < 352_800.0 * 0.1,
        "{} bytes",
        data.len()
    );
    let loud = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| u64::from(i32::from(i16::from_le_bytes(*s)).unsigned_abs()))
        .max()
        .unwrap();
    assert!(loud > 4000, "the tone should be audible, peak {loud}");
}

/// The four-letter name a finished MP4 or MOV gives its picture.
fn picture_tag(path: &Path, tags: &[&[u8; 4]]) -> bool {
    let bytes = std::fs::read(path).unwrap();
    tags.iter()
        .any(|t| bytes.windows(4).any(|w| w == t.as_slice()))
}

#[test]
fn hevc_and_prores_are_saved_where_they_are_offered() {
    let Some(engine) = media_engine() else {
        return;
    };
    let offered = super::video_codecs_with(Some(&engine));
    for (codec, preset, to, tag) in [
        ("hevc", "hevc-1080p", "mp4", b"hvc1"),
        ("hevc", "hevc-best", "mov", b"hvc1"),
        ("prores", "prores", "mov", b"apcn"),
    ] {
        // `save-hevc` and `save-prores` name runners known to have the encoder.
        assert!(
            !required(&format!("save-{codec}")) || offered.contains(&codec),
            "{codec} must be offered on this runner: {offered:?}"
        );
        let dir = tempfile::tempdir().unwrap();
        let source = copy(dir.path(), "h264-aac.mp4");
        let chosen = FileToolOptions {
            preset: Some(preset.into()),
            ..options(to)
        };
        let result = run(&request("video-convert", vec![source], chosen));
        if !offered.contains(&codec) {
            match result {
                Err(Error::CodecUnavailable(message)) => {
                    assert!(message.contains("FFmpeg"), "a way forward: {message}");
                }
                other => panic!("{preset} should be refused plainly: {other:?}"),
            }
            continue;
        }
        let done = match result {
            Ok(done) => done,
            // The encoder is here, but nothing opens the H.264 source.
            Err(Error::CodecUnavailable(m)) if !required("h264") => {
                assert!(m.contains("H.264"), "{m}");
                continue;
            }
            Err(e) => panic!("{preset}: {e:?}"),
        };
        let path = &done.outputs[0].path;
        assert!(picture_tag(path, &[tag]), "{preset} isn't {codec}");
        let saved = super::media::mp4_info(path).unwrap();
        assert!((saved.seconds - 2.0).abs() < 0.3, "{preset}");
    }
}

#[test]
fn hevc_and_prores_refuse_what_they_cannot_hold() {
    if !engine_present() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = copy(dir.path(), "h264-aac.mp4");
    for (preset, to, size) in [
        ("hevc-1080p", "webm", None),
        ("prores", "mp4", None),
        ("prores", "mov", Some(5_000_000)),
    ] {
        let chosen = FileToolOptions {
            preset: Some(preset.into()),
            target_bytes: size,
            ..options(to)
        };
        let result = run(&request("video-convert", vec![source.clone()], chosen));
        assert!(result.is_err(), "{preset} as {to}: {result:?}");
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn every_sound_format_is_saved_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let source = copy(dir.path(), "h264-aac.mp4");
    let outputs = super::available_audio_outputs();
    if engine_present() {
        for to in ["mp3", "opus", "alac", "aiff", "caf", "wav", "flac"] {
            assert!(outputs.contains(&to), "{to} is missing: {outputs:?}");
        }
    }
    for to in outputs {
        let done = run(&request("video-audio", vec![source.clone()], options(to)))
            .unwrap_or_else(|e| panic!("{to}: {e:?}"));
        let saved = &done.outputs[0].path;
        let back = run(&request(
            "audio-convert",
            vec![saved.clone()],
            options("wav"),
        ))
        .unwrap_or_else(|e| panic!("{to} back to WAV: {e:?}"));
        let bytes = std::fs::metadata(&back.outputs[0].path).unwrap().len();
        assert!((300_000..450_000).contains(&bytes), "{to}: {bytes} bytes");
    }
}

#[test]
fn the_codec_report_describes_this_computer_honestly() {
    let engine = media_engine();
    let report = super::media_codecs(engine.as_deref());
    assert_eq!(report.len(), 3);
    // Every codec the runner is known to open is reported as openable.
    for (id, index) in [("h264", 0), ("hevc", 1)] {
        if required(id) {
            assert!(!report[index].decode.is_empty(), "{id}: {report:?}");
        }
    }
}
