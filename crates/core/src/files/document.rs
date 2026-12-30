//! Document, e-book and slide conversion through the shared document model.
use super::doc::{self, Block, Doc, LeftOut, Span, tidy};
use super::pdf_text;
use super::picture::Picture;
use super::{
    Context, FileReport, FileToolCompleted, detect_format, office, pdf_writer, read_bounded, stem,
};
use crate::Error;
use std::path::Path;

pub(crate) const READS: &[&str] = &[
    "pdf", "docx", "docm", "odt", "rtf", "md", "txt", "html", "epub", "pptx", "pptm", "odp",
    "xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv",
];
pub(crate) const WRITES: &[&str] = &["pdf", "docx", "odt", "html", "md", "txt", "rtf"];

/// Larger files are converted as usual but not parsed just to be looked at.
const PREVIEW_INPUT_LIMIT: u64 = 40 * 1024 * 1024;

/// The words of a document or slide deck, cut to `limit` bytes, and whether
/// anything was cut. Layout, pictures and fonts are not part of it.
pub fn document_preview(path: &Path, limit: usize) -> Result<(String, bool), Error> {
    let size = std::fs::metadata(path)?;
    if !size.is_file() || size.len() > PREVIEW_INPUT_LIMIT {
        return Err(Error::InvalidInput(
            "This file is too large to preview. It can still be processed.".into(),
        ));
    }
    let mut text = doc::to_text(&read(path, false)?);
    let truncated = text.len() > limit;
    if truncated {
        let mut end = limit;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    Ok((text, truncated))
}

/// Read any supported document-like file into the model.
pub(crate) fn read(path: &Path, notes: bool) -> Result<Doc, Error> {
    let format = detect_format(path)?;
    let bytes = read_bounded(path)?;
    let text = |b: &[u8]| super::decode_text(b, None);
    let doc = match format.as_str() {
        "docx" | "docm" => office::read_docx(bytes)?,
        "odt" => office::read_odt(bytes)?,
        "pptx" | "pptm" => office::read_pptx(bytes, notes)?,
        "odp" => office::read_odp(bytes, notes)?,
        "epub" => office::read_epub(bytes)?,
        "rtf" => read_rtf(&bytes),
        "pdf" => read_pdf(&bytes)?,
        "md" => doc::from_markdown(&text(&bytes)?),
        "html" => doc::from_html(&text(&bytes)?),
        "txt" => doc::from_text(&text(&bytes)?),
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" | "csv" | "tsv" => super::sheet::as_doc(path)?,
        "doc" | "ppt" => {
            return Err(Error::InvalidInput(format!(
                "{} is a legacy binary Office file. Save it as {} in Word, PowerPoint, Pages or LibreOffice first.",
                super::display_name(path),
                if format == "doc" { "DOCX" } else { "PPTX" }
            )));
        }
        other if other.is_empty() || std::str::from_utf8(&bytes).is_ok() => {
            doc::from_text(&text(&bytes)?)
        }
        other => {
            return Err(Error::InvalidInput(format!(
                "{} ({other}) isn't a document Filewirl can read.",
                super::display_name(path)
            )));
        }
    };
    Ok(doc)
}

pub(crate) fn render_doc(
    doc: &Doc,
    to: &str,
    ctx: &Context,
    notices: &mut Vec<String>,
) -> Result<Vec<u8>, Error> {
    let bytes = render_unchecked(doc, to, ctx, notices)?;
    if matches!(to, "txt" | "md") && doc.blocks.iter().any(|b| matches!(b, Block::Image(_))) {
        notices.push(format!(
            "Pictures aren't kept in {}. Save as PDF, DOCX, ODT, RTF or HTML to keep them.",
            if to == "md" { "Markdown" } else { "plain text" }
        ));
    }
    if doc.lost_pictures > 0 {
        let (count, were) = match doc.lost_pictures {
            1 => ("1 picture".to_string(), "was left out: it is"),
            n => (format!("{n} pictures"), "were left out: they are"),
        };
        notices.push(format!(
            "{count} {were} linked from elsewhere or in a form Filewirl can't draw, such as EMF or SVG."
        ));
    }
    notices.extend(doc::left_out_notice(&doc.left_out));
    verify(&bytes, to)?;
    Ok(bytes)
}

fn render_unchecked(
    doc: &Doc,
    to: &str,
    ctx: &Context,
    notices: &mut Vec<String>,
) -> Result<Vec<u8>, Error> {
    let text_out = |s: String| -> Vec<u8> {
        let s = match ctx.options().line_endings.as_deref() {
            Some("crlf") => s.replace('\n', "\r\n"),
            _ => s,
        };
        s.into_bytes()
    };
    Ok(match to {
        "txt" => text_out(doc::to_text(doc)),
        "md" => text_out(doc::to_markdown(doc)),
        "html" => doc::to_html(doc).into_bytes(),
        "rtf" => write_rtf(doc).into_bytes(),
        "docx" => office::write_docx(doc)?,
        "odt" => office::write_odt(doc)?,
        "pdf" => {
            let page = match ctx.options().page.as_deref() {
                None | Some("a4") => (595.28, 841.89),
                Some("letter") => (612.0, 792.0),
                Some(_) => return Err(Error::InvalidOptions("Choose A4 or Letter pages.".into())),
            };
            let mut layout = pdf_writer::Layout {
                page,
                margin: 56.0,
                replaced: 0,
            };
            let bytes = pdf_writer::write_pdf(doc, &mut layout)?;
            if layout.replaced > 0 {
                let (count, them) = match layout.replaced {
                    1 => (
                        "1 character has no installed font that can draw it and was".into(),
                        "it",
                    ),
                    n => (
                        format!(
                            "{n} characters have no installed font that can draw them and were"
                        ),
                        "them",
                    ),
                };
                notices.push(format!(
                    "{count} shown as “?” in the PDF. Save as DOCX or HTML to keep {them}."
                ));
            }
            bytes
        }
        _ => unreachable!(),
    })
}

/// Validate a written document by reading it back.
fn verify(bytes: &[u8], to: &str) -> Result<(), Error> {
    let ok = match to {
        "pdf" => lopdf::Document::load_mem(bytes).is_ok_and(|d| !d.get_pages().is_empty()),
        "docx" => office::read_docx(bytes.to_vec()).is_ok(),
        "odt" => office::read_odt(bytes.to_vec()).is_ok(),
        "rtf" => bytes.starts_with(b"{\\rtf1"),
        _ => std::str::from_utf8(bytes).is_ok(),
    };
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidOutput)
    }
}

pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let notes = ctx.options().notes.unwrap_or(true);
    if ctx.options().combine.unwrap_or(false) && ctx.inputs().len() > 1 {
        return merge(ctx, done);
    }
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", i, total);
        let doc = read(input, notes)?;
        if doc.blocks.is_empty() {
            done.notices.push(format!(
                "{} has no readable text.",
                super::display_name(input)
            ));
        }
        let mut notices = Vec::new();
        let bytes = render_doc(&doc, &to, ctx, &mut notices)?;
        done.notices.extend(notices);
        if detect_format(input)? == "pdf" && !doc.blocks.is_empty() {
            done.notices.push(format!(
                "{}: only the text of a PDF is carried over, not its pictures or layout.",
                super::display_name(input)
            ));
        }
        let name = if total == 1 {
            ctx.options().name.as_deref()
        } else {
            None
        };
        ctx.publish(done, &bytes, input, &to, name)?;
    }
    ctx.step("converting", total, total);
    Ok(())
}

/// Join documents in order into one, each starting on a new page.
pub(crate) fn merge(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let notes = ctx.options().notes.unwrap_or(true);
    let mut merged = Doc::default();
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("reading", i, total);
        merged.append(read(input, notes)?, true);
    }
    let mut notices = Vec::new();
    let bytes = render_doc(&merged, &to, ctx, &mut notices)?;
    done.notices.extend(notices);
    let first = &ctx.inputs()[0];
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} combined", stem(first)));
    ctx.publish(done, &bytes, first, &to, Some(&name))?;
    ctx.step("reading", total, total);
    Ok(())
}

