//! Rebuild a damaged PDF: find every object still in the file, write a fresh
//! index for them and save the pages that can be drawn as a new file.
//!
//! Repair recovers what is still there. Bytes that were lost or overwritten
//! can't be brought back, so the result says how many pages were recovered,
//! how many the file claimed to have, and which could not be.
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::{Cancellation, Error};
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, SaveOptions, dictionary};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::sync::Arc;

/// Damaged files are read several times over; this bounds the memory used.
/// The same as every other PDF tool.
const MAX_OBJECTS: usize = 2_000_000;
const MAX_PAGES: usize = crate::pdf_tools::MAX_PDF_PAGES;
/// The number given to a stand-in catalog; the library ignores larger ones.
const MAX_NUMBER: u32 = 999_999;
/// A page may inherit these from the page tree above it.
const INHERITED: [&[u8]; 4] = [b"MediaBox", b"CropBox", b"Resources", b"Rotate"];
/// A4 in points, for a page whose size was lost with its parents.
const FALLBACK_SIZE: [i64; 4] = [0, 0, 595, 842];

fn unrecoverable() -> Error {
    Error::InvalidInput(
        "No page could be recovered from this file. It is too badly damaged, or it isn't a PDF."
            .into(),
    )
}

fn kind(object: &Object) -> Option<&[u8]> {
    let dict = match object {
        Object::Dictionary(d) => d,
        Object::Stream(s) => &s.dict,
        _ => return None,
    };
    dict.get(b"Type").ok()?.as_name().ok()
}

/// What one reading of the file gave.
struct Reading {
    doc: Document,
    /// Pages in order, each found through the page tree or, when that is lost,
    /// by their type.
    pages: Vec<ObjectId>,
    /// Parts of the page tree that point at nothing.
    broken: usize,
    /// How many pages the file says it has.
    declared: Option<usize>,
    /// The order comes from object numbers, not from the file.
    reordered: bool,
}

/// Walk the page tree, noting what is missing instead of giving up.
fn walk(
    doc: &Document,
    id: ObjectId,
    seen: &mut BTreeSet<ObjectId>,
    pages: &mut Vec<ObjectId>,
    broken: &mut usize,
    depth: u8,
) {
    if depth > 64 || pages.len() >= MAX_PAGES || !seen.insert(id) {
        return;
    }
    let Ok(dict) = doc.get_dictionary(id) else {
        *broken += 1;
        return;
    };
    match dict
        .get(b"Kids")
        .and_then(|k| doc.dereference(k))
        .and_then(|k| k.1.as_array())
    {
        Ok(kids) => {
            for kid in kids {
                match kid.as_reference() {
                    Ok(kid) => walk(doc, kid, seen, pages, broken, depth + 1),
                    Err(_) => *broken += 1,
                }
            }
        }
        Err(_) if dict.get(b"Type").and_then(Object::as_name).ok() == Some(b"Page".as_slice()) => {
            pages.push(id);
        }
        Err(_) => *broken += 1,
    }
}

fn reading(doc: Document) -> Reading {
    let root = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .ok();
    let mut pages = Vec::new();
    let mut broken = 0;
    if let Some(root) = root {
        walk(&doc, root, &mut BTreeSet::new(), &mut pages, &mut broken, 0);
    }
    // A surviving tree the catalog no longer leads to still has the order.
    if pages.is_empty() {
        for (&id, object) in &doc.objects {
            if kind(object) == Some(b"Pages") && object.as_dict().is_ok_and(|d| !d.has(b"Parent")) {
                let (mut found, mut missing) = (Vec::new(), 0);
                walk(&doc, id, &mut BTreeSet::new(), &mut found, &mut missing, 0);
                if found.len() > pages.len() {
                    (pages, broken) = (found, missing);
                }
            }
        }
    }
    // The largest count any surviving tree node claims is the file's own.
    let declared = doc
        .objects
        .values()
        .filter(|o| kind(o) == Some(b"Pages"))
        .filter_map(|o| o.as_dict().ok()?.get(b"Count").ok()?.as_i64().ok())
        .filter_map(|n| usize::try_from(n).ok())
        .filter(|n| *n <= MAX_PAGES)
        .max();
    let mut reordered = false;
    if pages.is_empty() {
        pages = doc
            .objects
            .iter()
            .filter(|(_, o)| kind(o) == Some(b"Page"))
            .map(|(id, _)| *id)
            .take(MAX_PAGES)
            .collect();
        reordered = !pages.is_empty();
    }
    Reading {
        doc,
        pages,
        broken,
        declared,
        reordered,
    }
}

