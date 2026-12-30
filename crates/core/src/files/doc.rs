//! A small structured document model shared by every document, e-book and
//! slide conversion: headings, paragraphs, lists, quotes, code, tables and
//! pictures and page breaks with bold, italic, code and link spans.
use super::picture::Picture;
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}
impl Span {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    /// A list item: ordered, nesting level from 0, content.
    Item(bool, u8, Vec<Span>),
    Quote(Vec<Span>),
    Code(String),
    Table(Vec<Vec<String>>),
    Image(Picture),
    Rule,
    PageBreak,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Doc {
    pub title: Option<String>,
    pub blocks: Vec<Block>,
    /// Pictures the source holds in a form that can't be carried over.
    pub lost_pictures: usize,
    /// Parts of the source with text of their own that aren't carried over.
    pub left_out: std::collections::BTreeSet<LeftOut>,
}

pub(crate) fn spans_text(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

impl Doc {
    pub fn words(&self) -> usize {
        self.blocks
            .iter()
            .map(|b| match b {
                Block::Heading(_, s)
                | Block::Paragraph(s)
                | Block::Item(_, _, s)
                | Block::Quote(s) => spans_text(s).split_whitespace().count(),
                Block::Code(c) => c.split_whitespace().count(),
                Block::Table(rows) => rows
                    .iter()
                    .flatten()
                    .map(|c| c.split_whitespace().count())
                    .sum(),
                _ => 0,
            })
            .sum()
    }
    /// The first heading, used when the source names no title.
    pub fn inferred_title(&self) -> Option<String> {
        self.title.clone().or_else(|| {
            self.blocks.iter().find_map(|b| match b {
                Block::Heading(_, s) => Some(spans_text(s)).filter(|t| !t.trim().is_empty()),
                _ => None,
            })
        })
    }
    pub fn append(&mut self, other: Doc, break_between: bool) {
        if break_between && !self.blocks.is_empty() {
            self.blocks.push(Block::PageBreak);
        }
        if self.title.is_none() {
            self.title = other.title;
        }
        self.blocks.extend(other.blocks);
        self.lost_pictures += other.lost_pictures;
        self.left_out.extend(other.left_out);
    }
}

/// Text a document keeps outside its pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LeftOut {
    Headers,
    Comments,
    Charts,
    Diagrams,
    Objects,
    Pictures,
}

/// What an Office or OpenDocument package holds that no reader carries over,
/// from the names of its parts. Pictures count only for spreadsheets.
pub(crate) fn left_out_of(names: &[String]) -> std::collections::BTreeSet<LeftOut> {
    let kind = |name: &String| {
        let (folder, part) = name.split_once('/')?;
        match folder {
            "word" | "ppt" | "xl" => match part {
                _ if part.ends_with(".rels") => None,
                _ if part.starts_with("charts/chart") => Some(LeftOut::Charts),
                _ if part.starts_with("diagrams/data") => Some(LeftOut::Diagrams),
                _ if part.starts_with("embeddings/oleObject") => Some(LeftOut::Objects),
                _ if folder == "xl" && part.starts_with("media/") => Some(LeftOut::Pictures),
                _ if folder != "word"
                    && (part.starts_with("comments") || part.starts_with("threadedComments")) =>
                {
                    Some(LeftOut::Comments)
                }
                _ => None,
            },
            _ if folder.starts_with("Object ") && part == "content.xml" => Some(LeftOut::Objects),
            _ => None,
        }
    };
    names.iter().filter_map(kind).collect()
}

/// The notice for what was left out, if anything was.
pub(crate) fn left_out_notice(parts: &std::collections::BTreeSet<LeftOut>) -> Option<String> {
    let names: Vec<&str> = parts
        .iter()
        .map(|part| match part {
            LeftOut::Headers => "headers and footers",
            LeftOut::Comments => "comments",
            LeftOut::Charts => "charts",
            LeftOut::Diagrams => "SmartArt",
            LeftOut::Objects => "embedded objects",
            LeftOut::Pictures => "pictures",
        })
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "Not carried over, only in the original: {}.",
            names.join(", ")
        )
    })
}

