//! Placement, annotations, forms, redaction and resizing, checked by parsing
//! and rendering the saved files.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use filewirl_core::*;
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, Stream, dictionary};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};

struct Sample {
    doc: Document,
    pages: Vec<ObjectId>,
    catalog: ObjectId,
}

fn sample(contents: &[&str], rotate: i64, crop: Option<[i64; 4]>) -> Sample {
    let mut doc = Document::with_version("1.7");
    let root = doc.new_object_id();
    let font = doc.add_object(
        dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
    );
    let mut pages = Vec::new();
    for content in contents {
        let content = doc.add_object(Stream::new(Dictionary::new(), content.as_bytes().to_vec()));
        let mut page = dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content, "Rotate" => rotate,
        };
        if let Some(c) = crop {
            page.set("CropBox", c.map(Object::Integer).to_vec());
        }
        pages.push(doc.add_object(page));
    }
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Count" => pages.len() as i64,
            "Kids" => pages.iter().map(|&p| p.into()).collect::<Vec<Object>>(),
            "MediaBox" => vec![0.into(), 0.into(), 400.into(), 300.into()],
            "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}},
        }),
    );
    let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => root});
    doc.trailer.set("Root", catalog);
    Sample {
        doc,
        pages,
        catalog,
    }
}

impl Sample {
    fn save(mut self, dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        self.doc.save(&path).unwrap();
        path
    }
}

fn run(input: &Path, action: PdfEditAction) -> Result<PdfEditCompleted, Error> {
    edit_pdf(
        &PdfEditRequest::new(input.to_path_buf(), action),
        &Cancellation::default(),
        &|_| {},
    )
}

/// One page drawn with its longest side `edge` pixels.
fn draw(path: &Path, page: u32, edge: u32) -> image::RgbImage {
    let mut request = PdfToolRequest::new(PdfToolOperation::PdfRender, vec![path.to_path_buf()]);
    request.render = Some(PdfRenderPages {
        pages: vec![page],
        max_edge: edge,
    });
    let out = render_pdf(&request, &Cancellation::default()).unwrap();
    let data = out.pages[0].picture.split_once(',').unwrap().1;
    image::load_from_memory(&STANDARD.decode(data).unwrap())
        .unwrap()
        .to_rgb8()
}

fn at(image: &image::RgbImage, x: f32, y: f32) -> [u8; 3] {
    image
        .get_pixel(
            (x * image.width() as f32) as u32,
            (y * image.height() as f32) as u32,
        )
        .0
}
fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 40)
}
/// Whether any pixel in the normalised area differs clearly from white.
fn inked(image: &image::RgbImage, r: PdfRect) -> bool {
    let (w, h) = (image.width() as f32, image.height() as f32);
    ((r.y * h) as u32..((r.y + r.height) * h) as u32).any(|y| {
        ((r.x * w) as u32..((r.x + r.width) * w) as u32)
            .any(|x| !close(image.get_pixel(x, y).0, [255; 3]))
    })
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> PdfRect {
    PdfRect {
        x,
        y,
        width,
        height,
    }
}

fn png(pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(40, 40, |x, y| image::Rgba(pixel(x, y)));
    let mut out = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn data(bytes: Vec<u8>) -> PdfImageSource {
    PdfImageSource::Data(STANDARD.encode(bytes))
}

fn picture(rect: PdfRect, source: PdfImageSource) -> PdfItem {
    PdfItem::Image {
        page: 1,
        rect,
        source,
        opacity: 1.0,
        stretch: true,
        remove_white: false,
        ink: None,
        angle: 0.0,
    }
}

#[test]
fn pictures_land_where_marked_on_rotated_cropped_pages() {
    let dir = tempfile::tempdir().unwrap();
    // Left half transparent, right half blue.
    let half = png(|x, _| if x < 20 { [0; 4] } else { [0, 0, 255, 255] });
    for rotate in [0, 90, 180, 270] {
        let input = sample(&[""], rotate, Some([50, 40, 350, 260]))
            .save(dir.path(), &format!("Ünï {rotate}.pdf"));
        let before = std::fs::read(&input).unwrap();
        let done = run(
            &input,
            PdfEditAction::Place {
                items: vec![picture(rect(0.1, 0.2, 0.4, 0.2), data(half.clone()))],
            },
        )
        .unwrap();
        assert_eq!(std::fs::read(&input).unwrap(), before);
        assert!(done.warnings.is_empty());
        let shown = draw(&done.output, 1, 400);
        assert!(close(at(&shown, 0.4, 0.3), [0, 0, 255]), "{rotate}");
        assert!(close(at(&shown, 0.2, 0.3), [255; 3]), "{rotate}");
        assert!(close(at(&shown, 0.4, 0.5), [255; 3]), "{rotate}");
    }
}

#[test]
fn a_picture_longer_than_a_page_needs_is_made_to_fit() {
    let dir = tempfile::tempdir().unwrap();
    let mut wide = Vec::new();
    image::RgbImage::from_pixel(12_000, 300, image::Rgb([200, 30, 30]))
        .write_to(&mut Cursor::new(&mut wide), image::ImageFormat::Bmp)
        .unwrap();
    let input = sample(&[""], 0, None).save(dir.path(), "wide.pdf");
    let done = run(
        &input,
        PdfEditAction::Place {
            items: vec![picture(rect(0.1, 0.2, 0.8, 0.2), data(wide))],
        },
    )
    .unwrap();
    let shown = draw(&done.output, 1, 400);
    assert!(close(at(&shown, 0.5, 0.3), [200, 30, 30]));
    let doc = lopdf::Document::load(&done.output).unwrap();
    let widths: Vec<i64> = doc
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok()?.dict.get(b"Width").ok()?.as_i64().ok())
        .collect();
    assert_eq!(widths, [8192]);
}

#[test]
fn white_paper_is_removed_and_ink_recoloured() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(&["0 1 0 rg 0 0 400 300 re f"], 0, None).save(dir.path(), "a.pdf");
    // A black stroke down the middle of white paper.
    let scan = png(|x, _| {
        if (15..25).contains(&x) {
            [20, 20, 20, 255]
        } else {
            [250, 250, 250, 255]
        }
    });
    let mut item = picture(rect(0.0, 0.0, 1.0, 1.0), data(scan));
    if let PdfItem::Image {
        remove_white, ink, ..
    } = &mut item
    {
        *remove_white = true;
        *ink = Some([0, 0, 200]);
    }
    let done = run(&input, PdfEditAction::Place { items: vec![item] }).unwrap();
    let shown = draw(&done.output, 1, 400);
    assert!(close(at(&shown, 0.1, 0.5), [0, 255, 0]));
    assert!(close(at(&shown, 0.5, 0.5), [0, 0, 200]));
}

