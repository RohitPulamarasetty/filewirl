//! Merging, splitting and extracting keep bookmarks, form fields and tags.
use filewirl_core::{
    Cancellation, PdfPageRun, PdfSplit, PdfToolOperation, PdfToolRequest, edit_pdfs,
};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use std::path::{Path, PathBuf};

/// `pages` tagged pages, each with a bookmark and a text field on page 1.
fn sample(path: &Path, label: &str, pages: usize) {
    let mut doc = Document::with_version("1.7");
    let root = doc.new_object_id();
    let structure = doc.new_object_id();
    let outlines = doc.new_object_id();
    let ids: Vec<ObjectId> = (0..pages).map(|_| doc.new_object_id()).collect();
    let font = doc.add_object(
        dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
    );
    let field = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
        "T" => Object::string_literal("name"),
        "V" => Object::string_literal(format!("value {label}")),
        "DA" => Object::string_literal("/Helv 10 Tf 0 g"),
        "Rect" => vec![10.into(), 10.into(), 100.into(), 30.into()],
        "P" => ids[0],
    });
    let marks: Vec<ObjectId> = (0..pages).map(|_| doc.new_object_id()).collect();
    let items: Vec<ObjectId> = (0..pages).map(|_| doc.new_object_id()).collect();
    for i in 0..pages {
        let content = doc.add_object(Stream::new(
            Dictionary::new(),
            format!("/P <</MCID 0>> BDC BT /F1 12 Tf 20 100 Td ({label} {i}) Tj ET EMC")
                .into_bytes(),
        ));
        let mut page = dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content, "StructParents" => i as i64,
        };
        if i == 0 {
            page.set("Annots", vec![field.into()]);
        }
        doc.objects.insert(ids[i], Object::Dictionary(page));
        doc.objects.insert(
            marks[i],
            Object::Dictionary(dictionary! {
                "Type" => "StructElem", "S" => "P", "P" => structure, "Pg" => ids[i], "K" => 0,
                "Alt" => Object::string_literal(format!("alt {label} {i}")),
            }),
        );
        let mut item = dictionary! {
            "Title" => Object::string_literal(format!("{label} chapter {i}")),
            "Parent" => outlines,
            "Dest" => vec![ids[i].into(), "Fit".into()],
        };
        if i > 0 {
            item.set("Prev", items[i - 1]);
        }
        if i + 1 < pages {
            item.set("Next", items[i + 1]);
        }
        doc.objects.insert(items[i], Object::Dictionary(item));
    }
    doc.objects.insert(
        outlines,
        Object::Dictionary(dictionary! {
            "Type" => "Outlines", "First" => items[0], "Last" => items[pages - 1],
            "Count" => pages as i64,
        }),
    );
    let nums: Vec<Object> = (0..pages)
        .flat_map(|i| [(i as i64).into(), Object::Array(vec![marks[i].into()])])
        .collect();
    doc.objects.insert(
        structure,
        Object::Dictionary(dictionary! {
            "Type" => "StructTreeRoot",
            "K" => marks.iter().map(|&m| m.into()).collect::<Vec<Object>>(),
            "ParentTree" => dictionary! {"Nums" => nums},
        }),
    );
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Count" => pages as i64,
            "Kids" => ids.iter().map(|&i| i.into()).collect::<Vec<Object>>(),
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
            "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}},
        }),
    );
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => root, "Outlines" => outlines,
        "StructTreeRoot" => structure, "MarkInfo" => dictionary! {"Marked" => true},
        "AcroForm" => dictionary! {
            "Fields" => vec![field.into()],
            "DR" => dictionary! {"Font" => dictionary! {"Helv" => font}},
        },
    });
    doc.trailer.set("Root", catalog);
    doc.save(path).unwrap();
}

fn get<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> &'a Object {
    doc.dereference(dict.get(key).unwrap()).unwrap().1
}

fn titles(doc: &Document) -> Vec<(String, Option<u32>)> {
    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    let mut out = Vec::new();
    let Ok(outlines) = doc.catalog().unwrap().get(b"Outlines") else {
        return out;
    };
    let mut stack = vec![doc.dereference(outlines).unwrap().1.as_dict().unwrap()];
    while let Some(node) = stack.pop() {
        if let Ok(next) = node.get(b"Next") {
            stack.push(doc.dereference(next).unwrap().1.as_dict().unwrap());
        }
        if let Ok(first) = node.get(b"First") {
            stack.push(doc.dereference(first).unwrap().1.as_dict().unwrap());
        }
        if let Ok(title) = node.get(b"Title") {
            let page = node.get(b"Dest").ok().map(|d| {
                let target = d.as_array().unwrap()[0].as_reference().unwrap();
                pages.iter().find(|p| p.1 == target).unwrap().0
            });
            out.push((lopdf::decode_text_string(title).unwrap(), page));
        }
    }
    out
}