pub(crate) fn inspect(path: &Path, format: &str, report: &mut FileReport) -> Result<(), Error> {
    let doc = read(path, true)?;
    if let Some(title) = doc.inferred_title() {
        report.details.push(("Title".into(), title));
    }
    report
        .details
        .push(("Words".into(), doc.words().to_string()));
    let headings: Vec<String> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading(level, s) if *level <= 2 => Some(doc::spans_text(s)),
            _ => None,
        })
        .take(200)
        .collect();
    if matches!(format, "pptx" | "pptm" | "odp") {
        report
            .details
            .push(("Slides".into(), headings.len().to_string()));
    }
    let tables = doc
        .blocks
        .iter()
        .filter(|b| matches!(b, Block::Table(_)))
        .count();
    if tables > 0 {
        report.details.push(("Tables".into(), tables.to_string()));
    }
    report.items = headings;
    Ok(())
}

/// The text layer of a PDF, one page after another. Scanned pages without
/// text need OCR and come out empty.
fn read_pdf(bytes: &[u8]) -> Result<Doc, Error> {
    let pdf = pdf_text::open(bytes.to_vec(), None).map_err(|e| match e {
        Error::PasswordRequired(_) => {
            Error::PasswordRequired("Unlock this PDF first, then convert it.".into())
        }
        other => other,
    })?;
    let mut doc = Doc::default();
    for page in 1..=pdf.pages().len() as u32 {
        if page > 1 {
            doc.blocks.push(Block::PageBreak);
        }
        let text = pdf_text::page_text(&pdf, page);
        doc.blocks.extend(doc::from_text(&text).blocks);
    }
    while matches!(doc.blocks.last(), Some(Block::PageBreak)) {
        doc.blocks.pop();
    }
    Ok(doc)
}

// RTF -------------------------------------------------------------------------

/// The code page behind an RTF `\ansicpg` number or `\fcharset` value.
fn rtf_code_page(page: i32) -> Option<&'static encoding_rs::Encoding> {
    use encoding_rs::*;
    Some(match page {
        874 => WINDOWS_874,
        932 => SHIFT_JIS,
        936 => GBK,
        949 => EUC_KR,
        950 => BIG5,
        1250 => WINDOWS_1250,
        1251 => WINDOWS_1251,
        1252 => WINDOWS_1252,
        1253 => WINDOWS_1253,
        1254 => WINDOWS_1254,
        1255 => WINDOWS_1255,
        1256 => WINDOWS_1256,
        1257 => WINDOWS_1257,
        1258 => WINDOWS_1258,
        10000 => MACINTOSH,
        65001 => UTF_8,
        _ => return None,
    })
}

fn rtf_charset(charset: i32) -> Option<&'static encoding_rs::Encoding> {
    rtf_code_page(match charset {
        77 => 10000,
        128 => 932,
        129 => 949,
        134 => 936,
        136 => 950,
        161 => 1253,
        162 => 1254,
        163 => 1258,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        _ => return None,
    })
}

