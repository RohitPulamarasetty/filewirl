//! Every payload the newer screens send (`fixtures/ui-calls.json`, recorded by
//! scripts/check-new-tools.mjs) goes through the real commands: Tauri's own
//! argument deserialisation, the request building and the engine worker.
//!
//! Without an engine only the deserialisation is checked. With
//! `FILEWIRL_TEST_ENGINE_DIR`, a folder holding `filewirl-engine` and
//! `filewirl-media`, each request also runs and its output is read back.
use super::*;
use base64::engine::general_purpose::STANDARD;
use filewirl_core::{Cancellation, files::FileToolRequest};
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, Stream, dictionary};
use serde_json::{Value, json};
use std::{io::Cursor, path::Path};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context};

const CALLS: &str = include_str!("../../fixtures/ui-calls.json");

struct Studio {
    app: tauri::App<MockRuntime>,
    window: tauri::WebviewWindow<MockRuntime>,
}

impl Studio {
    /// `data` stands in for the app's data folder, where signatures are kept.
    fn new(data: &Path) -> Self {
        let mut context = mock_context(tauri::test::noop_assets());
        context.config_mut().identifier = data.to_string_lossy().into_owned();
        let app = mock_builder()
            .manage(Workspace::default())
            .invoke_handler(tauri::generate_handler![
                pdf::save_pdf,
                pdf::edit::save_pdf_edit,
                pdf::edit::signature_save,
                pdf::edit::signature_delete,
                files::run_file_tool,
            ])
            .build(context)
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "studio", Default::default())
            .build()
            .unwrap();
        Self { app, window }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, String> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        get_ipc_response(
            &self.window,
            tauri::webview::InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: url.parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize().unwrap())
        .map_err(|e| e.as_str().map_or_else(|| e.to_string(), str::to_owned))
    }

    fn state(&self) -> State<'_, Workspace> {
        self.app.state::<Workspace>()
    }

    fn output(&self, id: &Value) -> PathBuf {
        self.state().inner.lock().unwrap().outputs[id.as_str().unwrap()].clone()
    }
}

fn calls() -> Vec<Value> {
    serde_json::from_str(CALLS).unwrap()
}

