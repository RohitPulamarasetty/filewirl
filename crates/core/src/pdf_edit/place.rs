//! Pictures and typed text drawn onto pages, and standard annotations with
//! their own appearance streams so every viewer shows the same thing.
use super::page::{self, Frame, named, op, reals};
use super::{PdfRect, options_error};
use crate::PdfStampPosition;
use crate::files::pdf_fonts::{Fonts, Style};
use crate::{Cancellation, Error};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use lopdf::content::Operation;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::Metadata,
    io::{Cursor, Read},
    path::PathBuf,
};

const MAX_ITEMS: usize = 500;
const MAX_IMAGE_BYTES: u64 = 30 * 1024 * 1024;
const MAX_IMAGE_EDGE: u32 = 8192;
const MAX_IMAGE_PIXELS_TOTAL: u64 = 100_000_000;
const MAX_TEXT: usize = 2000;
const NOTE_SIZE: f32 = 20.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfImageSource {
    /// A PNG or JPEG file.
    Path(PathBuf),
    /// Base64 of a PNG or JPEG, for pictures drawn in the app.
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
            | Self::Note { page, .. } => *page,
        }
    }

    fn validate(&self) -> Result<(), Error> {
        let text_ok = |t: &str| t.chars().count() <= MAX_TEXT;
        let opacity_ok = |o: f32| (0.05..=1.0).contains(&o);
        let bad = || options_error("An item's text, size or opacity is out of range.");
        match self {
            Self::Image { rect, opacity, .. } => {
                rect.validate()?;
                if !opacity_ok(*opacity) {
                    return Err(bad());
                }
            }
            Self::Text {
                rect,
                text,
                size,
                opacity,
                ..
            } => {
                rect.validate()?;
                if text.trim().is_empty()
                    || !text_ok(text)
                    || text.chars().any(char::is_control)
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
            Self::Rectangle {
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

fn picture_error() -> Error {
    Error::InvalidInput("Choose a readable PNG or JPEG picture up to 8192 pixels a side.".into())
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
) -> Result<Picture, Error> {
    let bytes = match source {
        PdfImageSource::Path(path) => {
            let path = path.canonicalize()?;
            let file = crate::open_regular(&path)?;
            let before = file.metadata()?;
            if before.len() > MAX_IMAGE_BYTES {
                return Err(picture_error());
            }
            let mut bytes = Vec::new();
            file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes)?;
            read.push((path, before));
            bytes
        }
        PdfImageSource::Data(data) => {
            if data.len() as u64 > MAX_IMAGE_BYTES * 4 / 3 + 4 {
                return Err(picture_error());
            }
            STANDARD.decode(data).map_err(|_| picture_error())?
        }
    };
    let mut reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
    let format = reader.format();
    if !matches!(format, Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err(picture_error());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_EDGE);
    limits.max_image_height = Some(MAX_IMAGE_EDGE);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| picture_error())?;
    let orientation = decoder.orientation().map_err(|_| picture_error())?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| picture_error())?;
    image.apply_orientation(orientation);
    let mut lossy = format == Some(ImageFormat::Jpeg);
    if cleanup != Cleanup::default() {
        image = cleanup.apply(image);
        lossy = false;
    }
    let (width, height) = (image.width(), image.height());
    let pixels = u64::from(width) * u64::from(height);
    *budget = budget.checked_sub(pixels).ok_or(Error::TooLarge)?;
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
            lines.push(crate::pdf_stamp::shape_styled(
                &mut fonts,
                text.trim(),
                style,
                &mut replaced,
            ));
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
                        let picture = embed_picture(doc, source, cleanup, &mut budget, &mut read)?;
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
                entry.ops.extend([
                    op("q", &[]),
                    named("gs", &name),
                    op("cm", &frame.matrix()),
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
                ..
            } => {
                let line = lines.next().ok_or(Error::InvalidOutput)?;
                let [x, y, w, h] = frame.upright(rect);
                let em = line.width / 1000.0;
                let size = size.unwrap_or_else(|| {
                    let fit = if em > 0.0 { w / em } else { h };
                    (h * 0.75).min(fit).max(1.0)
                });
                let width = em * size;
                let left = match align {
                    PdfTextAlign::Left => x,
                    PdfTextAlign::Center => x + (w - width) / 2.,
                    PdfTextAlign::Right => x + w - width,
                };
                let baseline = y + (h - size) / 2. + size * 0.22;
                let state = opacity_state(doc, *opacity);
                entry.ops.extend([
                    op("q", &[]),
                    named("gs", &name),
                    op("cm", &frame.matrix()),
                    op("rg", &rgb(*color)),
                    op("BT", &[]),
                    op("Tm", &[1., 0., 0., 1., left, baseline]),
                ]);
                crate::pdf_stamp::text_ops(&line, size, &prefix, &mut entry.ops);
                entry.ops.extend([op("ET", &[]), op("Q", &[])]);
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
    let picture = embed_picture(doc, &mark.source, cleanup, &mut budget, &mut read)?;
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
