//! Spreadsheets: Excel (XLSX, XLSM, XLSB, XLS) and OpenDocument (ODS) read with
//! calamine; CSV, TSV and JSON tables read directly; XLSX written with
//! rust_xlsxwriter. Values keep their types: numbers stay numbers, dates
//! stay dates, and long digit strings such as IDs stay text.
use super::doc::{Block, Doc, Span};
use super::{
    Context, FileReport, FileToolCompleted, detect_format, display_name, read_bounded, stem,
};
use crate::Error;
use calamine::{Data, Reader};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use std::{io::Cursor, path::Path};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
    /// Year, month, day, hour, minute, second; time-only values have year 0.
    Date(u16, u8, u8, u8, u8, u8),
}
impl Cell {
    pub fn text(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(t) => t.clone(),
            Cell::Number(n) => format_number(*n),
            Cell::Bool(b) => {
                if *b {
                    "TRUE".into()
                } else {
                    "FALSE".into()
                }
            }
            Cell::Date(y, mo, d, h, mi, s) => {
                if *y == 0 {
                    format!("{h:02}:{mi:02}:{s:02}")
                } else if (*h, *mi, *s) == (0, 0, 0) {
                    format!("{y:04}-{mo:02}-{d:02}")
                } else {
                    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
                }
            }
        }
    }
    /// Typed value from delimited text.
    pub fn infer(raw: &str) -> Cell {
        let t = raw.trim();
        if t.is_empty() {
            return Cell::Empty;
        }
        if let Some(n) = parse_plain_number(t) {
            return Cell::Number(n);
        }
        match t.to_ascii_lowercase().as_str() {
            "true" => return Cell::Bool(true),
            "false" => return Cell::Bool(false),
            _ => {}
        }
        if let Some(date) = parse_iso_date(t) {
            return date;
        }
        Cell::Text(raw.to_string())
    }
    pub fn json(&self) -> serde_json::Value {
        match self {
            Cell::Empty => serde_json::Value::Null,
            Cell::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    serde_json::Value::from(*n as i64)
                } else {
                    serde_json::Number::from_f64(*n).map_or(serde_json::Value::Null, Into::into)
                }
            }
            Cell::Bool(b) => (*b).into(),
            other => other.text().into(),
        }
    }
}

/// A number only when the text is unmistakably one. Identifiers stay text:
/// leading zeros (`007`), a leading plus (`+14155551234`), values of more than
/// 15 digits, and bare exponents (`1E3` is a product code, `1.5E+10` is a number).
fn parse_plain_number(t: &str) -> Option<f64> {
    let body = t.strip_prefix('-').unwrap_or(t);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (mantissa, None),
    };
    let digits_only = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    if !digits_only(int) || frac.is_some_and(|f| !digits_only(f)) {
        return None;
    }
    if int.len() > 1 && int.starts_with('0') {
        return None;
    }
    if int.len() + frac.map_or(0, str::len) > 15 {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if frac.is_none() || !digits_only(e) {
            return None;
        }
    }
    t.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn format_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    // Fifteen significant digits, as spreadsheets show, so that 0.1 + 0.2
    // reads 0.3 and tiny values keep their digits.
    let rounded: f64 = format!("{n:.14e}").parse().unwrap_or(n);
    if rounded != 0.0 && !(1e-9..1e21).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        format!("{rounded}")
    }
}

fn parse_iso_date(t: &str) -> Option<Cell> {
    let b = t.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: u16 = t.get(0..4)?.parse().ok()?;
    let m: u8 = t.get(5..7)?.parse().ok()?;
    let d: u8 = t.get(8..10)?.parse().ok()?;
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let days = match m {
        2 => 28 + u8::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&m) || !(1..=days).contains(&d) || y < 1900 {
        return None;
    }
    let (mut h, mut mi, mut s) = (0, 0, 0);
    if b.len() > 10 {
        if !(b[10] == b' ' || b[10] == b'T') || !(b.len() == 16 || b.len() >= 19) || b[13] != b':' {
            return None;
        }
        h = t.get(11..13)?.parse().ok()?;
        mi = t.get(14..16)?.parse().ok()?;
        if b.len() >= 19 {
            if b[16] != b':' {
                return None;
            }
            s = t.get(17..19)?.parse().ok()?;
        }
        // A fraction of a second is only dropped when it is zero.
        if b.len() > 19 && !(b[19] == b'.' && t[20..].bytes().all(|b| b == b'0')) {
            return None;
        }
        if h > 23 || mi > 59 || s > 59 {
            return None;
        }
    }
    Some(Cell::Date(y, m, d, h, mi, s))
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
}

fn excel_error(e: &calamine::CellErrorType) -> &'static str {
    use calamine::CellErrorType::*;
    match e {
        Div0 => "#DIV/0!",
        NA => "#N/A",
        Name => "#NAME?",
        Null => "#NULL!",
        Num => "#NUM!",
        Ref => "#REF!",
        Value => "#VALUE!",
        _ => "#ERROR!",
    }
}

fn from_data(d: &Data) -> Cell {
    match d {
        Data::Empty => Cell::Empty,
        Data::Int(i) => Cell::Number(*i as f64),
        Data::Float(f) => Cell::Number(*f),
        Data::String(s) => Cell::Text(s.clone()),
        Data::Bool(b) => Cell::Bool(*b),
        Data::DateTime(dt) => {
            let (y, mo, d, h, mi, s, _) = dt.to_ymd_hms_milli();
            if dt.is_duration() && dt.as_f64().abs() >= 1.0 {
                // Elapsed time past a day, such as 30:00:00.
                let total = (dt.as_f64() * 86_400.0).round() as i64;
                let sign = if total < 0 { "-" } else { "" };
                let t = total.unsigned_abs();
                Cell::Text(format!(
                    "{sign}{}:{:02}:{:02}",
                    t / 3600,
                    t / 60 % 60,
                    t % 60
                ))
            } else if dt.is_duration() || dt.as_f64() < 1.0 {
                Cell::Date(0, 0, 0, h, mi, s)
            } else {
                Cell::Date(y, mo, d, h, mi, s)
            }
        }
        Data::DateTimeIso(s) => parse_iso_date(s).unwrap_or_else(|| Cell::Text(s.clone())),
        Data::DurationIso(s) => Cell::Text(s.clone()),
        Data::Error(e) => Cell::Text(excel_error(e).into()),
    }
}

