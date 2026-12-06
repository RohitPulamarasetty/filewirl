//! Text from the text layer of PDFs, saved as TXT, Markdown or JSON by page.
//!
//! Only text that is really in the file is returned. Scanned pages hold
//! pictures, not text, and are reported as having none; reading them needs OCR,
//! which Filewirl does not offer yet.
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::Error;
use hayro::hayro_interpret::font::Glyph;
use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context as Interpreter, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
    util::TransformExt,
};
use hayro::kurbo::{BezPath, Point, Rect};
use std::fmt::Write as _;

pub(crate) const WRITES: &[&str] = &["txt", "md", "json"];

/// Open a PDF, using the supplied password when it is protected. Files that
/// only restrict editing open with an empty password.
pub(crate) fn open(bytes: Vec<u8>, password: Option<&str>) -> Result<Pdf, Error> {
    let supplied = password.filter(|p| !p.is_empty());
    Pdf::new_with_password(bytes, supplied.unwrap_or("")).map_err(|e| match e {
        LoadPdfError::Decryption(_) => Error::PasswordRequired(if supplied.is_some() {
            "That password doesn't open this PDF.".into()
        } else {
            "This PDF is protected. Enter its password to open it.".into()
        }),
        LoadPdfError::Invalid => Error::InvalidInput("This file isn't a readable PDF.".into()),
    })
}

/// Page numbers such as `1-3, 5, 9-` out of `total`, in ascending order
/// without repeats. Empty or `all` means every page.
pub(crate) fn parse_pages(spec: Option<&str>, total: u32) -> Result<Vec<u32>, Error> {
    let bad = |part: &str| {
        Error::InvalidOptions(format!(
            "“{part}” isn't a page or range. Use numbers like 1-3, 5 (this PDF has {total} pages)."
        ))
    };
    let spec = spec.map(str::trim).unwrap_or_default();
    if spec.is_empty() || spec.eq_ignore_ascii_case("all") {
        return Ok((1..=total).collect());
    }
    let mut keep = vec![false; total as usize + 1];
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (from, to) = match part.split_once('-') {
            Some((a, b)) => {
                let from = if a.trim().is_empty() {
                    1
                } else {
                    a.trim().parse::<u32>().map_err(|_| bad(part))?
                };
                let to = if b.trim().is_empty() {
                    total
                } else {
                    b.trim().parse::<u32>().map_err(|_| bad(part))?
                };
                (from, to)
            }
            None => {
                let n = part.parse::<u32>().map_err(|_| bad(part))?;
                (n, n)
            }
        };
        if from == 0 || from > to || to > total {
            return Err(bad(part));
        }
        for n in from..=to {
            keep[n as usize] = true;
        }
    }
    Ok((1..=total).filter(|n| keep[*n as usize]).collect())
}

/// One glyph placed on the page, in page space with y growing downwards.
struct Placed {
    text: String,
    x: f64,
    y: f64,
    /// Where the glyph's advance ends along the baseline.
    end: f64,
    /// Em size in page units.
    size: f64,
}

#[derive(Default)]
struct Collector {
    glyphs: Vec<Placed>,
}

impl<'a> Device<'a> for Collector {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let Some(text) = glyph.as_unicode().map(|u| match u {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            }) else {
                continue;
            };
            let advance = match &**glyph {
                Glyph::Outline(g) => g.advance_width(),
                Glyph::Type3(g) => g.advance_width(),
            }
            .unwrap_or(500.0) as f64;
            let to_page = props.transform * glyph.transform();
            let origin = to_page * Point::new(0.0, 0.0);
            let end = to_page * Point::new(advance, 0.0);
            let em = to_page * Point::new(1000.0, 0.0);
            let size = ((em.x - origin.x).powi(2) + (em.y - origin.y).powi(2)).sqrt();
            // Text running sideways or upside down is left out rather than
            // scrambled into the horizontal lines.
            if size < 0.1 || (em.y - origin.y).abs() > size * 0.5 || em.x < origin.x {
                continue;
            }
            self.glyphs.push(Placed {
                text,
                x: origin.x,
                y: origin.y,
                end: end.x,
                size,
            });
        }
    }
}

