//! True redaction. Each marked page is drawn to a picture with the areas
//! painted over, and the picture replaces the page: no text, drawing commands,
//! annotations or fields of that page are carried over.
//!
//! The output is built as a new document from page content only. Document
//! information, XMP, bookmarks, tags, attachments, scripts, forms and every
//! annotation are left behind, so none of them can repeat what was hidden.
//! Unmarked pages keep their text; if one would not look the same after being
//! copied this way, it is turned into a picture too.
use super::page::{self, Frame, named, op, reals};
use super::{PdfRect, forms, options_error};
use crate::{Cancellation, Error, PdfToolProgress};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_AREAS: usize = 2000;
/// Most pages turned into pictures at once.
const MAX_PICTURE_PAGES: usize = 5000;
const MAX_PICTURE_PIXELS: u64 = 40_000_000;
const MAX_DEPTH: usize = 32;
/// Page entries an unmarked page keeps.
const KEPT: [&[u8]; 7] = [
    b"Type",
    b"MediaBox",
    b"CropBox",
    b"Rotate",
    b"Contents",
    b"Group",
    b"UserUnit",
];
/// Entries that can describe or repeat content, or carry another file, dropped
/// from every object.
const DESCRIBING: [&[u8]; 12] = [
    b"Metadata",
    b"PieceInfo",
    b"AF",
    b"Thumb",
    b"LastModified",
    b"StructParent",
    b"StructParents",
    b"Alternates",
    // A reference or print proxy names, or embeds, another document.
    b"Ref",
    b"OPI",
    b"EF",
    // Geospatial point data.
    b"PtData",
];

/// An area to remove. `page` is 1-based.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfRedactArea {
    pub page: u32,
    pub rect: PdfRect,
}

pub(super) fn default_dpi() -> u16 {
    200
}

pub(super) struct Settings<'a> {
    pub areas: &'a [PdfRedactArea],
    pub dpi: u16,
    pub color: [u8; 3],
    pub every_page: bool,
}

struct Picture {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

fn draw<'a>(
    pdf: &'a Pdf,
    cache: &RenderCache<'a>,
    index: usize,
    scale: f32,
) -> Result<Picture, Error> {
    let page = pdf.pages().get(index).ok_or(Error::InvalidOutput)?;
    let (w, h) = page.render_dimensions();
    if !(w.is_finite() && h.is_finite() && w >= 1. && h >= 1.) {
        return Err(Error::InvalidInput("A page has no visible size.".into()));
    }
    if f64::from(w * scale) * f64::from(h * scale) > MAX_PICTURE_PIXELS as f64
        || w.max(h) * scale > 20_000.
    {
        return Err(Error::InvalidOptions(
            "A page is too large to redact at this resolution. Choose a lower one.".into(),
        ));
    }
    let pixmap = render(
        page,
        cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    Ok(Picture {
        width: u32::from(pixmap.width()),
        height: u32::from(pixmap.height()),
        rgb: pixmap
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect(),
    })
}

fn paint(picture: &mut Picture, rect: &PdfRect, color: [u8; 3]) {
    let (w, h) = (picture.width as f32, picture.height as f32);
    // Rounded outwards with a pixel to spare, so no edge of a glyph is left.
    let x0 = ((rect.x * w).floor() - 1.).max(0.) as u32;
    let y0 = ((rect.y * h).floor() - 1.).max(0.) as u32;
    let x1 = (((rect.x + rect.width) * w).ceil() + 1.).min(w) as u32;
    let y1 = (((rect.y + rect.height) * h).ceil() + 1.).min(h) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            let at = (y as usize * picture.width as usize + x as usize) * 3;
            picture.rgb[at..at + 3].copy_from_slice(&color);
        }
    }
}