/// Excel lets a table name its separator on a line of its own, `sep=;`. Gives
/// that separator and where the table itself starts.
fn separator_line(text: &str) -> Option<(u8, usize)> {
    let line = text.lines().next()?;
    let quoted = line.trim_matches('"');
    match quoted
        .get(..4)?
        .eq_ignore_ascii_case("sep=")
        .then(|| &quoted.as_bytes()[4..])?
    {
        [mark] if mark.is_ascii_punctuation() || *mark == b'\t' => {
            Some((*mark, (line.len() + 1).min(text.len())))
        }
        _ => None,
    }
}

pub(crate) fn delimiter_for(format: &str, sample: &str) -> u8 {
    if let Some((mark, _)) = separator_line(sample) {
        return mark;
    }
    if format == "tsv" {
        return b'\t';
    }
    // Count candidate separators in the first records, outside quotes.
    let candidates = *b",;\t|";
    let mut records: Vec<[usize; 4]> = Vec::new();
    let mut current = [0usize; 4];
    let (mut quoted, mut empty) = (false, true);
    for b in sample.bytes() {
        if b == b'"' {
            quoted = !quoted;
            empty = false;
        } else if !quoted && b == b'\n' {
            if !empty {
                records.push(current);
                if records.len() == 5 {
                    break;
                }
            }
            current = [0; 4];
            empty = true;
        } else if b != b'\r' {
            empty = false;
            if !quoted && let Some(i) = candidates.iter().position(|c| *c == b) {
                current[i] += 1;
            }
        }
    }
    if !empty && records.len() < 5 {
        records.push(current);
    }
    let mut best = (b',', 0usize);
    for (i, d) in candidates.into_iter().enumerate() {
        let first = records.first().map_or(0, |r| r[i]);
        let consistent = records.iter().all(|r| r[i] == first);
        let score = first * if consistent { 2 } else { 1 };
        if score > best.1 {
            best = (d, score);
        }
    }
    best.0
}

pub(crate) fn read_delimited(text: &str, delimiter: u8) -> Result<Vec<Vec<String>>, Error> {
    let text = &text[separator_line(text).map_or(0, |(_, start)| start)..];
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for record in reader.records() {
        let record =
            record.map_err(|e| Error::InvalidInput(format!("This table can't be read: {e}")))?;
        rows.push(record.iter().map(str::to_owned).collect());
    }
    Ok(rows)
}

/// How delimited text is read. Spreadsheets and structured data ignore it.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReadSettings {
    pub encoding: Option<String>,
    pub delimiter: Option<u8>,
}
impl ReadSettings {
    pub fn from_options(o: &super::FileToolOptions) -> Result<Self, Error> {
        let delimiter = match o.input_delimiter.as_deref() {
            None | Some("" | "auto") => None,
            Some("tab" | "\\t") => Some(b'\t'),
            Some(d)
                if d.len() == 1
                    && d.is_ascii()
                    && d != "\""
                    && !d.as_bytes()[0].is_ascii_control() =>
            {
                Some(d.as_bytes()[0])
            }
            Some(_) => {
                return Err(Error::InvalidOptions(
                    "Choose a one-character delimiter, or Automatic.".into(),
                ));
            }
        };
        Ok(Self {
            encoding: o.encoding.clone().filter(|e| !e.is_empty() && e != "auto"),
            delimiter,
        })
    }
}

/// What reading a file produced: its tables, anything the person should know
/// about how faithfully they were read, and the delimiter that was used.
pub(crate) struct Table {
    pub sheets: Vec<Sheet>,
    pub notices: Vec<String>,
    pub delimiter: Option<u8>,
}

/// True when a quoted field is opened and never closed, which makes the rest of
/// the file read as one cell.
pub(crate) fn has_unclosed_quote(text: &str, delimiter: u8) -> bool {
    let b = text.as_bytes();
    let (mut in_quotes, mut at_start, mut i) = (false, true, 0);
    while i < b.len() {
        let c = b[i];
        if in_quotes {
            if c == b'"' {
                if b.get(i + 1) == Some(&b'"') {
                    i += 1;
                } else {
                    in_quotes = false;
                    at_start = false;
                }
            }
        } else if c == b'"' && at_start {
            in_quotes = true;
            at_start = false;
        } else {
            at_start = c == delimiter || c == b'\n' || c == b'\r';
        }
        i += 1;
    }
    in_quotes
}

/// Every worksheet in a spreadsheet, or the one table in CSV, TSV or JSON.
pub(crate) fn read_sheets(path: &Path) -> Result<Vec<Sheet>, Error> {
    Ok(read_table(path, &ReadSettings::default())?.sheets)
}

