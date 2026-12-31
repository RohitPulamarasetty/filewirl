//! Where a PDF's words are, so they can be marked by selecting or searching.
//!
//! Only text stored as text is found. Words inside pictures, words drawn as
//! shapes and slanted text are not, and callers must say so.
use super::{MAX_EDIT_PAGES, PdfEditOperation, PdfRect, options_error};
use crate::files::pdf_text::{self, Word};
use crate::{Cancellation, Error, pdf_tools};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_QUERY: usize = 200;
const MAX_MATCHES: usize = 2000;
const MAX_WORDS: usize = 20_000;
/// Words joined when looking for a number or phrase split by spaces.
const MAX_JOIN: usize = 12;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfTextKind {
    /// The words in `query`.
    #[default]
    Words,
    Email,
    Phone,
    /// Payment card numbers that pass their check digit.
    Card,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PdfTextFind {
    pub kind: PdfTextKind,
    pub query: String,
    pub match_case: bool,
    /// Match complete words only, rather than any part of one.
    pub whole_words: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfEditTextRequest {
    pub protocol: u8,
    /// Always `pdf_edit_text`.
    pub operation: PdfEditOperation,
    pub input: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Lists the words of this 1-based page.
    #[serde(default)]
    pub page: Option<u32>,
    /// Searches every page.
    #[serde(default)]
    pub find: Option<PdfTextFind>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfTextWord {
    pub text: String,
    pub rect: PdfRect,
    pub line: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdfTextMatch {
    pub page: u32,
    /// One rectangle per line the match covers.
    pub rects: Vec<PdfRect>,
    /// The matched words as written in the file.
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PdfTextFound {
    pub words: Vec<PdfTextWord>,
    pub matches: Vec<PdfTextMatch>,
    /// There were more matches than are listed.
    pub truncated: bool,
    /// Pages with no text at all, such as scans, where a search finds nothing.
    pub pages_without_text: Vec<u32>,
}

fn rect([x, y, width, height]: [f32; 4]) -> PdfRect {
    PdfRect {
        x,
        y,
        width: width.min(1.0 - x),
        height: height.min(1.0 - y),
    }
}

/// Reads word positions on one page, or finds text on all of them.
pub fn read_pdf_text(
    request: &PdfEditTextRequest,
    cancel: &Cancellation,
) -> Result<PdfTextFound, Error> {
    if request.protocol != 1 || request.operation != PdfEditOperation::PdfEditText {
        return Err(options_error("Unsupported operation protocol."));
    }
    if request.page.is_some() == request.find.is_some() {
        return Err(options_error("Choose a page to read or text to find."));
    }
    let wanted = request.find.as_ref().map(Query::new).transpose()?;
    let mut budget = crate::max_pdf_bytes();
    let (_, _, bytes) = pdf_tools::read_pdf(&request.input, &mut budget, cancel)?;
    let pdf = pdf_text::open(bytes, request.password.as_deref())?;
    let total = pdf.pages().len();
    if total > MAX_EDIT_PAGES {
        return Err(Error::InvalidInput(format!(
            "These tools open PDFs with up to {MAX_EDIT_PAGES} pages."
        )));
    }
    let mut found = PdfTextFound::default();
    if let Some(page) = request.page {
        if page == 0 || page as usize > total {
            return Err(options_error("A page number is outside this PDF."));
        }
        let mut words = pdf_text::page_words(&pdf, page);
        found.truncated = words.len() > MAX_WORDS;
        words.truncate(MAX_WORDS);
        found.words = words
            .into_iter()
            .map(|w| PdfTextWord {
                text: w.text,
                rect: rect(w.area),
                line: w.line,
            })
            .collect();
        return Ok(found);
    }
    let Some(query) = wanted else {
        return Ok(found);
    };
    for page in 1..=total as u32 {
        cancel.check()?;
        let words = pdf_text::page_words(&pdf, page);
        if words.is_empty() {
            found.pages_without_text.push(page);
        }
        for span in query.spans(&words) {
            if found.matches.len() == MAX_MATCHES {
                found.truncated = true;
                return Ok(found);
            }
            found.matches.push(PdfTextMatch {
                page,
                rects: cover(&words, &span),
                text: words[span.first..=span.last]
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            });
        }
    }
    Ok(found)
}

/// Words `first..=last`, and how much of the outer words is part of the match.
struct Span {
    first: usize,
    last: usize,
    /// Share of the first word before the match and of the last word up to its
    /// end. Letter widths vary, so cuts are widened by a letter's share.
    from: f32,
    to: f32,
}

/// One rectangle per line of the span.
fn cover(words: &[Word], span: &Span) -> Vec<PdfRect> {
    let mut rows: Vec<(u32, [f32; 4])> = Vec::new();
    for (i, word) in words
        .iter()
        .enumerate()
        .take(span.last + 1)
        .skip(span.first)
    {
        let [x, y, w, h] = word.area;
        // A word written sideways is covered whole.
        let sideways = h > w * 1.5 && word.text.chars().count() > 1;
        let start = if i == span.first && !sideways {
            x + w * span.from
        } else {
            x
        };
        let end = if i == span.last && !sideways {
            x + w * span.to
        } else {
            x + w
        };
        let next = [start, y, end, y + h];
        match rows.last_mut() {
            Some((line, area)) if *line == word.line => {
                *area = [
                    area[0].min(next[0]),
                    area[1].min(next[1]),
                    area[2].max(next[2]),
                    area[3].max(next[3]),
                ];
            }
            _ => rows.push((word.line, next)),
        }
    }
    rows.into_iter()
        .map(|(_, [a, b, c, d])| rect([a, b, c - a, d - b]))
        .collect()
}

struct Query {
    kind: PdfTextKind,
    needle: String,
    match_case: bool,
    whole_words: bool,
}

fn folded(text: &str, keep: bool) -> String {
    if keep {
        text.to_owned()
    } else {
        text.to_lowercase()
    }
}

fn phone(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let shaped = text
        .chars()
        .all(|c| c.is_ascii_digit() || " +-().\u{a0}\u{2011}\u{2013}".contains(c));
    let marked = text.starts_with('+') || text.contains(['-', '(', ' ', '.', '\u{2011}']);
    // A date or decimal has the same characters but fewer digits.
    shaped && (9..=15).contains(&digits) && (marked || digits == 10)
}

fn card(text: &str) -> bool {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    let shaped = text
        .chars()
        .all(|c| c.is_ascii_digit() || c == ' ' || c == '-');
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| match (i % 2, d * 2) {
            (0, _) => d,
            (_, twice) if twice > 9 => twice - 9,
            (_, twice) => twice,
        })
        .sum();
    shaped && (13..=19).contains(&digits.len()) && sum.is_multiple_of(10)
}

fn email(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    let plain = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    !name.is_empty()
        && name.chars().all(plain)
        && domain.contains('.')
        && domain
            .split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
}

const AROUND: &[char] = &[
    ',', ';', ':', '(', ')', '[', ']', '<', '>', '"', '\'', '.', '“', '”', '!', '?',
];

impl Query {
    fn new(find: &PdfTextFind) -> Result<Self, Error> {
        let needle = find.query.split_whitespace().collect::<Vec<_>>().join(" ");
        if find.kind == PdfTextKind::Words
            && (needle.is_empty() || needle.chars().count() > MAX_QUERY)
        {
            return Err(options_error("Type 1 to 200 characters to find."));
        }
        Ok(Self {
            kind: find.kind,
            needle: folded(&needle, find.match_case),
            match_case: find.match_case,
            whole_words: find.whole_words,
        })
    }

    fn spans(&self, words: &[Word]) -> Vec<Span> {
        match self.kind {
            PdfTextKind::Words => self.phrases(words),
            PdfTextKind::Email => words
                .iter()
                .enumerate()
                .filter(|(_, w)| {
                    let core = w.text.trim_matches(AROUND);
                    email(core.strip_prefix("mailto:").unwrap_or(core))
                })
                .map(|(i, _)| Span {
                    first: i,
                    last: i,
                    from: 0.0,
                    to: 1.0,
                })
                .collect(),
            PdfTextKind::Phone => numbers(words, phone),
            PdfTextKind::Card => numbers(words, card),
        }
    }

    /// The needle anywhere in the page's words joined by single spaces.
    fn phrases(&self, words: &[Word]) -> Vec<Span> {
        let mut text = String::new();
        // Byte offset where each word starts.
        let mut starts = Vec::with_capacity(words.len());
        let folded: Vec<String> = words
            .iter()
            .map(|w| folded(&w.text, self.match_case))
            .collect();
        for word in &folded {
            if !text.is_empty() {
                text.push(' ');
            }
            starts.push(text.len());
            text.push_str(word);
        }
        let mut spans = Vec::new();
        let mut at = 0;
        while let Some(offset) = text[at..].find(&self.needle) {
            let (from, to) = (at + offset, at + offset + self.needle.len());
            at = to;
            if self.whole_words {
                let joined = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                if joined(text[..from].chars().next_back()) || joined(text[to..].chars().next()) {
                    continue;
                }
            }
            let first = starts.partition_point(|&s| s <= from) - 1;
            let last = starts.partition_point(|&s| s < to) - 1;
            let share = |word: usize, byte: usize, extra: isize| {
                let whole = folded[word].chars().count() as f32;
                let before = folded[word][..byte - starts[word]].chars().count() as f32;
                ((before + extra as f32 * 0.6) / whole).clamp(0.0, 1.0)
            };
            spans.push(Span {
                first,
                last,
                from: if from == starts[first] {
                    0.0
                } else {
                    share(first, from, -1)
                },
                to: if to == starts[last] + folded[last].len() {
                    1.0
                } else {
                    share(last, to, 1)
                },
            });
        }
        spans
    }
}

/// The longest runs of words on one line that satisfy `accept` together.
fn numbers(words: &[Word], accept: fn(&str) -> bool) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut first = 0;
    while first < words.len() {
        let mut best = None;
        let mut joined = String::new();
        for last in first..words.len().min(first + MAX_JOIN) {
            if words[last].line != words[first].line {
                break;
            }
            if last > first {
                joined.push(' ');
            }
            joined.push_str(&words[last].text);
            if accept(joined.trim_matches(&[',', ';', ':', '.', '"'][..])) {
                best = Some(last);
            }
        }
        if let Some(last) = best {
            spans.push(Span {
                first,
                last,
                from: 0.0,
                to: 1.0,
            });
            first = last;
        }
        first += 1;
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_accept_real_shapes_only() {
        assert!(email("ada.l+x@example.co.uk") && !email("ada@home") && !email("a@b..c"));
        assert!(phone("+91 98765 43210") && phone("(020) 7946-0958") && phone("9876543210"));
        assert!(!phone("2026-12-22") && !phone("3.14") && !phone("A123456789"));
        assert!(card("4111 1111 1111 1111") && !card("4111 1111 1111 1112"));
    }
}
