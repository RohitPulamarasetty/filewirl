//! Each setting Studio offers must show in what is written. Tests that need
//! the media engine return early without it (set `FILEWIRL_MEDIA_ENGINE`).
use super::tests_support::{request, run, write};
use super::{FileToolOptions, TableEdit, TableFilter, media_engine, system_media_available};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn to(format: &str) -> FileToolOptions {
    FileToolOptions {
        to: Some(format.into()),
        ..Default::default()
    }
}

fn named(options: FileToolOptions) -> FileToolOptions {
    FileToolOptions {
        name: Some("Chosen".into()),
        ..options
    }
}

/// A mono 16-bit tone.
fn tone(dir: &Path, name: &str, rate: u32, seconds: u32) -> PathBuf {
    let data: Vec<u8> = (0..rate * seconds)
        .flat_map(|i| (((i as f32 * 0.3).sin() * 9000.0) as i16).to_le_bytes())
        .collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    write(dir, name, &wav)
}

#[test]
fn a_typed_file_name_names_the_result_of_a_single_file() {
    let dir = tempfile::tempdir().unwrap();
    let csv = write(dir.path(), "t.csv", b"a,b\n 1 ,2\n");
    let json = write(dir.path(), "d.json", b"{\"a\":1}");
    let text = write(dir.path(), "n.txt", b"hello\n");
    let output = |tool: &str, input: &Path, options: FileToolOptions| {
        let done = run(&request(tool, vec![input.to_path_buf()], named(options)))
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        done.outputs[0].path.clone()
    };
    let starts = |path: &Path| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("Chosen"), "{name}");
    };
    for (tool, input, options, expected) in [
        ("csv-clean", &csv, to("csv"), "a,b\n1,2\n"),
        ("sheet-edit", &csv, to("csv"), "a,b\n 1 ,2\n"),
        (
            "data-format",
            &json,
            FileToolOptions::default(),
            "{\n  \"a\": 1\n}",
        ),
        (
            "text-encoding",
            &text,
            FileToolOptions::default(),
            "hello\n",
        ),
        ("base64", &text, to("txt"), "aGVsbG8K\n"),
    ] {
        let path = output(tool, input, options);
        starts(&path);
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written.trim_end(), expected.trim_end(), "{tool}");
    }
    let parts = output("csv-split", &csv, FileToolOptions::default());
    starts(&parts);
    assert_eq!(fs::read_dir(&parts).unwrap().count(), 1);
    let big = write(dir.path(), "big.bin", &vec![7; 3 * 1024 * 1024]);
    let part = FileToolOptions {
        part_bytes: Some(1024 * 1024),
        ..Default::default()
    };
    let pieces = output("file-split", &big, part);
    starts(&pieces);
    let code = output("qr-create", &text, to("svg"));
    starts(&code);
    assert!(fs::read_to_string(&code).unwrap().contains("<svg"));
    let zip = run(&request("archive-create", vec![text.clone()], to("zip")))
        .unwrap()
        .outputs[0]
        .path
        .clone();
    let tar = output("archive-convert", &zip, to("tar"));
    starts(&tar);
    let bytes = fs::read(&tar).unwrap();
    assert!(bytes.windows(6).any(|w| w == b"hello\n"));
}

#[test]
fn the_chosen_table_format_applies_to_every_file() {
    let dir = tempfile::tempdir().unwrap();
    let semi = write(dir.path(), "semi.csv", b"a;b\n1;2\n");
    let tab = write(dir.path(), "tab.tsv", b"c\td\n3\t4\n");
    let cleaned = |format: &str| -> Vec<String> {
        run(&request(
            "csv-clean",
            vec![semi.clone(), tab.clone()],
            to(format),
        ))
        .unwrap()
        .outputs
        .iter()
        .map(|o| fs::read_to_string(&o.path).unwrap())
        .collect()
    };
    // A CSV saved as CSV keeps its semicolons; the TSV really becomes CSV.
    assert_eq!(cleaned("csv"), ["a;b\n1;2\n", "c,d\n3,4\n"]);
    assert_eq!(cleaned("tsv"), ["a\tb\n1\t2\n", "c\td\n3\t4\n"]);
    let merged = run(&request("csv-merge", vec![tab, semi], to("csv"))).unwrap();
    let text = fs::read_to_string(&merged.outputs[0].path).unwrap();
    assert!(text.starts_with("c,d,a,b\n"), "{text}");
}

