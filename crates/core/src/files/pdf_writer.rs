//! Lays out the shared document model as a paginated PDF. Text the standard
//! PDF fonts (Helvetica and Courier) can draw uses them, so nothing is
//! embedded for Western European text. Anything else is drawn with an
//! installed font, embedded as a subset (see `pdf_fonts`). A character no
//! installed font can draw becomes “?” and the caller is told how many.
use super::doc::{Block, Doc, Span};
use super::pdf_fonts;
use super::picture::Picture;
use crate::Error;
use lopdf::{
    Document, Object, Stream, StringFormat, content::Content, content::Operation, dictionary,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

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

/// Where a glyph comes from: a standard font (one WinAnsi byte) or an
/// embedded font (a two-byte glyph id).
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Std(Font),
    Embedded(usize),
}
impl Face {
    fn name(self) -> Vec<u8> {
        match self {
            Face::Std(font) => font.name().to_vec(),
            Face::Embedded(i) => pdf_fonts::Fonts::name(i),
        }
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    face: Face,
    code: u16,
    /// Advance in points after shaping.
    width: f32,
    /// Advance in points the PDF's width table gives the glyph.
    nominal: f32,
}

fn std_glyph(font: Font, byte: u8, size: f32) -> Glyph {
    let width = font.width(byte) * size / 1000.0;
    Glyph {
        face: Face::Std(font),
        code: u16::from(byte),
        width,
        nominal: width,
    }
}

fn style(font: Font) -> pdf_fonts::Style {
    pdf_fonts::Style {
        bold: matches!(font, Font::Bold | Font::BoldItalic),
        italic: matches!(font, Font::Italic | Font::BoldItalic),
        mono: font == Font::Mono,
    }
}

fn is_rtl(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

/// Display order of words with these bidi levels (rule L2 of UAX #9).
fn visual_order(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let max = levels.iter().copied().max().unwrap_or(0);
    let lowest_odd = levels
        .iter()
        .copied()
        .filter(|l| l % 2 == 1)
        .min()
        .unwrap_or(max + 1);
    for level in (lowest_odd..=max).rev() {
        let mut i = 0;
        while i < order.len() {
            if levels[order[i]] >= level {
                let start = i;
                while i < order.len() && levels[order[i]] >= level {
                    i += 1;
                }
                order[start..i].reverse();
            } else {
                i += 1;
            }
        }
    }
    order
}

struct Word {
    glyphs: Vec<Glyph>,
    font: Font,
    size: f32,
    width: f32,
    link: Option<String>,
    /// A space follows this word.
    space: bool,
    newline: bool,
    text: String,
    /// Bidi embedding level; odd is right to left.
    level: u8,
    /// The paragraph reads right to left.
    rtl: bool,
}

/// Columns narrower than this break words into single letters.
const MIN_COLUMN: f32 = 60.0;
/// The height of a line of table text.
const CELL_LINE: f32 = 13.8;

/// Break words into lines no wider than `max`.
fn wrap(words: Vec<Word>, max: f32) -> Vec<Vec<Word>> {
    let mut lines: Vec<Vec<Word>> = vec![Vec::new()];
    let mut used = 0.0;
    for mut word in words {
        // A word wider than the line is broken into pieces that fit. The rest
        // is consumed from the front, so one enormous word costs time in
        // proportion to its length, not its length squared.
        if word.width > max && word.glyphs.len() > 1 {
            let mut rest: std::collections::VecDeque<Glyph> =
                std::mem::take(&mut word.glyphs).into();
            let mut remaining = word.width;
            while remaining > max && rest.len() > 1 {
                let mut take = 0;
                let mut w = 0.0;
                for (i, g) in rest.iter().enumerate() {
                    if w + g.width > max - used && i > 0 {
                        break;
                    }
                    w += g.width;
                    take = i + 1;
                }
                if take == 0 || used > 0.0 && take < 2 {
                    lines.push(Vec::new());
                    used = 0.0;
                    continue;
                }
                let piece = Word {
                    glyphs: rest.drain(..take).collect(),
                    font: word.font,
                    size: word.size,
                    width: w,
                    link: word.link.clone(),
                    space: false,
                    newline: false,
                    text: String::new(),
                    level: word.level,
                    rtl: word.rtl,
                };
                lines.last_mut().unwrap().push(piece);
                lines.push(Vec::new());
                used = 0.0;
                remaining -= w;
            }
            word.glyphs = rest.into();
            word.width = word.glyphs.iter().map(|g| g.width).sum();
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
    lines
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
    fonts: pdf_fonts::Fonts,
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
    fn shaped(&mut self, font: usize, text: &str, size: f32) -> Vec<Glyph> {
        self.fonts
            .shape(font, text)
            .into_iter()
            .map(|g| Glyph {
                face: Face::Embedded(font),
                code: g.gid,
                width: g.advance * size / 1000.0,
                nominal: g.nominal * size / 1000.0,
            })
            .collect()
    }
    fn flush(&mut self, out: &mut Vec<Glyph>, run: &mut String, font: Option<usize>, size: f32) {
        if let Some(f) = font
            && !run.is_empty()
        {
            out.extend(self.shaped(f, run, size));
        }
        run.clear();
    }
    /// Glyphs for one word: standard fonts where they can draw it, an
    /// installed font for the rest, “?” where nothing can.
    fn glyphs(&mut self, text: &str, font: Font, size: f32) -> Vec<Glyph> {
        let text: String = text
            .nfc()
            .filter(|c| !matches!(c, '\u{200B}' | '\u{FEFF}' | '\u{00AD}'))
            .collect();
        // A base character with its combining marks stays together.
        let mut clusters: Vec<&str> = Vec::new();
        let mut start = 0;
        for (i, c) in text.char_indices() {
            if i > 0 && !is_combining_mark(c) && !pdf_fonts::ignorable(c) {
                clusters.push(&text[start..i]);
                start = i;
            }
        }
        if start < text.len() {
            clusters.push(&text[start..]);
        }
        let standard = |cluster: &str| cluster.chars().all(|c| win_ansi(c).is_some());
        let plain = |cluster: &str, out: &mut Vec<Glyph>| {
            out.extend(
                cluster
                    .chars()
                    .filter_map(win_ansi)
                    .map(|b| std_glyph(font, b, size)),
            );
        };
        let mut out = Vec::new();
        if clusters.iter().all(|c| standard(c)) {
            for cluster in clusters {
                plain(cluster, &mut out);
            }
            return out;
        }
        let style = style(font);
        // One font for the whole word looks consistent when one has it all.
        if let Some(f) = self.fonts.find(&text, style, None) {
            return self.shaped(f, &text, size);
        }
        let mut run = String::new();
        let mut run_font = None;
        for cluster in clusters {
            if standard(cluster) {
                self.flush(&mut out, &mut run, run_font, size);
                plain(cluster, &mut out);
                continue;
            }
            match self.fonts.find(cluster, style, run_font) {
                Some(f) => {
                    if Some(f) != run_font {
                        self.flush(&mut out, &mut run, run_font, size);
                        run_font = Some(f);
                    }
                    run.push_str(cluster);
                }
                None => {
                    self.flush(&mut out, &mut run, run_font, size);
                    self.layout.replaced += 1;
                    out.push(std_glyph(font, b'?', size));
                }
            }
        }
        self.flush(&mut out, &mut run, run_font, size);
        out
    }
    fn word(
        &mut self,
        text: &str,
        font: Font,
        size: f32,
        link: Option<String>,
        space: bool,
    ) -> Word {
        let glyphs = self.glyphs(text, font, size);
        Word {
            width: glyphs.iter().map(|g| g.width).sum(),
            glyphs,
            font,
            size,
            link,
            space,
            newline: false,
            text: text.to_owned(),
            level: 0,
            rtl: false,
        }
    }
    fn words(&mut self, spans: &[Span], size: f32, bold: bool, italic: bool) -> Vec<Word> {
        let mut words: Vec<Word> = Vec::new();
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
                    last.newline = true;
                }
                // One space separates words; any further ones are layout, such
                // as indentation or columns, and travel with the next word.
                let mut current = String::new();
                let mut has_text = false;
                for c in line.chars() {
                    if c != ' ' && c != '\t' {
                        current.push(c);
                        has_text = true;
                        continue;
                    }
                    let spaces = if c == '\t' { 4 } else { 1 };
                    if font == Font::Mono || has_text {
                        words.push(self.word(&current, font, size, span.link.clone(), true));
                        current.clear();
                        has_text = false;
                        // A tab is wider than the space that ends a word.
                        if font != Font::Mono {
                            current.extend(std::iter::repeat_n('\u{a0}', spaces - 1));
                        }
                        continue;
                    }
                    // A space opening a new span belongs to the word before.
                    match words.last_mut() {
                        Some(last)
                            if current.is_empty() && li == 0 && !last.space && !last.newline =>
                        {
                            last.space = true;
                        }
                        _ => current.extend(std::iter::repeat_n('\u{a0}', spaces)),
                    }
                }
                if !current.is_empty() {
                    let word = self.word(&current, font, size, span.link.clone(), false);
                    words.push(word);
                }
            }
        }
        if words.iter().any(|w| w.text.chars().any(is_rtl)) {
            let mut joined = String::new();
            let mut starts = Vec::new();
            for w in &words {
                starts.push(joined.len());
                joined.push_str(&w.text);
                joined.push(' ');
            }
            let info = unicode_bidi::BidiInfo::new(&joined, None);
            let rtl = info.paragraphs.first().is_some_and(|p| p.level.is_rtl());
            for (w, s) in words.iter_mut().zip(starts) {
                w.level = info.levels.get(s).map_or(0, |l| l.number());
                w.rtl = rtl;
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
        prefix: Option<Word>,
        grey: bool,
    ) {
        let max = self.width() - indent;
        self.place(wrap(words, max), max, indent, leading, prefix, grey);
    }
    /// Draw lines already wrapped to `max`, moving to new pages as needed.
    fn place(
        &mut self,
        lines: Vec<Vec<Word>>,
        max: f32,
        indent: f32,
        leading: f32,
        prefix: Option<Word>,
        grey: bool,
    ) {
        let mut first = true;
        let grey_colour = grey.then_some([0.33, 0.33, 0.33]);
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
            if first && let Some(p) = &prefix {
                self.text_at_colour(&p.glyphs, p.size, x - p.width - 6.0, baseline, grey_colour);
            }
            first = false;
            let spacing = |w: &Word| w.font.width(b' ') * w.size / 1000.0;
            // Right-to-left paragraphs line up on the right margin.
            if line.first().is_some_and(|w| w.rtl) {
                let n = line.len();
                let width: f32 = line
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        w.width
                            + if w.space && i + 1 < n {
                                spacing(w)
                            } else {
                                0.0
                            }
                    })
                    .sum();
                x += (max - width).max(0.0);
            }
            let order = if line.iter().any(|w| w.level % 2 == 1) {
                visual_order(&line.iter().map(|w| w.level).collect::<Vec<_>>())
            } else {
                (0..line.len()).collect()
            };
            for (position, &i) in order.iter().enumerate() {
                let word = &line[i];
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
                let colour = if word.link.is_some() {
                    Some([0.02, 0.33, 0.76])
                } else {
                    grey_colour
                };
                self.text_at_colour(&word.glyphs, word.size, x, baseline, colour);
                x += word.width;
                // Neighbours on the page are separated if either end of the
                // stretch of text between them had a space.
                if let Some(&next) = order.get(position + 1) {
                    let (low, high) = (i.min(next), i.max(next));
                    if line[low].space || line[high - 1].space {
                        x += spacing(&line[low]);
                    }
                }
            }
        }
    }