fn load(bytes: &[u8], password: Option<&str>, rebuild: bool) -> Result<Document, lopdf::Error> {
    let options = LoadOptions {
        password: password.map(str::to_string),
        force_reconstruct: rebuild,
        max_decompressed_size: Some(256 * 1024 * 1024),
        ..Default::default()
    };
    Document::load_mem_with_options(bytes, options)
}

/// A file cut off before its end may have lost its catalog. Adding an empty
/// one lets the objects that survived be read. It goes just after the header,
/// where an unfinished stream at the end can't swallow it; a catalog that did
/// survive comes later in the file and is preferred.
fn with_spare_catalog(bytes: &[u8]) -> Vec<u8> {
    let header = bytes.windows(5).position(|w| w == b"%PDF-").unwrap_or(0);
    let at = bytes[header..]
        .iter()
        .position(|&b| b == b'\n' || b == b'\r')
        .map_or(bytes.len(), |n| header + n + 1);
    let pages = MAX_NUMBER - 1;
    let spare = format!(
        "\n{pages} 0 obj\n<</Type/Pages/Kids[]/Count 0>>\nendobj\n{MAX_NUMBER} 0 obj\n<</Type/Catalog/Pages {pages} 0 R>>\nendobj\n"
    );
    [&bytes[..at], spare.as_bytes(), &bytes[at..]].concat()
}

/// The pages recoverable from `bytes`, and whether the file needed repair.
fn recover(bytes: &[u8], password: Option<&str>) -> Result<(Reading, bool), Error> {
    let mut best: Option<(Reading, bool)> = None;
    let mut locked = false;
    for attempt in 0..3 {
        let loaded = match attempt {
            0 => load(bytes, password, false),
            1 => load(bytes, password, true),
            _ => load(&with_spare_catalog(bytes), password, true),
        };
        let doc = match loaded {
            Ok(doc) if !doc.is_encrypted() => doc,
            Ok(_) | Err(lopdf::Error::InvalidPassword) => {
                locked = true;
                continue;
            }
            Err(_) => continue,
        };
        let damaged = attempt > 0 || doc.xref_recovery.is_some();
        let found = reading(doc);
        let whole = !found.pages.is_empty()
            && !found.reordered
            && found.broken == 0
            && found.declared.is_none_or(|n| n == found.pages.len());
        let better = best.as_ref().is_none_or(|(b, _)| {
            (found.pages.len(), !found.reordered, found.doc.objects.len())
                > (b.pages.len(), !b.reordered, b.doc.objects.len())
        });
        if whole {
            return Ok((found, damaged));
        }
        if better && !found.pages.is_empty() {
            best = Some((found, true));
        }
    }
    best.ok_or_else(|| {
        if locked {
            Error::PasswordRequired(if password.is_some() {
                "That password doesn't open this PDF.".into()
            } else {
                "This PDF is protected. Enter its password to repair it.".into()
            })
        } else {
            unrecoverable()
        }
    })
}

/// Whether everything a page draws from is still there and can be unpacked.
fn intact(doc: &Document, page: &Dictionary) -> bool {
    let Ok(contents) = page.get(b"Contents") else {
        // A blank page is complete.
        return true;
    };
    let Ok((_, contents)) = doc.dereference(contents) else {
        return false;
    };
    let parts: Vec<&Object> = match contents {
        Object::Array(a) => a.iter().collect(),
        other => vec![other],
    };
    parts.iter().all(|part| {
        doc.dereference(part)
            .ok()
            .and_then(|(_, o)| o.as_stream().ok())
            .is_some_and(|s| !s.dict.has(b"Filter") || s.decompressed_content().is_ok())
    })
}

/// Whether the fonts and pictures a page draws with are still there.
fn equipped(doc: &Document, page: &Dictionary) -> bool {
    // Resources may come from the page tree above.
    let mut node = page;
    let resources = 'found: {
        for _ in 0..32 {
            if let Ok(value) = node.get(b"Resources") {
                break 'found doc.dereference(value).ok().and_then(|r| r.1.as_dict().ok());
            }
            let parent = node
                .get(b"Parent")
                .and_then(Object::as_reference)
                .and_then(|p| doc.get_dictionary(p));
            match parent {
                Ok(parent) => node = parent,
                Err(_) => break,
            }
        }
        None
    };
    let Some(resources) = resources else {
        // Without them a page with content can't draw its text or pictures.
        return !page.has(b"Contents");
    };
    [&b"Font"[..], b"XObject"].iter().all(|kind| {
        let Ok(value) = resources.get(kind) else {
            return true;
        };
        doc.dereference(value)
            .ok()
            .and_then(|(_, o)| o.as_dict().ok())
            .is_some_and(|all| all.iter().all(|(_, item)| doc.dereference(item).is_ok()))
    })
}