#[test]
fn match_capitals_belongs_to_find_not_to_the_row_filter() {
    let dir = tempfile::tempdir().unwrap();
    let csv = write(dir.path(), "p.csv", b"city,note\nLondon,x\nParis,X\n");
    let options = FileToolOptions {
        edit: Some(TableEdit {
            find: Some("x".into()),
            replace: Some("y".into()),
            case_sensitive: true,
            filter: Some(TableFilter {
                column: "#1".into(),
                op: "equals".into(),
                value: "london".into(),
            }),
            ..Default::default()
        }),
        ..to("csv")
    };
    let done = run(&request("sheet-edit", vec![csv], options)).unwrap();
    assert_eq!(
        fs::read_to_string(&done.outputs[0].path).unwrap(),
        "city,note\nLondon,y\n"
    );
}

#[test]
fn compression_levels_a_format_lacks_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text = write(dir.path(), "a.txt", &b"squeeze me ".repeat(2000));
    let level = |format: &str, level| FileToolOptions {
        level: Some(level),
        name: Some(format!("{format} {level}")),
        ..to(format)
    };
    for format in ["tar.bz2", "tar.xz"] {
        let refused = run(&request(
            "archive-create",
            vec![text.clone()],
            level(format, 0),
        ));
        assert!(refused.is_err(), "{format}");
    }
    let size = |format: &str, n| {
        let done = run(&request(
            "archive-create",
            vec![text.clone()],
            level(format, n),
        ))
        .unwrap();
        done.outputs[0].bytes
    };
    for format in ["zip", "7z", "tar.gz"] {
        assert!(size(format, 0) > 20_000, "{format} stores");
        assert!(size(format, 9) < 2_000, "{format} compresses");
    }
}

#[test]
fn joins_refuse_settings_for_one_recording() {
    let dir = tempfile::tempdir().unwrap();
    let a = tone(dir.path(), "a.wav", 8_000, 1);
    let b = tone(dir.path(), "b.wav", 8_000, 1);
    let combine = FileToolOptions {
        combine: Some(true),
        ..to("wav")
    };
    for options in [
        FileToolOptions {
            start: Some(0.5),
            ..combine.clone()
        },
        FileToolOptions {
            end: Some(0.5),
            ..combine.clone()
        },
        FileToolOptions {
            normalize: Some(true),
            ..combine.clone()
        },
        FileToolOptions {
            fade_in: Some(0.5),
            ..combine.clone()
        },
        FileToolOptions {
            fade_out: Some(0.5),
            ..combine.clone()
        },
    ] {
        assert!(
            run(&request(
                "audio-convert",
                vec![a.clone(), b.clone()],
                options
            ))
            .is_err()
        );
    }
    let done = run(&request("audio-convert", vec![a, b], combine)).unwrap();
    assert_eq!(done.outputs[0].bytes, 44 + 2 * 2 * 8_000);
}

#[test]
fn sample_rates_an_encoder_cannot_write_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let src = tone(dir.path(), "a.wav", 44_100, 1);
    let at = |format: &str, rate| FileToolOptions {
        sample_rate: Some(rate),
        ..to(format)
    };
    for (format, rate) in [("mp3", 96_000), ("opus", 44_100), ("opus", 22_050)] {
        let error = run(&request(
            "audio-convert",
            vec![src.clone()],
            at(format, rate),
        ))
        .unwrap_err()
        .to_string();
        assert!(error.contains("can't be saved at"), "{error}");
    }
    let done = run(&request("audio-convert", vec![src], at("wav", 96_000))).unwrap();
    let wav = fs::read(&done.outputs[0].path).unwrap();
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 96_000);
}