impl Doc {
    /// Notes a header or footer, unless it only counts the pages.
    pub fn header(&mut self, text: &str) {
        if text.chars().any(char::is_alphabetic) {
            self.left_out.insert(LeftOut::Headers);
        }
    }
}

/// Merge adjacent spans with the same style and drop empty ones.
pub(crate) fn tidy(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        if let Some(last) = out.last_mut()
            && last.bold == span.bold
            && last.italic == span.italic
            && last.code == span.code
            && last.link == span.link
        {
            last.text.push_str(&span.text);
            continue;
        }
        out.push(span);
    }
    out
}

// Readers ---------------------------------------------------------------------

/// Plain text: blank lines separate paragraphs; line breaks inside are kept.
pub(crate) fn from_text(text: &str) -> Doc {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut doc = Doc::default();
    for para in text.split("\n\n") {
        let para = para.trim_matches('\n');
        if para.trim().is_empty() {
            continue;
        }
        if para.contains('\u{c}') {
            for (i, part) in para.split('\u{c}').enumerate() {
                if i > 0 {
                    doc.blocks.push(Block::PageBreak);
                }
                if !part.trim().is_empty() {
                    doc.blocks.push(Block::Paragraph(vec![Span::plain(part)]));
                }
            }
            continue;
        }
        doc.blocks.push(Block::Paragraph(vec![Span::plain(para)]));
    }
    doc
}

