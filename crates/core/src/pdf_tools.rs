//! PDF page tools: inspect, organise (merge, reorder, rotate, delete and
//! extract pages) and split.
//!
//! Sources are read once under a size limit and never modified. Each output is
//! rebuilt from only the pages it keeps, reloaded and checked page by page, and
//! then committed without replacing any existing file. Protected documents
//! open only with a password the user supplies; their outputs are written
//! without protection unless new protection is requested.
use crate::{Cancellation, Error, codec, naming, output, pdf_page_labels};
use lopdf::{Dictionary, Document, LoadOptions, Object, ObjectId, SaveOptions, dictionary};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::OsString,
    fs::{Metadata, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// The largest PDF opened on this computer: 1 GiB, or a quarter of the memory
/// when that is more, because its objects are held beside the file itself.
pub fn max_pdf_bytes() -> u64 {
    (crate::decode_bytes() / 2).min(u32::MAX.into())
}
/// The most one job may read, over all its PDFs.
pub fn max_pdf_total_bytes() -> u64 {
    crate::decode_bytes().max(4 << 30)
}
pub const MAX_PDF_PAGES: usize = 50_000;
pub const MAX_PDF_INPUTS: usize = 1000;
const MAX_RUNS: usize = 100_000;
const MAX_SPLIT_PARTS: usize = 50_000;
const MAX_DEPTH: usize = 256;
const MAX_TEXT: usize = 2000;
/// Page attributes a page may inherit from its ancestors in the page tree.
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfToolOperation {
    PdfInspect,
    PdfOrganize,
    PdfSplit,
    /// Renders pages to small JPEG pictures for previews; writes nothing.
    PdfRender,
    /// Saves pages as PNG or JPEG images.
    PdfToImages,
}

/// Consecutive pages of one source as `[source, first, last, rotate]`: pages are
/// 1-based and inclusive; `rotate` adds 0, 90, 180 or 270 degrees clockwise.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfPageRun(pub u16, pub u32, pub u32, pub u16);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfSplit {
    EveryPage,
    Every {
        pages: u32,
    },
    /// 1-based inclusive `[first, last]` ranges, one output file each.
    Ranges {
        ranges: Vec<[u32; 2]>,
    },
    /// One file per top-level bookmark, named after it.
    Bookmarks,
    /// As many whole pages per file as stay under this size.
    MaxSize {
        bytes: u64,
    },
}

/// An empty page added while organising.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfBlankPage {
    /// 0-based position in the finished document.
    pub at: u32,
    /// Points, 36 to 14400.
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfMetadataEdit {
    #[default]
    Keep,
    /// Removes the document information dictionary and XMP metadata.
    Remove,
    /// Replaces document information; empty fields are left out.
    Set {
        #[serde(default)]
        title: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        subject: String,
        #[serde(default)]
        keywords: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PdfWriteOptions {
    pub metadata: PdfMetadataEdit,
    /// Lossless: compresses uncompressed streams and packs objects into
    /// object streams. Fonts are never re-encoded.
    pub compress: bool,
    /// Lossless and slower: keeps identical streams once and deflates again
    /// what was deflated weakly.
    pub repack: bool,
    /// Saves nothing unless the result is smaller than what went in.
    pub smaller_only: bool,
    /// Lossy: re-saves photos as JPEG at this quality, and reduces very large
    /// ones. `None` leaves every picture exactly as it is.
    pub images: Option<PdfImageQuality>,
    /// Protects the output with a password. `None` writes it unprotected.
    pub protect: Option<PdfProtection>,
    /// Page numbers or a text watermark drawn on every output page.
    pub stamp: Option<crate::pdf_stamp::PdfStamp>,
    /// Keeps bookmarks to the pages in the output (on by default).
    pub bookmarks: bool,
    /// Adds a bookmark per source file, holding that file's own bookmarks.
    pub bookmark_per_file: bool,
    /// Output file name without extension. Defaults to the first source's
    /// name with `-edited`, `-merged` or `-split`.
    pub name: Option<String>,
}
impl Default for PdfWriteOptions {
    fn default() -> Self {
        Self {
            metadata: PdfMetadataEdit::Keep,
            compress: true,
            repack: false,
            smaller_only: false,
            images: None,
            protect: None,
            stamp: None,
            bookmarks: true,
            bookmark_per_file: false,
            name: None,
        }
    }
}

/// How pictures inside a PDF are re-saved.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PdfImageQuality {
    /// JPEG quality, 20 to 95.
    pub quality: u8,
    /// Longest side in pixels; larger pictures are scaled down. 256 to 10000.
    pub max_edge: u32,
}

/// AES-256 protection for a written PDF.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PdfProtection {
    /// Needed to open the file.
    pub password: String,
    /// When set, viewers may allow printing and copying but not editing
    /// unless this owner password is given. Defaults to the open password.
    #[serde(default)]
    pub owner_password: Option<String>,
    /// Allow printing.
    #[serde(default = "yes")]
    pub print: bool,
    /// Allow copying text and pictures.
    #[serde(default = "yes")]
    pub copy: bool,
    /// Allow editing: changing the contents, adding comments, filling forms and
    /// rearranging pages. Off by default, as before.
    #[serde(default)]
    pub edit: bool,
}
fn yes() -> bool {
    true
}
impl std::fmt::Debug for PdfProtection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfProtection")
            .field("print", &self.print)
            .field("copy", &self.copy)
            .field("edit", &self.edit)
            .finish_non_exhaustive()
    }
}

/// Pages saved as image files.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PdfImageExport {
    /// `png` or `jpeg`.
    pub format: String,
    /// Pixels per inch, 36 to 600.
    pub dpi: u16,
    /// JPEG quality, 30 to 100; ignored for PNG.
    #[serde(default = "default_export_quality")]
    pub quality: u8,
    /// 1-based inclusive `[first, last]` ranges; empty for every page.
    #[serde(default)]
    pub pages: Vec<[u32; 2]>,
}
fn default_export_quality() -> u8 {
    90
}