#[test]
fn a_bitrate_the_encoder_lowers_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let src = tone(dir.path(), "voice.wav", 22_050, 2);
    let high = |format: &str| FileToolOptions {
        bitrate: Some(256),
        ..to(format)
    };
    // Studio's default quality must still save a voice recording as M4A.
    if system_media_available() && super::media::system_audio_encoder_available("aac") {
        let done = run(&request("audio-convert", vec![src.clone()], high("m4a"))).unwrap();
        assert!(done.outputs[0].bytes < 256_000 * 2 / 8);
        assert!(done.notices.iter().any(|n| n.contains("256 kbps")));
    }
    if media_engine().is_some() {
        let done = run(&request("audio-convert", vec![src], high("mp3"))).unwrap();
        // Two seconds at 160 kbps is about 40 kB; 256 kbps would be 64 kB.
        let bytes = done.outputs[0].bytes;
        assert!((36_000..48_000).contains(&bytes), "{bytes}");
        assert!(done.notices.iter().any(|n| n.contains("at most 160")));
    }
}

#[test]
fn picture_series_name_the_folder_and_say_when_they_stop() {
    if media_engine().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // 121 seconds of tiny pictures read at 25 per second.
    let one = dir.path().join("p0000.png");
    image::RgbImage::new(16, 16).save(&one).unwrap();
    for n in 1..3025 {
        fs::copy(&one, dir.path().join(format!("p{n:04}.png"))).unwrap();
    }
    // The open-formats engine writes WebM, not MP4.
    let engine = media_engine().unwrap();
    let (name, codec, container) = if super::video::engine_video_outputs(&engine).contains(&"mp4") {
        ("long.mp4", "mpeg4", "mp4")
    } else {
        ("long.webm", "libvpx-vp9", "webm")
    };
    let video = dir.path().join(name);
    let args = ["-c:v", codec, "-f", container].map(String::from);
    super::media::run_engine(
        &dir.path().join("p%04d.png"),
        &args,
        Some(&video),
        &Default::default(),
    )
    .unwrap();
    let every = FileToolOptions {
        fps: Some(30.0),
        ..named(to("jpg"))
    };
    let done = run(&request("video-frames", vec![video.clone()], every)).unwrap();
    let folder = &done.outputs[0].path;
    assert_eq!(folder.file_name().unwrap(), "Chosen");
    assert_eq!(fs::read_dir(folder).unwrap().count(), 3000);
    assert!(done.notices.iter().any(|n| n.contains("stopped at 3000")));
    let done = run(&request("video-frames", vec![video], named(to("png")))).unwrap();
    assert_eq!(done.outputs[0].path.file_name().unwrap(), "Chosen.png");
    assert_eq!(image::open(&done.outputs[0].path).unwrap().width(), 16);
}

#[test]
fn layout_page_size_and_numbering_settings_show_in_the_output() {
    let dir = tempfile::tempdir().unwrap();
    let json = write(dir.path(), "d.json", br#"[{"a":1}]"#);
    let csv = write(dir.path(), "t.csv", b"a,b\n1,2\n");
    let text = write(dir.path(), "n.txt", b"https://example.com\n");
    let bytes = |tool: &str, input: &Path, options: FileToolOptions| {
        let done = run(&request(tool, vec![input.to_path_buf()], options))
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        fs::read(&done.outputs[0].path).unwrap()
    };
    let layout = |pretty, name: &str| FileToolOptions {
        pretty: Some(pretty),
        indent: Some(4),
        name: Some(name.into()),
        ..to("json")
    };
    let wide = bytes("data-convert", &json, layout(true, "wide"));
    assert!(String::from_utf8(wide).unwrap().contains("\n        \"a\""));
    let compact = bytes("data-convert", &json, layout(false, "compact"));
    assert!(!compact.contains(&b' '));
    let windows = FileToolOptions {
        line_endings: Some("crlf".into()),
        ..to("txt")
    };
    let table = bytes("sheet-convert", &csv, windows);
    assert!(table.windows(2).any(|w| w == b"\r\n"));
    let letter = FileToolOptions {
        page: Some("letter".into()),
        ..to("pdf")
    };
    let pdf = bytes("document-convert", &text, letter);
    let pdf = lopdf::Document::load_mem(&pdf).unwrap();
    let id = *pdf.get_pages().values().next().unwrap();
    let page = pdf.get_dictionary(id).unwrap();
    let media = format!("{:?}", page.get(b"MediaBox").unwrap());
    assert!(media.contains("612") && media.contains("792"), "{media}");
    let code = FileToolOptions {
        size: Some(512),
        ..to("png")
    };
    let png = bytes("qr-create", &text, code);
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 512);
    let numbered = FileToolOptions {
        pattern: Some("scan {n}".into()),
        start_number: Some(7),
        digits: Some(3),
        preview: Some(true),
        ..Default::default()
    };
    let done = run(&request("batch-rename", vec![text], numbered)).unwrap();
    assert_eq!(done.preview[0].1, "scan 007.txt");
}