pub(crate) fn read_table(path: &Path, settings: &ReadSettings) -> Result<Table, Error> {
    let format = detect_format(path)?;
    let bytes = read_bounded(path)?;
    let mut notices = Vec::new();
    let mut delimiter = None;
    let sheets = match format.as_str() {
        "csv" | "tsv" | "txt" => {
            let text = super::decode_text(&bytes, settings.encoding.as_deref())?;
            let used = settings
                .delimiter
                .unwrap_or_else(|| delimiter_for(&format, &text));
            delimiter = Some(used);
            if has_unclosed_quote(&text, used) {
                notices.push(format!(
                    "{}: a quote mark is never closed, so the rows after it were read as one cell. Check the delimiter and quoting.",
                    display_name(path)
                ));
            }
            let rows = read_delimited(&text, used)?;
            vec![Sheet {
                name: stem(path),
                rows: rows
                    .iter()
                    .map(|r| r.iter().map(|v| Cell::infer(v)).collect())
                    .collect(),
            }]
        }
        "json" | "jsonl" | "yaml" | "toml" | "xml" => {
            let value = super::data::parse(&bytes, &format)?;
            vec![Sheet {
                name: stem(path),
                rows: super::data::table(&value)?
                    .into_iter()
                    .map(|r| r.into_iter().map(|v| json_cell(&v)).collect())
                    .collect(),
            }]
        }
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => {
            let mut book = super::workbook::open(&bytes).map_err(|e| match e {
                Error::InvalidInput(m) => {
                    Error::InvalidInput(format!("{}: {m}", display_name(path)))
                }
                other => other,
            })?;
            let mut sheets = Vec::new();
            let mut formulas = 0usize;
            for name in book.sheet_names() {
                let range = book.worksheet_range(&name).map_err(|e| {
                    Error::InvalidInput(format!("The sheet “{name}” can't be read: {e}"))
                })?;
                formulas += super::workbook::formulas(&mut book, &name);
                // Keep the sheet's own top-left offset so cells stay in place.
                let (top, left) = range
                    .start()
                    .map(|(r, c)| (r as usize, c as usize))
                    .unwrap_or((0, 0));
                let mut rows: Vec<Vec<Cell>> = vec![Vec::new(); top];
                for row in range.rows() {
                    let mut cells = vec![Cell::Empty; left];
                    cells.extend(row.iter().map(from_data));
                    while matches!(cells.last(), Some(Cell::Empty)) {
                        cells.pop();
                    }
                    rows.push(cells);
                }
                while rows.last().is_some_and(Vec::is_empty) {
                    rows.pop();
                }
                sheets.push(Sheet { name, rows });
            }
            if let Ok(package) = super::office::Package::open(bytes.clone()) {
                let names = package.names();
                let mut parts = super::doc::left_out_of(&names);
                if names.iter().any(|name| name.starts_with("Pictures/")) {
                    parts.insert(super::doc::LeftOut::Pictures);
                }
                notices.extend(
                    super::doc::left_out_notice(&parts)
                        .map(|notice| format!("{}: {notice}", display_name(path))),
                );
            }
            if formulas > 0 {
                notices.push(if formulas == 1 {
                    format!(
                        "{}: 1 formula was saved as its last calculated value.",
                        display_name(path)
                    )
                } else {
                    format!(
                        "{}: {formulas} formulas were saved as their last calculated values.",
                        display_name(path)
                    )
                });
            }
            sheets
        }
        other => {
            return Err(Error::InvalidInput(format!(
                "{} ({other}) isn't a spreadsheet or table Filewirl can read.",
                display_name(path)
            )));
        }
    };
    if sheets.iter().all(|s| s.rows.is_empty()) {
        notices.push(format!("{} has no data.", display_name(path)));
    }
    Ok(Table {
        sheets,
        notices,
        delimiter,
    })
}

/// A JSON number as a cell; whole numbers past what a spreadsheet can hold
/// exactly (identifiers, mostly) stay as text.
pub(crate) fn number_cell(n: &serde_json::Number) -> Cell {
    let exact = 1i64 << 53;
    let too_big = n
        .as_i64()
        .map_or(n.as_u64().is_some(), |i| !(-exact..=exact).contains(&i));
    match n.as_f64() {
        Some(f) if !too_big => Cell::Number(f),
        _ => Cell::Text(n.to_string()),
    }
}

fn json_cell(v: &serde_json::Value) -> Cell {
    match v {
        serde_json::Value::Null => Cell::Empty,
        serde_json::Value::Bool(b) => Cell::Bool(*b),
        serde_json::Value::Number(n) => number_cell(n),
        serde_json::Value::String(s) => parse_iso_date(s).unwrap_or_else(|| Cell::Text(s.clone())),
        other => Cell::Text(other.to_string()),
    }
}

fn chosen(sheets: Vec<Sheet>, wanted: Option<&str>) -> Result<Vec<Sheet>, Error> {
    match wanted {
        None => Ok(sheets),
        Some(name) => {
            let found: Vec<Sheet> = sheets.into_iter().filter(|s| s.name == name).collect();
            if found.is_empty() {
                Err(Error::InvalidOptions(format!(
                    "There's no sheet named “{name}”."
                )))
            } else {
                Ok(found)
            }
        }
    }
}

pub(crate) fn as_doc(path: &Path) -> Result<Doc, Error> {
    let sheets = read_sheets(path)?;
    let mut doc = Doc {
        title: Some(stem(path)),
        ..Doc::default()
    };
    let many = sheets.len() > 1;
    for sheet in sheets {
        if many {
            doc.blocks
                .push(Block::Heading(2, vec![Span::plain(&sheet.name)]));
        }
        let rows: Vec<Vec<String>> = sheet
            .rows
            .iter()
            .map(|r| r.iter().map(Cell::text).collect())
            .collect();
        if !rows.is_empty() {
            doc.blocks.push(Block::Table(rows));
        }
    }
    Ok(doc)
}

/// Excel's limit on one cell; longer text can't be kept.
const CELL_LIMIT: usize = 32_767;

