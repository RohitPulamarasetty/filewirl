//! Pictures and typed text drawn onto pages, and standard annotations with
//! their own appearance streams so every viewer shows the same thing.
use super::page::{self, Frame, named, op, reals};
use super::{PdfRect, options_error};
use crate::PdfStampPosition;
use crate::files::pdf_fonts::{Fonts, Style};
use crate::{Cancellation, Error};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::DynamicImage;
use lopdf::content::Operation;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs::Metadata, io::Read, path::PathBuf};

const MAX_ITEMS: usize = 500;
const MAX_IMAGE_BYTES: u64 = crate::MAX_INPUT_BYTES;
/// Longer pictures are made to fit this.
const MAX_IMAGE_EDGE: u32 = 8192;
const MAX_IMAGE_PIXELS_TOTAL: u64 = 400_000_000;
const MAX_TEXT: usize = 2000;
const MAX_LINES: usize = 60;
const MAX_INK_POINTS: usize = 20_000;
const NOTE_SIZE: f32 = 20.0;
/// Baseline to baseline, in ems.
const LEADING: f32 = 1.25;

/// Turns upright content clockwise by `angle` about a rectangle's centre.
fn turned([x, y, w, h]: [f32; 4], angle: f32) -> Option<[f32; 6]> {
    if angle.abs() < 0.01 {
        return None;
    }
    let (sin, cos) = (-angle).to_radians().sin_cos();
    let (cx, cy) = (x + w / 2., y + h / 2.);
    Some([
        cos,
        sin,
        -sin,
        cos,
        cx - cx * cos + cy * sin,
        cy - cx * sin - cy * cos,
    ])
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfImageSource {
    /// A picture file.
    Path(PathBuf),
    /// Base64 of a picture file, for pictures drawn in the app.
    Data(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfTextAlign {
    #[default]
    Left,
    Center,
    Right,
}

fn solid() -> f32 {
    1.0
}
fn yellow() -> [u8; 3] {
    [255, 226, 0]
}
fn red() -> [u8; 3] {
    [208, 32, 32]
}
fn border() -> f32 {
    1.5
}

/// One thing added to a page. `page` is 1-based.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfItem {
    Image {
        page: u32,
        rect: PdfRect,
        source: PdfImageSource,
        #[serde(default = "solid")]
        opacity: f32,
        /// Fill the rectangle exactly instead of keeping proportions.
        #[serde(default)]
        stretch: bool,
        /// Makes white and near-white paper transparent.
        #[serde(default)]
        remove_white: bool,
        /// Recolours everything visible to this ink colour.
        #[serde(default)]
        ink: Option<[u8; 3]>,
        /// Degrees clockwise about the rectangle's centre.
        #[serde(default)]
        angle: f32,
    },
    Text {
        page: u32,
        rect: PdfRect,
        text: String,
        /// Points; fitted to the rectangle when omitted.
        #[serde(default)]
        size: Option<f32>,
        #[serde(default)]
        color: [u8; 3],
        #[serde(default = "solid")]
        opacity: f32,
        #[serde(default)]
        align: PdfTextAlign,
        #[serde(default)]
        italic: bool,
        #[serde(default)]
        bold: bool,
        /// Degrees clockwise about the rectangle's centre.
        #[serde(default)]
        angle: f32,
    },
    Highlight {
        page: u32,
        /// One rectangle per line.
        rects: Vec<PdfRect>,
        #[serde(default = "yellow")]
        color: [u8; 3],
        #[serde(default)]
        contents: String,
    },
    Underline {
        page: u32,
        rects: Vec<PdfRect>,
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default)]
        contents: String,
    },
    Strikeout {
        page: u32,
        rects: Vec<PdfRect>,
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default)]
        contents: String,
    },
    Rectangle {
        page: u32,
        rect: PdfRect,
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default = "border")]
        width: f32,
        #[serde(default)]
        contents: String,
    },
    Ellipse {
        page: u32,
        rect: PdfRect,
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default = "border")]
        width: f32,
        #[serde(default)]
        contents: String,
    },
    /// A straight line between two displayed points, with an optional arrow
    /// head at `to`.
    Line {
        page: u32,
        from: [f32; 2],
        to: [f32; 2],
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default = "border")]
        width: f32,
        #[serde(default)]
        arrow: bool,
        #[serde(default)]
        contents: String,
    },
    /// Freehand strokes through displayed points.
    Ink {
        page: u32,
        strokes: Vec<Vec<[f32; 2]>>,
        #[serde(default = "red")]
        color: [u8; 3],
        #[serde(default = "border")]
        width: f32,
        #[serde(default)]
        contents: String,
    },
    /// A sticky note whose icon's top left corner is at (`x`, `y`).
    Note {
        page: u32,
        x: f32,
        y: f32,
        contents: String,
        #[serde(default = "yellow")]
        color: [u8; 3],
    },
}