#[test]
fn a_sound_file_given_to_a_video_tool_is_not_called_damaged() {
    if media_engine().is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let sound = tone(dir.path(), "song.wav", 8_000, 1);
    for (tool, format) in [("video-convert", "webm"), ("video-frames", "png")] {
        let error = run(&request(tool, vec![sound.clone()], to(format)))
            .unwrap_err()
            .to_string();
        assert!(error.contains("has no picture"), "{tool}: {error}");
        assert!(!error.contains("damaged"), "{tool}: {error}");
    }
}

#[test]
fn a_quality_the_mac_cannot_apply_to_mp4_is_not_blamed_on_a_missing_engine() {
    let Some(engine) = media_engine() else {
        return;
    };
    // Only where macOS writes MP4 itself because nothing else here can.
    if !system_media_available() || super::video::writes_with_engine_or_ffmpeg(&engine, "mp4") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let clip = write(dir.path(), "clip.mp4", b"not really a movie");
    let error = run(&request(
        "video-convert",
        vec![clip],
        FileToolOptions {
            quality: Some("high".into()),
            ..to("mp4")
        },
    ))
    .unwrap_err()
    .to_string();
    assert!(error.contains("Apple's video converter"), "{error}");
    assert!(!error.contains("need Filewirl's media engine"), "{error}");
}

#[test]
fn a_missing_output_folder_is_named_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let csv = write(dir.path(), "t.csv", b"a,b\n1,2\n");
    let mut asked = request("csv-clean", vec![csv], FileToolOptions::default());
    asked.output_dir = Some(dir.path().join("not made yet"));
    let error = run(&asked).unwrap_err().to_string();
    assert!(error.contains("folder to save into"), "{error}");
    assert!(!dir.path().join("not made yet").exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn table_and_text_batches_report_each_file_as_it_finishes() {
    use std::sync::Mutex;
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<PathBuf> = (0..3)
        .map(|i| write(dir.path(), &format!("f{i}.csv"), b"a,b\n1,2\n3,4\n"))
        .collect();
    let text: Vec<PathBuf> = (0..3)
        .map(|i| write(dir.path(), &format!("t{i}.txt"), b"hello\n"))
        .collect();
    let json: Vec<PathBuf> = (0..3)
        .map(|i| write(dir.path(), &format!("j{i}.json"), b"{\"a\":1}"))
        .collect();
    for (tool, inputs, options) in [
        ("csv-clean", files.clone(), FileToolOptions::default()),
        (
            "csv-split",
            files.clone(),
            FileToolOptions {
                rows_per_file: Some(1),
                ..Default::default()
            },
        ),
        ("text-encoding", text.clone(), FileToolOptions::default()),
        ("data-format", json, FileToolOptions::default()),
        ("base64", text, to("txt")),
    ] {
        let seen = Mutex::new(Vec::new());
        let asked = request(tool, inputs, options);
        super::run_file_tool(&asked, &crate::Cancellation::default(), &|p| {
            seen.lock().unwrap().push((p.completed, p.total))
        })
        .unwrap_or_else(|e| panic!("{tool}: {e}"));
        let seen = seen.into_inner().unwrap();
        assert_eq!(seen.first(), Some(&(0, 3)), "{tool}: {seen:?}");
        assert_eq!(seen.last(), Some(&(3, 3)), "{tool}: {seen:?}");
        assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0), "{tool}");
    }
}

