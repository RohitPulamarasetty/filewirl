//! `filewirl pdf …` commands and the PDF worker protocol.
use crate::{emit, safe_message, worker_gate};
use clap::{Args, Subcommand};
use filewirl_core::{
    Cancellation, Error, PdfImageExport, PdfImageQuality, PdfMetadataEdit, PdfPageNumbers,
    PdfPageRun, PdfProtection, PdfSplit, PdfStamp, PdfStampPosition, PdfTextWatermark,
    PdfToolOperation, PdfToolRequest, PdfWriteOptions, edit_pdfs, inspect_pdfs, render_pdf,
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Subcommand)]
pub enum PdfCommand {
    #[command(flatten)]
    Edit(crate::pdf_edit::EditCommand),
    /// Show page counts, page sizes and document details without writing.
    Info {
        #[arg(required = true)]
        input: Vec<PathBuf>,
        /// Password for protected files, used for every input.
        #[arg(long)]
        password: Option<String>,
    },
    /// Make a PDF smaller. Without --pictures only lossless repacking is used.
    Compress {
        input: PathBuf,
        /// Re-save pictures: `high` (quality 85, up to 3000 px), `balanced`
        /// (70, 2000 px) or `small` (50, 1400 px).
        #[arg(long, value_parser = ["high", "balanced", "small"])]
        pictures: Option<String>,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Write a copy that needs a password to open (AES-256).
    Protect {
        input: PathBuf,
        /// The password needed to open the copy.
        #[arg(long)]
        new_password: String,
        /// Owner password for full rights; random when omitted.
        #[arg(long)]
        owner_password: Option<String>,
        #[arg(long)]
        no_print: bool,
        #[arg(long)]
        no_copy: bool,
        /// Let people holding only the open password edit, comment, fill forms
        /// and rearrange pages (by default they may not).
        #[arg(long)]
        allow_edit: bool,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Write an unprotected copy of a protected PDF, given its password.
    Unlock {
        input: PathBuf,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Combine PDFs in order into one new PDF.
    Merge {
        #[arg(required = true, num_args = 2..)]
        input: Vec<PathBuf>,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Keep, reorder, repeat or rotate pages into one new PDF.
    ///
    /// PAGES is a comma-separated list of `[FILE:]FIRST[-LAST][@DEGREES]`,
    /// for example `3,1-2@90` or `1:1-4,2:1`. FILE counts inputs from 1.
    Pages {
        #[arg(required = true)]
        input: Vec<PathBuf>,
        #[arg(long)]
        pages: String,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Rotate every page, or the listed pages, by 90, 180 or 270 degrees.
    Rotate {
        input: PathBuf,
        #[arg(long, value_parser = parse_degrees)]
        degrees: u16,
        /// Pages to rotate, such as `1,3-5`; all pages by default.
        #[arg(long)]
        pages: Option<String>,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Save pages as PNG or JPEG pictures in a new folder.
    Images {
        input: PathBuf,
        #[arg(long, value_parser = ["png", "jpeg", "jpg"], default_value = "png")]
        to: String,
        /// Pixels per inch, 36 to 600.
        #[arg(long, default_value_t = 150)]
        dpi: u16,
        /// JPEG quality, 30 to 100.
        #[arg(long, default_value_t = 90)]
        quality: u8,
        /// Pages to save, such as `1,3-5`; all pages by default.
        #[arg(long)]
        pages: Option<String>,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Add page numbers, such as `3` or `Page 3 of 12`.
    Number {
        input: PathBuf,
        /// `{n}` is the page number, `{total}` the last number given (the page
        /// count unless --start or --skip-first changes the numbering).
        #[arg(long, default_value = "{n}")]
        format: String,
        #[arg(long, value_parser = parse_position, default_value = "bottom-center")]
        position: PdfStampPosition,
        /// Text size in points.
        #[arg(long, default_value_t = 11.0)]
        size: f32,
        /// The first page's number.
        #[arg(long, default_value_t = 1)]
        start: u32,
        /// Leave the first page (a cover) unnumbered.
        #[arg(long)]
        skip_first: bool,
        /// Pad numbers with zeros to this many digits, as in Bates numbering.
        #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=12))]
        digits: u8,
        /// Text colour, RRGGBB.
        #[arg(long, value_parser = parse_colour, default_value = "000000")]
        colour: [u8; 3],
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Stamp text such as DRAFT or CONFIDENTIAL across pages.
    Watermark {
        input: PathBuf,
        #[arg(long)]
        text: String,
        /// Text size in points.
        #[arg(long, default_value_t = 60.0)]
        size: f32,
        /// 5 to 100 percent.
        #[arg(long, default_value_t = 25)]
        opacity: u8,
        /// Horizontal instead of corner to corner.
        #[arg(long)]
        straight: bool,
        /// Turn the text by this many degrees anticlockwise.
        #[arg(long, conflicts_with = "straight", allow_negative_numbers = true)]
        angle: Option<f32>,
        /// Repeat the text over the whole page.
        #[arg(long)]
        tile: bool,
        /// Space between repeated texts in points.
        #[arg(long, default_value_t = 80.0, requires = "tile")]
        gap: f32,
        /// Draw under the page's own content.
        #[arg(long)]
        behind: bool,
        #[arg(long, value_parser = parse_position, default_value = "center")]
        position: PdfStampPosition,
        /// Text colour, RRGGBB.
        #[arg(long, value_parser = parse_colour, default_value = "808080")]
        colour: [u8; 3],
        /// Pages to stamp, such as `1,3-5`; all pages by default.
        #[arg(long)]
        pages: Option<String>,
        #[command(flatten)]
        write: WriteArgs,
    },
    /// Split one PDF into a folder of new PDFs.
    Split {
        input: PathBuf,
        /// Pages per file; one by default.
        #[arg(long, conflicts_with = "ranges")]
        every: Option<u32>,
        /// One file per range, such as `1-3,4,5-9`.
        #[arg(long)]
        ranges: Option<String>,
        /// One file per top-level bookmark, named after it.
        #[arg(long, conflicts_with_all = ["every", "ranges", "max_size"])]
        bookmarks: bool,
        /// Fill files up to this many megabytes (1 MB is 1,000,000 bytes).
        #[arg(long, value_name = "MB", conflicts_with_all = ["every", "ranges"])]
        max_size: Option<f64>,
        #[command(flatten)]
        write: WriteArgs,
    },
}

#[derive(Args)]
pub struct WriteArgs {
    #[arg(long)]
    output_dir: Option<PathBuf>,
    /// Password that opens protected inputs.
    #[arg(long)]
    password: Option<String>,
    /// Output name without extension.
    #[arg(long)]
    name: Option<String>,
    /// Write streams as they are instead of compressing them losslessly.
    #[arg(long)]
    no_compress: bool,
    /// Remove the document information and XMP metadata.
    #[arg(long, conflicts_with_all = ["title", "author", "subject", "keywords"])]
    remove_metadata: bool,
    #[arg(long)]
    title: Option<String>,
    #[arg(long)]
    author: Option<String>,
    #[arg(long)]
    subject: Option<String>,
    #[arg(long)]
    keywords: Option<String>,
    /// Leave bookmarks out of the output.
    #[arg(long, conflicts_with = "bookmark_per_file")]
    no_bookmarks: bool,
    /// Add one bookmark per source file when merging.
    #[arg(long)]
    bookmark_per_file: bool,
}
impl WriteArgs {
    fn options(&self) -> PdfWriteOptions {
        let set = [&self.title, &self.author, &self.subject, &self.keywords];
        let metadata = if self.remove_metadata {
            PdfMetadataEdit::Remove
        } else if set.iter().any(|v| v.is_some()) {
            let text = |v: &Option<String>| v.clone().unwrap_or_default();
            PdfMetadataEdit::Set {
                title: text(&self.title),
                author: text(&self.author),
                subject: text(&self.subject),
                keywords: text(&self.keywords),
            }
        } else {
            PdfMetadataEdit::Keep
        };
        PdfWriteOptions {
            metadata,
            compress: !self.no_compress,
            name: self.name.clone(),
            bookmarks: !self.no_bookmarks,
            bookmark_per_file: self.bookmark_per_file,
            ..PdfWriteOptions::default()
        }
    }
}

fn parse_position(value: &str) -> Result<PdfStampPosition, String> {
    serde_json::from_value(json!(value.replace('-', "_"))).map_err(|_| {
        "use top-left, top-center, top-right, middle-left, center, middle-right, bottom-left, bottom-center or bottom-right".into()
    })
}

fn parse_colour(value: &str) -> Result<[u8; 3], String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("use a colour as RRGGBB, such as c00000".into());
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
    Ok([part(0), part(2), part(4)])
}

fn parse_degrees(value: &str) -> Result<u16, String> {
    match value.parse() {
        Ok(d @ (90 | 180 | 270)) => Ok(d),
        _ => Err("use 90, 180 or 270".into()),
    }
}

fn parse_range(value: &str) -> Result<(u32, u32), String> {
    let number = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("`{value}` is not a page or page range"))
    };
    match value.split_once('-') {
        Some((first, last)) => Ok((number(first)?, number(last)?)),
        None => number(value).map(|n| (n, n)),
    }
}

/// Parses `[FILE:]FIRST[-LAST][@DEGREES]` items into page runs.
pub fn parse_pages(value: &str) -> Result<Vec<PdfPageRun>, String> {
    value
        .split(',')
        .filter(|item| !item.trim().is_empty())
        .map(|item| {
            let (item, rotate) = match item.split_once('@') {
                Some((item, degrees)) => (item, parse_degrees(degrees.trim())?),
                None => (item, 0),
            };
            let (file, range) = match item.split_once(':') {
                Some((file, range)) => (
                    file.trim()
                        .parse::<u16>()
                        .ok()
                        .and_then(|f| f.checked_sub(1))
                        .ok_or_else(|| format!("`{file}` is not an input number"))?,
                    range,
                ),
                None => (0, item),
            };
            let (first, last) = parse_range(range)?;
            Ok(PdfPageRun(file, first, last, rotate))
        })
        .collect()
}

fn passwords(password: &Option<String>, count: usize) -> Vec<String> {
    password.iter().cloned().cycle().take(count).collect()
}

fn request(operation: PdfToolOperation, inputs: Vec<PathBuf>, write: &WriteArgs) -> PdfToolRequest {
    let mut request = PdfToolRequest::new(operation, inputs);
    request.passwords = passwords(&write.password, request.inputs.len());
    request.options = write.options();
    request.output_dir = write.output_dir.clone();
    request
}

fn inspect_request(inputs: Vec<PathBuf>, password: &Option<String>) -> PdfToolRequest {
    let mut request = PdfToolRequest::new(PdfToolOperation::PdfInspect, inputs);
    request.passwords = passwords(password, request.inputs.len());
    request
}

fn page_count(
    input: &Path,
    password: &Option<String>,
    cancel: &Cancellation,
) -> Result<u32, Error> {
    let info = inspect_pdfs(
        &inspect_request(vec![input.to_path_buf()], password),
        cancel,
    )?;
    Ok(info.documents[0].pages)
}

/// The whole document in one run, for tools that keep every page.
fn whole(
    input: PathBuf,
    write: &WriteArgs,
    cancel: &Cancellation,
) -> Result<PdfToolRequest, ExitCode> {
    let count = page_count(&input, &write.password, cancel).map_err(|e| fail(&e, e.code()))?;
    let mut request = request(PdfToolOperation::PdfOrganize, vec![input], write);
    request.pages = vec![PdfPageRun(0, 1, count, 0)];
    Ok(request)
}

fn fail(error: impl std::fmt::Display, code: &str) -> ExitCode {
    emit(&json!({"error":code,"message":safe_message(error)}));
    ExitCode::FAILURE
}

pub fn run(command: PdfCommand, cancel: &Cancellation) -> ExitCode {
    let _lease = match worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => return fail(&error, error.code()),
    };
    let request = match command {
        PdfCommand::Edit(command) => return crate::pdf_edit::run(command, cancel),
        PdfCommand::Info { input, password } => {
            return match inspect_pdfs(&inspect_request(input, &password), cancel) {
                Ok(info) => {
                    emit(&json!(info));
                    ExitCode::SUCCESS
                }
                Err(error) => fail(&error, error.code()),
            };
        }
        PdfCommand::Merge { input, write } => {
            let mut counts = Vec::with_capacity(input.len());
            for path in &input {
                match page_count(path, &write.password, cancel) {
                    Ok(count) => counts.push(count),
                    Err(error) => return fail(&error, error.code()),
                }
            }
            let mut request = request(PdfToolOperation::PdfOrganize, input, &write);
            request.pages = counts
                .iter()
                .enumerate()
                .map(|(file, &count)| PdfPageRun(file as u16, 1, count, 0))
                .collect();
            request
        }
        PdfCommand::Pages {
            input,
            pages,
            write,
        } => {
            let mut request = request(PdfToolOperation::PdfOrganize, input, &write);
            request.pages = match parse_pages(&pages) {
                Ok(pages) => pages,
                Err(message) => return fail(message, "invalid_options"),
            };
            request
        }
        PdfCommand::Rotate {
            input,
            degrees,
            pages,
            write,
        } => {
            let count = match page_count(&input, &write.password, cancel) {
                Ok(count) => count,
                Err(error) => return fail(&error, error.code()),
            };
            let chosen = match pages.as_deref().map(parse_pages).transpose() {
                Ok(chosen) => chosen,
                Err(message) => return fail(message, "invalid_options"),
            };
            let mut rotate = vec![false; count as usize];
            for PdfPageRun(_, first, last, _) in chosen.iter().flatten() {
                if *first == 0 || first > last || *last > count {
                    return fail("A page number is outside this PDF.", "invalid_options");
                }
                rotate[*first as usize - 1..*last as usize].fill(true);
            }
            if chosen.is_none() {
                rotate.fill(true);
            }
            let mut request = request(PdfToolOperation::PdfOrganize, vec![input], &write);
            for (index, rotated) in rotate.iter().enumerate() {
                let page = index as u32 + 1;
                let degrees = if *rotated { degrees } else { 0 };
                match request.pages.last_mut() {
                    Some(PdfPageRun(_, _, last, d)) if *d == degrees => *last = page,
                    _ => request.pages.push(PdfPageRun(0, page, page, degrees)),
                }
            }
            request
        }
        PdfCommand::Compress {
            input,
            pictures,
            write,
        } => {
            if write.no_compress {
                return fail(
                    "`pdf compress` always repacks streams to make the file smaller, so --no-compress has no meaning here. Use `pdf pages` or `pdf merge` with --no-compress to write streams as they are.",
                    "invalid_options",
                );
            }
            let mut request = match whole(input, &write, cancel) {
                Ok(request) => request,
                Err(code) => return code,
            };
            request.options.compress = true;
            request.options.repack = true;
            request.options.images = pictures.as_deref().map(|level| match level {
                "high" => PdfImageQuality {
                    quality: 85,
                    max_edge: 3000,
                },
                "small" => PdfImageQuality {
                    quality: 50,
                    max_edge: 1400,
                },
                _ => PdfImageQuality {
                    quality: 70,
                    max_edge: 2000,
                },
            });
            if write.name.is_none() {
                request.options.name = suffixed(&request.inputs[0], "-compressed");
            }
            request
        }
        PdfCommand::Protect {
            input,
            new_password,
            owner_password,
            no_print,
            no_copy,
            allow_edit,
            write,
        } => {
            let mut request = match whole(input, &write, cancel) {
                Ok(request) => request,
                Err(code) => return code,
            };
            request.options.protect = Some(PdfProtection {
                password: new_password,
                owner_password,
                print: !no_print,
                copy: !no_copy,
                edit: allow_edit,
            });
            if write.name.is_none() {
                request.options.name = suffixed(&request.inputs[0], "-protected");
            }
            request
        }
        PdfCommand::Unlock { input, write } => {
            let mut request = match whole(input, &write, cancel) {
                Ok(request) => request,
                Err(code) => return code,
            };
            if write.name.is_none() {
                request.options.name = suffixed(&request.inputs[0], "-unlocked");
            }
            request
        }
        PdfCommand::Images {
            input,
            to,
            dpi,
            quality,
            pages,
            write,
        } => {
            let ranges = match pages.as_deref().map(parse_pages).transpose() {
                Ok(chosen) => chosen
                    .unwrap_or_default()
                    .iter()
                    .map(|PdfPageRun(_, a, b, _)| [*a, *b])
                    .collect(),
                Err(message) => return fail(message, "invalid_options"),
            };
            let mut request = request(PdfToolOperation::PdfToImages, vec![input], &write);
            request.export = Some(PdfImageExport {
                format: if to == "jpg" { "jpeg".into() } else { to },
                dpi,
                quality,
                pages: ranges,
            });
            request
        }
        PdfCommand::Number {
            input,
            format,
            position,
            size,
            start,
            skip_first,
            digits,
            colour,
            write,
        } => {
            let mut request = match whole(input, &write, cancel) {
                Ok(request) => request,
                Err(code) => return code,
            };
            request.options.stamp = Some(PdfStamp {
                page_numbers: Some(PdfPageNumbers {
                    position,
                    format,
                    size,
                    start,
                    skip_first,
                    margin: 28.0,
                    color: colour,
                    digits,
                }),
                watermark: None,
                header_footer: None,
            });
            if write.name.is_none() {
                request.options.name = suffixed(&request.inputs[0], "-numbered");
            }
            request
        }
        PdfCommand::Watermark {
            input,
            text,
            size,
            opacity,
            straight,
            angle,
            tile,
            gap,
            behind,
            position,
            colour,
            pages,
            write,
        } => {
            let ranges = match pages.as_deref().map(parse_pages).transpose() {
                Ok(chosen) => chosen
                    .unwrap_or_default()
                    .iter()
                    .map(|PdfPageRun(_, a, b, _)| [*a, *b])
                    .collect(),
                Err(message) => return fail(message, "invalid_options"),
            };
            let mut request = match whole(input, &write, cancel) {
                Ok(request) => request,
                Err(code) => return code,
            };
            request.options.stamp = Some(PdfStamp {
                page_numbers: None,
                watermark: Some(PdfTextWatermark {
                    text,
                    size,
                    opacity: f32::from(opacity) / 100.0,
                    diagonal: !straight,
                    position,
                    margin: 28.0,
                    color: colour,
                    pages: ranges,
                    angle,
                    tile,
                    gap,
                    behind,
                }),
                header_footer: None,
            });
            if write.name.is_none() {
                request.options.name = suffixed(&request.inputs[0], "-watermarked");
            }
            request
        }
        PdfCommand::Split {
            input,
            every,
            ranges,
            bookmarks,
            max_size,
            write,
        } => {
            let mut request = request(PdfToolOperation::PdfSplit, vec![input], &write);
            request.split = Some(match (every, ranges) {
                (_, Some(ranges)) => {
                    match ranges
                        .split(',')
                        .filter(|r| !r.trim().is_empty())
                        .map(|r| parse_range(r).map(|(a, b)| [a, b]))
                        .collect()
                    {
                        Ok(ranges) => PdfSplit::Ranges { ranges },
                        Err(message) => return fail(message, "invalid_options"),
                    }
                }
                _ if bookmarks => PdfSplit::Bookmarks,
                _ if max_size.is_some() => PdfSplit::MaxSize {
                    bytes: (max_size.unwrap_or(0.0) * 1_000_000.0) as u64,
                },
                (Some(pages), None) => PdfSplit::Every { pages },
                (None, None) => PdfSplit::EveryPage,
            });
            request
        }
    };
    match edit_pdfs(&request, cancel, &|_| {}) {
        Ok(result) => {
            emit(&json!(result));
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error, error.code()),
    }
}

/// `input`'s file name without extension, plus `suffix`.
fn suffixed(input: &Path, suffix: &str) -> Option<String> {
    Some(format!("{}{suffix}", input.file_stem()?.to_string_lossy()))
}

/// Runs one PDF request from a native frontend over the worker protocol.
pub fn worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    if serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|v| {
        v["operation"]
            .as_str()
            .is_some_and(|op| op.starts_with("pdf_edit"))
    }) {
        return crate::pdf_edit::worker(bytes, cancel);
    }
    let failed = |error: &str, message: String| {
        emit(&json!({"protocol":1,"event":"failed","error":error,"message":message}));
        ExitCode::FAILURE
    };
    let request: PdfToolRequest = match serde_json::from_slice(bytes) {
        Ok(request) => request,
        Err(_) => {
            return failed("invalid_request", "Expected a typed PDF request.".into());
        }
    };
    if request.protocol != 1 {
        return failed("protocol_version", "Unsupported worker protocol.".into());
    }
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    // Opening a PDF or drawing its pages does not wait for a conversion to end.
    let line = match request.operation {
        PdfToolOperation::PdfInspect | PdfToolOperation::PdfRender => worker_gate::acquire_reading,
        _ => worker_gate::acquire,
    };
    let _lease = match line(cancel) {
        Ok(lease) => lease,
        Err(error) => return failed(error.code(), safe_message(&error)),
    };
    let result = if request.operation == PdfToolOperation::PdfInspect {
        emit(&json!({"protocol":1,"event":"stage","stage":"reading"}));
        inspect_pdfs(&request, cancel).map(|r| json!(r))
    } else if request.operation == PdfToolOperation::PdfRender {
        emit(&json!({"protocol":1,"event":"stage","stage":"drawing"}));
        render_pdf(&request, cancel).map(|r| json!(r))
    } else {
        edit_pdfs(&request, cancel, &|p| {
            emit(&json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}));
        })
        .map(|r| json!(r))
    };
    match result {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => failed(error.code(), safe_message(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_six_hex_digits_with_or_without_a_hash() {
        assert_eq!(parse_colour("c00000"), Ok([192, 0, 0]));
        assert_eq!(parse_colour("#00FF7f"), Ok([0, 255, 127]));
        for bad in ["", "red", "12345", "1234567", "gg0000"] {
            assert!(parse_colour(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn page_lists_parse_files_ranges_and_rotation() {
        assert_eq!(
            parse_pages("3, 1-2@90,2:4@270").unwrap(),
            vec![
                PdfPageRun(0, 3, 3, 0),
                PdfPageRun(0, 1, 2, 90),
                PdfPageRun(1, 4, 4, 270)
            ]
        );
        for bad in ["0", "1-x", "1@45", "0:1", "a"] {
            assert!(parse_pages(bad).is_err(), "{bad}");
        }
    }
}