/// How many compressed streams no longer unpack.
fn damaged_streams(doc: &Document, cancel: &Cancellation) -> Result<usize, Error> {
    let mut damaged = 0;
    for stream in doc.objects.values().filter_map(|o| o.as_stream().ok()) {
        cancel.check()?;
        let flate = stream
            .dict
            .get(b"Filter")
            .and_then(Object::as_name)
            .is_ok_and(|f| f == b"FlateDecode");
        if flate {
            let mut unpacked = flate2::read::ZlibDecoder::new(stream.content.as_slice())
                .take(crate::max_pdf_bytes());
            damaged += usize::from(std::io::copy(&mut unpacked, &mut std::io::sink()).is_err());
        }
    }
    Ok(damaged)
}

/// Give every page what it inherited and hang them all from one fresh tree.
fn rebuild_tree(doc: &mut Document, pages: &[ObjectId]) -> Result<usize, Error> {
    let mut resized = 0;
    let mut updated: BTreeMap<ObjectId, Dictionary> = BTreeMap::new();
    let root = doc.new_object_id();
    for &id in pages {
        let mut page = doc
            .get_dictionary(id)
            .map_err(|_| Error::InvalidOutput)?
            .clone();
        for key in INHERITED {
            let mut from = page.clone();
            for _ in 0..32 {
                if let Ok(value) = from.get(key) {
                    if !page.has(key) {
                        page.set(key, value.clone());
                    }
                    break;
                }
                let Ok(parent) = from
                    .get(b"Parent")
                    .and_then(Object::as_reference)
                    .and_then(|p| doc.get_dictionary(p))
                else {
                    break;
                };
                from = parent.clone();
            }
        }
        if !page.has(b"MediaBox") {
            page.set("MediaBox", FALLBACK_SIZE.map(Object::Integer).to_vec());
            resized += 1;
        }
        page.set("Parent", root);
        updated.insert(id, page);
    }
    for (id, page) in updated {
        doc.objects.insert(id, page.into());
    }
    let kids: Vec<Object> = pages.iter().map(|&p| p.into()).collect();
    doc.objects.insert(
        root,
        dictionary! { "Type" => "Pages", "Count" => pages.len() as i64, "Kids" => kids }.into(),
    );
    let catalog = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .ok()
        .filter(|id| doc.get_dictionary(*id).is_ok());
    match catalog {
        Some(id) => {
            let catalog = doc
                .get_dictionary_mut(id)
                .map_err(|_| Error::InvalidOutput)?;
            catalog.set("Type", "Catalog");
            catalog.set("Pages", root);
            // Page labels and the structure tree describe the old order.
            catalog.remove(b"PageLabels");
        }
        None => {
            let id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
            doc.trailer.set("Root", id);
        }
    }
    Ok(resized)
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "page" } else { "pages" }
}

struct Repaired {
    bytes: Vec<u8>,
    notices: Vec<String>,
}