#[test]
fn typed_text_and_annotations_show_and_are_standard() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(&["", ""], 90, None).save(dir.path(), "a.pdf");
    let marks = vec![
        PdfItem::Text {
            page: 1,
            rect: rect(0.1, 0.05, 0.6, 0.08),
            text: "Zoë Ångström 2026-12-16".into(),
            size: None,
            color: [0, 0, 160],
            opacity: 1.0,
            align: PdfTextAlign::Center,
            italic: true,
            bold: false,
            angle: 0.0,
        },
        PdfItem::Highlight {
            page: 2,
            rects: vec![rect(0.1, 0.1, 0.5, 0.05)],
            color: [255, 226, 0],
            contents: "check".into(),
        },
        PdfItem::Underline {
            page: 2,
            rects: vec![rect(0.1, 0.2, 0.5, 0.05)],
            color: [200, 0, 0],
            contents: String::new(),
        },
        PdfItem::Strikeout {
            page: 2,
            rects: vec![rect(0.1, 0.3, 0.5, 0.05)],
            color: [200, 0, 0],
            contents: String::new(),
        },
        PdfItem::Rectangle {
            page: 2,
            rect: rect(0.1, 0.5, 0.5, 0.2),
            color: [200, 0, 0],
            width: 4.0,
            contents: String::new(),
        },
        PdfItem::Note {
            page: 2,
            x: 0.8,
            y: 0.8,
            contents: "Zoë's note".into(),
            color: [255, 226, 0],
        },
    ];
    let done = run(&input, PdfEditAction::Place { items: marks }).unwrap();
    let first = draw(&done.output, 1, 400);
    assert!(inked(&first, rect(0.1, 0.05, 0.6, 0.08)));
    assert!(!inked(&first, rect(0.0, 0.2, 1.0, 0.8)));
    let second = draw(&done.output, 2, 400);
    assert!(close(at(&second, 0.3, 0.125), [255, 226, 0]));
    assert!(inked(&second, rect(0.2, 0.2, 0.3, 0.05)));
    assert!(inked(&second, rect(0.2, 0.3, 0.3, 0.05)));
    assert!(close(at(&second, 0.3, 0.505), [200, 0, 0]));
    assert!(close(at(&second, 0.3, 0.6), [255; 3]));
    assert!(inked(&second, rect(0.79, 0.79, 0.12, 0.08)));
    let doc = Document::load(&done.output).unwrap();
    let page = doc.get_pages()[&2];
    let kinds: Vec<Vec<u8>> = doc
        .get_dictionary(page)
        .unwrap()
        .get(b"Annots")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let a = doc.get_dictionary(a.as_reference().unwrap()).unwrap();
            a.get(b"Subtype").unwrap().as_name().unwrap().to_vec()
        })
        .collect();
    assert_eq!(
        kinds,
        ["Highlight", "Underline", "StrikeOut", "Square", "Text"].map(|k| k.as_bytes().to_vec())
    );
}

