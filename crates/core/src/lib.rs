//! Offline operations shared by desktop entry points and the CLI.
//! Inputs are read-only; results are decoded before an exclusive final commit.
mod adjustments;
mod animation;
pub use animation::{
    extract_animation_frame, extract_animation_frames, extract_animation_frames_with_progress,
    inspect_animation, preview_animation_frame,
};
#[cfg(target_os = "macos")]
mod avf;
mod codec;
mod combine;
pub mod dpi;
#[cfg(windows)]
mod mf;
mod modern;
pub mod resources;
pub mod scratch;
mod split;
mod system_codec;
mod system_frames;
pub use combine::*;
pub use split::*;
pub mod colour;
pub mod files;
mod geometry;
mod gif;
mod ico;
mod image_pdf;
mod isolate;
mod label;
pub mod memory;
pub use isolate::isolate_decoders;

/// Whether macOS's video system never answered a thread of this process.
#[cfg(target_os = "macos")]
pub fn video_system_stuck() -> bool {
    avf::left_behind()
}

mod metadata;
mod naming;
mod ocr;
pub use ocr::ocr_languages;
mod output;
mod overlay;
mod palette;
mod pdf_carry;
mod pdf_edit;
mod pdf_header;
mod pdf_images;
mod pdf_page_labels;
mod pdf_render;
mod pdf_repack;
pub mod pdf_stamp;
mod pdf_tools;
mod redact;
pub use image_pdf::*;
pub use pdf_edit::*;
pub use pdf_header::{PdfHeaderFooter, PdfMarginText};
pub use pdf_render::*;
pub use pdf_stamp::{PdfPageNumbers, PdfStamp, PdfStampPosition, PdfTextWatermark};
pub use pdf_tools::*;
mod preview;
mod streamed_resize;
mod svg;
mod tiff_in;
mod tools;
mod types;
pub use tools::{CATEGORIES, ToolCapability, compatible_tools, tool_capabilities};
mod turn;
pub use turn::straightened;
mod watermark;
mod webp_lossy;
pub mod wirl;

pub use codec::{
    convert, inspect, inspect_metadata, make_detail, make_preview, palette, tiff_rgb_profile,
};
pub use types::*;

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct Cancellation(AtomicBool);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn check(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Relaxed) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

// Inspect before opening special files, then verify the opened handle as well.
// O_NONBLOCK closes the replacement-with-FIFO race on Unix without affecting regular files.
fn open_regular(path: &Path) -> Result<File, Error> {
    if !fs::metadata(path)?.is_file() {
        return Err(Error::InvalidInput("Choose a regular file.".into()));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::InvalidInput("Choose a regular file.".into()));
    }
    Ok(file)
}

/// Streaming SHA-256; does not load a file into memory or alter it.
/// Whether decoding this file's pixels should happen in a worker process.
/// The AV1 decoder reaches C-ABI code where a fault on a damaged file
/// aborts its process instead of returning an error.
pub fn decodes_out_of_process(path: &Path) -> bool {
    // Never open a FIFO or device here: opening one can block.
    if !fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let mut header = [0; 64];
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let mut read = 0;
    let mut file = file.take(64);
    while let Ok(n) = file.read(&mut header[read..]) {
        if n == 0 {
            break;
        }
        read += n;
    }
    matches!(
        modern::sniff(&header[..read]),
        Some(Format::Avif | Format::Heif)
    )
}
pub fn checksum(path: &Path, cancel: &Cancellation) -> Result<String, Error> {
    checksum_with_progress(path, cancel, |_, _| {}).map(|result| result.sha256)
}

