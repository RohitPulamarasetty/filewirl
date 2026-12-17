//! Running header and footer text, part of the PDF stamp.
use crate::Error;
use crate::files::pdf_fonts::Fonts;
use lopdf::{Object, content::Operation};
use serde::{Deserialize, Serialize};

/// Text at the left, centre and right of one margin. `{n}` is the page number
/// and `{total}` the page count.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct PdfMarginText {
    pub left: String,
    pub center: String,
    pub right: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct PdfHeaderFooter {
    pub header: PdfMarginText,
    pub footer: PdfMarginText,
    /// Points, 6 to 72.
    pub size: f32,
    /// Distance from the page edge in points, 0 to 144.
    pub margin: f32,
    pub color: [u8; 3],
    /// Leave the first page (a cover) bare.
    pub skip_first: bool,
    /// 1-based inclusive ranges; empty for every page.
    pub pages: Vec<[u32; 2]>,
    /// What `{date}` shows; today as YYYY-MM-DD when omitted.
    pub date: Option<String>,
}
impl Default for PdfHeaderFooter {
    fn default() -> Self {
        Self {
            header: PdfMarginText::default(),
            footer: PdfMarginText::default(),
            size: 10.0,
            margin: 28.0,
            color: [0, 0, 0],
            skip_first: false,
            pages: Vec::new(),
            date: None,
        }
    }
}

fn texts(h: &PdfHeaderFooter) -> [(&str, bool, u8); 6] {
    [
        (&h.header.left, true, 0),
        (&h.header.center, true, 1),
        (&h.header.right, true, 2),
        (&h.footer.left, false, 0),
        (&h.footer.center, false, 1),
        (&h.footer.right, false, 2),
    ]
}

pub(crate) fn validate(h: &PdfHeaderFooter) -> Result<(), Error> {
    let bad = |m: &str| Err(Error::InvalidOptions(m.into()));
    if texts(h).iter().all(|t| t.0.trim().is_empty()) {
        return bad("Enter header or footer text.");
    }
    if texts(h)
        .iter()
        .any(|t| t.0.chars().count() > 200 || t.0.chars().any(char::is_control))
    {
        return bad("Each header or footer text is one line of up to 200 characters.");
    }
    if !(6.0..=72.0).contains(&h.size) || !(0.0..=144.0).contains(&h.margin) {
        return bad("Header text is 6 to 72 points, with a margin of 0 to 144.");
    }
    if h.pages.iter().any(|[a, b]| *a == 0 || a > b) {
        return bad("Page ranges start at 1 and run first to last.");
    }
    Ok(())
}

/// Fills in `{date}` and `{file}`, the first source's name without extension.
pub(crate) fn resolve(h: &PdfHeaderFooter, source: &std::path::Path) -> PdfHeaderFooter {
    let file: String = source
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    let date = h.date.clone().unwrap_or_else(|| {
        crate::files::clock::local(std::time::SystemTime::now())
            .map(|t| format!("{:04}-{:02}-{:02}", t.year, t.month, t.day))
            .unwrap_or_default()
    });
    let mut out = h.clone();
    for text in [&mut out.header, &mut out.footer]
        .into_iter()
        .flat_map(|m| [&mut m.left, &mut m.center, &mut m.right])
    {
        *text = text
            .replace("{date}", &date)
            .replace("{file}", &file)
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
    }
    out
}

/// Adds drawing commands in upright page coordinates.
pub(crate) fn draw(
    h: &PdfHeaderFooter,
    fonts: &mut Fonts,
    (number, total): (u32, u32),
    (width, height): (f32, f32),
    prefix: &str,
    replaced: &mut usize,
    ops: &mut Vec<Operation>,
) {
    if (h.skip_first && number == 1)
        || (!h.pages.is_empty() && !h.pages.iter().any(|[a, b]| (*a..=*b).contains(&number)))
    {
        return;
    }
    let color = h.color.map(|c| Object::from(f32::from(c) / 255.0));
    for (text, top, column) in texts(h) {
        let text = text
            .trim()
            .replace("{n}", &number.to_string())
            .replace("{total}", &total.to_string());
        if text.is_empty() {
            continue;
        }
        let line = crate::pdf_stamp::shape(fonts, &text, replaced);
        let length = line.width * h.size / 1000.0;
        let x = match column {
            0 => h.margin,
            1 => (width - length) / 2.0,
            _ => width - h.margin - length,
        };
        let y = if top {
            height - h.margin - h.size * 0.75
        } else {
            h.margin
        };
        ops.push(Operation::new("rg", color.to_vec()));
        ops.push(Operation::new("BT", vec![]));
        ops.push(Operation::new(
            "Tm",
            vec![1.into(), 0.into(), 0.into(), 1.into(), x.into(), y.into()],
        ));
        crate::pdf_stamp::text_ops(&line, h.size, prefix, ops);
        ops.push(Operation::new("ET", vec![]));
    }
}