#[test]
fn image_watermark_covers_chosen_pages() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(&["", ""], 0, None).save(dir.path(), "a.pdf");
    let mark = dir.path().join("mark.png");
    std::fs::write(&mark, png(|_, _| [255, 0, 0, 255])).unwrap();
    let done = run(
        &input,
        PdfEditAction::ImageWatermark(PdfImageWatermark {
            source: PdfImageSource::Path(mark),
            scale: 0.5,
            opacity: 0.5,
            position: PdfStampPosition::Center,
            remove_white: false,
            pages: vec![[2, 2]],
        }),
    )
    .unwrap();
    assert!(close(at(&draw(&done.output, 1, 400), 0.5, 0.5), [255; 3]));
    assert!(close(
        at(&draw(&done.output, 2, 400), 0.5, 0.5),
        [255, 128, 128]
    ));
}

#[test]
fn a_digitally_signed_input_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = sample(&[""], 0, None);
    s.doc.add_object(dictionary! {
        "Type" => "Sig",
        "ByteRange" => vec![0.into(), 1.into(), 2.into(), 3.into()],
        "Contents" => Object::string_literal("x"),
    });
    let sig = s.doc.max_id;
    s.doc
        .get_dictionary_mut(s.catalog)
        .unwrap()
        .set("Perms", dictionary! {"DocMDP" => (sig, 0)});
    let input = s.save(dir.path(), "signed.pdf");
    let info = inspect_pdf_edit(
        &PdfEditInspectRequest {
            protocol: 1,
            operation: PdfEditOperation::PdfEditInspect,
            input: input.clone(),
            password: None,
        },
        &Cancellation::default(),
    )
    .unwrap();
    assert!(info.digitally_signed);
    let done = run(
        &input,
        PdfEditAction::Place {
            items: vec![picture(
                rect(0., 0., 0.1, 0.1),
                data(png(|_, _| [0, 0, 0, 255])),
            )],
        },
    )
    .unwrap();
    assert!(done.warnings[0].contains("digital signature"));
}

