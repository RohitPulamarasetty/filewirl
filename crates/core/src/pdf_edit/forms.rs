//! AcroForm fields: listing, filling with generated appearances (so any script
//! an installed font draws shows correctly everywhere) and flattening.
use super::page::{self, Frame, named, op, reals, rect_of};
use super::{PdfRect, options_error};
use crate::files::pdf_fonts::Fonts;
use crate::{Cancellation, Error};
use lopdf::content::Operation;
use lopdf::{Dictionary, Document, Object, ObjectId, dictionary};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_FIELDS: usize = 20_000;
const MAX_VALUE: usize = 10_000;
const MAX_DEPTH: usize = 32;
const READ_ONLY: i64 = 1;
const REQUIRED: i64 = 1 << 1;
const MULTILINE: i64 = 1 << 12;
const PASSWORD: i64 = 1 << 13;
const RADIO: i64 = 1 << 15;
const PUSH: i64 = 1 << 16;
const COMBO: i64 = 1 << 17;
const EDITABLE: i64 = 1 << 18;
const MULTI_SELECT: i64 = 1 << 21;
const COMB: i64 = 1 << 24;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfFieldKind {
    Text,
    Checkbox,
    Radio,
    Combo,
    List,
    Button,
    /// A digital signature field; never filled.
    Signature,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfXfa {
    None,
    /// XFA data beside ordinary fields; filling drops the XFA copy.
    Hybrid,
    /// XFA only; not supported.
    Only,
}

/// A value for one field: true/false for a checkbox, text for text, radio and
/// choice fields, a list for multiple-selection lists.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum PdfFieldValue {
    Checked(bool),
    Text(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfWidgetInfo {
    /// 1-based.
    pub page: u32,
    pub rect: PdfRect,
    /// For checkboxes and radio buttons, the value this button selects.
    pub option: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfFieldInfo {
    pub name: String,
    pub kind: PdfFieldKind,
    pub value: Option<PdfFieldValue>,
    /// Allowed values of choice and radio fields.
    pub options: Vec<String>,
    pub read_only: bool,
    pub required: bool,
    pub multiline: bool,
    /// A choice field that also accepts other text.
    pub editable: bool,
    pub multi_select: bool,
    pub max_length: Option<u32>,
    pub widgets: Vec<PdfWidgetInfo>,
}

struct Field {
    id: ObjectId,
    name: String,
    kind: PdfFieldKind,
    flags: i64,
    da: Vec<u8>,
    align: i64,
    max_length: Option<u32>,
    widgets: Vec<ObjectId>,
}

fn deref<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    dict.get(key)
        .ok()
        .and_then(|o| doc.dereference(o).ok())
        .map(|(_, o)| o)
}

fn dict_at<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
    deref(doc, dict, key).and_then(|o| o.as_dict().ok())
}

fn acroform(doc: &Document) -> Option<&Dictionary> {
    dict_at(doc, doc.catalog().ok()?, b"AcroForm")
}

fn references(doc: &Document, dict: &Dictionary, key: &[u8]) -> Vec<ObjectId> {
    deref(doc, dict, key)
        .and_then(|o| o.as_array().ok())
        .map(|items| items.iter().filter_map(|o| o.as_reference().ok()).collect())
        .unwrap_or_default()
}

pub(super) fn xfa(doc: &Document) -> PdfXfa {
    match acroform(doc) {
        Some(form) if form.has(b"XFA") => {
            let dynamic = doc
                .catalog()
                .ok()
                .and_then(|c| deref(doc, c, b"NeedsRendering"))
                .is_some_and(|o| o.as_bool().unwrap_or(false));
            if dynamic || references(doc, form, b"Fields").is_empty() {
                PdfXfa::Only
            } else {
                PdfXfa::Hybrid
            }
        }
        _ => PdfXfa::None,
    }
}

fn text_of(object: &Object) -> Option<String> {
    match object {
        Object::String(..) => lopdf::decode_text_string(object).ok(),
        Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
        _ => None,
    }
}

#[derive(Clone, Default)]
struct Inherit {
    name: String,
    kind: Vec<u8>,
    flags: i64,
    da: Vec<u8>,
    align: i64,
    max_length: Option<u32>,
}

fn walk(
    doc: &Document,
    id: ObjectId,
    mut inherit: Inherit,
    depth: usize,
    seen: &mut HashSet<ObjectId>,
    out: &mut Vec<Field>,
) -> Result<(), Error> {
    if depth > MAX_DEPTH || !seen.insert(id) {
        return Ok(());
    }
    if seen.len() > MAX_FIELDS {
        return Err(Error::InvalidInput("This form has too many fields.".into()));
    }
    let Ok(dict) = doc.get_dictionary(id) else {
        return Ok(());
    };
    if let Some(part) = deref(doc, dict, b"T").and_then(text_of) {
        if !inherit.name.is_empty() {
            inherit.name.push('.');
        }
        inherit.name.push_str(&part);
    }
    if let Some(Object::Name(kind)) = deref(doc, dict, b"FT") {
        inherit.kind.clone_from(kind);
    }
    if let Some(flags) = deref(doc, dict, b"Ff").and_then(|o| o.as_i64().ok()) {
        inherit.flags = flags;
    }
    if let Some(Object::String(da, _)) = deref(doc, dict, b"DA") {
        inherit.da.clone_from(da);
    }
    if let Some(q) = deref(doc, dict, b"Q").and_then(|o| o.as_i64().ok()) {
        inherit.align = q;
    }
    if let Some(m) = deref(doc, dict, b"MaxLen").and_then(|o| o.as_i64().ok()) {
        inherit.max_length = u32::try_from(m).ok();
    }
    let kids = references(doc, dict, b"Kids");
    let (named, widgets): (Vec<_>, Vec<_>) = kids
        .into_iter()
        .partition(|&kid| doc.get_dictionary(kid).is_ok_and(|d| d.has(b"T")));
    if !named.is_empty() {
        for kid in named {
            walk(doc, kid, inherit.clone(), depth + 1, seen, out)?;
        }
        return Ok(());
    }
    let flags = inherit.flags;
    let kind = match inherit.kind.as_slice() {
        b"Tx" => PdfFieldKind::Text,
        b"Btn" if flags & PUSH != 0 => PdfFieldKind::Button,
        b"Btn" if flags & RADIO != 0 => PdfFieldKind::Radio,
        b"Btn" => PdfFieldKind::Checkbox,
        b"Ch" if flags & COMBO != 0 => PdfFieldKind::Combo,
        b"Ch" => PdfFieldKind::List,
        b"Sig" => PdfFieldKind::Signature,
        _ => return Ok(()),
    };
    // A field without kids is its own widget.
    let widgets = if widgets.is_empty() && dict.has(b"Rect") {
        vec![id]
    } else {
        widgets
    };
    out.push(Field {
        id,
        name: inherit.name,
        kind,
        flags,
        da: inherit.da,
        align: inherit.align,
        max_length: inherit.max_length,
        widgets,
    });
    Ok(())
}

fn fields(doc: &Document) -> Result<Vec<Field>, Error> {
    let Some(form) = acroform(doc) else {
        return Ok(Vec::new());
    };
    let root = Inherit {
        da: match deref(doc, form, b"DA") {
            Some(Object::String(da, _)) => da.clone(),
            _ => Vec::new(),
        },
        align: deref(doc, form, b"Q")
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0),
        ..Inherit::default()
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in references(doc, form, b"Fields") {
        walk(doc, id, root.clone(), 0, &mut seen, &mut out)?;
    }
    Ok(out)
}

/// The appearance state that switches a button widget on.
fn on_state(doc: &Document, widget: ObjectId) -> Option<Vec<u8>> {
    let dict = doc.get_dictionary(widget).ok()?;
    let ap = dict_at(doc, dict, b"AP")?;
    dict_at(doc, ap, b"N")?
        .iter()
        .map(|(k, _)| k.clone())
        .find(|k| k != b"Off")
}

/// `Opt` entries as `(export value, shown text)`.
fn choices(doc: &Document, field: ObjectId) -> Vec<(String, String)> {
    let mut id = Some(field);
    for _ in 0..MAX_DEPTH {
        let Some(dict) = id.and_then(|id| doc.get_dictionary(id).ok()) else {
            break;
        };
        if let Some(Object::Array(items)) = deref(doc, dict, b"Opt") {
            return items
                .iter()
                .take(MAX_FIELDS)
                .filter_map(|item| {
                    let item = doc.dereference(item).ok()?.1;
                    if let Object::Array(pair) = item {
                        let text = |i: usize| {
                            pair.get(i)
                                .and_then(|o| doc.dereference(o).ok())
                                .and_then(|(_, o)| text_of(o))
                        };
                        Some((text(0)?, text(1)?))
                    } else {
                        text_of(item).map(|t| (t.clone(), t))
                    }
                })
                .collect();
        }
        id = dict.get(b"Parent").and_then(Object::as_reference).ok();
    }
    Vec::new()
}

/// Radio and checkbox export names, one per widget. With `Opt`, the state
/// names are only positions and the export value comes from `Opt`.
fn button_options(doc: &Document, field: &Field) -> Vec<Option<String>> {
    let opt = choices(doc, field.id);
    field
        .widgets
        .iter()
        .enumerate()
        .map(|(i, &w)| {
            opt.get(i)
                .map(|(export, _)| export.clone())
                .or_else(|| on_state(doc, w).map(|s| String::from_utf8_lossy(&s).into_owned()))
        })
        .collect()
}

fn inherited_value(doc: &Document, field: ObjectId) -> Option<&Object> {
    page::inherited(doc, field, b"V")
}

fn current(doc: &Document, field: &Field) -> Option<PdfFieldValue> {
    let value = inherited_value(doc, field.id);
    match field.kind {
        PdfFieldKind::Checkbox => Some(PdfFieldValue::Checked(
            value.and_then(text_of).is_some_and(|v| v != "Off"),
        )),
        PdfFieldKind::Radio => {
            let state = value.and_then(text_of).filter(|v| v != "Off")?;
            let at = field
                .widgets
                .iter()
                .position(|&w| on_state(doc, w).is_some_and(|s| s == state.as_bytes()));
            at.and_then(|i| button_options(doc, field).swap_remove(i))
                .or(Some(state))
                .map(PdfFieldValue::Text)
        }
        PdfFieldKind::Text | PdfFieldKind::Combo | PdfFieldKind::List => match value? {
            Object::Array(items) => Some(PdfFieldValue::Many(
                items.iter().filter_map(text_of).collect(),
            )),
            value => text_of(value).map(PdfFieldValue::Text),
        },
        PdfFieldKind::Button | PdfFieldKind::Signature => None,
    }
}

/// Which page each annotation is on.
fn annotation_pages(doc: &Document) -> HashMap<ObjectId, (u32, ObjectId)> {
    let mut out = HashMap::new();
    for (number, id) in doc.get_pages() {
        for annotation in page::annotations(doc, id) {
            if let Ok(annotation) = annotation.as_reference() {
                out.entry(annotation).or_insert((number, id));
            }
        }
    }
    out
}

pub(super) fn describe(doc: &Document) -> Result<Vec<PdfFieldInfo>, Error> {
    let pages = annotation_pages(doc);
    Ok(fields(doc)?
        .iter()
        .map(|field| {
            let buttons = matches!(field.kind, PdfFieldKind::Checkbox | PdfFieldKind::Radio)
                .then(|| button_options(doc, field))
                .unwrap_or_default();
            let widgets = field
                .widgets
                .iter()
                .enumerate()
                .filter_map(|(i, widget)| {
                    let &(number, page_id) = pages.get(widget)?;
                    let dict = doc.get_dictionary(*widget).ok()?;
                    let rect = rect_of(doc, dict.get(b"Rect").ok()?)?;
                    Some(PdfWidgetInfo {
                        page: number,
                        rect: Frame::of(doc, page_id).normalised(rect),
                        option: buttons.get(i).cloned().flatten(),
                    })
                })
                .collect();
            let options = match field.kind {
                PdfFieldKind::Combo | PdfFieldKind::List => {
                    choices(doc, field.id).into_iter().map(|c| c.0).collect()
                }
                PdfFieldKind::Radio => {
                    let mut all: Vec<String> = buttons.iter().flatten().cloned().collect();
                    all.dedup();
                    all
                }
                _ => Vec::new(),
            };
            PdfFieldInfo {
                name: field.name.clone(),
                kind: field.kind,
                value: (field.flags & PASSWORD == 0)
                    .then(|| current(doc, field))
                    .flatten(),
                options,
                read_only: field.flags & READ_ONLY != 0,
                required: field.flags & REQUIRED != 0,
                multiline: field.kind == PdfFieldKind::Text && field.flags & MULTILINE != 0,
                editable: field.kind == PdfFieldKind::Combo && field.flags & EDITABLE != 0,
                multi_select: field.kind == PdfFieldKind::List && field.flags & MULTI_SELECT != 0,
                max_length: field.max_length,
                widgets,
            }
        })
        .collect())
}

fn set(doc: &mut Document, id: ObjectId, key: &str, value: impl Into<Object>) -> Result<(), Error> {
    doc.get_object_mut(id)
        .and_then(Object::as_dict_mut)
        .map_err(|_| Error::InvalidOutput)?
        .set(key, value.into());
    Ok(())
}

/// Text size and colour operators from a default appearance string.
fn parse_da(da: &[u8]) -> (f32, [f32; 3]) {
    let text = String::from_utf8_lossy(da);
    let tokens: Vec<&str> = text.split_ascii_whitespace().collect();
    let number = |i: usize| tokens.get(i).and_then(|t| t.parse::<f32>().ok());
    let (mut size, mut color) = (0.0, [0.0; 3]);
    for (i, token) in tokens.iter().enumerate() {
        match *token {
            "Tf" if i >= 1 => size = number(i - 1).unwrap_or(0.0),
            "g" if i >= 1 => color = [number(i - 1).unwrap_or(0.0); 3],
            "rg" if i >= 3 => {
                color = [i - 3, i - 2, i - 1].map(|j| number(j).unwrap_or(0.0));
            }
            _ => {}
        }
    }
    (size.clamp(0.0, 300.0), color.map(|c| c.clamp(0.0, 1.0)))
}

/// A colour array from a widget's appearance characteristics.
fn mk_color(doc: &Document, mk: Option<&Dictionary>, key: &[u8]) -> Option<[f32; 3]> {
    let values: Vec<f32> = deref(doc, mk?, key)?
        .as_array()
        .ok()?
        .iter()
        .filter_map(|o| o.as_float().ok())
        .collect();
    match *values.as_slice() {
        [g] => Some([g; 3]),
        [r, g, b] => Some([r, g, b]),
        [c, m, y, k] => Some([c, m, y].map(|v| (1. - v) * (1. - k))),
        _ => None,
    }
}

/// The upright drawing area of a widget and the decoration beneath its value.
struct Box2 {
    width: f32,
    height: f32,
    turn: i64,
    ops: Vec<Operation>,
}

fn widget_box(doc: &Document, widget: ObjectId) -> Option<Box2> {
    let dict = doc.get_dictionary(widget).ok()?;
    let [x0, y0, x1, y1] = rect_of(doc, dict.get(b"Rect").ok()?)?;
    let mk = dict_at(doc, dict, b"MK");
    let turn = mk
        .and_then(|m| deref(doc, m, b"R"))
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0)
        .rem_euclid(360)
        / 90
        * 90;
    let (mut width, mut height) = ((x1 - x0).max(1.), (y1 - y0).max(1.));
    if turn % 180 != 0 {
        std::mem::swap(&mut width, &mut height);
    }
    let mut ops = Vec::new();
    if let Some(fill) = mk_color(doc, mk, b"BG") {
        ops.extend([
            op("rg", &fill),
            op("re", &[0., 0., width, height]),
            op("f", &[]),
        ]);
    }
    if let Some(stroke) = mk_color(doc, mk, b"BC") {
        ops.extend([
            op("RG", &stroke),
            op("w", &[1.]),
            op("re", &[0.5, 0.5, width - 1., height - 1.]),
            op("S", &[]),
        ]);
    }
    Some(Box2 {
        width,
        height,
        turn,
        ops,
    })
}