impl PdfItem {
    fn page(&self) -> u32 {
        match self {
            Self::Image { page, .. }
            | Self::Text { page, .. }
            | Self::Highlight { page, .. }
            | Self::Underline { page, .. }
            | Self::Strikeout { page, .. }
            | Self::Rectangle { page, .. }
            | Self::Ellipse { page, .. }
            | Self::Line { page, .. }
            | Self::Ink { page, .. }
            | Self::Note { page, .. } => *page,
        }
    }

    fn validate(&self) -> Result<(), Error> {
        let text_ok = |t: &str| t.chars().count() <= MAX_TEXT;
        let opacity_ok = |o: f32| (0.05..=1.0).contains(&o);
        let angle_ok = |a: f32| a.is_finite() && a.abs() <= 360.0;
        let point_ok = |p: &[f32; 2]| p.iter().all(|v| (0.0..=1.0).contains(v));
        let bad = || options_error("An item's text, size or opacity is out of range.");
        match self {
            Self::Image {
                rect,
                opacity,
                angle,
                ..
            } => {
                rect.validate()?;
                if !opacity_ok(*opacity) || !angle_ok(*angle) {
                    return Err(bad());
                }
            }
            Self::Text {
                rect,
                text,
                size,
                opacity,
                angle,
                ..
            } => {
                rect.validate()?;
                if text.trim().is_empty()
                    || !text_ok(text)
                    || text.chars().any(|c| c.is_control() && c != '\n')
                    || text.lines().count() > MAX_LINES
                    || !angle_ok(*angle)
                    || !opacity_ok(*opacity)
                    || size.is_some_and(|s| !(4.0..=300.0).contains(&s))
                {
                    return Err(bad());
                }
            }
            Self::Highlight {
                rects, contents, ..
            }
            | Self::Underline {
                rects, contents, ..
            }
            | Self::Strikeout {
                rects, contents, ..
            } => {
                if rects.is_empty() || rects.len() > MAX_ITEMS || !text_ok(contents) {
                    return Err(bad());
                }
                rects.iter().try_for_each(PdfRect::validate)?;
            }
            Self::Line {
                from,
                to,
                width,
                contents,
                ..
            } => {
                if !point_ok(from)
                    || !point_ok(to)
                    || from == to
                    || !(0.25..=20.0).contains(width)
                    || !text_ok(contents)
                {
                    return Err(bad());
                }
            }
            Self::Ink {
                strokes,
                width,
                contents,
                ..
            } => {
                let points: usize = strokes.iter().map(Vec::len).sum();
                if strokes.is_empty()
                    || strokes.iter().any(Vec::is_empty)
                    || points > MAX_INK_POINTS
                    || !strokes.iter().flatten().all(point_ok)
                    || !(0.25..=20.0).contains(width)
                    || !text_ok(contents)
                {
                    return Err(bad());
                }
            }
            Self::Rectangle {
                rect,
                width,
                contents,
                ..
            }
            | Self::Ellipse {
                rect,
                width,
                contents,
                ..
            } => {
                rect.validate()?;
                if !(0.25..=20.0).contains(width) || !text_ok(contents) {
                    return Err(bad());
                }
            }
            Self::Note { x, y, contents, .. } => {
                if !(0.0..=1.0).contains(x) || !(0.0..=1.0).contains(y) || !text_ok(contents) {
                    return Err(bad());
                }
            }
        }
        Ok(())
    }
}

