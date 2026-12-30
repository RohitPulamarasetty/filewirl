//! Page pictures drawn with the pure-Rust hayro rasteriser: small JPEG
//! previews returned in memory, and full-resolution PNG or JPEG exports that
//! are staged and committed without replacing existing files.
use crate::{
    Cancellation, Error, PdfToolCompleted, PdfToolOperation, PdfToolProgress, PdfToolRequest,
    output,
    pdf_tools::{options_error, output_directory, output_stem, read_pdf, split_parts},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::{ImageEncoder, RgbImage, codecs::jpeg::JpegEncoder};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs::OpenOptions, io::Write};

/// Most pages drawn in one request.
pub const MAX_RENDER_PAGES: usize = 64;
/// The base64 pictures of one reply stay under this many bytes, well inside the
/// 32 MiB line Studio reads. Pages that don't fit are left for a later request.
const REPLY_BUDGET: usize = 6 * 1024 * 1024;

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
    let mut budget = crate::max_pdf_bytes();
    let (_, _, bytes) = read_pdf(input, &mut budget, cancel)?;
    let pdf = open(bytes, request)?;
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

fn open(bytes: Vec<u8>, request: &PdfToolRequest) -> Result<Pdf, Error> {
    let password = request.passwords.first().map(String::as_str).unwrap_or("");
    Pdf::new_with_password(bytes, password).map_err(|e| match e {
        LoadPdfError::Decryption(_) => Error::PasswordRequired(if password.is_empty() {
            "This PDF is protected. Enter its password to open it.".into()
        } else {
            "That password doesn't open this PDF.".into()
        }),
        LoadPdfError::Invalid => Error::InvalidInput("This file isn't a readable PDF.".into()),
    })
}

/// Longest side of one exported page picture.
pub const MAX_EXPORT_EDGE: u32 = 30_000;
/// Most pixels in one exported page picture: an A0 poster at 300 pixels per
/// inch has 140 million.
pub const MAX_EXPORT_PIXELS: u64 = 200_000_000;
/// Most pages exported in one task.
pub const MAX_EXPORT_PAGES: usize = crate::pdf_tools::MAX_PDF_PAGES;

