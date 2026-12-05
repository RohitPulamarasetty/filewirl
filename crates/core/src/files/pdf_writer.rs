//! Lays out the shared document model as a paginated PDF with the standard
//! PDF fonts (Helvetica and Courier), so no font files are embedded and every
//! viewer renders the same text. Characters outside Windows Latin-1 can't be
//! drawn by those fonts; they become “?” and the caller is told how many.
use super::doc::{Block, Doc, Span};
use crate::Error;
use lopdf::{
    Document, Object, Stream, StringFormat, content::Content, content::Operation, dictionary,
};

// Advance widths in 1/1000 em for characters 32–126 (Adobe core font metrics).
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Windows-1252 byte for a character, if the standard fonts can draw it.
fn win_ansi(c: char) -> Option<u8> {
    let code = c as u32;
    if (0x20..0x7F).contains(&code) || (0xA0..=0xFF).contains(&code) {
        return Some(code as u8);
    }
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        '\t' => b' ',
        '\u{2009}' | '\u{202F}' | '\u{2002}' | '\u{2003}' => b' ',
        '‐' | '‑' | '−' => b'-',
        '◦' | '▪' => 0x95,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Mono,
}
impl Font {
    fn of(span: &Span, bold_base: bool, italic_base: bool) -> Self {
        let (b, i) = (span.bold || bold_base, span.italic || italic_base);
        if span.code {
            Font::Mono
        } else {
            match (b, i) {
                (true, true) => Font::BoldItalic,
                (true, false) => Font::Bold,
                (false, true) => Font::Italic,
                _ => Font::Regular,
            }
        }
    }
    fn name(self) -> &'static [u8] {
        match self {
            Font::Regular => b"F1",
            Font::Bold => b"F2",
            Font::Italic => b"F3",
            Font::BoldItalic => b"F4",
            Font::Mono => b"F5",
        }
    }
    fn width(self, byte: u8) -> f32 {
        let table = match self {
            Font::Mono => return 600.0,
            Font::Bold | Font::BoldItalic => &HELVETICA_BOLD,
            _ => &HELVETICA,
        };
        match byte {
            32..=126 => f32::from(table[(byte - 32) as usize]),
            0xA0 => 278.0,
            0x95 => 350.0,
            0x96 => 556.0,
            0x97 => 1000.0,
            0x85 => 1000.0,
            0x91 | 0x92 => 222.0,
            0x93 | 0x94 => 333.0,
            _ => 600.0,
        }
    }
}

struct Word {
    bytes: Vec<u8>,
    font: Font,
    size: f32,
    width: f32,
    link: Option<String>,
    /// A space follows this word.
    space: bool,
    newline: bool,
}

pub(crate) struct Layout {
    pub page: (f32, f32),
    pub margin: f32,
    pub replaced: usize,
}

struct Page {
    ops: Vec<Operation>,
    links: Vec<([f32; 4], String)>,
}

struct Writer<'a> {
    layout: &'a mut Layout,
    pages: Vec<Page>,
    y: f32,
}