/// Replaces the fixture's picture markers and ids with real ones.
fn fill(value: &mut Value, picture: &str, ids: &[(&str, String)]) {
    match value {
        Value::String(text) => {
            if text == "<png>" {
                *text = picture.into();
            } else if let Some((_, real)) = ids.iter().find(|(name, _)| name == text) {
                *text = real.clone();
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| fill(v, picture, ids)),
        Value::Object(map) => map.values_mut().for_each(|v| fill(v, picture, ids)),
        _ => {}
    }
}

/// A red block with white paper round it, as a scanned mark looks.
fn mark() -> Vec<u8> {
    let image = image::RgbaImage::from_fn(120, 60, |x, y| {
        if (10..110).contains(&x) && (10..50).contains(&y) {
            image::Rgba([204, 0, 0, 255])
        } else {
            image::Rgba([255; 4])
        }
    });
    let mut out = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

#[test]
fn every_screen_payload_is_understood_by_its_command() {
    let data = tempfile::tempdir().unwrap();
    let studio = Studio::new(data.path());
    let picture = STANDARD.encode(mark());
    let calls = calls();
    assert!(calls.len() > 60, "the recording is incomplete");
    for call in &calls {
        let (name, command) = (&call["name"], call["command"].as_str().unwrap());
        let mut args = call["args"].clone();
        fill(&mut args, &picture, &[]);
        // Nothing is open, so a payload that was understood ends at the
        // selection; signatures need no file at all.
        match studio.call(command, args) {
            Ok(_) => assert!(command.starts_with("signature_"), "{name}"),
            Err(error) => assert!(error.contains("selection expired"), "{name}: {error}"),
        }
    }
    // The check above can fail: an unknown setting is refused on arrival.
    for call in calls.iter().filter(|c| c["args"].get("request").is_some()) {
        let mut args = call["args"].clone();
        args["request"]["surprise"] = json!(1);
        let error = studio.call(call["command"].as_str().unwrap(), args);
        assert!(error.unwrap_err().contains("surprise"), "{}", call["name"]);
    }
    let error = studio.call(
        "run_file_tool",
        json!({"tool": "media-strip", "ids": [], "options": {"surprise": 1},
               "outputDirectoryId": null, "progress": "__CHANNEL__:1"}),
    );
    assert!(error.unwrap_err().contains("surprise"));
}

/// The engine and media engine go beside this test program, the only place the
/// host looks for them. Tests run side by side in one process, so the first one
/// installs them and the others wait for it.
fn install_engine() -> bool {
    static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INSTALLED.get_or_init(copy_engine)
}

fn copy_engine() -> bool {
    let Some(from) = std::env::var_os("FILEWIRL_TEST_ENGINE_DIR").map(PathBuf::from) else {
        eprintln!("FILEWIRL_TEST_ENGINE_DIR is not set: the recorded requests were not run.");
        return false;
    };
    let beside = std::env::current_exe().unwrap();
    for name in ["filewirl-engine", "filewirl-media"] {
        let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let to = beside.with_file_name(&name);
        let staged = beside.with_file_name(format!("{name}.{}", std::process::id()));
        std::fs::copy(from.join(&name), &staged).unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::rename(staged, to).unwrap();
    }
    true
}

fn face(doc: &mut Document, inked: bool) -> ObjectId {
    let content: &[u8] = if inked { b"0 g 4 4 16 16 re f" } else { b"" };
    doc.add_object(Stream::new(
        dictionary! {"Type" => "XObject", "Subtype" => "Form",
        "BBox" => vec![0.into(), 0.into(), 24.into(), 24.into()]},
        content.to_vec(),
    ))
}

/// Three pages (the third landscape) each saying `SecretN` in the middle, a
/// photograph on the first, a bookmark, and the form the screens were shown.
fn sample(path: &Path) {
    let mut doc = Document::with_version("1.7");
    let root = doc.new_object_id();
    let font = doc.add_object(
        dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
    );
    let mut noise = 7u32;
    let photo = image::RgbImage::from_fn(1400, 1400, |x, y| {
        noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let n = (noise >> 24) as u8 % 24;
        image::Rgb([(x / 7) as u8 + n, (y / 7) as u8 + n, 120 + n])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&photo)
        .unwrap();
    let photo = doc.add_object(Stream::new(
        dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => 1400, "Height" => 1400,
        "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode"},
        jpeg,
    ));
    let mut pages = Vec::new();
    for number in 1..=3 {
        let (width, height) = if number == 3 { (842, 595) } else { (595, 842) };
        let mut content = format!(
            "BT /F1 14 Tf {} {} Td (Secret{number}) Tj ET",
            width * 45 / 100,
            height / 2 - 4
        );
        if number == 1 {
            content.push_str(" q 90 0 0 90 40 640 cm /Photo Do Q");
        }
        let content = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));
        pages.push(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), width.into(), height.into()],
        }));
    }
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Count" => 3,
            "Kids" => pages.iter().map(|&p| p.into()).collect::<Vec<Object>>(),
            "Resources" => dictionary! {"Font" => dictionary! {"F1" => font},
                "XObject" => dictionary! {"Photo" => photo}},
        }),
    );
    let place = |doc: &mut Document, mut field: Dictionary, y: i64| {
        field.set("Type", "Annot");
        field.set("Subtype", "Widget");
        field.set("F", 4);
        field.set(
            "Rect",
            vec![60.into(), y.into(), 240.into(), (y + 20).into()],
        );
        doc.add_object(field)
    };
    let text = |s: &str| Object::string_literal(s);
    let name = place(
        &mut doc,
        dictionary! {"FT" => "Tx", "Ff" => 2, "T" => text("Full name")},
        760,
    );
    let (on, off) = (face(&mut doc, true), face(&mut doc, false));
    let agree = place(
        &mut doc,
        dictionary! {"FT" => "Btn", "T" => text("I agree"),
        "AP" => dictionary! {"N" => dictionary! {"Yes" => on, "Off" => off}}},
        720,
    );
    let plan = doc.new_object_id();
    let buttons: Vec<Object> = ["basic", "pro"]
        .iter()
        .enumerate()
        .map(|(i, state)| {
            let (on, off) = (face(&mut doc, true), face(&mut doc, false));
            let mut states = Dictionary::new();
            states.set(*state, on);
            states.set("Off", off);
            place(
                &mut doc,
                dictionary! {"Parent" => plan, "AS" => "Off", "AP" => dictionary! {"N" => states}},
                680 - 25 * i as i64,
            )
            .into()
        })
        .collect();
    doc.objects.insert(
        plan,
        Object::Dictionary(
            dictionary! {"FT" => "Btn", "Ff" => 1 << 15, "T" => text("Plan"),
            "Kids" => buttons.clone()},
        ),
    );
    let country = place(
        &mut doc,
        dictionary! {"FT" => "Ch", "Ff" => 1 << 17, "T" => text("Country"),
        "Opt" => vec![text("India"), text("Kenya")]},
        200,
    );
    let topics = place(
        &mut doc,
        dictionary! {"FT" => "Ch", "Ff" => 1 << 21, "T" => text("Topics"),
        "Opt" => vec![text("a"), text("b")]},
        160,
    );
    let mut widgets: Vec<Object> = vec![name.into(), agree.into(), country.into(), topics.into()];
    widgets.extend(buttons);
    doc.get_dictionary_mut(pages[1])
        .unwrap()
        .set("Annots", widgets);
    let outlines = doc.new_object_id();
    let (item, last) = (doc.new_object_id(), doc.new_object_id());
    for (id, title, page, side, other) in [
        (item, "Start", pages[0], "Next", last),
        (last, "End", pages[2], "Prev", item),
    ] {
        let mut entry = dictionary! {"Title" => text(title), "Parent" => outlines,
        "Dest" => vec![page.into(), "Fit".into()]};
        entry.set(side, other);
        doc.objects.insert(id, Object::Dictionary(entry));
    }
    doc.objects.insert(
        outlines,
        Object::Dictionary(
            dictionary! {"Type" => "Outlines", "First" => item, "Last" => last,
            "Count" => 2},
        ),
    );
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => root, "Outlines" => outlines,
        "AcroForm" => dictionary! {
            "Fields" => vec![name.into(), agree.into(), plan.into(), country.into(), topics.into()],
            "DR" => dictionary! {"Font" => dictionary! {"Helv" => font}},
        },
    });
    doc.trailer.set("Root", catalog);
    doc.save(path).unwrap();
}