/// Lines of (text, baseline, em size) in the order the producer drew them: a new line starts when
/// the baseline moves or the pen jumps back, and a space is added when the
/// gap between glyphs is wide enough to be one.
fn lines(glyphs: &[Placed]) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = Vec::new();
    let mut previous: Option<&Placed> = None;
    for g in glyphs {
        let same_line = previous.is_some_and(|p| {
            (g.y - p.y).abs() <= 0.3 * p.size.max(g.size) && g.x >= p.end - 0.5 * p.size
        });
        if same_line {
            let p = previous.unwrap();
            let line = &mut out.last_mut().unwrap().0;
            let spaced = g.text.starts_with(' ') || line.ends_with(' ');
            if !spaced && g.x - p.end > 0.2 * p.size.max(g.size) {
                line.push(' ');
            }
            line.push_str(&g.text);
        } else {
            out.push((g.text.clone(), g.y, g.size));
        }
        previous = Some(g);
    }
    out
}

/// One page's text, a line per row; a clearly larger gap between lines leaves
/// a blank row.
fn page_text(pdf: &Pdf, page_number: u32) -> String {
    let pages = pdf.pages();
    let Some(page) = pages.get(page_number as usize - 1) else {
        return String::new();
    };
    let (width, height) = page.render_dimensions();
    let cache = InterpreterCache::new();
    let mut interpreter = Interpreter::new(
        page.initial_transform(true).to_kurbo(),
        Rect::new(0.0, 0.0, width as f64, height as f64),
        &cache,
        page.xref(),
        InterpreterSettings::default(),
    );
    let mut collector = Collector::default();
    interpret_page(page, &mut interpreter, &mut collector);
    let mut text = String::new();
    let mut last: Option<(f64, f64)> = None;
    for (line, y, size) in lines(&collector.glyphs) {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        if let Some((previous_y, previous_size)) = last {
            text.push('\n');
            if y - previous_y > 1.9 * previous_size.max(size) {
                text.push('\n');
            }
        }
        text.push_str(line);
        last = Some((y, size));
    }
    text
}

pub(crate) fn extract(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "txt".into());
    if !WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Save PDF text as TXT, Markdown or JSON.".into(),
        ));
    }
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Reading text", index, total);
        let doc = open(read_bounded(input)?, ctx.options().password.as_deref())?;
        let count = doc.pages().len() as u32;
        let wanted = parse_pages(ctx.options().pages.as_deref(), count)?;
        let mut pages: Vec<(u32, String)> = Vec::with_capacity(wanted.len());
        for page in wanted {
            ctx.cancel.check()?;
            pages.push((page, page_text(&doc, page)));
        }
        let blank: Vec<String> = pages
            .iter()
            .filter(|(_, t)| t.trim().is_empty())
            .map(|(p, _)| p.to_string())
            .collect();
        if blank.len() == pages.len() {
            return Err(Error::InvalidInput(format!(
                "{} has no text to extract. It may be a scan, which needs OCR (not available yet).",
                display_name(input)
            )));
        }
        if !blank.is_empty() {
            done.notices.push(format!(
                "{}: no text on page{} {}. They may be pictures or scans.",
                display_name(input),
                if blank.len() == 1 { "" } else { "s" },
                blank.join(", ")
            ));
        }
        let bytes = render(&pages, &to)?;
        let name = ctx
            .options()
            .name
            .clone()
            .filter(|_| total == 1)
            .unwrap_or_else(|| format!("{} text", stem(input)));
        ctx.publish(done, &bytes, input, &to, Some(&name))?;
    }
    Ok(())
}