pub(crate) fn from_markdown(text: &str) -> Doc {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_YAML_STYLE_METADATA_BLOCKS);
    let mut doc = Doc::default();
    let mut spans: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (0u32, 0u32);
    let mut link: Option<String> = None;
    let mut lists: Vec<bool> = Vec::new();
    let mut heading: Option<u8> = None;
    let mut quote = 0u32;
    let mut code: Option<String> = None;
    let mut html: Option<String> = None;
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut cell = String::new();
    let mut in_item = false;
    let flush = |doc: &mut Doc,
                 spans: &mut Vec<Span>,
                 heading: Option<u8>,
                 lists: &[bool],
                 quote: u32,
                 in_item: bool| {
        let content = tidy(std::mem::take(spans));
        if content.is_empty() {
            return;
        }
        let block = if let Some(level) = heading {
            Block::Heading(level, content)
        } else if in_item && !lists.is_empty() {
            Block::Item(
                *lists.last().unwrap(),
                (lists.len() - 1).min(8) as u8,
                content,
            )
        } else if quote > 0 {
            Block::Quote(content)
        } else {
            Block::Paragraph(content)
        };
        doc.blocks.push(block);
    };
    for event in Parser::new_ext(text, options) {
        if let Some(rows) = table.as_mut() {
            match event {
                Event::Start(Tag::TableRow) | Event::Start(Tag::TableHead) => rows.push(Vec::new()),
                Event::End(TagEnd::TableCell) => {
                    if let Some(row) = rows.last_mut() {
                        row.push(std::mem::take(&mut cell));
                    }
                }
                Event::Text(t) | Event::Code(t) => cell.push_str(&t),
                Event::SoftBreak | Event::HardBreak => cell.push(' '),
                Event::End(TagEnd::Table) => {
                    let rows = table.take().unwrap_or_default();
                    doc.blocks.push(Block::Table(
                        rows.into_iter().filter(|r| !r.is_empty()).collect(),
                    ));
                }
                _ => {}
            }
            continue;
        }
        if let Some(buffer) = code.as_mut() {
            match event {
                Event::Text(t) => buffer.push_str(&t),
                Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_)) => {
                    let text = code.take().unwrap_or_default();
                    doc.blocks
                        .push(Block::Code(text.trim_end_matches('\n').to_string()));
                }
                _ => {}
            }
            continue;
        }
        if let Some(buffer) = html.as_mut() {
            match event {
                Event::Html(t) | Event::Text(t) => buffer.push_str(&t),
                Event::End(TagEnd::HtmlBlock) => {
                    let inner = from_html(&html.take().unwrap_or_default());
                    doc.blocks.extend(inner.blocks);
                }
                _ => {}
            }
            continue;
        }
        let style = |text: &str, bold: u32, italic: u32, link: &Option<String>| Span {
            text: text.into(),
            bold: bold > 0,
            italic: italic > 0,
            code: false,
            link: link.clone(),
        };
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                flush(&mut doc, &mut spans, heading, &lists, quote, in_item);
                heading = None;
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item)
            }
            Event::Start(Tag::List(start)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                lists.push(start.is_some());
            }
            Event::End(TagEnd::List(_)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                in_item = true;
            }
            Event::End(TagEnd::Item) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                in_item = !lists.is_empty() && lists.len() > 1;
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                quote += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                quote = quote.saturating_sub(1);
            }
            Event::Start(Tag::HtmlBlock) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                html = Some(String::new());
            }
            // The settings block at the top of a note is shown as written.
            Event::Start(Tag::MetadataBlock(_)) => code = Some(String::new()),
            Event::Start(Tag::CodeBlock(_)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                code = Some(String::new());
            }
            Event::Start(Tag::Table(_)) => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                table = Some(Vec::new());
            }
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => link = Some(dest_url.to_string()),
            Event::End(TagEnd::Link) => link = None,
            Event::Start(Tag::Image { dest_url, .. }) => {
                spans.push(style("[Image: ", bold, italic, &None));
                spans.push(style(&dest_url, bold, italic, &None));
                spans.push(style("] ", bold, italic, &None));
            }
            Event::Text(t) => spans.push(style(&t, bold, italic, &link)),
            Event::Code(t) => spans.push(Span {
                text: t.to_string(),
                code: true,
                link: link.clone(),
                ..Span::default()
            }),
            Event::SoftBreak => spans.push(style(" ", bold, italic, &link)),
            Event::HardBreak => spans.push(style("\n", bold, italic, &link)),
            Event::Rule => {
                flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                doc.blocks.push(Block::Rule);
            }
            Event::InlineHtml(h) => {
                let tag = h.to_ascii_lowercase();
                if tag.starts_with("<br") {
                    spans.push(style("\n", bold, italic, &link));
                } else if tag.contains("page-break") {
                    flush(&mut doc, &mut spans, None, &lists, quote, in_item);
                    doc.blocks.push(Block::PageBreak);
                }
            }
            _ => {}
        }
    }
    flush(&mut doc, &mut spans, heading, &lists, quote, in_item);
    doc
}

/// A web page: its headings, lists, emphasis, links, tables and pictures.
pub(crate) fn from_html(html: &str) -> Doc {
    // Only pictures written into the page itself; nothing else is opened.
    let (html, pictures) = mark_pictures(html, |source| {
        source.starts_with("data:").then(|| source.to_string())
    });
    let mut doc = from_html_marked(&html, pictures);
    super::picture::resolve(&mut doc, data_uri);
    doc
}

const MARK: char = '\u{E000}';

/// Swap each `<img>` that `take` accepts for a numbered mark.
pub(crate) fn mark_pictures(
    html: &str,
    take: impl Fn(&str) -> Option<String>,
) -> (String, Vec<String>) {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut sources = Vec::new();
    let mut done = 0;
    while let Some(found) = lower[done..].find("<im") {
        let start = done + found;
        // `<img>` in HTML, `<image>` inside the SVG that wraps book covers.
        let named = ["<img", "<image"].iter().any(|tag| {
            lower[start..].starts_with(tag)
                && lower[start + tag.len()..].starts_with(|c: char| c.is_whitespace() || c == '/')
        });
        let end = lower[start..].find('>').map(|i| start + i + 1);
        let Some(end) = end else { break };
        let tag = &html[start..end];
        let source = named
            .then(|| {
                ["src", "xlink:href", "href"]
                    .iter()
                    .find_map(|name| attribute(tag, name))
            })
            .flatten()
            .and_then(|s| take(&decode_entities(s)));
        out.push_str(&html[done..start]);
        match source {
            Some(source) => {
                out.push_str(&format!("<p>{MARK}{}{MARK}</p>", sources.len()));
                sources.push(source);
            }
            None => out.push_str(tag),
        }
        done = end;
    }
    out.push_str(&html[done..]);
    (out, sources)
}