// Reading results back --------------------------------------------------------

fn geometry(path: &Path, password: Option<&str>) -> filewirl_core::PdfEditInfo {
    runner::inspect_pdf_edit(path, password, &ActiveJob::default()).unwrap()
}

fn draw(path: &Path, password: Option<&str>, page: u32) -> image::RgbImage {
    let out = runner::render_pdf(path, password, vec![page], 700, &ActiveJob::default()).unwrap();
    let data = out.pages[0].picture.split_once(',').unwrap().1;
    image::load_from_memory(&STANDARD.decode(data).unwrap())
        .unwrap()
        .to_rgb8()
}

/// The middle of everything that differs between two drawings of one page, as
/// fractions of the page; `None` when they look the same.
fn changed(before: &image::RgbImage, after: &image::RgbImage) -> Option<(f32, f32)> {
    assert_eq!(before.dimensions(), after.dimensions());
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, pixel) in after.enumerate_pixels() {
        let was = before.get_pixel(x, y).0;
        if pixel.0.iter().zip(was).any(|(a, b)| a.abs_diff(b) > 24) {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x), bottom.max(y));
        }
    }
    (left != u32::MAX).then(|| {
        (
            (left + right) as f32 / 2. / after.width() as f32,
            (top + bottom) as f32 / 2. / after.height() as f32,
        )
    })
}

/// Text of each page, through the engine's own extractor.
fn words(path: &Path, password: Option<&str>) -> Vec<String> {
    let folder = tempfile::tempdir().unwrap();
    let pages = geometry(path, password).pages.len();
    (1..=pages)
        .map(|page| {
            let request = FileToolRequest {
                protocol: 1,
                operation: "file_tool".into(),
                tool: "pdf-text".into(),
                inputs: vec![path.to_owned()],
                output_dir: Some(folder.path().to_owned()),
                options: serde_json::from_value(json!({
                    "to": "txt", "pages": page.to_string(), "password": password,
                }))
                .unwrap(),
                roots: Vec::new(),
            };
            match runner::run_file_tool(&request, &ActiveJob::default(), |_, _, _| {}) {
                Ok(done) => std::fs::read_to_string(&done.outputs[0].path).unwrap(),
                // A page with no words at all is reported rather than saved.
                Err(error) => {
                    assert!(error.contains("text"), "{error}");
                    String::new()
                }
            }
        })
        .collect()
}

fn bookmarks(path: &Path) -> Vec<String> {
    let doc = Document::load(path).unwrap();
    fn follow<'a>(doc: &'a Document, node: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
        doc.dereference(node.get(key).ok()?).ok()?.1.as_dict().ok()
    }
    let mut titles = Vec::new();
    let mut stack: Vec<&Dictionary> = follow(&doc, doc.catalog().unwrap(), b"Outlines")
        .and_then(|outlines| follow(&doc, outlines, b"First"))
        .into_iter()
        .collect();
    while let Some(node) = stack.pop() {
        let title = node.get(b"Title").unwrap();
        titles.push(lopdf::decode_text_string(title).unwrap());
        stack.extend(follow(&doc, node, b"Next"));
        stack.extend(follow(&doc, node, b"First"));
    }
    titles
}

/// The permission bits of the encryption dictionary, which is never compressed.
fn permissions(path: &Path) -> i32 {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    let at = text.rfind("/P -").expect("no permissions in the file") + 3;
    let end = text[at + 1..].find(|c: char| !c.is_ascii_digit()).unwrap();
    text[at..at + 1 + end].parse().unwrap()
}

fn annotations(path: &Path, password: Option<&str>, page: u32) -> Vec<String> {
    let doc = match password {
        Some(p) => Document::load_with_options(path, LoadOptions::with_password(p)),
        None => Document::load(path),
    }
    .unwrap();
    let id = doc.get_pages()[&page];
    doc.get_page_annotations(id)
        .unwrap()
        .iter()
        .map(|a| String::from_utf8_lossy(a.get(b"Subtype").unwrap().as_name().unwrap()).into())
        .collect()
}

