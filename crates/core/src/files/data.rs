//! Structured data and plain text: JSON, JSON Lines, YAML, TOML, XML, CSV and
//! TSV conversion and formatting; CSV merge, split and clean-up; text encoding
//! repair; Base64. Key order is preserved throughout.
use super::reformat;
use super::sheet::{Cell, Sheet, delimiter_for, read_delimited};
use super::{
    Context, FileReport, FileToolCompleted, decode_text, detect_format, display_name, read_bounded,
    stem,
};
use crate::Error;
use serde_json::{Map, Value};
use std::path::Path;

pub(crate) const READS: &[&str] = &["json", "jsonl", "yaml", "toml", "xml", "csv", "tsv"];
pub(crate) const WRITES: &[&str] = &[
    "json", "jsonl", "yaml", "toml", "xml", "csv", "tsv", "xlsx", "html", "md",
];

fn invalid(what: &str, e: impl std::fmt::Display) -> Error {
    Error::InvalidInput(format!("This {what} can't be read: {e}"))
}

/// Parse a structured file into a JSON value.
pub(crate) fn parse(bytes: &[u8], format: &str) -> Result<Value, Error> {
    parse_with(bytes, format, None)
}

fn unlabel(value: &mut serde_yaml_ng::Value) {
    use serde_yaml_ng::Value as Yaml;
    while let Yaml::Tagged(inner) = value {
        *value = std::mem::take(&mut inner.value);
    }
    match value {
        Yaml::Sequence(items) => items.iter_mut().for_each(unlabel),
        Yaml::Mapping(map) => map.values_mut().for_each(unlabel),
        _ => {}
    }
}

/// As `parse`, reading delimited text with `delimiter` instead of guessing it.
pub(crate) fn parse_with(
    bytes: &[u8],
    format: &str,
    delimiter: Option<u8>,
) -> Result<Value, Error> {
    let text = decode_text(bytes, None)?;
    Ok(match format {
        "json" => serde_json::from_str(&text).map_err(|e| invalid("JSON", e))?,
        "jsonl" => Value::Array(
            text.lines()
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty())
                .map(|(i, l)| {
                    serde_json::from_str(l)
                        .map_err(|e| invalid("JSON Lines file", format!("line {}: {e}", i + 1)))
                })
                .collect::<Result<_, _>>()?,
        ),
        "yaml" => {
            let docs: Vec<Value> = serde_yaml_ng::Deserializer::from_str(&text)
                .map(|d| {
                    if !text.contains("<<") && !text.contains('!') {
                        return serde::Deserialize::deserialize(d).map_err(|e| invalid("YAML", e));
                    }
                    // `<<: *name` copies a block in, and `!name` only labels a
                    // value for the program that wrote it.
                    let mut value: serde_yaml_ng::Value =
                        serde::Deserialize::deserialize(d).map_err(|e| invalid("YAML", e))?;
                    value.apply_merge().map_err(|e| invalid("YAML", e))?;
                    unlabel(&mut value);
                    serde_json::to_value(value).map_err(|e| invalid("YAML", e))
                })
                .collect::<Result<_, _>>()?;
            match docs.len() {
                0 => Value::Null,
                1 => docs.into_iter().next().unwrap(),
                _ => Value::Array(docs),
            }
        }
        "toml" => {
            let table: toml::Table = text.parse().map_err(|e| invalid("TOML", e))?;
            from_toml(toml::Value::Table(table))
        }
        "xml" => xml_to_value(&text)?,
        "csv" | "tsv" => {
            let rows = read_delimited(
                &text,
                delimiter.unwrap_or_else(|| delimiter_for(format, &text)),
            )?;
            rows_to_objects(&rows)
        }
        other => {
            return Err(Error::InvalidInput(format!(
                "{other} isn't a data format Filewirl reads."
            )));
        }
    })
}

/// TOML as plain values. Dates become their text; serde would otherwise
/// expose the parser's private wrapper for them.
/// What stops a structured file from being read, and where.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct DataProblem {
    pub message: String,
    /// Counted from 1; 0 when the place isn't known.
    pub line: usize,
    pub column: usize,
}

/// Reads a whole JSON, JSON Lines, YAML, TOML or XML file the way the data
/// tools do. `Ok(None)` means it is valid.
pub fn data_problem(path: &Path) -> Result<Option<DataProblem>, Error> {
    let format = super::detect_format(path)?;
    if !["json", "jsonl", "yaml", "toml", "xml"].contains(&format.as_str()) {
        return Err(Error::InvalidInput("This isn't structured data.".into()));
    }
    let bytes = read_bounded(path)?;
    let text = decode_text(&bytes, None)?;
    Ok(problem_in(&text, &format))
}

fn problem_in(text: &str, format: &str) -> Option<DataProblem> {
    let at = |message: String, line: usize, column: usize| {
        // The position is reported on its own.
        let mut message = message;
        while let Some(from) = message.find(" at line ").or(message.find(" at position ")) {
            let to = message[from..]
                .find(',')
                .map_or(message.len(), |i| from + i);
            message.replace_range(from..to, "");
        }
        Some(DataProblem {
            message: message.trim().to_owned(),
            line,
            column,
        })
    };
    let failure = parse(text.as_bytes(), format).err()?;
    match format {
        "json" => {
            if let Err(e) = serde_json::from_str::<Value>(text) {
                return at(e.to_string(), e.line(), e.column());
            }
        }
        "jsonl" => {
            for (i, l) in text
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim().is_empty())
            {
                if let Err(e) = serde_json::from_str::<Value>(l) {
                    return at(e.to_string(), i + 1, e.column());
                }
            }
        }
        "yaml" => {
            for d in serde_yaml_ng::Deserializer::from_str(text) {
                let read: Result<serde_yaml_ng::Value, _> = serde::Deserialize::deserialize(d);
                if let Err(e) = read {
                    let (line, column) = e.location().map_or((0, 0), |l| (l.line(), l.column()));
                    return at(e.to_string(), line, column);
                }
            }
        }
        "toml" => {
            if let Err(e) = text.parse::<toml::Table>() {
                let (line, column) = e.span().map_or((0, 0), |s| {
                    let before = &text[..text.floor_char_boundary(s.start.min(text.len()))];
                    let start = before.rfind('\n').map_or(0, |i| i + 1);
                    (
                        before.matches('\n').count() + 1,
                        before[start..].chars().count() + 1,
                    )
                });
                return at(e.message().to_owned(), line, column);
            }
        }
        _ => {
            let options = roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            };
            if super::office::check_shape(text).is_ok()
                && let Err(e) = roxmltree::Document::parse_with_options(text, options)
            {
                let pos = e.pos();
                let message = e
                    .to_string()
                    .replace(&format!(" at {}:{}", pos.row, pos.col), "");
                return at(message, pos.row as usize, pos.col as usize);
            }
        }
    }
    at(failure.to_string(), 0, 0)
}