fn appearance(
    doc: &mut Document,
    area: &Box2,
    ops: Vec<Operation>,
    res: Dictionary,
) -> Result<ObjectId, Error> {
    let bytes = page::encode(ops)?;
    let id = page::form(doc, [0., 0., area.width, area.height], res, bytes);
    let matrix: Option<[f32; 6]> = match area.turn {
        90 => Some([0., 1., -1., 0., 0., 0.]),
        180 => Some([-1., 0., 0., -1., 0., 0.]),
        270 => Some([0., -1., 1., 0., 0., 0.]),
        _ => None,
    };
    if let Some(matrix) = matrix {
        doc.get_object_mut(id)
            .and_then(Object::as_stream_mut)
            .map_err(|_| Error::InvalidOutput)?
            .dict
            .set("Matrix", reals(&matrix));
    }
    Ok(id)
}

type Line = crate::pdf_stamp::Line;

/// Breaks text into shaped lines no wider than `max` (in 1/1000 em).
fn wrap(fonts: &mut Fonts, text: &str, max: f32, replaced: &mut usize) -> Vec<Line> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && crate::pdf_stamp::shape(fonts, &candidate, &mut 0).width > max
            {
                lines.push(crate::pdf_stamp::shape(fonts, &current, replaced));
                current = word.to_owned();
            } else {
                current = candidate;
            }
        }
        lines.push(crate::pdf_stamp::shape(fonts, &current, replaced));
    }
    lines
}