fn repair_bytes(
    bytes: &[u8],
    password: Option<&str>,
    cancel: &Cancellation,
) -> Result<Repaired, Error> {
    if !bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
    {
        return Err(Error::InvalidInput(
            "This file doesn't start like a PDF, so it can't be repaired.".into(),
        ));
    }
    let (found, damaged) = recover(bytes, password)?;
    let Reading {
        mut doc,
        pages,
        broken,
        declared,
        reordered,
    } = found;
    if doc.objects.len() > MAX_OBJECTS {
        return Err(Error::InvalidInput(
            "This PDF has too many objects to repair.".into(),
        ));
    }
    let lost_content = pages
        .iter()
        .enumerate()
        .filter(|(_, id)| {
            doc.get_dictionary(**id)
                .is_ok_and(|page| !intact(&doc, page))
        })
        .map(|(i, _)| (i + 1).to_string())
        .collect::<Vec<_>>();
    if lost_content.len() == pages.len() {
        return Err(unrecoverable());
    }
    let bare = pages
        .iter()
        .enumerate()
        .filter(|(_, id)| {
            doc.get_dictionary(**id)
                .is_ok_and(|page| !equipped(&doc, page))
        })
        .map(|(i, _)| (i + 1).to_string())
        .collect::<Vec<_>>();
    let unpackable = damaged_streams(&doc, cancel)?;
    let was_protected = doc.was_encrypted();
    doc.encryption_state = None;
    doc.trailer.remove(b"Encrypt");
    let adrift = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .is_ok_and(|id| id.0 == MAX_NUMBER - 1);
    let incomplete =
        adrift || reordered || broken > 0 || declared.is_some_and(|n| n != pages.len());
    let resized = if incomplete {
        rebuild_tree(&mut doc, &pages)?
    } else {
        0
    };
    // Old index streams describe the damaged file.
    doc.objects
        .retain(|_, o| !matches!(kind(o), Some(b"XRef" | b"ObjStm")));
    doc.trailer.remove(b"Prev");
    doc.trailer.remove(b"XRefStm");
    doc.prune_objects();
    doc.renumber_objects();
    let mut out = Vec::new();
    doc.save_with_options(
        &mut out,
        SaveOptions::builder().use_object_streams(false).build(),
    )
    .map_err(|_| Error::InvalidOutput)?;

    // The copy must read as written, with every recovered page, in this
    // library and in the one that draws pages.
    let check = Document::load_mem(&out).map_err(|_| Error::InvalidOutput)?;
    let drawn =
        hayro::hayro_syntax::Pdf::new(Arc::new(out.clone())).map_err(|_| Error::InvalidOutput)?;
    if check.xref_recovery.is_some()
        || check.get_pages().len() != pages.len()
        || drawn.pages().len() != pages.len()
    {
        return Err(Error::InvalidOutput);
    }

    let mut notices = vec![format!(
        "{} {} recovered.",
        pages.len(),
        plural(pages.len())
    )];
    if !damaged && !incomplete && lost_content.is_empty() && bare.is_empty() && unpackable == 0 {
        notices = vec![format!(
            "The file's index and pages read correctly. The copy is a clean rewrite of all {} {}.",
            pages.len(),
            plural(pages.len())
        )];
    }
    if let Some(n) = declared
        && n > pages.len()
    {
        notices.push(format!(
            "The file says it had {n} pages; {} could not be recovered.",
            n - pages.len()
        ));
    }
    if reordered {
        notices.push(
            "The page list was lost, so pages are in the order they were stored, which may differ. Pages that had been deleted may reappear."
                .into(),
        );
    }
    if !lost_content.is_empty() {
        notices.push(format!(
            "Content is missing or unreadable on page {}.",
            lost_content.join(", ")
        ));
    }
    if !bare.is_empty() {
        notices.push(format!(
            "Fonts or pictures are missing on page {}, which may look blank or incomplete.",
            bare.join(", ")
        ));
    }
    if unpackable > 0 {
        notices.push(format!(
            "{unpackable} piece(s) of embedded data are damaged; parts of some pages may look wrong."
        ));
    }
    if resized > 0 {
        notices.push(format!("{resized} page sizes were lost and set to A4."));
    }
    if damaged || incomplete {
        notices.push("Check the copy before relying on it: repair can't bring back lost data, and links, bookmarks, forms or signatures may no longer work.".into());
    }
    if was_protected {
        notices.push("The copy is saved without password protection.".into());
    }
    Ok(Repaired {
        bytes: out,
        notices,
    })
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let password = ctx.options().password.as_deref().filter(|p| !p.is_empty());
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Repairing", i, ctx.inputs().len());
        if std::fs::metadata(input)?.len() > crate::max_pdf_bytes() {
            return Err(Error::OverLimit(format!(
                "{} is larger than {} GB, the most this computer's memory allows for repair.",
                display_name(input),
                crate::max_pdf_bytes().div_ceil(1 << 30)
            )));
        }
        let bytes = read_bounded(input)?;
        let repaired = repair_bytes(&bytes, password, ctx.cancel).map_err(|e| match e {
            Error::InvalidInput(m) => Error::InvalidInput(format!("{}: {m}", display_name(input))),
            other => other,
        })?;
        let many = ctx.inputs().len() > 1;
        done.notices.extend(repaired.notices.into_iter().map(|n| {
            if many {
                format!("{}: {n}", display_name(input))
            } else {
                n
            }
        }));
        ctx.cancel.check()?;
        let name = ctx.name_or(format!("{} repaired", stem(input)));
        ctx.publish(done, &repaired.bytes, input, "pdf", Some(&name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::Stream;
    use lopdf::content::{Content, Operation};

    fn repair_bytes(bytes: &[u8], password: Option<&str>) -> Result<Repaired, Error> {
        super::repair_bytes(bytes, password, &Cancellation::default())
    }

    fn sample(pages: usize, object_streams: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let font = doc.add_object(
            dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" },
        );
        let mut kids = Vec::new();
        for n in 1..=pages {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 24.into()]),
                    Operation::new("Td", vec![72.into(), 700.into()]),
                    Operation::new(
                        "Tj",
                        vec![Object::string_literal(format!("Page number {n}"))],
                    ),
                    Operation::new("ET", vec![]),
                ],
            };
            let content = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
            kids.push(Object::from(doc.add_object(
                dictionary! { "Type" => "Page", "Parent" => tree, "Contents" => content },
            )));
        }
        doc.objects.insert(
            tree,
            dictionary! {
                "Type" => "Pages", "Count" => pages as i64, "Kids" => kids,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            }
            .into(),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_with_options(
            &mut out,
            SaveOptions::builder()
                .use_object_streams(object_streams)
                .use_xref_streams(object_streams)
                .build(),
        )
        .unwrap();
        out
    }

    fn at(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .position(|w| w == needle)
            .unwrap()
    }

    /// The text on each page as the independent reader sees it.
    fn words(bytes: &[u8]) -> Vec<String> {
        let doc = Document::load_mem(bytes).unwrap();
        doc.get_pages()
            .keys()
            .map(|n| doc.extract_text(&[*n]).unwrap().trim().to_string())
            .collect()
    }

    #[test]
    fn broken_index_and_trailer_are_rebuilt() {
        for streams in [false, true] {
            let mut bytes = sample(3, streams);
            let start = bytes.windows(9).rposition(|w| w == b"startxref").unwrap();
            bytes.truncate(start);
            bytes.extend_from_slice(b"startxref\n999999999\n%%EOF\n");
            let fixed = repair_bytes(&bytes, None).unwrap();
            assert_eq!(
                words(&fixed.bytes),
                ["Page number 1", "Page number 2", "Page number 3"]
            );
        }
    }

    #[test]
    fn a_cut_off_file_gives_back_the_pages_that_survived() {
        let bytes = sample(4, false);
        // Cut inside the third page's content; the catalog, written after the
        // pages, is gone too.
        let cut = at(&bytes, b"Page number 3");
        let fixed = repair_bytes(&bytes[..cut], None).unwrap();
        assert_eq!(words(&fixed.bytes), ["Page number 1", "Page number 2"]);
        assert!(
            fixed.notices.iter().any(|n| n.contains("had 4 pages")),
            "{:?}",
            fixed.notices
        );
    }

    #[test]
    fn pages_are_found_when_the_page_list_is_destroyed() {
        let mut bytes = sample(2, false);
        let list = at(&bytes, b"/Type/Pages");
        let header = bytes[..list]
            .windows(6)
            .rposition(|w| w == b" 0 obj")
            .unwrap();
        bytes[header..header + 6].copy_from_slice(b" 0 xxx");
        let fixed = repair_bytes(&bytes, None).unwrap();
        assert_eq!(
            Document::load_mem(&fixed.bytes).unwrap().get_pages().len(),
            2
        );
        assert!(
            fixed
                .notices
                .iter()
                .any(|n| n.contains("page list was lost")),
            "{:?}",
            fixed.notices
        );
    }

    #[test]
    fn missing_content_is_reported() {
        let mut bytes = sample(3, false);
        // Destroy the header of the second page's content object.
        let text = at(&bytes, b"Page number 2");
        let header = bytes[..text]
            .windows(6)
            .rposition(|w| w == b" 0 obj")
            .unwrap();
        bytes[header..header + 6].copy_from_slice(b" 0 xxx");
        let fixed = repair_bytes(&bytes, None).unwrap();
        assert!(
            fixed.notices.iter().any(|n| n.contains("page 2")),
            "{:?}",
            fixed.notices
        );
    }

    #[test]
    fn healthy_and_hopeless_files() {
        let fixed = repair_bytes(&sample(2, false), None).unwrap();
        assert!(
            fixed.notices[0].starts_with("The file's index"),
            "{:?}",
            fixed.notices
        );
        for bytes in [
            &b"not a pdf at all"[..],
            b"%PDF-1.7\n\x00\x01\x02garbage",
            b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n",
        ] {
            assert!(repair_bytes(bytes, None).is_err());
        }
    }
}