/// One page with a text, checkbox, radio and combo field.
fn form() -> Sample {
    let mut s = sample(&[""], 0, None);
    let page = s.pages[0];
    let widget = |doc: &mut Document, mut dict: Dictionary, y: i64| {
        dict.set("Type", "Annot");
        dict.set("Subtype", "Widget");
        dict.set("P", page);
        dict.set("F", 4);
        if !dict.has(b"Rect") {
            dict.set(
                "Rect",
                vec![20.into(), y.into(), 220.into(), (y + 24).into()],
            );
        }
        doc.add_object(dict)
    };
    let text = widget(
        &mut s.doc,
        dictionary! {"FT" => "Tx", "T" => Object::string_literal("name"), "DA" => Object::string_literal("/Helv 0 Tf 0 g")},
        250,
    );
    let check = widget(
        &mut s.doc,
        dictionary! {"FT" => "Btn", "T" => Object::string_literal("agree"), "Rect" => vec![20.into(), 200.into(), 44.into(), 224.into()]},
        200,
    );
    let radio = s.doc.new_object_id();
    let buttons: Vec<Object> = ["red", "blue"]
        .iter()
        .enumerate()
        .map(|(i, state)| {
            let face = s.doc.add_object(Stream::new(
                dictionary! {"Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 24.into(), 24.into()]},
                b"0 g 4 4 16 16 re f".to_vec(),
            ));
            let off = s.doc.add_object(Stream::new(
                dictionary! {"Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 24.into(), 24.into()]},
                Vec::new(),
            ));
            let x = 20 + 40 * i as i64;
            let mut states = Dictionary::new();
            states.set(*state, face);
            states.set("Off", off);
            widget(
                &mut s.doc,
                dictionary! {
                    "Parent" => radio, "AS" => "Off", "AP" => dictionary! {"N" => states},
                    "Rect" => vec![x.into(), 150.into(), (x + 24).into(), 174.into()],
                },
                150,
            )
            .into()
        })
        .collect();
    s.doc.objects.insert(
        radio,
        Object::Dictionary(dictionary! {
            "FT" => "Btn", "Ff" => 1 << 15, "T" => Object::string_literal("colour"),
            "Kids" => buttons.clone(),
        }),
    );
    let combo = widget(
        &mut s.doc,
        dictionary! {
            "FT" => "Ch", "Ff" => 1 << 17, "T" => Object::string_literal("city"),
            "Opt" => vec![lopdf::text_string("Zürich"), Object::string_literal("Oslo")],
        },
        100,
    );
    let mut annots: Vec<Object> = vec![text.into(), check.into()];
    annots.extend(buttons);
    annots.push(combo.into());
    s.doc
        .get_dictionary_mut(page)
        .unwrap()
        .set("Annots", annots);
    let fields: Vec<Object> = vec![text.into(), check.into(), radio.into(), combo.into()];
    s.doc
        .get_dictionary_mut(s.catalog)
        .unwrap()
        .set("AcroForm", dictionary! {"Fields" => fields});
    s
}

fn values() -> std::collections::BTreeMap<String, PdfFieldValue> {
    [
        ("name", PdfFieldValue::Text("Zoë Ångström".into())),
        ("agree", PdfFieldValue::Checked(true)),
        ("colour", PdfFieldValue::Text("blue".into())),
        ("city", PdfFieldValue::Text("Zürich".into())),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

fn inspect(input: &Path) -> PdfEditInfo {
    inspect_pdf_edit(
        &PdfEditInspectRequest {
            protocol: 1,
            operation: PdfEditOperation::PdfEditInspect,
            input: input.to_path_buf(),
            password: None,
        },
        &Cancellation::default(),
    )
    .unwrap()
}

#[test]
fn forms_list_fill_and_flatten() {
    let dir = tempfile::tempdir().unwrap();
    let input = form().save(dir.path(), "form ✓.pdf");
    let info = inspect(&input);
    assert_eq!(
        info.fields
            .iter()
            .map(|f| (f.name.as_str(), f.kind))
            .collect::<Vec<_>>(),
        [
            ("name", PdfFieldKind::Text),
            ("agree", PdfFieldKind::Checkbox),
            ("colour", PdfFieldKind::Radio),
            ("city", PdfFieldKind::Combo)
        ]
    );
    assert_eq!(info.fields[2].options, ["red", "blue"]);
    assert_eq!(info.fields[3].options, ["Zürich", "Oslo"]);
    let widget = &info.fields[1].widgets[0];
    assert!((widget.rect.x - 0.05).abs() < 0.01 && (widget.rect.y - 0.253).abs() < 0.01);

    let filled = run(
        &input,
        PdfEditAction::FillForm {
            values: values(),
            flatten: false,
        },
    )
    .unwrap();
    let after = inspect(&filled.output);
    for (name, value) in values() {
        let field = after.fields.iter().find(|f| f.name == name).unwrap();
        assert_eq!(field.value, Some(value), "{name}");
    }
    let shown = draw(&filled.output, 1, 400);
    for field in &after.fields {
        let widget = field.widgets.last().unwrap();
        assert!(inked(&shown, widget.rect), "{}", field.name);
    }
    assert!(!inked(&shown, after.fields[2].widgets[0].rect));

    let flat = run(
        &input,
        PdfEditAction::FillForm {
            values: values(),
            flatten: true,
        },
    )
    .unwrap();
    assert!(inspect(&flat.output).fields.is_empty());
    let doc = Document::load(&flat.output).unwrap();
    assert!(!doc.catalog().unwrap().has(b"AcroForm"));
    let flat = draw(&flat.output, 1, 400);
    for field in &after.fields {
        assert!(
            inked(&flat, field.widgets.last().unwrap().rect),
            "{}",
            field.name
        );
    }

    for (name, value) in [
        ("missing", PdfFieldValue::Text("x".into())),
        ("city", PdfFieldValue::Text("Paris".into())),
        ("colour", PdfFieldValue::Text("green".into())),
        ("name", PdfFieldValue::Text("two\nlines".into())),
    ] {
        let values = [(name.to_owned(), value)].into_iter().collect();
        assert!(
            run(
                &input,
                PdfEditAction::FillForm {
                    values,
                    flatten: false
                }
            )
            .is_err(),
            "{name}"
        );
    }
}

#[test]
fn xfa_only_forms_are_refused_clearly() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = sample(&[""], 0, None);
    s.doc.get_dictionary_mut(s.catalog).unwrap().set(
        "AcroForm",
        dictionary! {"Fields" => Vec::<Object>::new(), "XFA" => Object::string_literal("<x/>")},
    );
    let input = s.save(dir.path(), "xfa.pdf");
    assert_eq!(inspect(&input).xfa, PdfXfa::Only);
    let error = run(
        &input,
        PdfEditAction::FillForm {
            values: Default::default(),
            flatten: true,
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("XFA"));
}

/// Every byte of a file, plus every stream decompressed and every string.
fn everything(path: &Path) -> Vec<u8> {
    let mut out = std::fs::read(path).unwrap();
    let doc = Document::load(path).unwrap();
    for object in doc.objects.values() {
        out.extend(format!("{object:?}").bytes());
        if let Ok(stream) = object.as_stream() {
            out.extend(
                stream
                    .get_plain_content()
                    .unwrap_or_else(|_| stream.content.clone()),
            );
        }
    }
    out
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    let wide: Vec<u8> = needle.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let hex: String = needle.bytes().map(|b| format!("{b:02X}")).collect();
    [needle.as_bytes(), &wide, hex.as_bytes()]
        .iter()
        .any(|n| haystack.windows(n.len()).any(|w| w == *n))
}

#[test]
fn redaction_leaves_no_trace_of_what_was_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = sample(
        &[
            "BT /F1 24 Tf 40 250 Td (TOPSECRET123) Tj ET BT /F1 24 Tf 40 50 Td (visible words) Tj ET",
            "BT /F1 24 Tf 40 150 Td (public page) Tj ET",
        ],
        0,
        None,
    );
    let page = s.pages[0];
    let note = s.doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Text", "P" => page,
        "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
        "Contents" => Object::string_literal("SECRETNOTE"),
    });
    s.doc
        .get_dictionary_mut(page)
        .unwrap()
        .set("Annots", vec![note.into()]);
    // Resources shared by every page that only an earlier revision ever drew.
    let unused = s.doc.add_object(Stream::new(
        dictionary! {"Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()]},
        b"BT (SECRETSHARED) Tj ET".to_vec(),
    ));
    let pages_root = s
        .doc
        .catalog()
        .unwrap()
        .get(b"Pages")
        .unwrap()
        .as_reference()
        .unwrap();
    s.doc
        .get_dictionary_mut(pages_root)
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("XObject", dictionary! {"Old" => unused});
    let info = s
        .doc
        .add_object(dictionary! {"Title" => Object::string_literal("SECRETTITLE")});
    s.doc.trailer.set("Info", info);
    let xmp = s.doc.add_object(Stream::new(
        dictionary! {"Type" => "Metadata", "Subtype" => "XML"},
        b"<x>SECRETXMP</x>".to_vec(),
    ));
    let outlines = s.doc.new_object_id();
    let item = s.doc.add_object(dictionary! {
        "Title" => Object::string_literal("SECRETBOOKMARK"), "Parent" => outlines,
        "Dest" => vec![page.into(), "Fit".into()],
    });
    s.doc.objects.insert(
        outlines,
        Object::Dictionary(
            dictionary! {"Type" => "Outlines", "First" => item, "Last" => item, "Count" => 1},
        ),
    );
    let catalog = s.doc.get_dictionary_mut(s.catalog).unwrap();
    catalog.set("Metadata", xmp);
    catalog.set("Outlines", outlines);
    let input = s.save(dir.path(), "seçret.pdf");
    // An incremental update: the old page text stays in the file's bytes.
    let original = std::fs::read(&input).unwrap();
    assert!(contains(&original, "TOPSECRET123"));
    let mut appended = original.clone();
    appended.extend_from_slice(b"\n999 0 obj\n(SECRETLEFTOVER)\nendobj\n");
    let start = original
        .windows(9)
        .rposition(|w| w == b"startxref")
        .unwrap();
    appended.extend_from_slice(&original[start..]);
    std::fs::write(&input, &appended).unwrap();

    let done = run(
        &input,
        PdfEditAction::Redact {
            areas: vec![PdfRedactArea {
                page: 1,
                rect: rect(0.0, 0.0, 1.0, 0.25),
            }],
            dpi: 100,
            color: [0, 0, 0],
            every_page: false,
        },
    )
    .unwrap();
    let all = everything(&done.output);
    for secret in [
        "TOPSECRET123",
        "SECRETNOTE",
        "SECRETSHARED",
        "SECRETTITLE",
        "SECRETXMP",
        "SECRETBOOKMARK",
        "SECRETLEFTOVER",
        "visible words",
    ] {
        assert!(!contains(&all, secret), "{secret}");
    }
    let doc = Document::load(&done.output).unwrap();
    assert!(doc.extract_text(&[1]).unwrap_or_default().trim().is_empty());
    assert!(doc.extract_text(&[2]).unwrap().contains("public page"));
    let shown = draw(&done.output, 1, 400);
    assert!(close(at(&shown, 0.5, 0.1), [0, 0, 0]));
    assert!(inked(&shown, rect(0.0, 0.7, 0.6, 0.2)));
    assert!(inked(&draw(&done.output, 2, 400), rect(0.0, 0.3, 0.8, 0.3)));
    assert_eq!(std::fs::read(&input).unwrap(), appended);
    assert_eq!(done.pages, 2);
}

#[test]
fn redaction_drops_files_and_data_carried_by_kept_drawings() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = sample(
        &[
            "BT /F1 24 Tf 40 250 Td (hide me) Tj ET",
            "BT /F1 24 Tf 40 150 Td (public page) Tj ET /Proxy Do",
        ],
        0,
        None,
    );
    let body = s.doc.add_object(Stream::new(
        dictionary! {"Type" => "EmbeddedFile"},
        b"SECRETATTACHMENT".to_vec(),
    ));
    let spec = s.doc.add_object(dictionary! {
        "Type" => "Filespec", "F" => Object::string_literal("SECRETNAME"),
        "EF" => dictionary! {"F" => body},
    });
    // A reference XObject on an unmarked page: the proxy drawing is public,
    // the file it carries is not.
    let proxy = s.doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 300.into(), 300.into()],
            "Resources" => dictionary! {},
            "Ref" => dictionary! {"F" => spec, "Page" => 0},
            "OPI" => dictionary! {"F" => Object::string_literal("SECRETPROXY")},
            "PtData" => dictionary! {"N" => Object::string_literal("SECRETPOINTS")},
        },
        b"0 0 m 10 10 l S".to_vec(),
    ));
    let pages_root = s
        .doc
        .catalog()
        .unwrap()
        .get(b"Pages")
        .unwrap()
        .as_reference()
        .unwrap();
    s.doc
        .get_dictionary_mut(pages_root)
        .unwrap()
        .get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("XObject", dictionary! {"Proxy" => proxy});
    let input = s.save(dir.path(), "carried.pdf");
    let done = run(
        &input,
        PdfEditAction::Redact {
            areas: vec![PdfRedactArea {
                page: 1,
                rect: rect(0.0, 0.0, 1.0, 0.25),
            }],
            dpi: 100,
            color: [0, 0, 0],
            every_page: false,
        },
    )
    .unwrap();
    let all = everything(&done.output);
    for secret in [
        "hide me",
        "SECRETATTACHMENT",
        "SECRETNAME",
        "SECRETPROXY",
        "SECRETPOINTS",
    ] {
        assert!(!contains(&all, secret), "{secret}");
    }
    assert!(
        Document::load(&done.output)
            .unwrap()
            .extract_text(&[2])
            .unwrap()
            .contains("public page")
    );
}