fn check_edit(name: &str, request: &Value, source: &Path, output: &Path) {
    let action = &request["action"];
    let password = request["protect"]["password"].as_str();
    let after = geometry(output, password);
    assert_eq!(after.pages.len(), 3, "{name}");
    let same = |page| changed(&draw(source, None, page), &draw(output, password, page));
    let targeted = |page: u64| {
        let ranges = action["pages"].as_array().unwrap();
        ranges.is_empty()
            || ranges
                .iter()
                .any(|r| page >= r[0].as_u64().unwrap() && page <= r[1].as_u64().unwrap())
    };
    match action["kind"].as_str().unwrap() {
        "place" => {
            let items = action["items"].as_array().unwrap();
            let pages: Vec<u64> = items.iter().map(|i| i["page"].as_u64().unwrap()).collect();
            for page in 1..=3u32 {
                let wanted = pages.contains(&u64::from(page));
                let shown = same(page).is_some() || !annotations(output, password, page).is_empty();
                assert!(!wanted || shown, "{name}: nothing on page {page}");
                if !wanted && page != 2 {
                    assert!(same(page).is_none(), "{name}: page {page} changed");
                }
            }
            let written = words(output, password).join("\n");
            let notes = annotations(output, password, 1);
            for item in items {
                match item["kind"].as_str().unwrap() {
                    // The engine's own reader passes over slanted words; the
                    // page change above and pdf_edit.rs cover them.
                    "text" if item["angle"].as_f64().is_some_and(|a| a % 90.0 != 0.0) => {}
                    "text" => {
                        let text = item["text"].as_str().unwrap();
                        assert!(written.contains(text), "{name}: {text} not in {written}");
                    }
                    "image" => {}
                    "note" => assert!(notes.iter().any(|a| a == "Text"), "{name}: {notes:?}"),
                    "rectangle" => assert!(notes.iter().any(|a| a == "Square"), "{name}"),
                    "ellipse" => assert!(notes.iter().any(|a| a == "Circle"), "{name}"),
                    kind => assert!(
                        notes.iter().any(
                            |a| a.eq_ignore_ascii_case(&kind.replace("strikeout", "StrikeOut"))
                        ),
                        "{name}: no {kind} in {notes:?}"
                    ),
                }
            }
        }
        "fill_form" => {
            if action["flatten"] == true {
                assert!(after.fields.is_empty(), "{name}");
                let written = words(output, password).join("\n");
                assert!(
                    written.contains("Grace") && written.contains("Kenya"),
                    "{name}: {written}"
                );
            } else {
                for (field, value) in action["values"].as_object().unwrap() {
                    let found = after.fields.iter().find(|f| &f.name == field).unwrap();
                    assert_eq!(
                        &serde_json::to_value(&found.value).unwrap(),
                        value,
                        "{name}: {field}"
                    );
                }
            }
        }
        "redact" => {
            let written = words(output, password);
            let every = action["every_page"] == true;
            for page in 1..=3u64 {
                let marked = action["areas"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["page"] == page);
                let text = &written[page as usize - 1];
                let secret = format!("Secret{page}");
                assert_eq!(
                    text.contains(&secret),
                    !marked && !every,
                    "{name}: page {page} says {text:?}"
                );
                if marked {
                    let drawn = draw(output, password, page as u32);
                    let middle = drawn.get_pixel(drawn.width() / 2, drawn.height() / 2).0;
                    for (got, want) in middle.iter().zip(action["color"].as_array().unwrap()) {
                        assert!(
                            got.abs_diff(want.as_u64().unwrap() as u8) < 40,
                            "{name}: {middle:?}"
                        );
                    }
                }
            }
        }
        "image_watermark" => {
            let position = action["position"].as_str().unwrap();
            for page in 1..=3u32 {
                let found = same(page);
                assert_eq!(
                    found.is_some(),
                    targeted(page.into()),
                    "{name}: page {page}"
                );
                let Some((x, y)) = found else { continue };
                if action["scale"].as_f64().unwrap() > 0.6 {
                    continue;
                }
                let along = |v: f32, low: &str, high: &str| {
                    if position.split('_').any(|p| p == low) {
                        v < 0.4
                    } else if position.split('_').any(|p| p == high) {
                        v > 0.6
                    } else {
                        (0.4..=0.6).contains(&v)
                    }
                };
                assert!(
                    along(x, "left", "right") && along(y, "top", "bottom"),
                    "{name}: drawn at {x} {y}"
                );
            }
        }
        "resize" => {
            let before = geometry(source, None);
            for (page, (now, was)) in after.pages.iter().zip(&before.pages).enumerate() {
                let now = (now.width, now.height);
                let expected = if !targeted(page as u64 + 1) {
                    (was.width, was.height)
                } else {
                    let (a, b) = match action["size"].as_str() {
                        Some("a3") => (841.89, 1190.55),
                        Some("a4") => (595.28, 841.89),
                        Some("a5") => (419.53, 595.28),
                        Some("letter") => (612., 792.),
                        Some("legal") => (612., 1008.),
                        Some("tabloid") => (792., 1224.),
                        _ => (
                            action["size"]["custom"]["width"].as_f64().unwrap() as f32,
                            action["size"]["custom"]["height"].as_f64().unwrap() as f32,
                        ),
                    };
                    let wide = match action["orientation"].as_str().unwrap() {
                        "landscape" => true,
                        "portrait" => false,
                        _ if action["size"].is_object() => false,
                        _ => was.width > was.height,
                    };
                    if wide { (b, a) } else { (a, b) }
                };
                assert!(
                    (now.0 - expected.0).abs() < 1. && (now.1 - expected.1).abs() < 1.,
                    "{name}: page {} is {now:?}, not {expected:?}",
                    page + 1
                );
            }
        }
        other => panic!("{name}: unchecked action {other}"),
    }
}