/// Saves the chosen pages of one PDF as PNG or JPEG images at a resolution in
/// pixels per inch. One page becomes one file beside the PDF; several pages
/// become a new folder of numbered images. The PDF is never modified.
pub(crate) fn export_images(
    request: &PdfToolRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(PdfToolProgress),
) -> Result<PdfToolCompleted, Error> {
    let export = request
        .export
        .as_ref()
        .ok_or_else(|| options_error("Choose how to save the pages."))?;
    let extension = match export.format.as_str() {
        "png" => "png",
        "jpeg" | "jpg" => "jpg",
        _ => return Err(options_error("Save pages as PNG or JPEG.")),
    };
    if !(36..=600).contains(&export.dpi) {
        return Err(options_error(
            "Choose a resolution from 36 to 600 pixels per inch.",
        ));
    }
    if !(30..=100).contains(&export.quality) {
        return Err(options_error("Choose a JPEG quality from 30 to 100."));
    }
    let input = match request.inputs.as_slice() {
        [input] => input,
        _ => return Err(options_error("Save pages of one PDF at a time.")),
    };
    progress(PdfToolProgress {
        stage: "reading".into(),
        completed: 0,
        total: 1,
    });
    let mut budget = crate::max_pdf_bytes();
    let (path, before, bytes) = read_pdf(input, &mut budget, cancel)?;
    let source_bytes = bytes.len() as u64;
    let pdf = open(bytes, request)?;
    let pages = pdf.pages();
    let count = pages.len();
    if count == 0 {
        return Err(Error::InvalidInput("This PDF has no pages.".into()));
    }
    // Ranges reuse the split rules, so page numbers are checked the same way.
    let chosen: Vec<usize> = if export.pages.is_empty() {
        (0..count).collect()
    } else {
        let ranges = crate::PdfSplit::Ranges {
            ranges: export.pages.clone(),
        };
        let mut set = BTreeSet::new();
        for (first, last) in split_parts(&ranges, count)? {
            set.extend(first..=last);
        }
        set.into_iter().collect()
    };
    if chosen.len() > MAX_EXPORT_PAGES {
        return Err(options_error(&format!(
            "Save up to {MAX_EXPORT_PAGES} pages at a time."
        )));
    }
    let directory = output_directory(request, &path)?;
    let stem = output_stem(&request.options, &path, "")?;
    let width = count.to_string().len();
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let scale = f32::from(export.dpi) / 72.;
    let draw = |index: usize| -> Result<Vec<u8>, Error> {
        let page = &pages[index];
        let (w, h) = page.render_dimensions();
        if !(w.is_finite() && h.is_finite() && w >= 1. && h >= 1.) {
            return Err(Error::InvalidInput(format!(
                "Page {} has no visible size.",
                index + 1
            )));
        }
        let (pw, ph) = ((w * scale).ceil() as u64, (h * scale).ceil() as u64);
        if pw.max(ph) > u64::from(MAX_EXPORT_EDGE) || pw * ph > MAX_EXPORT_PIXELS {
            return Err(options_error(&format!(
                "Page {} would be {pw} × {ph} pixels at {} ppi. Choose a lower resolution.",
                index + 1,
                export.dpi
            )));
        }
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
        let rgb: Vec<u8> = pixmap
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect();
        let image = RgbImage::from_raw(w, h, rgb).ok_or(Error::InvalidOutput)?;
        let mut out = Vec::new();
        if extension == "png" {
            image::codecs::png::PngEncoder::new(&mut out).write_image(
                image.as_raw(),
                w,
                h,
                image::ExtendedColorType::Rgb8,
            )?;
        } else {
            JpegEncoder::new_with_quality(&mut out, export.quality).encode_image(&image)?;
        }
        // Each written picture must decode back to the drawn size.
        let check = crate::codec::read_back(&out)?;
        if check.width() != w || check.height() != h {
            return Err(Error::InvalidOutput);
        }
        Ok(out)
    };
    let name = |index: usize| {
        let mut name = stem.clone();
        name.push(format!("-page-{:0width$}", index + 1));
        name
    };
    let total = chosen.len();
    if total == 1 {
        progress(PdfToolProgress {
            stage: "writing".into(),
            completed: 0,
            total,
        });
        let bytes = draw(chosen[0])?;
        crate::codec::unchanged(&path, &before)?;
        let output = output::commit(
            &bytes,
            &path,
            &directory,
            extension,
            Some(&name(chosen[0])),
            output::Audience::of([&path]),
            cancel,
        )?;
        return Ok(PdfToolCompleted {
            output,
            files: 1,
            pages: 1,
            bytes: bytes.len() as u64,
            directory: false,
            source_bytes,
            images_recompressed: 0,
            notes: Vec::new(),
        });
    }
    let stage = tempfile::Builder::new()
        .prefix(".filewirl-pdf-")
        .tempdir_in(&directory)?;
    let mut written = 0;
    for (done, &index) in chosen.iter().enumerate() {
        cancel.check()?;
        progress(PdfToolProgress {
            stage: "writing".into(),
            completed: done,
            total,
        });
        let bytes = draw(index)?;
        let mut file = name(index);
        file.push(format!(".{extension}"));
        let mut handle = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(stage.path().join(&file))?;
        handle.write_all(&bytes)?;
        handle.sync_all()?;
        written += bytes.len() as u64;
    }
    progress(PdfToolProgress {
        stage: "validating".into(),
        completed: total,
        total,
    });
    if output::staged_count(stage.path())? != total {
        return Err(Error::InvalidOutput);
    }
    crate::codec::unchanged(&path, &before)?;
    let mut folder = stem;
    folder.push("-images");
    let output = output::commit_directory(
        stage,
        &directory,
        &folder,
        output::Audience::of([&path]),
        cancel,
    )?;
    Ok(PdfToolCompleted {
        output,
        files: total as u32,
        pages: total as u32,
        bytes: written,
        directory: true,
        source_bytes,
        images_recompressed: 0,
        notes: Vec::new(),
    })
}
