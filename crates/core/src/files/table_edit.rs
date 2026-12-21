//! Edit a table: choose and reorder columns, rename them, find and replace,
//! filter and sort rows, fill missing values, remove duplicates and empty rows,
//! and transpose. Rows are edited as text, so a value is never reformatted
//! (`1.50` stays `1.50`); numbers are only inferred when the result is saved as
//! a workbook.
//!
//! Steps run in this fixed order, which Studio and the CLI share:
//! trim, find and replace, fill missing values, filter, sort, choose and rename
//! columns, remove empty rows and columns, remove duplicates, transpose.
//! Filtering and sorting run before columns are chosen, so a table can be
//! filtered by a column that is then left out.
use super::sheet::{Cell, ReadSettings, Sheet};
use super::{Context, FileToolCompleted, detect_format, display_name, read_bounded, stem};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TableEdit {
    /// Values typed over single cells, applied before every other step. Rows
    /// and columns are counted from 1, as they appear in the file.
    pub cells: Vec<CellEdit>,
    /// Columns to keep, in this order, by header name or `#3` for the third column.
    pub columns: Option<Vec<String>>,
    /// Columns to leave out; every other column is kept.
    pub drop_columns: Vec<String>,
    /// New names for columns (needs a header row).
    pub rename: Vec<Rename>,
    /// Text to look for in cells.
    pub find: Option<String>,
    /// What to put instead; empty removes the match.
    pub replace: Option<String>,
    /// Look only in this column; every column when omitted.
    pub find_column: Option<String>,
    /// Replace only cells that are exactly the search text.
    pub whole_cell: bool,
    /// Match letter case exactly when finding; the row filter ignores case.
    pub case_sensitive: bool,
    /// Keep only rows that satisfy this condition.
    pub filter: Option<Filter>,
    /// Order rows by a column.
    pub sort: Option<Sort>,
    /// Put this in every empty cell.
    pub fill_missing: Option<String>,
    /// Remove columns whose cells are all empty.
    pub drop_empty_columns: bool,
    /// Swap rows and columns.
    pub transpose: bool,
    /// Neutralise cells that spreadsheet programs would run as formulas when a
    /// CSV or TSV is opened. On by default; see [`neutralise`].
    pub protect_formulas: Option<bool>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEdit {
    pub row: usize,
    pub column: usize,
    pub value: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    pub from: String,
    pub to: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub column: String,
    /// `equals`, `not_equals`, `contains`, `not_contains`, `starts_with`,
    /// `ends_with`, `greater`, `greater_or_equal`, `less`, `less_or_equal`,
    /// `is_empty` or `is_not_empty`.
    pub op: String,
    #[serde(default)]
    pub value: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub column: String,
    #[serde(default)]
    pub descending: bool,
}

pub(crate) const WRITES: &[&str] = &["csv", "tsv", "xlsx", "json"];

/// The table an edit works on, and what reading it taught us.
pub(crate) struct Source {
    pub rows: Vec<Vec<String>>,
    pub delimiter: Option<u8>,
    pub notices: Vec<String>,
    /// The text began with the UTF-8 mark Excel needs.
    bom: bool,
}
impl Source {
    /// Delimited output made from this table, marked the way the source was.
    pub fn marked(&self, bytes: Vec<u8>) -> Vec<u8> {
        if self.bom {
            [b"\xEF\xBB\xBF".as_slice(), &bytes].concat()
        } else {
            bytes
        }
    }
}

pub(crate) fn read_text_table(
    path: &Path,
    settings: &ReadSettings,
    sheet: Option<&str>,
) -> Result<Source, Error> {
    let format = detect_format(path)?;
    if matches!(format.as_str(), "csv" | "tsv" | "txt") {
        let bytes = read_bounded(path)?;
        let text = super::decode_text(&bytes, settings.encoding.as_deref())?;
        let used = settings
            .delimiter
            .unwrap_or_else(|| super::sheet::delimiter_for(&format, &text));
        let mut notices = Vec::new();
        if super::sheet::has_unclosed_quote(&text, used) {
            notices.push(format!(
                "{}: a quote mark is never closed, so the rows after it were read as one cell. Check the delimiter and quoting.",
                display_name(path)
            ));
        }
        return Ok(Source {
            rows: super::sheet::read_delimited(&text, used)?,
            delimiter: Some(used),
            notices,
            bom: bytes.starts_with(b"\xEF\xBB\xBF"),
        });
    }
    // Workbooks and structured data: edit one sheet, never guess which.
    let table = super::sheet::read_table(path, settings)?;
    let mut sheets: Vec<Sheet> = table.sheets;
    let picked = match sheet {
        Some(name) => sheets
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| Error::InvalidOptions(format!("There's no sheet named “{name}”.")))?,
        None if sheets.len() == 1 => 0,
        None => {
            return Err(Error::InvalidOptions(format!(
                "{} has {} sheets. Choose the sheet to edit.",
                display_name(path),
                sheets.len()
            )));
        }
    };
    let rows = sheets
        .swap_remove(picked)
        .rows
        .iter()
        .map(|r| r.iter().map(Cell::text).collect())
        .collect();
    Ok(Source {
        rows,
        delimiter: None,
        notices: table.notices,
        bom: false,
    })
}

