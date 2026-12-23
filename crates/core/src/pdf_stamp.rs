//! Page numbers and text watermarks drawn onto PDF pages.
//!
//! Stamps are added as an extra content stream on each page, wrapped so the
//! page's own drawing state can't leak into them. Text is shaped with an
//! installed system font and embedded as a subset, so any script a font on
//! this computer can draw works; it is placed upright on rotated pages.
use crate::Error;
use crate::files::pdf_fonts::{Fonts, Style};
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat, dictionary};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfStampPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    #[default]
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfPageNumbers {
    #[serde(default = "bottom_center")]
    pub position: PdfStampPosition,
    /// `{n}` is the page number and `{total}` the last number given: the number
    /// of numbered pages, counted on from `start`.
    #[serde(default = "default_format")]
    pub format: String,
    /// Text size in points, 6 to 72.
    #[serde(default = "default_number_size")]
    pub size: f32,
    /// The number the first numbered page gets.
    #[serde(default = "one")]
    pub start: u32,
    /// Leave the first page (a cover) unnumbered.
    #[serde(default)]
    pub skip_first: bool,
    /// Distance from the page edge in points, 0 to 144.
    #[serde(default = "default_margin")]
    pub margin: f32,
    /// sRGB colour.
    #[serde(default)]
    pub color: [u8; 3],
    /// Pads `{n}` with zeros to at least this many digits, 0 to 12.
    #[serde(default)]
    pub digits: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PdfTextWatermark {
    pub text: String,
    /// Text size in points, 8 to 300.
    #[serde(default = "default_watermark_size")]
    pub size: f32,
    /// 0.05 (faint) to 1 (solid).
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// Runs corner to corner instead of horizontally.
    #[serde(default = "yes")]
    pub diagonal: bool,
    #[serde(default)]
    pub position: PdfStampPosition,
    #[serde(default = "default_margin")]
    pub margin: f32,
    #[serde(default = "default_watermark_color")]
    pub color: [u8; 3],
    /// 1-based inclusive ranges; empty for every page.
    #[serde(default)]
    pub pages: Vec<[u32; 2]>,
    /// Degrees anticlockwise, -180 to 180. Replaces `diagonal` when set.
    #[serde(default)]
    pub angle: Option<f32>,
    /// Repeats the text over the whole page; `position` is then unused.
    #[serde(default)]
    pub tile: bool,
    /// Space between repeated texts in points, 10 to 400.
    #[serde(default = "default_gap")]
    pub gap: f32,
    /// Draws under the page's own content instead of over it.
    #[serde(default)]
    pub behind: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct PdfStamp {
    #[serde(default)]
    pub page_numbers: Option<PdfPageNumbers>,
    #[serde(default)]
    pub watermark: Option<PdfTextWatermark>,
    #[serde(default)]
    pub header_footer: Option<crate::pdf_header::PdfHeaderFooter>,
}

fn bottom_center() -> PdfStampPosition {
    PdfStampPosition::BottomCenter
}
fn default_format() -> String {
    "{n}".into()
}
fn default_number_size() -> f32 {
    11.0
}
fn one() -> u32 {
    1
}
fn default_margin() -> f32 {
    28.0
}
fn default_watermark_size() -> f32 {
    60.0
}
fn default_gap() -> f32 {
    80.0
}
fn default_opacity() -> f32 {
    0.25
}
fn yes() -> bool {
    true
}
fn default_watermark_color() -> [u8; 3] {
    [128, 128, 128]
}

/// The highest number numbering may start at.
const MAX_START: u32 = 999_999_999;
/// Repeated texts one page may hold; the spacing grows to stay under it.
const MAX_TILES: f32 = 3000.0;

fn invalid(message: &str) -> Error {
    Error::InvalidOptions(message.into())
}

pub(crate) fn validate(stamp: &PdfStamp) -> Result<(), Error> {
    if stamp.page_numbers.is_none() && stamp.watermark.is_none() && stamp.header_footer.is_none() {
        return Err(invalid(
            "Choose page numbers, a watermark or header text to add.",
        ));
    }
    if let Some(h) = &stamp.header_footer {
        crate::pdf_header::validate(h)?;
    }
    if let Some(n) = &stamp.page_numbers {
        if !(6.0..=72.0).contains(&n.size) {
            return Err(invalid("Page number size must be 6 to 72 points."));
        }
        if !(0.0..=144.0).contains(&n.margin) {
            return Err(invalid("The margin must be 0 to 144 points."));
        }
        if !n.format.contains("{n}") || n.format.chars().count() > 80 {
            return Err(invalid(
                "The page number format needs {n}, and at most 80 characters.",
            ));
        }
        if n.start > MAX_START {
            return Err(invalid("Start numbering at 999,999,999 or lower."));
        }
        if n.digits > 12 {
            return Err(invalid("Page numbers can be padded to 12 digits."));
        }
    }
    if let Some(w) = &stamp.watermark {
        let length = w.text.trim().chars().count();
        if length == 0 || length > 200 {
            return Err(invalid("Watermark text must be 1 to 200 characters."));
        }
        if !(8.0..=300.0).contains(&w.size) {
            return Err(invalid("Watermark size must be 8 to 300 points."));
        }
        if !(0.05..=1.0).contains(&w.opacity) {
            return Err(invalid("Watermark opacity must be 5% to 100%."));
        }
        if !(0.0..=144.0).contains(&w.margin) {
            return Err(invalid("The margin must be 0 to 144 points."));
        }
        if w.angle.is_some_and(|a| !(-180.0..=180.0).contains(&a)) {
            return Err(invalid("The watermark angle must be -180 to 180 degrees."));
        }
        if !(10.0..=400.0).contains(&w.gap) {
            return Err(invalid(
                "The space between watermarks must be 10 to 400 points.",
            ));
        }
        if w.pages.iter().any(|[a, b]| *a == 0 || a > b) {
            return Err(invalid("Page ranges start at 1 and run first to last."));
        }
    }
    Ok(())
}

/// Glyph id, shaped advance and nominal advance, in 1/1000 em.
type Glyph = (u16, f32, f32);

/// A shaped line of text, ready to draw.
pub(crate) struct Line {
    runs: Vec<(Option<usize>, Vec<Glyph>)>,
    /// Width in 1/1000 em.
    pub(crate) width: f32,
}

/// Shapes `text`, picking a font per run of characters one font can draw.
/// Characters no installed font draws are counted and left out.
pub(crate) fn shape(fonts: &mut Fonts, text: &str, replaced: &mut usize) -> Line {
    let style = Style {
        bold: false,
        italic: false,
        mono: false,
    };
    shape_styled(fonts, text, style, replaced)
}

pub(crate) fn shape_styled(
    fonts: &mut Fonts,
    text: &str,
    style: Style,
    replaced: &mut usize,
) -> Line {
    let mut line = Line {
        runs: Vec::new(),
        width: 0.0,
    };
    let whole = fonts.find(text, style, None);
    let mut pieces: Vec<(Option<usize>, String)> = Vec::new();
    if whole.is_some() {
        pieces.push((whole, text.to_owned()));
    } else {
        let mut current = None;
        for c in text.chars() {
            let s = c.to_string();
            let font = if c.is_whitespace() {
                current.or_else(|| fonts.find(" ", style, None))
            } else {
                fonts.find(&s, style, current)
            };
            if font.is_none() {
                *replaced += 1;
                continue;
            }
            current = font;
            match pieces.last_mut() {
                Some((f, run)) if *f == font => run.push(c),
                _ => pieces.push((font, s)),
            }
        }
    }
    for (font, run) in pieces {
        let Some(i) = font else { continue };
        let glyphs: Vec<(u16, f32, f32)> = fonts
            .shape(i, &run)
            .into_iter()
            .map(|g| (g.gid, g.advance, g.nominal))
            .collect();
        line.width += glyphs.iter().map(|g| g.1).sum::<f32>();
        line.runs.push((Some(i), glyphs));
    }
    line
}

/// A font resource name no other content on the page uses: each stamping
/// pass gets its own prefix, so stamping twice never swaps fonts.
pub(crate) fn resource_name(prefix: &str, font: usize) -> Vec<u8> {
    let mut name = prefix.as_bytes().to_vec();
    name.extend(Fonts::name(font));
    name
}

pub(crate) fn text_ops(line: &Line, size: f32, prefix: &str, ops: &mut Vec<Operation>) {
    for (font, glyphs) in &line.runs {
        let Some(i) = font else { continue };
        ops.push(Operation::new(
            "Tf",
            vec![Object::Name(resource_name(prefix, *i)), size.into()],
        ));
        let mut array = Vec::new();
        let mut bytes = Vec::new();
        for &(gid, advance, nominal) in glyphs {
            bytes.extend(gid.to_be_bytes());
            let adjust = nominal - advance;
            if adjust.abs() > 0.01 {
                array.push(Object::String(
                    std::mem::take(&mut bytes),
                    StringFormat::Hexadecimal,
                ));
                array.push(Object::Real(f64::from(adjust)));
            }
        }
        if !bytes.is_empty() {
            array.push(Object::String(bytes, StringFormat::Hexadecimal));
        }
        ops.push(Operation::new("TJ", vec![Object::Array(array)]));
    }
}

/// A page box, following inherited values up the page tree.
fn page_box(doc: &Document, page: ObjectId) -> [f32; 4] {
    let read = |dict: &Dictionary, key: &[u8]| -> Option<[f32; 4]> {
        let (_, value) = doc.dereference(dict.get(key).ok()?).ok()?;
        let values = value.as_array().ok()?;
        if values.len() != 4 {
            return None;
        }
        let mut rect = [0f32; 4];
        for (slot, value) in rect.iter_mut().zip(values) {
            *slot = doc.dereference(value).ok()?.1.as_float().ok()?;
        }
        rect.iter().all(|v| v.is_finite()).then_some(rect)
    };
    let mut current = Some(page);
    let mut depth = 0;
    let (mut crop, mut media) = (None, None);
    while let Some(id) = current
        && depth < 64
    {
        let Ok(dict) = doc.get_dictionary(id) else {
            break;
        };
        crop = crop.or_else(|| read(dict, b"CropBox"));
        media = media.or_else(|| read(dict, b"MediaBox"));
        current = dict.get(b"Parent").and_then(Object::as_reference).ok();
        depth += 1;
    }
    let [x0, y0, x1, y1] = crop.or(media).unwrap_or([0., 0., 612., 792.]);
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
}

fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = Some(page);
    let mut depth = 0;
    while let Some(id) = current
        && depth < 64
    {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(value.clone());
        }
        current = dict.get(b"Parent").and_then(Object::as_reference).ok();
        depth += 1;
    }
    None
}

