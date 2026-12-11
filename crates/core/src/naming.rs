use crate::{Error, Format};
use std::{ffi::OsString, path::Path};

fn invalid() -> Error {
    Error::InvalidOptions("Use a filename template with {name}, {width}, {height}, {format} or {n}; no paths or reserved filename characters. The expanded name must fit 240 bytes.".into())
}
pub(crate) fn safe_stem(value: &str) -> bool {
    let root = value
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    let device = matches!(root.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            root.strip_prefix(prefix).is_some_and(|n| {
                matches!(
                    n,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
    !value.is_empty()
        && value.len() <= 240
        && !value.ends_with(['.', ' '])
        && !device
        && !value
            .chars()
            .any(|c| c.is_control() || "/\\<>:\"|?*".contains(c))
}
/// A file name for a name that came from inside a document, such as a sheet
/// name, usable on every system.
pub(crate) fn portable_stem(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if out.len() + c.len_utf8() > 200 {
            break;
        }
        out.push(if c.is_control() || "/\\<>:\"|?*".contains(c) {
            '_'
        } else {
            c
        });
    }
    let mut out = out.trim_end_matches([' ', '.']).to_string();
    if !safe_stem(&out) || out.starts_with('.') {
        out.insert(0, '_');
    }
    out
}
fn expand(
    template: &str,
    mut token: impl FnMut(&str) -> Result<String, Error>,
) -> Result<String, Error> {
    if template.len() > 240 {
        return Err(invalid());
    }
    let mut result = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        let literal = &rest[..at];
        if literal.contains('}') {
            return Err(invalid());
        }
        result.push_str(literal);
        rest = &rest[at + 1..];
        let end = rest.find('}').ok_or_else(invalid)?;
        result.push_str(&token(&rest[..end])?);
        rest = &rest[end + 1..];
        if result.len() > 240 {
            return Err(invalid());
        }
    }
    if rest.contains('}') {
        return Err(invalid());
    }
    result.push_str(rest);
    if !safe_stem(&result) {
        return Err(invalid());
    }
    Ok(result)
}
pub(crate) fn validate(template: &str) -> Result<(), Error> {
    expand(template, |token| match token {
        "name" | "width" | "height" | "format" | "n" => Ok("image".into()),
        _ => Err(invalid()),
    })
    .map(|_| ())
}
pub(crate) fn render(
    template: Option<&str>,
    input: &Path,
    width: u32,
    height: u32,
    format: Format,
    index: u32,
) -> Result<Option<OsString>, Error> {
    template
        .map(|template| {
            expand(template, |token| {
                Ok(match token {
                    "name" => input
                        .file_stem()
                        .and_then(|v| v.to_str())
                        .ok_or_else(invalid)?
                        .into(),
                    "width" => width.to_string(),
                    "height" => height.to_string(),
                    "format" => format.extension().into(),
                    "n" => index.to_string(),
                    _ => return Err(invalid()),
                })
            })
            .map(OsString::from)
        })
        .transpose()
}