/// One widget's text appearance, waiting for the fonts to be embedded.
struct Drawing {
    widget: ObjectId,
    area: Box2,
    color: [f32; 3],
    size: f32,
    /// Shaped line with its baseline start.
    lines: Vec<(Line, f32, f32)>,
}

fn draw_text(
    doc: &Document,
    fonts: &mut Fonts,
    field: &Field,
    widget: ObjectId,
    shown: &[String],
    replaced: &mut usize,
) -> Option<Drawing> {
    let area = widget_box(doc, widget)?;
    let own_da = doc
        .get_dictionary(widget)
        .ok()
        .and_then(|d| d.get(b"DA").ok())
        .and_then(|o| o.as_str().ok())
        .map(<[u8]>::to_vec);
    let (mut size, color) = parse_da(own_da.as_deref().unwrap_or(&field.da));
    let (w, h) = (area.width, area.height);
    let multiline = field.kind == PdfFieldKind::Text && field.flags & MULTILINE != 0
        || field.kind == PdfFieldKind::List;
    let joined = shown.join("\n");
    let pad = 2.0;
    let mut lines = Vec::new();
    let comb = field.kind == PdfFieldKind::Text
        && field.flags & COMB != 0
        && field.max_length.is_some_and(|m| m > 0);
    if comb {
        let cells = field.max_length.unwrap_or(1) as f32;
        let cell = w / cells;
        if size == 0.0 {
            size = (h * 0.65).min(cell * 1.4);
        }
        for (i, c) in joined.chars().enumerate() {
            let line = crate::pdf_stamp::shape(fonts, &c.to_string(), replaced);
            let x = cell * i as f32 + (cell - line.width * size / 1000.) / 2.;
            lines.push((line, x, (h - size * 0.7) / 2.));
        }
    } else if multiline {
        if size == 0.0 {
            size = 12f32.min(h * 0.7).max(4.0);
        }
        // Shrink an automatic size until the text fits the box.
        let auto = parse_da(own_da.as_deref().unwrap_or(&field.da)).0 == 0.0;
        let mut wrapped = wrap(fonts, &joined, (w - 2. * pad) * 1000. / size, replaced);
        while auto && size > 5.0 && wrapped.len() as f32 * size * 1.15 > h - 2. {
            size -= 0.5;
            wrapped = wrap(fonts, &joined, (w - 2. * pad) * 1000. / size, &mut 0);
        }
        for (i, line) in wrapped.into_iter().enumerate() {
            let width = line.width * size / 1000.;
            let x = align(field.align, w, width, pad);
            lines.push((line, x, h - pad - size * (0.85 + 1.15 * i as f32)));
        }
    } else {
        let line = crate::pdf_stamp::shape(fonts, &joined, replaced);
        if size == 0.0 {
            let fit = if line.width > 0. {
                (w - 2. * pad) * 1000. / line.width
            } else {
                h
            };
            size = (h * 0.65).min(fit).clamp(4.0, 300.0);
        }
        let width = line.width * size / 1000.;
        lines.push((
            line,
            align(field.align, w, width, pad),
            (h - size * 0.7) / 2.,
        ));
    }
    Some(Drawing {
        widget,
        area,
        color,
        size,
        lines,
    })
}