/// Changes made to a picture before it is embedded.
#[derive(Clone, Copy, PartialEq, Default)]
struct Cleanup {
    remove_white: bool,
    ink: Option<[u8; 3]>,
}

impl Cleanup {
    fn apply(self, image: DynamicImage) -> DynamicImage {
        let mut pixels = image.to_rgba8();
        for p in pixels.pixels_mut() {
            if self.remove_white {
                // Fully clear from 235 up, fading in below it so strokes
                // keep smooth edges.
                let darkest = p[0].min(p[1]).min(p[2]);
                if darkest >= 200 {
                    let keep = u32::from(235u8.saturating_sub(darkest)) * 255 / 35;
                    p[3] = (u32::from(p[3]) * keep / 255) as u8;
                }
            }
            if let Some(ink) = self.ink {
                p.0[..3].copy_from_slice(&ink);
            }
        }
        DynamicImage::ImageRgba8(pixels)
    }
}

struct Picture {
    id: ObjectId,
    width: u32,
    height: u32,
}

/// Decodes a picture and embeds it without its metadata; transparency becomes
/// a soft mask.
fn embed_picture(
    doc: &mut Document,
    source: &PdfImageSource,
    cleanup: Cleanup,
    budget: &mut u64,
    read: &mut Vec<(PathBuf, Metadata)>,
    cancel: &Cancellation,
) -> Result<Picture, Error> {
    let decoded = match source {
        PdfImageSource::Path(path) => {
            let path = path.canonicalize()?;
            let mut bytes = Vec::new();
            let file = crate::open_regular(&path)?;
            let before = file.metadata()?;
            file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_IMAGE_BYTES {
                return Err(Error::OverLimit(format!(
                    "This picture is over {} MB. Choose a smaller one.",
                    MAX_IMAGE_BYTES / 1_000_000
                )));
            }
            read.push((path, before));
            crate::codec::srgb_from_bytes(&bytes, cancel)
        }
        PdfImageSource::Data(data) => {
            let bytes = STANDARD
                .decode(data)
                .map_err(|_| Error::InvalidInput("This picture can't be read.".into()))?;
            crate::codec::srgb_from_bytes(&bytes, cancel)
        }
    };
    let (mut image, format) = decoded?;
    // Finer than any printer needs on one page, so the PDF stays small.
    let longest = image.width().max(image.height());
    if longest > MAX_IMAGE_EDGE {
        let fit = |side: u32| {
            (u64::from(side) * u64::from(MAX_IMAGE_EDGE) / u64::from(longest)).max(1) as u32
        };
        let (width, height) = (fit(image.width()), fit(image.height()));
        image = crate::codec::resize(&image, width, height, None, cancel)?;
    }
    let mut lossy = format == crate::Format::Jpeg;
    if cleanup != Cleanup::default() {
        image = cleanup.apply(image);
        lossy = false;
    }
    let (width, height) = (image.width(), image.height());
    let pixels = u64::from(width) * u64::from(height);
    *budget = budget.checked_sub(pixels).ok_or_else(|| {
        Error::OverLimit(
            "These pictures are too large to add together. Add fewer at a time.".into(),
        )
    })?;
    let mut dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => i64::from(width),
        "Height" => i64::from(height),
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
    };
    let data = if lossy {
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
            .encode_image(&image.to_rgb8())?;
        dict.set("Filter", "DCTDecode");
        jpeg
    } else {
        if image.color().has_alpha() {
            let alpha: Vec<u8> = image.to_rgba8().pixels().map(|p| p[3]).collect();
            if alpha.iter().any(|&a| a != 255) {
                let mut mask = Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Image",
                        "Width" => i64::from(width),
                        "Height" => i64::from(height),
                        "ColorSpace" => "DeviceGray",
                        "BitsPerComponent" => 8,
                    },
                    alpha,
                );
                let _ = mask.compress();
                dict.set("SMask", doc.add_object(mask));
            }
        }
        image.to_rgb8().into_raw()
    };
    let mut stream = Stream::new(dict, data);
    if !lossy {
        let _ = stream.compress();
    }
    Ok(Picture {
        id: doc.add_object(stream),
        width,
        height,
    })
}

