//! Pretty-print and minify without rebuilding the data: only the whitespace
//! between values changes, so numbers keep every digit and XML keeps its
//! order, namespaces, comments and mixed content.
use crate::Error;

/// Indented output grows with the square of the nesting depth, so a small file
/// of brackets could ask for tens of gigabytes. Both limits are far beyond any
/// real document; minifying has neither problem and is not limited.
const MAX_PRETTY_DEPTH: usize = 1000;
const MAX_PRETTY_BYTES: usize = 512 * 1024 * 1024;

pub(crate) fn json(text: &str, pretty: bool, indent: usize) -> Result<String, Error> {
    // Checks the syntax without converting any number.
    serde_json::from_str::<serde::de::IgnoredAny>(text)
        .map_err(|e| Error::InvalidInput(format!("This JSON can't be read: {e}")))?;
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    let mut chars = text.chars().peekable();
    let space = |c: &char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let line = |out: &mut String, depth: usize| {
        if pretty {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', depth * indent));
        }
    };
    while let Some(c) = chars.next() {
        if pretty && out.len() > MAX_PRETTY_BYTES {
            return Err(Error::OverLimit(
                "Indented, this JSON would be over 512 MB. Choose a smaller indent or turn off pretty printing.".into(),
            ));
        }
        if pretty && depth > MAX_PRETTY_DEPTH {
            return Err(Error::InvalidInput(
                "This JSON is nested too deeply to indent safely. Turn off pretty printing to minify it."
                    .into(),
            ));
        }
        match c {
            '"' => {
                out.push(c);
                let mut escaped = false;
                for next in chars.by_ref() {
                    out.push(next);
                    match next {
                        '"' if !escaped => break,
                        '\\' => escaped = !escaped,
                        _ => escaped = false,
                    }
                }
            }
            '{' | '[' => {
                out.push(c);
                while chars.peek().is_some_and(space) {
                    chars.next();
                }
                match chars.next_if(|n| matches!(n, '}' | ']')) {
                    Some(close) => out.push(close),
                    None => {
                        depth += 1;
                        line(&mut out, depth);
                    }
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(if pretty { ": " } else { ":" }),
            c if space(&c) => {}
            c => out.push(c),
        }
    }
    if pretty {
        out.push('\n');
    }
    Ok(out)
}

/// Whether JSON holds a number too long to survive conversion unchanged.
pub(crate) fn has_long_numbers(text: &str) -> bool {
    let mut quoted = false;
    let mut escaped = false;
    let mut token = String::new();
    for c in text.chars().chain([' ']) {
        if quoted {
            quoted = c != '"' || escaped;
            escaped = c == '\\' && !escaped;
        } else if c.is_ascii_digit() || (!token.is_empty() && "+-.eE".contains(c)) || c == '-' {
            token.push(c);
        } else {
            if !token.is_empty() {
                let long = if token.contains(['.', 'e', 'E']) {
                    let mantissa = token.split(['e', 'E']).next().unwrap_or_default();
                    mantissa
                        .chars()
                        .filter(char::is_ascii_digit)
                        .skip_while(|&d| d == '0')
                        .count()
                        > 17
                } else {
                    token.parse::<i64>().is_err() && token.parse::<u64>().is_err()
                };
                if long {
                    return true;
                }
                token.clear();
            }
            quoted = c == '"';
        }
    }
    false
}

pub(crate) fn xml(text: &str, pretty: bool, indent: usize) -> Result<String, Error> {
    let document = super::office::parse(text)?;
    let step = if pretty { indent } else { 0 };
    let newline = if pretty { "\n" } else { "" };
    let mut out = String::with_capacity(text.len());
    // The result is UTF-8, whatever the source declared.
    if text.starts_with("<?xml ")
        && let Some(end) = text.find("?>")
    {
        let mut declaration = text[..end].to_string();
        if let Some(at) = declaration.find("encoding=") {
            let value = at + "encoding=".len();
            if let Some(quote) = declaration[value..].chars().next()
                && let Some(close) = declaration[value + 1..].find(quote)
            {
                declaration.replace_range(value + 1..value + 1 + close, "UTF-8");
            }
        }
        out.push_str(&declaration);
        out.push_str("?>");
        out.push_str(newline);
    }
    // The document type is kept as written, in its place before the root.
    let mut kind = document_type(text);
    for node in document.root().children() {
        if let Some(range) = &kind {
            if range.contains(&node.range().start) {
                continue;
            }
            if range.end <= node.range().start {
                out.push_str(&text[range.clone()]);
                out.push_str(newline);
                kind = None;
            }
        }
        if node.is_element() {
            element(text, node, 0, newline, step, &mut out);
        } else if node.is_comment() || node.is_pi() {
            out.push_str(&text[node.range()]);
        } else {
            continue;
        }
        out.push_str(newline);
    }
    Ok(out)
}

/// Where `<!DOCTYPE …>` stands.
fn document_type(text: &str) -> Option<std::ops::Range<usize>> {
    use xmlparser::Token;
    let mut start = None;
    for token in xmlparser::Tokenizer::from(text) {
        match token.ok()? {
            Token::EmptyDtd { span, .. } => return Some(span.range()),
            Token::DtdStart { span, .. } => start = Some(span.start()),
            Token::DtdEnd { span } => return Some(start?..span.end()),
            Token::ElementStart { .. } => return None,
            _ => {}
        }
    }
    None
}

/// Where the start tag ends: the first `>` outside a quoted attribute.
fn start_tag_end(source: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in source.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

fn element(
    text: &str,
    node: roxmltree::Node,
    depth: usize,
    newline: &str,
    step: usize,
    out: &mut String,
) {
    let range = node.range();
    let source = &text[range.clone()];
    let children: Vec<_> = node.children().filter(|c| !c.is_text()).collect();
    // Only an element holding nothing but other markup may be re-indented:
    // any text, CDATA or entity between children is part of the content.
    let layout = || -> Option<(usize, usize)> {
        if children.is_empty()
            || node
                .attributes()
                .any(|a| a.name() == "space" && a.value() == "preserve")
        {
            return None;
        }
        let open = range.start + start_tag_end(source)?;
        let close = range.start + source.rfind("</")?;
        let mut at = open;
        for child in &children {
            if !text.get(at..child.range().start)?.trim().is_empty() {
                return None;
            }
            at = child.range().end;
        }
        text.get(at..close)?
            .trim()
            .is_empty()
            .then_some((open, close))
    };
    let Some((open, close)) = layout() else {
        out.push_str(source);
        return;
    };
    out.push_str(&text[range.start..open]);
    for child in &children {
        out.push_str(newline);
        out.extend(std::iter::repeat_n(' ', (depth + 1) * step));
        if child.is_element() {
            element(text, *child, depth + 1, newline, step, out);
        } else {
            out.push_str(&text[child.range()]);
        }
    }
    out.push_str(newline);
    out.extend(std::iter::repeat_n(' ', depth * step));
    out.push_str(&text[close..range.end]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_keeps_every_digit_and_key() {
        let source = r#"{"id":12345678901234567890123,"p":0.1000000000000000000001,"e":1e400,"k":1,"k":2,"s":"a, {b}: \"c\"","o":{ },"a":[ ]}"#;
        let pretty = json(source, true, 2).unwrap();
        for kept in [
            "12345678901234567890123",
            "0.1000000000000000000001",
            "1e400",
            "\"k\": 1,",
            "\"k\": 2",
            r#""a, {b}: \"c\"""#,
            "\"o\": {}",
        ] {
            assert!(pretty.contains(kept), "{kept} in {pretty}");
        }
        assert_eq!(
            json(&pretty, false, 2).unwrap(),
            source.replace("{ }", "{}").replace("[ ]", "[]")
        );
        assert!(json("{\"a\":}", true, 2).is_err());
    }
    #[test]
    fn deeply_nested_json_is_not_indented_into_gigabytes() {
        let deep = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(matches!(json(&deep, true, 2), Err(Error::InvalidInput(_))));
        // Minifying grows nothing, so depth does not matter there.
        assert_eq!(json(&deep, false, 2).unwrap(), deep);
        let ordinary = "[".repeat(200) + &"]".repeat(200);
        assert!(json(&ordinary, true, 2).is_ok());
    }
    #[test]
    fn long_numbers_are_noticed() {
        for (text, long) in [
            (
                r#"{"a":18446744073709551615,"b":-1.5e10,"c":"123456789012345678901234"}"#,
                false,
            ),
            (r#"[12345678901234567890123]"#, true),
            (r#"{"p":0.1000000000000000000001}"#, true),
        ] {
            assert_eq!(has_long_numbers(text), long, "{text}");
        }
    }
    #[test]
    fn xml_keeps_its_document_type_and_shortcuts() {
        for kind in [
            r#"<!DOCTYPE r [<!-- a --><!ENTITY n "v1">]>"#,
            r#"<!DOCTYPE r SYSTEM "r.dtd">"#,
        ] {
            let used = if kind.contains("ENTITY") { "&n;" } else { "v1" };
            let source =
                format!("<?xml version=\"1.0\"?><!--b-->{kind}<!--c--><r><i>{used}</i></r>");
            assert_eq!(
                xml(&source, true, 2).unwrap(),
                format!(
                    "<?xml version=\"1.0\"?>\n<!--b-->\n{kind}\n<!--c-->\n<r>\n  <i>{used}</i>\n</r>\n"
                )
            );
        }
    }
    #[test]
    fn xml_changes_only_the_layout() {
        let source = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><!-- keep --><r xmlns:x=\"urn:x\"><a>1</a><b q=\">\">2</b><a>3</a><x:c x:k=\"v\">4</x:c><p>Hello <i>big</i> world</p><d><![CDATA[<raw>]]></d></r>";
        let pretty = xml(source, true, 2).unwrap();
        assert_eq!(
            pretty,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- keep -->\n<r xmlns:x=\"urn:x\">\n  <a>1</a>\n  <b q=\">\">2</b>\n  <a>3</a>\n  <x:c x:k=\"v\">4</x:c>\n  <p>Hello <i>big</i> world</p>\n  <d><![CDATA[<raw>]]></d>\n</r>\n"
        );
        let tight = xml(&pretty, false, 2).unwrap();
        assert_eq!(tight, source.replace("ISO-8859-1", "UTF-8"));
    }
}