/// The quoted value of one attribute of a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        if !lower[..at].ends_with(char::is_whitespace) {
            continue;
        }
        let rest = tag[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=').map(str::trim_start) else {
            continue;
        };
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        return rest[1..].split(quote).next();
    }
    None
}

pub(crate) fn data_uri(source: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let (head, body) = source.strip_prefix("data:")?.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

/// Read marked HTML, putting a picture placeholder wherever a mark was.
pub(crate) fn from_html_marked(html: &str, pictures: Vec<String>) -> Doc {
    let mut doc = super::html::read(html);
    if pictures.is_empty() {
        return doc;
    }
    let mut blocks = Vec::with_capacity(doc.blocks.len());
    for mut block in doc.blocks {
        let mut found = Vec::new();
        let mut take = |text: &mut String| {
            while let Some(start) = text.find(MARK) {
                let rest = &text[start + MARK.len_utf8()..];
                let Some(length) = rest.find(MARK) else { break };
                if let Ok(index) = rest[..length].parse::<usize>() {
                    found.push(index);
                }
                text.replace_range(start..start + length + 2 * MARK.len_utf8(), "");
            }
        };
        match &mut block {
            Block::Heading(_, spans)
            | Block::Paragraph(spans)
            | Block::Item(_, _, spans)
            | Block::Quote(spans) => spans.iter_mut().for_each(|s| take(&mut s.text)),
            Block::Table(rows) => rows.iter_mut().flatten().for_each(&mut take),
            Block::Code(code) => take(code),
            _ => {}
        }
        let empty = matches!(&block, Block::Heading(_, s) | Block::Paragraph(s) | Block::Item(_, _, s) | Block::Quote(s) if spans_text(s).trim().is_empty());
        if !empty {
            blocks.push(block);
        }
        blocks.extend(
            found
                .into_iter()
                .filter_map(|i| pictures.get(i))
                .map(|source| Block::Image(Picture::placeholder(source.clone(), None))),
        );
    }
    doc.blocks = blocks;
    doc
}

/// The few character references that appear in picture addresses.
fn decode_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

// Writers ---------------------------------------------------------------------

pub(crate) fn to_text(doc: &Doc) -> String {
    let mut out = String::new();
    let mut numbers = [0u32; 9];
    for block in &doc.blocks {
        if !matches!(block, Block::Item(..)) {
            numbers = [0; 9];
        }
        match block {
            Block::Heading(_, s) | Block::Paragraph(s) => {
                out.push_str(&spans_text(s));
                out.push_str("\n\n");
            }
            Block::Item(ordered, level, s) => {
                let level = *level as usize;
                numbers[level] = if *ordered { numbers[level] + 1 } else { 0 };
                numbers[level + 1..].iter_mut().for_each(|n| *n = 0);
                out.push_str(&"  ".repeat(level));
                if *ordered {
                    out.push_str(&format!("{}. ", numbers[level]));
                } else {
                    out.push_str("• ");
                }
                out.push_str(&spans_text(s));
                out.push('\n');
            }
            Block::Quote(s) => {
                for line in spans_text(s).lines() {
                    out.push_str("    ");
                    out.push_str(line);
                    out.push('\n');
                }
                out.push('\n');
            }
            Block::Code(c) => {
                out.push_str(c);
                out.push_str("\n\n");
            }
            Block::Table(rows) => {
                for row in rows {
                    out.push_str(&row.join("\t"));
                    out.push('\n');
                }
                out.push('\n');
            }
            Block::Image(_) => {}
            Block::Rule => out.push_str("----------------------------------------\n\n"),
            Block::PageBreak => out.push('\u{c}'),
        }
        if matches!(block, Block::Item(..)) {
            continue;
        }
    }
    fix_list_spacing(out)
}

fn fix_list_spacing(mut out: String) -> String {
    // A paragraph after a list needs a blank line; items themselves stay tight.
    let fixed = out.replace("\n\n\n", "\n\n");
    out.clear();
    out.push_str(fixed.trim_end());
    out.push('\n');
    out
}

fn md_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.chars().enumerate() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|')
            || (i == 0 && matches!(c, '#' | '+' | '-'))
        {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Keep a paragraph such as "1999. A year" from reading as a numbered list.
fn md_paragraph(text: String) -> String {
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &text[digits..];
    if digits > 0 && (rest.starts_with(". ") || rest.starts_with(") ")) {
        format!("{}\\{rest}", &text[..digits])
    } else {
        text
    }
}

fn md_spans(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        let mut text = if span.code {
            let fence = if span.text.contains('`') { "`` " } else { "`" };
            let close = if span.text.contains('`') { " ``" } else { "`" };
            format!("{fence}{}{close}", span.text)
        } else {
            md_escape(&span.text).replace('\n', "  \n")
        };
        let lead = text.len() - text.trim_start().len();
        let trail = text.len() - text.trim_end().len();
        if (span.bold || span.italic) && !text.trim().is_empty() {
            let core = text.trim().to_string();
            let mark = match (span.bold, span.italic) {
                (true, true) => "***",
                (true, false) => "**",
                _ => "*",
            };
            text = format!(
                "{}{mark}{core}{mark}{}",
                " ".repeat(lead),
                " ".repeat(trail)
            );
        }
        if let Some(url) = &span.link {
            text = format!("[{text}](<{url}>)");
        }
        out.push_str(&text);
    }
    out
}

pub(crate) fn to_markdown(doc: &Doc) -> String {
    let mut out = String::new();
    let mut numbers = [0u32; 9];
    let mut last_item = false;
    for block in &doc.blocks {
        let item = matches!(block, Block::Item(..));
        if last_item && !item {
            out.push('\n');
        }
        if !item {
            numbers = [0; 9];
        }
        match block {
            Block::Heading(level, s) => {
                out.push_str(&"#".repeat((*level).clamp(1, 6) as usize));
                out.push(' ');
                out.push_str(&md_spans(s).replace('\n', " "));
                out.push_str("\n\n");
            }
            Block::Paragraph(s) => {
                out.push_str(&md_paragraph(md_spans(s)));
                out.push_str("\n\n");
            }
            Block::Item(ordered, level, s) => {
                let level = *level as usize;
                numbers[level] = if *ordered { numbers[level] + 1 } else { 0 };
                numbers[level + 1..].iter_mut().for_each(|n| *n = 0);
                out.push_str(&"    ".repeat(level));
                if *ordered {
                    out.push_str(&format!("{}. ", numbers[level]));
                } else {
                    out.push_str("- ");
                }
                out.push_str(&md_spans(s).replace('\n', " "));
                out.push('\n');
            }
            Block::Quote(s) => {
                for line in md_spans(s).lines() {
                    out.push_str("> ");
                    out.push_str(line);
                    out.push('\n');
                }
                out.push('\n');
            }
            Block::Code(c) => {
                let fence = if c.contains("```") { "~~~~" } else { "```" };
                out.push_str(&format!("{fence}\n{c}\n{fence}\n\n"));
            }
            Block::Table(rows) => {
                let width = rows.iter().map(Vec::len).max().unwrap_or(0);
                if width > 0 {
                    for (i, row) in rows.iter().enumerate() {
                        out.push('|');
                        for col in 0..width {
                            let cell = row.get(col).map(String::as_str).unwrap_or("");
                            out.push(' ');
                            out.push_str(&md_escape(cell).replace('\n', " "));
                            out.push_str(" |");
                        }
                        out.push('\n');
                        if i == 0 {
                            out.push('|');
                            out.push_str(&" --- |".repeat(width));
                            out.push('\n');
                        }
                    }
                    out.push('\n');
                }
            }
            Block::Image(_) => {}
            Block::Rule => out.push_str("---\n\n"),
            Block::PageBreak => out.push_str("<div style=\"page-break-after: always\"></div>\n\n"),
        }
        last_item = item;
    }
    let trimmed = out.trim_end();
    format!("{trimmed}\n")
}

pub(crate) fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 forbids most control characters.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

fn safe_url(url: &str) -> Option<&str> {
    let lower = url.trim().to_ascii_lowercase();
    let scheme_ok = !lower.contains(':')
        || ["http:", "https:", "mailto:", "tel:", "#"]
            .iter()
            .any(|s| lower.starts_with(s));
    scheme_ok.then_some(url.trim())
}

fn html_spans(spans: &[Span]) -> String {
    let mut out = String::new();
    for span in spans {
        let mut text = escape_xml(&span.text).replace('\n', "<br>");
        if span.code {
            text = format!("<code>{text}</code>");
        }
        if span.italic {
            text = format!("<em>{text}</em>");
        }
        if span.bold {
            text = format!("<strong>{text}</strong>");
        }
        if let Some(url) = span.link.as_deref().and_then(safe_url) {
            text = format!("<a href=\"{}\">{text}</a>", escape_xml(url));
        }
        out.push_str(&text);
    }
    out
}

pub(crate) fn to_html(doc: &Doc) -> String {
    let title = doc.inferred_title().unwrap_or_else(|| "Document".into());
    let mut body = String::new();
    let mut open: Vec<bool> = Vec::new();
    let close_lists = |body: &mut String, open: &mut Vec<bool>, to: usize| {
        while open.len() > to {
            let ordered = open.pop().unwrap();
            body.push_str(if ordered {
                "</li></ol>\n"
            } else {
                "</li></ul>\n"
            });
        }
    };
    for block in &doc.blocks {
        if let Block::Item(ordered, level, s) = block {
            let depth = *level as usize + 1;
            if open.len() > depth {
                close_lists(&mut body, &mut open, depth);
                body.push_str("</li>\n");
            } else if open.len() == depth {
                body.push_str("</li>\n");
            }
            while open.len() < depth {
                body.push_str(if *ordered { "<ol>\n" } else { "<ul>\n" });
                open.push(*ordered);
            }
            body.push_str("<li>");
            body.push_str(&html_spans(s));
            continue;
        }
        close_lists(&mut body, &mut open, 0);
        match block {
            Block::Heading(level, s) => {
                let l = (*level).clamp(1, 6);
                body.push_str(&format!("<h{l}>{}</h{l}>\n", html_spans(s)));
            }
            Block::Paragraph(s) => body.push_str(&format!("<p>{}</p>\n", html_spans(s))),
            Block::Quote(s) => body.push_str(&format!(
                "<blockquote><p>{}</p></blockquote>\n",
                html_spans(s)
            )),
            Block::Code(c) => {
                body.push_str(&format!("<pre><code>{}</code></pre>\n", escape_xml(c)))
            }
            Block::Table(rows) => {
                body.push_str("<table>\n");
                for (i, row) in rows.iter().enumerate() {
                    body.push_str("<tr>");
                    for cell in row {
                        let tag = if i == 0 { "th" } else { "td" };
                        body.push_str(&format!("<{tag}>{}</{tag}>", escape_xml(cell)));
                    }
                    body.push_str("</tr>\n");
                }
                body.push_str("</table>\n");
            }
            Block::Image(p) => {
                use base64::Engine;
                let (w, _) = p.fit(552.0, 900.0);
                body.push_str(&format!(
                    "<p><img src=\"data:{};base64,{}\" alt=\"{}\" style=\"width:{:.0}px;max-width:100%;height:auto\"></p>\n",
                    p.mime(),
                    base64::engine::general_purpose::STANDARD.encode(p.data.as_slice()),
                    escape_xml(&p.alt),
                    w / 0.75,
                ));
            }
            Block::Rule => body.push_str("<hr>\n"),
            Block::PageBreak => body.push_str("<div class=\"page-break\"></div>\n"),
            Block::Item(..) => {}
        }
    }
    close_lists(&mut body, &mut open, 0);
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<style>\nbody{{font:16px/1.6 -apple-system,\"Segoe UI\",Roboto,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem;color:#1d1d1f}}\ntable{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:.3rem .6rem;text-align:left}}\npre{{background:#f4f4f6;padding:.8rem;overflow:auto}}blockquote{{border-left:3px solid #ccc;margin-left:0;padding-left:1rem;color:#555}}\n.page-break{{page-break-after:always}}\n</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape_xml(&title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_round_trips_structure() {
        let doc = from_markdown(
            "# Title\n\nSome **bold** and *it* with [a link](https://x.y).\n\n- one\n- two\n    1. nested\n\n> quoted\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
        );
        assert_eq!(doc.blocks[0], Block::Heading(1, vec![Span::plain("Title")]));
        let Block::Paragraph(spans) = &doc.blocks[1] else {
            panic!()
        };
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(
            spans
                .iter()
                .any(|s| s.link.as_deref() == Some("https://x.y"))
        );
        assert!(
            doc.blocks
                .contains(&Block::Item(false, 0, vec![Span::plain("one")]))
        );
        assert!(
            doc.blocks
                .contains(&Block::Item(true, 1, vec![Span::plain("nested")]))
        );
        assert!(doc.blocks.contains(&Block::Code("code".into())));
        assert!(doc.blocks.contains(&Block::Table(vec![
            vec!["a".into(), "b".into()],
            vec!["1".into(), "2".into()]
        ])));
        let md = to_markdown(&doc);
        assert_eq!(from_markdown(&md).blocks, doc.blocks);
        let html = to_html(&doc);
        assert!(html.contains("<h1>Title</h1>") && html.contains("<strong>bold</strong>"));
        assert!(html.contains("<ol>") && html.contains("<table>"));
        let text = to_text(&doc);
        assert!(text.contains("• one") && text.contains("1. nested"));
        assert_eq!(doc.words(), 17);
    }
    #[test]
    fn html_reads_headings_lists_and_title() {
        let doc = from_html(
            "<html><head><title>T &amp; C</title></head><body><h2>Hello</h2><p>A <b>b</b></p><ul><li>x</li></ul><script>alert(1)</script></body></html>",
        );
        assert_eq!(doc.title.as_deref(), Some("T & C"));
        assert!(matches!(&doc.blocks[0], Block::Heading(_, s) if spans_text(s) == "Hello"));
        let text = to_text(&doc);
        assert!(text.contains("x") && !text.contains("alert"));
    }
    #[test]
    fn unsafe_links_are_dropped_from_html() {
        let mut doc = Doc::default();
        doc.blocks.push(Block::Paragraph(vec![Span {
            text: "x".into(),
            link: Some("javascript:alert(1)".into()),
            ..Span::default()
        }]));
        assert!(!to_html(&doc).contains("javascript"));
    }
    #[test]
    fn markdown_with_embedded_html_loses_nothing() {
        let doc = from_markdown(
            "<div align=\"center\">\n  <h2>Centred</h2>\n  <p>inside html</p>\n</div>\n\nText<br>next\n",
        );
        let text = to_text(&doc);
        for kept in ["Centred", "inside html", "Text\nnext"] {
            assert!(text.contains(kept), "{kept} in {text:?}");
        }
    }
}