fn align(q: i64, width: f32, text: f32, pad: f32) -> f32 {
    match q {
        1 => (width - text) / 2.,
        2 => width - pad - text,
        _ => pad,
    }
}

fn finish_drawings(
    doc: &mut Document,
    fonts: Fonts,
    drawings: Vec<Drawing>,
    prefix: &str,
) -> Result<(), Error> {
    let mut font_dict = Dictionary::new();
    for (name, id) in fonts.write(doc) {
        let i: usize = String::from_utf8_lossy(&name[1..]).parse().unwrap_or(0);
        font_dict.set(crate::pdf_stamp::resource_name(prefix, i), id);
    }
    for d in drawings {
        let (w, h) = (d.area.width, d.area.height);
        let mut ops = d.area.ops.clone();
        ops.extend([
            Operation::new("BMC", vec![Object::Name(b"Tx".to_vec())]),
            op("q", &[]),
            op("re", &[1., 1., (w - 2.).max(0.), (h - 2.).max(0.)]),
            op("W", &[]),
            op("n", &[]),
            op("rg", &d.color),
            op("BT", &[]),
        ]);
        for (line, x, y) in &d.lines {
            ops.push(op("Tm", &[1., 0., 0., 1., *x, *y]));
            crate::pdf_stamp::text_ops(line, d.size, prefix, &mut ops);
        }
        ops.extend([op("ET", &[]), op("Q", &[]), op("EMC", &[])]);
        let res = dictionary! { "Font" => font_dict.clone() };
        let id = appearance(doc, &d.area, ops, res)?;
        set(doc, d.widget, "AP", dictionary! { "N" => id })?;
    }
    Ok(())
}