/// Resource names a content stream uses, by resource category.
fn used_names(content: &[u8], used: &mut HashSet<(&'static str, Vec<u8>)>) -> bool {
    let Ok(content) = Content::decode(content) else {
        return false;
    };
    for operation in content.operations {
        let kind = match operation.operator.as_str() {
            "Tf" => "Font",
            "Do" => "XObject",
            "gs" => "ExtGState",
            "sh" => "Shading",
            "cs" | "CS" => "ColorSpace",
            "scn" | "SCN" => "Pattern",
            "BDC" | "DP" => "Properties",
            // Inline images are not decoded reliably enough to filter by.
            "BI" | "ID" | "EI" => return false,
            _ => continue,
        };
        for operand in &operation.operands {
            if let Object::Name(name) = operand {
                used.insert((kind, name.clone()));
            }
        }
    }
    true
}

/// Keeps only the resources that `used` names. Forms without resources of
/// their own add theirs to `used` first.
fn filtered(
    doc: &mut Document,
    resources: &Dictionary,
    mut used: HashSet<(&'static str, Vec<u8>)>,
    done: &mut HashSet<ObjectId>,
    depth: usize,
) -> Option<Dictionary> {
    if depth > MAX_DEPTH {
        return None;
    }
    let xobjects = page::category(doc, resources, b"XObject");
    let patterns = page::category(doc, resources, b"Pattern");
    let mut queue: Vec<(&'static str, Vec<u8>)> = used.iter().cloned().collect();
    let mut nested = Vec::new();
    while let Some((kind, name)) = queue.pop() {
        let holder = match kind {
            "XObject" => &xobjects,
            "Pattern" => &patterns,
            _ => continue,
        };
        let Ok(id) = holder.get(&name).and_then(Object::as_reference) else {
            continue;
        };
        let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) else {
            continue;
        };
        let form = stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Form")
            || stream.dict.has(b"PatternType");
        if !form {
            continue;
        }
        let content = stream.get_plain_content().ok()?;
        match stream.dict.get(b"Resources") {
            Ok(own) => {
                let own = doc.dereference(own).ok()?.1.as_dict().ok()?.clone();
                nested.push((id, own, content));
            }
            Err(_) => {
                let before = used.clone();
                if !used_names(&content, &mut used) {
                    return None;
                }
                queue.extend(used.difference(&before).cloned());
            }
        }
    }
    for (id, own, content) in nested {
        // Marked done only once filtered, so a failure is retried.
        if done.contains(&id) {
            continue;
        }
        let mut inner = HashSet::new();
        if !used_names(&content, &mut inner) {
            return None;
        }
        let kept = filtered(doc, &own, inner, done, depth + 1)?;
        doc.get_object_mut(id)
            .and_then(Object::as_stream_mut)
            .ok()?
            .dict
            .set("Resources", kept);
        done.insert(id);
    }
    let mut out = Dictionary::new();
    for kind in [
        "Font",
        "XObject",
        "ExtGState",
        "Shading",
        "ColorSpace",
        "Pattern",
        "Properties",
    ] {
        let all = page::category(doc, resources, kind.as_bytes());
        let mut keep = Dictionary::new();
        for (name, value) in all.iter() {
            // Default colour spaces apply without being named.
            if used.contains(&(kind, name.clone()))
                || (kind == "ColorSpace" && name.starts_with(b"Default"))
            {
                keep.set(name.clone(), value.clone());
            }
        }
        // Soft-mask groups and Type 3 glyphs carry resources of their own
        // that aren't filtered here; such a page becomes a picture instead.
        let unfiltered = keep.iter().any(|(_, value)| {
            let Some(d) = doc
                .dereference(value)
                .ok()
                .and_then(|(_, o)| o.as_dict().ok())
            else {
                return false;
            };
            match kind {
                "ExtGState" => d
                    .get(b"SMask")
                    .ok()
                    .and_then(|m| doc.dereference(m).ok())
                    .is_some_and(|(_, m)| m.as_dict().is_ok()),
                "Font" => d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Type3"),
                _ => false,
            }
        });
        if unfiltered {
            return None;
        }
        if !keep.is_empty() {
            out.set(kind, keep);
        }
    }
    Some(out)
}

/// The page reduced to what it draws, or `None` when that can't be worked out.
fn trimmed(doc: &mut Document, id: ObjectId, done: &mut HashSet<ObjectId>) -> Option<Dictionary> {
    let mut content = Vec::new();
    for item in page::contents(doc, id) {
        let stream = doc.dereference(&item).ok()?.1.as_stream().ok()?;
        content.extend(stream.get_plain_content().ok()?);
        content.push(b'\n');
    }
    let mut used = HashSet::new();
    if !used_names(&content, &mut used) {
        return None;
    }
    let resources = page::resources(doc, id);
    let resources = filtered(doc, &resources, used, done, 0)?;
    let mut out = Dictionary::new();
    for key in KEPT {
        if let Ok(value) = doc.get_dictionary(id).ok()?.get(key) {
            out.set(key, value.clone());
        } else if let Some(value) = page::inherited(doc, id, key)
            && matches!(key, b"MediaBox" | b"CropBox" | b"Rotate")
        {
            out.set(key, value.clone());
        }
    }
    out.set("Resources", resources);
    Some(out)
}

/// Copies an object and what it refers to into `dest`, without descriptive
/// entries. Pages and document structure are never pulled along.
fn copy(
    dest: &mut Document,
    source: &Document,
    object: &Object,
    map: &mut HashMap<ObjectId, ObjectId>,
    depth: usize,
) -> Result<Object, Error> {
    if depth > 256 {
        return Err(Error::InvalidInput("This PDF is nested too deeply.".into()));
    }
    let dictionary = |dest: &mut Document,
                      map: &mut HashMap<ObjectId, ObjectId>,
                      dict: &Dictionary|
     -> Result<Dictionary, Error> {
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            if !DESCRIBING.contains(&key.as_slice()) {
                out.set(key.clone(), copy(dest, source, value, map, depth + 1)?);
            }
        }
        Ok(out)
    };
    Ok(match object {
        Object::Reference(id) => {
            if let Some(&new) = map.get(id) {
                return Ok(Object::Reference(new));
            }
            let Ok(target) = source.get_object(*id) else {
                return Ok(Object::Null);
            };
            if matches!(
                target.type_name(),
                Ok(b"Catalog" | b"Pages" | b"Page" | b"Annot" | b"Filespec" | b"EmbeddedFile")
            ) {
                return Ok(Object::Null);
            }
            let new = dest.new_object_id();
            map.insert(*id, new);
            let copied = copy(dest, source, target, map, depth + 1)?;
            dest.objects.insert(new, copied);
            Object::Reference(new)
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| copy(dest, source, item, map, depth + 1))
                .collect::<Result<_, _>>()?,
        ),
        Object::Dictionary(dict) => Object::Dictionary(dictionary(dest, map, dict)?),
        Object::Stream(stream) => {
            let mut out = stream.clone();
            out.dict = dictionary(dest, map, &stream.dict)?;
            Object::Stream(out)
        }
        other => other.clone(),
    })
}