pub(crate) fn write_xlsx(sheets: &[Sheet]) -> Result<Vec<u8>, Error> {
    if sheets.iter().flat_map(|s| s.rows.iter().flatten()).any(
        |c| matches!(c, Cell::Text(t) if t.len() > CELL_LIMIT && t.chars().count() > CELL_LIMIT),
    ) {
        return Err(Error::InvalidInput(
            "A cell holds more than 32,767 characters, which is more than Excel allows. Choose CSV or JSON instead."
                .into(),
        ));
    }
    let xerr = |e: rust_xlsxwriter::XlsxError| {
        Error::InvalidOptions(format!("The workbook can't be written: {e}"))
    };
    let mut book = Workbook::new();
    let bold = Format::new().set_bold();
    let date = Format::new().set_num_format("yyyy-mm-dd");
    let datetime = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    let time = Format::new().set_num_format("hh:mm:ss");
    let mut used = std::collections::HashSet::new();
    for sheet in sheets {
        let ws = book.add_worksheet();
        ws.set_name(unique_sheet_name(&sheet.name, &mut used))
            .map_err(xerr)?;
        if sheet.rows.len() > 1_048_576 {
            return Err(Error::InvalidInput(
                "Excel sheets hold at most 1,048,576 rows.".into(),
            ));
        }
        for (r, row) in sheet.rows.iter().enumerate() {
            if row.len() > 16_384 {
                return Err(Error::InvalidInput(
                    "Excel sheets hold at most 16,384 columns.".into(),
                ));
            }
            let header = r == 0
                && sheet.rows.len() > 1
                && row.iter().all(|c| matches!(c, Cell::Text(_) | Cell::Empty));
            for (c, cell) in row.iter().enumerate() {
                let (r, c) = (r as u32, c as u16);
                match cell {
                    Cell::Empty => {}
                    Cell::Text(t) => {
                        if header {
                            ws.write_string_with_format(r, c, t, &bold).map_err(xerr)?;
                        } else {
                            ws.write_string(r, c, t).map_err(xerr)?;
                        }
                    }
                    Cell::Number(n) => {
                        ws.write_number(r, c, *n).map_err(xerr)?;
                    }
                    Cell::Bool(b) => {
                        ws.write_boolean(r, c, *b).map_err(xerr)?;
                    }
                    Cell::Date(y, mo, d, h, mi, s) => {
                        let (value, format) = if *y == 0 {
                            (
                                ExcelDateTime::from_hms(*h as u16, *mi, *s as f64).map_err(xerr)?,
                                &time,
                            )
                        } else {
                            let base = ExcelDateTime::from_ymd(*y, *mo, *d).map_err(xerr)?;
                            if (*h, *mi, *s) == (0, 0, 0) {
                                (base, &date)
                            } else {
                                (
                                    base.and_hms(*h as u16, *mi, *s as f64).map_err(xerr)?,
                                    &datetime,
                                )
                            }
                        };
                        ws.write_datetime_with_format(r, c, &value, format)
                            .map_err(xerr)?;
                    }
                }
            }
        }
        if sheet.rows.len() > 1 {
            ws.set_freeze_panes(1, 0).map_err(xerr)?;
        }
        if sheet.rows.len() <= 10_000 {
            ws.autofit();
        }
    }
    if sheets.is_empty() {
        book.add_worksheet();
    }
    book.save_to_buffer().map_err(xerr)
}

fn unique_sheet_name(name: &str, used: &mut std::collections::HashSet<String>) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut base = fit_sheet_name(&clean, 31);
    if base.is_empty() {
        base = "Sheet".into();
    }
    let mut candidate = base.clone();
    let mut n = 1;
    while !used.insert(candidate.to_lowercase()) {
        n += 1;
        let suffix = format!(" ({n})");
        candidate = format!("{}{suffix}", fit_sheet_name(&base, 31 - suffix.len()));
    }
    candidate
}

/// Excel counts a sheet name in UTF-16 units, so an emoji takes two, and
/// refuses an apostrophe at either end, including one left there by cutting.
fn fit_sheet_name(name: &str, limit: usize) -> String {
    let edge = |c: char| c == '\'' || c.is_whitespace();
    let mut units = 0;
    name.trim_matches(edge)
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= limit
        })
        .collect::<String>()
        .trim_end_matches(edge)
        .to_string()
}

fn delimited(sheet: &Sheet, delimiter: u8) -> Result<Vec<u8>, Error> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_writer(Vec::new());
    for row in &sheet.rows {
        writer
            .write_record(row.iter().map(Cell::text))
            .map_err(|e| Error::InvalidOptions(e.to_string()))?;
    }
    writer
        .into_inner()
        .map_err(|e| Error::InvalidOptions(e.to_string()))
}

/// Rows of text written as delimited text, with no reformatting of values.
pub(crate) fn delimited_text(rows: &[Vec<String>], delimiter: u8) -> Result<Vec<u8>, Error> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_writer(Vec::new());
    for row in rows {
        writer
            .write_record(row)
            .map_err(|e| Error::InvalidOptions(e.to_string()))?;
    }
    writer
        .into_inner()
        .map_err(|e| Error::InvalidOptions(e.to_string()))
}

pub(crate) fn json(sheets: &[Sheet], header: bool) -> serde_json::Value {
    let table = |sheet: &Sheet| -> serde_json::Value {
        if header && !sheet.rows.is_empty() {
            let width = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
            let mut seen = std::collections::HashSet::new();
            let names: Vec<String> = (0..width)
                .map(|i| {
                    let t = sheet.rows[0].get(i).map(Cell::text).unwrap_or_default();
                    let base = if t.trim().is_empty() {
                        format!("column{}", i + 1)
                    } else {
                        t
                    };
                    // Repeated headers would overwrite each other's values.
                    let mut name = base.clone();
                    let mut n = 1;
                    while !seen.insert(name.clone()) {
                        n += 1;
                        name = format!("{base} ({n})");
                    }
                    name
                })
                .collect();
            sheet.rows[1..]
                .iter()
                .map(|row| {
                    let mut map = serde_json::Map::new();
                    for (i, name) in names.iter().enumerate() {
                        map.insert(
                            name.clone(),
                            row.get(i).map_or(serde_json::Value::Null, Cell::json),
                        );
                    }
                    serde_json::Value::Object(map)
                })
                .collect()
        } else {
            sheet
                .rows
                .iter()
                .map(|r| r.iter().map(Cell::json).collect::<serde_json::Value>())
                .collect()
        }
    };
    if sheets.len() == 1 {
        table(&sheets[0])
    } else {
        let mut map = serde_json::Map::new();
        for sheet in sheets {
            map.insert(sheet.name.clone(), table(sheet));
        }
        serde_json::Value::Object(map)
    }
}

pub(crate) const WRITES: &[&str] = &[
    "xlsx", "csv", "tsv", "json", "html", "md", "pdf", "docx", "odt", "txt",
];

pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let header = ctx.options().header.unwrap_or(true);
    let settings = ReadSettings::from_options(ctx.options())?;
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", i, total);
        let table = read_table(input, &settings)?;
        done.notices.extend(table.notices);
        let sheets = chosen(table.sheets, ctx.options().sheet.as_deref())?;
        let name = if total == 1 {
            ctx.options().name.clone()
        } else {
            None
        };
        match to.as_str() {
            "csv" | "tsv" => {
                let delim = match (&to[..], ctx.options().delimiter.as_deref()) {
                    (_, Some(d)) if d.len() == 1 && d.is_ascii() => d.as_bytes()[0],
                    (_, Some("\\t" | "tab")) => b'\t',
                    (_, Some(_)) => {
                        return Err(Error::InvalidOptions(
                            "Choose a one-character delimiter.".into(),
                        ));
                    }
                    ("tsv", None) => b'\t',
                    _ => b',',
                };
                if sheets.len() == 1 {
                    // Delimited text keeps its values exactly as written
                    // (`1.50` stays `1.50`); only workbooks are typed.
                    let bytes =
                        if matches!(super::detect_format(input)?.as_str(), "csv" | "tsv" | "txt") {
                            let raw = super::table_edit::read_text_table(input, &settings, None)?;
                            raw.marked(delimited_text(&raw.rows, delim)?)
                        } else {
                            delimited(&sheets[0], delim)?
                        };
                    ctx.publish(done, &bytes, input, &to, name.as_deref())?;
                } else {
                    let stage = ctx.stage_directory(input)?;
                    let mut used = std::collections::HashSet::new();
                    for sheet in &sheets {
                        let file = crate::naming::portable_stem(&unique_sheet_name(
                            &sheet.name,
                            &mut used,
                        ));
                        std::fs::write(
                            stage.path().join(format!("{file}.{to}")),
                            delimited(sheet, delim)?,
                        )?;
                    }
                    let folder = name.unwrap_or_else(|| format!("{} sheets", stem(input)));
                    ctx.publish_directory(done, stage, input, &folder)?;
                }
            }
            "xlsx" => {
                let bytes = write_xlsx(&sheets)?;
                calamine::open_workbook_auto_from_rs(Cursor::new(bytes.clone()))
                    .map_err(|_| Error::InvalidOutput)?;
                ctx.publish(done, &bytes, input, "xlsx", name.as_deref())?;
            }
            "json" => {
                for sheet in sheets.iter().filter(|s| header && s.rows.len() == 1) {
                    done.notices.push(format!(
                        "“{}” has one row. It was read as the column names, so its list is empty.",
                        sheet.name
                    ));
                }
                let value = json(&sheets, header);
                let bytes = serde_json::to_vec_pretty(&value).map_err(|_| Error::InvalidOutput)?;
                ctx.publish(done, &bytes, input, "json", name.as_deref())?;
            }
            _ => {
                let mut doc = Doc {
                    title: Some(stem(input)),
                    ..Doc::default()
                };
                for sheet in &sheets {
                    if sheets.len() > 1 {
                        doc.blocks
                            .push(Block::Heading(2, vec![Span::plain(&sheet.name)]));
                    }
                    doc.blocks.push(Block::Table(
                        sheet
                            .rows
                            .iter()
                            .map(|r| r.iter().map(Cell::text).collect())
                            .collect(),
                    ));
                }
                let bytes = super::document::render_doc(&doc, &to, ctx, &mut done.notices)?;
                ctx.publish(done, &bytes, input, &to, name.as_deref())?;
            }
        }
    }
    ctx.step("converting", total, total);
    Ok(())
}

/// Every input table becomes a worksheet of one new workbook.
pub(crate) fn merge(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let mut all = Vec::new();
    let settings = ReadSettings::from_options(ctx.options())?;
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("reading", i, total);
        let table = read_table(input, &settings)?;
        done.notices.extend(table.notices);
        let sheets = table.sheets;
        let many = sheets.len() > 1;
        for mut sheet in sheets {
            sheet.name = if many {
                format!("{} {}", stem(input), sheet.name)
            } else {
                stem(input)
            };
            all.push(sheet);
        }
    }
    let bytes = write_xlsx(&all)?;
    calamine::open_workbook_auto_from_rs(Cursor::new(bytes.clone()))
        .map_err(|_| Error::InvalidOutput)?;
    let first = &ctx.inputs()[0];
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| "Combined workbook".into());
    ctx.publish(done, &bytes, first, "xlsx", Some(&name))?;
    ctx.step("reading", total, total);
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TablePreview {
    /// Every sheet in the file.
    pub sheets: Vec<String>,
    /// The sheet shown.
    pub sheet: String,
    /// The row the window starts at, counted from 0.
    #[serde(default)]
    pub first_row: usize,
    /// The rows of the requested window, as text.
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub total_columns: usize,
    /// The delimiter used for delimited text: `,` `;` `|` or `tab`.
    pub delimiter: Option<String>,
    pub notices: Vec<String>,
    /// Cells holding the searched text, as row and column from 0, in reading
    /// order. Only the first are listed; `match_count` counts them all.
    #[serde(default)]
    pub matches: Vec<(usize, usize)>,
    #[serde(default)]
    pub match_count: usize,
    #[serde(default)]
    pub column: Option<ColumnFacts>,
}

/// What to show of a table.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableView {
    #[serde(default)]
    pub first_row: usize,
    pub max_rows: usize,
    pub max_columns: usize,
    /// Text to look for in every cell, in any letter case.
    #[serde(default)]
    pub find: Option<String>,
    /// A column, from 0, to add up.
    #[serde(default)]
    pub column: Option<usize>,
    /// The first row names the columns, so it isn't one of the values.
    #[serde(default)]
    pub header: bool,
}

/// One column in figures.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ColumnFacts {
    pub index: usize,
    pub filled: usize,
    pub empty: usize,
    /// Different values, letter case counted.
    pub distinct: usize,
    /// How many values are numbers; the sums below cover only those.
    pub numbers: usize,
    pub sum: f64,
    pub least: Option<f64>,
    pub greatest: Option<f64>,
}

const MATCHES_LISTED: usize = 2000;