#[test]
fn redaction_of_rotated_pages_and_filled_fields() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = form();
    s.doc
        .get_dictionary_mut(s.pages[0])
        .unwrap()
        .set("Rotate", 90);
    let input = s.save(dir.path(), "r.pdf");
    let filled = run(
        &input,
        PdfEditAction::FillForm {
            values: values(),
            flatten: false,
        },
    )
    .unwrap();
    let field = inspect(&filled.output).fields[0].widgets[0].rect;
    assert!(inked(&draw(&filled.output, 1, 400), field));
    let done = run(
        &filled.output,
        PdfEditAction::Redact {
            areas: vec![PdfRedactArea {
                page: 1,
                rect: field,
            }],
            dpi: 100,
            color: [200, 0, 0],
            every_page: false,
        },
    )
    .unwrap();
    assert!(!contains(&everything(&done.output), "Ångström"));
    assert!(inspect(&done.output).fields.is_empty());
    let shown = draw(&done.output, 1, 400);
    assert!(close(
        at(
            &shown,
            field.x + field.width / 2.,
            field.y + field.height / 2.
        ),
        [200, 0, 0]
    ));
}

#[test]
fn resizing_fits_or_fills_standard_pages() {
    let dir = tempfile::tempdir().unwrap();
    // A blue page, shown turned to portrait 300 x 400.
    let input = sample(&["0 0 1 rg 0 0 400 300 re f"], 90, None).save(dir.path(), "a.pdf");
    for (fit, corner) in [
        (PdfResizeFit::Fit, [255; 3]),
        (PdfResizeFit::Fill, [0, 0, 255]),
    ] {
        let done = run(
            &input,
            PdfEditAction::Resize {
                size: PdfPageSize::Letter,
                orientation: PdfResizeOrientation::Auto,
                fit,
                pages: vec![],
            },
        )
        .unwrap();
        let geometry = inspect(&done.output).pages[0].clone();
        assert_eq!((geometry.width, geometry.height), (612.0, 792.0));
        let shown = draw(&done.output, 1, 400);
        assert!(close(at(&shown, 0.5, 0.5), [0, 0, 255]));
        assert!(close(at(&shown, 0.005, 0.005), corner), "{fit:?}");
    }
}