/// Text, paragraphs, bold, italic and PNG or JPEG pictures from RTF. Fields
/// keep their shown result; embedded objects are skipped.
pub(crate) fn read_rtf(bytes: &[u8]) -> Doc {
    #[derive(Clone, Copy, Default)]
    struct State {
        bold: bool,
        italic: bool,
        skip: bool,
        /// In a header or footer, which are read only to say they are left out.
        header: bool,
        uc: usize,
        /// Inside the font table, and the font being described or used.
        fonts: bool,
        font: i32,
        pict: bool,
    }
    let mut doc = Doc::default();
    let mut stack = vec![State {
        uc: 1,
        ..State::default()
    }];
    let mut spans: Vec<Span> = Vec::new();
    let headers = std::cell::RefCell::new(String::new());
    let mut comments = false;
    let mut pending_skip = 0usize;
    let mut page = encoding_rs::WINDOWS_1252;
    let mut fonts = std::collections::HashMap::new();
    // Bytes waiting to be decoded together: some code pages use two per letter.
    let mut waiting: Vec<u8> = Vec::new();
    let mut high_surrogate: Option<u32> = None;
    // The picture being read, as hexadecimal digits or raw bytes.
    let (mut hex, mut raw): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    let mut pictures: Vec<Vec<u8>> = Vec::new();
    let mut i = 0;
    let push = |spans: &mut Vec<Span>, s: &State, text: &str| {
        if s.skip || s.pict || s.fonts || text.is_empty() {
            return;
        }
        if s.header {
            headers.borrow_mut().push_str(text);
            return;
        }
        spans.push(Span {
            text: text.into(),
            bold: s.bold,
            italic: s.italic,
            ..Span::default()
        });
    };
    let flush = |doc: &mut Doc, spans: &mut Vec<Span>| {
        let content = tidy(std::mem::take(spans));
        if !content.iter().all(|s| s.text.trim().is_empty()) {
            doc.blocks.push(Block::Paragraph(content));
        }
    };
    while i < bytes.len() {
        let state = *stack.last().unwrap();
        let more_bytes = match bytes[i] {
            b'\\' => bytes.get(i + 1) == Some(&b'\''),
            b'{' | b'}' => false,
            _ => true,
        };
        if !more_bytes && !waiting.is_empty() {
            let encoding = fonts.get(&state.font).copied().unwrap_or(page);
            let (text, _) = encoding.decode_without_bom_handling(&waiting);
            push(&mut spans, &state, &text);
            waiting.clear();
        }
        match bytes[i] {
            b'{' => {
                stack.push(state);
                i += 1;
                // Ignorable destinations: {\*\...}
                if bytes.get(i..i + 2) == Some(b"\\*") {
                    stack.last_mut().unwrap().skip = true;
                }
            }
            b'}' => {
                if stack.len() > 1 {
                    stack.pop();
                }
                if state.pict && !stack.last().unwrap().pict && !state.skip && !state.header {
                    let data = if raw.is_empty() {
                        hex.as_chunks::<2>()
                            .0
                            .iter()
                            .filter_map(|p| {
                                u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()
                            })
                            .collect()
                    } else {
                        std::mem::take(&mut raw)
                    };
                    hex.clear();
                    flush(&mut doc, &mut spans);
                    doc.blocks.push(Block::Image(Picture::placeholder(
                        pictures.len().to_string(),
                        None,
                    )));
                    pictures.push(data);
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&c) = bytes.get(i) else { break };
                if c.is_ascii_alphabetic() {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&bytes[start..i]).unwrap_or("");
                    let num_start = i;
                    if i < bytes.len() && (bytes[i] == b'-' || bytes[i].is_ascii_digit()) {
                        i += 1;
                        while i < bytes.len() && bytes[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let param: Option<i32> = std::str::from_utf8(&bytes[num_start..i])
                        .ok()
                        .and_then(|s| s.parse().ok());
                    if i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    // Word keeps a modern copy of a picture beside an old one.
                    let parent_skip = stack.len() > 1 && stack[stack.len() - 2].skip;
                    let top = stack.last_mut().unwrap();
                    match word {
                        "b" => top.bold = param != Some(0),
                        "i" => top.italic = param != Some(0),
                        "plain" => {
                            top.bold = false;
                            top.italic = false;
                        }
                        "ansicpg" => page = param.and_then(rtf_code_page).unwrap_or(page),
                        "mac" => page = encoding_rs::MACINTOSH,
                        "f" => top.font = param.unwrap_or(0),
                        "fcharset" if top.fonts => {
                            if let Some(encoding) = param.and_then(rtf_charset) {
                                fonts.insert(top.font, encoding);
                            }
                        }
                        "fonttbl" => top.fonts = true,
                        "shppict" => top.skip = parent_skip,
                        "pict" => top.pict = true,
                        "bin" => {
                            let length = param.unwrap_or(0).max(0) as usize;
                            let end = i.saturating_add(length).min(bytes.len());
                            if top.pict && !top.skip {
                                raw.extend_from_slice(&bytes[i..end]);
                            }
                            i = end;
                        }
                        "header" | "footer" | "headerl" | "headerr" | "headerf" | "footerl"
                        | "footerr" | "footerf" => top.header = true,
                        // The text of a box sits among numbers that place it, and
                        // an older copy of the box may follow.
                        "shptxt" => top.skip = false,
                        "annotation" => comments = true,
                        "deleted" => top.skip = parent_skip || param != Some(0),
                        "colortbl" | "stylesheet" | "info" | "object" | "nonshppict"
                        | "shprslt" | "fldinst" | "themedata" | "colorschememapping"
                        | "datastore" | "latentstyles" | "listtable" | "listoverridetable"
                        | "rsidtbl" | "generator" | "xmlnstbl" | "filetbl" | "revtbl"
                        | "template" | "mmathPr" => top.skip = true,
                        "par" | "sect" => {
                            let s = *stack.last().unwrap();
                            if !s.skip && !s.header {
                                flush(&mut doc, &mut spans);
                            }
                        }
                        "page" => {
                            flush(&mut doc, &mut spans);
                            doc.blocks.push(Block::PageBreak);
                        }
                        "line" => push(&mut spans, &state, "\n"),
                        "tab" => push(&mut spans, &state, "\t"),
                        "cell" => push(&mut spans, &state, "\t"),
                        "row" => flush(&mut doc, &mut spans),
                        "emdash" => push(&mut spans, &state, "—"),
                        "endash" => push(&mut spans, &state, "–"),
                        "bullet" => push(&mut spans, &state, "•"),
                        "lquote" => push(&mut spans, &state, "‘"),
                        "rquote" => push(&mut spans, &state, "’"),
                        "ldblquote" => push(&mut spans, &state, "“"),
                        "rdblquote" => push(&mut spans, &state, "”"),
                        "uc" => top.uc = param.unwrap_or(1).max(0) as usize,
                        "u" => {
                            if let Some(p) = param {
                                let code = if p < 0 { (p + 65536) as u32 } else { p as u32 };
                                // Emoji arrive as two halves.
                                let code = match (high_surrogate.take(), code) {
                                    (Some(high), 0xDC00..=0xDFFF) => {
                                        0x10000 + ((high - 0xD800) << 10) + (code - 0xDC00)
                                    }
                                    (_, 0xD800..=0xDBFF) => {
                                        high_surrogate = Some(code);
                                        code
                                    }
                                    _ => code,
                                };
                                if let Some(ch) = char::from_u32(code) {
                                    push(&mut spans, &state, &ch.to_string());
                                }
                                pending_skip = state.uc;
                            }
                        }
                        _ => {}
                    }
                } else if c == b'\'' {
                    if let Some(digits) = bytes.get(i + 1..i + 3)
                        && let Ok(v) =
                            u8::from_str_radix(std::str::from_utf8(digits).unwrap_or(""), 16)
                    {
                        if pending_skip > 0 {
                            pending_skip -= 1;
                        } else {
                            waiting.push(v);
                        }
                    }
                    i += 3;
                } else {
                    match c {
                        b'\\' | b'{' | b'}' => push(&mut spans, &state, &(c as char).to_string()),
                        b'~' => push(&mut spans, &state, "\u{a0}"),
                        b'-' => {}
                        b'_' => push(&mut spans, &state, "-"),
                        b'*' => stack.last_mut().unwrap().skip = true,
                        b'\n' | b'\r' if !state.skip && !state.header => {
                            flush(&mut doc, &mut spans);
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                let start = i;
                while i < bytes.len() && !matches!(bytes[i], b'\\' | b'{' | b'}' | b'\r' | b'\n') {
                    i += 1;
                }
                let mut chunk = &bytes[start..i];
                if state.pict {
                    if !state.skip {
                        hex.extend(chunk.iter().filter(|b| b.is_ascii_hexdigit()));
                    }
                    continue;
                }
                while pending_skip > 0 && !chunk.is_empty() {
                    chunk = &chunk[1..];
                    pending_skip -= 1;
                }
                waiting.extend_from_slice(chunk);
            }
        }
    }
    let state = *stack.last().unwrap();
    let (text, _) = page.decode_without_bom_handling(&waiting);
    push(&mut spans, &state, &text);
    flush(&mut doc, &mut spans);
    doc.header(&headers.borrow());
    if comments {
        doc.left_out.insert(LeftOut::Comments);
    }
    super::picture::resolve(&mut doc, |key| {
        pictures.get(key.parse::<usize>().ok()?).cloned()
    });
    doc
}

fn rtf_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\line "),
            '\t' => out.push_str("\\tab "),
            c if (c as u32) < 0x80 => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{}?", *unit as i16));
                }
            }
        }
    }
    out
}

