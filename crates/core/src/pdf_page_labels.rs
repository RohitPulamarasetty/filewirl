//! PDF catalogue navigation labels. These follow the copied page and are
//! independent of output positions and the text printed on the page.
use lopdf::{Dictionary, Document, Object, decode_text_string, dictionary};
use std::collections::{BTreeMap, HashSet};

const MAX_NODES: usize = 100_000;
const LABEL_CHARS: usize = 96;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Decimal,
    UpperRoman,
    LowerRoman,
    UpperLetters,
    LowerLetters,
}
impl Style {
    fn read(name: &[u8]) -> Option<Self> {
        match name {
            b"D" => Some(Self::Decimal),
            b"R" => Some(Self::UpperRoman),
            b"r" => Some(Self::LowerRoman),
            b"A" => Some(Self::UpperLetters),
            b"a" => Some(Self::LowerLetters),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Decimal => "D",
            Self::UpperRoman => "R",
            Self::LowerRoman => "r",
            Self::UpperLetters => "A",
            Self::LowerLetters => "a",
        }
    }

    fn display(self, number: i64, limit: usize) -> String {
        match self {
            Self::Decimal => number.to_string(),
            Self::UpperRoman | Self::LowerRoman => {
                let mut number = number.min((limit as i64 + 1) * 1_000);
                let mut text = String::new();
                for (value, numeral) in [
                    (1000, "M"),
                    (900, "CM"),
                    (500, "D"),
                    (400, "CD"),
                    (100, "C"),
                    (90, "XC"),
                    (50, "L"),
                    (40, "XL"),
                    (10, "X"),
                    (9, "IX"),
                    (5, "V"),
                    (4, "IV"),
                    (1, "I"),
                ] {
                    if number >= value {
                        text.push_str(&numeral.repeat((number / value) as usize));
                        number %= value;
                    }
                }
                if self == Self::LowerRoman {
                    text.make_ascii_lowercase();
                }
                text
            }
            Self::UpperLetters | Self::LowerLetters => {
                let first = if self == Self::UpperLetters {
                    b'A'
                } else {
                    b'a'
                };
                let zero_based = number - 1;
                let letter = char::from(first + (zero_based % 26) as u8);
                std::iter::repeat_n(letter, (zero_based / 26 + 1).min(limit as i64 + 1) as usize)
                    .collect()
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Label<'a> {
    prefix: Option<&'a Object>,
    style: Option<Style>,
    number: i64,
}

impl Label<'_> {
    fn offset(self, pages: usize) -> Self {
        Self {
            number: if self.style.is_some() {
                self.number.saturating_add(pages as i64)
            } else {
                1
            },
            ..self
        }
    }

    fn display(self) -> String {
        let mut text = String::new();
        if let Some(prefix) = self
            .prefix
            .and_then(|prefix| decode_text_string(prefix).ok())
        {
            text.extend(
                prefix
                    .chars()
                    .filter(|ch| !ch.is_control())
                    .take(LABEL_CHARS + 1),
            );
        }
        if let Some(style) = self.style {
            text.push_str(&style.display(self.number, LABEL_CHARS));
        }
        if text.chars().count() > LABEL_CHARS {
            text = text.chars().take(LABEL_CHARS).collect();
            text.push('…');
        }
        text
    }

    fn dictionary(self) -> Dictionary {
        let mut dict = Dictionary::new();
        if let Some(prefix) = self.prefix {
            dict.set("P", prefix.clone());
        }
        if let Some(style) = self.style {
            dict.set("S", style.name());
            if self.number != 1 {
                dict.set("St", self.number);
            }
        }
        dict
    }
}

#[derive(Default)]
pub(crate) struct Labels<'a> {
    rules: BTreeMap<usize, Label<'a>>,
    malformed: bool,
}

fn value<'a>(doc: &'a Document, dict: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    doc.dereference(dict.get(key).ok()?)
        .ok()
        .map(|(_, value)| value)
}