#[test]
fn header_and_footer_tokens_are_filled_in() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(&["", ""], 90, None).save(dir.path(), "report.pdf");
    let mut request = PdfToolRequest::new(PdfToolOperation::PdfOrganize, vec![input]);
    request.pages = vec![PdfPageRun(0, 1, 2, 0)];
    request.options.stamp = Some(PdfStamp {
        page_numbers: None,
        watermark: None,
        header_footer: Some(PdfHeaderFooter {
            header: PdfMarginText {
                left: "{file}".into(),
                right: "{date}".into(),
                ..Default::default()
            },
            footer: PdfMarginText {
                center: "{n} / {total}".into(),
                ..Default::default()
            },
            date: Some("16 December".into()),
            ..Default::default()
        }),
    });
    let done = edit_pdfs(&request, &Cancellation::default(), &|_| {}).unwrap();
    let doc = Document::load(&done.output).unwrap();
    let text = doc.extract_text(&[2]).unwrap();
    for expected in ["report", "16 December", "2 / 2"] {
        assert!(text.contains(expected), "{text}");
    }
    let shown = draw(&done.output, 1, 400);
    assert!(inked(&shown, rect(0.0, 0.0, 0.4, 0.15)));
    assert!(inked(&shown, rect(0.3, 0.85, 0.4, 0.15)));
}

