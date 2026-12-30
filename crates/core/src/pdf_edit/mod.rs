//! PDF editing: placing pictures and text, annotations, AcroForm filling,
//! redaction and page resizing.
//!
//! The source is read once and never modified. Every output is rewritten in
//! full (no earlier revisions survive), reloaded and checked, then committed
//! without replacing any existing file.
//!
//! Placed pictures and typed names are visual marks only. Nothing here creates
//! or checks a cryptographic signature.
pub(crate) mod forms;
pub(crate) mod page;
mod place;
mod redact;
mod resize;
mod text;

pub use forms::{PdfFieldInfo, PdfFieldKind, PdfFieldValue, PdfWidgetInfo, PdfXfa};
pub use place::{PdfImageSource, PdfItem, PdfTextAlign};
pub use redact::PdfRedactArea;
pub use resize::{PdfPageSize, PdfResizeFit, PdfResizeOrientation};
pub use text::{
    PdfEditTextRequest, PdfTextFind, PdfTextFound, PdfTextKind, PdfTextMatch, PdfTextWord,
    read_pdf_text,
};

use crate::{
    Cancellation, Error, PdfProtection, PdfToolProgress, PdfWriteOptions, codec, output,
    pdf_tools::{self, options_error},
};
use lopdf::{Document, Object};
use page::Frame;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::Metadata, path::PathBuf};

const MAX_EDIT_PAGES: usize = 5_000;

/// A rectangle on a page as the reader sees it (after cropping and rotation):
/// fractions of its width and height, with the origin at the top left.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl PdfRect {
    fn validate(&self) -> Result<(), Error> {
        let all = [self.x, self.y, self.width, self.height];
        if all.iter().all(|v| v.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.height > 0.0
            && self.x + self.width <= 1.0001
            && self.y + self.height <= 1.0001
        {
            Ok(())
        } else {
            Err(options_error("A marked area must lie on the page."))
        }
    }
}