/// Pages to render for previews.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PdfRenderPages {
    /// 1-based page numbers, at most 64.
    pub pages: Vec<u32>,
    /// Longest side of each picture in pixels, 32 to 2048.
    pub max_edge: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfToolRequest {
    pub protocol: u8,
    pub operation: PdfToolOperation,
    pub inputs: Vec<PathBuf>,
    #[serde(default)]
    pub pages: Vec<PdfPageRun>,
    /// Empty pages to add, in the order they appear.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blanks: Vec<PdfBlankPage>,
    #[serde(default)]
    pub split: Option<PdfSplit>,
    #[serde(default)]
    pub options: PdfWriteOptions,
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    /// Passwords for protected inputs, in input order; empty for none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passwords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render: Option<PdfRenderPages>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<PdfImageExport>,
}
impl PdfToolRequest {
    /// A request with no pages, split, render or passwords.
    pub fn new(operation: PdfToolOperation, inputs: Vec<PathBuf>) -> Self {
        Self {
            protocol: 1,
            operation,
            inputs,
            pages: Vec::new(),
            blanks: Vec::new(),
            split: None,
            options: PdfWriteOptions::default(),
            output_dir: None,
            passwords: Vec::new(),
            render: None,
            export: None,
        }
    }
    fn password(&self, index: usize) -> Option<&str> {
        self.passwords
            .get(index)
            .map(String::as_str)
            .filter(|p| !p.is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfDocumentInfo {
    pub pages: u32,
    pub version: String,
    pub bytes: u64,
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub xmp: bool,
    pub outlines: bool,
    pub forms: bool,
    pub tagged: bool,
    /// The file is password-protected and was opened with a password.
    #[serde(default)]
    pub protected: bool,
    /// Pages with links or other annotations.
    #[serde(default)]
    pub links: bool,
    /// Explicit PDF navigation labels by source page, empty for ordinary numbering.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<Option<String>>,
    /// Visible `[width, height, rotate]` per page, in points before rotation.
    pub sizes: Vec<(f32, f32, u16)>,
    /// Title and first page of each part a split by bookmarks makes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<(String, u32)>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfInspection {
    pub documents: Vec<PdfDocumentInfo>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfToolCompleted {
    pub output: PathBuf,
    pub files: u32,
    pub pages: u32,
    pub bytes: u64,
    pub directory: bool,
    /// Size of the sources the output was made from.
    #[serde(default)]
    pub source_bytes: u64,
    /// Pictures re-saved by lossy compression.
    #[serde(default)]
    pub images_recompressed: u32,
    /// What a rebuilt document could not carry over, and what it renamed.
    #[serde(default)]
    pub notes: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfToolProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
}

fn unreadable() -> Error {
    Error::InvalidInput("This file isn't a readable PDF.".into())
}
pub(crate) fn options_error(message: &str) -> Error {
    Error::InvalidOptions(message.into())
}

struct Source {
    path: PathBuf,
    before: Metadata,
    bytes: u64,
    doc: Document,
    pages: Vec<ObjectId>,
    protected: bool,
}

/// Reads a regular PDF file under the size limits, unchanged on disk.
pub(crate) fn read_pdf(
    path: &Path,
    budget: &mut u64,
    cancel: &Cancellation,
) -> Result<(PathBuf, Metadata, Vec<u8>), Error> {
    cancel.check()?;
    let path = path.canonicalize()?;
    let mut file = crate::open_regular(&path)?;
    let before = file.metadata()?;
    let size = before.len();
    if size > max_pdf_bytes() || size > *budget {
        return Err(Error::InvalidInput(format!(
            "On this computer each PDF can be up to {} GB, and one task up to {} GB in total.",
            max_pdf_bytes().div_ceil(1 << 30),
            max_pdf_total_bytes() >> 30
        )));
    }
    *budget -= size;
    let mut bytes = Vec::with_capacity(size as usize);
    Read::by_ref(&mut file)
        .take(size + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != size {
        return Err(Error::InputChanged);
    }
    let head = &bytes[..bytes.len().min(1024)];
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(unreadable());
    }
    Ok((path, before, bytes))
}

fn password_error(supplied: bool) -> Error {
    Error::PasswordRequired(if supplied {
        "That password doesn't open this PDF.".into()
    } else {
        "This PDF is protected. Enter its password to open it.".into()
    })
}

/// Parses a PDF, unlocking it with `password` when it is protected. Files
/// protected only against editing open with an empty password.
pub(crate) fn parse(bytes: &[u8], password: Option<&str>) -> Result<(Document, bool), Error> {
    let doc = Document::load_mem(bytes).map_err(|_| unreadable())?;
    if !doc.is_encrypted() && !doc.was_encrypted() {
        return Ok((doc, false));
    }
    let open = |password: &str| {
        Document::load_mem_with_options(bytes, LoadOptions::with_password(password))
    };
    let doc = match open("") {
        Ok(doc) => doc,
        Err(lopdf::Error::InvalidPassword) => match password {
            Some(password) => open(password).map_err(|e| match e {
                lopdf::Error::InvalidPassword => password_error(true),
                _ => unreadable(),
            })?,
            None => return Err(password_error(false)),
        },
        Err(_) => return Err(unreadable()),
    };
    if doc.is_encrypted() {
        return Err(Error::InvalidInput(
            "This PDF uses a kind of protection Filewirl can't open.".into(),
        ));
    }
    Ok((doc, true))
}

/// Reads a regular file under the per-file and per-task limits and parses it.
fn load(
    path: &Path,
    password: Option<&str>,
    budget: &mut u64,
    cancel: &Cancellation,
) -> Result<Source, Error> {
    let (path, before, bytes) = read_pdf(path, budget, cancel)?;
    let size = bytes.len() as u64;
    cancel.check()?;
    let (mut doc, protected) = parse(&bytes, password)?;
    // Outputs are written without the old protection.
    doc.encryption_state = None;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if pages.is_empty() {
        return Err(Error::InvalidInput("This PDF has no pages.".into()));
    }
    if pages.len() > MAX_PDF_PAGES {
        return Err(Error::InvalidInput(format!(
            "PDFs can have up to {MAX_PDF_PAGES} pages."
        )));
    }
    Ok(Source {
        path,
        before,
        bytes: size,
        doc,
        pages,
        protected,
    })
}

/// A page dictionary with inherited attributes copied onto it and no parent,
/// so it can be placed in a new page tree without changing how it looks.
fn page_dict(doc: &Document, id: ObjectId) -> Result<Dictionary, Error> {
    let mut page = doc.get_dictionary(id).map_err(|_| unreadable())?.clone();
    let mut parent = page.get(b"Parent").and_then(Object::as_reference).ok();
    let mut seen = HashSet::new();
    while let Some(id) = parent {
        if !seen.insert(id) || seen.len() > 64 {
            break;
        }
        let Ok(node) = doc.get_dictionary(id) else {
            break;
        };
        for key in INHERITED {
            if !page.has(key)
                && let Ok(value) = node.get(key)
            {
                page.set(key, value.clone());
            }
        }
        parent = node.get(b"Parent").and_then(Object::as_reference).ok();
    }
    if !page.has(b"MediaBox") {
        // US Letter is the reader default for a missing media box.
        page.set("MediaBox", letter());
    }
    if !page.has(b"Resources") {
        page.set("Resources", Dictionary::new());
    }
    page.remove(b"Parent");
    Ok(page)
}
fn letter() -> Vec<Object> {
    vec![0.into(), 0.into(), 612.into(), 792.into()]
}

fn rotation(doc: &Document, page: &Dictionary) -> u16 {
    page.get(b"Rotate")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_float().ok())
        .map(|r| ((r as i64).rem_euclid(360) / 90 * 90) as u16)
        .unwrap_or(0)
}

/// Visible page size in points: the crop box, else the media box.
fn page_size(doc: &Document, page: &Dictionary) -> (f32, f32) {
    let rect = |key: &[u8]| -> Option<[f32; 4]> {
        let (_, value) = doc.dereference(page.get(key).ok()?).ok()?;
        let values = value.as_array().ok()?;
        if values.len() != 4 {
            return None;
        }
        let mut rect = [0f32; 4];
        for (slot, value) in rect.iter_mut().zip(values) {
            *slot = doc.dereference(value).ok()?.1.as_float().ok()?;
        }
        rect.iter().all(|v| v.is_finite()).then_some(rect)
    };
    let [x0, y0, x1, y1] = rect(b"CropBox")
        .or_else(|| rect(b"MediaBox"))
        .unwrap_or([0., 0., 612., 792.]);
    let round = |v: f32| (v.abs() * 10.).round() / 10.;
    (round(x1 - x0), round(y1 - y0))
}

fn decode_text(bytes: &[u8]) -> String {
    let text = if let Some(utf16) = bytes.strip_prefix(&[0xfe, 0xff]) {
        let units: Vec<u16> = utf16
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_be_bytes(pair))
            .collect();
        String::from_utf16_lossy(&units)
    } else if let Some(utf8) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        String::from_utf8_lossy(utf8).into_owned()
    } else {
        // PDFDocEncoding matches Latin-1 for printable text.
        bytes.iter().map(|&b| b as char).collect()
    };
    text.chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(MAX_TEXT)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn info_dict(doc: &Document) -> Option<&Dictionary> {
    let info = doc.trailer.get(b"Info").ok()?;
    doc.dereference(info).ok()?.1.as_dict().ok()
}
fn info_text(doc: &Document, key: &[u8]) -> Option<String> {
    let value = info_dict(doc)?.get(key).ok()?;
    let text = decode_text(doc.dereference(value).ok()?.1.as_str().ok()?);
    (!text.is_empty()).then_some(text)
}

fn describe(source: &Source) -> PdfDocumentInfo {
    let doc = &source.doc;
    let catalog = doc.catalog().ok();
    let has = |key: &[u8]| catalog.is_some_and(|c| c.has(key));
    let marked = catalog
        .and_then(|c| c.get(b"MarkInfo").ok())
        .and_then(|m| doc.dereference(m).ok())
        .and_then(|(_, m)| m.as_dict().ok())
        .and_then(|m| m.get(b"Marked").ok())
        .and_then(|m| m.as_bool().ok())
        .unwrap_or(false);
    let sizes = source
        .pages
        .iter()
        .map(|&id| match page_dict(doc, id) {
            Ok(page) => {
                let (w, h) = page_size(doc, &page);
                (w, h, rotation(doc, &page))
            }
            Err(_) => (612., 792., 0),
        })
        .collect();
    PdfDocumentInfo {
        pages: source.pages.len() as u32,
        version: doc.version.chars().take(8).collect(),
        bytes: source.bytes,
        title: info_text(doc, b"Title"),
        author: info_text(doc, b"Author"),
        subject: info_text(doc, b"Subject"),
        keywords: info_text(doc, b"Keywords"),
        creator: info_text(doc, b"Creator"),
        producer: info_text(doc, b"Producer"),
        xmp: has(b"Metadata"),
        outlines: has(b"Outlines"),
        forms: has(b"AcroForm"),
        tagged: marked || has(b"StructTreeRoot"),
        protected: source.protected,
        links: source
            .pages
            .iter()
            .any(|&id| doc.get_dictionary(id).is_ok_and(|page| page.has(b"Annots"))),
        labels: pdf_page_labels::display(doc, source.pages.len()),
        sizes,
        chapters: crate::pdf_carry::chapters(doc, &source.pages)
            .into_iter()
            .map(|(title, page)| (title, page as u32 + 1))
            .collect(),
    }
}

fn check_inputs(request: &PdfToolRequest) -> Result<(), Error> {
    if request.protocol != 1 {
        return Err(options_error("Unsupported operation protocol."));
    }
    if request.inputs.is_empty() {
        return Err(options_error("Choose at least one PDF."));
    }
    if request.inputs.len() > MAX_PDF_INPUTS {
        return Err(Error::InvalidOptions(format!(
            "Choose up to {MAX_PDF_INPUTS} PDFs at a time."
        )));
    }
    Ok(())
}

fn load_all(
    request: &PdfToolRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<Vec<Source>, Error> {
    let mut budget = max_pdf_total_bytes();
    let total = request.inputs.len();
    let mut sources = Vec::with_capacity(total);
    for (index, path) in request.inputs.iter().enumerate() {
        progress(PdfToolProgress {
            stage: "reading".into(),
            completed: index,
            total,
        });
        sources.push(load(path, request.password(index), &mut budget, cancel)?);
    }
    Ok(sources)
}

/// Reports page counts, sizes and document details without writing anything.
pub fn inspect_pdfs(
    request: &PdfToolRequest,
    cancel: &Cancellation,
) -> Result<PdfInspection, Error> {
    check_inputs(request)?;
    if request.operation != PdfToolOperation::PdfInspect {
        return Err(options_error("Expected a PDF inspection request."));
    }
    let mut budget = max_pdf_total_bytes();
    let mut pages = 0;
    let mut documents = Vec::with_capacity(request.inputs.len());
    for (index, path) in request.inputs.iter().enumerate() {
        let source = load(path, request.password(index), &mut budget, cancel)?;
        pages += source.pages.len();
        if pages > MAX_PDF_PAGES {
            return Err(Error::InvalidInput(format!(
                "Choose PDFs with up to {MAX_PDF_PAGES} pages in total."
            )));
        }
        documents.push(describe(&source));
    }
    Ok(PdfInspection { documents })
}

/// One output page: source index, page index (0-based) and added rotation.
type Pick = (usize, usize, u16);

fn expand_runs(runs: &[PdfPageRun], sources: &[Source]) -> Result<Vec<Pick>, Error> {
    if runs.is_empty() {
        return Err(options_error("Keep at least one page."));
    }
    if runs.len() > MAX_RUNS {
        return Err(options_error("This page order is too fragmented to save."));
    }
    let mut picks = Vec::new();
    for &PdfPageRun(source, first, last, rotate) in runs {
        let source = source as usize;
        let count = sources
            .get(source)
            .ok_or_else(|| options_error("A page refers to a PDF that isn't selected."))?
            .pages
            .len() as u32;
        if first > last && first <= count && last > 0 {
            return Err(options_error(
                "A page range runs from the lower page to the higher one, such as 2-4. To reverse pages, list them in the order you want.",
            ));
        }
        if first == 0 || first > last || last > count {
            return Err(options_error("A page number is outside its PDF."));
        }
        if !matches!(rotate, 0 | 90 | 180 | 270) {
            return Err(options_error("Pages rotate in steps of 90 degrees."));
        }
        if picks.len() + (last - first + 1) as usize > MAX_PDF_PAGES {
            return Err(Error::InvalidOptions(format!(
                "A PDF can have up to {MAX_PDF_PAGES} pages."
            )));
        }
        picks.extend((first..=last).map(|page| (source, page as usize - 1, rotate)));
    }
    Ok(picks)
}

fn references(object: &Object, out: &mut Vec<ObjectId>, depth: usize) -> Result<(), Error> {
    if depth > MAX_DEPTH {
        return Err(unreadable());
    }
    match object {
        Object::Reference(id) => out.push(*id),
        Object::Array(items) => {
            for item in items {
                references(item, out, depth + 1)?;
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter() {
                references(value, out, depth + 1)?;
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                references(value, out, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Rewrites references through `map`; anything not copied becomes null.
fn remap(
    object: &mut Object,
    map: &HashMap<ObjectId, ObjectId>,
    depth: usize,
) -> Result<(), Error> {
    if depth > MAX_DEPTH {
        return Err(unreadable());
    }
    match object {
        Object::Reference(id) => {
            *object = map
                .get(id)
                .map_or(Object::Null, |id| Object::Reference(*id));
        }
        Object::Array(items) => {
            for item in items {
                remap(item, map, depth + 1)?;
            }
        }
        Object::Dictionary(dict) => {
            for (_, value) in dict.iter_mut() {
                remap(value, map, depth + 1)?;
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter_mut() {
                remap(value, map, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Drops the pictures and drawings a page lists but never draws. Many PDFs
/// share one list between all pages, so without this an extracted page would
/// carry the pictures of the pages left out. When anything that could name one
/// can't be read with certainty, the whole list stays.
fn drop_unused_drawings(doc: &Document, page: &mut Dictionary) {
    let Some(resources) = page
        .get(b"Resources")
        .and_then(|r| doc.dereference(r))
        .and_then(|(_, r)| r.as_dict())
        .ok()
        .cloned()
    else {
        return;
    };
    let Some(drawings) = resources
        .get(b"XObject")
        .and_then(|x| doc.dereference(x))
        .and_then(|(_, x)| x.as_dict())
        .ok()
    else {
        return;
    };
    let Some(content) = content_naming_drawings(doc, page, &resources, drawings) else {
        return;
    };
    let used = names(&content);
    let mut kept = drawings.clone();
    for (name, _) in drawings.iter() {
        // Names with other characters can only be written escaped.
        let plain = name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+*".contains(b));
        if plain && !used.contains(name.as_slice()) {
            kept.remove(name);
        }
    }
    if kept.len() < drawings.len() {
        let mut resources = resources;
        resources.set("XObject", kept);
        page.set("Resources", resources);
    }
}

/// Every `/Name` in page content.
fn names(content: &[u8]) -> HashSet<&[u8]> {
    content
        .split(|b| b.is_ascii_whitespace() || b"\0()<>[]{}%".contains(b))
        .flat_map(|word| word.split(|&b| b == b'/').skip(1))
        .collect()
}

/// Everything that can draw from a page's own list: its content, and any
/// drawing, annotation or glyph that has no list of its own.
fn content_naming_drawings(
    doc: &Document,
    page: &Dictionary,
    resources: &Dictionary,
    drawings: &Dictionary,
) -> Option<Vec<u8>> {
    let mut text = Vec::new();
    let read = |object: &Object| -> Option<Vec<u8>> {
        let stream = doc.dereference(object).ok()?.1.as_stream().ok()?;
        let mut bytes = if stream.dict.has(b"Filter") {
            stream.decompressed_content_with_limit(64 << 20).ok()?
        } else {
            stream.content.clone()
        };
        bytes.push(b'\n');
        Some(bytes)
    };
    if let Ok(contents) = page.get(b"Contents") {
        match doc.dereference(contents).ok()?.1 {
            Object::Array(parts) => {
                for part in parts {
                    text.extend(read(part)?);
                }
            }
            Object::Null => {}
            _ => text.extend(read(contents)?),
        }
    }
    let bare = |object: &Object| {
        doc.dereference(object)
            .ok()
            .and_then(|(_, o)| o.as_stream().ok())
            .is_some_and(|s| !s.dict.has(b"Resources"))
    };
    let is_form = |object: &Object| {
        doc.dereference(object)
            .ok()
            .and_then(|(_, o)| o.as_stream().ok())
            .is_some_and(|s| {
                s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(&b"Form"[..])
            })
    };
    let dict = |object: &Object| -> Option<Dictionary> {
        doc.dereference(object).ok()?.1.as_dict().ok().cloned()
    };
    let annotations = page
        .get(b"Annots")
        .and_then(|a| doc.dereference(a))
        .and_then(|(_, a)| a.as_array())
        .cloned()
        .unwrap_or_default();
    for annotation in &annotations {
        let Some(looks) = dict(annotation).and_then(|a| dict(a.get(b"AP").ok()?)) else {
            continue;
        };
        for (_, look) in looks.iter() {
            if bare(look) {
                text.extend(read(look)?);
            } else if let Some(states) = dict(look) {
                for (_, state) in states.iter().filter(|(_, s)| bare(s)) {
                    text.extend(read(state)?);
                }
            }
        }
    }
    let fonts = resources.get(b"Font").ok().and_then(dict);
    for (_, font) in fonts.iter().flat_map(|f| f.iter()) {
        let Some(font) = dict(font) else { continue };
        if font.get(b"Subtype").and_then(Object::as_name).ok() == Some(&b"Type3"[..])
            && !font.has(b"Resources")
        {
            let glyphs = font.get(b"CharProcs").ok().and_then(dict)?;
            for (_, glyph) in glyphs.iter() {
                text.extend(read(glyph)?);
            }
        }
    }
    // Forms with no list of their own draw from this one, once they are drawn.
    let mut waiting: Vec<_> = drawings
        .iter()
        .filter(|(_, drawing)| is_form(drawing) && bare(drawing))
        .collect();
    loop {
        let used = names(&text);
        let (drawn, rest): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .partition(|(name, _)| used.contains(name.as_slice()));
        if drawn.is_empty() {
            break;
        }
        for (_, form) in drawn {
            text.extend(read(form)?);
        }
        waiting = rest;
    }
    // Names may be written with #xx escapes; then any of them could be meant.
    if names(&text).iter().any(|name| name.contains(&b'#')) {
        return None;
    }
    Some(text)
}

/// Page index to output page, and every copied object's new id.
type Imported = (HashMap<usize, ObjectId>, HashMap<ObjectId, ObjectId>);

/// Copies the chosen pages of one source, and everything they use, into `dest`.
/// References to pages that are not copied (for example links) become null,
/// so dropped pages and their content never come along.
fn import_pages(
    dest: &mut Document,
    source: &Source,
    used: &BTreeSet<usize>,
    cancel: &Cancellation,
) -> Result<Imported, Error> {
    let doc = &source.doc;
    let all_pages: HashSet<ObjectId> = source.pages.iter().copied().collect();
    let mut map = HashMap::new();
    let mut pages = HashMap::new();
    let mut result = HashMap::new();
    let mut stack = Vec::new();
    for &index in used {
        let id = source.pages[index];
        let new = *map.entry(id).or_insert_with(|| dest.new_object_id());
        if let std::collections::hash_map::Entry::Vacant(slot) = pages.entry(id) {
            let mut page = page_dict(doc, id)?;
            drop_unused_drawings(doc, &mut page);
            slot.insert(Object::Dictionary(page));
            stack.push(id);
        }
        result.insert(index, new);
    }
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if seen.len() % 512 == 0 {
            cancel.check()?;
        }
        let Some(object) = pages.get(&id).or_else(|| doc.objects.get(&id)) else {
            continue;
        };
        order.push(id);
        found.clear();
        references(object, &mut found, 0)?;
        for &target in &found {
            if map.contains_key(&target) {
                if !seen.contains(&target) {
                    stack.push(target);
                }
                continue;
            }
            if all_pages.contains(&target) {
                continue;
            }
            let Some(object) = doc.objects.get(&target) else {
                continue;
            };
            // Never pull in another document root or page tree.
            if matches!(object.type_name(), Ok(b"Catalog" | b"Pages")) {
                continue;
            }
            map.insert(target, dest.new_object_id());
            stack.push(target);
        }
    }
    for id in order {
        let mut object = match pages.remove(&id) {
            Some(object) => object,
            None => doc.objects[&id].clone(),
        };
        remap(&mut object, &map, 0)?;
        dest.objects.insert(map[&id], object);
    }
    Ok((result, map))
}

fn set_rotation(dest: &mut Document, id: ObjectId, degrees: u16) -> Result<(), Error> {
    let page = dest
        .get_object_mut(id)
        .and_then(Object::as_dict_mut)
        .map_err(|_| Error::InvalidOutput)?;
    page.set("Rotate", i64::from(degrees));
    Ok(())
}

fn copy_info(dest: &mut Dictionary, source: &Document) {
    let Some(info) = info_dict(source) else {
        return;
    };
    for key in [
        &b"Title"[..],
        b"Author",
        b"Subject",
        b"Keywords",
        b"Creator",
        b"Producer",
        b"CreationDate",
        b"ModDate",
    ] {
        if let Ok(value) = info.get(key)
            && let Ok((_, Object::String(bytes, format))) = source.dereference(value)
        {
            dest.set(key, Object::String(bytes.clone(), *format));
        }
    }
}

fn set_metadata(doc: &mut Document, edit: &PdfMetadataEdit) -> Result<(), Error> {
    match edit {
        PdfMetadataEdit::Keep => {}
        PdfMetadataEdit::Remove => {
            doc.trailer.remove(b"Info");
            if let Ok(catalog) = doc.catalog_mut() {
                catalog.remove(b"Metadata");
            }
        }
        PdfMetadataEdit::Set {
            title,
            author,
            subject,
            keywords,
        } => {
            let mut info = Dictionary::new();
            for (key, value) in [
                ("Title", title),
                ("Author", author),
                ("Subject", subject),
                ("Keywords", keywords),
            ] {
                let value = value.trim();
                if !value.is_empty() {
                    info.set(key, crate::image_pdf::text(value));
                }
            }
            if let Ok(catalog) = doc.catalog_mut() {
                // XMP would contradict the new details, so it is dropped.
                catalog.remove(b"Metadata");
            }
            if info.is_empty() {
                doc.trailer.remove(b"Info");
            } else {
                let id = doc.add_object(info);
                doc.trailer.set("Info", id);
            }
        }
    }
    Ok(())
}

fn validate_metadata(edit: &PdfMetadataEdit) -> Result<(), Error> {
    if let PdfMetadataEdit::Set {
        title,
        author,
        subject,
        keywords,
    } = edit
        && [title, author, subject, keywords]
            .iter()
            .any(|v| v.len() > 4096 || v.chars().any(|c| c.is_control() && c != ' '))
    {
        return Err(options_error(
            "Document details must be plain text up to 4096 bytes each.",
        ));
    }
    Ok(())
}

/// Builds a document from scratch out of the picked pages.
fn assemble(
    sources: &[Source],
    labels: &[pdf_page_labels::Labels<'_>],
    picks: &[Pick],
    options: &PdfWriteOptions,
    cancel: &Cancellation,
) -> Result<(Document, Vec<String>), Error> {
    let mut used = vec![BTreeSet::new(); sources.len()];
    for &(source, page, _) in picks {
        used[source].insert(page);
    }
    let first = picks[0].0;
    let version = if options.compress {
        "1.7".to_owned()
    } else {
        sources[first].doc.version.clone()
    };
    let mut dest = Document::with_version(version);
    let mut imported = Vec::with_capacity(sources.len());
    for (source, used) in sources.iter().zip(&used) {
        imported.push(if used.is_empty() {
            Imported::default()
        } else {
            import_pages(&mut dest, source, used, cancel)?
        });
    }
    let root = dest.new_object_id();
    let mut placed = HashSet::new();
    let mut kids = Vec::with_capacity(picks.len());
    for &(source, page, rotate) in picks {
        let base = imported[source].0[&page];
        let original = rotation(
            &sources[source].doc,
            &page_dict(&sources[source].doc, sources[source].pages[page])?,
        );
        let id = if placed.insert(base) {
            base
        } else {
            // A repeated page shares content and resources with the first
            // copy; annotations stay with the first copy only.
            let mut copy = dest
                .get_dictionary(base)
                .map_err(|_| Error::InvalidOutput)?
                .clone();
            copy.remove(b"Annots");
            dest.add_object(copy)
        };
        set_rotation(&mut dest, id, (original + rotate) % 360)?;
        dest.get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .map_err(|_| Error::InvalidOutput)?
            .set("Parent", root);
        kids.push(Object::Reference(id));
    }
    dest.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => kids.len() as i64,
            "Kids" => kids,
        }),
    );
    let catalog = dest.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    dest.trailer.set("Root", catalog);
    if options.metadata == PdfMetadataEdit::Keep {
        let mut info = Dictionary::new();
        copy_info(&mut info, &sources[first].doc);
        if !info.is_empty() {
            let id = dest.add_object(info);
            dest.trailer.set("Info", id);
        }
    } else {
        set_metadata(&mut dest, &options.metadata)?;
    }
    // Sources in the order they first appear, each with its pages in order.
    let mut order = Vec::new();
    for &(source, _, _) in picks {
        if !order.contains(&source) {
            order.push(source);
        }
    }
    let mut parts: Vec<crate::pdf_carry::Part> = order
        .into_iter()
        .map(|index| {
            let source = &sources[index];
            let (pages, map) = std::mem::take(&mut imported[index]);
            let mut seen = HashSet::new();
            crate::pdf_carry::Part {
                doc: &source.doc,
                name: source
                    .path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                pages: picks
                    .iter()
                    .filter(|p| p.0 == index && seen.insert(p.1))
                    .map(|p| (source.pages[p.1], pages[&p.1]))
                    .collect(),
                map,
            }
        })
        .collect();
    let mut notes = crate::pdf_carry::carry(
        &mut dest,
        &mut parts,
        &crate::pdf_carry::Choices {
            bookmarks: options.bookmarks,
            bookmark_per_file: options.bookmark_per_file,
        },
    );
    carry_labels(&mut dest, labels, picks, &mut notes)?;
    Ok((dest, notes))
}

fn carry_labels(
    dest: &mut Document,
    labels: &[pdf_page_labels::Labels<'_>],
    picks: &[Pick],
    notes: &mut Vec<String>,
) -> Result<(), Error> {
    if pdf_page_labels::carry(dest, labels, picks).map_err(|_| Error::InvalidOutput)? {
        notes.push("Some PDF page labels could not be read.".into());
    }
    Ok(())
}

/// Reorders, rotates or keeps every page of one document in its own file, so
/// bookmarks, forms, tags and attachments stay as they were.
fn rearrange(
    source: &Source,
    picks: &[Pick],
    options: &PdfWriteOptions,
) -> Result<Document, Error> {
    let mut doc = source.doc.clone();
    let root = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| unreadable())?;
    let mut kids = Vec::with_capacity(picks.len());
    for &(_, page, rotate) in picks {
        let id = source.pages[page];
        let mut dict = page_dict(&source.doc, id)?;
        let degrees = (rotation(&source.doc, &dict) + rotate) % 360;
        dict.set("Rotate", i64::from(degrees));
        dict.set("Parent", root);
        doc.objects.insert(id, Object::Dictionary(dict));
        kids.push(Object::Reference(id));
    }
    let mut node = doc.get_dictionary(root).map_err(|_| unreadable())?.clone();
    for key in INHERITED {
        node.remove(key);
    }
    node.remove(b"Parent");
    node.set("Type", "Pages");
    node.set("Count", kids.len() as i64);
    node.set("Kids", kids);
    doc.objects.insert(root, Object::Dictionary(node));
    set_metadata(&mut doc, &options.metadata)?;
    if !options.bookmarks
        && let Ok(catalog) = doc.catalog_mut()
    {
        catalog.remove(b"Outlines");
    }
    doc.prune_objects();
    if options.compress && doc.version.as_str() < "1.5" {
        doc.version = "1.5".into();
    }
    Ok(doc)
}

fn validate_blanks(blanks: &[PdfBlankPage], pages: usize) -> Result<(), Error> {
    if pages + blanks.len() > MAX_PDF_PAGES {
        return Err(Error::InvalidOptions(format!(
            "A PDF can have up to {MAX_PDF_PAGES} pages."
        )));
    }
    let sized = |v: f32| (36.0..=14_400.0).contains(&v);
    if blanks.iter().any(|b| !sized(b.width) || !sized(b.height)) {
        return Err(options_error("A blank page must be 36 to 14400 points."));
    }
    // In order, each no further than the end of the pages placed before it.
    let placed = blanks
        .iter()
        .enumerate()
        .all(|(i, b)| b.at as usize <= pages + i && (i == 0 || blanks[i - 1].at < b.at));
    if !placed {
        return Err(options_error("A blank page is out of place."));
    }
    Ok(())
}

/// Adds empty pages to a document whose page tree is one flat list.
fn insert_blanks(doc: &mut Document, blanks: &[PdfBlankPage]) -> Result<(), Error> {
    let root = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|_| Error::InvalidOutput)?;
    let ids: Vec<ObjectId> = blanks
        .iter()
        .map(|b| {
            doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => root,
                "Resources" => Dictionary::new(),
                "MediaBox" => vec![0.into(), 0.into(), b.width.into(), b.height.into()],
            })
        })
        .collect();
    let node = doc
        .get_object_mut(root)
        .and_then(Object::as_dict_mut)
        .map_err(|_| Error::InvalidOutput)?;
    let mut kids = node
        .get(b"Kids")
        .and_then(Object::as_array)
        .map_err(|_| Error::InvalidOutput)?
        .clone();
    for (blank, id) in blanks.iter().zip(ids) {
        kids.insert(blank.at as usize, Object::Reference(id));
    }
    node.set("Count", kids.len() as i64);
    node.set("Kids", kids);
    Ok(())
}

/// Total size of the sources that contribute pages.
fn used_bytes(sources: &[Source], picks: &[Pick]) -> u64 {
    let used: BTreeSet<usize> = picks.iter().map(|p| p.0).collect();
    used.iter().map(|&i| sources[i].bytes).sum()
}

fn is_whole_document(sources: &[Source], picks: &[Pick]) -> bool {
    let source = picks[0].0;
    let count = sources[source].pages.len();
    let mut seen = vec![false; count];
    picks.len() == count
        && picks
            .iter()
            .all(|&(s, page, _)| s == source && !std::mem::replace(&mut seen[page], true))
}

pub(crate) fn validate_protection(protect: &PdfProtection) -> Result<(), Error> {
    let fine = |p: &str| !p.is_empty() && p.len() <= 127 && !p.chars().any(char::is_control);
    if !fine(&protect.password) || protect.owner_password.as_deref().is_some_and(|p| !fine(p)) {
        return Err(options_error(
            "Use a password of 1 to 127 bytes without control characters.",
        ));
    }
    Ok(())
}

/// Encrypts with AES-256. Without an owner password a random one is used, so
/// the print and copy choices hold for everyone who opens the file.
pub(crate) fn protect(doc: &mut Document, protect: &PdfProtection) -> Result<(), Error> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    let mut key = [0u8; 32];
    let mut random = [0u8; 24];
    getrandom::fill(&mut key).map_err(|_| Error::Pdf("No secure random source.".into()))?;
    getrandom::fill(&mut random).map_err(|_| Error::Pdf("No secure random source.".into()))?;
    let generated: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let owner = protect.owner_password.as_deref().unwrap_or(&generated);
    let mut permissions = Permissions::COPYABLE_FOR_ACCESSIBILITY;
    if protect.print {
        permissions |= Permissions::PRINTABLE | Permissions::PRINTABLE_IN_HIGH_QUALITY;
    }
    if protect.copy {
        permissions |= Permissions::COPYABLE;
    }
    if protect.edit {
        permissions |= Permissions::MODIFIABLE
            | Permissions::ANNOTABLE
            | Permissions::FILLABLE
            | Permissions::ASSEMBLABLE;
    }
    let filter: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: std::collections::BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: owner,
        user_password: &protect.password,
        permissions,
    })
    .map_err(|e| Error::Pdf(e.to_string()))?;
    doc.encrypt(&state).map_err(|e| Error::Pdf(e.to_string()))?;
    if doc.version.as_str() < "1.7" {
        doc.version = "1.7".into();
    }
    Ok(())
}

/// Applies picture compression and protection, then serialises. Returns the
/// bytes and the number of pictures re-saved.
fn save(
    mut doc: Document,
    options: &PdfWriteOptions,
    cancel: &Cancellation,
) -> Result<(Vec<u8>, u32), Error> {
    if let Some(stamp) = &options.stamp
        && crate::pdf_stamp::apply(&mut doc, stamp)? > 0
    {
        return Err(options_error(
            "No font on this computer can draw some of the characters in the watermark or page number. Change the text.",
        ));
    }
    let images = match &options.images {
        Some(quality) => {
            if crate::pdf_images::externalize_inline(&mut doc, cancel)? > 0 {
                // The replaced page contents are no longer referenced.
                doc.prune_objects();
            }
            crate::pdf_images::recompress(&mut doc, quality, cancel)?
        }
        None => 0,
    };
    cancel.check()?;
    if options.compress {
        doc.compress();
    }
    if options.repack {
        crate::pdf_repack::repack(&mut doc, cancel)?;
    }
    let mut bytes = Vec::new();
    if let Some(settings) = &options.protect {
        protect(&mut doc, settings)?;
        doc.save_to(&mut bytes)
            .map_err(|e| Error::Pdf(e.to_string()))?;
        return Ok((bytes, images));
    }
    let result = if options.compress {
        doc.save_with_options(
            &mut bytes,
            SaveOptions::builder()
                .use_object_streams(true)
                .use_xref_streams(true)
                .build(),
        )
    } else {
        doc.save_to(&mut bytes)
    };
    result.map_err(|e| Error::Pdf(e.to_string()))?;
    Ok((bytes, images))
}

/// Expected `[width, height, rotate]` of each output page.
fn expected(sources: &[Source], picks: &[Pick]) -> Result<Vec<(f32, f32, u16)>, Error> {
    picks
        .iter()
        .map(|&(source, page, rotate)| {
            let doc = &sources[source].doc;
            let dict = page_dict(doc, sources[source].pages[page])?;
            let (w, h) = page_size(doc, &dict);
            Ok((w, h, (rotation(doc, &dict) + rotate) % 360))
        })
        .collect()
}

/// Reloads a finished document and checks every page's size and rotation.
fn verify(
    bytes: &[u8],
    expected: &[(f32, f32, u16)],
    options: &PdfWriteOptions,
) -> Result<(), Error> {
    let edit = &options.metadata;
    let doc = match &options.protect {
        Some(p) => Document::load_mem_with_options(bytes, LoadOptions::with_password(&p.password))
            .ok()
            .filter(|d| d.was_encrypted() && !d.is_encrypted()),
        None => Document::load_mem(bytes).ok(),
    }
    .ok_or(Error::InvalidOutput)?;
    let pages = doc.get_pages();
    if pages.len() != expected.len() {
        return Err(Error::InvalidOutput);
    }
    for (id, &(w, h, r)) in pages.values().zip(expected) {
        let page = page_dict(&doc, *id).map_err(|_| Error::InvalidOutput)?;
        let (width, height) = page_size(&doc, &page);
        if rotation(&doc, &page) != r || (width - w).abs() > 0.2 || (height - h).abs() > 0.2 {
            return Err(Error::InvalidOutput);
        }
    }
    match edit {
        PdfMetadataEdit::Keep => {}
        PdfMetadataEdit::Remove => {
            if doc.trailer.has(b"Info") || doc.catalog().is_ok_and(|c| c.has(b"Metadata")) {
                return Err(Error::InvalidOutput);
            }
        }
        PdfMetadataEdit::Set { title, .. } => {
            let title = title.trim();
            if !title.is_empty() && info_text(&doc, b"Title").as_deref() != Some(title) {
                return Err(Error::InvalidOutput);
            }
        }
    }
    Ok(())
}

pub(crate) fn output_stem(
    options: &PdfWriteOptions,
    first: &Path,
    suffix: &str,
) -> Result<OsString, Error> {
    if let Some(name) = &options.name {
        let name = name.trim();
        if !naming::safe_stem(name) || name.starts_with('.') {
            return Err(options_error(
                "Use a file name without folders or reserved characters.",
            ));
        }
        return Ok(name.into());
    }
    let mut stem = first
        .file_stem()
        .ok_or_else(|| Error::InvalidInput("The file needs a name.".into()))?
        .to_os_string();
    stem.push(suffix);
    Ok(stem)
}

pub(crate) fn output_directory(request: &PdfToolRequest, first: &Path) -> Result<PathBuf, Error> {
    let directory = match &request.output_dir {
        Some(directory) => directory.canonicalize()?,
        None => first
            .parent()
            .ok_or_else(|| Error::InvalidInput("The source has no parent folder.".into()))?
            .to_path_buf(),
    };
    if !directory.is_dir() {
        return Err(Error::InvalidInput(
            "Choose an existing output folder.".into(),
        ));
    }
    Ok(directory)
}

fn unchanged(sources: &[Source]) -> Result<(), Error> {
    for source in sources {
        codec::unchanged(&source.path, &source.before)?;
    }
    Ok(())
}

pub(crate) fn split_parts(split: &PdfSplit, count: usize) -> Result<Vec<(usize, usize)>, Error> {
    let parts: Vec<(usize, usize)> = match split {
        PdfSplit::EveryPage => (0..count).map(|p| (p, p)).collect(),
        PdfSplit::Every { pages } => {
            let size = *pages as usize;
            if size == 0 {
                return Err(options_error("Split into parts of at least one page."));
            }
            (0..count)
                .step_by(size)
                .map(|start| (start, (start + size).min(count) - 1))
                .collect()
        }
        PdfSplit::Ranges { ranges } => {
            if ranges.is_empty() {
                return Err(options_error("Add at least one page range."));
            }
            ranges
                .iter()
                .map(|&[first, last]| {
                    if first == 0 || first > last || last as usize > count {
                        Err(options_error("A page range is outside this PDF."))
                    } else {
                        Ok((first as usize - 1, last as usize - 1))
                    }
                })
                .collect::<Result<_, _>>()?
        }
        PdfSplit::Bookmarks | PdfSplit::MaxSize { .. } => {
            return Err(options_error("Choose pages by number here."));
        }
    };
    if parts.len() > MAX_SPLIT_PARTS {
        return Err(Error::InvalidOptions(format!(
            "Split into up to {MAX_SPLIT_PARTS} files at a time."
        )));
    }
    Ok(parts)
}

/// Organises or splits PDFs and commits the verified result without
/// replacing existing files.
pub fn edit_pdfs(
    request: &PdfToolRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<PdfToolCompleted, Error> {
    check_inputs(request)?;
    validate_metadata(&request.options.metadata)?;
    if let Some(quality) = &request.options.images {
        crate::pdf_images::validate(quality)?;
    }
    if let Some(protection) = &request.options.protect {
        validate_protection(protection)?;
    }
    let mut resolved;
    let mut request = request;
    if let Some(stamp) = &request.options.stamp {
        crate::pdf_stamp::validate(stamp)?;
        if let Some(header) = &stamp.header_footer
            && let Some(first) = request.inputs.first()
        {
            let header = crate::pdf_header::resolve(header, first);
            resolved = request.clone();
            if let Some(stamp) = &mut resolved.options.stamp {
                stamp.header_footer = Some(header);
            }
            request = &resolved;
        }
    }
    match request.operation {
        PdfToolOperation::PdfInspect | PdfToolOperation::PdfRender => {
            Err(options_error("This request doesn't write files."))
        }
        PdfToolOperation::PdfOrganize => organize(request, cancel, progress),
        PdfToolOperation::PdfSplit => split(request, cancel, progress),
        PdfToolOperation::PdfToImages => {
            crate::pdf_render::export_images(request, cancel, progress)
        }
    }
}

/// What a person should know when a file that needed its password becomes a
/// copy that does not.
pub const OPENS_WITHOUT_PASSWORD: &str =
    "The new copy opens without a password. Use Protect PDF to add one.";

fn loses_password(
    sources: &[Source],
    used: impl Fn(usize) -> bool,
    options: &PdfWriteOptions,
) -> bool {
    options.protect.is_none()
        && sources
            .iter()
            .enumerate()
            .any(|(i, s)| s.protected && used(i))
}

fn organize(
    request: &PdfToolRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<PdfToolCompleted, Error> {
    let sources = load_all(request, cancel, progress)?;
    let picks = expand_runs(&request.pages, &sources)?;
    validate_blanks(&request.blanks, picks.len())?;
    let first = &sources[picks[0].0].path;
    let directory = output_directory(request, first)?;
    let merged = picks.iter().any(|p| p.0 != picks[0].0);
    let stem = output_stem(
        &request.options,
        first,
        if merged { "-merged" } else { "-edited" },
    )?;
    let stage = |name: &str| {
        progress(PdfToolProgress {
            stage: name.into(),
            completed: 0,
            total: 1,
        })
    };
    stage("assembling");
    let labels: Vec<_> = sources
        .iter()
        .map(|source| pdf_page_labels::Labels::read(&source.doc, source.pages.len()))
        .collect();
    let (mut doc, mut notes) = if is_whole_document(&sources, &picks) {
        let mut doc = rearrange(&sources[picks[0].0], &picks, &request.options)?;
        let mut notes = Vec::new();
        if picks
            .iter()
            .enumerate()
            .any(|(position, pick)| position != pick.1)
        {
            carry_labels(&mut doc, &labels, &picks, &mut notes)?;
            doc.prune_objects();
        }
        (doc, notes)
    } else {
        assemble(&sources, &labels, &picks, &request.options, cancel)?
    };
    let mut sizes = expected(&sources, &picks)?;
    if !request.blanks.is_empty() {
        insert_blanks(&mut doc, &request.blanks)?;
        let mut labelled = picks.clone();
        for blank in &request.blanks {
            sizes.insert(blank.at as usize, (blank.width, blank.height, 0));
            labelled.insert(blank.at as usize, (usize::MAX, 0, 0));
        }
        let before = notes.len();
        carry_labels(&mut doc, &labels, &labelled, &mut notes)?;
        if notes[..before].contains(notes.last().unwrap_or(&String::new())) {
            notes.truncate(before);
        }
    }
    if loses_password(
        &sources,
        |i| picks.iter().any(|p| p.0 == i),
        &request.options,
    ) {
        notes.push(OPENS_WITHOUT_PASSWORD.into());
    }
    cancel.check()?;
    stage("compressing");
    let (bytes, images) = save(doc, &request.options, cancel)?;
    let before = used_bytes(&sources, &picks);
    if request.options.smaller_only && bytes.len() as u64 >= before {
        return Err(Error::InvalidInput(format!(
            "{} is already compact: packing it again would not make it smaller{}. Nothing was saved.",
            crate::files::display_name(first),
            if request.options.images.is_some() {
                " at this picture quality"
            } else {
                " without changing its pictures"
            }
        )));
    }
    stage("validating");
    verify(&bytes, &sizes, &request.options)?;
    unchanged(&sources)?;
    stage("saving");
    let output = output::commit(
        &bytes,
        first,
        &directory,
        "pdf",
        Some(&stem),
        output::Audience::of(&request.inputs),
        cancel,
    )?;
    Ok(PdfToolCompleted {
        output,
        files: 1,
        pages: sizes.len() as u32,
        bytes: bytes.len() as u64,
        directory: false,
        source_bytes: used_bytes(&sources, &picks),
        images_recompressed: images,
        notes,
    })
}

fn split(
    request: &PdfToolRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<PdfToolCompleted, Error> {
    if request.inputs.len() != 1 {
        return Err(options_error("Split one PDF at a time."));
    }
    let split = request
        .split
        .as_ref()
        .ok_or_else(|| options_error("Choose how to split the PDF."))?;
    let sources = load_all(request, cancel, progress)?;
    let source = &sources[0];
    let labels = [pdf_page_labels::Labels::read(
        &source.doc,
        source.pages.len(),
    )];
    let count = source.pages.len();
    let width = count.to_string().len();
    // Name endings for parts that aren't named by their pages.
    let mut titles = Vec::new();
    // Splitting by size finds each part while writing.
    let (parts, limit) = match split {
        PdfSplit::MaxSize { bytes } => {
            if *bytes < MIN_PART_BYTES {
                return Err(options_error("Use at least 50 KB per file."));
            }
            (Vec::new(), Some(*bytes))
        }
        PdfSplit::Bookmarks => {
            let (parts, names) = chapter_parts(source)?;
            titles = names;
            (parts, None)
        }
        _ => (split_parts(split, count)?, None),
    };
    let directory = output_directory(request, &source.path)?;
    let stem = output_stem(&request.options, &source.path, "")?;
    let images = std::cell::Cell::new(0);
    let notes = std::cell::RefCell::new(BTreeSet::new());
    if loses_password(&sources, |_| true, &request.options) {
        notes.borrow_mut().insert(OPENS_WITHOUT_PASSWORD.into());
    }
    let build = |(first, last): (usize, usize)| -> Result<(Vec<u8>, u32), Error> {
        cancel.check()?;
        let picks: Vec<Pick> = (first..=last).map(|page| (0, page, 0)).collect();
        let (doc, dropped) = assemble(&sources, &labels, &picks, &request.options, cancel)?;
        notes.borrow_mut().extend(dropped);
        save(doc, &request.options, cancel)
    };
    let part_name = |index: usize, part: (usize, usize)| {
        let mut name = stem.clone();
        match titles.get(index) {
            Some(title) => {
                let digits = titles.len().to_string().len().max(2);
                name.push(format!("-{:0digits$}{title}", index + 1));
            }
            None => name.push(part_suffix(part, width)),
        }
        name
    };
    let total = if limit.is_some() { count } else { parts.len() };
    let stage = tempfile::Builder::new()
        .prefix(".filewirl-pdf-")
        .tempdir_in(&directory)?;
    let (mut files, mut bytes_total, mut pages_total) = (0, 0, 0);
    let mut names = HashSet::new();
    let mut next = 0;
    // How many pages fitted last time: the first guess for the next part.
    let mut guess = limit.map_or(1, |limit| {
        (limit as u128 * count as u128 / u128::from(source.bytes.max(1))).clamp(1, count as u128)
            as usize
    });
    while if limit.is_some() {
        next < count
    } else {
        files < parts.len()
    } {
        cancel.check()?;
        progress(PdfToolProgress {
            stage: if limit.is_some() {
                "fitting"
            } else {
                "writing"
            }
            .into(),
            completed: if limit.is_some() { next } else { files },
            total,
        });
        let (part, (bytes, recompressed)) = match limit {
            None => (parts[files], build(parts[files])?),
            Some(limit) => {
                let (pages, result) = fit(count - next, guess, limit, &|pages| {
                    build((next, next + pages - 1))
                })?;
                if result.0.len() as u64 > limit {
                    notes.borrow_mut().insert(format!(
                        "Page {} is larger than the size you chose on its own.",
                        next + 1
                    ));
                }
                guess = pages;
                let part = (next, next + pages - 1);
                next += pages;
                if files >= MAX_SPLIT_PARTS {
                    return Err(Error::InvalidOptions(format!(
                        "Split into up to {MAX_SPLIT_PARTS} files at a time."
                    )));
                }
                (part, result)
            }
        };
        images.set(images.get() + recompressed);
        let picks: Vec<Pick> = (part.0..=part.1).map(|page| (0, page, 0)).collect();
        verify(&bytes, &expected(&sources, &picks)?, &request.options)?;
        let name = part_name(files, part);
        let done = if limit.is_some() {
            next == count
        } else {
            parts.len() == 1
        };
        if files == 0 && done {
            unchanged(&sources)?;
            let output = output::commit(
                &bytes,
                &source.path,
                &directory,
                "pdf",
                Some(&name),
                output::Audience::of(&request.inputs),
                cancel,
            )?;
            return Ok(PdfToolCompleted {
                output,
                files: 1,
                pages: picks.len() as u32,
                bytes: bytes.len() as u64,
                directory: false,
                source_bytes: source.bytes,
                images_recompressed: images.get(),
                notes: notes.take().into_iter().collect(),
            });
        }
        // Repeated ranges get a counter so no part overwrites another.
        let mut file = name.clone();
        let mut attempt = 1;
        while !names.insert(file.clone()) {
            attempt += 1;
            file = name.clone();
            file.push(format!("-{attempt}"));
        }
        file.push(".pdf");
        let mut handle = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(stage.path().join(&file))?;
        handle.write_all(&bytes)?;
        handle.sync_all()?;
        bytes_total += bytes.len() as u64;
        pages_total += picks.len();
        files += 1;
    }
    progress(PdfToolProgress {
        stage: "validating".into(),
        completed: total,
        total,
    });
    if output::staged_count(stage.path())? != files {
        return Err(Error::InvalidOutput);
    }
    unchanged(&sources)?;
    let mut folder = stem;
    folder.push("-split");
    let output = output::commit_directory(
        stage,
        &directory,
        &folder,
        output::Audience::of(&request.inputs),
        cancel,
    )?;
    Ok(PdfToolCompleted {
        output,
        files: files as u32,
        pages: pages_total as u32,
        bytes: bytes_total,
        directory: true,
        source_bytes: source.bytes,
        images_recompressed: images.get(),
        notes: notes.take().into_iter().collect(),
    })
}

/// The smallest size a split by size accepts. The app counts 1 MB as 1,000,000
/// bytes, and its smallest choice is 0.05 MB.
const MIN_PART_BYTES: u64 = 50_000;

type Built = (Vec<u8>, u32);

/// The most pages, up to `available`, whose file stays within `limit`, with
/// that file. A single page over the limit is returned as it is.
fn fit(
    available: usize,
    guess: usize,
    limit: u64,
    build: &dyn Fn(usize) -> Result<Built, Error>,
) -> Result<(usize, Built), Error> {
    let mut best: Option<(usize, Built)> = None;
    // `low` pages are known to fit, `high` pages are known not to.
    let (mut low, mut high) = (0, available + 1);
    let mut size = guess.clamp(1, available);
    loop {
        let built = build(size)?;
        if built.0.len() as u64 <= limit {
            low = size;
            best = Some((size, built));
        } else if size == 1 {
            return Ok((1, built));
        } else {
            high = size;
        }
        if high - low <= 1 {
            break;
        }
        // Grow quickly while nothing has been too large yet.
        size = if high > available {
            (low * 2).clamp(low + 1, available)
        } else {
            low + (high - low) / 2
        };
    }
    best.ok_or(Error::InvalidOutput)
}

type NamedParts = (Vec<(usize, usize)>, Vec<String>);

/// One part per top-level bookmark, with the pages before the first one as
/// their own part, and the file-name ending of each.
fn chapter_parts(source: &Source) -> Result<NamedParts, Error> {
    let mut starts = crate::pdf_carry::chapters(&source.doc, &source.pages);
    if starts.is_empty() {
        return Err(options_error(
            "This PDF has no bookmarks to split at. Split by pages instead.",
        ));
    }
    if starts[0].1 > 0 {
        starts.insert(0, (String::new(), 0));
    }
    if starts.len() > MAX_SPLIT_PARTS {
        return Err(Error::InvalidOptions(format!(
            "Split into up to {MAX_SPLIT_PARTS} files at a time."
        )));
    }
    let ends = starts
        .iter()
        .skip(1)
        .map(|c| c.1 - 1)
        .chain([source.pages.len() - 1]);
    let parts = starts.iter().map(|c| c.1).zip(ends).collect();
    let titles = starts.iter().map(|c| title_ending(&c.0)).collect();
    Ok((parts, titles))
}

/// A bookmark title as the end of a file name, or nothing if none is left.
fn title_ending(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut name = String::new();
    for word in clean.split_whitespace() {
        if name.len() + word.len() > 80 {
            break;
        }
        name.push(if name.is_empty() { '-' } else { ' ' });
        name.push_str(word);
    }
    name.trim_end_matches(['.', ' ']).to_owned()
}

fn part_suffix((first, last): (usize, usize), width: usize) -> String {
    if first == last {
        format!("-page-{:0width$}", first + 1)
    } else {
        format!("-pages-{:0width$}-{:0width$}", first + 1, last + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Stream, content::Content, content::Operation};
    use std::fs;

    /// A document whose pages inherit their media box and resources from an
    /// intermediate page-tree node, as many real PDFs do.
    fn sample(pages: usize, marker: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.4");
        let root = doc.new_object_id();
        let middle = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
        let mut kids = Vec::new();
        for page in 0..pages {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 24.into()]),
                    Operation::new(
                        "Tj",
                        vec![Object::string_literal(format!(
                            "{marker}-PAGE-{}",
                            page + 1
                        ))],
                    ),
                    Operation::new("ET", vec![]),
                ],
            };
            let stream = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
            let mut dict =
                dictionary! { "Type" => "Page", "Parent" => middle, "Contents" => stream };
            if page == 1 {
                dict.set("MediaBox", vec![0.into(), 0.into(), 842.into(), 595.into()]);
                dict.set("Rotate", 90);
            }
            kids.push(Object::Reference(doc.add_object(dict)));
        }
        doc.objects.insert(
            middle,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Parent" => root, "Count" => pages as i64, "Kids" => kids,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Resources" => resources,
            }),
        );
        doc.objects.insert(
            root,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Count" => pages as i64, "Kids" => vec![middle.into()],
            }),
        );
        let outlines = doc.add_object(dictionary! { "Type" => "Outlines", "Count" => 0 });
        let catalog = doc.add_object(
            dictionary! { "Type" => "Catalog", "Pages" => root, "Outlines" => outlines },
        );
        let info = doc.add_object(
            dictionary! { "Title" => Object::string_literal(format!("{marker} title")) },
        );
        doc.trailer.set("Root", catalog);
        doc.trailer.set("Info", info);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn request(operation: PdfToolOperation, inputs: Vec<PathBuf>) -> PdfToolRequest {
        PdfToolRequest::new(operation, inputs)
    }

    /// A one-page PDF whose page shows a noisy RGB picture of `size` pixels.
    fn picture_pdf(size: u32) -> Vec<u8> {
        let mut doc = Document::with_version("1.4");
        let pixels: Vec<u8> = (0..size * size * 3)
            .map(|i: u32| (i.wrapping_mul(2654435761) >> 13) as u8 / 2 + (i % 97) as u8)
            .collect();
        let mut picture = Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => size as i64,
                "Height" => size as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
            },
            pixels,
        );
        picture.compress().unwrap();
        let picture = doc.add_object(picture);
        let content = doc.add_object(Stream::new(
            dictionary! {},
            b"q 500 0 0 500 40 40 cm /Im1 Do Q".to_vec(),
        ));
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im1" => picture } },
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()] },
            ),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    }

    /// Pages sharing one list of drawings, as many programs write them. Page 1
    /// draws a picture, page 2 a form with no list of its own that draws
    /// another, page 3 nothing.
    fn shared_list(first: &[u8]) -> Vec<u8> {
        let mut doc = Document::load_mem(&picture_pdf(20)).unwrap();
        let page = *doc.get_pages().values().next().unwrap();
        let list = doc.get_dictionary(page).unwrap().get(b"Resources").unwrap();
        let picture = list
            .as_dict()
            .unwrap()
            .get(b"XObject")
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Im1")
            .unwrap()
            .clone();
        let copy = doc.dereference(&picture).unwrap().1.clone();
        let second = doc.add_object(copy);
        let form = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()] },
            b"/Im1x Do".to_vec(),
        ));
        let shared = doc.add_object(dictionary! { "XObject" => dictionary! {
        "Im1" => picture, "Im1x" => second, "Fm1" => form } });
        let root = doc.get_dictionary(page).unwrap().get(b"Parent").unwrap();
        let root = root.as_reference().unwrap();
        let mut kids = Vec::new();
        for content in [first, b"q /Fm1 Do Q", b"q Q"] {
            let content = doc.add_object(Stream::new(dictionary! {}, content.to_vec()));
            kids.push(Object::Reference(doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => root, "Contents" => content,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Resources" => shared,
            })));
        }
        let node = doc.get_object_mut(root).unwrap().as_dict_mut().unwrap();
        node.set("Kids", kids);
        node.set("Count", 3);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    }

    fn drawings(part: &Path) -> Vec<String> {
        let doc = Document::load(part).unwrap();
        let page = *doc.get_pages().values().next().unwrap();
        let list = page_dict(&doc, page).unwrap();
        let list = doc.dereference(list.get(b"Resources").unwrap()).unwrap().1;
        let list = list.as_dict().unwrap().get(b"XObject").unwrap();
        let mut names: Vec<String> = doc
            .dereference(list)
            .unwrap()
            .1
            .as_dict()
            .unwrap()
            .iter()
            .map(|(name, _)| String::from_utf8_lossy(name).into_owned())
            .collect();
        names.sort();
        let stored = doc.objects.values().filter(|o| {
            o.as_stream()
                .is_ok_and(|s| s.dict.has(b"Subtype") && s.dict.has(b"Type"))
        });
        assert_eq!(stored.count(), names.len(), "unlisted drawings were kept");
        names
    }

    #[test]
    fn separated_pages_leave_other_pages_pictures_behind() {
        let dir = tempfile::tempdir().unwrap();
        for (first, wanted) in [
            (&b"q /Im1 Do Q"[..], [&["Im1"][..], &["Fm1", "Im1x"], &[]]),
            // An escaped name can't be matched safely: that page keeps the list.
            (
                b"q /Im#31 Do Q",
                [&["Fm1", "Im1", "Im1x"], &["Fm1", "Im1x"], &[]],
            ),
        ] {
            let input = write(dir.path(), "shared.pdf", &shared_list(first));
            let out = tempfile::tempdir().unwrap();
            let mut request = request(PdfToolOperation::PdfSplit, vec![input]);
            request.split = Some(PdfSplit::EveryPage);
            request.output_dir = Some(out.path().to_owned());
            let done = edit_pdfs(&request, &Cancellation::default(), &quiet).unwrap();
            let mut parts: Vec<_> = fs::read_dir(&done.output)
                .unwrap()
                .map(|f| f.unwrap().path())
                .collect();
            parts.sort();
            let found: Vec<_> = parts.iter().map(|p| drawings(p)).collect();
            assert_eq!(found, wanted);
        }
    }

    fn text_of(doc: &Document, page: ObjectId) -> String {
        String::from_utf8_lossy(&doc.get_page_content(page)).into_owned()
    }

    fn quiet(_: PdfToolProgress) {}

    #[test]
    fn inspect_reports_inherited_sizes_rotation_and_details() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let info = inspect_pdfs(
            &request(PdfToolOperation::PdfInspect, vec![a]),
            &Cancellation::default(),
        )
        .unwrap();
        let doc = &info.documents[0];
        assert_eq!(doc.pages, 3);
        assert_eq!(
            doc.sizes,
            vec![(595., 842., 0), (842., 595., 90), (595., 842., 0)]
        );
        assert_eq!(doc.title.as_deref(), Some("A title"));
        assert!(doc.outlines && !doc.forms);
    }

    #[test]
    fn merge_interleaves_rotates_and_never_touches_sources() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let b = write(dir.path(), "b.pdf", &sample(2, "B"));
        let before = (fs::read(&a).unwrap(), fs::read(&b).unwrap());
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a.clone(), b.clone()]);
        req.pages = vec![
            PdfPageRun(0, 1, 2, 0),
            PdfPageRun(1, 2, 2, 90),
            PdfPageRun(0, 3, 3, 180),
        ];
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert_eq!(done.output.file_name().unwrap(), "a-merged.pdf");
        assert_eq!(done.pages, 4);
        assert_eq!(before, (fs::read(&a).unwrap(), fs::read(&b).unwrap()));
        let out = Document::load(&done.output).unwrap();
        let pages: Vec<_> = out.get_pages().into_values().collect();
        let texts: Vec<_> = pages.iter().map(|p| text_of(&out, *p)).collect();
        assert!(texts[0].contains("A-PAGE-1") && texts[1].contains("A-PAGE-2"));
        assert!(texts[2].contains("B-PAGE-2") && texts[3].contains("A-PAGE-3"));
        let rotations: Vec<_> = pages
            .iter()
            .map(|p| rotation(&out, &page_dict(&out, *p).unwrap()))
            .collect();
        assert_eq!(rotations, vec![0, 90, 180, 180]);
        // Inherited resources were carried onto each page.
        assert!(
            out.get_page_fonts(pages[0])
                .unwrap()
                .contains_key(b"F1".as_slice())
        );
        // A second run never replaces the first output.
        let again = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert_eq!(again.output.file_name().unwrap(), "a-merged-1.pdf");
    }

    #[test]
    fn extracting_pages_leaves_dropped_content_behind() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(4, "A"));
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a]);
        req.pages = vec![PdfPageRun(0, 2, 3, 0)];
        req.options.compress = false;
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        let bytes = fs::read(&done.output).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("A-PAGE-2") && text.contains("A-PAGE-3"));
        assert!(!text.contains("A-PAGE-1") && !text.contains("A-PAGE-4"));
        assert_eq!(done.output.file_name().unwrap(), "a-edited.pdf");
    }

    #[test]
    fn reordering_a_whole_document_keeps_its_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a]);
        req.pages = vec![PdfPageRun(0, 3, 3, 0), PdfPageRun(0, 1, 2, 90)];
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        let out = Document::load(&done.output).unwrap();
        assert!(out.catalog().unwrap().has(b"Outlines"));
        let pages: Vec<_> = out.get_pages().into_values().collect();
        assert!(text_of(&out, pages[0]).contains("A-PAGE-3"));
        assert_eq!(rotation(&out, &page_dict(&out, pages[2]).unwrap()), 180);
        assert_eq!(info_text(&out, b"Title").as_deref(), Some("A title"));
    }

    #[test]
    fn metadata_can_be_removed_or_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(2, "A"));
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a]);
        req.pages = vec![PdfPageRun(0, 1, 2, 0)];
        req.options.metadata = PdfMetadataEdit::Remove;
        let out = Document::load(
            edit_pdfs(&req, &Cancellation::default(), &quiet)
                .unwrap()
                .output,
        )
        .unwrap();
        assert!(!out.trailer.has(b"Info"));
        req.options.metadata = PdfMetadataEdit::Set {
            title: "Résumé".into(),
            author: "Ana".into(),
            subject: String::new(),
            keywords: String::new(),
        };
        let out = Document::load(
            edit_pdfs(&req, &Cancellation::default(), &quiet)
                .unwrap()
                .output,
        )
        .unwrap();
        assert_eq!(info_text(&out, b"Title").as_deref(), Some("Résumé"));
        assert_eq!(info_text(&out, b"Subject"), None);
    }

    #[test]
    fn split_writes_a_folder_or_a_single_file() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let mut req = request(PdfToolOperation::PdfSplit, vec![a.clone()]);
        req.split = Some(PdfSplit::EveryPage);
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert!(done.directory && done.files == 3);
        let mut names: Vec<_> = fs::read_dir(&done.output)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, vec!["a-page-1.pdf", "a-page-2.pdf", "a-page-3.pdf"]);
        for name in names {
            assert_eq!(
                Document::load(done.output.join(name))
                    .unwrap()
                    .get_pages()
                    .len(),
                1
            );
        }
        req.split = Some(PdfSplit::Ranges {
            ranges: vec![[2, 3]],
        });
        let one = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert!(!one.directory);
        assert_eq!(one.output.file_name().unwrap(), "a-pages-2-3.pdf");
        req.split = Some(PdfSplit::Every { pages: 2 });
        let parts = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert_eq!((parts.files, parts.pages), (2, 3));
    }

    fn with_chapters(pages: usize, chapters: &[(&str, usize)]) -> Vec<u8> {
        let mut doc = Document::load_mem(&sample(pages, "C")).unwrap();
        let ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let root = doc.new_object_id();
        let items: Vec<ObjectId> = chapters.iter().map(|_| doc.new_object_id()).collect();
        for (i, (title, page)) in chapters.iter().enumerate() {
            let mut item = dictionary! {
                "Title" => Object::string_literal(*title),
                "Parent" => root,
                "Dest" => vec![ids[*page].into(), "Fit".into()],
            };
            if let Some(next) = items.get(i + 1) {
                item.set("Next", *next);
            }
            doc.objects.insert(items[i], item.into());
        }
        doc.objects.insert(
            root,
            dictionary! { "Type" => "Outlines", "First" => items[0], "Last" => *items.last().unwrap() }
                .into(),
        );
        doc.catalog_mut().unwrap().set("Outlines", root);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn split_at_bookmarks_names_each_part() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = with_chapters(5, &[("One: a/b", 1), ("Two", 3)]);
        let a = write(dir.path(), "a.pdf", &bytes);
        let info = inspect_pdfs(
            &request(PdfToolOperation::PdfInspect, vec![a.clone()]),
            &Cancellation::default(),
        )
        .unwrap();
        assert_eq!(
            info.documents[0].chapters,
            [("One: a/b".to_owned(), 2), ("Two".to_owned(), 4)]
        );
        let mut req = request(PdfToolOperation::PdfSplit, vec![a]);
        req.split = Some(PdfSplit::Bookmarks);
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert_eq!((done.files, done.pages), (3, 5));
        for (name, pages) in [
            ("a-01.pdf", 1),
            ("a-02-One a b.pdf", 2),
            ("a-03-Two.pdf", 2),
        ] {
            let part = Document::load(done.output.join(name)).unwrap();
            assert_eq!(part.get_pages().len(), pages, "{name}");
        }
        let plain = write(dir.path(), "plain.pdf", &sample(2, "P"));
        let mut req = request(PdfToolOperation::PdfSplit, vec![plain]);
        req.split = Some(PdfSplit::Bookmarks);
        assert!(edit_pdfs(&req, &Cancellation::default(), &quiet).is_err());
    }

    #[test]
    fn split_by_size_fills_each_file_without_passing_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::load_mem(&sample(9, "S")).unwrap();
        // Pages of about 30 KB that don't compress; the last is over the limit.
        let mut seed = 7u32;
        for (i, id) in doc.get_pages().into_values().enumerate() {
            let size = if i == 8 { 120_000 } else { 30_000 };
            let noise: Vec<u8> = (0..size)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect();
            let stream = doc.add_object(Stream::new(dictionary! {}, noise));
            doc.get_object_mut(id)
                .and_then(Object::as_dict_mut)
                .unwrap()
                .set("PieceInfo", stream);
        }
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let a = write(dir.path(), "a.pdf", &bytes);
        let mut req = request(PdfToolOperation::PdfSplit, vec![a]);
        let limit = 100 * 1024;
        req.split = Some(PdfSplit::MaxSize { bytes: limit });
        let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert_eq!((done.files, done.pages), (4, 9), "3 + 3 + 2 + 1 pages");
        assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
        let over = fs::read_dir(&done.output)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().metadata().unwrap().len() > limit)
            .count();
        assert_eq!(over, 1, "only the page that is too large by itself");
        req.split = Some(PdfSplit::MaxSize {
            bytes: 10 * 1024 * 1024,
        });
        let one = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
        assert!(!one.directory && one.pages == 9);
        // The app offers 0.05 MB as its smallest size, so that one works.
        for (bytes, works) in [(50_000, true), (49_999, false), (10, false)] {
            req.split = Some(PdfSplit::MaxSize { bytes });
            let made = edit_pdfs(&req, &Cancellation::default(), &quiet);
            assert_eq!(made.is_ok(), works, "{bytes}");
        }
    }

    #[test]
    fn blank_pages_land_where_asked() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let blank = |at| PdfBlankPage {
            at,
            width: 300.0,
            height: 400.0,
        };
        for pages in [
            vec![PdfPageRun(0, 1, 3, 0)],
            vec![PdfPageRun(0, 1, 1, 0), PdfPageRun(0, 1, 2, 0)],
        ] {
            let mut req = request(PdfToolOperation::PdfOrganize, vec![a.clone()]);
            req.pages = pages;
            req.blanks = vec![blank(0), blank(2), blank(5)];
            let done = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap();
            assert_eq!(done.pages, 6);
            let out = Document::load(&done.output).unwrap();
            let ids: Vec<ObjectId> = out.get_pages().into_values().collect();
            let sizes: Vec<f32> = ids
                .iter()
                .map(|&id| page_size(&out, &page_dict(&out, id).unwrap()).0)
                .collect();
            for (i, width) in sizes.iter().enumerate() {
                assert_eq!(*width == 300.0, [0, 2, 5].contains(&i), "{sizes:?}");
            }
        }
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a]);
        req.pages = vec![PdfPageRun(0, 1, 3, 0)];
        for blanks in [vec![blank(4)], vec![blank(1), blank(1)]] {
            req.blanks = blanks;
            assert!(edit_pdfs(&req, &Cancellation::default(), &quiet).is_err());
        }
    }

    #[test]
    fn invalid_requests_are_refused_before_writing() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(2, "A"));
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a.clone()]);
        for pages in [
            vec![],
            vec![PdfPageRun(0, 1, 3, 0)],
            vec![PdfPageRun(0, 1, 1, 45)],
            vec![PdfPageRun(1, 1, 1, 0)],
        ] {
            req.pages = pages;
            assert!(edit_pdfs(&req, &Cancellation::default(), &quiet).is_err());
        }
        // A backwards range says so rather than claiming the page is missing.
        req.pages = vec![PdfPageRun(0, 2, 1, 0)];
        let backwards = edit_pdfs(&req, &Cancellation::default(), &quiet).unwrap_err();
        assert!(backwards.to_string().contains("lower page"), "{backwards}");
        req.pages = vec![PdfPageRun(0, 1, 1, 0)];
        req.options.name = Some("../escape".into());
        assert!(edit_pdfs(&req, &Cancellation::default(), &quiet).is_err());
        let not_pdf = write(dir.path(), "b.pdf", b"hello");
        assert!(
            inspect_pdfs(
                &request(PdfToolOperation::PdfInspect, vec![not_pdf]),
                &Cancellation::default()
            )
            .is_err()
        );
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            2,
            "nothing was written"
        );
    }

    #[test]
    fn protection_rights_follow_the_print_copy_and_edit_settings() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(1, "A"));
        let rights = |name: &str, print: bool, copy: bool, edit: bool| -> i64 {
            let mut protect = request(PdfToolOperation::PdfOrganize, vec![a.clone()]);
            protect.pages = vec![PdfPageRun(0, 1, 1, 0)];
            protect.options.protect = Some(PdfProtection {
                password: "s3cret".into(),
                owner_password: Some("owner-pass".into()),
                print,
                copy,
                edit,
            });
            protect.options.name = Some(name.into());
            let out = edit_pdfs(&protect, &Cancellation::default(), &quiet)
                .unwrap()
                .output;
            let doc = Document::load_mem(&fs::read(out).unwrap()).unwrap();
            let encrypt = match doc.trailer.get(b"Encrypt").unwrap() {
                Object::Reference(id) => doc.get_dictionary(*id).unwrap().clone(),
                Object::Dictionary(d) => d.clone(),
                other => panic!("{other:?}"),
            };
            encrypt.get(b"P").unwrap().as_i64().unwrap()
        };
        let (print, copy) = (1 << 2, 1 << 4);
        let edit_bits = (1 << 3) | (1 << 5) | (1 << 8) | (1 << 10);
        let locked = rights("none", false, false, false);
        assert_eq!(locked & (print | copy | edit_bits), 0, "{locked:b}");
        assert_ne!(rights("print", true, false, false) & print, 0);
        assert_ne!(rights("copy", false, true, false) & copy, 0);
        let editing = rights("edit", false, false, true);
        assert_eq!(editing & edit_bits, edit_bits, "{editing:b}");
        assert_eq!(
            editing & (print | copy),
            0,
            "editing does not grant print or copy"
        );
    }

    #[test]
    fn protected_documents_open_only_with_their_password() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let mut protect = request(PdfToolOperation::PdfOrganize, vec![a.clone()]);
        protect.pages = vec![PdfPageRun(0, 1, 3, 0)];
        protect.options.protect = Some(PdfProtection {
            password: "s3cret".into(),
            owner_password: None,
            print: true,
            copy: false,
            edit: false,
        });
        protect.options.name = Some("locked".into());
        let locked = edit_pdfs(&protect, &Cancellation::default(), &quiet)
            .unwrap()
            .output;
        assert!(
            Document::load_mem(&fs::read(&locked).unwrap())
                .unwrap()
                .is_encrypted()
        );
        let mut inspect = request(PdfToolOperation::PdfInspect, vec![locked.clone()]);
        let code = |r: Result<PdfInspection, Error>| r.err().map(|e| e.code());
        assert_eq!(
            code(inspect_pdfs(&inspect, &Cancellation::default())),
            Some("password_required")
        );
        inspect.passwords = vec!["wrong".into()];
        assert_eq!(
            code(inspect_pdfs(&inspect, &Cancellation::default())),
            Some("password_required")
        );
        inspect.passwords = vec!["s3cret".into()];
        let info = inspect_pdfs(&inspect, &Cancellation::default()).unwrap();
        assert!(info.documents[0].protected);
        assert_eq!(info.documents[0].pages, 3);
        // Editing an unlocked file writes an unprotected copy.
        let mut edit = request(PdfToolOperation::PdfOrganize, vec![locked.clone()]);
        edit.passwords = vec!["s3cret".into()];
        edit.pages = vec![PdfPageRun(0, 3, 3, 0)];
        let out = edit_pdfs(&edit, &Cancellation::default(), &quiet).unwrap();
        let doc = Document::load_mem(&fs::read(&out.output).unwrap()).unwrap();
        assert!(!doc.is_encrypted());
        // … and says so, unless the copy gets a password of its own.
        assert_eq!(out.notes, [OPENS_WITHOUT_PASSWORD]);
        edit.options.protect = protect.options.protect.clone();
        let kept = edit_pdfs(&edit, &Cancellation::default(), &quiet).unwrap();
        assert!(kept.notes.is_empty(), "{:?}", kept.notes);
        let page = *doc.get_pages().values().next().unwrap();
        assert!(text_of(&doc, page).contains("A-PAGE-3"));
        // Pages render with the password too.
        let mut draw = request(PdfToolOperation::PdfRender, vec![locked]);
        draw.render = Some(PdfRenderPages {
            pages: vec![1],
            max_edge: 64,
        });
        assert_eq!(
            crate::render_pdf(&draw, &Cancellation::default())
                .err()
                .map(|e| e.code()),
            Some("password_required")
        );
        draw.passwords = vec!["s3cret".into()];
        assert_eq!(
            crate::render_pdf(&draw, &Cancellation::default())
                .unwrap()
                .pages
                .len(),
            1
        );
    }

    #[test]
    fn a_compact_pdf_is_not_saved_again_as_a_larger_one() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &picture_pdf(900));
        let mut ask = request(PdfToolOperation::PdfOrganize, vec![a]);
        ask.pages = vec![PdfPageRun(0, 1, 1, 0)];
        ask.options.repack = true;
        ask.options.name = Some("once".into());
        let once = edit_pdfs(&ask, &Cancellation::default(), &quiet).unwrap();
        ask.inputs = vec![once.output];
        ask.options.name = Some("twice".into());
        ask.options.smaller_only = true;
        let count = fs::read_dir(dir.path()).unwrap().count();
        let error = edit_pdfs(&ask, &Cancellation::default(), &quiet).unwrap_err();
        assert!(
            error.to_string().contains("once.pdf is already compact"),
            "{error}"
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), count);
    }

    #[test]
    fn pictures_are_recompressed_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "photo.pdf", &picture_pdf(900));
        let mut lossless = request(PdfToolOperation::PdfOrganize, vec![a.clone()]);
        lossless.pages = vec![PdfPageRun(0, 1, 1, 0)];
        let kept = edit_pdfs(&lossless, &Cancellation::default(), &quiet).unwrap();
        assert_eq!(kept.images_recompressed, 0);
        let mut lossy = lossless.clone();
        lossy.options.images = Some(PdfImageQuality {
            quality: 60,
            max_edge: 600,
        });
        let smaller = edit_pdfs(&lossy, &Cancellation::default(), &quiet).unwrap();
        assert_eq!(smaller.images_recompressed, 1);
        assert!(
            smaller.bytes * 2 < kept.bytes,
            "{} vs {}",
            smaller.bytes,
            kept.bytes
        );
        assert_eq!(smaller.source_bytes, fs::metadata(&a).unwrap().len());
        let doc = Document::load_mem(&fs::read(&smaller.output).unwrap()).unwrap();
        let picture = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .find(|s| s.dict.has(b"Width"))
            .unwrap();
        assert_eq!(picture.dict.get(b"Width").unwrap().as_i64().unwrap(), 600);
        assert_eq!(
            picture.dict.get(b"Filter").unwrap().as_name().unwrap(),
            b"DCTDecode"
        );
        lossy.options.images = Some(PdfImageQuality {
            quality: 5,
            max_edge: 600,
        });
        assert!(edit_pdfs(&lossy, &Cancellation::default(), &quiet).is_err());
    }

    #[test]
    fn a_page_full_of_fine_detail_still_has_a_picture() {
        // Every pixel differs from its neighbours, the worst case for JPEG.
        let mut seed = 7u32;
        let noise: Vec<u8> = (0..1200 * 1200 * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let mut doc = Document::with_version("1.5");
        let picture = doc.add_object(Stream::new(
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 1200, "Height" => 1200, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 },
            noise,
        ));
        let content = doc.add_object(Stream::new(
            dictionary! {},
            b"600 0 0 600 0 0 cm /P Do".to_vec(),
        ));
        let pages = doc.new_object_id();
        let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 600.into(), 600.into()], "Contents" => content, "Resources" => dictionary! { "XObject" => dictionary! { "P" => picture } } });
        doc.objects.insert(
            pages,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
            ),
        );
        let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", root);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut draw = request(
            PdfToolOperation::PdfRender,
            vec![write(dir.path(), "scan.pdf", &bytes)],
        );
        for max_edge in [900, 2048] {
            draw.render = Some(PdfRenderPages {
                pages: vec![1],
                max_edge,
            });
            let drawn = crate::render_pdf(&draw, &Cancellation::default()).unwrap();
            assert_eq!(drawn.pages[0].width, max_edge);
        }
    }

    #[test]
    fn pages_render_as_pictures_with_their_rotation() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let mut draw = request(PdfToolOperation::PdfRender, vec![a.clone()]);
        draw.render = Some(PdfRenderPages {
            pages: vec![1, 2],
            max_edge: 200,
        });
        let rendered = crate::render_pdf(&draw, &Cancellation::default()).unwrap();
        assert_eq!(rendered.pages.len(), 2);
        let first = &rendered.pages[0];
        assert!(first.picture.starts_with("data:image/jpeg;base64,"));
        assert_eq!(
            (first.width.max(first.height), first.width < first.height),
            (200, true)
        );
        // Page 2 is 842×595 rotated by 90°, so it shows upright as portrait.
        let second = &rendered.pages[1];
        assert!(second.width < second.height);
        draw.render = Some(PdfRenderPages {
            pages: vec![4],
            max_edge: 200,
        });
        assert!(crate::render_pdf(&draw, &Cancellation::default()).is_err());
        draw.render = Some(PdfRenderPages {
            pages: vec![1],
            max_edge: 5000,
        });
        assert!(crate::render_pdf(&draw, &Cancellation::default()).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn pages_save_as_images_without_replacing_anything() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(3, "A"));
        let original = fs::read(&a).unwrap();
        let export = |format: &str, dpi: u16, pages: Vec<[u32; 2]>| {
            let mut req = request(PdfToolOperation::PdfToImages, vec![a.clone()]);
            req.export = Some(PdfImageExport {
                format: format.into(),
                dpi,
                quality: 85,
                pages,
            });
            edit_pdfs(&req, &Cancellation::default(), &quiet)
        };
        // Every page: a new folder of numbered PNGs at 72 ppi (one pixel per point).
        let all = export("png", 72, vec![]).unwrap();
        assert!(all.directory);
        assert_eq!((all.files, all.pages), (3, 3));
        let mut names: Vec<String> = fs::read_dir(&all.output)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["a-page-1.png", "a-page-2.png", "a-page-3.png"]);
        let first = image::open(all.output.join("a-page-1.png")).unwrap();
        assert_eq!((first.width(), first.height()), (595, 842));
        // Page 2 is 842×595 rotated by 90°, so its picture is upright portrait.
        let second = image::open(all.output.join("a-page-2.png")).unwrap();
        assert_eq!((second.width(), second.height()), (595, 842));
        // A second export never replaces the first folder.
        let again = export("png", 72, vec![]).unwrap();
        assert_ne!(again.output, all.output);
        // One page becomes one JPEG beside the PDF, scaled by resolution.
        let one = export("jpeg", 144, vec![[3, 3]]).unwrap();
        assert!(!one.directory);
        assert_eq!(one.output.file_name().unwrap(), "a-page-3.jpg");
        let picture = image::open(&one.output).unwrap();
        assert_eq!((picture.width(), picture.height()), (1190, 1684));
        // Invalid requests write nothing.
        let before = fs::read_dir(dir.path()).unwrap().count();
        assert!(export("gif", 72, vec![]).is_err());
        assert!(export("png", 20, vec![]).is_err());
        assert!(export("png", 72, vec![[4, 4]]).is_err());
        assert!(export("png", 600, vec![[1, 1]]).is_ok());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), before + 1);
        assert_eq!(fs::read(&a).unwrap(), original);
    }

    #[test]
    fn cancellation_stops_before_commit() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.pdf", &sample(2, "A"));
        let mut req = request(PdfToolOperation::PdfOrganize, vec![a]);
        req.pages = vec![PdfPageRun(0, 1, 2, 0)];
        let cancel = Cancellation::default();
        cancel.cancel();
        assert!(matches!(
            edit_pdfs(&req, &cancel, &quiet),
            Err(Error::Cancelled)
        ));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
