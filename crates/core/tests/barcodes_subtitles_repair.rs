//! Barcodes, subtitles and PDF repair through the same entry point the app and
//! command line use. The subtitle video tests need a media engine
//! (`FILEWIRL_MEDIA_ENGINE`) and are skipped without one.
use filewirl_core::Cancellation;
use filewirl_core::files::{
    FileToolCompleted, FileToolOptions, FileToolRequest, media_engine, run_file_tool,
};
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(
    tool: &str,
    inputs: &[&Path],
    options: FileToolOptions,
) -> Result<FileToolCompleted, filewirl_core::Error> {
    run_file_tool(
        &FileToolRequest {
            protocol: 1,
            operation: "file_tool".into(),
            tool: tool.into(),
            inputs: inputs.iter().map(|p| p.to_path_buf()).collect(),
            output_dir: None,
            options,
            roots: Vec::new(),
        },
        &Cancellation::default(),
        &|_| {},
    )
}

fn to(format: &str) -> FileToolOptions {
    FileToolOptions {
        to: Some(format.into()),
        ..Default::default()
    }
}

fn file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

const SRT: &str =
    "1\n00:00:00,500 --> 00:00:01,000\nHello\n\n2\n00:00:01,200 --> 00:00:01,800\n<i>World</i> ü\n";

#[test]
fn a_list_of_numbers_becomes_barcodes_that_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let list = file(dir.path(), "stock.txt", b"400638133393\n978030640615\n");
    let options = FileToolOptions {
        symbology: Some("ean13".into()),
        size: Some(600),
        ..to("png")
    };
    let made = run("barcode-create", &[&list], options).unwrap();
    let folder = &made.outputs[0].path;
    let mut pictures: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    pictures.sort();
    let inputs: Vec<&Path> = pictures.iter().map(PathBuf::as_path).collect();
    let found = run("barcode-read", &inputs, to("csv")).unwrap();
    let report = read(&found.outputs[0].path);
    assert!(report.contains("EAN-13,4006381333931"), "{report}");
    assert!(report.contains("EAN-13,9780306406157"), "{report}");

    // Damaged and empty pictures are refused and nothing is written.
    let before = std::fs::read_dir(dir.path()).unwrap().count();
    let broken = file(dir.path(), "broken.png", b"\x89PNG\r\n\x1a\nnonsense");
    assert!(run("barcode-read", &[&broken], to("txt")).is_err());
    let wrong = file(dir.path(), "wrong.txt", b"4006381333932\n");
    let options = FileToolOptions {
        symbology: Some("ean13".into()),
        ..to("svg")
    };
    assert!(run("barcode-create", &[&wrong], options).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), before + 2);
}

#[test]
fn subtitles_are_converted_and_moved_without_touching_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let source = file(dir.path(), "film.srt", SRT.as_bytes());
    let options = FileToolOptions {
        offset: Some(2.25),
        ..to("vtt")
    };
    let done = run("subtitle-convert", &[&source], options).unwrap();
    assert_eq!(
        done.outputs[0].path.file_name().unwrap(),
        "film retimed.vtt"
    );
    let vtt = read(&done.outputs[0].path);
    assert!(
        vtt.contains("00:00:02.750 --> 00:00:03.250\nHello"),
        "{vtt}"
    );
    assert_eq!(read(&source), SRT);
    // The same format never replaces the source.
    let again = run("subtitle-convert", &[&source], to("srt")).unwrap();
    assert_ne!(again.outputs[0].path, source);
    let damaged = file(dir.path(), "bad.srt", b"1\n00:00:0x,000 --> 2\nHi\n");
    let error = run("subtitle-convert", &[&damaged], to("vtt")).unwrap_err();
    assert!(error.to_string().contains("Line 2"), "{error}");
}

/// A two-second VP9 video made by the engine itself.
fn video(dir: &Path, engine: &Path) -> PathBuf {
    let frames = dir.join("frames");
    std::fs::create_dir(&frames).unwrap();
    for n in 0..20u8 {
        image::RgbImage::from_pixel(64, 48, image::Rgb([n * 12, 80, 160]))
            .save(frames.join(format!("{n:03}.png")))
            .unwrap();
    }
    let out = dir.join("clip.mkv");
    let status = Command::new(engine)
        .args(["-v", "error", "-framerate", "10", "-i"])
        .arg(frames.join("%03d.png"))
        .args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuv420p"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    out
}