fn check_save(name: &str, request: &Value, saved: &Value, output: &Path) {
    let options = &request["options"];
    let keeps = options["bookmarks"] == true;
    if request["mode"] == "split" {
        let mut parts: Vec<PathBuf> = std::fs::read_dir(output)
            .unwrap()
            .map(|f| f.unwrap().path())
            .collect();
        parts.sort();
        let counts: Vec<usize> = parts
            .iter()
            .map(|part| geometry(part, None).pages.len())
            .collect();
        match request["split"]["kind"].as_str().unwrap() {
            "bookmarks" => {
                assert_eq!(counts, [2, 1], "{name}");
                for (part, end) in parts.iter().zip(["-01-Start.pdf", "-02-End.pdf"]) {
                    assert!(part.to_str().unwrap().ends_with(end), "{name}: {part:?}");
                }
            }
            // The photograph alone is over the limit; the rest fits together.
            "max_size" => assert_eq!(counts, [1, 2], "{name}"),
            _ => assert_eq!(counts, [1, 1, 1], "{name}"),
        }
        assert_eq!(saved["files"], parts.len(), "{name}");
        let marked = parts.iter().filter(|p| !bookmarks(p).is_empty()).count();
        assert_eq!(marked, if keeps { 2 } else { 0 }, "{name}");
        return;
    }
    let password = options["protect"]["password"].as_str();
    let pages: u64 = request["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["last"].as_u64().unwrap() - r["first"].as_u64().unwrap() + 1)
        .sum();
    let blanks = request["blanks"].as_array().unwrap();
    assert_eq!(
        geometry(output, password).pages.len(),
        pages as usize + blanks.len(),
        "{name}"
    );
    for blank in blanks {
        let at = blank["at"].as_u64().unwrap() as usize;
        assert_eq!(words(output, None)[at].trim(), "", "{name}");
    }
    if let Some(protect) = options["protect"].as_object() {
        assert!(
            runner::inspect_pdf(output, None, &ActiveJob::default()).is_err(),
            "{name}: opens without a password"
        );
        let owner = protect["owner_password"].as_str();
        runner::inspect_pdf(output, owner, &ActiveJob::default())
            .map_err(String::from)
            .unwrap();
        let bits = permissions(output);
        for (key, bit) in [("print", 4), ("edit", 8), ("copy", 16)] {
            assert_eq!(
                protect[key] == true,
                bits & bit != 0,
                "{name}: {key} {bits}"
            );
        }
        return;
    }
    let titles = bookmarks(output);
    assert_eq!(!titles.is_empty(), keeps, "{name}: {titles:?}");
    if options["bookmark_per_file"] == true {
        for file in ["agreement", "appendix"] {
            assert!(titles.iter().any(|t| t.starts_with(file)), "{titles:?}");
        }
    }
    if options["stamp"]["watermark"]["tile"] == true {
        // Repeated marks reach every quarter of every page.
        let folder = tempfile::tempdir().unwrap();
        let plain = folder.path().join("plain.pdf");
        sample(&plain);
        for page in 1..=3 {
            let (before, after) = (draw(&plain, None, page), draw(output, None, page));
            let (w, h) = after.dimensions();
            let mut quarters = [0; 4];
            for (x, y, pixel) in after.enumerate_pixels() {
                if before.get_pixel(x, y) != pixel {
                    quarters[usize::from(x * 2 > w) + 2 * usize::from(y * 2 > h)] += 1;
                }
            }
            assert!(quarters.iter().all(|&n| n > 100), "{name}: {quarters:?}");
        }
    }
    if options["stamp"]["page_numbers"]["digits"] == 6 {
        for (page, text) in words(output, None).iter().enumerate() {
            let number = format!("ACME-{:06}", 120 + page);
            assert!(text.contains(&number), "{name}: {text:?}");
        }
    }
    let stamp = &options["stamp"]["header_footer"];
    if stamp.is_object() {
        let written = words(output, None);
        for (index, text) in written.iter().enumerate() {
            let page = index + 1;
            let stamped = !(stamp["skip_first"] == true && page == 1);
            assert_eq!(
                text.contains(&format!("Page {page} of 3")),
                stamped,
                "{name}: page {page} says {text:?}"
            );
            if stamp["header"]["center"] == "Draft" {
                for part in ["appendix", "Draft", "January 2026", "Left"] {
                    assert_eq!(text.contains(part), stamped, "{name}: {part} in {text:?}");
                }
            }
        }
    }
}

// Media -------------------------------------------------------------------------

fn tone(path: &Path) {
    let rate = 44_100u32;
    let samples: Vec<u8> = (0..rate * 3)
        .flat_map(|i| {
            let wave = (i as f32 * 997. * std::f32::consts::TAU / rate as f32).sin();
            ((wave * 3_000.) as i16).to_le_bytes()
        })
        .collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    std::fs::write(path, file).unwrap();
}

/// An MP3 of the tone carrying a title, artist, album and cover picture.
fn tagged_mp3(path: &Path) {
    let folder = tempfile::tempdir().unwrap();
    let wav = folder.path().join("tone.wav");
    tone(&wav);
    let request = FileToolRequest {
        protocol: 1,
        operation: "file_tool".into(),
        tool: "audio-convert".into(),
        inputs: vec![wav],
        output_dir: Some(folder.path().to_owned()),
        options: serde_json::from_value(json!({"to": "mp3"})).unwrap(),
        roots: Vec::new(),
    };
    let done = runner::run_file_tool(&request, &ActiveJob::default(), |_, _, _| {}).unwrap();
    let mut sound = std::fs::read(&done.outputs[0].path).unwrap();
    // ID3v2 sizes use seven bits a byte.
    let size = |b: &[u8]| {
        b.iter()
            .fold(0usize, |n, &b| (n << 7) | usize::from(b & 0x7f))
    };
    if sound.starts_with(b"ID3") {
        sound.drain(..10 + size(&sound[6..10]));
    }
    let frame = |id: &str, body: &[u8]| {
        let mut out = id.as_bytes().to_vec();
        out.extend((body.len() as u32).to_be_bytes());
        out.extend([0, 0]);
        out.extend(body);
        out
    };
    let mut frames = frame("TIT2", b"\0TitleMarker");
    frames.extend(frame("TPE1", b"\0ArtistMarker"));
    frames.extend(frame("TALB", b"\0AlbumMarker"));
    let mut cover = b"\0image/png\0\x03\0".to_vec();
    cover.extend(mark());
    frames.extend(frame("APIC", &cover));
    let mut file = b"ID3\x03\0\0".to_vec();
    let length = frames.len();
    file.extend((0..4).rev().map(|i| ((length >> (7 * i)) & 0x7f) as u8));
    file.extend(frames);
    file.extend(sound);
    std::fs::write(path, file).unwrap();
}

/// Two seconds of VP9 video with sound, which every media engine reads.
fn webm(path: &Path) {
    let frames = tempfile::tempdir().unwrap();
    for i in 0..20u32 {
        image::RgbImage::from_fn(160, 96, |x, y| {
            image::Rgb([(x + i * 8) as u8, y as u8, 120])
        })
        .save(frames.path().join(format!("frame{i:02}.png")))
        .unwrap();
    }
    let wav = frames.path().join("tone.wav");
    tone(&wav);
    let made = std::process::Command::new(runner::media_engine().unwrap())
        .args(["-v", "error", "-framerate", "10", "-i"])
        .arg(frames.path().join("frame%02d.png"))
        .arg("-i")
        .arg(wav)
        .args(["-t", "2", "-c:v", "libvpx-vp9", "-c:a", "libopus"])
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success());
}