/// The parts of a preview that come from the rows themselves.
fn look<T>(rows: &[Vec<T>], view: &TableView, text: impl Fn(&T) -> String) -> TablePreview {
    let window = rows
        .iter()
        .skip(view.first_row)
        .take(view.max_rows)
        .map(|r| r.iter().take(view.max_columns).map(&text).collect())
        .collect();
    let (mut matches, mut match_count) = (Vec::new(), 0);
    if let Some(find) = view.find.as_deref().map(str::to_lowercase)
        && !find.is_empty()
    {
        for (r, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if text(cell).to_lowercase().contains(&find) {
                    match_count += 1;
                    if matches.len() < MATCHES_LISTED {
                        matches.push((r, c));
                    }
                }
            }
        }
    }
    let column = view.column.map(|index| {
        let mut facts = ColumnFacts {
            index,
            ..Default::default()
        };
        let mut seen = std::collections::HashSet::new();
        for row in rows.iter().skip(usize::from(view.header)) {
            let value = row.get(index).map(&text).unwrap_or_default();
            let value = value.trim();
            if value.is_empty() {
                facts.empty += 1;
                continue;
            }
            facts.filled += 1;
            // `f64` also reads words such as "inf" and "nan".
            if value.contains(|c: char| c.is_ascii_digit())
                && let Ok(n) = value.parse::<f64>()
                && n.is_finite()
            {
                facts.numbers += 1;
                facts.sum += n;
                facts.least = Some(facts.least.map_or(n, |m| m.min(n)));
                facts.greatest = Some(facts.greatest.map_or(n, |m| m.max(n)));
            }
            seen.insert(value.to_owned());
        }
        facts.distinct = seen.len();
        facts
    });
    TablePreview {
        sheets: Vec::new(),
        sheet: String::new(),
        first_row: view.first_row,
        rows: window,
        total_rows: rows.len(),
        total_columns: rows.iter().map(Vec::len).max().unwrap_or(0),
        delimiter: None,
        notices: Vec::new(),
        matches,
        match_count,
        column,
    }
}

/// Part of a table as the chosen settings would read it, without
/// writing anything. Uses the same reader as the conversions.
pub fn table_preview(
    path: &Path,
    options: &super::FileToolOptions,
    view: &TableView,
) -> Result<TablePreview, Error> {
    let settings = ReadSettings::from_options(options)?;
    // Delimited text is shown as written (`1.50`, not `1.5`), exactly what the
    // table editor reads and saves.
    if matches!(super::detect_format(path)?.as_str(), "csv" | "tsv" | "txt") {
        let source = super::table_edit::read_text_table(path, &settings, None)?;
        let name = super::stem(path);
        if options.sheet.as_deref().is_some_and(|w| w != name) {
            return Err(Error::InvalidOptions(format!(
                "There's no sheet named “{}”.",
                options.sheet.as_deref().unwrap_or_default()
            )));
        }
        return Ok(TablePreview {
            sheets: vec![name.clone()],
            sheet: name,
            delimiter: source.delimiter.map(|d| {
                if d == b'\t' {
                    "tab".into()
                } else {
                    (d as char).to_string()
                }
            }),
            notices: source.notices,
            ..look(&source.rows, view, String::clone)
        });
    }
    let table = read_table(path, &settings)?;
    let names: Vec<String> = table.sheets.iter().map(|s| s.name.clone()).collect();
    let shown = chosen(table.sheets, options.sheet.as_deref())?;
    let sheet = shown
        .into_iter()
        .next()
        .ok_or_else(|| Error::InvalidInput(format!("{} has no sheets.", display_name(path))))?;
    Ok(TablePreview {
        sheet: sheet.name.clone(),
        sheets: names,
        delimiter: table.delimiter.map(|d| {
            if d == b'\t' {
                "tab".into()
            } else {
                (d as char).to_string()
            }
        }),
        notices: table.notices,
        ..look(&sheet.rows, view, Cell::text)
    })
}

