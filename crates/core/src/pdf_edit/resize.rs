//! Changing page dimensions. Content is scaled and centred; with `fill`, what
//! falls outside the new page is cut from view but stays in the file.
use super::options_error;
use super::page::{self, Frame, op, reals};
use crate::{Cancellation, Error};
use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfPageSize {
    A3,
    A4,
    A5,
    Letter,
    Legal,
    Tabloid,
    /// Points (1/72 inch), 72 to 14400 a side.
    Custom {
        width: f32,
        height: f32,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfResizeOrientation {
    /// Follows each page's own shape.
    #[default]
    Auto,
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfResizeFit {
    /// The whole page is visible, with blank bars if shapes differ.
    #[default]
    Fit,
    /// The new page is covered; edges may be cut off.
    Fill,
}

impl PdfPageSize {
    fn points(self) -> Result<(f32, f32), Error> {
        Ok(match self {
            Self::A3 => (841.89, 1190.55),
            Self::A4 => (595.28, 841.89),
            Self::A5 => (419.53, 595.28),
            Self::Letter => (612., 792.),
            Self::Legal => (612., 1008.),
            Self::Tabloid => (792., 1224.),
            Self::Custom { width, height } => {
                let ok = |v: f32| (72.0..=14400.0).contains(&v);
                if !ok(width) || !ok(height) {
                    return Err(options_error("Page sides are 72 to 14400 points."));
                }
                (width, height)
            }
        })
    }
}

pub(super) fn apply(
    doc: &mut Document,
    size: PdfPageSize,
    orientation: PdfResizeOrientation,
    fit: PdfResizeFit,
    ranges: &[[u32; 2]],
    cancel: &Cancellation,
) -> Result<(), Error> {
    let target = size.points()?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if ranges
        .iter()
        .any(|&[a, b]| a == 0 || a > b || b as usize > pages.len())
    {
        return Err(options_error("A page range is outside this PDF."));
    }
    let mut moved = HashSet::new();
    for (index, &id) in pages.iter().enumerate() {
        cancel.check()?;
        let number = index as u32 + 1;
        if !ranges.is_empty() && !ranges.iter().any(|&[a, b]| (a..=b).contains(&number)) {
            continue;
        }
        let frame = Frame::of(doc, id);
        let (short, long) = (target.0.min(target.1), target.0.max(target.1));
        let (w, h) = match orientation {
            // A custom size is taken as given when the shapes already agree.
            PdfResizeOrientation::Auto if frame.width > frame.height => (long, short),
            PdfResizeOrientation::Auto => (short, long),
            PdfResizeOrientation::Portrait => (short, long),
            PdfResizeOrientation::Landscape => (long, short),
        };
        // The same size in the page's stored (unrotated) direction.
        let (sw, sh) = if frame.rotate.is_multiple_of(180) {
            (w, h)
        } else {
            (h, w)
        };
        let [x0, y0, x1, y1] = frame.bounds;
        let (pw, ph) = (x1 - x0, y1 - y0);
        let (rx, ry) = (sw / pw, sh / ph);
        let s = if fit == PdfResizeFit::Fit {
            rx.min(ry)
        } else {
            rx.max(ry)
        };
        let e = (sw - s * pw) / 2. - s * x0;
        let f = (sh - s * ph) / 2. - s * y0;
        let prefix = vec![
            op("q", &[]),
            op("cm", &[s, 0., 0., s, e, f]),
            // Keep what the old crop box hid out of sight.
            op("re", &[x0, y0, pw, ph]),
            op("W", &[]),
            op("n", &[]),
        ];
        let mut all = vec![page::stream(doc, page::encode(prefix)?)];
        all.extend(page::contents(doc, id));
        all.push(page::stream(doc, b"\nQ\n".to_vec()));
        for annotation in page::annotations(doc, id) {
            if let Ok(annotation) = annotation.as_reference()
                && moved.insert(annotation)
            {
                transform_annotation(doc, annotation, s, e, f);
            }
        }
        let resources = page::resources(doc, id);
        let dict = doc
            .get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .map_err(|_| Error::InvalidOutput)?;
        for key in [&b"BleedBox"[..], b"TrimBox", b"ArtBox", b"Thumb"] {
            dict.remove(key);
        }
        dict.set("Contents", all);
        dict.set("Resources", resources);
        dict.set("MediaBox", reals(&[0., 0., sw, sh]));
        // Set explicitly so an inherited crop box can't apply.
        dict.set("CropBox", reals(&[0., 0., sw, sh]));
        dict.set("Rotate", i64::from(frame.rotate));
    }
    Ok(())
}

fn transform_annotation(doc: &mut Document, id: ObjectId, s: f32, e: f32, f: f32) {
    let map = |doc: &Document, value: &Object| -> Option<Object> {
        let values = doc.dereference(value).ok()?.1.as_array().ok()?;
        let mapped = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let v = doc.dereference(v).ok()?.1.as_float().ok()?;
                Some(v * s + if i % 2 == 0 { e } else { f })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(reals(&mapped))
    };
    let Ok(dict) = doc.get_dictionary(id) else {
        return;
    };
    let changes: Vec<_> = [&b"Rect"[..], b"QuadPoints", b"L", b"Vertices", b"CL"]
        .iter()
        .filter_map(|&key| Some((key, map(doc, dict.get(key).ok()?)?)))
        .collect();
    let ink = dict
        .get(b"InkList")
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok())
        .map(|paths| paths.iter().filter_map(|p| map(doc, p)).collect::<Vec<_>>());
    if let Ok(dict) = doc.get_object_mut(id).and_then(Object::as_dict_mut) {
        for (key, value) in changes {
            dict.set(key, value);
        }
        if let Some(ink) = ink {
            dict.set("InkList", ink);
        }
    }
}