fn seconds(path: &Path) -> (f64, filewirl_core::files::MediaPreview) {
    let found =
        filewirl_core::files::media_preview(path, None, true, &Cancellation::default()).unwrap();
    (found.seconds.expect("no length"), found)
}

fn check_tool(name: &str, args: &Value, done: &Value, output: &Path) {
    let options = &args["options"];
    // A list of barcodes is saved as a folder.
    let bytes = if output.is_dir() {
        Vec::new()
    } else {
        std::fs::read(output).unwrap()
    };
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    match args["tool"].as_str().unwrap() {
        "media-strip" => {
            let words = options["keep_title_artist"] == true;
            assert_eq!(has(b"TitleMarker"), words, "{name}");
            assert_eq!(has(b"ArtistMarker"), words, "{name}");
            assert!(!has(b"AlbumMarker"), "{name}");
            assert_eq!(has(b"IHDR"), options["keep_cover"] == true, "{name}");
            assert!((seconds(output).0 - 3.).abs() < 0.3, "{name}");
        }
        "video-add-audio" => {
            let (length, found) = seconds(output);
            assert!((length - 2.).abs() < 0.3, "{name}: {length}");
            assert!(found.peaks.iter().any(|&p| p > 0), "{name}: silent");
        }
        "pdf-target-size" => {
            let target = options["target_bytes"].as_u64().unwrap();
            assert!(bytes.len() as u64 <= target, "{name}: {}", bytes.len());
            assert_eq!(geometry(output, None).pages.len(), 3, "{name}");
        }
        "audio-convert" | "audio-merge" | "video-audio" => {
            let target = options["loudness"].as_f64().unwrap();
            let notices = done["notices"].to_string();
            let measured = notices
                .split_once("Saved file: ")
                .and_then(|(_, rest)| rest.split_once(" LUFS"))
                .unwrap_or_else(|| panic!("{name}: no measurement in {notices}"));
            let measured: f64 = measured.0.parse().unwrap();
            let peak: f64 = notices
                .rsplit_once("true peak ")
                .and_then(|(_, rest)| rest.split_once(" dBTP"))
                .unwrap()
                .0
                .parse()
                .unwrap();
            // Quieter than asked only when the peaks left no room.
            assert!(
                measured - target < 1.5 && (target - measured < 1.5 || peak > -2.),
                "{name}: {notices}"
            );
            assert!(seconds(output).0 > 1.5, "{name}");
        }
        "pdf-crop" => {
            let page = &geometry(output, None).pages[0];
            let mm = 72. / 25.4;
            assert!((page.width - (595. - 20. * mm)).abs() < 1., "{name}");
            assert!((page.height - (842. - 30. * mm)).abs() < 1., "{name}");
        }
        "video-convert" => {
            let speed = options["speed"].as_f64().unwrap_or(1.);
            let (length, found) = seconds(output);
            if options["crop"].is_array() {
                let clip = Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../crates/core/tests/fixtures/codecs/h264-aac.mp4");
                let size = |facts: &filewirl_core::files::MediaPreview| -> (u32, u32) {
                    facts
                        .details
                        .iter()
                        .find_map(|(_, value)| {
                            let (w, rest) = value.split_once(" × ")?;
                            let end = rest.find(|c: char| !c.is_ascii_digit());
                            Some((
                                w.parse().ok()?,
                                rest[..end.unwrap_or(rest.len())].parse().ok()?,
                            ))
                        })
                        .unwrap()
                };
                let (w, h) = size(&seconds(&clip).1);
                assert_eq!(size(&found), (w - 56, h - 24), "{name}");
            }
            assert!((length - 2. / speed).abs() < 0.25, "{name}: {length}");
            if let Some(target) = options["target_bytes"].as_u64() {
                assert!(bytes.len() as u64 <= target, "{name}: {}", bytes.len());
            }
        }
        "audio-split" | "video-split" => {
            let whole = if args["tool"] == "audio-split" {
                3.
            } else {
                2.
            };
            let expected: Vec<f64> = if let Some(length) = options["segment"].as_f64() {
                vec![length; (whole / length) as usize]
            } else if let Some(parts) = options["parts"].as_u64() {
                vec![whole / parts as f64; parts as usize]
            } else {
                assert_eq!(options["cuts"], json!([0.5, 1.25]), "{name}");
                vec![0.5, 0.75, whole - 1.25]
            };
            let mut parts: Vec<_> = std::fs::read_dir(output)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            parts.sort();
            assert_eq!(parts.len(), expected.len(), "{name}");
            for (part, expected) in parts.iter().zip(expected) {
                let length = seconds(part).0;
                assert!((length - expected).abs() < 0.12, "{name}: {length}");
            }
        }
        "barcode-create" => {
            // A typed code is one picture; a list is a folder of them.
            let codes = if output.is_dir() {
                std::fs::read_dir(output)
                    .unwrap()
                    .map(|f| f.unwrap().path())
                    .collect()
            } else {
                vec![output.to_owned()]
            };
            for code in codes {
                let read = text_of("barcode-read", &[&code], json!({}));
                assert!(
                    read.contains("4006381333931") || read.contains("5901234123457"),
                    "{name}: {read}"
                );
            }
        }
        "barcode-read" => {
            let read = String::from_utf8(bytes).unwrap();
            assert!(read.contains("4006381333931"), "{name}: {read}");
        }
        "pdf-sheets" => {
            // The sample's three pages share one sheet, or two sides of a booklet.
            let booklet = options["booklet"] == true;
            assert_eq!(
                words(output, None).len(),
                if booklet { 2 } else { 1 },
                "{name}"
            );
        }
        // The sample is a barcode with its number printed below.
        "ocr" => {
            let read = if options["to"] == "pdf" {
                words(output, None).concat()
            } else {
                String::from_utf8(bytes).unwrap()
            };
            let digits: String = read.chars().filter(char::is_ascii_digit).collect();
            assert!(digits.contains("4006381333931"), "{name}: {read}");
        }
        "subtitle-convert" => {
            let written = String::from_utf8(bytes).unwrap();
            assert!(written.starts_with("WEBVTT"), "{name}: {written}");
            assert!(written.contains("00:00:01.750 -->"), "{name}: {written}");
        }
        "subtitle-extract" => {
            let written = String::from_utf8(bytes).unwrap();
            assert!(written.contains("Second line"), "{name}: {written}");
        }
        "subtitle-add" => {
            let written = text_of("subtitle-extract", &[output], json!({}));
            assert!(written.contains("Second line"), "{name}: {written}");
        }
        "pdf-repair" => assert_eq!(geometry(output, None).pages.len(), 3, "{name}"),
        other => panic!("{name}: unchecked tool {other}"),
    }
}

