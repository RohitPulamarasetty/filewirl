//! `filewirl pdf …` commands and the PDF worker protocol.
use crate::{emit, safe_message, worker_gate};
use clap::{Args, Subcommand};
use filewirl_core::{
    Cancellation, Error, PdfMetadataEdit, PdfPageRun, PdfSplit, PdfToolOperation, PdfToolRequest,
    PdfWriteOptions, edit_pdfs, inspect_pdfs,
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Subcommand)]
pub enum PdfCommand {
    /// Show page counts, page sizes and document details without writing.
    Info {
        #[arg(required = true)]
        input: Vec<PathBuf>,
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
    /// Split one PDF into a folder of new PDFs.
    Split {
        input: PathBuf,
        /// Pages per file; one by default.
        #[arg(long, conflicts_with = "ranges")]
        every: Option<u32>,
        /// One file per range, such as `1-3,4,5-9`.
        #[arg(long)]
        ranges: Option<String>,
        #[command(flatten)]
        write: WriteArgs,
    },
}

#[derive(Args)]
pub struct WriteArgs {
    #[arg(long)]
    output_dir: Option<PathBuf>,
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
        }
    }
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

fn request(operation: PdfToolOperation, inputs: Vec<PathBuf>, write: &WriteArgs) -> PdfToolRequest {
    PdfToolRequest {
        protocol: 1,
        operation,
        inputs,
        pages: vec![],
        split: None,
        options: write.options(),
        output_dir: write.output_dir.clone(),
    }
}

fn inspect_request(inputs: Vec<PathBuf>) -> PdfToolRequest {
    PdfToolRequest {
        protocol: 1,
        operation: PdfToolOperation::PdfInspect,
        inputs,
        pages: vec![],
        split: None,
        options: PdfWriteOptions::default(),
        output_dir: None,
    }
}

fn page_count(input: &Path, cancel: &Cancellation) -> Result<u32, Error> {
    let info = inspect_pdfs(&inspect_request(vec![input.to_path_buf()]), cancel)?;
    Ok(info.documents[0].pages)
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
        PdfCommand::Info { input } => {
            return match inspect_pdfs(&inspect_request(input), cancel) {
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
                match page_count(path, cancel) {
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
            let count = match page_count(&input, cancel) {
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
        PdfCommand::Split {
            input,
            every,
            ranges,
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

/// Runs one PDF request from a native frontend over the worker protocol.
pub fn worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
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
    let _lease = match worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => return failed(error.code(), safe_message(&error)),
    };
    let result = if request.operation == PdfToolOperation::PdfInspect {
        emit(&json!({"protocol":1,"event":"stage","stage":"reading"}));
        inspect_pdfs(&request, cancel).map(|r| json!(r))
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