impl Writer<'_> {
    fn width(&self) -> f32 {
        self.layout.page.0 - 2.0 * self.layout.margin
    }
    fn top(&self) -> f32 {
        self.layout.page.1 - self.layout.margin
    }
    fn new_page(&mut self) {
        self.pages.push(Page {
            ops: Vec::new(),
            links: Vec::new(),
        });
        self.y = self.top();
    }
    fn ensure(&mut self, height: f32) {
        if self.pages.is_empty() || self.y - height < self.layout.margin {
            self.new_page();
        }
    }
    fn ops(&mut self) -> &mut Vec<Operation> {
        &mut self.pages.last_mut().expect("page").ops
    }
    fn encode(&mut self, text: &str) -> Vec<u8> {
        text.chars()
            .filter(|c| !matches!(c, '\u{200B}' | '\u{FEFF}' | '\u{00AD}'))
            .map(|c| {
                win_ansi(c).unwrap_or_else(|| {
                    self.layout.replaced += 1;
                    b'?'
                })
            })
            .collect()
    }
    fn words(&mut self, spans: &[Span], size: f32, bold: bool, italic: bool) -> Vec<Word> {
        let mut words = Vec::new();
        for span in spans {
            let font = Font::of(span, bold, italic);
            let size = if font == Font::Mono {
                size * 0.92
            } else {
                size
            };
            for (li, line) in span.text.split('\n').enumerate() {
                if li > 0
                    && let Some(last) = words.last_mut()
                {
                    let last: &mut Word = last;
                    last.newline = true;
                }
                let mut current = String::new();
                let chars = line.chars().peekable();
                for c in chars {
                    if c == ' ' || c == '\t' {
                        if !current.is_empty() || font == Font::Mono {
                            let bytes = self.encode(&current);
                            let width =
                                bytes.iter().map(|b| font.width(*b)).sum::<f32>() * size / 1000.0;
                            words.push(Word {
                                bytes,
                                font,
                                size,
                                width,
                                link: span.link.clone(),
                                space: true,
                                newline: false,
                            });
                            current.clear();
                        } else if let Some(last) = words.last_mut() {
                            last.space = true;
                        }
                    } else {
                        current.push(c);
                    }
                }
                if !current.is_empty() {
                    let bytes = self.encode(&current);
                    let width = bytes.iter().map(|b| font.width(*b)).sum::<f32>() * size / 1000.0;
                    words.push(Word {
                        bytes,
                        font,
                        size,
                        width,
                        link: span.link.clone(),
                        space: false,
                        newline: false,
                    });
                }
            }
        }
        words
    }

    /// Flow words into lines between `indent` and the right margin.
    fn paragraph(
        &mut self,
        words: Vec<Word>,
        indent: f32,
        leading: f32,
        prefix: Option<(Vec<u8>, Font, f32)>,
        grey: bool,
    ) {
        let max = self.width() - indent;
        let mut lines: Vec<Vec<Word>> = vec![Vec::new()];
        let mut used = 0.0;
        for mut word in words {
            // A word wider than the line is broken into pieces that fit.
            while word.width > max && word.bytes.len() > 1 {
                let mut take = 0;
                let mut w = 0.0;
                for (i, b) in word.bytes.iter().enumerate() {
                    let cw = word.font.width(*b) * word.size / 1000.0;
                    if w + cw > max - used && i > 0 {
                        break;
                    }
                    w += cw;
                    take = i + 1;
                }
                if take == 0 || used > 0.0 && take < 2 {
                    lines.push(Vec::new());
                    used = 0.0;
                    continue;
                }
                let rest = word.bytes.split_off(take);
                let piece = Word {
                    bytes: std::mem::replace(&mut word.bytes, rest),
                    font: word.font,
                    size: word.size,
                    width: w,
                    link: word.link.clone(),
                    space: false,
                    newline: false,
                };
                lines.last_mut().unwrap().push(piece);
                lines.push(Vec::new());
                used = 0.0;
                word.width = word.bytes.iter().map(|b| word.font.width(*b)).sum::<f32>()
                    * word.size
                    / 1000.0;
            }
            let space = word.font.width(b' ') * word.size / 1000.0;
            if used > 0.0 && used + word.width > max {
                lines.push(Vec::new());
                used = 0.0;
            }
            used += word.width + if word.space { space } else { 0.0 };
            let newline = word.newline;
            lines.last_mut().unwrap().push(word);
            if newline {
                lines.push(Vec::new());
                used = 0.0;
            }
        }
        let mut first = true;
        for line in lines {
            let height = line
                .iter()
                .map(|w| w.size)
                .fold(0.0, f32::max)
                .max(leading / 1.45)
                * 1.45;
            let height = height.max(leading);
            self.ensure(height);
            self.y -= height;
            let baseline = self.y + height * 0.28;
            let mut x = self.layout.margin + indent;
            if first && let Some((bytes, font, size)) = &prefix {
                let width = bytes.iter().map(|b| font.width(*b)).sum::<f32>() * size / 1000.0;
                self.text_at(bytes.clone(), *font, *size, x - width - 6.0, baseline, grey);
            }
            first = false;
            for word in line {
                let space = word.font.width(b' ') * word.size / 1000.0;
                if let Some(url) = &word.link {
                    let rect = [
                        x,
                        baseline - 2.0,
                        x + word.width,
                        baseline + word.size * 0.8,
                    ];
                    self.pages
                        .last_mut()
                        .unwrap()
                        .links
                        .push((rect, url.clone()));
                }
                let blue = word.link.is_some();
                self.text_at_colour(
                    word.bytes,
                    word.font,
                    word.size,
                    x,
                    baseline,
                    if blue {
                        Some([0.02, 0.33, 0.76])
                    } else if grey {
                        Some([0.33, 0.33, 0.33])
                    } else {
                        None
                    },
                );
                x += word.width + if word.space { space } else { 0.0 };
            }
        }
    }

    fn text_at(&mut self, bytes: Vec<u8>, font: Font, size: f32, x: f32, y: f32, grey: bool) {
        self.text_at_colour(bytes, font, size, x, y, grey.then_some([0.33, 0.33, 0.33]));
    }
    fn text_at_colour(
        &mut self,
        bytes: Vec<u8>,
        font: Font,
        size: f32,
        x: f32,
        y: f32,
        colour: Option<[f32; 3]>,
    ) {
        let ops = self.ops();
        ops.push(Operation::new("BT", vec![]));
        if let Some([r, g, b]) = colour {
            ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
        }
        ops.push(Operation::new(
            "Tf",
            vec![Object::Name(font.name().to_vec()), size.into()],
        ));
        ops.push(Operation::new("Td", vec![x.into(), y.into()]));
        ops.push(Operation::new(
            "Tj",
            vec![Object::String(bytes, StringFormat::Literal)],
        ));
        ops.push(Operation::new("ET", vec![]));
        if colour.is_some() {
            ops.push(Operation::new("rg", vec![0.into(), 0.into(), 0.into()]));
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<f32>, stroke: bool) {
        let ops = self.ops();
        if let Some(g) = fill {
            ops.push(Operation::new("g", vec![g.into()]));
            ops.push(Operation::new(
                "re",
                vec![x.into(), y.into(), w.into(), h.into()],
            ));
            ops.push(Operation::new("f", vec![]));
            ops.push(Operation::new("g", vec![0.into()]));
        }
        if stroke {
            ops.push(Operation::new("G", vec![0.6.into()]));
            ops.push(Operation::new("w", vec![0.5.into()]));
            ops.push(Operation::new(
                "re",
                vec![x.into(), y.into(), w.into(), h.into()],
            ));
            ops.push(Operation::new("S", vec![]));
            ops.push(Operation::new("G", vec![0.into()]));
        }
    }
}