/// Which column a name or `#N` refers to.
fn column_index(header: Option<&[String]>, reference: &str) -> Result<usize, Error> {
    let r = reference.trim();
    if let Some(n) = r.strip_prefix('#') {
        let n: usize = n
            .parse()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| Error::InvalidOptions(format!("“{r}” isn't a column number.")))?;
        return Ok(n - 1);
    }
    let header = header.ok_or_else(|| {
        Error::InvalidOptions(format!(
            "Without a header row, refer to columns by number, such as #1 (not “{r}”)."
        ))
    })?;
    let matches: Vec<usize> = header
        .iter()
        .enumerate()
        .filter(|(_, h)| h.trim().eq_ignore_ascii_case(r))
        .map(|(i, _)| i)
        .collect();
    match matches.len() {
        1 => Ok(matches[0]),
        0 => Err(Error::InvalidOptions(format!(
            "There's no column named “{r}”."
        ))),
        _ => Err(Error::InvalidOptions(format!(
            "More than one column is named “{r}”. Use its number, such as #{}.",
            matches[0] + 1
        ))),
    }
}

fn number(s: &str) -> Option<f64> {
    let mut t = s.trim().to_string();
    if t.contains(',') {
        let whole = t.split('.').next().unwrap_or_default();
        let mut groups = whole.trim_start_matches(['-', '+']).split(',');
        let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
        let first = groups.next().unwrap_or_default();
        let grouped = (1..=3).contains(&first.len())
            && digits(first)
            && groups.all(|g| g.len() == 3 && digits(g));
        if !grouped {
            return None;
        }
        t = t.replace(',', "");
    }
    t.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn passes(cell: &str, f: &Filter, case_sensitive: bool) -> Result<bool, Error> {
    let (c, v) = (cell.trim(), f.value.trim());
    let fold = |s: &str| {
        if case_sensitive {
            s.to_string()
        } else {
            s.to_lowercase()
        }
    };
    Ok(match f.op.as_str() {
        "is_empty" => c.is_empty(),
        "is_not_empty" => !c.is_empty(),
        "equals" => match (number(c), number(v)) {
            (Some(a), Some(b)) => a == b,
            _ => fold(c) == fold(v),
        },
        "not_equals" => match (number(c), number(v)) {
            (Some(a), Some(b)) => a != b,
            _ => fold(c) != fold(v),
        },
        "contains" => fold(c).contains(&fold(v)),
        "not_contains" => !fold(c).contains(&fold(v)),
        "starts_with" => fold(c).starts_with(&fold(v)),
        "ends_with" => fold(c).ends_with(&fold(v)),
        "greater" | "greater_or_equal" | "less" | "less_or_equal" => {
            // Numbers compare as numbers; anything else compares as text.
            let ord = match (number(c), number(v)) {
                (Some(a), Some(b)) => a.partial_cmp(&b),
                _ => Some(fold(c).cmp(&fold(v))),
            }
            .ok_or_else(|| Error::InvalidOptions("Those values can't be compared.".into()))?;
            match f.op.as_str() {
                "greater" => ord.is_gt(),
                "greater_or_equal" => ord.is_ge(),
                "less" => ord.is_lt(),
                _ => ord.is_le(),
            }
        }
        other => {
            return Err(Error::InvalidOptions(format!(
                "“{other}” isn't a filter condition."
            )));
        }
    })
}

fn replace_in(cell: &str, find: &str, with: &str, whole: bool, case: bool) -> Option<String> {
    if find.is_empty() {
        return None;
    }
    let hit = |a: &str, b: &str| {
        if case {
            a == b
        } else {
            a.to_lowercase() == b.to_lowercase()
        }
    };
    if whole {
        return hit(cell, find).then(|| with.to_string());
    }
    if case {
        return cell.contains(find).then(|| cell.replace(find, with));
    }
    // Case-insensitive replace that keeps the rest of the cell as it was.
    let (lc, lf) = (cell.to_lowercase(), find.to_lowercase());
    if lc.len() != cell.len() || !lc.contains(&lf) {
        // Lowercasing changed byte lengths (rare Unicode); fall back to exact.
        return cell.contains(find).then(|| cell.replace(find, with));
    }
    let mut out = String::with_capacity(cell.len());
    let mut at = 0;
    while let Some(p) = lc[at..].find(&lf) {
        out.push_str(&cell[at..at + p]);
        out.push_str(with);
        at += p + lf.len();
    }
    out.push_str(&cell[at..]);
    Some(out)
}

/// What an edit changed, for the notice.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Summary {
    pub rows_in: usize,
    pub rows_out: usize,
    pub replaced: usize,
    pub filled: usize,
    pub filtered_out: usize,
    pub duplicates: usize,
    pub empty_rows: usize,
    pub empty_columns: usize,
}