fn rotation(doc: &Document, page: ObjectId) -> i64 {
    inherited(doc, page, b"Rotate")
        .and_then(|o| doc.dereference(&o).ok().and_then(|(_, o)| o.as_i64().ok()))
        .map(|r| r.rem_euclid(360) / 90 * 90)
        .unwrap_or(0)
}

/// Where text of `width` × `size` goes on a visible page of `w` × `h`.
fn place(
    position: PdfStampPosition,
    w: f32,
    h: f32,
    width: f32,
    size: f32,
    margin: f32,
) -> (f32, f32) {
    use PdfStampPosition::*;
    let x = match position {
        TopLeft | MiddleLeft | BottomLeft => margin,
        TopCenter | Center | BottomCenter => (w - width) / 2.0,
        TopRight | MiddleRight | BottomRight => w - margin - width,
    };
    let y = match position {
        TopLeft | TopCenter | TopRight => h - margin - size * 0.75,
        MiddleLeft | Center | MiddleRight => (h - size * 0.7) / 2.0,
        BottomLeft | BottomCenter | BottomRight => margin,
    };
    (x, y)
}

/// Text matrices for a watermark of `width` points on a visible page of
/// `w` × `h`: one for a single text, or one per repeat.
fn watermark_places(o: &PdfTextWatermark, w: f32, h: f32, width: f32) -> Vec<[f32; 6]> {
    let centred = o.tile || o.position == PdfStampPosition::Center;
    let angle = match o.angle {
        Some(degrees) => degrees.to_radians(),
        None if o.diagonal && centred => h.atan2(w),
        None => 0.0,
    };
    if angle == 0.0 && !o.tile {
        let (x, y) = place(o.position, w, h, width, o.size, o.margin);
        return vec![[1., 0., 0., 1., x, y]];
    }
    let (sin, cos) = angle.sin_cos();
    // Where the text starts so that its middle lands on (x, y).
    let at = |x: f32, y: f32| {
        [
            cos,
            sin,
            -sin,
            cos,
            x - (cos * width / 2.0 - sin * o.size * 0.35),
            y - (sin * width / 2.0 + cos * o.size * 0.35),
        ]
    };
    let cap = o.size * 0.7;
    // The upright box around the turned text.
    let box_w = cos.abs() * width + sin.abs() * cap;
    let box_h = sin.abs() * width + cos.abs() * cap;
    if !o.tile {
        let (x, y) = place(o.position, w, h, box_w, 0.0, o.margin);
        use PdfStampPosition::*;
        let y = match o.position {
            TopLeft | TopCenter | TopRight => y - box_h / 2.0,
            MiddleLeft | Center | MiddleRight => h / 2.0,
            BottomLeft | BottomCenter | BottomRight => y + box_h / 2.0,
        };
        return vec![at(x + box_w / 2.0, y)];
    }
    let reach = w.hypot(h) / 2.0;
    let (mut across, mut up) = (width + o.gap, cap + o.gap);
    let count = (2.0 * reach / across + 2.0) * (2.0 * reach / up + 2.0);
    if count > MAX_TILES {
        let grow = (count / MAX_TILES).sqrt();
        across *= grow;
        up *= grow;
    }
    let (columns, rows) = (
        (reach / across).ceil() as i32 + 1,
        (reach / up).ceil() as i32,
    );
    let mut places = Vec::new();
    for row in -rows..=rows {
        // Every other row is shifted, like bricks.
        let shift = if row % 2 == 0 { 0.0 } else { across / 2.0 };
        for column in -columns..=columns {
            let (dx, dy) = (column as f32 * across + shift, row as f32 * up);
            let x = w / 2.0 + cos * dx - sin * dy;
            let y = h / 2.0 + sin * dx + cos * dy;
            if x > -box_w / 2.0 && x < w + box_w / 2.0 && y > -box_h / 2.0 && y < h + box_h / 2.0 {
                places.push(at(x, y));
            }
        }
    }
    places
}