pub(crate) fn write_pdf(doc: &Doc, layout: &mut Layout) -> Result<Vec<u8>, Error> {
    let mut w = Writer {
        layout,
        pages: Vec::new(),
        y: 0.0,
    };
    w.new_page();
    let mut numbers = [0u32; 9];
    for block in &doc.blocks {
        if !matches!(block, Block::Item(..)) {
            numbers = [0; 9];
        }
        match block {
            Block::Heading(level, spans) => {
                let size = [22.0, 18.0, 15.0, 13.0, 12.0, 11.0][(*level).clamp(1, 6) as usize - 1];
                // Keep a heading with at least two lines of what follows.
                w.ensure(size * 1.45 + 40.0);
                w.y -= size * 0.6;
                let words = w.words(spans, size, true, false);
                w.paragraph(words, 0.0, size * 1.3, None, false);
                w.y -= 4.0;
            }
            Block::Paragraph(spans) => {
                let words = w.words(spans, 11.0, false, false);
                w.paragraph(words, 0.0, 16.0, None, false);
                w.y -= 7.0;
            }
            Block::Item(ordered, level, spans) => {
                let level = *level as usize;
                numbers[level] += 1;
                numbers[level + 1..].iter_mut().for_each(|n| *n = 0);
                let marker = if *ordered {
                    format!("{}.", numbers[level])
                } else {
                    ["•", "–", "•"][level % 3].to_string()
                };
                let marker = w.encode(&marker);
                let words = w.words(spans, 11.0, false, false);
                w.paragraph(
                    words,
                    20.0 + 18.0 * level as f32,
                    16.0,
                    Some((marker, Font::Regular, 11.0)),
                    false,
                );
                w.y -= 2.0;
            }
            Block::Quote(spans) => {
                let start = w.y;
                let page = w.pages.len();
                let words = w.words(spans, 11.0, false, true);
                w.paragraph(words, 18.0, 16.0, None, true);
                if w.pages.len() == page {
                    let (x, y) = (w.layout.margin + 6.0, w.y);
                    w.rect(x, y, 2.0, start - y, Some(0.75), false);
                }
                w.y -= 7.0;
            }
            Block::Code(code) => {
                for line in code.split('\n') {
                    w.ensure(13.0);
                    let top = w.y;
                    let span = Span {
                        text: if line.is_empty() {
                            " ".into()
                        } else {
                            line.into()
                        },
                        code: true,
                        ..Span::default()
                    };
                    let words = w.words(std::slice::from_ref(&span), 10.0, false, false);
                    let page = w.pages.len();
                    w.paragraph(words, 8.0, 13.0, None, false);
                    if w.pages.len() == page {
                        // Draw the shaded band behind the text already placed.
                        let (x, y, width) = (w.layout.margin, w.y, w.width());
                        let ops = w.ops();
                        let band = vec![
                            Operation::new("g", vec![0.955.into()]),
                            Operation::new(
                                "re",
                                vec![x.into(), y.into(), width.into(), (top - y).into()],
                            ),
                            Operation::new("f", vec![]),
                            Operation::new("g", vec![0.into()]),
                        ];
                        let at = ops
                            .iter()
                            .rposition(|o| o.operator == "BT")
                            .unwrap_or(ops.len());
                        ops.splice(at..at, band);
                    }
                }
                w.y -= 8.0;
            }
            Block::Table(rows) => {
                let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
                if cols == 0 {
                    continue;
                }
                let col_w = w.width() / cols as f32;
                for (r, row) in rows.iter().enumerate() {
                    // Measure each cell, then draw the row on one page.
                    let mut cells = Vec::new();
                    let mut height: f32 = 0.0;
                    for c in 0..cols {
                        let text = row.get(c).cloned().unwrap_or_default();
                        let span = Span {
                            text,
                            bold: r == 0,
                            ..Span::default()
                        };
                        let words = w.words(std::slice::from_ref(&span), 9.5, false, false);
                        let lines = wrap_count(&words, col_w - 8.0);
                        height = height.max(lines as f32 * 13.0 + 6.0);
                        cells.push(words);
                    }
                    let height = height.min(w.layout.page.1 - 2.0 * w.layout.margin);
                    w.ensure(height);
                    let top = w.y;
                    for (c, words) in cells.into_iter().enumerate() {
                        let x = w.layout.margin + c as f32 * col_w;
                        if r == 0 {
                            w.rect(x, top - height, col_w, height, Some(0.93), false);
                        }
                        w.rect(x, top - height, col_w, height, None, true);
                        let saved_margin = w.layout.margin;
                        // Lay the cell out as a narrow paragraph.
                        w.y = top - 3.0;
                        let indent = x - saved_margin + 4.0;
                        let right = w.width() - (indent + col_w - 8.0);
                        let original = w.layout.page.0;
                        w.layout.page.0 -= right;
                        w.paragraph(words, indent, 13.0, None, false);
                        w.layout.page.0 = original;
                    }
                    w.y = top - height;
                }
                w.y -= 10.0;
            }
            Block::Rule => {
                w.ensure(14.0);
                w.y -= 7.0;
                let (x, y, width) = (w.layout.margin, w.y, w.width());
                w.rect(x, y, width, 0.6, Some(0.7), false);
                w.y -= 7.0;
            }
            Block::PageBreak => w.new_page(),
        }
    }
    let replaced = w.layout.replaced;
    let page_size = w.layout.page;
    let pages = w.pages;
    let _ = replaced;
    let mut pdf = Document::with_version("1.7");
    let pages_id = pdf.new_object_id();
    let mut fonts = lopdf::Dictionary::new();
    for (name, base) in [
        ("F1", "Helvetica"),
        ("F2", "Helvetica-Bold"),
        ("F3", "Helvetica-Oblique"),
        ("F4", "Helvetica-BoldOblique"),
        ("F5", "Courier"),
    ] {
        let id = pdf.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>base,"Encoding"=>"WinAnsiEncoding"});
        fonts.set(name, id);
    }
    let resources = pdf.add_object(dictionary! {"Font"=>fonts});
    let mut kids = Vec::new();
    for page in pages {
        let content = Content {
            operations: page.ops,
        }
        .encode()
        .map_err(|e| Error::Pdf(e.to_string()))?;
        let mut stream = Stream::new(dictionary! {}, content);
        let _ = stream.compress();
        let content_id = pdf.add_object(stream);
        let mut annots = Vec::new();
        for (rect, url) in page.links {
            let id = pdf.add_object(dictionary! {
                "Type"=>"Annot","Subtype"=>"Link",
                "Rect"=>rect.iter().map(|v| Object::Real(f64::from(*v))).collect::<Vec<_>>(),
                "Border"=>vec![0.into(),0.into(),0.into()],
                "A"=>dictionary!{"S"=>"URI","URI"=>Object::string_literal(url)}
            });
            annots.push(id.into());
        }
        let mut dict = dictionary! {
            "Type"=>"Page","Parent"=>pages_id,
            "MediaBox"=>vec![0.into(),0.into(),Object::Real(f64::from(page_size.0)),Object::Real(f64::from(page_size.1))],
            "Contents"=>content_id,"Resources"=>resources
        };
        if !annots.is_empty() {
            dict.set("Annots", annots);
        }
        kids.push(pdf.add_object(dict).into());
    }
    let count = kids.len() as i64;
    pdf.objects.insert(
        pages_id,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>count}.into(),
    );
    let catalog = pdf.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages_id});
    pdf.trailer.set("Root", catalog);
    let mut info = dictionary! {"Producer"=>Object::string_literal("Filewirl")};
    if let Some(title) = doc.inferred_title() {
        info.set("Title", crate::image_pdf::text(&title));
    }
    let info = pdf.add_object(info);
    pdf.trailer.set("Info", info);
    let mut out = Vec::new();
    pdf.save_to(&mut out)
        .map_err(|e| Error::Pdf(e.to_string()))?;
    Ok(out)
}