fn from_toml(value: toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(n) => n.into(),
        // JSON has no infinity or NaN, so those stay as written.
        toml::Value::Float(f) => {
            serde_json::Number::from_f64(f).map_or_else(|| f.to_string().into(), Value::Number)
        }
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(a) => Value::Array(a.into_iter().map(from_toml).collect()),
        toml::Value::Table(t) => {
            Value::Object(t.into_iter().map(|(k, v)| (k, from_toml(v))).collect())
        }
    }
}

/// One name per column, so that no column is lost: blank headers and cells
/// past the header are numbered, and repeated names get a suffix.
fn column_names(head: &[String], width: usize) -> Vec<String> {
    let mut used = std::collections::HashSet::new();
    (0..width.max(head.len()))
        .map(|i| {
            let base = match head.get(i) {
                Some(h) if !h.trim().is_empty() => h.clone(),
                _ => format!("column{}", i + 1),
            };
            let mut name = base.clone();
            let mut n = 1;
            while !used.insert(name.clone()) {
                n += 1;
                name = format!("{base}_{n}");
            }
            name
        })
        .collect()
}

/// Every row as a list, for a table whose first row is data, not names.
fn rows_to_arrays(rows: &[Vec<String>]) -> Value {
    Value::Array(
        rows.iter()
            .map(|row| {
                Value::Array(
                    row.iter()
                        .map(|v| match Cell::infer(v) {
                            Cell::Empty => Value::String(String::new()),
                            Cell::Date(..) => Value::String(v.clone()),
                            c => c.json(),
                        })
                        .collect(),
                )
            })
            .collect(),
    )
}

fn rows_to_objects(rows: &[Vec<String>]) -> Value {
    let Some((head, body)) = rows.split_first() else {
        return Value::Array(Vec::new());
    };
    let width = body.iter().map(Vec::len).max().unwrap_or(0);
    let names = column_names(head, width);
    Value::Array(
        body.iter()
            .map(|row| {
                let mut map = Map::new();
                for (i, name) in names.iter().enumerate() {
                    let cell = row.get(i).map(|v| Cell::infer(v)).unwrap_or(Cell::Empty);
                    map.insert(
                        name.clone(),
                        match cell {
                            Cell::Empty => Value::String(String::new()),
                            Cell::Date(..) => Value::String(row[i].clone()),
                            c => c.json(),
                        },
                    );
                }
                Value::Object(map)
            })
            .collect(),
    )
}

/// Rows for a table view: header plus values; nested values become JSON text.
pub(crate) fn table(value: &Value) -> Result<Vec<Vec<Value>>, Error> {
    table_with_header(value).map(|(rows, _)| rows)
}

/// The rows, and whether the first one is a header made from the data's own
/// names (as opposed to a row of data).
pub(crate) fn table_with_header(value: &Value) -> Result<(Vec<Vec<Value>>, bool), Error> {
    let items: Vec<&Value> = match value {
        Value::Array(a) => a.iter().collect(),
        Value::Object(m) => {
            // A single array inside an object, as in {"items": [...]}, is the table.
            let arrays: Vec<&Value> = m.values().filter(|v| v.is_array()).collect();
            if m.len() == 1 && arrays.len() == 1 {
                return table_with_header(arrays[0]);
            }
            return Ok((
                std::iter::once(vec!["key".into(), "value".into()])
                    .chain(
                        m.iter()
                            .map(|(k, v)| vec![Value::String(k.clone()), flat(v)]),
                    )
                    .collect(),
                true,
            ));
        }
        other => return Ok((vec![vec![flat(other)]], false)),
    };
    if items.iter().all(|v| v.is_object()) && !items.is_empty() {
        let mut header: Vec<String> = Vec::new();
        for item in &items {
            for key in item.as_object().unwrap().keys() {
                if !header.contains(key) {
                    header.push(key.clone());
                }
            }
        }
        let mut rows = vec![
            header
                .iter()
                .map(|h| Value::String(h.clone()))
                .collect::<Vec<_>>(),
        ];
        for item in items {
            let obj = item.as_object().unwrap();
            rows.push(
                header
                    .iter()
                    .map(|h| obj.get(h).map(flat).unwrap_or(Value::Null))
                    .collect(),
            );
        }
        return Ok((rows, true));
    }
    Ok((
        items
            .into_iter()
            .map(|v| match v {
                Value::Array(cells) => cells.iter().map(flat).collect(),
                other => vec![flat(other)],
            })
            .collect(),
        false,
    ))
}