/// Draws the on and off faces of a button widget that has none.
fn draw_button(
    doc: &mut Document,
    widget: ObjectId,
    radio: bool,
) -> Result<Option<Vec<u8>>, Error> {
    if let Some(state) = on_state(doc, widget) {
        return Ok(Some(state));
    }
    let Some(area) = widget_box(doc, widget) else {
        return Ok(None);
    };
    let (w, h) = (area.width, area.height);
    let off = appearance(doc, &area, area.ops.clone(), Dictionary::new())?;
    let mut ops = area.ops.clone();
    let side = w.min(h);
    let (cx, cy) = (w / 2., h / 2.);
    if radio {
        let r = side * 0.25;
        let k = r * 0.5523;
        ops.extend([
            op("g", &[0.]),
            op("m", &[cx + r, cy]),
            op("c", &[cx + r, cy + k, cx + k, cy + r, cx, cy + r]),
            op("c", &[cx - k, cy + r, cx - r, cy + k, cx - r, cy]),
            op("c", &[cx - r, cy - k, cx - k, cy - r, cx, cy - r]),
            op("c", &[cx + k, cy - r, cx + r, cy - k, cx + r, cy]),
            op("f", &[]),
        ]);
    } else {
        ops.extend([
            op("G", &[0.]),
            op("w", &[side * 0.12]),
            op("m", &[cx - side * 0.3, cy]),
            op("l", &[cx - side * 0.08, cy - side * 0.25]),
            op("l", &[cx + side * 0.32, cy + side * 0.28]),
            op("S", &[]),
        ]);
    }
    let on = appearance(doc, &area, ops, Dictionary::new())?;
    set(
        doc,
        widget,
        "AP",
        dictionary! { "N" => dictionary! { "Yes" => on, "Off" => off } },
    )?;
    Ok(Some(b"Yes".to_vec()))
}

