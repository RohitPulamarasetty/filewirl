//! Opening spreadsheets in bounded memory.
//!
//! calamine builds a dense grid from a sheet's first to its last used cell, and
//! copies shared or repeated text into every cell that shows it, so a file of a
//! few hundred bytes can ask for many gigabytes. Each sheet is therefore
//! measured first, without building the grid:
//!
//! * XLSX and XLSB cells are streamed through calamine's own cell readers;
//! * ODS, which calamine parses whole when opened, is scanned here with the
//!   same XML reader and the same rules;
//! * XLS is also parsed whole when opened and has no streaming reader, so it
//!   is opened under a memory ceiling (see [`crate::memory`]).
use crate::Error;
use calamine::{DataRef, Reader, Sheets};
use quick_xml::{
    events::{BytesStart, Event},
    name::QName,
};
use std::io::{BufReader, Cursor, Read};

/// Cells in every sheet's used rectangle, together: a million rows of twenty
/// columns.
const MAX_CELLS: u64 = 20_000_000;
/// Text shown by those cells, counting every repeat.
const MAX_TEXT: u64 = 256 * 1024 * 1024;
/// XML and binary parts of the package once decompressed.
const MAX_UNPACKED: u64 = 1024 * 1024 * 1024;
const MAX_SHEETS: usize = 4096;
/// Memory calamine may take to open an XLS file.
const MAX_XLS_MEMORY: usize = 1536 * 1024 * 1024;
/// calamine's own caps on what an ODS repeat expands to.
const MAX_ROWS: u64 = 1_048_576;
const MAX_COLUMNS: u64 = 16_384;

pub(crate) type Workbook<'a> = Sheets<Cursor<&'a [u8]>>;

fn too_large() -> Error {
    Error::InvalidInput(
        "This spreadsheet is too large: more than 20 million cells, 256 MB of cell text or 1 GB unpacked."
            .into(),
    )
}

fn unreadable(e: impl std::fmt::Display) -> Error {
    Error::InvalidInput(format!("This spreadsheet can't be read: {e}"))
}

/// What the sheets measured so far come to.
#[derive(Default)]
struct Totals {
    grid: u64,
    stored: u64,
    text: u64,
}

impl Totals {
    fn text(&mut self, bytes: u64) -> Result<(), Error> {
        self.text = self.text.saturating_add(bytes);
        if self.text > MAX_TEXT {
            return Err(too_large());
        }
        Ok(())
    }
    /// Cells held one by one while reading, repeats of one address included.
    fn store(&mut self, cells: u64) -> Result<(), Error> {
        self.stored = self.stored.saturating_add(cells);
        if self.stored > MAX_CELLS {
            return Err(too_large());
        }
        Ok(())
    }
    fn sheet(&mut self, bounds: &Bounds) -> Result<(), Error> {
        self.grid = self.grid.saturating_add(bounds.area());
        if self.grid > MAX_CELLS {
            return Err(too_large());
        }
        Ok(())
    }
}

/// The rectangle around the used cells of one sheet.
#[derive(Default)]
struct Bounds(Option<[u64; 4]>);
impl Bounds {
    fn add(&mut self, row: u64, first: u64, last: u64) {
        let b = self.0.get_or_insert([row, row, first, last]);
        *b = [
            b[0].min(row),
            b[1].max(row),
            b[2].min(first),
            b[3].max(last),
        ];
    }
    fn area(&self) -> u64 {
        self.0.map_or(0, |[top, bottom, left, right]| {
            (bottom - top + 1).saturating_mul(right - left + 1)
        })
    }
}

