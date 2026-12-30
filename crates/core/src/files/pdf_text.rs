//! Text from the text layer of PDFs, saved as TXT, Markdown or JSON by page.
//!
//! Only text that is really in the file is returned. Scanned pages hold
//! pictures, not text, and are reported as having none; `ocr_tool` reads those.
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
use unicode_normalization::UnicodeNormalization;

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
            "“{part}” isn't a page or range. Use numbers like 1-3, 5."
        ))
    };
    let outside = |part: &str| {
        let pages = if total == 1 { "page" } else { "pages" };
        Error::InvalidOptions(format!(
            "This PDF has {total} {pages}, so “{part}” is outside it."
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
        // "5-" in a shorter PDF ends before it starts, but is a real range.
        let open = part.ends_with('-') && from > total;
        if from == 0 || (from > to && !open) {
            return Err(bad(part));
        }
        if from > total || to > total {
            return Err(outside(part));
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

/// Glyphs by the way their line runs on the displayed page: left to right,
/// downwards, upside down and upwards. Each group is turned upright.
#[derive(Default)]
struct Collector {
    glyphs: [Vec<Placed>; 4],
}

impl Collector {
    /// The direction most of the page's text runs in; upright wins a tie.
    fn main(self) -> Vec<Placed> {
        self.glyphs
            .into_iter()
            .reduce(
                |best, next| {
                    if next.len() > best.len() { next } else { best }
                },
            )
            .unwrap_or_default()
    }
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
            let (dx, dy) = (em.x - origin.x, em.y - origin.y);
            // Slanted text is left out rather than scrambled into the lines.
            if size < 0.1 || dx.abs().min(dy.abs()) > size * 0.5 {
                continue;
            }
            let direction = match (dx.abs() >= dy.abs(), dx >= 0.0, dy >= 0.0) {
                (true, true, _) => 0,
                (false, _, true) => 1,
                (true, false, _) => 2,
                (false, _, false) => 3,
            };
            let turn = |p: Point| match direction {
                0 => p,
                1 => Point::new(p.y, -p.x),
                2 => Point::new(-p.x, -p.y),
                _ => Point::new(-p.y, p.x),
            };
            let (origin, end) = (turn(origin), turn(end));
            self.glyphs[direction].push(Placed {
                text,
                x: origin.x,
                y: origin.y,
                end: end.x,
                size,
            });
        }
    }
}

/// Hebrew, Arabic and the other scripts written right to left.
fn right_to_left(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// Some Indian and South-East Asian vowels are drawn in two parts, one on each
/// side of their letter, and a PDF names each part. Join them again.
fn joined(text: String) -> String {
    let parts = |c| matches!(c, '\u{0900}'..='\u{0DFF}' | '\u{1000}'..='\u{109F}');
    if text.chars().any(parts) {
        text.nfc().collect()
    } else {
        text
    }
}

/// PDFs place right-to-left text as it looks, left to right across the line.
/// Put the pieces of a line back into reading order.
fn reading_order(mut pieces: Vec<String>) -> String {
    let kind = |p: &str| {
        if p.chars().any(right_to_left) {
            Some(true)
        } else if p.chars().any(char::is_alphanumeric) {
            Some(false)
        } else {
            None
        }
    };
    let count = |rtl| pieces.iter().filter(|p| kind(p) == Some(rtl)).count();
    let (right, left) = (count(true), count(false));
    if right == 0 {
        return pieces.concat();
    }
    // A mostly right-to-left line reads from its right end, with any
    // left-to-right words in it turned back; otherwise only the others turn.
    let whole = right > left;
    if whole {
        pieces.reverse();
    }
    let turn = !whole;
    let mut i = 0;
    while i < pieces.len() {
        if kind(&pieces[i]) != Some(turn) {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        for (j, piece) in pieces.iter().enumerate().skip(i + 1) {
            match kind(piece) {
                Some(k) if k == turn => end = j + 1,
                None => {}
                Some(_) => break,
            }
        }
        pieces[i..end].reverse();
        i = end;
    }
    pieces.concat()
}

/// Whether `next` is on the line of `last`, not back at the start of another.
fn continues(last: &Placed, next: &Placed) -> bool {
    (next.y - last.y).abs() <= 0.3 * last.size.max(next.size)
        && next.x >= last.end - 0.5 * last.size
}

/// Lines of (text, baseline, em size) in the order the producer drew them: a new line starts when
/// the baseline moves or the pen jumps back, and a space is added when the
/// gap between glyphs is wide enough to be one.
fn lines(glyphs: &[Placed]) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(Vec<String>, f64, f64)> = Vec::new();
    let mut previous: Option<&Placed> = None;
    // How far the line has come. A mark drawn back under its letter ends before
    // the letter does, and what follows is not a gap.
    let mut reach = f64::MIN;
    for g in glyphs {
        let same_line = previous.is_some_and(|p| continues(p, g));
        if same_line {
            let p = previous.unwrap();
            let line = &mut out.last_mut().unwrap().0;
            let spaced = g.text.starts_with(' ') || line.last().is_some_and(|t| t.ends_with(' '));
            if !spaced && g.x - reach > 0.2 * p.size.max(g.size) {
                line.push(" ".into());
            }
            line.push(g.text.clone());
        } else {
            out.push((vec![g.text.clone()], g.y, g.size));
            reach = f64::MIN;
        }
        reach = reach.max(g.end);
        previous = Some(g);
    }
    out.into_iter()
        .map(|(pieces, y, size)| (joined(reading_order(pieces)), y, size))
        .collect()
}

/// Every glyph on a page, with the page's displayed size.
fn collect(pdf: &Pdf, page_number: u32) -> Option<(Collector, f64, f64)> {
    let pages = pdf.pages();
    let page = pages.get((page_number as usize).checked_sub(1)?)?;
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
    Some((collector, width as f64, height as f64))
}

/// A piece of a page's text and where it is: fractions of the displayed page
/// as `[x, y, width, height]` from its top left corner.
pub(crate) struct Word {
    pub text: String,
    pub area: [f32; 4],
    /// Words on one line share a number; lines count up in drawing order.
    pub line: u32,
}

/// The words of a page in every upright direction, with their positions.
pub(crate) fn page_words(pdf: &Pdf, page_number: u32) -> Vec<Word> {
    let Some((collector, width, height)) = collect(pdf, page_number) else {
        return Vec::new();
    };
    let mut words = Vec::new();
    let mut line = 0;
    for (direction, glyphs) in collector.glyphs.iter().enumerate() {
        let mut previous: Option<&Placed> = None;
        // Text so far and its extent in the direction's own upright frame.
        let mut open: Option<(String, [f64; 4])> = None;
        let mut close = |open: &mut Option<(String, [f64; 4])>, line: u32| {
            let Some((text, [x0, y0, x1, y1])) = open.take() else {
                return;
            };
            let back = |x: f64, y: f64| match direction {
                0 => (x, y),
                1 => (-y, x),
                2 => (-x, -y),
                _ => (y, -x),
            };
            let ((ax, ay), (bx, by)) = (back(x0, y0), back(x1, y1));
            let fraction = |v: f64, of: f64| (v / of).clamp(0.0, 1.0);
            let (left, right) = (fraction(ax.min(bx), width), fraction(ax.max(bx), width));
            let (top, bottom) = (fraction(ay.min(by), height), fraction(ay.max(by), height));
            if right > left && bottom > top {
                words.push(Word {
                    text: joined(text),
                    area: [left, top, right - left, bottom - top].map(|v| v as f32),
                    line,
                });
            }
        };
        let mut reach = f64::MIN;
        for g in glyphs {
            let same_line = previous.is_some_and(|p| continues(p, g));
            if !same_line {
                reach = f64::MIN;
            }
            let gap = previous.is_some_and(|p| g.x - reach > 0.2 * p.size.max(g.size));
            reach = reach.max(g.end);
            let blank = g.text.trim().is_empty();
            if !same_line || gap || blank {
                close(&mut open, line);
            }
            if !same_line {
                line += 1;
            }
            previous = Some(g);
            if blank {
                continue;
            }
            // Room for accents above and tails below the baseline.
            let reach = [g.x, g.y - 0.95 * g.size, g.end.max(g.x), g.y + 0.3 * g.size];
            match &mut open {
                Some((text, area)) => {
                    text.push_str(&g.text);
                    area[0] = area[0].min(reach[0]);
                    area[1] = area[1].min(reach[1]);
                    area[2] = area[2].max(reach[2]);
                    area[3] = area[3].max(reach[3]);
                }
                None => open = Some((g.text.clone(), reach)),
            }
        }
        close(&mut open, line);
    }
    words
}

/// One page's text, a line per row; a clearly larger gap between lines leaves
/// a blank row.
pub(crate) fn page_text(pdf: &Pdf, page_number: u32) -> String {
    let Some((collector, _, _)) = collect(pdf, page_number) else {
        return String::new();
    };
    let mut text = String::new();
    let mut last: Option<(f64, f64)> = None;
    for (line, y, size) in lines(&collector.main()) {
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
                "{} has no text to extract. It may be a scan: use Read text in scans.",
                display_name(input)
            )));
        }
        if !blank.is_empty() {
            done.notices.push(format!(
                "{}: no text on page{} {}. If they are scans, use Read text in scans.",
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
    fn turned_pages_still_give_their_text() {
        let dir = tempfile::tempdir().unwrap();
        let original = std::fs::read(sample(dir.path())).unwrap();
        for angle in [90, 180, 270] {
            let mut doc = lopdf::Document::load_mem(&original).unwrap();
            let page = *doc.get_pages().get(&1).unwrap();
            doc.get_dictionary_mut(page).unwrap().set("Rotate", angle);
            let mut bytes = Vec::new();
            doc.save_to(&mut bytes).unwrap();
            let text = page_text(&open(bytes, None).unwrap(), 1);
            assert!(
                text.contains("Revenue grew in Zürich and Oslo."),
                "{angle}: {text:?}"
            );
        }
    }

    /// As Windows' own font draws "క్యం": a mark goes back under its letter.
    #[test]
    fn a_mark_drawn_back_under_its_letter_leaves_no_gap() {
        let glyph = |text: &str, x: f64, end: f64| Placed {
            text: text.into(),
            x,
            y: 0.0,
            end,
            size: 10.0,
        };
        let line = [
            glyph("a", 0.0, 8.0),
            glyph("b", 3.5, 4.5),
            glyph("c", 8.0, 12.0),
            glyph("d", 15.0, 19.0),
        ];
        assert_eq!(lines(&line)[0].0, "abc d");
    }

    #[test]
    fn right_to_left_lines_read_in_order() {
        let line = |s: &str| reading_order(s.chars().map(String::from).collect());
        // Drawn as they look, mirrored; read back in order.
        assert_eq!(line("םולש"), "שלום");
        assert_eq!(line("Say םולש now"), "Say שלום now");
        assert_eq!(line("12 םלוע PDF םולש"), "שלום PDF עולם 12");
        assert_eq!(line("plain text."), "plain text.");
    }

    #[test]
    fn page_selection_is_strict_and_ordered() {
        assert_eq!(parse_pages(None, 4).unwrap(), vec![1, 2, 3, 4]);
        assert_eq!(parse_pages(Some("3, 1-2, 2"), 4).unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_pages(Some("3-"), 4).unwrap(), vec![3, 4]);
        for bad in ["0", "5", "3-2", "a", "1-9"] {
            assert!(parse_pages(Some(bad), 4).is_err(), "{bad}");
        }
        // A real range past the end is told apart from something unreadable.
        assert_eq!(
            parse_pages(Some("2-3"), 1).unwrap_err().to_string(),
            "This PDF has 1 page, so “2-3” is outside it."
        );
        assert_eq!(
            parse_pages(Some("5-"), 3).unwrap_err().to_string(),
            "This PDF has 3 pages, so “5-” is outside it."
        );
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
        assert!(error.to_string().contains("Read text in scans"), "{error}");
        assert!(!dir.path().join("scan text.txt").exists());
    }
}