fn has_appearance(doc: &Document, widget: ObjectId) -> bool {
    doc.get_dictionary(widget)
        .ok()
        .and_then(|d| dict_at(doc, d, b"AP"))
        .is_some_and(|ap| ap.has(b"N"))
}

fn shown_values(doc: &Document, field: &Field, value: &PdfFieldValue) -> Vec<String> {
    let opt = choices(doc, field.id);
    let shown = |v: &String| {
        opt.iter()
            .find(|c| c.0 == *v)
            .map_or_else(|| v.clone(), |c| c.1.clone())
    };
    match value {
        PdfFieldValue::Checked(_) => Vec::new(),
        PdfFieldValue::Text(v) => vec![shown(v)],
        PdfFieldValue::Many(all) => all.iter().map(shown).collect(),
    }
}

/// Gives every field that has a value but no usable picture of it one, so
/// flattening and rendering show what a viewer would.
pub(super) fn ensure_appearances(doc: &mut Document) -> Result<(), Error> {
    let stale = acroform(doc)
        .and_then(|f| deref(doc, f, b"NeedAppearances"))
        .is_some_and(|o| o.as_bool().unwrap_or(false));
    let all = fields(doc)?;
    let prefix = format!("FwF{}", doc.max_id + 1);
    let mut fonts = Fonts::default();
    let mut drawings = Vec::new();
    for field in &all {
        if !matches!(
            field.kind,
            PdfFieldKind::Text | PdfFieldKind::Combo | PdfFieldKind::List
        ) || field.flags & PASSWORD != 0
        {
            continue;
        }
        let Some(value) = current(doc, field) else {
            continue;
        };
        let shown = shown_values(doc, field, &value);
        if shown.iter().all(String::is_empty) {
            continue;
        }
        for &widget in &field.widgets {
            if stale || !has_appearance(doc, widget) {
                // Characters no font draws are left out of the picture only.
                drawings.extend(draw_text(doc, &mut fonts, field, widget, &shown, &mut 0));
            }
        }
    }
    finish_drawings(doc, fonts, drawings, &prefix)
}