fn watermark_scale() -> f32 {
    0.5
}
fn watermark_opacity() -> f32 {
    0.25
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfImageWatermark {
    pub source: PdfImageSource,
    /// Width as a share of the page's width.
    #[serde(default = "watermark_scale")]
    pub scale: f32,
    #[serde(default = "watermark_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub position: crate::PdfStampPosition,
    #[serde(default)]
    pub remove_white: bool,
    /// 1-based inclusive ranges; empty for every page.
    #[serde(default)]
    pub pages: Vec<[u32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfEditAction {
    /// Adds pictures, text and annotations.
    Place { items: Vec<PdfItem> },
    /// Puts one picture, faintly, on many pages.
    ImageWatermark(PdfImageWatermark),
    /// Fills AcroForm fields by full name; `flatten` then turns every field
    /// into ordinary page content.
    FillForm {
        #[serde(default)]
        values: BTreeMap<String, PdfFieldValue>,
        #[serde(default)]
        flatten: bool,
    },
    /// Removes what is under the marked areas. Affected pages become pictures.
    Redact {
        areas: Vec<PdfRedactArea>,
        /// Resolution of the rebuilt pages, 100 to 300.
        #[serde(default = "redact::default_dpi")]
        dpi: u16,
        /// Colour painted over the areas; black by default.
        #[serde(default)]
        color: [u8; 3],
        /// Turns every page into a picture, not only the marked ones.
        #[serde(default)]
        every_page: bool,
    },
    /// Changes page dimensions, scaling the content to suit.
    Resize {
        size: PdfPageSize,
        #[serde(default)]
        orientation: PdfResizeOrientation,
        #[serde(default)]
        fit: PdfResizeFit,
        /// 1-based inclusive ranges; empty for every page.
        #[serde(default)]
        pages: Vec<[u32; 2]>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfEditRequest {
    pub protocol: u8,
    /// Always `pdf_edit`.
    pub operation: PdfEditOperation,
    pub input: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    /// Output name without extension.
    #[serde(default)]
    pub name: Option<String>,
    /// Protects the output; without it the copy is written unprotected.
    #[serde(default)]
    pub protect: Option<PdfProtection>,
    pub action: PdfEditAction,
}
impl PdfEditRequest {
    pub fn new(input: PathBuf, action: PdfEditAction) -> Self {
        Self {
            protocol: 1,
            operation: PdfEditOperation::PdfEdit,
            input,
            password: None,
            output_dir: None,
            name: None,
            protect: None,
            action,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfEditOperation {
    PdfEdit,
    /// Reports pages, fields and signature state; writes nothing.
    PdfEditInspect,
    /// Reports words or matches with their positions; writes nothing.
    PdfEditText,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfEditInspectRequest {
    pub protocol: u8,
    pub operation: PdfEditOperation,
    pub input: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfPageGeometry {
    /// Visible size in points as displayed (rotation applied).
    pub width: f32,
    pub height: f32,
    pub rotate: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfEditInfo {
    pub pages: Vec<PdfPageGeometry>,
    /// The file carries a digital signature that any edit would invalidate.
    pub digitally_signed: bool,
    pub protected: bool,
    pub xfa: PdfXfa,
    pub fields: Vec<PdfFieldInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfEditCompleted {
    pub output: PathBuf,
    pub pages: u32,
    pub bytes: u64,
    /// Plain-language notes the person should see.
    pub warnings: Vec<String>,
}

pub(crate) const SIGNED_WARNING: &str = "This PDF has a digital signature. The saved copy changes the document, so that signature will no longer verify.";

struct Loaded {
    path: PathBuf,
    before: Metadata,
    doc: Document,
    protected: bool,
}

fn load(
    path: &std::path::Path,
    password: Option<&str>,
    cancel: &Cancellation,
) -> Result<Loaded, Error> {
    let mut budget = crate::max_pdf_bytes();
    let (path, before, bytes) = pdf_tools::read_pdf(path, &mut budget, cancel)?;
    let (mut doc, protected) = pdf_tools::parse(&bytes, password.filter(|p| !p.is_empty()))?;
    doc.encryption_state = None;
    let pages = doc.get_pages().len();
    if pages == 0 {
        return Err(Error::InvalidInput(
            "This PDF has no readable pages.".into(),
        ));
    }
    if pages > MAX_EDIT_PAGES {
        return Err(Error::InvalidInput(format!(
            "These tools open PDFs with up to {MAX_EDIT_PAGES} pages."
        )));
    }
    Ok(Loaded {
        path,
        before,
        doc,
        protected,
    })
}

/// Whether any object is a signature dictionary.
pub(crate) fn signed(doc: &Document) -> bool {
    let is_signature = |d: &lopdf::Dictionary| d.has(b"ByteRange") && d.has(b"Contents");
    doc.objects.values().any(|object| {
        object.as_dict().is_ok_and(|d| {
            is_signature(d)
                || d.get(b"V")
                    .and_then(Object::as_dict)
                    .is_ok_and(is_signature)
        })
    })
}

fn frames(doc: &Document) -> Vec<Frame> {
    doc.get_pages()
        .into_values()
        .map(|id| Frame::of(doc, id))
        .collect()
}

/// Reports page geometry, form fields and signature state.
pub fn inspect_pdf_edit(
    request: &PdfEditInspectRequest,
    cancel: &Cancellation,
) -> Result<PdfEditInfo, Error> {
    if request.protocol != 1 || request.operation != PdfEditOperation::PdfEditInspect {
        return Err(options_error("Unsupported operation protocol."));
    }
    let source = load(&request.input, request.password.as_deref(), cancel)?;
    let xfa = forms::xfa(&source.doc);
    let fields = if xfa == PdfXfa::Only {
        Vec::new()
    } else {
        forms::describe(&source.doc)?
    };
    Ok(PdfEditInfo {
        pages: frames(&source.doc)
            .iter()
            .map(|f| PdfPageGeometry {
                width: f.width,
                height: f.height,
                rotate: f.rotate,
            })
            .collect(),
        digitally_signed: signed(&source.doc),
        protected: source.protected,
        xfa,
        fields,
    })
}

/// Trailer entries that describe the old file layout.
const STALE_TRAILER: [&[u8]; 9] = [
    b"Prev",
    b"XRefStm",
    b"Type",
    b"W",
    b"Index",
    b"Filter",
    b"Length",
    b"DecodeParms",
    b"Encrypt",
];

/// Applies one editing action and saves the checked result as a new file.
pub fn edit_pdf(
    request: &PdfEditRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<PdfEditCompleted, Error> {
    if request.protocol != 1 || request.operation != PdfEditOperation::PdfEdit {
        return Err(options_error("Unsupported operation protocol."));
    }
    if let Some(protect) = &request.protect {
        pdf_tools::validate_protection(protect)?;
    }
    let stage = |name: &str| {
        progress(PdfToolProgress {
            stage: name.into(),
            completed: 0,
            total: 1,
        })
    };
    stage("reading");
    let source = load(&request.input, request.password.as_deref(), cancel)?;
    if forms::xfa(&source.doc) == PdfXfa::Only {
        return Err(Error::InvalidInput(
            "This PDF is an XFA form, which only some Adobe software can display or fill. Filewirl can't edit it.".into(),
        ));
    }
    let mut warnings = Vec::new();
    if signed(&source.doc) {
        warnings.push(SIGNED_WARNING.to_owned());
    }
    if source.protected && request.protect.is_none() {
        warnings.push("The saved copy is not password-protected.".to_owned());
    }
    let mut doc = source.doc.clone();
    let suffix = match &request.action {
        PdfEditAction::Place { .. } => "-marked",
        PdfEditAction::ImageWatermark(_) => "-watermarked",
        PdfEditAction::FillForm { .. } => "-filled",
        PdfEditAction::Redact { .. } => "-redacted",
        PdfEditAction::Resize { .. } => "-resized",
    };
    let options = PdfWriteOptions {
        name: request.name.clone(),
        ..PdfWriteOptions::default()
    };
    let stem = pdf_tools::output_stem(&options, &source.path, suffix)?;
    let mut naming =
        pdf_tools::PdfToolRequest::new(crate::PdfToolOperation::PdfOrganize, Vec::new());
    naming.output_dir = request.output_dir.clone();
    let directory = pdf_tools::output_directory(&naming, &source.path)?;

    stage("editing");
    let mut extra_inputs = Vec::new();
    match &request.action {
        PdfEditAction::Place { items } => {
            extra_inputs = place::apply(&mut doc, items, cancel)?;
        }
        PdfEditAction::ImageWatermark(mark) => {
            extra_inputs = place::watermark(&mut doc, mark, cancel)?;
        }
        PdfEditAction::FillForm { values, flatten } => {
            forms::fill(&mut doc, values, *flatten, &mut warnings, cancel)?;
        }
        PdfEditAction::Redact {
            areas,
            dpi,
            color,
            every_page,
        } => {
            let settings = redact::Settings {
                areas,
                dpi: *dpi,
                color: *color,
                every_page: *every_page,
            };
            doc = redact::apply(doc, &settings, &mut warnings, cancel, progress)?;
        }
        PdfEditAction::Resize {
            size,
            orientation,
            fit,
            pages,
        } => resize::apply(&mut doc, *size, *orientation, *fit, pages, cancel)?,
    }
    cancel.check()?;
    for key in STALE_TRAILER {
        doc.trailer.remove(key);
    }
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();
    let expected = frames(&doc);
    if let Some(protect) = &request.protect {
        pdf_tools::protect(&mut doc, protect)?;
    }
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| Error::Pdf(e.to_string()))?;

    stage("validating");
    let password = request.protect.as_ref().map(|p| p.password.as_str());
    let (saved, _) = pdf_tools::parse(&bytes, password).map_err(|_| Error::InvalidOutput)?;
    let actual = frames(&saved);
    if actual.len() != expected.len() || actual.iter().zip(&expected).any(|(a, b)| !a.matches(b)) {
        return Err(Error::InvalidOutput);
    }
    match &request.action {
        PdfEditAction::FillForm { values, flatten } => forms::verify(&saved, values, *flatten)?,
        PdfEditAction::Redact { .. } => redact::verify(&saved)?,
        _ => {}
    }
    codec::unchanged(&source.path, &source.before)?;
    for (path, before) in &extra_inputs {
        codec::unchanged(path, before)?;
    }
    stage("saving");
    let output = output::commit(
        &bytes,
        &source.path,
        &directory,
        "pdf",
        Some(&stem),
        output::Audience::of(
            std::iter::once(&source.path).chain(extra_inputs.iter().map(|(p, _)| p)),
        ),
        cancel,
    )?;
    Ok(PdfEditCompleted {
        output,
        pages: actual.len() as u32,
        bytes: bytes.len() as u64,
        warnings,
    })
}