const SUBTITLES: &str = "1\n00:00:00,250 --> 00:00:00,900\nFirst line\n\n\
                         2\n00:00:01,000 --> 00:00:01,800\nSecond line\n";

/// Runs one tool straight through the engine and returns its first output.
fn made(tool: &str, inputs: &[&Path], options: Value, folder: &Path) -> PathBuf {
    let request = FileToolRequest {
        protocol: 1,
        operation: "file_tool".into(),
        tool: tool.into(),
        inputs: inputs.iter().map(|p| p.to_path_buf()).collect(),
        output_dir: Some(folder.to_owned()),
        options: serde_json::from_value(options).unwrap(),
        roots: Vec::new(),
    };
    let done = runner::run_file_tool(&request, &ActiveJob::default(), |_, _, _| {}).unwrap();
    done.outputs[0].path.clone()
}

fn text_of(tool: &str, inputs: &[&Path], options: Value) -> String {
    let folder = tempfile::tempdir().unwrap();
    std::fs::read_to_string(made(tool, inputs, options, folder.path())).unwrap()
}

#[test]
fn every_pdf_screen_request_runs_and_writes_what_was_asked() {
    run_requests(|call| call["command"] != "run_file_tool");
}

// File tools are independent of one another, so they run in two halves.
#[test]
fn every_media_screen_request_runs_and_writes_what_was_asked() {
    run_requests(|call| call["command"] == "run_file_tool" && is_media(call));
}

#[test]
fn every_other_file_screen_request_runs_and_writes_what_was_asked() {
    run_requests(|call| call["command"] == "run_file_tool" && !is_media(call));
}

fn is_media(call: &Value) -> bool {
    let tool = call["args"]["tool"].as_str().unwrap();
    tool.starts_with("video-") || tool.starts_with("audio-")
}