pub(super) fn fill(
    doc: &mut Document,
    values: &BTreeMap<String, PdfFieldValue>,
    flatten_after: bool,
    warnings: &mut Vec<String>,
    cancel: &Cancellation,
) -> Result<(), Error> {
    let all = fields(doc)?;
    if all.is_empty() {
        return Err(Error::InvalidInput(
            "This PDF has no form fields to fill.".into(),
        ));
    }
    if values.is_empty() && !flatten_after {
        return Err(options_error("Enter a value for at least one field."));
    }
    let prefix = format!("FwF{}", doc.max_id + 1);
    let mut fonts = Fonts::default();
    let mut drawings = Vec::new();
    let mut replaced = 0;
    for (name, value) in values {
        cancel.check()?;
        let matching: Vec<&Field> = all.iter().filter(|f| f.name == *name).collect();
        if matching.is_empty() {
            return Err(Error::InvalidOptions(format!(
                "There is no field called \"{}\".",
                name.chars().take(100).collect::<String>()
            )));
        }
        for field in matching {
            let refuse = |why: &str| {
                Error::InvalidOptions(format!(
                    "The field \"{}\" {why}",
                    name.chars().take(100).collect::<String>()
                ))
            };
            if field.flags & READ_ONLY != 0 {
                return Err(refuse("is read-only."));
            }
            match field.kind {
                PdfFieldKind::Button => return Err(refuse("is a button and holds no value.")),
                PdfFieldKind::Signature => {
                    return Err(refuse(
                        "is a digital signature field, which Filewirl doesn't fill.",
                    ));
                }
                PdfFieldKind::Checkbox | PdfFieldKind::Radio => {
                    let radio = field.kind == PdfFieldKind::Radio;
                    let mut states = Vec::with_capacity(field.widgets.len());
                    for &widget in &field.widgets {
                        states.push(draw_button(doc, widget, radio)?);
                    }
                    let options = button_options(doc, field);
                    let chosen = match value {
                        PdfFieldValue::Checked(false) => None,
                        PdfFieldValue::Checked(true) if !radio => Some(0),
                        PdfFieldValue::Text(v) if v == "Off" || v.is_empty() => None,
                        PdfFieldValue::Text(v) => Some(
                            options
                                .iter()
                                .position(|o| o.as_deref() == Some(v))
                                .ok_or_else(|| refuse("has no such option."))?,
                        ),
                        _ => return Err(refuse("needs one of its options.")),
                    };
                    let state = match chosen {
                        Some(i) => states
                            .get(i)
                            .cloned()
                            .flatten()
                            .ok_or_else(|| refuse("can't be switched on."))?,
                        None => b"Off".to_vec(),
                    };
                    set(doc, field.id, "V", Object::Name(state.clone()))?;
                    for (&widget, own) in field.widgets.iter().zip(&states) {
                        let on = own.as_ref() == Some(&state);
                        let shown = if on { state.clone() } else { b"Off".to_vec() };
                        set(doc, widget, "AS", Object::Name(shown))?;
                    }
                }
                PdfFieldKind::Text | PdfFieldKind::Combo | PdfFieldKind::List => {
                    if field.flags & PASSWORD != 0 {
                        return Err(refuse(
                            "is a password field, which would be saved as readable text.",
                        ));
                    }
                    let given: Vec<&String> = match value {
                        PdfFieldValue::Text(v) => vec![v],
                        PdfFieldValue::Many(v)
                            if field.kind == PdfFieldKind::List
                                && field.flags & MULTI_SELECT != 0 =>
                        {
                            v.iter().collect()
                        }
                        _ => return Err(refuse("needs text.")),
                    };
                    if given.len() > 1000
                        || given.iter().any(|v| {
                            v.chars().count() > MAX_VALUE
                                || v.chars().any(|c| c.is_control() && c != '\n')
                        })
                    {
                        return Err(refuse("has a value that is too long or not plain text."));
                    }
                    if field.kind == PdfFieldKind::Text {
                        let multiline = field.flags & MULTILINE != 0;
                        if !multiline && given.iter().any(|v| v.contains('\n')) {
                            return Err(refuse("takes a single line."));
                        }
                        if field
                            .max_length
                            .is_some_and(|m| given.iter().any(|v| v.chars().count() > m as usize))
                        {
                            return Err(refuse("has a shorter length limit."));
                        }
                    } else {
                        let opt = choices(doc, field.id);
                        let free = field.kind == PdfFieldKind::Combo && field.flags & EDITABLE != 0;
                        if !free && given.iter().any(|v| !opt.iter().any(|c| c.0 == **v)) {
                            return Err(refuse("has no such option."));
                        }
                        let indices: Vec<Object> = opt
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| given.contains(&&c.0))
                            .map(|(i, _)| Object::Integer(i as i64))
                            .collect();
                        set(doc, field.id, "I", Object::Array(indices))?;
                    }
                    let stored = match value {
                        PdfFieldValue::Many(v) => {
                            Object::Array(v.iter().map(|v| crate::image_pdf::text(v)).collect())
                        }
                        _ => crate::image_pdf::text(given.first().map_or("", |v| v.as_str())),
                    };
                    set(doc, field.id, "V", stored)?;
                    let shown = shown_values(doc, field, value);
                    for &widget in &field.widgets {
                        drawings.extend(draw_text(
                            doc,
                            &mut fonts,
                            field,
                            widget,
                            &shown,
                            &mut replaced,
                        ));
                    }
                }
            }
        }
    }
    if replaced > 0 {
        return Err(options_error(
            "No font on this computer can draw some of these characters. Change the text.",
        ));
    }
    finish_drawings(doc, fonts, drawings, &prefix)?;

    // Every touched field now carries its own appearance.
    ensure_appearances(doc)?;
    if let Some(mut form) = acroform(doc).cloned() {
        if form.remove(b"XFA").is_some() {
            warnings.push(
                "The form's extra XFA data was removed so it can't contradict the filled values."
                    .into(),
            );
        }
        form.remove(b"NeedAppearances");
        doc.catalog_mut()
            .map_err(|_| Error::InvalidOutput)?
            .set("AcroForm", form);
    }
    if flatten_after {
        flatten(doc, cancel)?;
    }
    Ok(())
}