pub(crate) fn write_rtf(doc: &Doc) -> String {
    let spans = |s: &[Span]| {
        s.iter()
            .map(|span| {
                let mut t = rtf_escape(&span.text);
                if span.code {
                    t = format!("{{\\f1 {t}}}");
                }
                if span.italic {
                    t = format!("{{\\i {t}}}");
                }
                if span.bold {
                    t = format!("{{\\b {t}}}");
                }
                if let Some(url) = &span.link {
                    t = format!(
                        "{{\\field{{\\*\\fldinst{{HYPERLINK \"{}\"}}}}{{\\fldrslt{{{t}}}}}}}",
                        rtf_escape(&url.replace('"', "%22"))
                    );
                }
                t
            })
            .collect::<String>()
    };
    let mut out = String::from(
        "{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1{\\fonttbl{\\f0\\fswiss Helvetica;}{\\f1\\fmodern Courier New;}}\n",
    );
    let mut numbers = [0u32; 9];
    for block in &doc.blocks {
        if !matches!(block, Block::Item(..)) {
            numbers = [0; 9];
        }
        match block {
            Block::Heading(level, s) => {
                let size = [44, 36, 30, 26, 24, 22][(*level).clamp(1, 6) as usize - 1];
                out.push_str(&format!(
                    "{{\\pard\\sb240\\sa80\\b\\fs{size} {}\\par}}\n",
                    spans(s)
                ));
            }
            Block::Paragraph(s) => {
                out.push_str(&format!("{{\\pard\\sa160\\fs22 {}\\par}}\n", spans(s)))
            }
            Block::Item(ordered, level, s) => {
                let l = *level as usize;
                numbers[l] = if *ordered { numbers[l] + 1 } else { 0 };
                numbers[l + 1..].iter_mut().for_each(|n| *n = 0);
                let marker = if *ordered {
                    format!("{}.", numbers[l])
                } else {
                    "\\bullet".into()
                };
                out.push_str(&format!(
                    "{{\\pard\\li{}\\fi-360\\sa40\\fs22 {marker}\\tab {}\\par}}\n",
                    720 * (l + 1),
                    spans(s)
                ));
            }
            Block::Image(p) => {
                let (w, h) = p.fit(451.0, 680.0);
                out.push_str(&format!(
                    "{{\\pard\\sa160{{\\pict\\{}\\picw{}\\pich{}\\picwgoal{:.0}\\pichgoal{:.0}\n",
                    if p.jpeg { "jpegblip" } else { "pngblip" },
                    p.pixels.0,
                    p.pixels.1,
                    w * 20.0,
                    h * 20.0,
                ));
                for line in p.data.chunks(64) {
                    for byte in line {
                        out.push_str(&format!("{byte:02x}"));
                    }
                    out.push('\n');
                }
                out.push_str("}\\par}\n");
            }
            Block::Quote(s) => out.push_str(&format!(
                "{{\\pard\\li720\\sa160\\i\\fs22 {}\\par}}\n",
                spans(s)
            )),
            Block::Code(c) => {
                for line in c.split('\n') {
                    out.push_str(&format!("{{\\pard\\f1\\fs20 {}\\par}}\n", rtf_escape(line)));
                }
            }
            Block::Table(rows) => {
                // Columns share the width of the text, in twentieths of a point.
                let width = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let edge = "\\brdrs\\brdrw10";
                for row in rows {
                    out.push_str("\\trowd\\trgaph80");
                    for column in 1..=width {
                        out.push_str(&format!(
                            "\\clbrdrt{edge}\\clbrdrl{edge}\\clbrdrb{edge}\\clbrdrr{edge}\\cellx{}",
                            9020 * column / width
                        ));
                    }
                    out.push('\n');
                    for column in 0..width {
                        let cell = row.get(column).map(String::as_str).unwrap_or("");
                        out.push_str(&format!(
                            "{{\\pard\\intbl\\fs20 {}\\cell}}\n",
                            rtf_escape(cell)
                        ));
                    }
                    out.push_str("\\row\n");
                }
                out.push_str("\\pard\n");
            }
            Block::Rule => out.push_str("{\\pard\\brdrb\\brdrs\\brdrw10\\par}\n"),
            Block::PageBreak => out.push_str("\\page\n"),
        }
    }
    out.push('}');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    #[test]
    fn a_preview_is_the_words_cut_on_a_character_boundary() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("notes.md");
        std::fs::write(&source, "# Title\n\nCafé 東京 body words.\n").unwrap();
        let (all, cut) = document_preview(&source, 4096).unwrap();
        assert!(
            all.contains("Title") && all.contains("東京") && !all.contains('#'),
            "{all}"
        );
        assert!(!cut);
        let inside = all.find('東').unwrap() + 1;
        let (head, cut) = document_preview(&source, inside).unwrap();
        assert!(cut && all.starts_with(&head) && head.len() < inside);
    }

    /// Text outside the pages is named, never dropped in silence, and text that
    /// was deleted with changes tracked does not come back.
    #[test]
    fn rtf_boxes_are_read_and_headers_and_comments_are_named() {
        let doc = read_rtf(
            br"{\rtf1{\header Company\par}{\footer 1}Body{\deleted Gone}{\*\annotation note}\par{\shp{\*\shpinst\shpleft0{\sp{\sn a}{\sv 1}}{\shptxt Box\par}}{\shprslt{\*\do Old}Box}}End\par}",
        );
        let text = doc::to_text(&doc);
        assert_eq!(
            text.split_whitespace().collect::<Vec<_>>(),
            ["Body", "Box", "End"]
        );
        assert_eq!(
            doc.left_out.iter().copied().collect::<Vec<_>>(),
            [LeftOut::Headers, LeftOut::Comments]
        );
        let doc = read_rtf(br"{\rtf1{\footer 1}Body\par}");
        assert!(doc.left_out.is_empty(), "a page number is not text");
    }

    #[test]
    fn rtf_reads_text_styles_and_escapes() {
        let doc = read_rtf(br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\*\generator Word;}Hello {\b bold} caf\'e9 \u8364? done\par Second\line line\par}");
        let text = doc::to_text(&doc);
        assert!(text.starts_with("Hello bold café € done"), "{text}");
        assert!(text.contains("Second\nline"));
        let Block::Paragraph(s) = &doc.blocks[0] else {
            panic!()
        };
        assert!(s.iter().any(|x| x.bold && x.text == "bold"));
        assert!(!text.contains("Arial") && !text.contains("Word"));
    }
    #[test]
    fn rtf_writer_round_trips() {
        let doc = doc::from_markdown("# Head\n\nSome **bold** text and ünïcode 漢.\n\n- one\n");
        let back = read_rtf(write_rtf(&doc).as_bytes());
        let text = doc::to_text(&back);
        assert!(
            text.contains("Head")
                && text.contains("Some bold text and ünïcode 漢.")
                && text.contains("one"),
            "{text}"
        );
    }
    #[test]
    fn converts_markdown_to_every_format_and_merges() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.md", b"# Alpha\n\nFirst **doc**.\n");
        let b = write(dir.path(), "b.txt", b"Plain second\n\nparagraph");
        for to in WRITES {
            let opts = FileToolOptions {
                to: Some((*to).into()),
                ..Default::default()
            };
            let done = run(&request("document-convert", vec![a.clone()], opts)).unwrap();
            let out = &done.outputs[0].path;
            assert_eq!(out.extension().unwrap(), *to);
            let back = read(out, true).unwrap();
            assert!(doc::to_text(&back).contains("Alpha"), "{to}");
        }
        let opts = FileToolOptions {
            to: Some("docx".into()),
            combine: Some(true),
            name: Some("Both".into()),
            ..Default::default()
        };
        let done = run(&request(
            "document-convert",
            vec![a.clone(), b.clone()],
            opts,
        ))
        .unwrap();
        assert!(done.outputs[0].path.ends_with("Both.docx"));
        let text = doc::to_text(&read(&done.outputs[0].path, true).unwrap());
        assert!(text.contains("Alpha") && text.contains("Plain second"));
        // Originals are untouched and nothing is overwritten.
        assert_eq!(std::fs::read(&a).unwrap(), b"# Alpha\n\nFirst **doc**.\n");
        let again = run(&request(
            "document-convert",
            vec![a.clone()],
            FileToolOptions {
                to: Some("md".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert!(again.outputs[0].path.ends_with("a-2.md"));
    }
    #[test]
    fn rtf_reads_other_alphabets_emoji_and_its_own_pictures() {
        let russian = br"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0\fcharset0 A;}{\f1\fcharset204 B;}}\f1\'cf\'f0\'e8\f0  caf\'e9\par}";
        assert_eq!(crate::files::doc::to_text(&read_rtf(russian)), "При café\n");
        let japanese = br"{\rtf1\ansi\ansicpg932 \'93\'fa\'96\'7b\par}";
        assert_eq!(crate::files::doc::to_text(&read_rtf(japanese)), "日本\n");
        let written = write_rtf(&Doc {
            blocks: vec![
                Block::Paragraph(vec![Span::plain("ok 😀")]),
                Block::Table(vec![vec!["a".into(), "b".into()]]),
            ],
            ..Doc::default()
        });
        let back = crate::files::doc::to_text(&read_rtf(written.as_bytes()));
        assert!(back.contains("ok 😀"), "{back:?}");
        assert!(back.contains("a\tb"), "{back:?}");
        let mut png = Vec::new();
        image::DynamicImage::new_rgb8(4, 2)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let digits: String = png.iter().map(|b| format!("{b:02x}")).collect();
        let rtf = format!(
            "{{\\rtf1{{\\*\\shppict{{\\pict\\pngblip {digits}}}}}{{\\nonshppict{{\\pict\\wmetafile8 0102}}}}}}"
        );
        let doc = read_rtf(rtf.as_bytes());
        assert!(
            matches!(doc.blocks.as_slice(), [Block::Image(_)]),
            "{doc:?}"
        );
        assert_eq!(doc.lost_pictures, 0);
    }
}