/// A page showing only `picture`, at the displayed size of the original.
fn picture_page(dest: &mut Document, frame: &Frame, picture: Picture) -> Result<Dictionary, Error> {
    let (w, h) = (frame.width, frame.height);
    let mut image = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(picture.width),
            "Height" => i64::from(picture.height),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
        },
        picture.rgb,
    );
    image.compress().map_err(|e| Error::Pdf(e.to_string()))?;
    let image = dest.add_object(image);
    let content = page::encode(vec![
        op("q", &[]),
        op("cm", &[w, 0., 0., h, 0., 0.]),
        named("Do", b"FwPage"),
        op("Q", &[]),
    ])?;
    let content = dest.add_object(Stream::new(Dictionary::new(), content));
    Ok(dictionary! {
        "Type" => "Page",
        "MediaBox" => reals(&[0., 0., w, h]),
        "Contents" => content,
        "Resources" => dictionary! { "XObject" => dictionary! { "FwPage" => image } },
    })
}

/// Builds the output: picture pages for `pictured`, copies of the rest.
fn assemble(
    dest: &mut Document,
    source: &mut Document,
    pages: &[ObjectId],
    frames: &[Frame],
    pictured: &mut BTreeMap<usize, Option<Picture>>,
    cancel: &Cancellation,
) -> Result<Vec<ObjectId>, Error> {
    let root = dest.new_object_id();
    let mut map = HashMap::new();
    let mut done = HashSet::new();
    let mut kids = Vec::with_capacity(pages.len());
    for (index, &id) in pages.iter().enumerate() {
        cancel.check()?;
        let mut page = if let Some(picture) = pictured.get_mut(&index) {
            let picture = picture.take().ok_or(Error::InvalidOutput)?;
            picture_page(dest, &frames[index], picture)?
        } else {
            match trimmed(source, id, &mut done) {
                Some(dict) => {
                    let mut out = Dictionary::new();
                    for (key, value) in dict.iter() {
                        out.set(key.clone(), copy(dest, source, value, &mut map, 0)?);
                    }
                    out
                }
                // Filled in as a picture on the second pass.
                None => Dictionary::new(),
            }
        };
        page.set("Parent", root);
        kids.push(dest.add_object(page));
    }
    dest.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids.iter().map(|&k| Object::Reference(k)).collect::<Vec<_>>(),
        }),
    );
    let catalog = dest.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    dest.trailer.set("Root", catalog);
    Ok(kids)
}

fn serialise(doc: &mut Document) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| Error::Pdf(e.to_string()))?;
    Ok(bytes)
}

fn open(bytes: Vec<u8>) -> Result<Pdf, Error> {
    Pdf::new(bytes).map_err(|_| Error::InvalidInput("This PDF can't be drawn.".into()))
}

fn differs(a: &Picture, b: &Picture) -> bool {
    a.width != b.width
        || a.height != b.height
        || a.rgb
            .iter()
            .zip(&b.rgb)
            .filter(|(a, b)| a.abs_diff(**b) > 24)
            .count()
            > 0
}