pub(super) fn opacity_state(doc: &mut Document, opacity: f32) -> ObjectId {
    doc.add_object(dictionary! { "Type" => "ExtGState", "ca" => opacity, "CA" => opacity })
}

pub(super) fn rgb(color: [u8; 3]) -> [f32; 3] {
    color.map(|c| f32::from(c) / 255.0)
}

#[derive(Default)]
struct PageWork {
    ops: Vec<Operation>,
    resources: Vec<(&'static str, Vec<u8>, ObjectId)>,
    annotations: Vec<Object>,
}

/// Adds the items. Returns the picture files read, so they can be rechecked.
pub(super) fn apply(
    doc: &mut Document,
    items: &[PdfItem],
    cancel: &Cancellation,
) -> Result<Vec<(PathBuf, Metadata)>, Error> {
    if items.is_empty() || items.len() > MAX_ITEMS {
        return Err(options_error("Add 1 to 500 items at a time."));
    }
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for item in items {
        item.validate()?;
        if item.page() == 0 || item.page() as usize > pages.len() {
            return Err(options_error("A page number is outside this PDF."));
        }
    }
    let prefix = format!("FwE{}", doc.max_id + 1);
    let mut read = Vec::new();
    let mut budget = MAX_IMAGE_PIXELS_TOTAL;
    let mut fonts = Fonts::default();
    let mut replaced = 0;
    let mut work: BTreeMap<u32, PageWork> = BTreeMap::new();
    let mut pictures: Vec<(&PdfImageSource, Cleanup, Picture)> = Vec::new();
    // Text is shaped before fonts are written, then drawn with their names.
    let mut lines = Vec::new();
    for item in items {
        if let PdfItem::Text {
            text, bold, italic, ..
        } = item
        {
            let style = Style {
                bold: *bold,
                italic: *italic,
                mono: false,
            };
            lines.push(
                text.trim()
                    .lines()
                    .map(|line| {
                        crate::pdf_stamp::shape_styled(
                            &mut fonts,
                            line.trim_end(),
                            style,
                            &mut replaced,
                        )
                    })
                    .collect::<Vec<_>>(),
            );
        }
    }
    if replaced > 0 {
        return Err(options_error(
            "No font on this computer can draw some of these characters. Change the text.",
        ));
    }
    let embedded = fonts.write(doc);
    let mut lines = lines.into_iter();
    for (index, item) in items.iter().enumerate() {
        cancel.check()?;
        let number = item.page();
        let id = pages[number as usize - 1];
        let frame = Frame::of(doc, id);
        let entry = work.entry(number).or_default();
        let name = format!("{prefix}i{index}").into_bytes();
        match item {
            PdfItem::Image {
                rect,
                source,
                opacity,
                stretch,
                remove_white,
                ink,
                angle,
                ..
            } => {
                let cleanup = Cleanup {
                    remove_white: *remove_white,
                    ink: *ink,
                };
                let found = pictures
                    .iter()
                    .position(|(s, c, _)| *s == source && *c == cleanup);
                let at = match found {
                    Some(at) => at,
                    None => {
                        let picture =
                            embed_picture(doc, source, cleanup, &mut budget, &mut read, cancel)?;
                        pictures.push((source, cleanup, picture));
                        pictures.len() - 1
                    }
                };
                let picture = &pictures[at].2;
                let [x, y, w, h] = frame.upright(rect);
                let (mut dw, mut dh) = (w, h);
                if !stretch {
                    let scale = (w / picture.width as f32).min(h / picture.height as f32);
                    (dw, dh) = (picture.width as f32 * scale, picture.height as f32 * scale);
                }
                let state = opacity_state(doc, *opacity);
                entry
                    .ops
                    .extend([op("q", &[]), named("gs", &name), op("cm", &frame.matrix())]);
                entry
                    .ops
                    .extend(turned([x, y, w, h], *angle).map(|m| op("cm", &m)));
                entry.ops.extend([
                    op(
                        "cm",
                        &[dw, 0., 0., dh, x + (w - dw) / 2., y + (h - dh) / 2.],
                    ),
                    named("Do", &name),
                    op("Q", &[]),
                ]);
                entry.resources.push(("ExtGState", name.clone(), state));
                entry.resources.push(("XObject", name, picture.id));
            }
            PdfItem::Text {
                rect,
                size,
                color,
                opacity,
                align,
                angle,
                ..
            } => {
                let block = lines.next().ok_or(Error::InvalidOutput)?;
                let [x, y, w, h] = frame.upright(rect);
                let rows = block.len() as f32;
                let em = block.iter().map(|l| l.width).fold(0.0, f32::max) / 1000.0;
                let size = size.unwrap_or_else(|| {
                    let fit = if em > 0.0 { w / em } else { h };
                    let tall = if rows > 1.0 {
                        h / (rows * LEADING)
                    } else {
                        h * 0.75
                    };
                    tall.min(fit).max(1.0)
                });
                // One line sits in the middle of its box; more start at the top.
                let first = if rows > 1.0 {
                    y + h - size
                } else {
                    y + (h - size) / 2. + size * 0.22
                };
                let state = opacity_state(doc, *opacity);
                entry
                    .ops
                    .extend([op("q", &[]), named("gs", &name), op("cm", &frame.matrix())]);
                entry
                    .ops
                    .extend(turned([x, y, w, h], *angle).map(|m| op("cm", &m)));
                entry.ops.push(op("rg", &rgb(*color)));
                for (row, line) in block.iter().enumerate() {
                    let width = line.width / 1000.0 * size;
                    let left = match align {
                        PdfTextAlign::Left => x,
                        PdfTextAlign::Center => x + (w - width) / 2.,
                        PdfTextAlign::Right => x + w - width,
                    };
                    let baseline = first - row as f32 * size * LEADING;
                    entry
                        .ops
                        .extend([op("BT", &[]), op("Tm", &[1., 0., 0., 1., left, baseline])]);
                    crate::pdf_stamp::text_ops(line, size, &prefix, &mut entry.ops);
                    entry.ops.push(op("ET", &[]));
                }
                entry.ops.push(op("Q", &[]));
                entry.resources.push(("ExtGState", name, state));
                for (font, object) in &embedded {
                    let i: usize = String::from_utf8_lossy(&font[1..]).parse().unwrap_or(0);
                    entry.resources.push((
                        "Font",
                        crate::pdf_stamp::resource_name(&prefix, i),
                        *object,
                    ));
                }
            }
            _ => entry.annotations.push(annotation(doc, id, &frame, item)?),
        }
    }
    for (number, work) in work {
        let id = pages[number as usize - 1];
        if !work.ops.is_empty() {
            page::append(doc, id, work.ops, &work.resources)?;
        }
        if !work.annotations.is_empty() {
            let mut all = page::annotations(doc, id);
            all.extend(work.annotations);
            doc.get_object_mut(id)
                .and_then(Object::as_dict_mut)
                .map_err(|_| Error::InvalidOutput)?
                .set("Annots", all);
        }
    }
    Ok(read)
}

/// Draws one picture on many pages: `scale` is its width as a share of the
/// page's, kept within the page height.
pub(super) fn watermark(
    doc: &mut Document,
    mark: &super::PdfImageWatermark,
    cancel: &Cancellation,
) -> Result<Vec<(PathBuf, Metadata)>, Error> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if !(0.05..=1.0).contains(&mark.scale) || !(0.05..=1.0).contains(&mark.opacity) {
        return Err(options_error("Watermark size and opacity are 5% to 100%."));
    }
    if mark
        .pages
        .iter()
        .any(|&[a, b]| a == 0 || a > b || b as usize > pages.len())
    {
        return Err(options_error("A page range is outside this PDF."));
    }
    let mut read = Vec::new();
    let mut budget = MAX_IMAGE_PIXELS_TOTAL;
    let name = format!("FwW{}", doc.max_id + 1).into_bytes();
    let cleanup = Cleanup {
        remove_white: mark.remove_white,
        ink: None,
    };
    let picture = embed_picture(doc, &mark.source, cleanup, &mut budget, &mut read, cancel)?;
    let state = opacity_state(doc, mark.opacity);
    for (index, &id) in pages.iter().enumerate() {
        cancel.check()?;
        let number = index as u32 + 1;
        if !mark.pages.is_empty() && !mark.pages.iter().any(|&[a, b]| (a..=b).contains(&number)) {
            continue;
        }
        let frame = Frame::of(doc, id);
        let (pw, ph) = (picture.width as f32, picture.height as f32);
        let ratio = (frame.width * mark.scale / pw).min(frame.height / ph);
        let (w, h) = (pw * ratio, ph * ratio);
        let margin = (frame.width.min(frame.height) * 0.04).min(36.0);
        use PdfStampPosition::*;
        let x = match mark.position {
            TopLeft | MiddleLeft | BottomLeft => margin,
            TopCenter | Center | BottomCenter => (frame.width - w) / 2.,
            TopRight | MiddleRight | BottomRight => frame.width - margin - w,
        };
        let y = match mark.position {
            TopLeft | TopCenter | TopRight => frame.height - margin - h,
            MiddleLeft | Center | MiddleRight => (frame.height - h) / 2.,
            BottomLeft | BottomCenter | BottomRight => margin,
        };
        let ops = vec![
            op("q", &[]),
            named("gs", &name),
            op("cm", &frame.matrix()),
            op("cm", &[w, 0., 0., h, x, y]),
            named("Do", &name),
            op("Q", &[]),
        ];
        page::append(
            doc,
            id,
            ops,
            &[
                ("ExtGState", name.clone(), state),
                ("XObject", name.clone(), picture.id),
            ],
        )?;
    }
    Ok(read)
}