/// Opens a workbook after checking that reading it stays within bounds. The
/// format is taken from the content, in calamine's order.
pub(crate) fn open(bytes: &[u8]) -> Result<Workbook<'_>, Error> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return crate::memory::scoped(MAX_XLS_MEMORY, || open_xls(bytes)).map(Sheets::Xls);
    }
    unpacked_within(bytes, MAX_UNPACKED)?;
    let mut totals = Totals::default();
    if let Ok(mut book) = calamine::Xlsx::new(Cursor::new(bytes)) {
        let names = sheet_names(&book)?;
        for name in names {
            // A chart sheet has no cells; anything else wrong is reported when
            // the sheet is read.
            let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
                continue;
            };
            let mut bounds = Bounds::default();
            while let Some(cell) = cells.next_cell().map_err(unreadable)? {
                measure(
                    cell.get_value(),
                    cell.get_position(),
                    &mut bounds,
                    &mut totals,
                )?;
            }
            totals.sheet(&bounds)?;
        }
        return Ok(Sheets::Xlsx(book));
    }
    if let Ok(mut book) = calamine::Xlsb::new(Cursor::new(bytes)) {
        let names = sheet_names(&book)?;
        for name in names {
            let Ok(mut cells) = book.worksheet_cells_reader(&name) else {
                continue;
            };
            let mut bounds = Bounds::default();
            while let Some(cell) = cells.next_cell().map_err(unreadable)? {
                measure(
                    cell.get_value(),
                    cell.get_position(),
                    &mut bounds,
                    &mut totals,
                )?;
            }
            totals.sheet(&bounds)?;
        }
        return Ok(Sheets::Xlsb(book));
    }
    // Tried last, so without this a damaged Excel file was called one that
    // lacks an OpenDocument part.
    let excel = zip::ZipArchive::new(Cursor::new(bytes))
        .is_ok_and(|zip| zip.file_names().flatten().any(|n| n.starts_with("xl/")));
    if excel {
        return Err(Error::InvalidInput(
            "This Excel file is damaged. Open it in Excel, which can often repair it, and save a new copy.".into(),
        ));
    }
    check_ods(bytes)?;
    calamine::Ods::new(Cursor::new(bytes))
        .map(Sheets::Ods)
        .map_err(unreadable)
}

/// Formulas in one sheet, counted without building calamine's formula grid,
/// which also copies a shared formula into every cell that uses it.
pub(crate) fn formulas(book: &mut Workbook<'_>, name: &str) -> usize {
    let mut found = 0;
    match book {
        Sheets::Xlsx(book) => {
            if let Ok(mut cells) = book.worksheet_cells_reader(name) {
                while let Ok(Some(cell)) = cells.next_formula() {
                    found += usize::from(!cell.get_value().is_empty());
                }
            }
        }
        Sheets::Xlsb(book) => {
            if let Ok(mut cells) = book.worksheet_cells_reader(name) {
                while let Ok(Some(cell)) = cells.next_formula() {
                    found += usize::from(!cell.get_value().is_empty());
                }
            }
        }
        // These were parsed, formulas and all, when the file was opened.
        other => {
            if let Ok(range) = other.worksheet_formula(name) {
                found = range.used_cells().filter(|(_, _, v)| !v.is_empty()).count();
            }
        }
    }
    found
}

fn sheet_names<'a>(book: &impl Reader<Cursor<&'a [u8]>>) -> Result<Vec<String>, Error> {
    let names = book.sheet_names();
    if names.len() > MAX_SHEETS {
        return Err(Error::InvalidInput(
            "This spreadsheet has too many sheets.".into(),
        ));
    }
    Ok(names)
}

/// XLS is parsed whole when opened, and each range can only be had as a copy.
/// Sheets may share one stored substream, so their sizes are added up too.
fn open_xls(bytes: &[u8]) -> Result<calamine::Xls<Cursor<&[u8]>>, Error> {
    let mut book = calamine::Xls::new(Cursor::new(bytes)).map_err(unreadable)?;
    let mut totals = Totals::default();
    for name in sheet_names(&book)? {
        let range = book.worksheet_range(&name).map_err(unreadable)?;
        let (height, width) = range.get_size();
        totals.grid = totals.grid.saturating_add((height as u64) * (width as u64));
        if totals.grid > MAX_CELLS {
            return Err(too_large());
        }
        for (_, _, value) in range.used_cells() {
            if let calamine::Data::String(s) = value {
                totals.text(s.len() as u64)?;
            }
        }
    }
    Ok(book)
}