fn run_requests(wanted: impl Fn(&Value) -> bool) {
    if !install_engine() {
        return;
    }
    let calls: Vec<Value> = calls().into_iter().filter(wanted).collect();
    assert!(!calls.is_empty());
    let data = tempfile::tempdir().unwrap();
    let inputs = tempfile::tempdir().unwrap();
    let chosen = tempfile::tempdir().unwrap();
    let studio = Studio::new(data.path());
    let first = inputs.path().join("agreement.pdf");
    let second = inputs.path().join("appendix.pdf");
    sample(&first);
    sample(&second);
    let pdfs = tauri::async_runtime::block_on(pdf::add_pdfs(
        &studio.state(),
        vec![first, second.clone()],
        false,
    ))
    .unwrap();
    let pdfs = serde_json::to_value(pdfs).unwrap();
    let id = |v: &Value| v.as_str().unwrap().to_owned();
    let mut ids = vec![
        ("p1", id(&pdfs["documents"][0]["id"])),
        ("p2", id(&pdfs["documents"][1]["id"])),
    ];
    studio.state().inner.lock().unwrap().destination = Some(Destination {
        id: "d1".into(),
        name: "Out".into(),
        directory: chosen.path().canonicalize().unwrap(),
    });

    let media = inputs.path().join("media");
    std::fs::create_dir(&media).unwrap();
    let clip = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../crates/core/tests/fixtures/codecs/h264-aac.mp4");
    let source = |format: &str, index: usize| {
        let path = media.join(format!("clip-{index}.{format}"));
        if !path.exists() {
            match format {
                "mp4" => drop(std::fs::copy(&clip, &path).unwrap()),
                "wav" => tone(&path),
                "mp3" => tagged_mp3(&path),
                "pdf" => sample(&path),
                "webm" => webm(&path),
                "txt" => std::fs::write(&path, "400638133393\n590123412345\n").unwrap(),
                "srt" => std::fs::write(&path, SUBTITLES).unwrap(),
                "png" => {
                    let folder = tempfile::tempdir().unwrap();
                    let code = made(
                        "barcode-create",
                        &[],
                        json!({"symbology": "ean13", "text": "400638133393"}),
                        folder.path(),
                    );
                    std::fs::copy(code, &path).unwrap();
                }
                // A video that already carries a subtitle track.
                "mkv" => {
                    let folder = tempfile::tempdir().unwrap();
                    let (video, words) = (
                        folder.path().join("plain.webm"),
                        folder.path().join("words.srt"),
                    );
                    webm(&video);
                    std::fs::write(&words, SUBTITLES).unwrap();
                    let out = made(
                        "subtitle-add",
                        &[&video, &words],
                        json!({"to": "mkv"}),
                        folder.path(),
                    );
                    std::fs::copy(out, &path).unwrap();
                }
                other => panic!("no sample for {other}"),
            }
        }
        path
    };

    let picture = STANDARD.encode(mark());
    let mut kept = String::new();
    let mut ran = 0;
    for call in &calls {
        let name = call["name"].as_str().unwrap().to_owned();
        let command = call["command"].as_str().unwrap();
        let mut args = call["args"].clone();
        ids.retain(|(n, _)| n.starts_with('p'));
        if let Some(formats) = call["files"].as_array() {
            let paths = formats
                .iter()
                .enumerate()
                .map(|(i, f)| source(f.as_str().unwrap(), i))
                .collect();
            let choice =
                tauri::async_runtime::block_on(files::add_files(&studio.state(), paths, false))
                    .unwrap();
            let choice = serde_json::to_value(choice).unwrap();
            assert_eq!(choice["rejected"], json!([]), "{name}");
            // The screen puts the video first; the recording's ids follow.
            for (i, slot) in ["f0", "f1"].iter().take(formats.len()).enumerate() {
                ids.push((*slot, id(&choice["files"][i]["id"])));
            }
        }
        if command == "signature_delete" {
            args["id"] = json!(kept);
        }
        fill(&mut args, &picture, &ids);
        // Where the system converter writes a format, the screen hides Quality;
        // the recorded request must then be refused and say why, not run
        // without the quality it asks for.
        let to = args["options"]["to"].as_str().unwrap_or_default();
        if args["tool"] == "video-convert"
            && filewirl_core::files::system_video_outputs_with(runner::media_engine().as_deref())
                .contains(&to)
        {
            let error = studio.call(command, args).expect_err(&name);
            assert!(
                error.contains("has no quality, bitrate or target size setting"),
                "{name}: {error}"
            );
            ran += 1;
            continue;
        }
        // A computer without a recogniser says what to install.
        if args["tool"] == "ocr" && filewirl_core::ocr_languages().is_empty() {
            let error = studio.call(command, args).expect_err(&name);
            assert!(error.contains("nstall"), "{name}: {error}");
            ran += 1;
            continue;
        }
        let done = studio
            .call(command, args.clone())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        match command {
            "signature_save" => {
                let list = done.as_array().unwrap();
                kept = id(&list.last().unwrap()["id"]);
                assert!(data.path().join("signatures.json").is_file(), "{name}");
            }
            "signature_delete" => {
                assert!(done.as_array().unwrap().iter().all(|s| s["id"] != kept));
            }
            "save_pdf_edit" => {
                let output = studio.output(&done["saved"]["id"]);
                let request = &args["request"];
                check_edit(&name, request, &second, &output);
                if request["output_directory_id"] == "d1" {
                    assert_eq!(
                        output.parent().unwrap(),
                        chosen.path().canonicalize().unwrap()
                    );
                    assert_eq!(output.file_name().unwrap(), "signed copy.pdf");
                }
            }
            "save_pdf" => {
                let output = studio.output(&done["id"]);
                check_save(&name, &args["request"], &done, &output);
            }
            "run_file_tool" => {
                let output = studio.output(&done["outputs"][0]["id"]);
                check_tool(&name, &args, &done, &output);
            }
            other => panic!("unchecked command {other}"),
        }
        ran += 1;
    }
    assert_eq!(ran, calls.len());
}