fn union(boxes: &[[f32; 4]]) -> [f32; 4] {
    boxes.iter().skip(1).fold(boxes[0], |a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

fn annotation(
    doc: &mut Document,
    page_id: ObjectId,
    frame: &Frame,
    item: &PdfItem,
) -> Result<Object, Error> {
    // Appearances are drawn in upright coordinates under the page's matrix.
    let mut ops = vec![op("q", &[]), op("cm", &frame.matrix())];
    let mut resources = Dictionary::new();
    let mut extra = Dictionary::new();
    let (subtype, color, contents, bounds) = match item {
        PdfItem::Highlight {
            rects,
            color,
            contents,
            ..
        }
        | PdfItem::Underline {
            rects,
            color,
            contents,
            ..
        }
        | PdfItem::Strikeout {
            rects,
            color,
            contents,
            ..
        } => {
            let subtype = match item {
                PdfItem::Highlight { .. } => "Highlight",
                PdfItem::Underline { .. } => "Underline",
                _ => "StrikeOut",
            };
            if subtype == "Highlight" {
                let state =
                    doc.add_object(dictionary! { "Type" => "ExtGState", "BM" => "Multiply" });
                resources.set("ExtGState", dictionary! { "H" => state });
                ops.push(named("gs", b"H"));
                ops.push(op("rg", &rgb(*color)));
            } else {
                ops.push(op("RG", &rgb(*color)));
            }
            let mut quads = Vec::new();
            let mut bounds = Vec::new();
            for rect in rects {
                let [x, y, w, h] = frame.upright(rect);
                // Upper left, upper right, lower left, lower right.
                for (px, py) in [(x, y + h), (x + w, y + h), (x, y), (x + w, y)] {
                    let (a, b) = frame.point(px, py);
                    quads.extend([a, b]);
                }
                bounds.push(frame.bounding([x, y, w, h]));
                if subtype == "Highlight" {
                    ops.push(op("re", &[x, y, w, h]));
                    ops.push(op("f", &[]));
                } else {
                    let thick = (h * 0.07).clamp(0.5, 3.0);
                    let at = if subtype == "Underline" {
                        y + thick
                    } else {
                        y + h * 0.45
                    };
                    ops.push(op("w", &[thick]));
                    ops.push(op("m", &[x, at]));
                    ops.push(op("l", &[x + w, at]));
                    ops.push(op("S", &[]));
                }
            }
            extra.set("QuadPoints", reals(&quads));
            (subtype, *color, contents.as_str(), union(&bounds))
        }
        PdfItem::Rectangle {
            rect,
            color,
            width,
            contents,
            ..
        } => {
            let [x, y, w, h] = frame.upright(rect);
            let inset = (width / 2.).min(w / 2.).min(h / 2.);
            ops.push(op("RG", &rgb(*color)));
            ops.push(op("w", &[*width]));
            ops.push(op(
                "re",
                &[x + inset, y + inset, w - 2. * inset, h - 2. * inset],
            ));
            ops.push(op("S", &[]));
            extra.set("BS", dictionary! { "W" => *width, "S" => "S" });
            (
                "Square",
                *color,
                contents.as_str(),
                frame.bounding([x, y, w, h]),
            )
        }
        PdfItem::Ellipse {
            rect,
            color,
            width,
            contents,
            ..
        } => {
            let [x, y, w, h] = frame.upright(rect);
            let inset = (width / 2.).min(w / 2.).min(h / 2.);
            let (rx, ry) = (w / 2. - inset, h / 2. - inset);
            let (cx, cy) = (x + w / 2., y + h / 2.);
            // The usual four-curve circle.
            let (kx, ky) = (rx * 0.552_284_8, ry * 0.552_284_8);
            ops.push(op("RG", &rgb(*color)));
            ops.push(op("w", &[*width]));
            ops.push(op("m", &[cx + rx, cy]));
            for c in [
                [cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry],
                [cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy],
                [cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry],
                [cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy],
            ] {
                ops.push(op("c", &c));
            }
            ops.push(op("s", &[]));
            extra.set("BS", dictionary! { "W" => *width, "S" => "S" });
            (
                "Circle",
                *color,
                contents.as_str(),
                frame.bounding([x, y, w, h]),
            )
        }
        PdfItem::Line {
            from,
            to,
            color,
            width,
            arrow,
            contents,
            ..
        } => {
            let at = |p: &[f32; 2]| (p[0] * frame.width, (1. - p[1]) * frame.height);
            let ((x0, y0), (x1, y1)) = (at(from), at(to));
            let length = (x1 - x0).hypot(y1 - y0).max(0.01);
            let (ux, uy) = ((x1 - x0) / length, (y1 - y0) / length);
            let head = if *arrow {
                (width * 5.0).clamp(8.0, 40.0).min(length)
            } else {
                0.0
            };
            ops.push(op("RG", &rgb(*color)));
            ops.push(op("rg", &rgb(*color)));
            ops.push(op("w", &[*width]));
            ops.push(op("J", &[if *arrow { 0. } else { 1. }]));
            ops.push(op("m", &[x0, y0]));
            // The shaft stops inside the head so its square end never shows.
            ops.push(op("l", &[x1 - ux * head * 0.6, y1 - uy * head * 0.6]));
            ops.push(op("S", &[]));
            if *arrow {
                let (bx, by) = (x1 - ux * head, y1 - uy * head);
                let half = head * 0.42;
                ops.push(op("m", &[x1, y1]));
                ops.push(op("l", &[bx - uy * half, by + ux * half]));
                ops.push(op("l", &[bx + uy * half, by - ux * half]));
                ops.push(op("f", &[]));
            }
            let (a, b) = (frame.point(x0, y0), frame.point(x1, y1));
            extra.set("L", reals(&[a.0, a.1, b.0, b.1]));
            extra.set("BS", dictionary! { "W" => *width, "S" => "S" });
            if *arrow {
                extra.set(
                    "LE",
                    Object::Array(vec!["None".into(), "ClosedArrow".into()]),
                );
                extra.set("IC", reals(&rgb(*color)));
            }
            let pad = width.max(head * 0.5) + 1.0;
            let bounds = [
                x0.min(x1) - pad,
                y0.min(y1) - pad,
                (x1 - x0).abs() + 2. * pad,
                (y1 - y0).abs() + 2. * pad,
            ];
            ("Line", *color, contents.as_str(), frame.bounding(bounds))
        }
        PdfItem::Ink {
            strokes,
            color,
            width,
            contents,
            ..
        } => {
            ops.push(op("RG", &rgb(*color)));
            ops.push(op("w", &[*width]));
            ops.push(op("J", &[1.]));
            ops.push(op("j", &[1.]));
            let mut list = Vec::new();
            let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
            for stroke in strokes {
                let points: Vec<(f32, f32)> = stroke
                    .iter()
                    .map(|p| (p[0] * frame.width, (1. - p[1]) * frame.height))
                    .collect();
                let mut flat = Vec::new();
                for (i, &(x, y)) in points.iter().enumerate() {
                    low = [low[0].min(x), low[1].min(y)];
                    high = [high[0].max(x), high[1].max(y)];
                    let (a, b) = frame.point(x, y);
                    flat.extend([a, b]);
                    ops.push(op(if i == 0 { "m" } else { "l" }, &[x, y]));
                }
                // A tap is a dot: a round-capped line to itself.
                if let [(x, y)] = points[..] {
                    ops.push(op("l", &[x, y]));
                }
                ops.push(op("S", &[]));
                list.push(reals(&flat));
            }
            extra.set("InkList", Object::Array(list));
            extra.set("BS", dictionary! { "W" => *width, "S" => "S" });
            let pad = width / 2. + 1.;
            let bounds = [
                low[0] - pad,
                low[1] - pad,
                high[0] - low[0] + 2. * pad,
                high[1] - low[1] + 2. * pad,
            ];
            ("Ink", *color, contents.as_str(), frame.bounding(bounds))
        }
        PdfItem::Note {
            x,
            y,
            contents,
            color,
            ..
        } => {
            let side = NOTE_SIZE.min(frame.width).min(frame.height);
            let left = (x * frame.width).min(frame.width - side);
            let bottom = ((1. - y) * frame.height - side).max(0.);
            ops.push(op("rg", &rgb(*color)));
            ops.push(op("RG", &[0.25, 0.25, 0.25]));
            ops.push(op("w", &[1.]));
            ops.push(op("re", &[left + 1., bottom + 1., side - 2., side - 2.]));
            ops.push(op("B", &[]));
            for line in [0.35, 0.5, 0.65] {
                ops.push(op("m", &[left + side * 0.25, bottom + side * line]));
                ops.push(op("l", &[left + side * 0.75, bottom + side * line]));
                ops.push(op("S", &[]));
            }
            extra.set("Name", "Note");
            extra.set("Open", false);
            (
                "Text",
                *color,
                contents.as_str(),
                frame.bounding([left, bottom, side, side]),
            )
        }
        PdfItem::Image { .. } | PdfItem::Text { .. } => return Err(Error::InvalidOutput),
    };
    ops.push(op("Q", &[]));
    let appearance = page::form(doc, bounds, resources, page::encode(ops)?);
    let mut dict = dictionary! {
        "Type" => "Annot",
        "Subtype" => subtype,
        "Rect" => reals(&bounds),
        "P" => page_id,
        // Printed with the page.
        "F" => 4,
        "C" => reals(&rgb(color)),
        "AP" => dictionary! { "N" => appearance },
    };
    if !contents.is_empty() {
        dict.set("Contents", crate::image_pdf::text(contents));
    }
    for (key, value) in extra {
        dict.set(key, value);
    }
    Ok(Object::Reference(doc.add_object(dict)))
}