pub(crate) fn inspect(path: &Path, report: &mut FileReport) -> Result<(), Error> {
    let sheets = read_sheets(path)?;
    report
        .details
        .push(("Sheets".into(), sheets.len().to_string()));
    for sheet in &sheets {
        let cols = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
        report.items.push(format!(
            "{} · {} rows × {} columns",
            sheet.name,
            sheet.rows.len(),
            cols
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    #[test]
    fn sheet_names_fit_excels_utf16_limit() {
        let mut used = std::collections::HashSet::new();
        let long = format!("{}😀 tail", "a".repeat(30));
        assert_eq!(unique_sheet_name(&long, &mut used), "a".repeat(30));
        let emoji = "😀".repeat(20);
        assert_eq!(unique_sheet_name(&emoji, &mut used), "😀".repeat(15));
        assert_eq!(
            unique_sheet_name(&emoji, &mut used),
            format!("{} (2)", "😀".repeat(13))
        );
        let quoted = format!("{}'s", "b".repeat(30));
        assert_eq!(unique_sheet_name(&quoted, &mut used), "b".repeat(30));
        let mut book = rust_xlsxwriter::Workbook::new();
        for name in &used {
            book.add_worksheet().set_name(name).unwrap();
        }
    }
    #[test]
    fn inference_keeps_ids_and_dates() {
        assert_eq!(Cell::infer("42"), Cell::Number(42.0));
        assert_eq!(Cell::infer("-3.5e2"), Cell::Number(-350.0));
        assert_eq!(Cell::infer("007"), Cell::Text("007".into()));
        assert_eq!(
            Cell::infer("1234567890123456789"),
            Cell::Text("1234567890123456789".into())
        );
        assert_eq!(Cell::infer("2026-12-05"), Cell::Date(2026, 12, 5, 0, 0, 0));
        assert_eq!(
            Cell::infer("2026-12-05T08:30:00"),
            Cell::Date(2026, 12, 5, 8, 30, 0)
        );
        assert_eq!(Cell::infer("TRUE"), Cell::Bool(true));
        assert_eq!(Cell::infer("e"), Cell::Text("e".into()));
        assert_eq!(delimiter_for("csv", "a;b;c\n1;2;3"), b';');
        // Excel's own way to name it, which is no row of the table.
        let named = "sep=|\r\na|b,c\r\n1|2\r\n";
        assert_eq!(delimiter_for("csv", named), b'|');
        assert_eq!(read_delimited(named, b'|').unwrap()[0], ["a", "b,c"]);
        assert_eq!(read_delimited("sep=x\n1", b',').unwrap().len(), 2);
    }
    #[test]
    fn csv_to_xlsx_and_back_keeps_values() {
        let dir = tempfile::tempdir().unwrap();
        let csv = write(
            dir.path(),
            "sales.csv",
            "name,amount,date,id\nAda,12.5,2026-01-02,007\n\"Lovelace, A\",3,2026-01-03,008\n"
                .as_bytes(),
        );
        let done = run(&request(
            "sheet-convert",
            vec![csv.clone()],
            FileToolOptions {
                to: Some("xlsx".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let xlsx = &done.outputs[0].path;
        let sheets = read_sheets(xlsx).unwrap();
        assert_eq!(sheets[0].name, "sales");
        assert_eq!(
            sheets[0].rows[1],
            vec![
                Cell::Text("Ada".into()),
                Cell::Number(12.5),
                Cell::Date(2026, 1, 2, 0, 0, 0),
                Cell::Text("007".into())
            ]
        );
        assert_eq!(sheets[0].rows[2][0], Cell::Text("Lovelace, A".into()));
        let back = run(&request(
            "sheet-convert",
            vec![xlsx.clone()],
            FileToolOptions {
                to: Some("csv".into()),
                name: Some("round".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let text = std::fs::read_to_string(&back.outputs[0].path).unwrap();
        assert_eq!(
            text,
            "name,amount,date,id\nAda,12.5,2026-01-02,007\n\"Lovelace, A\",3,2026-01-03,008\n"
        );
        let json = run(&request(
            "sheet-convert",
            vec![xlsx.clone()],
            FileToolOptions {
                to: Some("json".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&json.outputs[0].path).unwrap()).unwrap();
        assert_eq!(value[0]["amount"], 12.5);
        assert_eq!(value[1]["id"], "008");
        let merged = run(&request(
            "sheet-merge",
            vec![csv.clone(), xlsx.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        let names: Vec<String> = read_sheets(&merged.outputs[0].path)
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, vec!["sales", "sales (2)"]);
        let pdf = run(&request(
            "sheet-convert",
            vec![xlsx.clone()],
            FileToolOptions {
                to: Some("pdf".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert!(lopdf::Document::load(&pdf.outputs[0].path).is_ok());
    }

    #[test]
    fn csv_text_that_looks_numeric_but_is_not_stays_text() {
        // Phone numbers, exponent-looking codes and padded values are identifiers.
        assert_eq!(
            Cell::infer("+14155551234"),
            Cell::Text("+14155551234".into())
        );
        assert_eq!(Cell::infer("1E3"), Cell::Text("1E3".into()));
        assert_eq!(Cell::infer("1e3"), Cell::Text("1e3".into()));
        assert_eq!(Cell::infer("1,5"), Cell::Text("1,5".into()));
        assert_eq!(Cell::infer("1.5E+10"), Cell::Number(1.5e10));
        assert_eq!(
            Cell::infer("1234567890123456"),
            Cell::Text("1234567890123456".into())
        );
        // Plain numbers still become numbers.
        assert_eq!(Cell::infer("-12.5"), Cell::Number(-12.5));
        assert_eq!(Cell::infer("0.5"), Cell::Number(0.5));
        assert_eq!(Cell::infer("3"), Cell::Number(3.0));
    }
    #[test]
    fn excel_error_cells_keep_their_excel_spelling() {
        use calamine::CellErrorType::*;
        for (e, want) in [
            (Div0, "#DIV/0!"),
            (NA, "#N/A"),
            (Name, "#NAME?"),
            (Null, "#NULL!"),
            (Num, "#NUM!"),
            (Ref, "#REF!"),
            (Value, "#VALUE!"),
        ] {
            assert_eq!(from_data(&Data::Error(e)), Cell::Text(want.into()));
        }
    }

    #[test]
    fn utf16_text_tables_are_read_not_mistaken_for_audio() {
        // Excel's "Unicode Text" export: a UTF-16 LE byte-order mark, then tab-separated text.
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "name\tqty\nZoë\t2\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let dir = tempfile::tempdir().unwrap();
        for name in ["export.csv", "export.tsv", "export.txt"] {
            let path = write(dir.path(), name, &bytes);
            let sheets = read_sheets(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                sheets[0].rows[0],
                vec![Cell::Text("name".into()), Cell::Text("qty".into())]
            );
            assert_eq!(sheets[0].rows[1][0], Cell::Text("Zoë".into()));
        }
        // A real MP3 with the same first byte is still audio.
        let mp3 = write(
            dir.path(),
            "song.mp3",
            &[0xFF, 0xFB, 0x90, 0x00, 0, 0, 0, 0],
        );
        assert_eq!(detect_format(&mp3).unwrap(), "mp3");
    }

    #[test]
    fn json_keeps_every_value_even_with_repeated_or_missing_headers() {
        let dir = tempfile::tempdir().unwrap();
        let csv = write(dir.path(), "t.csv", b"name,name,\nx,y,z\n1,2,3,4\n");
        let done = run(&request(
            "sheet-convert",
            vec![csv],
            FileToolOptions {
                to: Some("json".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&done.outputs[0].path).unwrap()).unwrap();
        assert_eq!(v[0]["name"], "x");
        assert_eq!(v[0]["name (2)"], "y");
        assert_eq!(v[0]["column3"], "z");
        assert_eq!(
            v[1]["column4"], 4,
            "a value past the header row must not vanish"
        );
        // A header with no data rows is an empty list, not a list holding the header.
        let only = write(dir.path(), "h.csv", b"a,b\n");
        let done = run(&request(
            "sheet-convert",
            vec![only],
            FileToolOptions {
                to: Some("json".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&done.outputs[0].path).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!([]));
    }

    fn convert_opts(to: &str) -> FileToolOptions {
        FileToolOptions {
            to: Some(to.into()),
            ..Default::default()
        }
    }
    fn json_of(done: &crate::files::FileToolCompleted) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(&done.outputs[0].path).unwrap()).unwrap()
    }
    #[test]
    fn chosen_encoding_and_delimiter_are_used_when_reading() {
        let dir = tempfile::tempdir().unwrap();
        // Windows-1252 text that UTF-8 detection would also accept as-is, separated by `|`.
        let csv = write(dir.path(), "x.csv", b"caf\xe9|qty\nr\xe9sum\xe9|2\n");
        let mut o = convert_opts("json");
        o.encoding = Some("windows-1252".into());
        o.input_delimiter = Some("|".into());
        let v = json_of(&run(&request("sheet-convert", vec![csv.clone()], o)).unwrap());
        assert_eq!(v[0]["café"], "résumé");
        assert_eq!(v[0]["qty"], 2);
        let mut bad = convert_opts("json");
        bad.input_delimiter = Some("ab".into());
        assert!(run(&request("sheet-convert", vec![csv.clone()], bad)).is_err());
        let mut unknown = convert_opts("json");
        unknown.encoding = Some("klingon".into());
        assert!(run(&request("sheet-convert", vec![csv], unknown)).is_err());
    }
    #[test]
    fn conversions_warn_about_what_they_could_not_keep() {
        let dir = tempfile::tempdir().unwrap();
        let quote = write(dir.path(), "q.csv", b"a,b\n\"open,1\n2,3\n");
        let done = run(&request("sheet-convert", vec![quote], convert_opts("json"))).unwrap();
        assert!(
            done.notices
                .iter()
                .any(|n| n.contains("quote") && n.contains("q.csv")),
            "{:?}",
            done.notices
        );
        let empty = write(dir.path(), "e.csv", b"");
        let done = run(&request("sheet-convert", vec![empty], convert_opts("xlsx"))).unwrap();
        assert!(
            done.notices.iter().any(|n| n.contains("no data")),
            "{:?}",
            done.notices
        );
        // A workbook with formulas: values are kept, and the person is told.
        let mut book = Workbook::new();
        let ws = book.add_worksheet();
        ws.write_number(0, 0, 2.0).unwrap();
        ws.write_formula(0, 1, "=A1*3").unwrap();
        let xlsx = write(dir.path(), "f.xlsx", &book.save_to_buffer().unwrap());
        let done = run(&request("sheet-convert", vec![xlsx], convert_opts("csv"))).unwrap();
        assert!(
            done.notices.iter().any(|n| n.contains("1 formula")),
            "{:?}",
            done.notices
        );
    }
    fn window(max_rows: usize, max_columns: usize) -> TableView {
        TableView {
            max_rows,
            max_columns,
            ..Default::default()
        }
    }
    #[test]
    fn preview_lists_sheets_and_trims_to_the_requested_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut body = String::from("id;name\n");
        for i in 0..50 {
            body.push_str(&format!("{i};n{i}\n"));
        }
        let csv = write(dir.path(), "p.csv", body.as_bytes());
        let p = table_preview(&csv, &FileToolOptions::default(), &window(5, 10)).unwrap();
        assert_eq!(p.sheets, vec!["p"]);
        assert_eq!(p.rows.len(), 5);
        assert_eq!(p.rows[0], vec!["id", "name"]);
        assert_eq!(p.total_rows, 51);
        assert_eq!(p.total_columns, 2);
        assert_eq!(p.delimiter.as_deref(), Some(";"));
        let named = table_preview(
            &csv,
            &FileToolOptions {
                sheet: Some("missing".into()),
                ..Default::default()
            },
            &window(5, 10),
        );
        assert!(named.is_err());

        // Any part of the table, a search through all of it, and one column in figures.
        let view = TableView {
            first_row: 48,
            find: Some("N4".into()),
            column: Some(0),
            header: true,
            ..window(5, 1)
        };
        let p = table_preview(&csv, &FileToolOptions::default(), &view).unwrap();
        assert_eq!((p.first_row, p.total_rows), (48, 51));
        assert_eq!(p.rows, vec![vec!["47"], vec!["48"], vec!["49"]]);
        // n4 and n40 to n49.
        assert_eq!(p.match_count, 11);
        assert_eq!(p.matches[..2], [(5, 1), (41, 1)]);
        assert_eq!(
            p.column,
            Some(ColumnFacts {
                index: 0,
                filled: 50,
                empty: 0,
                distinct: 50,
                numbers: 50,
                sum: 1225.0,
                least: Some(0.0),
                greatest: Some(49.0),
            })
        );
        let past = TableView {
            first_row: 900,
            column: Some(7),
            ..window(5, 5)
        };
        let p = table_preview(&csv, &FileToolOptions::default(), &past).unwrap();
        assert!(p.rows.is_empty());
        assert_eq!(p.column.unwrap().empty, 51);
    }
    #[test]
    fn delimited_to_delimited_conversion_keeps_values_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let csv = write(dir.path(), "r.csv", b"a;b\n1.50;007\n2.00;+4155551234\n");
        let mut o = convert_opts("tsv");
        o.input_delimiter = Some(";".into());
        let done = run(&request("sheet-convert", vec![csv], o)).unwrap();
        let text = std::fs::read_to_string(&done.outputs[0].path).unwrap();
        assert_eq!(text, "a\tb\n1.50\t007\n2.00\t+4155551234\n");
    }
    #[test]
    fn preview_of_delimited_text_shows_values_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let csv = write(
            dir.path(),
            "q.csv",
            b"a;b
1.50;007
2.00;=1+1
",
        );
        let p = table_preview(&csv, &FileToolOptions::default(), &window(5, 10)).unwrap();
        assert_eq!(p.rows[1], vec!["1.50", "007"]);
        assert_eq!(p.rows[2], vec!["2.00", "=1+1"]);
    }
    #[test]
    fn values_are_never_lost_to_formatting() {
        assert_eq!(
            Cell::Number(1.2345678901234e-12).text(),
            "1.2345678901234e-12"
        );
        assert_eq!(Cell::Number(0.000_012_5).text(), "0.0000125");
        assert_eq!(Cell::Number(0.1 + 0.2).text(), "0.3");
        assert_eq!(Cell::Number(-2.5).text(), "-2.5");
        for kept in [
            "2023-02-30",
            "2024-01-01 10:00ab",
            "2024-01-01 10:00:00.250",
        ] {
            assert_eq!(Cell::infer(kept), Cell::Text(kept.into()), "{kept}");
        }
        assert_eq!(Cell::infer("2024-02-29"), Cell::Date(2024, 2, 29, 0, 0, 0));
        let id = serde_json::Number::from(12_345_678_901_234_567_890u64);
        assert_eq!(number_cell(&id), Cell::Text("12345678901234567890".into()));
    }
    #[test]
    fn separators_inside_quotes_do_not_choose_the_delimiter() {
        assert_eq!(delimiter_for("csv", "\"a;b;c\",x\n1,2\n"), b',');
        assert_eq!(delimiter_for("csv", "a;b\n\"1,5,\nmore,\";2\n"), b';');
    }
}