fn render(pages: &[(u32, String)], to: &str) -> Result<Vec<u8>, Error> {
    Ok(match to {
        "json" => serde_json::to_vec_pretty(
            &pages
                .iter()
                .map(|(p, t)| serde_json::json!({"page": p, "text": t}))
                .collect::<Vec<_>>(),
        )
        .map_err(|_| Error::InvalidOutput)?,
        "md" => {
            let mut out = String::new();
            for (page, text) in pages {
                let _ = write!(out, "## Page {page}\n\n{text}\n\n");
            }
            out.into_bytes()
        }
        // Form feeds between pages, as `pdftotext` writes them.
        _ => {
            let mut out = pages
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join("\n\u{c}");
            out.push('\n');
            out.into_bytes()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    use lopdf::dictionary;

    /// A PDF with real text, made by Filewirl's own document writer.
    fn sample(dir: &std::path::Path) -> std::path::PathBuf {
        let md = "# Quarterly report\n\nRevenue grew in Zürich and Oslo.\n\n";
        let doc = crate::files::doc::from_markdown(&format!(
            "{md}<!-- -->\n\n{}",
            (0..120)
                .map(|i| format!("- line number {i} of the long list"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
        let mut layout = crate::files::pdf_writer::Layout {
            page: (595.28, 841.89),
            margin: 56.0,
            replaced: 0,
        };
        let bytes = crate::files::pdf_writer::write_pdf(&doc, &mut layout).unwrap();
        write(dir, "report.pdf", &bytes)
    }

    #[test]
    fn page_selection_is_strict_and_ordered() {
        assert_eq!(parse_pages(None, 4).unwrap(), vec![1, 2, 3, 4]);
        assert_eq!(parse_pages(Some("3, 1-2, 2"), 4).unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_pages(Some("3-"), 4).unwrap(), vec![3, 4]);
        for bad in ["0", "5", "3-2", "a", "1-9"] {
            assert!(parse_pages(Some(bad), 4).is_err(), "{bad}");
        }
    }

    #[test]
    fn extracts_text_by_page_in_every_format() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = sample(dir.path());
        let pages = open(std::fs::read(&pdf).unwrap(), None)
            .unwrap()
            .pages()
            .len();
        assert!(pages >= 2, "sample must span pages");
        let original = std::fs::read(&pdf).unwrap();
        let mut texts = Vec::new();
        for to in ["txt", "md", "json"] {
            let done = run(&request(
                "pdf-text",
                vec![pdf.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = &done.outputs[0].path;
            assert_eq!(
                out.file_name().unwrap().to_str().unwrap(),
                format!("report text.{to}")
            );
            texts.push(std::fs::read_to_string(out).unwrap());
        }
        assert!(
            texts[0].contains("Quarterly report\n"),
            "{:?}",
            &texts[0][..200]
        );
        assert!(texts[0].contains("Revenue grew in Zürich and Oslo.\n"));
        assert!(texts[0].contains("line number 0 of the long list"));
        assert!(texts[0].contains("Zürich"));
        assert!(texts[0].contains('\u{c}'), "pages separated by form feeds");
        assert!(texts[1].contains("## Page 1") && texts[1].contains("## Page 2"));
        let json: serde_json::Value = serde_json::from_str(&texts[2]).unwrap();
        assert_eq!(json.as_array().unwrap().len(), pages);
        assert!(json[0]["text"].as_str().unwrap().contains("Oslo"));
        // The original is untouched.
        assert_eq!(std::fs::read(&pdf).unwrap(), original);
        // A second run never overwrites the first result.
        let again = run(&request(
            "pdf-text",
            vec![pdf.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_ne!(again.outputs[0].path, dir.path().join("report text.txt"));
        assert!(dir.path().join("report text.txt").exists());
    }

    #[test]
    fn selected_pages_only_and_scans_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = sample(dir.path());
        let done = run(&request(
            "pdf-text",
            vec![pdf.clone()],
            FileToolOptions {
                to: Some("json".into()),
                pages: Some("2".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&done.outputs[0].path).unwrap()).unwrap();
        assert_eq!(json.as_array().unwrap().len(), 1);
        assert_eq!(json[0]["page"], 2);
        assert!(!json[0]["text"].as_str().unwrap().contains("Quarterly"));
        // A PDF with no text layer is refused with the reason, writing nothing.
        let mut blank = lopdf::Document::with_version("1.5");
        let pages = blank.new_object_id();
        let page = blank.add_object(lopdf::dictionary! {
            "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
        });
        blank.objects.insert(
            pages,
            lopdf::Object::Dictionary(lopdf::dictionary! {
                "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
            }),
        );
        let catalog =
            blank.add_object(lopdf::dictionary! { "Type" => "Catalog", "Pages" => pages });
        blank.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        blank.save_to(&mut bytes).unwrap();
        let scan = write(dir.path(), "scan.pdf", &bytes);
        let error = run(&request("pdf-text", vec![scan], FileToolOptions::default())).unwrap_err();
        assert!(error.to_string().contains("OCR"), "{error}");
        assert!(!dir.path().join("scan text.txt").exists());
    }
}