impl<'a> Labels<'a> {
    pub(crate) fn read(doc: &'a Document, page_count: usize) -> Self {
        let Some(catalog) = doc.catalog().ok() else {
            return Self::default();
        };
        let Ok(root) = catalog.get(b"PageLabels") else {
            return Self::default();
        };
        let mut labels = Self::default();
        let mut pending = vec![root];
        let mut visited = HashSet::new();
        let mut remaining = MAX_NODES;
        while let Some(node) = pending.pop() {
            if remaining == 0 {
                labels.malformed = true;
                break;
            }
            remaining -= 1;
            if let Ok(id) = node.as_reference()
                && !visited.insert(id)
            {
                labels.malformed = true;
                continue;
            }
            let Some(node) = doc
                .dereference(node)
                .ok()
                .and_then(|(_, node)| node.as_dict().ok())
            else {
                labels.malformed = true;
                continue;
            };
            if let Some(kids) = value(doc, node, b"Kids").and_then(|kids| kids.as_array().ok()) {
                let room = remaining.saturating_sub(pending.len());
                pending.extend(kids.iter().take(room));
                labels.malformed |= kids.len() > room;
            }
            if let Some(nums) = value(doc, node, b"Nums").and_then(|nums| nums.as_array().ok()) {
                let (pairs, remainder) = nums.as_chunks::<2>();
                labels.malformed |= !remainder.is_empty() || pairs.len() > remaining;
                for [index, rule] in pairs.iter().take(remaining) {
                    if let Some((index, rule)) = read_rule(doc, index, rule, page_count) {
                        labels.malformed |= labels.rules.insert(index, rule).is_some();
                    } else {
                        labels.malformed = true;
                    }
                }
                remaining = remaining.saturating_sub(pairs.len());
            }
        }
        labels.malformed |= !labels.rules.contains_key(&0);
        labels
    }

    fn at(&self, page: usize) -> Option<Label<'a>> {
        let (&index, &rule) = self.rules.range(..=page).next_back()?;
        Some(rule.offset(page - index))
    }
}

fn read_rule<'a>(
    doc: &'a Document,
    index: &Object,
    rule: &'a Object,
    page_count: usize,
) -> Option<(usize, Label<'a>)> {
    let index = usize::try_from(index.as_i64().ok()?).ok()?;
    if index >= page_count {
        return None;
    }
    let rule = doc.dereference(rule).ok()?.1.as_dict().ok()?;
    let prefix = if rule.has(b"P") {
        let prefix = value(doc, rule, b"P")?;
        // Keep copied metadata bounded even if a file has an enormous string.
        if prefix.as_str().ok()?.len() > 4096 {
            return None;
        }
        Some(prefix)
    } else {
        None
    };
    let style = if rule.has(b"S") {
        Some(Style::read(value(doc, rule, b"S")?.as_name().ok()?)?)
    } else {
        None
    };
    let number = if rule.has(b"St") {
        value(doc, rule, b"St")?.as_i64().ok()?
    } else {
        1
    };
    if number < 1 || number > i64::MAX - page_count as i64 {
        return None;
    }
    Some((
        index,
        Label {
            prefix,
            style,
            number,
        },
    ))
}

pub(crate) fn display(doc: &Document, count: usize) -> Vec<Option<String>> {
    let labels = Labels::read(doc, count);
    if labels.rules.is_empty() {
        return Vec::new();
    }
    (0..count)
        .map(|index| labels.at(index).map(Label::display))
        .collect()
}

/// Writes the label ranges in output order. Pages without an explicit source
/// label use the new output position, even between two custom label ranges.
/// Returns whether any contributing source had an unreadable label tree.
pub(crate) fn carry(
    dest: &mut Document,
    input: &[Labels<'_>],
    picks: &[(usize, usize, u16)],
) -> lopdf::Result<bool> {
    let mut ranges = Vec::new();
    let mut current: Option<(usize, Label<'_>)> = None;
    let mut has_label = false;
    let mut malformed = false;
    for (position, &(source, page, _)) in picks.iter().enumerate() {
        let label = if let Some(labels) = input.get(source) {
            malformed |= labels.malformed;
            let explicit = labels.at(page);
            has_label |= explicit.is_some();
            explicit.unwrap_or(Label {
                prefix: None,
                style: Some(Style::Decimal),
                number: position as i64 + 1,
            })
        } else {
            // An inserted blank page has no label of its own.
            Label {
                prefix: None,
                style: None,
                number: 1,
            }
        };
        if !current.is_some_and(|(start, rule)| rule.offset(position - start) == label) {
            ranges.push(Object::Integer(position as i64));
            ranges.push(Object::Dictionary(label.dictionary()));
            current = Some((position, label));
        }
    }
    let catalog = dest.catalog_mut()?;
    if has_label {
        catalog.set("PageLabels", dictionary! { "Nums" => ranges });
    } else {
        catalog.remove(b"PageLabels");
    }
    Ok(malformed)
}
