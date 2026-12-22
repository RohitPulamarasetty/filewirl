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
            // A quality choice sends the job to the engine route, not the Mac's presets.
            let balanced = FileToolOptions {
                quality: Some("balanced".into()),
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