fn flat(v: &Value) -> Value {
    match v {
        Value::Array(_) | Value::Object(_) => Value::String(v.to_string()),
        other => other.clone(),
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

// XML -------------------------------------------------------------------------

fn xml_to_value(text: &str) -> Result<Value, Error> {
    let doc = super::office::parse(text)?;
    let root = doc.root_element();
    let mut map = Map::new();
    map.insert(root.tag_name().name().to_string(), element_value(root));
    Ok(Value::Object(map))
}

fn element_value(node: roxmltree::Node) -> Value {
    let attributes: Vec<_> = node.attributes().collect();
    let children: Vec<_> = node
        .children()
        .filter(roxmltree::Node::is_element)
        .collect();
    let text: String = node
        .children()
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect();
    if attributes.is_empty() && children.is_empty() {
        return Value::String(text.trim().to_string());
    }
    let mut map = Map::new();
    for a in attributes {
        map.insert(
            format!("@{}", a.name()),
            Value::String(a.value().to_string()),
        );
    }
    for child in children {
        let name = child.tag_name().name().to_string();
        let value = element_value(child);
        match map.get_mut(&name) {
            Some(Value::Array(list)) => list.push(value),
            Some(existing) => {
                let first = existing.take();
                *existing = Value::Array(vec![first, value]);
            }
            None => {
                map.insert(name, value);
            }
        }
    }
    if !text.trim().is_empty() {
        map.insert("#text".into(), Value::String(text.trim().to_string()));
    }
    Value::Object(map)
}

fn xml_name(key: &str) -> String {
    let mut out: String = key
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || !out.chars().next().unwrap().is_alphabetic() && !out.starts_with('_') {
        out.insert(0, '_');
    }
    if out.to_ascii_lowercase().starts_with("xml") {
        out.insert(0, '_');
    }
    out
}

fn write_element(out: &mut String, name: &str, value: &Value, depth: usize, pretty: bool) {
    let pad = if pretty {
        "  ".repeat(depth)
    } else {
        String::new()
    };
    let nl = if pretty { "\n" } else { "" };
    let name = xml_name(name);
    match value {
        Value::Array(items) => {
            for item in items {
                write_element(out, &name, item, depth, pretty);
            }
        }
        Value::Object(map) => {
            out.push_str(&format!("{pad}<{name}"));
            for (k, v) in map.iter().filter(|(k, _)| k.starts_with('@')) {
                out.push_str(&format!(
                    " {}=\"{}\"",
                    xml_name(&k[1..]),
                    super::doc::escape_xml(&text_of(v))
                ));
            }
            let children: Vec<_> = map
                .iter()
                .filter(|(k, _)| !k.starts_with('@') && *k != "#text")
                .collect();
            let text = map.get("#text").map(text_of);
            if children.is_empty() && text.as_deref().unwrap_or("").is_empty() {
                out.push_str(&format!("/>{nl}"));
                return;
            }
            out.push('>');
            if let Some(t) = text {
                out.push_str(&super::doc::escape_xml(&t));
            }
            if !children.is_empty() {
                out.push_str(nl);
                for (k, v) in children {
                    write_element(out, k, v, depth + 1, pretty);
                }
                out.push_str(&pad);
            }
            out.push_str(&format!("</{name}>{nl}"));
        }
        other => {
            let t = text_of(other);
            if t.is_empty() {
                out.push_str(&format!("{pad}<{name}/>{nl}"));
            } else {
                out.push_str(&format!(
                    "{pad}<{name}>{}</{name}>{nl}",
                    super::doc::escape_xml(&t)
                ));
            }
        }
    }
}

fn value_to_xml(value: &Value, pretty: bool) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    match value {
        Value::Object(m) if m.len() == 1 && !m.values().next().unwrap().is_array() => {
            let (k, v) = m.iter().next().unwrap();
            write_element(&mut out, k, v, 0, pretty);
        }
        Value::Array(items) => {
            let mut wrapper = Map::new();
            wrapper.insert("item".into(), Value::Array(items.clone()));
            write_element(&mut out, "items", &Value::Object(wrapper), 0, pretty);
        }
        other => write_element(&mut out, "root", other, 0, pretty),
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

// Writers -----------------------------------------------------------------------

/// TOML integers are 64-bit signed; a larger one would be written and then
/// fail to read back.
fn too_big_for_toml(value: &Value) -> bool {
    match value {
        Value::Number(n) => n.as_u64().is_some_and(|u| u > i64::MAX as u64),
        Value::Array(items) => items.iter().any(too_big_for_toml),
        Value::Object(map) => map.values().any(too_big_for_toml),
        _ => false,
    }
}

fn strip_nulls(v: &Value, removed: &mut usize) -> Value {
    match v {
        Value::Object(m) => {
            let mut out = serde_json::Map::new();
            for (k, v) in m {
                if v.is_null() {
                    *removed += 1;
                } else {
                    out.insert(k.clone(), strip_nulls(v, removed));
                }
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(
            a.iter()
                .map(|v| {
                    if v.is_null() {
                        *removed += 1;
                        Value::String(String::new())
                    } else {
                        strip_nulls(v, removed)
                    }
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

fn indent_json(value: &Value, indent: usize) -> Result<String, Error> {
    let pad = vec![b' '; indent];
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&pad);
    let mut ser = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(value, &mut ser).map_err(|_| Error::InvalidOutput)?;
    out.push(b'\n');
    String::from_utf8(out).map_err(|_| Error::InvalidOutput)
}

pub(crate) fn serialize(
    value: &Value,
    to: &str,
    pretty: bool,
    indent: usize,
    notices: &mut Vec<String>,
) -> Result<Vec<u8>, Error> {
    Ok(match to {
        "json" => {
            if pretty {
                indent_json(value, indent)?.into_bytes()
            } else {
                serde_json::to_vec(value).map_err(|_| Error::InvalidOutput)?
            }
        }
        "jsonl" => {
            let items: Vec<&Value> = match value {
                Value::Array(a) => a.iter().collect(),
                other => vec![other],
            };
            let mut out = String::new();
            for item in items {
                out.push_str(&serde_json::to_string(item).map_err(|_| Error::InvalidOutput)?);
                out.push('\n');
            }
            out.into_bytes()
        }
        "yaml" => serde_yaml_ng::to_string(value)
            .map_err(|e| Error::InvalidOptions(format!("This data can't be written as YAML: {e}")))?
            .into_bytes(),
        "toml" => {
            let mut removed = 0;
            let clean = strip_nulls(value, &mut removed);
            if removed > 0 {
                notices.push(format!(
                    "TOML has no empty value, so {removed} empty values were left out."
                ));
            }
            if too_big_for_toml(&clean) {
                return Err(Error::InvalidOptions(
                    "TOML can't hold whole numbers beyond about ±9.2 quintillion, and this data has one. JSON, YAML and XML keep it exactly."
                        .into(),
                ));
            }
            let table = match clean {
                Value::Object(_) => clean,
                other => {
                    notices.push(
                        "TOML files start with named values, so the data was placed under “items”."
                            .into(),
                    );
                    let mut m = Map::new();
                    m.insert("items".into(), other);
                    Value::Object(m)
                }
            };
            let text = if pretty {
                toml::to_string_pretty(&table)
            } else {
                toml::to_string(&table)
            };
            text.map_err(|e| {
                Error::InvalidOptions(format!("This data can't be written as TOML: {e}"))
            })?
            .into_bytes()
        }
        "xml" => value_to_xml(value, pretty).into_bytes(),
        "csv" | "tsv" => {
            let rows = table(value)?;
            let mut w = csv::WriterBuilder::new()
                .delimiter(if to == "tsv" { b'\t' } else { b',' })
                .flexible(true)
                .from_writer(Vec::new());
            for row in rows {
                w.write_record(row.iter().map(text_of))
                    .map_err(|_| Error::InvalidOutput)?;
            }
            w.into_inner().map_err(|_| Error::InvalidOutput)?
        }
        _ => {
            return Err(Error::InvalidOptions(format!(
                "Data can't be saved as {to} here."
            )));
        }
    })
}

fn check(bytes: &[u8], to: &str) -> Result<(), Error> {
    match to {
        "json" | "jsonl" | "yaml" | "toml" | "xml" => parse(bytes, to)
            .map(|_| ())
            .map_err(|_| Error::InvalidOutput),
        _ => Ok(()),
    }
}

fn read_value(path: &Path, delimiter: Option<u8>) -> Result<(Value, String), Error> {
    let format = detect_format(path)?;
    if !READS.contains(&format.as_str()) {
        return Err(Error::InvalidInput(format!(
            "{} isn't JSON, YAML, TOML, XML or CSV.",
            display_name(path)
        )));
    }
    Ok((
        parse_with(&read_bounded(path)?, &format, delimiter)?,
        format,
    ))
}

pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let pretty = ctx.options().pretty.unwrap_or(true);
    let indent = ctx.options().indent.unwrap_or(2).clamp(1, 8) as usize;
    let total = ctx.inputs().len();
    let read_delimiter = super::sheet::ReadSettings::from_options(ctx.options())?.delimiter;
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", i, total);
        let (mut value, from) = read_value(input, read_delimiter)?;
        if matches!(from.as_str(), "csv" | "tsv") && ctx.options().header == Some(false) {
            // The first row is data, so keep it rather than turning it into names.
            let text = decode_text(&read_bounded(input)?, None)?;
            value = rows_to_arrays(&read_delimited(
                &text,
                read_delimiter.unwrap_or_else(|| delimiter_for(&from, &text)),
            )?);
        }
        if matches!(from.as_str(), "json" | "jsonl")
            && reformat::has_long_numbers(&decode_text(&read_bounded(input)?, None)?)
        {
            done.notices.push(format!(
                "{}: very long numbers were rounded to about 17 digits.",
                display_name(input)
            ));
        }
        let name = if total == 1 {
            ctx.options().name.clone()
        } else {
            None
        };
        let bytes = match to.as_str() {
            "xlsx" | "html" | "md" => {
                let rows = table(&value)?;
                let sheet = Sheet {
                    name: stem(input),
                    rows: rows
                        .iter()
                        .map(|r| {
                            r.iter()
                                .map(|v| match v {
                                    Value::Null => Cell::Empty,
                                    Value::Bool(b) => Cell::Bool(*b),
                                    Value::Number(n) => super::sheet::number_cell(n),
                                    other => Cell::Text(text_of(other)),
                                })
                                .collect()
                        })
                        .collect(),
                };
                if to == "xlsx" {
                    super::sheet::write_xlsx(&[sheet])?
                } else {
                    let doc = super::doc::Doc {
                        title: Some(stem(input)),
                        blocks: vec![super::doc::Block::Table(
                            sheet
                                .rows
                                .iter()
                                .map(|r| r.iter().map(Cell::text).collect())
                                .collect(),
                        )],
                        ..Default::default()
                    };
                    super::document::render_doc(&doc, &to, ctx, &mut done.notices)?
                }
            }
            "csv" | "tsv" => {
                // `delimiter` picks the separator and `header: false` leaves out
                // the column names that were made from the data's own keys.
                let delim = chosen_delimiter(ctx, if to == "tsv" { b'\t' } else { b',' })?;
                let (mut rows, has_header) = table_with_header(&value)?;
                if has_header && ctx.options().header == Some(false) {
                    rows.remove(0);
                }
                let mut w = csv::WriterBuilder::new()
                    .delimiter(delim)
                    .flexible(true)
                    .from_writer(Vec::new());
                for row in rows {
                    w.write_record(row.iter().map(text_of))
                        .map_err(|_| Error::InvalidOutput)?;
                }
                w.into_inner().map_err(|_| Error::InvalidOutput)?
            }
            _ => serialize(&value, &to, pretty, indent, &mut done.notices)?,
        };
        check(&bytes, &to)?;
        ctx.publish(done, &bytes, input, &to, name.as_deref())?;
    }
    ctx.step("converting", total, total);
    Ok(())
}

/// Pretty-print or minify in the same format.
pub(crate) fn format(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let pretty = ctx.options().pretty.unwrap_or(true);
    let indent = ctx.options().indent.unwrap_or(2).clamp(1, 8) as usize;
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Formatting", index, total);
        let format = detect_format(input)?;
        let text = match format.as_str() {
            "json" | "jsonl" | "yaml" | "toml" | "xml" => decode_text(&read_bounded(input)?, None)?,
            "csv" | "tsv" => {
                return Err(Error::InvalidInput("Use Clean up CSV for tables.".into()));
            }
            _ => {
                return Err(Error::InvalidInput(format!(
                    "{} isn't JSON, YAML, TOML or XML.",
                    display_name(input)
                )));
            }
        };
        let result = match format.as_str() {
            "json" => reformat::json(&text, pretty, indent)?,
            // One value per line is the format, so each line is only tightened.
            "jsonl" => {
                let mut out = String::new();
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    out.push_str(&reformat::json(line, false, indent)?);
                    out.push('\n');
                }
                out
            }
            "xml" => reformat::xml(&text, pretty, indent)?,
            _ => {
                if text.lines().any(|l| l.trim_start().starts_with('#')) {
                    done.notices.push(format!(
                        "{}: comments aren't kept when {} is reformatted.",
                        display_name(input),
                        format.to_uppercase()
                    ));
                }
                if format == "yaml" {
                    reformat_yaml(&text)?
                } else {
                    let table: toml::Table = text.parse().map_err(|e| invalid("TOML", e))?;
                    if pretty {
                        toml::to_string_pretty(&table)
                    } else {
                        toml::to_string(&table)
                    }
                    .map_err(|e| invalid("TOML", e))?
                }
            }
        };
        let suffix = if pretty { "formatted" } else { "minified" };
        let name = ctx.name_or(format!("{} {suffix}", stem(input)));
        ctx.publish(done, result.as_bytes(), input, &format, Some(&name))?;
    }
    Ok(())
}

/// Each document of a YAML stream stays its own document.
fn reformat_yaml(text: &str) -> Result<String, Error> {
    let documents = serde_yaml_ng::Deserializer::from_str(text)
        .map(|d| {
            let value: serde_yaml_ng::Value =
                serde::Deserialize::deserialize(d).map_err(|e| invalid("YAML", e))?;
            serde_yaml_ng::to_string(&value).map_err(|e| invalid("YAML", e))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(documents.join("---\n"))
}

/// Rows, the delimiter, and whether the file began with the UTF-8 mark that
/// Excel needs to show non-English text correctly.
fn read_table(path: &Path) -> Result<(Vec<Vec<String>>, u8, bool), Error> {
    let format = detect_format(path)?;
    if !matches!(format.as_str(), "csv" | "tsv" | "txt") {
        return Err(Error::InvalidInput(format!(
            "{} isn't a CSV or TSV file.",
            display_name(path)
        )));
    }
    let bytes = read_bounded(path)?;
    let marked = bytes.starts_with(BOM);
    let text = decode_text(&bytes, None)?;
    let delim = delimiter_for(&format, &text);
    Ok((read_delimited(&text, delim)?, delim, marked))
}

const BOM: &[u8] = b"\xEF\xBB\xBF";

fn write_table(rows: &[Vec<String>], delim: u8, marked: bool) -> Result<Vec<u8>, Error> {
    let start = if marked { BOM.to_vec() } else { Vec::new() };
    let mut w = csv::WriterBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_writer(start);
    for row in rows {
        w.write_record(row).map_err(|_| Error::InvalidOutput)?;
    }
    w.into_inner().map_err(|_| Error::InvalidOutput)
}

/// The delimiter to write: the chosen one, else the one the chosen format
/// calls for, keeping a CSV's own delimiter such as a semicolon.
fn chosen_delimiter(ctx: &Context, fallback: u8) -> Result<u8, Error> {
    match ctx.options().delimiter.as_deref() {
        None => Ok(match ctx.target().as_deref() {
            Some("tsv") => b'\t',
            Some("csv") if fallback == b'\t' => b',',
            _ => fallback,
        }),
        Some("\\t" | "tab") => Ok(b'\t'),
        Some(d) if d.len() == 1 && d.is_ascii() && d != "\"" && d != "\n" => Ok(d.as_bytes()[0]),
        Some(_) => Err(Error::InvalidOptions(
            "Choose a one-character delimiter.".into(),
        )),
    }
}

/// Append tables; columns are matched by header name when the first row names them.
pub(crate) fn csv_merge(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let header = ctx.options().header.unwrap_or(true);
    // A column is its name and which of the same-named columns it is.
    let mut columns: Vec<(String, usize)> = Vec::new();
    let mut tables = Vec::new();
    let (mut delim, mut marked) = (b',', false);
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        let (rows, d, bom) = read_table(input)?;
        if i == 0 {
            delim = d;
        }
        marked |= bom;
        if rows.is_empty() {
            done.notices.push(format!(
                "{} has no rows, so nothing came from it.",
                display_name(input)
            ));
            continue;
        }
        tables.push(rows);
    }
    if tables.is_empty() {
        return Err(Error::InvalidInput(
            "The chosen files have no rows to merge.".into(),
        ));
    }
    let used = tables.len();
    let mut out: Vec<Vec<String>> = Vec::new();
    if header {
        let mut bodies = Vec::new();
        for rows in &tables {
            let Some((head, body)) = rows.split_first() else {
                continue;
            };
            let width = rows.iter().map(Vec::len).max().unwrap_or(0);
            let mut seen = std::collections::HashMap::new();
            let index: Vec<usize> = (0..width)
                .map(|j| {
                    let name = head.get(j).cloned().unwrap_or_default();
                    let nth = seen.entry(name.clone()).or_insert(0usize);
                    let key = (name, *nth);
                    *nth += 1;
                    columns.iter().position(|c| *c == key).unwrap_or_else(|| {
                        columns.push(key);
                        columns.len() - 1
                    })
                })
                .collect();
            bodies.push((index, body));
        }
        out.push(columns.iter().map(|(name, _)| name.clone()).collect());
        for (index, body) in bodies {
            for row in body {
                let mut aligned = vec![String::new(); columns.len()];
                for (value, &col) in row.iter().zip(&index) {
                    aligned[col] = value.clone();
                }
                out.push(aligned);
            }
        }
    } else {
        out = tables.into_iter().flatten().collect();
    }
    let delim = chosen_delimiter(ctx, delim)?;
    let bytes = write_table(&out, delim, marked)?;
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| "Merged".into());
    let ext = if delim == b'\t' { "tsv" } else { "csv" };
    ctx.publish(done, &bytes, &ctx.inputs()[0], ext, Some(&name))?;
    let count = out.len().saturating_sub(usize::from(header));
    done.notices.push(format!(
        "{count} row{} from {used} file{}.",
        if count == 1 { "" } else { "s" },
        if used == 1 { "" } else { "s" }
    ));
    Ok(())
}

/// Split a table into parts of N rows, repeating the header in each.
pub(crate) fn csv_split(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let per = ctx.options().rows_per_file.unwrap_or(1000);
    if per == 0 || per > 100_000_000 {
        return Err(Error::InvalidOptions(
            "Choose between 1 and 100,000,000 rows per file.".into(),
        ));
    }
    let header = ctx.options().header.unwrap_or(true);
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", index, total);
        let (rows, delim, marked) = read_table(input)?;
        let (head, body) = if header && !rows.is_empty() {
            (Some(&rows[0]), &rows[1..])
        } else {
            (None, &rows[..])
        };
        if body.is_empty() {
            return Err(Error::InvalidInput(format!(
                "{} has no rows to split.",
                display_name(input)
            )));
        }
        let parts = body.len().div_ceil(per as usize);
        if parts > 10_000 {
            return Err(Error::InvalidOptions(
                "That would make more than 10,000 files. Choose more rows per file.".into(),
            ));
        }
        let stage = ctx.stage_directory(input)?;
        let width = parts.to_string().len().max(3);
        let ext = super::extension(input);
        let ext = if ext.is_empty() {
            "csv".to_string()
        } else {
            ext
        };
        for (n, chunk) in body.chunks(per as usize).enumerate() {
            ctx.cancel.check()?;
            let mut part: Vec<Vec<String>> = Vec::new();
            if let Some(h) = head {
                part.push(h.clone());
            }
            part.extend(chunk.iter().cloned());
            std::fs::write(
                stage
                    .path()
                    .join(format!("{} {:0width$}.{ext}", stem(input), n + 1)),
                write_table(&part, delim, marked)?,
            )?;
        }
        let folder = ctx.name_or(format!("{} parts", stem(input)));
        ctx.publish_directory(done, stage, input, &folder)?;
    }
    ctx.step("converting", total, total);
    Ok(())
}

/// Trim values, remove empty and repeated rows, change the delimiter.
pub(crate) fn csv_clean(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let trim = ctx.options().trim.unwrap_or(true);
    let dedupe = ctx.options().dedupe.unwrap_or(true);
    let drop_empty = ctx.options().drop_empty.unwrap_or(true);
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", index, total);
        let (rows, delim, marked) = read_table(input)?;
        let before = rows.len();
        if before == 0 {
            return Err(Error::InvalidInput(format!(
                "{} has no rows to clean.",
                display_name(input)
            )));
        }
        let mut seen = std::collections::HashSet::new();
        let (mut empty, mut repeated) = (0, 0);
        let mut out = Vec::new();
        for mut row in rows {
            if trim {
                row.iter_mut().for_each(|v| *v = v.trim().to_string());
            }
            if drop_empty && row.iter().all(|v| v.trim().is_empty()) {
                empty += 1;
                continue;
            }
            if dedupe && !seen.insert(row.clone()) {
                repeated += 1;
                continue;
            }
            out.push(row);
        }
        let delim = chosen_delimiter(ctx, delim)?;
        let bytes = write_table(&out, delim, marked)?;
        let ext = if delim == b'\t' { "tsv" } else { "csv" };
        ctx.publish(
            done,
            &bytes,
            input,
            ext,
            Some(&ctx.name_or(format!("{} cleaned", stem(input)))),
        )?;
        done.notices.push(format!(
            "{}: kept {} of {before} rows; removed {repeated} repeated and {empty} empty.",
            display_name(input),
            out.len()
        ));
    }
    ctx.step("converting", total, total);
    Ok(())
}

/// Re-save text as UTF-8 with the chosen line endings.
pub(crate) fn text_encoding(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", index, total);
        let bytes = read_bounded(input)?;
        if bytes.contains(&0) && encoding_rs::Encoding::for_bom(&bytes).is_none() {
            return Err(Error::InvalidInput(format!(
                "{} looks like a binary file, not text.",
                display_name(input)
            )));
        }
        let text = decode_text(&bytes, ctx.options().encoding.as_deref())?;
        let text = match ctx.options().line_endings.as_deref() {
            None | Some("keep") => text,
            Some("lf") => text.replace("\r\n", "\n").replace('\r', "\n"),
            Some("crlf") => text
                .replace("\r\n", "\n")
                .replace('\r', "\n")
                .replace('\n', "\r\n"),
            Some(_) => {
                return Err(Error::InvalidOptions(
                    "Choose LF, CRLF or keep for line endings.".into(),
                ));
            }
        };
        let ext = super::extension(input);
        let ext = if ext.is_empty() {
            "txt".to_string()
        } else {
            ext
        };
        ctx.publish(
            done,
            text.as_bytes(),
            input,
            &ext,
            Some(&ctx.name_or(format!("{} UTF-8", stem(input)))),
        )?;
    }
    ctx.step("converting", total, total);
    Ok(())
}

const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Encode any file as Base64 text, or decode Base64 (including data: URLs).
pub(crate) fn base64(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    use base64::Engine;
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", index, total);
        let ext = super::extension(input);
        let decode =
            matches!(ext.as_str(), "b64" | "base64") || ctx.target().is_some_and(|t| t != "txt");
        if decode {
            let bytes = read_bounded(input)?;
            let text = decode_text(&bytes, None)?;
            let payload = text.trim();
            let payload = payload.split_once(";base64,").map_or(payload, |(_, p)| p);
            let clean: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
            let data = BASE64
                .decode(clean.as_bytes())
                .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(clean.as_bytes()))
                .or_else(|_| {
                    base64::engine::general_purpose::STANDARD_NO_PAD
                        .decode(clean.trim_end_matches('=').as_bytes())
                })
                .map_err(|_| {
                    Error::InvalidInput(format!("{} isn't valid Base64.", display_name(input)))
                })?;
            // `decoded` asks for decoding with the type detected from the data.
            let out_ext = ctx
                .target()
                .filter(|t| t != "txt" && t != "decoded")
                .unwrap_or_else(|| {
                    let sniffed = super::sniff(&data[..data.len().min(512)], "");
                    if sniffed.is_empty() {
                        "bin".into()
                    } else {
                        sniffed
                    }
                });
            let name = stem(input);
            let name = name
                .strip_suffix(".base64")
                .or_else(|| name.strip_suffix(".b64"))
                .unwrap_or(&name)
                .to_string();
            ctx.publish(
                done,
                &data,
                input,
                &out_ext,
                Some(&ctx.name_or(format!("{name} decoded"))),
            )?;
        } else {
            // Encoding streams in blocks of a multiple of three bytes, so the
            // output needs no padding until the end, memory stays flat and a
            // cancel is noticed between blocks.
            use std::io::{Read, Write};
            let mut file = crate::open_regular(input)?;
            let len = file.metadata()?.len();
            if len > super::max_in_memory() {
                return Err(Error::InvalidInput(format!(
                    "{} is larger than {} MB, the limit for this tool.",
                    display_name(input),
                    super::max_in_memory() / 1024 / 1024
                )));
            }
            let mut stage = ctx.stage(input)?;
            let mut block = vec![0u8; 3 * 1024 * 1024];
            let mut text = String::new();
            loop {
                ctx.cancel.check()?;
                let mut filled = 0;
                while filled < block.len() {
                    let n = file.read(&mut block[filled..])?;
                    if n == 0 {
                        break;
                    }
                    filled += n;
                }
                if filled == 0 {
                    break;
                }
                text.clear();
                BASE64.encode_string(&block[..filled], &mut text);
                stage.write_all(text.as_bytes())?;
                if filled < block.len() {
                    break;
                }
            }
            stage.write_all(b"\n")?;
            ctx.publish_stage(
                done,
                stage,
                input,
                "txt",
                Some(&ctx.name_or(format!("{}.base64", display_name(input)))),
            )?;
        }
    }
    ctx.step("converting", total, total);
    Ok(())
}