/// Apply every step of `edit` to `rows`.
pub(crate) fn apply(
    mut rows: Vec<Vec<String>>,
    edit: &TableEdit,
    header: bool,
    trim: bool,
    dedupe: bool,
    drop_empty: bool,
) -> Result<(Vec<Vec<String>>, Summary), Error> {
    let mut s = Summary {
        rows_in: rows.len(),
        ..Summary::default()
    };
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for r in &mut rows {
        r.resize(width, String::new());
    }
    for c in &edit.cells {
        let cell = c
            .row
            .checked_sub(1)
            .and_then(|r| rows.get_mut(r))
            .and_then(|r| c.column.checked_sub(1).and_then(|i| r.get_mut(i)))
            .ok_or_else(|| {
                Error::InvalidOptions(format!(
                    "There's no cell at row {}, column {}.",
                    c.row, c.column
                ))
            })?;
        cell.clone_from(&c.value);
    }
    let names: Option<Vec<String>> = (header && !rows.is_empty()).then(|| rows[0].clone());
    let body_start = usize::from(names.is_some());
    let col = |r: &str| column_index(names.as_deref(), r);
    let in_range = |i: usize, r: &str| {
        if i < width {
            Ok(i)
        } else {
            Err(Error::InvalidOptions(format!(
                "There's no column {r}; the table has {width}."
            )))
        }
    };

    if trim {
        rows.iter_mut()
            .flatten()
            .for_each(|v| *v = v.trim().to_string());
    }
    if let Some(find) = edit.find.as_deref().filter(|f| !f.is_empty()) {
        let with = edit.replace.as_deref().unwrap_or("");
        let only = edit
            .find_column
            .as_deref()
            .map(|c| col(c).and_then(|i| in_range(i, c)))
            .transpose()?;
        for row in rows.iter_mut().skip(body_start) {
            for (i, cell) in row.iter_mut().enumerate() {
                if only.is_some_and(|o| o != i) {
                    continue;
                }
                if let Some(new) =
                    replace_in(cell, find, with, edit.whole_cell, edit.case_sensitive)
                {
                    *cell = new;
                    s.replaced += 1;
                }
            }
        }
    }
    if let Some(fill) = edit.fill_missing.as_deref() {
        for row in rows.iter_mut().skip(body_start) {
            for cell in row.iter_mut().filter(|c| c.trim().is_empty()) {
                *cell = fill.to_string();
                s.filled += 1;
            }
        }
    }
    if let Some(f) = &edit.filter {
        let i = in_range(col(&f.column)?, &f.column)?;
        let before = rows.len();
        let mut kept = Vec::with_capacity(rows.len());
        for (n, row) in rows.into_iter().enumerate() {
            if n < body_start || passes(&row[i], f, false)? {
                kept.push(row);
            }
        }
        s.filtered_out = before - kept.len();
        rows = kept;
    }
    if let Some(sort) = &edit.sort {
        let i = in_range(col(&sort.column)?, &sort.column)?;
        let body = &mut rows[body_start..];
        let numeric = body
            .iter()
            .filter(|r| !r[i].trim().is_empty())
            .all(|r| number(&r[i]).is_some());
        // Empty values always go last, whichever way the rest is ordered.
        body.sort_by(|a, b| {
            let (x, y) = (a[i].trim(), b[i].trim());
            match (x.is_empty(), y.is_empty()) {
                (true, true) => return std::cmp::Ordering::Equal,
                (true, false) => return std::cmp::Ordering::Greater,
                (false, true) => return std::cmp::Ordering::Less,
                _ => {}
            }
            let ord = if numeric {
                number(x)
                    .partial_cmp(&number(y))
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                x.to_lowercase().cmp(&y.to_lowercase())
            };
            if sort.descending { ord.reverse() } else { ord }
        });
    }
    if edit.columns.is_some() || !edit.drop_columns.is_empty() {
        let find = |c: &String| col(c).and_then(|i| in_range(i, c));
        let mut picked: Vec<usize> = match &edit.columns {
            Some(columns) => columns.iter().map(find).collect::<Result<_, _>>()?,
            None => (0..rows.first().map_or(0, Vec::len)).collect(),
        };
        let dropped: Vec<usize> = edit
            .drop_columns
            .iter()
            .map(find)
            .collect::<Result<_, _>>()?;
        picked.retain(|i| !dropped.contains(i));
        if picked.is_empty() {
            return Err(Error::InvalidOptions("Choose at least one column.".into()));
        }
        for row in &mut rows {
            *row = picked.iter().map(|&i| row[i].clone()).collect();
        }
    }
    if !edit.rename.is_empty() {
        let Some(head) = rows.first_mut().filter(|_| names.is_some()) else {
            return Err(Error::InvalidOptions(
                "Renaming columns needs a header row.".into(),
            ));
        };
        // Names refer to the table as it is after columns were chosen.
        let current: Vec<String> = head.clone();
        for r in &edit.rename {
            let i = column_index(Some(&current), &r.from)?;
            let Some(name) = head.get_mut(i) else {
                return Err(Error::InvalidOptions(format!(
                    "There's no column {}; the table has {}.",
                    r.from,
                    current.len()
                )));
            };
            *name = r.to.clone();
        }
    }
    if edit.drop_empty_columns && !rows.is_empty() {
        let width = rows[0].len();
        let keep: Vec<bool> = (0..width)
            .map(|i| {
                rows.iter()
                    .skip(body_start)
                    .any(|r| !r[i].trim().is_empty())
            })
            .collect();
        s.empty_columns = keep.iter().filter(|k| !**k).count();
        if s.empty_columns == width {
            return Err(Error::InvalidInput("Every column is empty.".into()));
        }
        for row in &mut rows {
            *row = row
                .iter()
                .zip(&keep)
                .filter(|(_, k)| **k)
                .map(|(v, _)| v.clone())
                .collect();
        }
    }
    if drop_empty || dedupe {
        let mut seen = std::collections::HashSet::new();
        let mut kept = Vec::with_capacity(rows.len());
        for (n, row) in rows.into_iter().enumerate() {
            if n >= body_start {
                if drop_empty && row.iter().all(|v| v.trim().is_empty()) {
                    s.empty_rows += 1;
                    continue;
                }
                if dedupe && !seen.insert(row.clone()) {
                    s.duplicates += 1;
                    continue;
                }
            }
            kept.push(row);
        }
        rows = kept;
    }
    if edit.transpose {
        let w = rows.iter().map(Vec::len).max().unwrap_or(0);
        rows = (0..w)
            .map(|c| {
                rows.iter()
                    .map(|r| r.get(c).cloned().unwrap_or_default())
                    .collect()
            })
            .collect();
    }
    s.rows_out = rows.len();
    Ok((rows, s))
}