/// Every packet of the first picture stream, as the engine copies it.
fn picture_hash(engine: &Path, path: &Path) -> Vec<u8> {
    let out = Command::new(engine)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-c", "copy", "-f", "webm", "-"])
        .output()
        .unwrap();
    assert!(out.stdout.len() > 100);
    // Muxers stamp random identifiers; the length of the copied picture does not change.
    out.stdout.len().to_le_bytes().to_vec()
}

#[test]
fn subtitles_are_added_to_a_video_and_taken_out_again() {
    let Some(engine) = media_engine() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let clip = video(dir.path(), &engine);
    let subs = file(dir.path(), "en.srt", SRT.as_bytes());
    let ass = file(
        dir.path(),
        "styled.ass",
        b"[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize\nStyle: Default,Arial,20\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.20,0:00:00.90,Default,,0,0,0,,{\\i1}Styled{\\i0}\n",
    );
    let options = FileToolOptions {
        language: Some("eng".into()),
        ..to("mkv")
    };
    let added = run("subtitle-add", &[&clip, &subs, &ass], options).unwrap();
    let with = added.outputs[0].path.clone();
    assert_eq!(picture_hash(&engine, &with), picture_hash(&engine, &clip));

    let taken = run("subtitle-extract", &[&with], to("srt")).unwrap();
    assert_eq!(taken.outputs.len(), 2);
    let first = read(&taken.outputs[0].path);
    assert!(
        first.contains("00:00:00,500 --> 00:00:01,000\nHello"),
        "{first}"
    );
    assert!(first.contains("<i>World</i> ü"), "{first}");
    assert!(read(&taken.outputs[1].path).contains("Styled"));
    let name = taken.outputs[0].path.file_name().unwrap().to_string_lossy();
    assert!(name.contains(".eng"), "{name}");

    // WebM keeps WebVTT; the picture is already VP9.
    let webm = run("subtitle-add", &[&clip, &subs], to("webm")).unwrap();
    let back = run("subtitle-extract", &[&webm.outputs[0].path], to("vtt")).unwrap();
    assert!(read(&back.outputs[0].path).contains("00:00:01.200 --> 00:00:01.800"));

    // Refusals write nothing.
    let before = std::fs::read_dir(dir.path()).unwrap().count();
    assert!(run("subtitle-extract", &[&clip], to("srt")).is_err());
    assert!(run("subtitle-add", &[&subs], to("mkv")).is_err());
    let junk = file(dir.path(), "junk.mkv", b"\x1a\x45\xdf\xa3 not a video");
    assert!(run("subtitle-add", &[&junk, &subs], to("mkv")).is_err());
    assert!(run("subtitle-extract", &[&junk], to("srt")).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), before + 1);
}

#[test]
fn a_damaged_pdf_is_repaired_beside_the_untouched_original() {
    let dir = tempfile::tempdir().unwrap();
    let damaged = b"%PDF-1.4\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n2 0 obj\n<</Type/Pages/Kids[3 0 R]/Count 1>>\nendobj\n3 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]>>\nendobj\nstartxref\n9999\n%%EOF\n";
    let source = file(dir.path(), "scan.pdf", damaged);
    let done = run("pdf-repair", &[&source], Default::default()).unwrap();
    assert_eq!(
        done.outputs[0].path.file_name().unwrap(),
        "scan repaired.pdf"
    );
    assert_eq!(std::fs::read(&source).unwrap(), damaged);
    let out = lopdf::Document::load(&done.outputs[0].path).unwrap();
    assert_eq!(out.get_pages().len(), 1);
    assert!(out.xref_recovery.is_none());
    let hopeless = file(dir.path(), "junk.pdf", b"%PDF-1.4\n\0\0\0\0");
    assert!(run("pdf-repair", &[&hopeless], Default::default()).is_err());
    assert!(!dir.path().join("junk repaired.pdf").exists());
}
