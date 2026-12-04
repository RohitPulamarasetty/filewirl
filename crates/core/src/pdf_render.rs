//! Page pictures for previews, drawn with the pure-Rust hayro rasteriser.
//! Nothing is written to disk; pages are returned as small JPEG pictures.
use crate::{Cancellation, Error, PdfToolOperation, PdfToolRequest, pdf_tools::read_pdf};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::{RgbImage, codecs::jpeg::JpegEncoder};
use serde::{Deserialize, Serialize};

/// Most pages drawn in one request.
pub const MAX_RENDER_PAGES: usize = 64;
/// The base64 pictures of one reply stay under this many bytes, so a reply
/// fits the worker's line limit. Pages that don't fit are left for a later
/// request.
const REPLY_BUDGET: usize = 180 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPagePicture {
    /// 1-based page number.
    pub page: u32,
    pub width: u32,
    pub height: u32,
    /// `data:image/jpeg;base64,…`
    pub picture: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfRendered {
    /// Pictures in request order; may stop early to respect the reply size.
    pub pages: Vec<PdfPagePicture>,
}

/// Draws the requested pages of one PDF, white-backed and fitted inside
/// `max_edge`, including the page's own rotation.
pub fn render_pdf(request: &PdfToolRequest, cancel: &Cancellation) -> Result<PdfRendered, Error> {
    let render_pages = request
        .render
        .as_ref()
        .filter(|_| request.operation == PdfToolOperation::PdfRender)
        .ok_or_else(|| Error::InvalidOptions("Expected pages to draw.".into()))?;
    let input = match request.inputs.as_slice() {
        [input] => input,
        _ => {
            return Err(Error::InvalidOptions(
                "Draw pages of one PDF at a time.".into(),
            ));
        }
    };
    if render_pages.pages.is_empty() || render_pages.pages.len() > MAX_RENDER_PAGES {
        return Err(Error::InvalidOptions(format!(
            "Draw 1 to {MAX_RENDER_PAGES} pages at a time."
        )));
    }
    if !(32..=2048).contains(&render_pages.max_edge) {
        return Err(Error::InvalidOptions(
            "Page pictures must be 32 to 2048 pixels.".into(),
        ));
    }
    let mut budget = crate::MAX_PDF_BYTES;
    let (_, _, bytes) = read_pdf(input, &mut budget, cancel)?;
    let password = request.passwords.first().map(String::as_str).unwrap_or("");
    let pdf = Pdf::new_with_password(bytes, password).map_err(|e| match e {
        LoadPdfError::Decryption(_) => Error::PasswordRequired(if password.is_empty() {
            "This PDF is protected. Enter its password to open it.".into()
        } else {
            "That password doesn't open this PDF.".into()
        }),
        LoadPdfError::Invalid => Error::InvalidInput("This file isn't a readable PDF.".into()),
    })?;
    let pages = pdf.pages();
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let mut out = Vec::with_capacity(render_pages.pages.len());
    let mut used = 0;
    for &number in &render_pages.pages {
        cancel.check()?;
        let page = number
            .checked_sub(1)
            .and_then(|i| pages.get(i as usize))
            .ok_or_else(|| Error::InvalidOptions("A page number is outside this PDF.".into()))?;
        let (width, height) = page.render_dimensions();
        if !(width.is_finite() && height.is_finite() && width >= 1. && height >= 1.) {
            return Err(Error::InvalidInput("A page has no visible size.".into()));
        }
        let scale = render_pages.max_edge as f32 / width.max(height);
        let pixmap = render(
            page,
            &cache,
            &interpreter,
            &settings,
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let (w, h) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
        // An opaque white background makes premultiplied and plain RGBA equal.
        let rgb: Vec<u8> = pixmap
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect();
        let image = RgbImage::from_raw(w, h, rgb).ok_or(Error::InvalidOutput)?;
        // Detailed large pages step down in quality until they fit one reply.
        let mut picture = String::new();
        for quality in [82, 68, 52, 38] {
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, quality).encode_image(&image)?;
            picture = format!("data:image/jpeg;base64,{}", STANDARD.encode(&jpeg));
            if picture.len() <= REPLY_BUDGET {
                break;
            }
        }
        if picture.len() > REPLY_BUDGET {
            return Err(Error::TooLarge);
        }
        if used + picture.len() > REPLY_BUDGET && !out.is_empty() {
            break;
        }
        used += picture.len();
        out.push(PdfPagePicture {
            page: number,
            width: w,
            height: h,
            picture,
        });
    }
    Ok(PdfRendered { pages: out })
}