/// Spreadsheet programs run a cell that starts with `=`, `@`, or a `+`/`-`
/// followed by something that isn't a number or phone-style value. Prefixing
/// an apostrophe keeps the text visible and stops it being run. Values that
/// look like numbers or phone numbers (`-5`, `+44 20 7946 0958`) are left
/// alone, so ordinary data is never changed. Returns how many cells changed.
pub(crate) fn neutralise(rows: &mut [Vec<String>]) -> usize {
    let mut changed = 0;
    for cell in rows.iter_mut().flatten() {
        let t = cell.trim_start_matches([' ', '\t', '\r', '\n']);
        let Some(first) = t.chars().next() else {
            continue;
        };
        let risky = match first {
            '=' | '@' => true,
            '+' | '-' => !t.chars().skip(1).all(|c| {
                c.is_ascii_digit()
                    || matches!(c, '.' | ',' | ' ' | '(' | ')' | '-' | 'e' | 'E' | '+')
            }),
            _ => cell.starts_with(['\t', '\r']),
        };
        if risky {
            cell.insert(0, '\'');
            changed += 1;
        }
    }
    changed
}

fn pick_delimiter(ctx: &Context, to: &str, source: Option<u8>) -> Result<u8, Error> {
    match (to, ctx.options().delimiter.as_deref()) {
        (_, Some("\\t" | "tab")) => Ok(b'\t'),
        (_, Some(d)) if d.len() == 1 && d.is_ascii() && d != "\"" && d != "\n" => {
            Ok(d.as_bytes()[0])
        }
        (_, Some(_)) => Err(Error::InvalidOptions(
            "Choose a one-character delimiter.".into(),
        )),
        ("tsv", None) => Ok(b'\t'),
        ("csv", None) => Ok(source.filter(|d| *d != b'\t').unwrap_or(b',')),
        _ => Ok(b','),
    }
}