pub(crate) fn inspect(path: &Path, format: &str, report: &mut FileReport) -> Result<(), Error> {
    let value = parse(&read_bounded(path)?, format)?;
    match &value {
        Value::Array(a) => {
            report.details.push(("Records".into(), a.len().to_string()));
            if let Some(Value::Object(first)) = a.first() {
                report
                    .details
                    .push(("Fields".into(), first.len().to_string()));
                report.items = first.keys().take(200).cloned().collect();
            }
        }
        Value::Object(m) => {
            report
                .details
                .push(("Top-level keys".into(), m.len().to_string()));
            report.items = m.keys().take(200).cloned().collect();
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    fn opts(to: &str) -> FileToolOptions {
        FileToolOptions {
            to: Some(to.into()),
            ..Default::default()
        }
    }
    #[test]
    fn converts_between_every_data_format_keeping_order() {
        let dir = tempfile::tempdir().unwrap();
        let json = write(
            dir.path(),
            "people.json",
            br#"[{"name":"Ada","age":36,"tags":["math"]},{"name":"Alan","age":41,"tags":[]}]"#,
        );
        for to in [
            "jsonl", "yaml", "toml", "xml", "csv", "tsv", "xlsx", "html", "md", "json",
        ] {
            let done = run(&request("data-convert", vec![json.clone()], opts(to))).unwrap();
            assert!(done.outputs[0].path.extension().unwrap() == to, "{to}");
        }
        let yaml = dir.path().join("people.yaml");
        let back = parse(&std::fs::read(&yaml).unwrap(), "yaml").unwrap();
        assert_eq!(back[0]["name"], "Ada");
        assert_eq!(back[1]["age"], 41);
        let csv = std::fs::read_to_string(dir.path().join("people.csv")).unwrap();
        assert_eq!(csv.lines().next().unwrap(), "name,age,tags");
        let toml_text = std::fs::read_to_string(dir.path().join("people.toml")).unwrap();
        assert!(toml_text.contains("[[items]]"));
        let xml = std::fs::read_to_string(dir.path().join("people.xml")).unwrap();
        let xv = parse(xml.as_bytes(), "xml").unwrap();
        assert_eq!(xv["items"]["item"][0]["name"], "Ada");
        // CSV back to JSON types numbers.
        let from_csv = run(&request(
            "data-convert",
            vec![dir.path().join("people.csv")],
            FileToolOptions {
                to: Some("json".into()),
                name: Some("again".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let v: Value =
            serde_json::from_slice(&std::fs::read(&from_csv.outputs[0].path).unwrap()).unwrap();
        assert_eq!(v[0]["age"], 36);
    }
    #[test]
    fn xml_nested_far_deeper_than_real_files_is_refused_not_a_stack_overflow() {
        // Tens of thousands of levels used to abort the process.
        let deep = format!("{}{}", "<a>".repeat(60_000), "</a>".repeat(60_000));
        assert!(parse(deep.as_bytes(), "xml").is_err());
        assert!(super::reformat::xml(&deep, true, 2).is_err());
        let fine = format!("{}x{}", "<a>".repeat(100), "</a>".repeat(100));
        assert!(super::reformat::xml(&fine, true, 2).is_ok());
    }
    #[test]
    fn problems_name_their_line_and_column() {
        let place = |text: &str, format: &str| {
            problem_in(text, format).map(|p| {
                assert!(
                    !p.message.is_empty() && !p.message.contains(" at line "),
                    "{p:?}"
                );
                (p.line, p.column)
            })
        };
        assert_eq!(place("{\"a\": 1}", "json"), None);
        assert_eq!(place("{\n  \"a\": 1,\n}", "json"), Some((3, 1)));
        assert_eq!(place("{\"a\":1}\n\n{oops}\n", "jsonl"), Some((3, 2)));
        assert_eq!(place("a = 1\nb = = 2\n", "toml").unwrap().0, 2);
        let labelled = parse(b"a: !Ref x\nb: !!str 1\nc: [!x {d: !y 2}]\n", "yaml").unwrap();
        assert_eq!(
            labelled,
            serde_json::json!({"a": "x", "b": "1", "c": [{"d": 2}]})
        );
        assert_eq!(place("a: 1\nb: [1, 2\nc: 3\n", "yaml").unwrap().0, 3);
        assert_eq!(place("<a>\n  <b></c>\n</a>", "xml").unwrap().0, 2);
        for (text, format) in [("a: 1", "yaml"), ("a = 1", "toml"), ("<a/>", "xml")] {
            assert_eq!(place(text, format), None);
        }
    }
    #[test]
    fn xml_with_a_document_type_is_read_but_cannot_expand_without_end() {
        let read = |text: &str| parse(text.as_bytes(), "xml");
        assert_eq!(
            read(r#"<!DOCTYPE r [<!ENTITY n "v1">]><r><i>&n;</i></r>"#).unwrap(),
            serde_json::json!({"r": {"i": "v1"}})
        );
        assert_eq!(
            read(r#"<!DOCTYPE plist PUBLIC "-//A//DTD 1.0//EN" "http://example.invalid/a.dtd"><plist><b>1</b></plist>"#)
                .unwrap(),
            serde_json::json!({"plist": {"b": "1"}})
        );
        // One long shortcut used many times, shortcuts in shortcuts, a file
        // from the disk, and elements hidden from the depth check.
        let long = format!(
            r#"<!DOCTYPE r [<!ENTITY n "{}">]><r>{}</r>"#,
            "x".repeat(100_000),
            "&n;".repeat(100_000)
        );
        let laughs = format!(
            r#"<!DOCTYPE r [<!ENTITY a "{}"><!ENTITY b "{}">]><r>{}</r>"#,
            "x".repeat(10_000),
            "&a;".repeat(200),
            "&b;".repeat(1000)
        );
        let file = r#"<!DOCTYPE r [<!ENTITY n SYSTEM "file:///etc/hosts">]><r>&n;</r>"#.to_string();
        let hidden = format!(
            r#"<!DOCTYPE r [<!ENTITY n "{}{}">]><r>&n;</r>"#,
            "<a>".repeat(100_000),
            "</a>".repeat(100_000)
        );
        for text in [long, laughs, file, hidden] {
            assert!(read(&text).is_err(), "{}", &text[..40]);
        }
    }
    #[test]
    fn xml_attributes_and_repeats_round_trip() {
        let v = parse(
            br#"<lib name="x"><book id="1">A</book><book id="2">B</book></lib>"#,
            "xml",
        )
        .unwrap();
        assert_eq!(v["lib"]["@name"], "x");
        assert_eq!(v["lib"]["book"][1]["#text"], "B");
        let xml = value_to_xml(&v, true);
        assert_eq!(parse(xml.as_bytes(), "xml").unwrap(), v);
        assert!(
            parse(
                b"<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///etc/passwd\">]><x>&e;</x>",
                "xml"
            )
            .is_err()
        );
    }
    #[test]
    fn csv_merge_split_clean() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.csv", b"id,name\n1,Ada\n2,Alan\n");
        let b = write(dir.path(), "b.csv", b"name,id,city\nGrace,3,NYC\n");
        let merged = run(&request(
            "csv-merge",
            vec![a.clone(), b.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&merged.outputs[0].path).unwrap(),
            "id,name,city\n1,Ada,\n2,Alan,\n3,Grace,NYC\n"
        );
        let split = run(&request(
            "csv-split",
            vec![merged.outputs[0].path.clone()],
            FileToolOptions {
                rows_per_file: Some(2),
                ..Default::default()
            },
        ))
        .unwrap();
        let folder = &split.outputs[0].path;
        let mut names: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, vec!["Merged 001.csv", "Merged 002.csv"]);
        assert_eq!(
            std::fs::read_to_string(folder.join("Merged 002.csv")).unwrap(),
            "id,name,city\n3,Grace,NYC\n"
        );
        let messy = write(dir.path(), "m.csv", b"a,b\n 1 , x \n1,x\n,\n2,y\n");
        let clean = run(&request(
            "csv-clean",
            vec![messy],
            FileToolOptions {
                delimiter: Some(";".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&clean.outputs[0].path).unwrap(),
            "a;b\n1;x\n2;y\n"
        );
    }
    #[test]
    fn empty_tables_are_refused_or_reported() {
        let dir = tempfile::tempdir().unwrap();
        let empty = write(dir.path(), "empty.csv", b"");
        let full = write(dir.path(), "full.csv", b"a\n1\n");
        for tool in ["csv-merge", "csv-clean"] {
            let error = run(&request(tool, vec![empty.clone()], Default::default())).unwrap_err();
            assert!(error.to_string().contains("no rows"), "{tool}: {error}");
        }
        let merged = run(&request("csv-merge", vec![full, empty], Default::default())).unwrap();
        assert_eq!(
            merged.notices,
            [
                "empty.csv has no rows, so nothing came from it.",
                "1 row from 1 file."
            ]
        );
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            3,
            "only the one merge wrote a file"
        );
    }

    #[test]
    fn base64_encoding_streams_across_block_boundaries() {
        use base64::Engine;
        let dir = tempfile::tempdir().unwrap();
        // Larger than two blocks and not a multiple of three, so padding falls
        // at the very end and a block boundary lands mid-file.
        let data: Vec<u8> = (0..7_340_033u32).map(|i| (i * 31 % 251) as u8).collect();
        let file = write(dir.path(), "big.bin", &data);
        let done = run(&request("base64", vec![file], FileToolOptions::default())).unwrap();
        let text = std::fs::read_to_string(&done.outputs[0].path).unwrap();
        assert_eq!(text, format!("{}\n", BASE64.encode(&data)));
        // An empty file still gives a valid, non-empty output.
        let empty = write(dir.path(), "none.bin", b"");
        let done = run(&request("base64", vec![empty], FileToolOptions::default())).unwrap();
        assert_eq!(
            std::fs::read_to_string(&done.outputs[0].path).unwrap(),
            "\n"
        );
    }

    #[test]
    fn encoding_and_base64() {
        let dir = tempfile::tempdir().unwrap();
        let latin = write(dir.path(), "old.txt", b"caf\xe9\r\nna\xefve");
        let done = run(&request(
            "text-encoding",
            vec![latin],
            FileToolOptions {
                line_endings: Some("lf".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&done.outputs[0].path).unwrap(),
            "café\nnaïve"
        );
        let png = write(dir.path(), "dot.png", b"\x89PNG\r\n\x1a\nrest");
        let enc = run(&request(
            "base64",
            vec![png.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert!(enc.outputs[0].path.ends_with("dot.png.base64.txt"));
        let b64 = write(
            dir.path(),
            "dot.b64",
            &std::fs::read(&enc.outputs[0].path).unwrap(),
        );
        let dec = run(&request("base64", vec![b64], FileToolOptions::default())).unwrap();
        assert!(dec.outputs[0].path.ends_with("dot decoded.png"));
        assert_eq!(
            std::fs::read(&dec.outputs[0].path).unwrap(),
            std::fs::read(&png).unwrap()
        );
    }
    #[test]
    fn a_whole_number_toml_cannot_hold_is_named_not_called_a_failed_validation() {
        let mut notices = Vec::new();
        let value: Value =
            serde_json::from_str(r#"{"big":12345678901234567890,"small":1}"#).unwrap();
        let error = serialize(&value, "toml", true, 2, &mut notices)
            .unwrap_err()
            .to_string();
        assert!(error.contains("whole numbers"), "{error}");
        let fits: Value = serde_json::from_str(r#"{"big":9223372036854775807}"#).unwrap();
        assert!(serialize(&fits, "toml", true, 2, &mut notices).is_ok());
        // JSON keeps it exactly.
        assert!(serialize(&value, "json", true, 2, &mut notices).is_ok());
    }

    #[test]
    fn data_convert_honours_the_delimiter_and_header_settings_it_accepts() {
        let dir = tempfile::tempdir().unwrap();
        let json = write(
            dir.path(),
            "rows.json",
            br#"[{"a":1,"b":"x"},{"a":2,"b":"y"}]"#,
        );
        let go = |to: &str, name: &str, delimiter: Option<&str>, header: Option<bool>| {
            let done = run(&request(
                "data-convert",
                vec![json.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    name: Some(name.into()),
                    delimiter: delimiter.map(Into::into),
                    header,
                    ..Default::default()
                },
            ))
            .unwrap();
            std::fs::read_to_string(&done.outputs[0].path).unwrap()
        };
        assert_eq!(go("csv", "plain", None, None), "a,b\n1,x\n2,y\n");
        assert_eq!(go("csv", "semi", Some(";"), None), "a;b\n1;x\n2;y\n");
        assert_eq!(go("csv", "tabbed", Some("tab"), None), "a\tb\n1\tx\n2\ty\n");
        assert_eq!(go("csv", "bare", None, Some(false)), "1,x\n2,y\n");
        assert_eq!(go("tsv", "tsv", None, None), "a\tb\n1\tx\n2\ty\n");
        assert!(
            run(&request(
                "data-convert",
                vec![json.clone()],
                FileToolOptions {
                    to: Some("csv".into()),
                    delimiter: Some("ab".into()),
                    ..Default::default()
                },
            ))
            .is_err()
        );
        // Reading: with no header row the first row stays data.
        let csv = write(dir.path(), "plain-rows.csv", b"1,x\n2,y\n");
        let done = run(&request(
            "data-convert",
            vec![csv],
            FileToolOptions {
                to: Some("json".into()),
                pretty: Some(false),
                header: Some(false),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&done.outputs[0].path).unwrap(),
            r#"[[1,"x"],[2,"y"]]"#
        );
        // Reading: an explicit input delimiter beats the guess.
        let piped = write(dir.path(), "piped.csv", b"a|b\n1|2\n");
        let go_in = |delim: Option<&str>| {
            let done = run(&request(
                "data-convert",
                vec![piped.clone()],
                FileToolOptions {
                    to: Some("json".into()),
                    pretty: Some(false),
                    input_delimiter: delim.map(Into::into),
                    ..Default::default()
                },
            ))
            .unwrap();
            std::fs::read_to_string(&done.outputs[0].path).unwrap()
        };
        assert_eq!(go_in(Some("|")), r#"[{"a":1,"b":2}]"#);
        assert_eq!(go_in(Some(",")), r#"[{"a|b":"1|2"}]"#);
    }

    #[test]
    fn toml_dates_and_order_survive() {
        let dir = tempfile::tempdir().unwrap();
        let source = "zeta = 1\nwhen = 1979-05-27T07:32:00Z\nalpha = 2\n";
        let file = write(dir.path(), "a.toml", source.as_bytes());
        let done = run(&request(
            "data-format",
            vec![file.clone()],
            Default::default(),
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&done.outputs[0].path).unwrap(),
            source
        );
        let json = run(&request(
            "data-convert",
            vec![file],
            FileToolOptions {
                to: Some("json".into()),
                pretty: Some(false),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&json.outputs[0].path).unwrap(),
            r#"{"zeta":1,"when":"1979-05-27T07:32:00Z","alpha":2}"#
        );
    }

    #[test]
    fn repeated_and_unnamed_columns_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(
            dir.path(),
            "a.csv",
            b"\xef\xbb\xbfname,name\nfirst,second,extra\n",
        );
        let b = write(dir.path(), "b.csv", b"name,name\nthird,fourth\n");
        let json = run(&request(
            "data-convert",
            vec![a.clone()],
            FileToolOptions {
                to: Some("json".into()),
                pretty: Some(false),
                ..Default::default()
            },
        ))
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&json.outputs[0].path).unwrap(),
            r#"[{"name":"first","name_2":"second","column3":"extra"}]"#
        );
        let merged = run(&request("csv-merge", vec![a, b], Default::default())).unwrap();
        assert_eq!(
            std::fs::read_to_string(&merged.outputs[0].path).unwrap(),
            "\u{feff}name,name,\nfirst,second,extra\nthird,fourth,\n"
        );
    }
}