fn measure(
    value: &DataRef<'_>,
    (row, col): (u32, u32),
    bounds: &mut Bounds,
    totals: &mut Totals,
) -> Result<(), Error> {
    let text = match value {
        DataRef::Empty => return Ok(()),
        DataRef::String(s) | DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => s.len(),
        DataRef::SharedString(s) => s.len(),
        _ => 0,
    };
    bounds.add(row.into(), col.into(), col.into());
    totals.store(1)?;
    totals.text(text as u64)
}

/// Decompresses every part a reader might load, keeping none of it, so a part
/// that understates its size in the ZIP directory is still caught.
fn unpacked_within(bytes: &[u8], limit: u64) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    let mut left = limit;
    for index in 0..zip.len() {
        // Encrypted or unsupported entries can't be expanded by any reader.
        let Ok(entry) = zip.by_index(index) else {
            continue;
        };
        let read = std::io::copy(&mut entry.take(left + 1), &mut std::io::sink()).unwrap_or(0);
        left = left.checked_sub(read).ok_or_else(too_large)?;
    }
    Ok(())
}

type Xml<'a> = quick_xml::Reader<BufReader<zip::read::ZipFile<'a, Cursor<&'a [u8]>>>>;

/// Reads `content.xml` the way calamine's ODS reader does, counting what it
/// would hold instead of holding it.
fn check_ods(bytes: &[u8]) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    let Ok(content) = zip.by_name("content.xml") else {
        return Ok(());
    };
    let mut xml: Xml = quick_xml::Reader::from_reader(BufReader::new(content));
    let config = xml.config_mut();
    config.check_end_names = false;
    config.trim_text(false);
    config.check_comments = false;
    config.expand_empty_elements = true;
    let mut buf = Vec::new();
    let mut totals = Totals::default();
    let mut tables = 0;
    loop {
        buf.clear();
        match xml.read_event_into(&mut buf).map_err(unreadable)? {
            Event::Start(e) if e.name() == QName("table:table") => {
                if raw(&e, "table:name")?.is_some() {
                    tables += 1;
                    if tables > MAX_SHEETS {
                        return Err(Error::InvalidInput(
                            "This spreadsheet has too many sheets.".into(),
                        ));
                    }
                    ods_table(&mut xml, &mut totals)?;
                }
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn raw(e: &BytesStart<'_>, name: &str) -> Result<Option<String>, Error> {
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(unreadable)?;
        if attr.key == QName(name) {
            return Ok(Some(attr.value.into_owned()));
        }
    }
    Ok(None)
}

/// A count attribute, with character references resolved first.
fn count(e: &BytesStart<'_>, name: &str) -> Result<u64, Error> {
    let Some(value) = raw(e, name)? else {
        return Ok(1);
    };
    quick_xml::escape::unescape(&value)
        .map_err(unreadable)?
        .parse()
        .map_err(unreadable)
}

/// What one `table:table-row` element holds, before it is repeated.
#[derive(Default)]
struct Row {
    cells: u64,
    used: Option<(u64, u64)>,
    text: u64,
}

fn ods_table(xml: &mut Xml, totals: &mut Totals) -> Result<(), Error> {
    let mut buf = Vec::new();
    let mut bounds = Bounds::default();
    let mut rows = 0u64;
    loop {
        buf.clear();
        match xml.read_event_into(&mut buf).map_err(unreadable)? {
            Event::Start(e) if e.name() == QName("table:table-row") => {
                let repeats = count(&e, "table:number-rows-repeated")?.min(MAX_ROWS - rows);
                let row = ods_row(xml, totals)?;
                totals.store(row.cells)?;
                if let Some((first, last)) = row.used
                    && repeats > 0
                {
                    bounds.add(rows, first, last);
                    bounds.add(rows + repeats - 1, first, last);
                    totals.text(row.text.saturating_mul(repeats))?;
                }
                rows += repeats;
            }
            Event::End(e) if e.name() == QName("table:table") => break,
            Event::Eof => return Err(unreadable("unexpected end of content.xml")),
            _ => {}
        }
    }
    totals.sheet(&bounds)
}

fn ods_row(xml: &mut Xml, totals: &mut Totals) -> Result<Row, Error> {
    let mut buf = Vec::new();
    let mut row = Row::default();
    // Empty cells are only materialised when a used one follows.
    let mut pending = 0u64;
    loop {
        buf.clear();
        match xml.read_event_into(&mut buf).map_err(unreadable)? {
            Event::Start(e)
                if e.name() == QName("table:table-cell")
                    || e.name() == QName("table:covered-table-cell") =>
            {
                let repeats = count(&e, "table:number-columns-repeated")?;
                let (used, text, closed) = ods_cell(xml, &e)?;
                row.cells += pending.min(MAX_COLUMNS - row.cells);
                pending = 0;
                let repeats = repeats.min(MAX_COLUMNS - row.cells);
                if !used {
                    pending = repeats;
                } else if repeats > 0 {
                    let first = row.used.map_or(row.cells, |(first, _)| first);
                    row.used = Some((first, row.cells + repeats - 1));
                    row.cells += repeats;
                    let text = text.saturating_mul(repeats);
                    row.text = row.text.saturating_add(text);
                    totals.text(text)?;
                }
                if !closed {
                    let end = e.name().as_ref().to_owned();
                    xml.read_to_end_into(QName(&end), &mut Vec::new())
                        .map_err(unreadable)?;
                }
            }
            Event::End(e) if e.name() == QName("table:table-row") => return Ok(row),
            Event::Text(_) => {}
            _ => return Err(unreadable("unexpected content in a table row")),
        }
    }
}

/// Whether the cell holds a value or formula, how many bytes of text it keeps,
/// and whether reading it consumed its end tag.
fn ods_cell(xml: &mut Xml, e: &BytesStart<'_>) -> Result<(bool, u64, bool), Error> {
    let (mut string, mut error, mut set, mut formula) = (false, false, false, false);
    let (mut empty_string, mut text) = (false, 0u64);
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(unreadable)?;
        let value = attr.value.as_ref();
        match attr.key.as_ref() {
            "office:value" | "office:boolean-value" => set = true,
            "office:string-value" | "office:date-value" | "office:time-value" if !set => {
                set = true;
                empty_string = attr.key.as_ref() == "office:string-value" && value.is_empty();
                text = text.saturating_add(value.len() as u64);
            }
            "office:value-type" if !set => string = value == "string",
            "calcext:value-type" => error = value == "error",
            "table:formula" => {
                formula = !value.is_empty();
                text = text.saturating_add(value.len() as u64);
            }
            _ => {}
        }
    }
    if !((!set && string) || (error && empty_string)) {
        return Ok((set || formula, text, false));
    }
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match xml.read_event_into(&mut buf).map_err(unreadable)? {
            Event::Text(t) => text = text.saturating_add(t.len() as u64),
            Event::GeneralRef(_) => text = text.saturating_add(4),
            Event::End(e)
                if e.name() == QName("table:table-cell")
                    || e.name() == QName("table:covered-table-cell") =>
            {
                return Ok((true, text, true));
            }
            Event::Start(e) if e.name() == QName("office:annotation") => loop {
                buf.clear();
                match xml.read_event_into(&mut buf).map_err(unreadable)? {
                    Event::End(e) if e.name() == QName("office:annotation") => break,
                    Event::Eof => return Err(unreadable("unclosed annotation")),
                    _ => {}
                }
            },
            // One space, unless a count says how many calamine will write.
            Event::Start(e) if e.name() == QName("text:s") => {
                text = text.saturating_add(count(&e, "text:c")?);
                if text > MAX_TEXT {
                    return Err(too_large());
                }
            }
            Event::Start(_) => text = text.saturating_add(1),
            Event::Eof => return Err(unreadable("unclosed cell")),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(parts: &[(&str, String)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in parts {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn xlsx(rows: &str, shared: &str) -> Vec<u8> {
        let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let package = "http://schemas.openxmlformats.org/package/2006/relationships";
        zip_of(&[
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#
                    .into(),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{package}"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/workbook.xml",
                format!(
                    r#"<workbook xmlns="{main}" xmlns:r="{rel}"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                format!(
                    r#"<Relationships xmlns="{package}"><Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/worksheets/sheet1.xml",
                format!(r#"<worksheet xmlns="{main}"><sheetData>{rows}</sheetData></worksheet>"#),
            ),
            (
                "xl/sharedStrings.xml",
                format!(r#"<sst xmlns="{main}"><si><t>{shared}</t></si></sst>"#),
            ),
        ])
    }

    fn ods(rows: &str) -> Vec<u8> {
        zip_of(&[
            (
                "mimetype",
                "application/vnd.oasis.opendocument.spreadsheet".into(),
            ),
            (
                "META-INF/manifest.xml",
                r#"<manifest:manifest xmlns:manifest="m"/>"#.into(),
            ),
            (
                "content.xml",
                format!(
                    r#"<office:document-content xmlns:office="o" xmlns:table="t" xmlns:text="x"><office:body><office:spreadsheet><table:table table:name="S">{rows}</table:table></office:spreadsheet></office:body></office:document-content>"#
                ),
            ),
        ])
    }

    fn refused(bytes: &[u8]) {
        match open(bytes).map(|_| ()) {
            Err(Error::InvalidInput(m)) => assert!(m.contains("too large"), "{m}"),
            other => panic!("expected a size refusal, got {other:?}"),
        }
    }

    const NUMBER: &str = r#"<table:table-cell office:value-type="float" office:value="1"/>"#;

    #[test]
    fn far_apart_xlsx_cells_are_refused() {
        refused(&xlsx(
            r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="1000000"><c r="CV1000000"><v>2</v></c></row>"#,
            "",
        ));
    }

    #[test]
    fn a_shared_string_shown_thousands_of_times_is_refused() {
        let cells = r#"<c t="s"><v>0</v></c>"#.repeat(400);
        refused(&xlsx(
            &format!(r#"<row r="1">{cells}</row>"#),
            &"x".repeat(1_000_000),
        ));
    }

    #[test]
    fn far_apart_ods_cells_are_refused() {
        refused(&ods(&format!(
            r#"<table:table-row>{NUMBER}</table:table-row><table:table-row table:number-rows-repeated="999998"><table:table-cell/></table:table-row><table:table-row><table:table-cell table:number-columns-repeated="99"/>{NUMBER}</table:table-row>"#
        )));
    }

    #[test]
    fn repeated_ods_cells_and_spaces_are_refused() {
        let text = "y".repeat(2000);
        refused(&ods(&format!(
            r#"<table:table-row table:number-rows-repeated="1000"><table:table-cell table:number-columns-repeated="16000" office:value-type="string"><text:p>{text}</text:p></table:table-cell></table:table-row>"#
        )));
        refused(&ods(
            r#"<table:table-row><table:table-cell office:value-type="string"><text:p><text:s text:c="4000000000"/></text:p></table:table-cell></table:table-row>"#,
        ));
        // Many short row elements, each expanding to a full row of cells.
        let row = r#"<table:table-row><table:table-cell table:number-columns-repeated="16384" office:value="1"/></table:table-row>"#;
        refused(&ods(&row.repeat(1300)));
    }

    #[test]
    fn ordinary_workbooks_still_open() {
        // What office programs write after the data: a repeat to the last row.
        let bytes = ods(&format!(
            r#"<table:table-row>{NUMBER}</table:table-row><table:table-row table:number-rows-repeated="1048575"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>"#
        ));
        assert_eq!(open(&bytes).unwrap().sheet_names(), ["S"]);
        let bytes = xlsx(r#"<row r="1"><c t="s"><v>0</v></c></row>"#, "hello");
        let mut book = open(&bytes).unwrap();
        assert_eq!(book.worksheet_range("S").unwrap().get_size(), (1, 1));
    }

    #[test]
    fn parts_are_measured_by_what_they_expand_to() {
        let bytes = zip_of(&[("a.xml", "0".repeat(5000))]);
        assert!(unpacked_within(&bytes, 5000).is_ok());
        assert!(unpacked_within(&bytes, 4999).is_err());
    }
}