/// Turns visible annotations of the chosen kind into page content.
pub(crate) fn flatten_page(
    doc: &mut Document,
    page_id: ObjectId,
    widgets_only: bool,
) -> Result<(), Error> {
    let annotations = page::annotations(doc, page_id);
    if annotations.is_empty() {
        return Ok(());
    }
    let prefix = format!("FwA{}", doc.max_id + 1);
    let mut ops = Vec::new();
    let mut added = Vec::new();
    let mut kept = Vec::new();
    for (index, entry) in annotations.into_iter().enumerate() {
        let Some(dict) = doc
            .dereference(&entry)
            .ok()
            .and_then(|(_, o)| o.as_dict().ok())
            .cloned()
        else {
            continue;
        };
        let subtype = dict
            .get(b"Subtype")
            .and_then(Object::as_name)
            .unwrap_or(b"");
        if widgets_only && subtype != b"Widget" {
            kept.push(entry);
            continue;
        }
        let flags = dict.get(b"F").and_then(Object::as_i64).unwrap_or(0);
        // Hidden, not viewable, or a pop-up window: nothing to draw.
        if flags & (2 | 32) != 0 || subtype == b"Popup" {
            continue;
        }
        let normal = dict_at(doc, &dict, b"AP").and_then(|ap| ap.get(b"N").ok());
        let chosen = normal.and_then(|n| match doc.dereference(n).ok()? {
            (_, Object::Stream(_)) => n.as_reference().ok(),
            (_, Object::Dictionary(states)) => {
                let state = dict.get(b"AS").and_then(Object::as_name).unwrap_or(b"Off");
                states.get(state).and_then(Object::as_reference).ok()
            }
            _ => None,
        });
        let (Some(id), Some(rect)) = (chosen, dict.get(b"Rect").ok().and_then(|r| rect_of(doc, r)))
        else {
            continue;
        };
        let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) else {
            continue;
        };
        let Some(bbox) = stream.dict.get(b"BBox").ok().and_then(|b| rect_of(doc, b)) else {
            continue;
        };
        let m: Vec<f32> = stream
            .dict
            .get(b"Matrix")
            .ok()
            .and_then(|o| doc.dereference(o).ok())
            .and_then(|(_, o)| o.as_array().ok())
            .map(|a| a.iter().filter_map(|v| v.as_float().ok()).collect())
            .unwrap_or_default();
        let m: [f32; 6] = m.try_into().unwrap_or([1., 0., 0., 1., 0., 0.]);
        let corners = [
            (bbox[0], bbox[1]),
            (bbox[2], bbox[1]),
            (bbox[0], bbox[3]),
            (bbox[2], bbox[3]),
        ]
        .map(|(x, y)| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]));
        let lo = |v: [f32; 4]| v.into_iter().fold(f32::INFINITY, f32::min);
        let hi = |v: [f32; 4]| v.into_iter().fold(f32::NEG_INFINITY, f32::max);
        let xs = corners.map(|c| c.0);
        let ys = corners.map(|c| c.1);
        let (bw, bh) = (hi(xs) - lo(xs), hi(ys) - lo(ys));
        if !(bw > 0.0 && bh > 0.0) {
            continue;
        }
        let (sx, sy) = ((rect[2] - rect[0]) / bw, (rect[3] - rect[1]) / bh);
        let form = doc
            .get_object_mut(id)
            .and_then(Object::as_stream_mut)
            .map_err(|_| Error::InvalidOutput)?;
        form.dict.set("Type", "XObject");
        form.dict.set("Subtype", "Form");
        let name = format!("{prefix}a{index}").into_bytes();
        ops.extend([
            op("q", &[]),
            op(
                "cm",
                &[sx, 0., 0., sy, rect[0] - sx * lo(xs), rect[1] - sy * lo(ys)],
            ),
            named("Do", &name),
            op("Q", &[]),
        ]);
        added.push(("XObject", name, id));
    }
    if !ops.is_empty() {
        page::append(doc, page_id, ops, &added)?;
    }
    let dict = doc
        .get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|_| Error::InvalidOutput)?;
    if kept.is_empty() {
        dict.remove(b"Annots");
    } else {
        dict.set("Annots", kept);
    }
    Ok(())
}

fn flatten(doc: &mut Document, cancel: &Cancellation) -> Result<(), Error> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for id in pages {
        cancel.check()?;
        flatten_page(doc, id, true)?;
    }
    doc.catalog_mut()
        .map_err(|_| Error::InvalidOutput)?
        .remove(b"AcroForm");
    Ok(())
}

/// Checks a saved file holds the requested values, or no form at all.
pub(super) fn verify(
    doc: &Document,
    values: &BTreeMap<String, PdfFieldValue>,
    flattened: bool,
) -> Result<(), Error> {
    if flattened {
        let widgets = doc.get_pages().into_values().any(|id| {
            page::annotations(doc, id).iter().any(|a| {
                doc.dereference(a)
                    .ok()
                    .and_then(|(_, o)| o.as_dict().ok())
                    .and_then(|d| d.get(b"Subtype").and_then(Object::as_name).ok())
                    == Some(b"Widget")
            })
        });
        return if widgets || acroform(doc).is_some() {
            Err(Error::InvalidOutput)
        } else {
            Ok(())
        };
    }
    let saved = describe(doc)?;
    for (name, value) in values {
        let matches = |found: &Option<PdfFieldValue>| match (value, found) {
            (PdfFieldValue::Checked(a), Some(PdfFieldValue::Checked(b))) => a == b,
            (PdfFieldValue::Checked(false), None) => true,
            (PdfFieldValue::Text(a), Some(PdfFieldValue::Checked(b))) => {
                (a != "Off" && !a.is_empty()) == *b
            }
            (PdfFieldValue::Text(a), None) => a == "Off" || a.is_empty(),
            (a, Some(b)) => a == b,
            _ => false,
        };
        if !saved.iter().any(|f| f.name == *name && matches(&f.value)) {
            return Err(Error::InvalidOutput);
        }
    }
    Ok(())
}