fn field_names(doc: &Document) -> Vec<(String, String)> {
    let form = get(doc, doc.catalog().unwrap(), b"AcroForm")
        .as_dict()
        .unwrap();
    get(doc, form, b"Fields")
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let f = doc.dereference(f).unwrap().1.as_dict().unwrap();
            let text = |k| lopdf::decode_text_string(get(doc, f, k)).unwrap();
            (text(b"T"), text(b"V"))
        })
        .collect()
}

fn alts(doc: &Document) -> Vec<String> {
    let tree = get(doc, doc.catalog().unwrap(), b"StructTreeRoot")
        .as_dict()
        .unwrap();
    let parents = get(doc, tree, b"ParentTree").as_dict().unwrap();
    let nums = get(doc, parents, b"Nums").as_array().unwrap();
    // Every page's marked content leads back to an element on that page.
    doc.get_pages()
        .into_values()
        .map(|id| {
            let key = doc
                .get_dictionary(id)
                .unwrap()
                .get(b"StructParents")
                .unwrap();
            let at = nums.chunks(2).find(|c| &c[0] == key).unwrap();
            let element = at[1].as_array().unwrap()[0].as_reference().unwrap();
            let element = doc.get_dictionary(element).unwrap();
            assert_eq!(element.get(b"Pg").unwrap().as_reference().unwrap(), id);
            lopdf::decode_text_string(element.get(b"Alt").unwrap()).unwrap()
        })
        .collect()
}

fn folder() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("ä one.pdf");
    let b = dir.path().join("two.pdf");
    sample(&a, "A", 3);
    sample(&b, "B", 2);
    (dir, a, b)
}

#[test]
fn merging_keeps_bookmarks_fields_and_tags() {
    let (_dir, a, b) = folder();
    let mut request = PdfToolRequest::new(PdfToolOperation::PdfOrganize, vec![a, b]);
    request.pages = vec![PdfPageRun(0, 1, 3, 0), PdfPageRun(1, 1, 2, 0)];
    let done = edit_pdfs(&request, &Cancellation::default(), &|_| {}).unwrap();
    let doc = Document::load(&done.output).unwrap();
    assert_eq!(
        titles(&doc),
        [
            ("A chapter 0".into(), Some(1)),
            ("A chapter 1".into(), Some(2)),
            ("A chapter 2".into(), Some(3)),
            ("B chapter 0".into(), Some(4)),
            ("B chapter 1".into(), Some(5)),
        ]
    );
    assert_eq!(
        field_names(&doc),
        [
            ("name".to_owned(), "value A".to_owned()),
            ("name_2".to_owned(), "value B".to_owned()),
        ]
    );
    assert_eq!(
        alts(&doc),
        ["alt A 0", "alt A 1", "alt A 2", "alt B 0", "alt B 1"]
    );
}

#[test]
fn extracting_and_splitting_keep_what_belongs_to_the_pages() {
    let (_dir, a, _b) = folder();
    let mut request = PdfToolRequest::new(PdfToolOperation::PdfOrganize, vec![a.clone()]);
    request.pages = vec![PdfPageRun(0, 2, 3, 0)];
    let done = edit_pdfs(&request, &Cancellation::default(), &|_| {}).unwrap();
    let doc = Document::load(&done.output).unwrap();
    assert_eq!(
        titles(&doc),
        [
            ("A chapter 1".into(), Some(1)),
            ("A chapter 2".into(), Some(2))
        ]
    );
    assert_eq!(alts(&doc), ["alt A 1", "alt A 2"]);
    // Nothing from the page left behind, including its field's value.
    let bytes = std::fs::read(&done.output).unwrap();
    for gone in ["alt A 0", "A chapter 0", "value A"] {
        assert!(
            !doc.objects
                .values()
                .any(|o| format!("{o:?}").contains(gone)),
            "{gone}"
        );
        assert!(
            !bytes.windows(gone.len()).any(|w| w == gone.as_bytes()),
            "{gone}"
        );
    }

    let mut request = PdfToolRequest::new(PdfToolOperation::PdfSplit, vec![a]);
    request.split = Some(PdfSplit::Ranges {
        ranges: vec![[1, 1]],
    });
    let done = edit_pdfs(&request, &Cancellation::default(), &|_| {}).unwrap();
    let doc = Document::load(&done.output).unwrap();
    assert_eq!(titles(&doc), [("A chapter 0".into(), Some(1))]);
    assert_eq!(
        field_names(&doc),
        [("name".to_owned(), "value A".to_owned())]
    );
}