#[test]
fn bad_encrypted_and_cancelled_inputs_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let place = || PdfEditAction::Place {
        items: vec![picture(
            rect(0., 0., 0.5, 0.5),
            data(png(|_, _| [0, 0, 0, 255])),
        )],
    };
    let broken = dir.path().join("broken.pdf");
    std::fs::write(&broken, b"%PDF-1.7\nnot really").unwrap();
    assert!(run(&broken, place()).is_err());
    let input = sample(&[""], 0, None).save(dir.path(), "plain.pdf");
    let cancel = Cancellation::default();
    cancel.cancel();
    let request = PdfEditRequest::new(input.clone(), place());
    assert!(matches!(
        edit_pdf(&request, &cancel, &|_| {}),
        Err(Error::Cancelled)
    ));
    let bad = PdfEditAction::Place {
        items: vec![picture(rect(0.8, 0., 0.5, 0.5), data(png(|_, _| [0; 4])))],
    };
    assert!(run(&input, bad).is_err());
    assert!(
        run(
            &input,
            PdfEditAction::Place {
                items: vec![picture(rect(0., 0., 0.5, 0.5), data(b"GIF89a".to_vec()))]
            }
        )
        .is_err()
    );

    let mut request = PdfToolRequest::new(PdfToolOperation::PdfOrganize, vec![input]);
    request.pages = vec![PdfPageRun(0, 1, 1, 0)];
    request.options.protect = Some(PdfProtection {
        password: "pässword".into(),
        owner_password: None,
        print: true,
        copy: true,
        edit: false,
    });
    let locked = edit_pdfs(&request, &Cancellation::default(), &|_| {})
        .unwrap()
        .output;
    assert!(matches!(
        run(&locked, place()),
        Err(Error::PasswordRequired(_))
    ));
    let mut request = PdfEditRequest::new(locked, place());
    request.password = Some("pässword".into());
    request.protect = Some(PdfProtection {
        password: "new".into(),
        owner_password: None,
        print: true,
        copy: true,
        edit: false,
    });
    let done = edit_pdf(&request, &Cancellation::default(), &|_| {}).unwrap();
    let doc = Document::load_with_options(&done.output, LoadOptions::with_password("new")).unwrap();
    assert!(doc.was_encrypted());
    let parts = std::fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with('.')
        })
        .count();
    assert_eq!(parts, 0);
}

/// Asks for text positions the way the app does.
fn read(input: &Path, page: Option<u32>, find: Option<PdfTextFind>) -> Result<PdfTextFound, Error> {
    read_pdf_text(
        &PdfEditTextRequest {
            protocol: 1,
            operation: PdfEditOperation::PdfEditText,
            input: input.to_path_buf(),
            password: None,
            page,
            find,
        },
        &Cancellation::default(),
    )
}

fn words(query: &str) -> Option<PdfTextFind> {
    Some(PdfTextFind {
        query: query.into(),
        ..PdfTextFind::default()
    })
}

fn items(input: &Path, items: Vec<PdfItem>) -> PathBuf {
    run(input, PdfEditAction::Place { items }).unwrap().output
}

#[test]
fn pictures_and_text_turn_clockwise_about_their_centre() {
    let dir = tempfile::tempdir().unwrap();
    // Red on the left, blue on the right.
    let halves = png(|x, _| {
        if x < 20 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    });
    for rotate in [0, 90, 180, 270] {
        let input = sample(&[""], rotate, None).save(dir.path(), &format!("r{rotate}.pdf"));
        let mut mark = picture(rect(0.4, 0.4, 0.2, 0.2), data(halves.clone()));
        if let PdfItem::Image { angle, .. } = &mut mark {
            *angle = 90.0;
        }
        let shown = draw(&items(&input, vec![mark]), 1, 600);
        // Turned clockwise, the left half is now on top.
        assert!(close(at(&shown, 0.5, 0.45), [255, 0, 0]), "{rotate}");
        assert!(close(at(&shown, 0.5, 0.55), [0, 0, 255]), "{rotate}");
    }
}

#[test]
fn text_keeps_its_lines() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(&[""], 0, None).save(dir.path(), "a.pdf");
    let text = |text: &str| PdfItem::Text {
        page: 1,
        rect: rect(0.1, 0.1, 0.8, 0.5),
        text: text.into(),
        size: Some(20.0),
        color: [0; 3],
        opacity: 1.0,
        align: PdfTextAlign::Left,
        italic: false,
        bold: false,
        angle: 0.0,
    };
    let output = items(&input, vec![text("First line\nSecond\n\nFourth")]);
    let found = read(&output, Some(1), None).unwrap();
    let got: Vec<_> = found.words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(got, ["First", "line", "Second", "Fourth"]);
    let tops: Vec<f32> = found.words.iter().map(|w| w.rect.y).collect();
    assert_eq!(tops[0], tops[1]);
    // 25 points between lines on a 300-point page, and one line left empty.
    assert!((tops[2] - tops[1] - 25.0 / 300.0).abs() < 0.002);
    assert!((tops[3] - tops[2] - 50.0 / 300.0).abs() < 0.002);
    let bad = run(
        &input,
        PdfEditAction::Place {
            items: vec![text("tab\there")],
        },
    );
    assert!(bad.is_err());
}