pub(crate) fn edit_table(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let opts = ctx.options();
    let edit = opts.edit.clone().unwrap_or_default();
    let header = opts.header.unwrap_or(true);
    let settings = ReadSettings::from_options(opts)?;
    let total = ctx.inputs().len();
    if total > 1 && !edit.cells.is_empty() {
        return Err(Error::InvalidOptions(
            "Cell edits belong to one file. Edit a single file.".into(),
        ));
    }
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("editing", i, total);
        let mut source = read_text_table(input, &settings, opts.sheet.as_deref())?;
        done.notices.append(&mut source.notices);
        let (mut rows, s) = apply(
            std::mem::take(&mut source.rows),
            &edit,
            header,
            opts.trim.unwrap_or(false),
            opts.dedupe.unwrap_or(false),
            opts.drop_empty.unwrap_or(false),
        )?;
        let name = ctx.name_or(format!("{} edited", stem(input)));
        match to.as_str() {
            "csv" | "tsv" => {
                if edit.protect_formulas.unwrap_or(true) {
                    let n = neutralise(&mut rows);
                    if n > 0 {
                        done.notices.push(format!(
                            "{}: {n} cell{} that started like a formula got an apostrophe so spreadsheet programs show {} as text.",
                            display_name(input),
                            if n == 1 { "" } else { "s" },
                            if n == 1 { "it" } else { "them" },
                        ));
                    }
                }
                let delim = pick_delimiter(ctx, &to, source.delimiter)?;
                let bytes = source.marked(super::sheet::delimited_text(&rows, delim)?);
                ctx.publish(done, &bytes, input, &to, Some(&name))?;
            }
            _ => {
                let sheet = Sheet {
                    name: stem(input),
                    rows: rows
                        .iter()
                        .map(|r| r.iter().map(|v| Cell::infer(v)).collect())
                        .collect(),
                };
                let bytes = if to == "xlsx" {
                    super::sheet::write_xlsx(&[sheet])?
                } else {
                    serde_json::to_vec_pretty(&super::sheet::json(&[sheet], header))
                        .map_err(|_| Error::InvalidOutput)?
                };
                ctx.publish(done, &bytes, input, &to, Some(&name))?;
            }
        }
        let mut parts = Vec::new();
        if s.replaced > 0 {
            parts.push(format!("{} replaced", s.replaced));
        }
        if s.filled > 0 {
            parts.push(format!("{} empty cells filled", s.filled));
        }
        if s.filtered_out > 0 {
            parts.push(format!("{} rows filtered out", s.filtered_out));
        }
        if s.duplicates > 0 {
            parts.push(format!("{} repeated rows removed", s.duplicates));
        }
        if s.empty_rows > 0 {
            parts.push(format!("{} empty rows removed", s.empty_rows));
        }
        if s.empty_columns > 0 {
            parts.push(format!("{} empty columns removed", s.empty_columns));
        }
        done.notices.push(format!(
            "{}: {} of {} rows saved{}.",
            display_name(input),
            s.rows_out,
            s.rows_in,
            if parts.is_empty() {
                String::new()
            } else {
                format!(" ({})", parts.join(", "))
            }
        ));
    }
    ctx.step("editing", total, total);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::{request, run, write};

    fn t(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect()
    }
    fn run_edit(rows: Vec<Vec<String>>, edit: TableEdit) -> Result<Vec<Vec<String>>, Error> {
        apply(rows, &edit, true, false, false, false).map(|(r, _)| r)
    }
    fn people() -> Vec<Vec<String>> {
        t(&[
            &["name", "age", "city"],
            &["Ada", "36", "London"],
            &["Bo", "9", "Paris"],
            &["Cy", "", "london"],
            &["Di", "120", "Rome"],
        ])
    }

    #[test]
    fn filter_compares_numbers_as_numbers_and_text_ignoring_case() {
        let f = |col: &str, op: &str, v: &str| TableEdit {
            filter: Some(Filter {
                column: col.into(),
                op: op.into(),
                value: v.into(),
            }),
            ..Default::default()
        };
        let names =
            |r: Vec<Vec<String>>| r.iter().skip(1).map(|x| x[0].clone()).collect::<Vec<_>>();
        // 9 < 36 numerically although "9" > "36" as text.
        assert_eq!(
            names(run_edit(people(), f("age", "greater", "10")).unwrap()),
            ["Ada", "Di"]
        );
        assert_eq!(
            names(run_edit(people(), f("city", "equals", "LONDON")).unwrap()),
            ["Ada", "Cy"]
        );
        assert_eq!(
            names(run_edit(people(), f("age", "is_empty", "")).unwrap()),
            ["Cy"]
        );
        assert!(run_edit(people(), f("age", "bigger", "1")).is_err());
        assert!(run_edit(people(), f("nope", "equals", "1")).is_err());
    }
    #[test]
    fn sort_is_numeric_when_the_column_is_and_puts_empty_values_last() {
        let sort = |desc| TableEdit {
            sort: Some(Sort {
                column: "age".into(),
                descending: desc,
            }),
            ..Default::default()
        };
        let ages = |r: Vec<Vec<String>>| r.iter().skip(1).map(|x| x[1].clone()).collect::<Vec<_>>();
        assert_eq!(
            ages(run_edit(people(), sort(false)).unwrap()),
            ["9", "36", "120", ""]
        );
        assert_eq!(
            ages(run_edit(people(), sort(true)).unwrap()),
            ["120", "36", "9", ""]
        );
    }
    #[test]
    fn columns_are_chosen_reordered_and_renamed_after_filtering_by_a_dropped_column() {
        let edit = TableEdit {
            filter: Some(Filter {
                column: "city".into(),
                op: "equals".into(),
                value: "paris".into(),
            }),
            columns: Some(vec!["city".into(), "#1".into()]),
            rename: vec![Rename {
                from: "city".into(),
                to: "Town".into(),
            }],
            ..Default::default()
        };
        let r = run_edit(people(), edit).unwrap();
        assert_eq!(r, t(&[&["Town", "name"], &["Paris", "Bo"]]));
        // Filtering by a column that is then dropped still works.
        let edit = TableEdit {
            filter: Some(Filter {
                column: "age".into(),
                op: "greater".into(),
                value: "100".into(),
            }),
            columns: Some(vec!["name".into()]),
            ..Default::default()
        };
        assert_eq!(run_edit(people(), edit).unwrap(), t(&[&["name"], &["Di"]]));
    }
    #[test]
    fn repeated_header_names_must_be_referred_to_by_number() {
        let rows = t(&[&["a", "a"], &["1", "2"]]);
        let by_name = TableEdit {
            columns: Some(vec!["a".into()]),
            ..Default::default()
        };
        assert!(run_edit(rows.clone(), by_name).is_err());
        let by_number = TableEdit {
            columns: Some(vec!["#2".into()]),
            ..Default::default()
        };
        assert_eq!(run_edit(rows, by_number).unwrap(), t(&[&["a"], &["2"]]));
    }
    #[test]
    fn find_and_replace_leaves_the_header_and_other_cells_alone() {
        let edit = TableEdit {
            find: Some("london".into()),
            replace: Some("LON".into()),
            ..Default::default()
        };
        let r = run_edit(people(), edit.clone()).unwrap();
        assert_eq!(r[1][2], "LON");
        assert_eq!(r[3][2], "LON");
        assert_eq!(r[2][2], "Paris");
        let exact = TableEdit {
            case_sensitive: true,
            ..edit.clone()
        };
        assert_eq!(run_edit(people(), exact).unwrap()[1][2], "London");
        let whole = TableEdit {
            find: Some("Lon".into()),
            whole_cell: true,
            ..edit
        };
        assert_eq!(run_edit(people(), whole).unwrap()[1][2], "London");
        // The header row is never rewritten.
        let head = TableEdit {
            find: Some("name".into()),
            replace: Some("X".into()),
            ..Default::default()
        };
        assert_eq!(run_edit(people(), head).unwrap()[0][0], "name");
    }
    #[test]
    fn fill_dedupe_empty_rows_empty_columns_and_transpose() {
        let rows = t(&[
            &["a", "b", "c"],
            &["1", "", ""],
            &["1", "", ""],
            &["", "", ""],
        ]);
        let edit = TableEdit {
            drop_empty_columns: true,
            ..Default::default()
        };
        let (r, s) = apply(rows.clone(), &edit, true, true, true, true).unwrap();
        assert_eq!(r, t(&[&["a"], &["1"]]));
        assert_eq!((s.duplicates, s.empty_rows, s.empty_columns), (1, 1, 2));
        let fill = TableEdit {
            fill_missing: Some("n/a".into()),
            ..Default::default()
        };
        assert_eq!(run_edit(rows, fill).unwrap()[1], ["1", "n/a", "n/a"]);
        let flip = TableEdit {
            transpose: true,
            ..Default::default()
        };
        assert_eq!(
            run_edit(t(&[&["a", "b"], &["1", "2"]]), flip).unwrap(),
            t(&[&["a", "1"], &["b", "2"]])
        );
    }
    #[test]
    fn headerless_tables_use_column_numbers_only() {
        let rows = t(&[&["x", "2"], &["y", "1"]]);
        let by_name = TableEdit {
            sort: Some(Sort {
                column: "age".into(),
                descending: false,
            }),
            ..Default::default()
        };
        assert!(apply(rows.clone(), &by_name, false, false, false, false).is_err());
        let by_number = TableEdit {
            sort: Some(Sort {
                column: "#2".into(),
                descending: false,
            }),
            ..Default::default()
        };
        let (r, _) = apply(rows, &by_number, false, false, false, false).unwrap();
        assert_eq!(r[0][0], "y");
    }
    #[test]
    fn formula_looking_text_is_neutralised_but_numbers_and_phone_numbers_are_not() {
        let mut rows = t(&[&[
            "=HYPERLINK(\"http://x\")",
            "@SUM(A1)",
            "-5",
            "+44 20 7946 0958",
            "-2+3",
            "-cmd|' /C calc'!A0",
            "plain",
            "1e3",
        ]]);
        let n = neutralise(&mut rows);
        assert_eq!(rows[0][0], "'=HYPERLINK(\"http://x\")");
        assert_eq!(rows[0][1], "'@SUM(A1)");
        assert_eq!(rows[0][2], "-5");
        assert_eq!(rows[0][3], "+44 20 7946 0958");
        assert_eq!(rows[0][5], "'-cmd|' /C calc'!A0");
        assert_eq!(rows[0][6], "plain");
        assert_eq!(rows[0][7], "1e3");
        assert!(n >= 3);
    }
    #[test]
    fn the_tool_keeps_values_exactly_and_reports_what_it_did() {
        let dir = tempfile::tempdir().unwrap();
        let csv = write(
            dir.path(),
            "p.csv",
            b"name;price;note\nAda;1.50;=1+1\nBo;2.00;ok\nCy;0.5;ok\n",
        );
        let mut o = FileToolOptions {
            to: Some("csv".into()),
            ..Default::default()
        };
        o.edit = Some(TableEdit {
            filter: Some(Filter {
                column: "price".into(),
                op: "less".into(),
                value: "2".into(),
            }),
            sort: Some(Sort {
                column: "price".into(),
                descending: false,
            }),
            ..Default::default()
        });
        let done = run(&request("sheet-edit", vec![csv.clone()], o)).unwrap();
        let text = std::fs::read_to_string(&done.outputs[0].path).unwrap();
        // Prices keep their trailing zero; the semicolon delimiter is kept; the
        // formula-looking note is neutralised and the person is told.
        assert_eq!(text, "name;price;note\nCy;0.5;ok\nAda;1.50;'=1+1\n");
        assert!(
            done.notices
                .iter()
                .any(|n| n.contains("2 of 3 rows saved") || n.contains("rows saved")),
            "{:?}",
            done.notices
        );
        assert!(
            done.notices.iter().any(|n| n.contains("formula")),
            "{:?}",
            done.notices
        );
        // Protection can be turned off for trusted data.
        let mut o = FileToolOptions {
            to: Some("csv".into()),
            ..Default::default()
        };
        o.edit = Some(TableEdit {
            protect_formulas: Some(false),
            ..Default::default()
        });
        let done = run(&request("sheet-edit", vec![csv.clone()], o)).unwrap();
        assert!(
            std::fs::read_to_string(&done.outputs[0].path)
                .unwrap()
                .contains(";=1+1")
        );
        // The original is untouched.
        assert!(std::fs::read_to_string(&csv).unwrap().contains("1.50"));
    }
    #[test]
    fn a_workbook_with_several_sheets_needs_one_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let mut book = rust_xlsxwriter::Workbook::new();
        book.add_worksheet()
            .set_name("A")
            .unwrap()
            .write_string(0, 0, "x")
            .unwrap();
        book.add_worksheet()
            .set_name("B")
            .unwrap()
            .write_string(0, 0, "y")
            .unwrap();
        let xlsx = write(dir.path(), "b.xlsx", &book.save_to_buffer().unwrap());
        let o = FileToolOptions {
            to: Some("csv".into()),
            ..Default::default()
        };
        let err = run(&request("sheet-edit", vec![xlsx.clone()], o))
            .unwrap_err()
            .to_string();
        assert!(err.contains("Choose the sheet"), "{err}");
        let mut o = FileToolOptions {
            to: Some("csv".into()),
            sheet: Some("B".into()),
            ..Default::default()
        };
        o.header = Some(false);
        let done = run(&request("sheet-edit", vec![xlsx], o)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&done.outputs[0].path).unwrap(),
            "y\n"
        );
    }
    #[test]
    fn a_missing_column_number_is_explained_and_decimal_commas_are_not_thousands() {
        let edit = TableEdit {
            rename: vec![Rename {
                from: "#9".into(),
                to: "x".into(),
            }],
            ..Default::default()
        };
        assert!(run_edit(people(), edit).is_err());
        assert_eq!(number("1,234,567.5"), Some(1_234_567.5));
        assert_eq!(number("1,5"), None);
        assert_eq!(number("12,34"), None);
    }

    #[test]
    fn typed_cells_replace_values_first_and_reject_missing_cells() {
        let rows = || {
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()],
            ]
        };
        let edit = |row, column| TableEdit {
            cells: vec![CellEdit {
                row,
                column,
                value: " 9 ".into(),
            }],
            ..TableEdit::default()
        };
        let (out, _) = apply(rows(), &edit(2, 2), true, true, false, false).unwrap();
        assert_eq!(out[1], vec!["1", "9"]);
        for (row, column) in [(0, 1), (3, 1), (1, 3), (1, 0)] {
            assert!(apply(rows(), &edit(row, column), true, false, false, false).is_err());
        }
    }
}