fn in_ranges(ranges: &[[u32; 2]], page: u32) -> bool {
    ranges.is_empty() || ranges.iter().any(|[a, b]| (*a..=*b).contains(&page))
}

/// The page's content streams in order, whether `Contents` names one stream,
/// lists several, or points at a list stored on its own.
fn content_list(doc: &Document, page: ObjectId) -> Vec<Object> {
    let Some(contents) = doc
        .get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"Contents").ok())
    else {
        return Vec::new();
    };
    match doc.dereference(contents) {
        Ok((_, Object::Array(items))) => items.clone(),
        _ => vec![contents.clone()],
    }
}

/// Draws the stamp on every page. Returns how many characters no installed
/// font could draw.
pub(crate) fn apply(doc: &mut Document, stamp: &PdfStamp) -> Result<usize, Error> {
    validate(stamp)?;
    let prefix = format!("Fw{}", doc.max_id + 1);
    let state_name = format!("{prefix}GS").into_bytes();
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let numbered = pages.len() as u32
        - u32::from(stamp.page_numbers.as_ref().is_some_and(|n| n.skip_first) && !pages.is_empty());
    let mut fonts = Fonts::default();
    let mut replaced = 0;
    let watermark = stamp
        .watermark
        .as_ref()
        .map(|w| (w, shape(&mut fonts, w.text.trim(), &mut replaced)));
    let mut streams = Vec::with_capacity(pages.len());
    for (index, &page) in pages.iter().enumerate() {
        let [x0, y0, x1, y1] = page_box(doc, page);
        let rotate = rotation(doc, page);
        let (pw, ph) = (x1 - x0, y1 - y0);
        let (w, h) = if rotate % 180 == 0 {
            (pw, ph)
        } else {
            (ph, pw)
        };
        // Maps upright page coordinates onto the stored page.
        let matrix: [f32; 6] = match rotate {
            90 => [0., 1., -1., 0., x1, y0],
            180 => [-1., 0., 0., -1., x1, y1],
            270 => [0., -1., 1., 0., x0, y1],
            _ => [1., 0., 0., 1., x0, y0],
        };
        let mut ops = vec![
            Operation::new("q", vec![]),
            Operation::new("cm", matrix.iter().map(|v| (*v).into()).collect()),
        ];
        let mut under = ops.clone();
        let empty = under.len();
        let number = (index as u32) + 1;
        if let Some((w_opts, line)) = &watermark
            && in_ranges(&w_opts.pages, number)
            && !line.runs.is_empty()
        {
            let width = line.width * w_opts.size / 1000.0;
            let [r, g, b] = w_opts.color.map(|c| f32::from(c) / 255.0);
            let ops = if w_opts.behind { &mut under } else { &mut ops };
            ops.push(Operation::new("q", vec![]));
            ops.push(Operation::new("gs", vec![Object::Name(state_name.clone())]));
            ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
            ops.push(Operation::new("BT", vec![]));
            for matrix in watermark_places(w_opts, w, h, width) {
                ops.push(Operation::new("Tm", matrix.map(Object::from).to_vec()));
                text_ops(line, w_opts.size, &prefix, ops);
            }
            ops.push(Operation::new("ET", vec![]));
            ops.push(Operation::new("Q", vec![]));
        }
        if let Some(n) = &stamp.page_numbers
            && !(n.skip_first && index == 0)
        {
            let value = n.start + index as u32 - u32::from(n.skip_first);
            let total = n.start + numbered.saturating_sub(1);
            let text = n
                .format
                .replace(
                    "{n}",
                    &format!("{value:0digits$}", digits = n.digits as usize),
                )
                .replace("{total}", &total.to_string());
            let line = shape(&mut fonts, &text, &mut replaced);
            let width = line.width * n.size / 1000.0;
            let (x, y) = place(n.position, w, h, width, n.size, n.margin);
            let [r, g, b] = n.color.map(|c| f32::from(c) / 255.0);
            ops.push(Operation::new("rg", vec![r.into(), g.into(), b.into()]));
            ops.push(Operation::new("BT", vec![]));
            ops.push(Operation::new(
                "Tm",
                vec![1.into(), 0.into(), 0.into(), 1.into(), x.into(), y.into()],
            ));
            text_ops(&line, n.size, &prefix, &mut ops);
            ops.push(Operation::new("ET", vec![]));
        }
        if let Some(text) = &stamp.header_footer {
            crate::pdf_header::draw(
                text,
                &mut fonts,
                (index as u32 + 1, pages.len() as u32),
                (w, h),
                &prefix,
                &mut replaced,
                &mut ops,
            );
        }
        let finish = |mut ops: Vec<Operation>| {
            ops.push(Operation::new("Q", vec![]));
            Content { operations: ops }
                .encode()
                .map_err(|e| Error::Pdf(e.to_string()))
        };
        let below = (under.len() > empty).then(|| finish(under)).transpose()?;
        streams.push((below, finish(ops)?));
    }
    let embedded = fonts.write(doc);
    let opacity = stamp.watermark.as_ref().map_or(1.0, |w| w.opacity);
    let state = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => opacity,
        "CA" => opacity,
    });
    let save = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    for (&page, (below, bytes)) in pages.iter().zip(streams) {
        let stamp = doc.add_object(Stream::new(Dictionary::new(), bytes));
        // The page's own resources, made direct so other pages keep theirs.
        let mut resources = inherited(doc, page, b"Resources")
            .and_then(|o| doc.dereference(&o).ok().map(|(_, o)| o.clone()))
            .and_then(|o| o.as_dict().ok().cloned())
            .unwrap_or_default();
        let mut font_dict = resources
            .get(b"Font")
            .ok()
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_dict().ok().cloned())
            .unwrap_or_default();
        for (name, id) in &embedded {
            let index: usize = String::from_utf8_lossy(&name[1..]).parse().unwrap_or(0);
            font_dict.set(resource_name(&prefix, index), *id);
        }
        resources.set("Font", font_dict);
        let mut states = resources
            .get(b"ExtGState")
            .ok()
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_dict().ok().cloned())
            .unwrap_or_default();
        states.set(state_name.clone(), state);
        resources.set("ExtGState", states);
        let contents = content_list(doc, page);
        let mut all = Vec::with_capacity(contents.len() + 4);
        if let Some(mut below) = below {
            below.push(b'\n');
            all.push(Object::Reference(
                doc.add_object(Stream::new(Dictionary::new(), below)),
            ));
        }
        all.push(Object::Reference(save));
        all.extend(contents);
        // Restore the page's state before drawing the stamp.
        all.push(Object::Reference(
            doc.add_object(Stream::new(Dictionary::new(), b"\nQ\n".to_vec())),
        ));
        all.push(Object::Reference(stamp));
        let dict = doc
            .get_object_mut(page)
            .and_then(Object::as_dict_mut)
            .map_err(|_| Error::InvalidOutput)?;
        dict.set("Resources", resources);
        dict.set("Contents", all);
    }
    Ok(replaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(pages: usize, rotate: i64) -> Document {
        let mut doc = Document::with_version("1.7");
        let root = doc.new_object_id();
        let mut kids = Vec::new();
        for i in 0..pages {
            let content = doc.add_object(Stream::new(
                Dictionary::new(),
                format!("BT /F1 12 Tf 72 700 Td (Body {i}) Tj ET").into_bytes(),
            ));
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => root,
                "Contents" => content,
                "Rotate" => rotate,
            });
            kids.push(Object::Reference(page));
        }
        let font = doc.add_object(
            dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
        );
        doc.objects.insert(
            root,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => pages as i64,
                "Kids" => kids,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}},
            }),
        );
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => root});
        doc.trailer.set("Root", catalog);
        doc
    }

    fn reload(mut doc: Document) -> Document {
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        Document::load_mem(&bytes).unwrap()
    }

    #[test]
    fn page_numbers_follow_format_start_and_cover() {
        if !crate::files::pdf_fonts::any_installed() {
            return;
        }
        let mut doc = pdf(3, 0);
        let stamp = PdfStamp {
            page_numbers: Some(PdfPageNumbers {
                position: PdfStampPosition::BottomRight,
                format: "Page {n} of {total}".into(),
                size: 10.0,
                start: 1,
                skip_first: true,
                margin: 30.0,
                color: [0, 0, 0],
                digits: 0,
            }),
            watermark: None,
            header_footer: None,
        };
        assert_eq!(apply(&mut doc, &stamp).unwrap(), 0);
        let doc = reload(doc);
        let pages: Vec<u32> = doc.get_pages().into_keys().collect();
        let text = |p: u32| doc.extract_text(&[p]).unwrap();
        assert!(text(pages[0]).contains("Body 0"));
        assert!(!text(pages[0]).contains("Page"));
        assert!(text(pages[1]).contains("Page 1 of 2"), "{}", text(pages[1]));
        assert!(text(pages[2]).contains("Page 2 of 2"));
        // The original text and font still work.
        assert!(text(pages[2]).contains("Body 2"));
        let mut doc = pdf(2, 0);
        let mut numbers = stamp.page_numbers.unwrap();
        (numbers.format, numbers.digits) = ("ABC{n}".into(), 6);
        (numbers.start, numbers.skip_first) = (99, false);
        let stamp = PdfStamp {
            page_numbers: Some(numbers),
            ..PdfStamp::default()
        };
        apply(&mut doc, &stamp).unwrap();
        let doc = reload(doc);
        assert!(doc.extract_text(&[1]).unwrap().contains("ABC000099"));
        assert!(doc.extract_text(&[2]).unwrap().contains("ABC000100"));
    }

    #[test]
    fn watermarks_turn_repeat_and_go_under_the_page() {
        let mut mark = PdfTextWatermark {
            text: "COPY".into(),
            size: 40.0,
            opacity: 0.3,
            diagonal: false,
            position: PdfStampPosition::TopLeft,
            margin: 28.0,
            color: [0, 0, 0],
            pages: Vec::new(),
            angle: None,
            tile: false,
            gap: 80.0,
            behind: false,
        };
        let (w, h, width) = (600.0, 800.0, 100.0);
        assert_eq!(
            watermark_places(&mark, w, h, width),
            [[1., 0., 0., 1., 28., 742.]]
        );
        // Turned a quarter, the text runs up from its start, inside the margin.
        mark.angle = Some(90.0);
        let [_, sin, _, _, x, y] = watermark_places(&mark, w, h, width)[0];
        assert!((sin - 1.0).abs() < 0.001);
        assert!((x - 56.0).abs() < 0.1 && (y - 672.0).abs() < 0.1, "{x} {y}");
        mark.tile = true;
        mark.angle = Some(30.0);
        let many = watermark_places(&mark, w, h, width).len();
        mark.gap = 200.0;
        let fewer = watermark_places(&mark, w, h, width).len();
        assert!(many > fewer && fewer > 6, "{many} {fewer}");
        mark.size = 8.0;
        mark.gap = 10.0;
        assert!(watermark_places(&mark, 14_400.0, 14_400.0, 10.0).len() < 4000);
        if !crate::files::pdf_fonts::any_installed() {
            return;
        }
        mark.size = 40.0;
        mark.gap = 80.0;
        mark.behind = true;
        let mut doc = pdf(1, 0);
        let stamp = PdfStamp {
            watermark: Some(mark),
            ..PdfStamp::default()
        };
        apply(&mut doc, &stamp).unwrap();
        let doc = reload(doc);
        let text = doc.extract_text(&[1]).unwrap();
        assert!(text.matches("COPY").count() > 5, "{text}");
        assert!(text.rfind("COPY") < text.find("Body 0"), "{text}");
    }

    #[test]
    fn watermarks_draw_on_chosen_pages_even_when_rotated() {
        if !crate::files::pdf_fonts::any_installed() {
            return;
        }
        let mut doc = pdf(3, 90);
        let stamp = PdfStamp {
            page_numbers: None,
            watermark: Some(PdfTextWatermark {
                text: "CONFIDENTIAL".into(),
                size: 60.0,
                opacity: 0.3,
                diagonal: true,
                position: PdfStampPosition::Center,
                margin: 28.0,
                color: [200, 0, 0],
                pages: vec![[2, 3]],
                angle: None,
                tile: false,
                gap: 80.0,
                behind: false,
            }),
            header_footer: None,
        };
        apply(&mut doc, &stamp).unwrap();
        let doc = reload(doc);
        let pages: Vec<u32> = doc.get_pages().into_keys().collect();
        assert!(
            !doc.extract_text(&[pages[0]])
                .unwrap()
                .contains("CONFIDENTIAL")
        );
        assert!(
            doc.extract_text(&[pages[1]])
                .unwrap()
                .contains("CONFIDENTIAL")
        );
        let page = doc.get_pages()[&pages[1]];
        let content = doc.get_page_content(page);
        let ops = Content::decode(&content).unwrap().operations;
        // The upright transform for a page shown turned 90°.
        let cm = ops.iter().find(|o| o.operator == "cm").unwrap();
        assert_eq!(cm.operands[1].as_float().unwrap(), 1.0);
        assert!(ops.iter().any(|o| o.operator == "gs"));
    }

    #[test]
    fn bad_stamps_are_refused() {
        let bad = |stamp: PdfStamp| validate(&stamp).is_err();
        assert!(bad(PdfStamp::default()));
        let mut numbers = PdfPageNumbers {
            position: PdfStampPosition::BottomCenter,
            format: "Page".into(),
            size: 11.0,
            start: 1,
            skip_first: false,
            margin: 28.0,
            color: [0, 0, 0],
            digits: 0,
        };
        assert!(bad(PdfStamp {
            page_numbers: Some(numbers.clone()),
            watermark: None,
            header_footer: None
        }));
        numbers.format = "{n}".into();
        numbers.size = 200.0;
        assert!(bad(PdfStamp {
            page_numbers: Some(numbers),
            watermark: None,
            header_footer: None
        }));
    }
    #[test]
    fn content_listed_indirectly_is_all_kept() {
        let mut doc = lopdf::Document::with_version("1.7");
        let a = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), b"a".to_vec()));
        let b = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), b"b".to_vec()));
        let list = doc.add_object(lopdf::Object::Array(vec![a.into(), b.into()]));
        let page = doc.add_object(lopdf::dictionary! { "Contents" => list });
        assert_eq!(super::content_list(&doc, page), vec![a.into(), b.into()]);
    }
}