#[test]
fn one_damaged_file_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        write(dir.path(), "first.json", b"{\"a\":1}"),
        write(dir.path(), "broken.json", b"{\"a\":"),
        write(dir.path(), "last.json", b"{\"b\":2}"),
    ];
    let done = run(&request("data-convert", files.clone(), to("yaml"))).unwrap();
    let names: Vec<_> = done
        .outputs
        .iter()
        .map(|o| super::display_name(&o.path))
        .collect();
    assert_eq!(names, ["first.yaml", "last.yaml"]);
    assert_eq!(done.failures.len(), 1);
    assert_eq!(
        (done.failures[0].file, &*done.failures[0].name),
        (1, "broken.json")
    );
    assert!(done.failures[0].message.contains("can't be read"));
    // Only what was read counts towards the size of the originals.
    assert_eq!(done.source_bytes, 14);
    assert!(!done.stopped);
    // A file that has gone missing is one more that could not be processed.
    fs::remove_file(&files[2]).unwrap();
    let done = run(&request("data-convert", files.clone(), to("yaml"))).unwrap();
    assert_eq!((done.outputs.len(), done.failures.len()), (1, 2));
    // With nothing to show for it, it is an error, not an empty success.
    let error = run(&request("data-convert", files[1..].to_vec(), to("yaml")));
    assert!(error.unwrap_err().to_string().contains("can't be read"));
}

#[test]
fn stopping_a_batch_reports_what_was_already_saved() {
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<PathBuf> = (0..3)
        .map(|i| write(dir.path(), &format!("j{i}.json"), b"{\"a\":1}"))
        .collect();
    let stop_at = |file: usize| {
        let cancel = crate::Cancellation::default();
        super::run_file_tool(
            &request("data-convert", files.clone(), to("yaml")),
            &cancel,
            &|p| {
                if p.completed == file && p.stage == "working" {
                    cancel.cancel();
                }
            },
        )
    };
    assert!(matches!(stop_at(0), Err(crate::Error::Cancelled)));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
    let done = stop_at(1).unwrap();
    assert!(done.stopped && done.failures.is_empty());
    assert_eq!(done.outputs.len(), 1);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
}

#[test]
fn a_notice_about_one_file_names_it_and_a_shared_one_is_said_once() {
    let dir = tempfile::tempdir().unwrap();
    let head = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
    let line = "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,";
    let styled = format!("{head}{line}{{\\pos(1,2)}}Hi\n");
    let plain = b"1\n00:00:01,000 --> 00:00:02,000\nHi\n";
    let a = write(dir.path(), "a.ass", styled.as_bytes());
    let b = write(dir.path(), "b.ass", styled.as_bytes());
    let c = write(dir.path(), "c.srt", plain);
    let alone = run(&request("subtitle-convert", vec![a.clone()], to("srt")))
        .unwrap()
        .notices;
    assert_eq!(alone.len(), 1, "{alone:?}");
    let both = run(&request("subtitle-convert", vec![a.clone(), b], to("srt")));
    assert_eq!(both.unwrap().notices, alone);
    let mixed = run(&request("subtitle-convert", vec![a, c], to("srt")));
    assert_eq!(mixed.unwrap().notices, [format!("a.ass: {}", alone[0])]);
}

#[test]
fn a_setting_a_tool_does_not_read_is_refused_not_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let text = write(dir.path(), "n.txt", b"hello\n");
    let refused = |tool: &str, options: FileToolOptions, setting: &str| {
        let error = run(&request(tool, vec![text.clone()], options))
            .expect_err(&format!("{tool} accepted {setting} and ignored it"))
            .to_string();
        assert!(error.contains(setting), "{tool}: {error}");
    };
    refused(
        "file-hashes",
        FileToolOptions {
            pretty: Some(true),
            ..Default::default()
        },
        "pretty",
    );
    refused(
        "text-encoding",
        FileToolOptions {
            fps: Some(30.0),
            ..Default::default()
        },
        "fps",
    );
    refused(
        "pdf-text",
        FileToolOptions {
            bitrate: Some(128),
            ..Default::default()
        },
        "bitrate",
    );
    // A setting the tool does read is still accepted.
    run(&request(
        "text-encoding",
        vec![text],
        FileToolOptions {
            line_endings: Some("crlf".into()),
            ..Default::default()
        },
    ))
    .unwrap();
}