#[test]
fn drawn_shapes_land_where_marked_and_are_standard() {
    let dir = tempfile::tempdir().unwrap();
    let red = [200, 0, 0];
    let shapes = vec![
        PdfItem::Ellipse {
            page: 1,
            rect: rect(0.1, 0.1, 0.3, 0.3),
            color: red,
            width: 4.0,
            contents: String::new(),
        },
        PdfItem::Line {
            page: 1,
            from: [0.5, 0.2],
            to: [0.9, 0.2],
            color: red,
            width: 4.0,
            arrow: true,
            contents: String::new(),
        },
        PdfItem::Ink {
            page: 1,
            strokes: vec![vec![[0.1, 0.8], [0.5, 0.8]], vec![[0.8, 0.8]]],
            color: red,
            width: 6.0,
            contents: String::new(),
        },
    ];
    for rotate in [0, 90] {
        let input = sample(&[""], rotate, None).save(dir.path(), &format!("s{rotate}.pdf"));
        let output = items(&input, shapes.clone());
        let shown = draw(&output, 1, 800);
        assert!(close(at(&shown, 0.25, 0.105), red), "{rotate}");
        assert!(close(at(&shown, 0.105, 0.25), red), "{rotate}");
        assert!(close(at(&shown, 0.25, 0.25), [255; 3]), "{rotate}");
        // A corner of the box is outside the ellipse.
        assert!(close(at(&shown, 0.11, 0.11), [255; 3]), "{rotate}");
        assert!(close(at(&shown, 0.6, 0.2), red), "{rotate}");
        assert!(close(at(&shown, 0.3, 0.8), red), "{rotate}");
        assert!(close(at(&shown, 0.8, 0.8), red), "{rotate}");
        assert!(!inked(&shown, rect(0.55, 0.75, 0.2, 0.1)), "{rotate}");
        let doc = Document::load(&output).unwrap();
        let page = doc.get_pages()[&1];
        let marks = doc.get_dictionary(page).unwrap().get(b"Annots").unwrap();
        let has = |key: &[u8]| {
            marks.as_array().unwrap().iter().any(|a| {
                doc.get_dictionary(a.as_reference().unwrap())
                    .unwrap()
                    .has(key)
            })
        };
        assert!(has(b"L") && has(b"LE") && has(b"InkList"), "{rotate}");
    }
}

#[test]
fn found_text_is_covered_exactly_on_turned_and_cropped_pages() {
    let dir = tempfile::tempdir().unwrap();
    let content = "BT /F1 16 Tf 100 180 Td (Account secret 42 closed) Tj 0 -40 Td (Write to ada@example.org now) Tj ET";
    for (rotate, crop) in [
        (0, None),
        (90, None),
        (180, None),
        (270, None),
        (90, Some([50, 50, 350, 280])),
    ] {
        let name = format!("t{rotate}{}.pdf", crop.is_some());
        let input = sample(&[content, ""], rotate, crop).save(dir.path(), &name);
        let found = read(&input, None, words("SECRET 42")).unwrap();
        assert_eq!(found.matches.len(), 1, "{name}");
        assert_eq!(found.matches[0].text, "secret 42");
        assert_eq!(found.pages_without_text, [2]);
        let area = found.matches[0].rects[0];
        let shown = draw(&input, 1, 900);
        assert!(inked(&shown, area), "{name}");
        // Redacting the match removes it and nothing beside it.
        let mail = read(
            &input,
            None,
            Some(PdfTextFind {
                kind: PdfTextKind::Email,
                ..PdfTextFind::default()
            }),
        )
        .unwrap();
        assert_eq!(mail.matches.len(), 1, "{name}");
        assert_eq!(mail.matches[0].text, "ada@example.org");
        let all = read(&input, Some(1), None).unwrap().words;
        let of = |t: &str| all.iter().find(|w| w.text == t).unwrap().rect;
        let clear = |a: PdfRect, b: PdfRect| {
            a.x + a.width <= b.x + 0.001
                || b.x + b.width <= a.x + 0.001
                || a.y + a.height <= b.y + 0.001
                || b.y + b.height <= a.y + 0.001
        };
        for other in ["Account", "closed", "Write", "now"] {
            assert!(clear(area, of(other)), "{name} {other}");
        }
    }
}

#[test]
fn searching_honours_its_options_and_reports_partial_words() {
    let dir = tempfile::tempdir().unwrap();
    let input = sample(
        &["BT /F1 20 Tf 40 200 Td (Cat catalogue concat) Tj ET"],
        0,
        None,
    )
    .save(dir.path(), "a.pdf");
    let count = |match_case, whole_words| {
        let find = PdfTextFind {
            query: "cat".into(),
            match_case,
            whole_words,
            ..PdfTextFind::default()
        };
        read(&input, None, Some(find)).unwrap().matches.len()
    };
    assert_eq!(count(false, false), 3);
    assert_eq!(count(true, false), 2);
    assert_eq!(count(false, true), 1);
    let part = read(&input, None, words("alogue")).unwrap().matches[0].rects[0];
    let all = read(&input, Some(1), None).unwrap().words;
    // Only the end of the word is covered.
    assert!(part.x > all[1].rect.x && part.x < all[1].rect.x + all[1].rect.width / 2.0);
    assert!(read(&input, None, words("dog")).unwrap().matches.is_empty());
    assert!(read(&input, None, words("  ")).is_err());
    assert!(read(&input, Some(9), None).is_err());
    assert!(read(&input, None, None).is_err());
}
