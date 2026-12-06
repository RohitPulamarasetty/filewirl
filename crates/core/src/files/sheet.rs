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
        format!("{}", n as i64)
    } else {
        let s = format!("{n}");
        if s.len() > 17 {
            format!("{n:.10}").trim_end_matches('0').to_string()
        } else {
            s
        }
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
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y < 1900 {
        return None;
    }
    let (mut h, mut mi, mut s) = (0, 0, 0);
    if b.len() > 10 {
        if !(b[10] == b' ' || b[10] == b'T') || b.len() < 16 {
            return None;
        }
        h = t.get(11..13)?.parse().ok()?;
        mi = t.get(14..16)?.parse().ok()?;
        if b.len() >= 19 {
            s = t.get(17..19)?.parse().ok()?;
        }
        if b.len() > 19
            && !t[19..]
                .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit())
                .is_empty()
        {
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
            if dt.is_duration() || dt.as_f64() < 1.0 {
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

pub(crate) fn delimiter_for(format: &str, sample: &str) -> u8 {
    if format == "tsv" {
        return b'\t';
    }
    // Count candidate separators on the first lines outside quotes.
    let lines: Vec<&str> = sample.lines().take(5).collect();
    let mut best = (b',', 0usize);
    for d in *b",;\t|" {
        let counts: Vec<usize> = lines
            .iter()
            .map(|l| l.bytes().filter(|b| *b == d).count())
            .collect();
        let consistent = counts.iter().all(|c| *c == counts[0]);
        let score = counts.first().copied().unwrap_or(0) * if consistent { 2 } else { 1 };
        if score > best.1 {
            best = (d, score);
        }
    }
    best.0
}

pub(crate) fn read_delimited(text: &str, delimiter: u8) -> Result<Vec<Vec<String>>, Error> {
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

/// Every worksheet in a spreadsheet, or the one table in CSV, TSV or JSON.
pub(crate) fn read_sheets(path: &Path) -> Result<Vec<Sheet>, Error> {
    let format = detect_format(path)?;
    let bytes = read_bounded(path)?;
    match format.as_str() {
        "csv" | "tsv" | "txt" => {
            let text = super::decode_text(&bytes, None)?;
            let rows = read_delimited(&text, delimiter_for(&format, &text))?;
            Ok(vec![Sheet {
                name: stem(path),
                rows: rows
                    .iter()
                    .map(|r| r.iter().map(|v| Cell::infer(v)).collect())
                    .collect(),
            }])
        }
        "json" | "jsonl" | "yaml" | "toml" | "xml" => {
            let value = super::data::parse(&bytes, &format)?;
            Ok(vec![Sheet {
                name: stem(path),
                rows: super::data::table(&value)?
                    .into_iter()
                    .map(|r| r.into_iter().map(|v| json_cell(&v)).collect())
                    .collect(),
            }])
        }
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => {
            let mut book =
                calamine::open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|e| {
                    Error::InvalidInput(format!("{} can't be read: {e}", display_name(path)))
                })?;
            let mut sheets = Vec::new();
            for name in book.sheet_names() {
                let range = book.worksheet_range(&name).map_err(|e| {
                    Error::InvalidInput(format!("The sheet “{name}” can't be read: {e}"))
                })?;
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
            Ok(sheets)
        }
        other => Err(Error::InvalidInput(format!(
            "{} ({other}) isn't a spreadsheet or table Filewirl can read.",
            display_name(path)
        ))),
    }
}

fn json_cell(v: &serde_json::Value) -> Cell {
    match v {
        serde_json::Value::Null => Cell::Empty,
        serde_json::Value::Bool(b) => Cell::Bool(*b),
        serde_json::Value::Number(n) => n.as_f64().map_or(Cell::Text(n.to_string()), Cell::Number),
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

pub(crate) fn write_xlsx(sheets: &[Sheet]) -> Result<Vec<u8>, Error> {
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
                        let t: String = t.chars().take(32_767).collect();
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
    let clean = clean.trim_matches('\'').trim();
    let base: String = if clean.is_empty() {
        "Sheet".into()
    } else {
        clean.chars().take(31).collect()
    };
    let mut candidate = base.clone();
    let mut n = 1;
    while !used.insert(candidate.to_lowercase()) {
        n += 1;
        let suffix = format!(" ({n})");
        candidate = format!(
            "{}{suffix}",
            base.chars().take(31 - suffix.len()).collect::<String>()
        );
    }
    candidate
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

fn json(sheets: &[Sheet], header: bool) -> serde_json::Value {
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
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("converting", i, total);
        let sheets = chosen(read_sheets(input)?, ctx.options().sheet.as_deref())?;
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
                    let bytes = delimited(&sheets[0], delim)?;
                    ctx.publish(done, &bytes, input, &to, name.as_deref())?;
                } else {
                    let stage = ctx.stage_directory(input)?;
                    let mut used = std::collections::HashSet::new();
                    for sheet in &sheets {
                        let file = unique_sheet_name(&sheet.name, &mut used);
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
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("reading", i, total);
        let sheets = read_sheets(input)?;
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
}