pub(super) fn apply(
    mut doc: Document,
    settings: &Settings,
    warnings: &mut Vec<String>,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<Document, Error> {
    if settings.areas.is_empty() || settings.areas.len() > MAX_AREAS {
        return Err(options_error("Mark 1 to 2000 areas."));
    }
    if !(100..=300).contains(&settings.dpi) {
        return Err(options_error("Redaction resolution is 100 to 300."));
    }
    let count = doc.get_pages().len();
    for area in settings.areas {
        area.rect.validate()?;
        if area.page == 0 || area.page as usize > count {
            return Err(options_error("A page number is outside this PDF."));
        }
    }
    // Fields and annotations become part of what is drawn.
    forms::ensure_appearances(&mut doc)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let frames: Vec<Frame> = pages.iter().map(|&id| Frame::of(&doc, id)).collect();
    let layered = doc.catalog().is_ok_and(|c| c.has(b"OCProperties"));
    let mut marked: HashSet<usize> = settings.areas.iter().map(|a| a.page as usize - 1).collect();
    if settings.every_page || layered {
        if layered && !settings.every_page {
            warnings.push("This PDF uses layers, so every page was turned into a picture.".into());
        }
        marked.extend(0..count);
    }
    let original = open(serialise(&mut doc.clone())?)?;
    // Unmarked pages keep what was visible on them as ordinary content.
    let mut flat = doc.clone();
    for (index, &id) in pages.iter().enumerate() {
        if !marked.contains(&index) {
            forms::flatten_page(&mut flat, id, false)?;
        }
    }
    flat.catalog_mut()
        .map_err(|_| Error::InvalidOutput)?
        .remove(b"AcroForm");
    let cache = RenderCache::new();
    let scale = f32::from(settings.dpi) / 72.;
    let picture = |index: usize| -> Result<Picture, Error> {
        let mut picture = draw(&original, &cache, index, scale)?;
        for area in settings.areas {
            if area.page as usize - 1 == index {
                paint(&mut picture, &area.rect, settings.color);
            }
        }
        Ok(picture)
    };
    let mut forced = marked.clone();
    // A first pass finds unmarked pages that would change when copied; the
    // second builds the output with those as pictures too.
    for pass in 0..3 {
        if forced.len() > MAX_PICTURE_PAGES {
            return Err(Error::InvalidOptions(format!(
                "Redaction can rebuild up to {MAX_PICTURE_PAGES} pages at a time."
            )));
        }
        let mut pictured = BTreeMap::new();
        let mut bytes_used = 0u64;
        for (done, &index) in forced.iter().enumerate() {
            cancel.check()?;
            progress(PdfToolProgress {
                stage: "drawing".into(),
                completed: done,
                total: forced.len(),
            });
            let image = picture(index)?;
            bytes_used += image.rgb.len() as u64;
            if bytes_used > crate::MAX_DECODE_BYTES {
                return Err(Error::TooLarge);
            }
            pictured.insert(index, Some(image));
        }
        let mut dest = Document::with_version("1.7");
        assemble(
            &mut dest,
            &mut flat.clone(),
            &pages,
            &frames,
            &mut pictured,
            cancel,
        )?;
        if forced.len() == count {
            return Ok(dest);
        }
        let copied = open(serialise(&mut dest.clone())?)?;
        let copy_cache = RenderCache::new();
        let mut changed = false;
        for index in (0..count)
            .filter(|i| !forced.contains(i))
            .collect::<Vec<_>>()
        {
            cancel.check()?;
            let before = draw(&original, &cache, index, 1.)?;
            let after = draw(&copied, &copy_cache, index, 1.);
            if after.is_ok_and(|after| !differs(&before, &after)) {
                continue;
            }
            forced.insert(index);
            changed = true;
        }
        if !changed {
            let extra = forced.len() - marked.len();
            if extra > 0 {
                warnings.push(format!(
                    "{extra} unmarked page(s) were also turned into pictures to keep their appearance."
                ));
            }
            warnings.push(
                "Marked pages are now pictures. Bookmarks, links, notes, form fields, attachments and document details were removed. Check the result, including other pages for the same information."
                    .into(),
            );
            return Ok(dest);
        }
        if pass == 2 {
            break;
        }
    }
    Err(Error::InvalidOutput)
}

/// Checks the saved file carries nothing beyond pages.
pub(super) fn verify(doc: &Document) -> Result<(), Error> {
    let catalog = doc.catalog().map_err(|_| Error::InvalidOutput)?;
    let extras = doc.trailer.has(b"Info")
        || doc.trailer.has(b"Prev")
        || catalog.iter().any(|(k, _)| k != b"Type" && k != b"Pages");
    let annotated = doc.objects.values().any(|o| {
        let dict = match o {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => return false,
        };
        dict.has(b"Annots") || DESCRIBING.iter().any(|k| dict.has(k))
    });
    if extras || annotated {
        return Err(Error::InvalidOutput);
    }
    Ok(())
}