/// Hash a regular file with fixed-size reads. Observable source changes are rejected;
/// no input or output file is ever written. Progress reports bytes, not time.
pub fn checksum_with_progress(
    path: &Path,
    cancel: &Cancellation,
    mut progress: impl FnMut(u64, u64),
) -> Result<ChecksumInfo, Error> {
    cancel.check()?;
    let mut file = open_regular(path)?;
    let before = file.metadata()?;
    let mut completed = 0u64;
    progress(0, before.len());
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        cancel.check()?;
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        completed = completed.checked_add(n as u64).ok_or(Error::InputChanged)?;
        if completed > before.len() {
            return Err(Error::InputChanged);
        }
        hash.update(&buf[..n]);
        progress(completed, before.len());
    }
    cancel.check()?;
    let after = file.metadata()?;
    let current = fs::metadata(path)?;
    if completed != before.len()
        || after.len() != before.len()
        || after.modified().ok() != before.modified().ok()
        || current.len() != after.len()
        || current.modified().ok() != after.modified().ok()
    {
        return Err(Error::InputChanged);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if current.dev() != after.dev() || current.ino() != after.ino() {
            return Err(Error::InputChanged);
        }
    }
    let digest = hash.finalize();
    let mut text = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in digest {
        text.push(HEX[(byte >> 4) as usize] as char);
        text.push(HEX[(byte & 15) as usize] as char);
    }
    Ok(ChecksumInfo {
        sha256: text,
        bytes: completed,
    })
}

pub fn capabilities() -> Vec<Capability> {
    Format::outputs()
        .into_iter()
        .map(|format| Capability {
            id: format!("image.{}", format.extension()),
            input_formats: Format::inputs(),
            output_format: format,
            description: match format {
                Format::Webp => {
                    "Static WebP: lossless by default, explicit lossy RGB with lossless alpha"
                }
                Format::Jpeg => "JPEG with explicit quality and alpha background",
                Format::Png => "Static PNG",
                Format::Tiff => "Single-page lossless 8-bit TIFF",
                Format::Bmp => "Lossless sRGB BMP (explicit sRGB conversion for profiled inputs)",
                Format::Gif => {
                    "Single-frame GIF with colour quantization and explicit partial-alpha policy"
                }
                Format::Avif => "Still AVIF with quality, tagged sRGB; colour profiles are converted to sRGB and EXIF is not retained",
                Format::Jxl => "Lossless 8-bit JPEG XL, tagged sRGB; colour profiles are converted to sRGB and EXIF is not retained",
                Format::Heif => "Single HEIC image through the system encoder, with quality, written as sRGB; colour profiles are converted to sRGB and EXIF is not retained",
                Format::Svg | Format::Jp2 => {
                    unreachable!("input-only format")
                }
                Format::Ico => {
                    "ICO with PNG images up to 256 pixels; imports select the largest image"
                }
            }
            .into(),
            supports_crop: true,
            supports_metadata_retention: !matches!(
                format,
                Format::Bmp
                    | Format::Ico
                    | Format::Gif
                    | Format::Avif
                    | Format::Jxl
                    | Format::Heif
            ),
            supports_output_directory: true,
            supports_name_template: true,
            supports_text_watermark: true,
            supports_image_watermark: true,
            supports_icc: format.supports_icc(),
            supports_canvas: true,
            supports_border: true,
            supports_colour_adjustments: true,
            supports_resize_percent: true,
            supports_exact_resize: true,
            supports_quality: matches!(
                format,
                Format::Jpeg | Format::Webp | Format::Avif | Format::Heif
            ),
            quality_requires_lossy: format == Format::Webp,
            webp_encoder: (format == Format::Webp).then(crate::webp_lossy::version),
            supports_icon_sizes: format == Format::Ico,
            gif_transparency: if format == Format::Gif {
                vec!["preserve".into(), "threshold".into(), "matte".into()]
            } else {
                vec![]
            },
            webp_compression: if format == Format::Webp {
                vec![WebpCompression::Lossless, WebpCompression::Lossy]
            } else {
                vec![]
            },
            lossy_webp_max_pixels: (format == Format::Webp).then_some(MAX_LOSSY_WEBP_PIXELS),
            png_compression: if format == Format::Png {
                vec![
                    PngCompression::Fast,
                    PngCompression::Balanced,
                    PngCompression::High,
                ]
            } else {
                vec![]
            },
            supports_target_bytes: matches!(format, Format::Jpeg | Format::Webp | Format::Avif),
            target_requires_lossy: format == Format::Webp,
            animation: false,
        })
        .collect()
}
