//! Page geometry and content appending shared by the editing actions.
use crate::Error;
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// A value from the page or the nearest ancestor that has it, dereferenced.
pub(super) fn inherited<'a>(doc: &'a Document, mut id: ObjectId, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..64 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return doc.dereference(value).ok().map(|(_, o)| o);
        }
        id = dict.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

/// Four numbers as a rectangle with ordered corners.
pub(super) fn rect_of(doc: &Document, object: &Object) -> Option<[f32; 4]> {
    let values = doc.dereference(object).ok()?.1.as_array().ok()?;
    if values.len() != 4 {
        return None;
    }
    let mut r = [0f32; 4];
    for (slot, value) in r.iter_mut().zip(values) {
        *slot = doc.dereference(value).ok()?.1.as_float().ok()?;
    }
    r.iter().all(|v| v.is_finite()).then(|| {
        [
            r[0].min(r[2]),
            r[1].min(r[3]),
            r[0].max(r[2]),
            r[1].max(r[3]),
        ]
    })
}

pub(crate) fn reals(values: &[f32]) -> Object {
    Object::Array(values.iter().map(|&v| v.into()).collect())
}

/// The visible part of a page and how it is turned.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Crop box within the media box, in page space.
    pub bounds: [f32; 4],
    pub rotate: u16,
    /// Displayed width and height in points.
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub fn of(doc: &Document, page: ObjectId) -> Self {
        let read = |key| inherited(doc, page, key).and_then(|o| rect_of(doc, o));
        let media = read(b"MediaBox").unwrap_or([0., 0., 612., 792.]);
        let bounds = read(b"CropBox")
            .map(|c: [f32; 4]| {
                [
                    c[0].max(media[0]),
                    c[1].max(media[1]),
                    c[2].min(media[2]),
                    c[3].min(media[3]),
                ]
            })
            .filter(|c| c[2] > c[0] && c[3] > c[1])
            .unwrap_or(media);
        let rotate = inherited(doc, page, b"Rotate")
            .and_then(|o| o.as_float().ok())
            .map(|r| ((r as i64).rem_euclid(360) / 90 * 90) as u16)
            .unwrap_or(0);
        let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
        let (width, height) = if rotate.is_multiple_of(180) {
            (w, h)
        } else {
            (h, w)
        };
        Self {
            bounds,
            rotate,
            width,
            height,
        }
    }

    pub fn matches(&self, other: &Self) -> bool {
        self.rotate == other.rotate
            && (self.width - other.width).abs() < 0.2
            && (self.height - other.height).abs() < 0.2
    }

    /// Maps upright coordinates (displayed points, origin bottom left) onto
    /// page space.
    pub fn matrix(&self) -> [f32; 6] {
        let [x0, y0, x1, y1] = self.bounds;
        match self.rotate {
            90 => [0., 1., -1., 0., x1, y0],
            180 => [-1., 0., 0., -1., x1, y1],
            270 => [0., -1., 1., 0., x0, y1],
            _ => [1., 0., 0., 1., x0, y0],
        }
    }

    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.matrix();
        (a * x + c * y + e, b * x + d * y + f)
    }

    /// A displayed rectangle as upright `[x, y, width, height]`.
    pub fn upright(&self, r: &super::PdfRect) -> [f32; 4] {
        [
            r.x * self.width,
            (1.0 - r.y - r.height) * self.height,
            r.width * self.width,
            r.height * self.height,
        ]
    }

    /// An upright `[x, y, width, height]` as an ordered page-space rectangle.
    pub fn bounding(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let (a, b) = self.point(x, y);
        let (c, d) = self.point(x + w, y + h);
        [a.min(c), b.min(d), a.max(c), b.max(d)]
    }

    /// A page-space rectangle as a normalised displayed one.
    pub fn normalised(&self, r: [f32; 4]) -> super::PdfRect {
        let [a, b, c, d, e, f] = self.matrix();
        // The matrix is a rotation, so its inverse is its transpose.
        let back = |x: f32, y: f32| {
            let (x, y) = (x - e, y - f);
            (a * x + b * y, c * x + d * y)
        };
        let (x0, y0) = back(r[0], r[1]);
        let (x1, y1) = back(r[2], r[3]);
        super::PdfRect {
            x: x0.min(x1) / self.width,
            y: 1.0 - y0.max(y1) / self.height,
            width: (x1 - x0).abs() / self.width,
            height: (y1 - y0).abs() / self.height,
        }
    }
}

pub(crate) fn op(name: &str, operands: &[f32]) -> Operation {
    Operation::new(name, operands.iter().map(|&v| v.into()).collect())
}

pub(crate) fn named(name: &str, resource: &[u8]) -> Operation {
    Operation::new(name, vec![Object::Name(resource.to_vec())])
}

pub(crate) fn encode(operations: Vec<Operation>) -> Result<Vec<u8>, Error> {
    Content { operations }
        .encode()
        .map_err(|e| Error::Pdf(e.to_string()))
}

/// The page's resources as a private direct dictionary.
pub(crate) fn resources(doc: &Document, page: ObjectId) -> Dictionary {
    inherited(doc, page, b"Resources")
        .and_then(|o| o.as_dict().ok().cloned())
        .unwrap_or_default()
}

pub(super) fn category(doc: &Document, resources: &Dictionary, key: &[u8]) -> Dictionary {
    resources
        .get(key)
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_dict().ok().cloned())
        .unwrap_or_default()
}

/// The page's content streams in order.
pub(crate) fn contents(doc: &Document, page: ObjectId) -> Vec<Object> {
    let Some(value) = doc
        .get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"Contents").ok())
    else {
        return Vec::new();
    };
    match doc.dereference(value) {
        Ok((_, Object::Array(items))) => items.clone(),
        _ => vec![value.clone()],
    }
}

pub(crate) fn stream(doc: &mut Document, bytes: Vec<u8>) -> Object {
    Object::Reference(doc.add_object(Stream::new(Dictionary::new(), bytes)))
}

/// Draws `ops` over the page. `added` is `(category, name, object)`.
pub(crate) fn append(
    doc: &mut Document,
    page: ObjectId,
    ops: Vec<Operation>,
    added: &[(&str, Vec<u8>, ObjectId)],
) -> Result<(), Error> {
    let mut res = resources(doc, page);
    for (kind, name, id) in added {
        let mut dict = category(doc, &res, kind.as_bytes());
        dict.set(name.clone(), *id);
        res.set(*kind, dict);
    }
    let mut all = vec![stream(doc, b"q\n".to_vec())];
    all.extend(contents(doc, page));
    all.push(stream(doc, b"\nQ\n".to_vec()));
    let bytes = encode(ops)?;
    all.push(stream(doc, bytes));
    let dict = doc
        .get_object_mut(page)
        .and_then(Object::as_dict_mut)
        .map_err(|_| Error::InvalidOutput)?;
    dict.set("Resources", res);
    dict.set("Contents", all);
    Ok(())
}

/// A form XObject, used for annotation and field appearances.
pub(super) fn form(
    doc: &mut Document,
    bbox: [f32; 4],
    resources: Dictionary,
    bytes: Vec<u8>,
) -> ObjectId {
    doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => reals(&bbox),
            "Resources" => resources,
        },
        bytes,
    ))
}

/// The annotation references listed on a page.
pub(super) fn annotations(doc: &Document, page: ObjectId) -> Vec<Object> {
    doc.get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"Annots").ok())
        .and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok().cloned())
        .unwrap_or_default()
}