fn wrap_count(words: &[Word], max: f32) -> usize {
    let mut lines = 1;
    let mut used = 0.0;
    for word in words {
        let space = word.font.width(b' ') * word.size / 1000.0;
        let parts = (word.width / max).ceil().max(1.0) as usize;
        if parts > 1 {
            lines += parts;
            used = 0.0;
            continue;
        }
        if used > 0.0 && used + word.width > max {
            lines += 1;
            used = 0.0;
        }
        used += word.width + if word.space { space } else { 0.0 };
        if word.newline {
            lines += 1;
            used = 0.0;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::doc::from_markdown;
    #[test]
    fn writes_a_valid_multi_page_pdf_with_links_and_replacements() {
        let mut md = String::from(
            "# Title\n\nA [link](https://example.com) and ünïcödé plus 漢字.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\ncode line\n```\n\n",
        );
        for i in 0..200 {
            md.push_str(&format!(
                "- item {i} with some words to wrap across the page width maybe\n"
            ));
        }
        let doc = from_markdown(&md);
        let mut layout = Layout {
            page: (595.28, 841.89),
            margin: 56.0,
            replaced: 0,
        };
        let bytes = write_pdf(&doc, &mut layout).unwrap();
        assert_eq!(layout.replaced, 2);
        let pdf = Document::load_mem(&bytes).unwrap();
        assert!(pdf.get_pages().len() >= 4);
        let text = pdf.extract_text(&[1]).unwrap();
        assert!(text.contains("Title"));
        assert!(String::from_utf8_lossy(&bytes).contains("/URI"));
    }
    #[test]
    fn widths_match_the_core_metrics() {
        assert_eq!(Font::Regular.width(b'W'), 944.0);
        assert_eq!(Font::Bold.width(b'm'), 889.0);
        assert_eq!(Font::Mono.width(b'i'), 600.0);
        assert_eq!(win_ansi('—'), Some(0x97));
        assert_eq!(win_ansi('漢'), None);
    }
}