    /// A grid of equal columns. A table too wide to stay readable is drawn in
    /// parts, each starting with the first column again.
    fn table(&mut self, rows: &[Vec<String>]) {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return;
        }
        let fits = ((self.width() / MIN_COLUMN) as usize).max(2);
        let parts: Vec<Vec<usize>> = if cols <= fits {
            vec![(0..cols).collect()]
        } else {
            (1..cols)
                .collect::<Vec<_>>()
                .chunks(fits - 1)
                .map(|chunk| std::iter::once(0).chain(chunk.iter().copied()).collect())
                .collect()
        };
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                self.y -= 10.0;
            }
            for (r, row) in rows.iter().enumerate() {
                self.row(row, part, r == 0);
            }
        }
    }
    /// One row, continued on the next page only when it is taller than a page.
    fn row(&mut self, row: &[String], columns: &[usize], header: bool) {
        let col_w = self.width() / columns.len() as f32;
        let inner = col_w - 8.0;
        let mut cells: Vec<Vec<Vec<Word>>> = columns
            .iter()
            .map(|c| {
                let span = Span {
                    text: row.get(*c).cloned().unwrap_or_default(),
                    bold: header,
                    ..Span::default()
                };
                let words = self.words(std::slice::from_ref(&span), 9.5, false, false);
                wrap(words, inner)
            })
            .collect();
        let page_lines = ((self.top() - self.layout.margin - 6.0) / CELL_LINE) as usize;
        loop {
            let longest = cells.iter().map(Vec::len).max().unwrap_or(0).max(1);
            let take = longest.min(page_lines.max(1));
            let height = take as f32 * CELL_LINE + 6.0;
            self.ensure(height);
            let top = self.y;
            for (c, lines) in cells.iter_mut().enumerate() {
                let x = self.layout.margin + c as f32 * col_w;
                if header {
                    self.rect(x, top - height, col_w, height, Some(0.93), false);
                }
                self.rect(x, top - height, col_w, height, None, true);
                let now: Vec<Vec<Word>> = lines.drain(..take.min(lines.len())).collect();
                self.y = top - 3.0;
                let indent = x - self.layout.margin + 4.0;
                self.place(now, inner, indent, CELL_LINE, None, false);
            }
            self.y = top - height;
            if cells.iter().all(Vec::is_empty) {
                break;
            }
        }
    }

    fn text_at_colour(
        &mut self,
        glyphs: &[Glyph],
        size: f32,
        x: f32,
        y: f32,
        colour: Option<[f32; 3]>,
    ) {
        if glyphs.is_empty() {
            return;
        }
        let ops = self.ops();
        ops.push(Operation::new("BT", vec![]));
        if let Some([r, g, b]) = colour {
            ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
        }
        ops.push(Operation::new("Td", vec![x.into(), y.into()]));
        for run in glyphs.chunk_by(|a, b| a.face == b.face) {
            let face = run[0].face;
            let format = match face {
                Face::Std(_) => StringFormat::Literal,
                Face::Embedded(_) => StringFormat::Hexadecimal,
            };
            ops.push(Operation::new(
                "Tf",
                vec![Object::Name(face.name()), size.into()],
            ));
            let mut array = Vec::new();
            let mut bytes = Vec::new();
            for g in run {
                match face {
                    Face::Std(_) => bytes.push(g.code as u8),
                    Face::Embedded(_) => bytes.extend(g.code.to_be_bytes()),
                }
                // Shaping can change an advance (kerning, joining forms);
                // TJ moves the next glyph to where shaping put it.
                let adjust = (g.nominal - g.width) * 1000.0 / size;
                if adjust.abs() > 0.01 {
                    array.push(Object::String(std::mem::take(&mut bytes), format));
                    array.push(Object::Real(f64::from(adjust)));
                }
            }
            if !bytes.is_empty() {
                array.push(Object::String(bytes, format));
            }
            ops.push(Operation::new("TJ", vec![Object::Array(array)]));
        }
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
        fonts: pdf_fonts::Fonts::default(),
    };
    w.new_page();
    let mut images: Vec<Picture> = Vec::new();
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
                numbers[level] = if *ordered { numbers[level] + 1 } else { 0 };
                numbers[level + 1..].iter_mut().for_each(|n| *n = 0);
                let marker = if *ordered {
                    format!("{}.", numbers[level])
                } else {
                    ["•", "–", "•"][level % 3].to_string()
                };
                let marker = Span {
                    text: marker,
                    ..Span::default()
                };
                let marker = w
                    .words(std::slice::from_ref(&marker), 11.0, false, false)
                    .into_iter()
                    .next();
                let words = w.words(spans, 11.0, false, false);
                w.paragraph(words, 20.0 + 18.0 * level as f32, 16.0, marker, false);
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
                            line.replace('\t', "    ")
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
                w.table(rows);
                w.y -= 10.0;
            }
            Block::Image(picture) => {
                let height = w.top() - w.layout.margin;
                let (width, height) = picture.fit(w.width(), height);
                w.ensure(height);
                w.y -= height;
                let index = images
                    .iter()
                    .position(|p| p.data == picture.data)
                    .unwrap_or_else(|| {
                        images.push(picture.clone());
                        images.len() - 1
                    });
                let (x, y) = (w.layout.margin, w.y);
                let ops = w.ops();
                ops.push(Operation::new("q", vec![]));
                ops.push(Operation::new(
                    "cm",
                    vec![
                        width.into(),
                        0.into(),
                        0.into(),
                        height.into(),
                        x.into(),
                        y.into(),
                    ],
                ));
                ops.push(Operation::new(
                    "Do",
                    vec![Object::Name(format!("Im{index}").into_bytes())],
                ));
                ops.push(Operation::new("Q", vec![]));
                w.y -= 8.0;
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
    // A break at the very end would leave a blank last page.
    if matches!(doc.blocks.last(), Some(Block::PageBreak))
        && w.pages.len() > 1
        && w.pages.last().is_some_and(|p| p.ops.is_empty())
    {
        w.pages.pop();
    }
    let page_size = w.layout.page;
    let pages = w.pages;
    let embedded = w.fonts;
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
    for (name, id) in embedded.write(&mut pdf) {
        fonts.set(name, id);
    }
    let mut objects = lopdf::Dictionary::new();
    for (index, picture) in images.iter().enumerate() {
        objects.set(format!("Im{index}"), image_object(&mut pdf, picture)?);
    }
    let resources = pdf.add_object(dictionary! {"Font"=>fonts,"XObject"=>objects});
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
                "A"=>dictionary!{"S"=>"URI","URI"=>Object::string_literal(ascii_url(&url))}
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

/// A link address in PDF must be ASCII; other bytes are percent-encoded.
fn ascii_url(url: &str) -> String {
    url.bytes()
        .map(|b| {
            if b.is_ascii_graphic() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// A picture as a PDF image: a JPEG goes in as it is, anything else as pixels,
/// with transparency kept in a mask.
fn image_object(pdf: &mut Document, picture: &Picture) -> Result<lopdf::ObjectId, Error> {
    let (w, h) = (i64::from(picture.pixels.0), i64::from(picture.pixels.1));
    let space = |grey: bool| if grey { "DeviceGray" } else { "DeviceRGB" };
    let mut dict = dictionary! {
        "Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"BitsPerComponent"=>8,
        "ColorSpace"=>space(picture.grey)
    };
    if picture.jpeg {
        dict.set("Filter", "DCTDecode");
        // PDF viewers go by the colours named here, not by those in the JPEG.
        if let Some(icc) = crate::codec::jpeg_profile(&picture.data, picture.grey) {
            let profile = pdf.add_object(Stream::new(
                dictionary! {
                    "N"=>if picture.grey { 1 } else { 3 },"Alternate"=>space(picture.grey)
                },
                icc,
            ));
            dict.set(
                "ColorSpace",
                vec![Object::Name(b"ICCBased".to_vec()), profile.into()],
            );
        }
        return Ok(pdf.add_object(Stream::new(dict, picture.data.to_vec())));
    }
    let rgba = crate::codec::srgb_from_bytes(&picture.data, &crate::Cancellation::default())
        .map_err(|_| Error::InvalidInput("A picture in this document is damaged.".into()))?
        .0
        .to_rgba8();
    let mut colour = Vec::with_capacity(rgba.len() / 4 * 3);
    let mut alpha = Vec::with_capacity(rgba.len() / 4);
    for pixel in rgba.pixels() {
        colour.extend_from_slice(&pixel.0[..3]);
        alpha.push(pixel.0[3]);
    }
    if alpha.iter().any(|a| *a != 255) {
        let mut mask = Stream::new(
            dictionary! {
                "Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,
                "BitsPerComponent"=>8,"ColorSpace"=>"DeviceGray"
            },
            alpha,
        );
        let _ = mask.compress();
        dict.set("SMask", pdf.add_object(mask));
    }
    let mut stream = Stream::new(dict, colour);
    let _ = stream.compress();
    Ok(pdf.add_object(stream))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::doc::from_markdown;

    /// Photos from phones and cameras often use more colours than sRGB. Without
    /// their profile they look dull in the PDF.
    #[test]
    fn pictures_keep_the_colours_their_profile_gives_them() {
        use image::ImageEncoder;
        let icc = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let red = [255u8, 0, 0].repeat(64);
        let picture = |jpeg: bool| {
            let mut data = Vec::new();
            let rgb = image::ExtendedColorType::Rgb8;
            if jpeg {
                let mut e = image::codecs::jpeg::JpegEncoder::new(&mut data);
                e.set_icc_profile(icc.clone()).unwrap();
                e.write_image(&red, 8, 8, rgb).unwrap();
            } else {
                let mut e = image::codecs::png::PngEncoder::new(&mut data);
                e.set_icc_profile(icc.clone()).unwrap();
                e.write_image(&[120, 200, 90].repeat(64), 8, 8, rgb)
                    .unwrap();
            }
            Picture {
                jpeg,
                pixels: (8, 8),
                data: std::sync::Arc::new(data),
                ..Default::default()
            }
        };
        let mut pdf = Document::with_version("1.7");
        let id = image_object(&mut pdf, &picture(true)).unwrap();
        let space = pdf.get_object(id).unwrap().as_stream().unwrap();
        let space = space.dict.get(b"ColorSpace").unwrap().as_array().unwrap();
        let profile = pdf.get_object(space[1].as_reference().unwrap()).unwrap();
        assert_eq!(profile.as_stream().unwrap().content, icc);
        let id = image_object(&mut pdf, &picture(false)).unwrap();
        let stored = pdf.get_object(id).unwrap().as_stream().unwrap();
        let first = &stored.decompressed_content().unwrap()[..3];
        // Display P3 (120, 200, 90) is this green in sRGB.
        for (value, expected) in first.iter().zip([89u8, 203, 71]) {
            assert!(value.abs_diff(expected) <= 1, "{first:?}");
        }
    }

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
        // 漢字 needs an installed font; without one each becomes “?”.
        if !pdf_fonts::any_installed() {
            assert_eq!(layout.replaced, 2);
        }
        let pdf = Document::load_mem(&bytes).unwrap();
        assert!(pdf.get_pages().len() >= 4);
        let text = pdf.extract_text(&[1]).unwrap();
        assert!(text.contains("Title"));
        assert!(String::from_utf8_lossy(&bytes).contains("/URI"));
    }
    #[test]
    fn one_enormous_word_wraps_in_linear_time_and_keeps_every_letter() {
        let wrapped = |letters: usize| {
            let doc = from_markdown(&"x".repeat(letters));
            let mut layout = Layout {
                page: (595.28, 841.89),
                margin: 56.0,
                replaced: 0,
            };
            let started = std::time::Instant::now();
            let bytes = write_pdf(&doc, &mut layout).unwrap();
            (Document::load_mem(&bytes).unwrap(), started.elapsed())
        };
        let (small, _) = wrapped(5_000);
        let pages: Vec<u32> = small.get_pages().keys().copied().collect();
        let kept: usize = pages
            .iter()
            .map(|p| small.extract_text(&[*p]).unwrap().matches('x').count())
            .sum();
        assert_eq!(kept, 5_000);
        // Quadratic wrapping took minutes at this size.
        let (_, took) = wrapped(400_000);
        assert!(took.as_secs() < 60, "{took:?}");
    }
    #[test]
    fn draws_other_scripts_with_embedded_subsets() {
        if !pdf_fonts::any_installed() {
            return;
        }
        let md = "# Ελληνικά\n\nПривет мир. Zażółć gęślą jaźń. 漢字かな 한국어.\n\nمرحبا بالعالم 123\n\nनमस्ते दुनिया\n\n`код ∑ → ✓`\n";
        let doc = from_markdown(md);
        let mut layout = Layout {
            page: (595.28, 841.89),
            margin: 56.0,
            replaced: 0,
        };
        let bytes = write_pdf(&doc, &mut layout).unwrap();
        if let Ok(dir) = std::env::var("FILEWIRL_PDF_SAMPLE") {
            std::fs::write(std::path::Path::new(&dir).join("unicode.pdf"), &bytes).unwrap();
        }
        assert_eq!(layout.replaced, 0);
        let raw = String::from_utf8_lossy(&bytes);
        assert!(raw.contains("Identity-H"));
        let pdf = Document::load_mem(&bytes).unwrap();
        let text = pdf.extract_text(&[1]).unwrap();
        for word in ["Ελληνικά", "Привет", "Zażółć", "漢字かな", "한국어"]
        {
            assert!(text.contains(word), "{word} missing from {text}");
        }
        // Only the glyphs used are embedded.
        assert!(bytes.len() < 400_000, "{} bytes", bytes.len());
    }
    #[test]
    fn orders_right_to_left_words() {
        assert_eq!(visual_order(&[1, 1, 1]), vec![2, 1, 0]);
        assert_eq!(visual_order(&[0, 1, 1, 0]), vec![0, 2, 1, 3]);
        assert_eq!(visual_order(&[1, 2, 2, 1]), vec![3, 1, 2, 0]);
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
