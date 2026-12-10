//! HTML into the shared document model, from the HTML5 tokenizer: headings,
//! paragraphs, lists, quotes, preformatted text, tables, emphasis and links.
//! Scripts, styles and hidden elements are left out, and nothing is fetched.
use super::doc::{Block, Doc, Span, tidy};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, StartTag, Tag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer,
    TokenizerOpts, states::RawKind,
};
use std::cell::RefCell;

pub(crate) fn read(html: &str) -> Doc {
    let tokenizer = Tokenizer::new(Sink(RefCell::default()), TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner().finish()
}

struct Sink(RefCell<Builder>);

impl TokenSink for Sink {
    type Handle = ();
    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut builder = self.0.borrow_mut();
        match token {
            TagToken(tag) => return builder.tag(&tag),
            Token::CharacterTokens(text) => builder.text(&text),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

#[derive(Default)]
struct Table {
    rows: Vec<Vec<String>>,
    cell: Option<String>,
    span: usize,
}

#[derive(Default)]
struct Builder {
    doc: Doc,
    spans: Vec<Span>,
    bold: u32,
    italic: u32,
    code: u32,
    quote: u32,
    link: Option<String>,
    heading: Option<u8>,
    /// Open lists: whether numbered, and whether an item is open.
    lists: Vec<(bool, bool)>,
    tables: Vec<Table>,
    pre: Option<String>,
    /// Inside a hidden element: its name and how deeply it nests itself.
    hidden: Option<(String, u32)>,
    /// Text of `<script>`, `<style>` or `<title>` being passed over.
    raw: Option<String>,
    in_title: bool,
}

fn attribute(tag: &Tag, name: &str) -> Option<String> {
    tag.attrs
        .iter()
        .find(|a| &*a.name.local == name)
        .map(|a| a.value.to_string())
}

fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

impl Builder {
    fn tag(&mut self, tag: &Tag) -> TokenSinkResult<()> {
        let name = &*tag.name;
        let start = tag.kind == StartTag;
        if let Some(open) = &self.raw {
            if !start && name == open {
                self.raw = None;
                self.in_title = false;
            }
            return TokenSinkResult::Continue;
        }
        if start {
            let kind = match name {
                "script" => Some(RawKind::ScriptData),
                "style" | "noframes" | "iframe" | "xmp" => Some(RawKind::Rawtext),
                "title" | "textarea" => Some(RawKind::Rcdata),
                _ => None,
            };
            if let Some(kind) = kind
                && !tag.self_closing
            {
                self.raw = Some(name.to_string());
                self.in_title = name == "title" && self.doc.title.is_none();
                return TokenSinkResult::RawData(kind);
            }
        }
        if let Some((outer, depth)) = &mut self.hidden {
            if name == outer {
                if start {
                    *depth += 1;
                } else if *depth == 0 {
                    self.hidden = None;
                } else {
                    *depth -= 1;
                }
            }
            return TokenSinkResult::Continue;
        }
        let style = start
            .then(|| attribute(tag, "style"))
            .flatten()
            .map(|s| s.to_ascii_lowercase().replace(' ', ""));
        if start
            && !is_void(name)
            && !tag.self_closing
            && (name == "template"
                || attribute(tag, "hidden").is_some()
                || style.as_deref().is_some_and(|s| s.contains("display:none")))
        {
            self.hidden = Some((name.to_string(), 0));
            return TokenSinkResult::Continue;
        }
        if let Some(buffer) = &mut self.pre {
            match name {
                "pre" if !start => {
                    let text = self.pre.take().unwrap_or_default();
                    // A newline right after <pre> is part of the markup.
                    let text = text.strip_prefix('\n').unwrap_or(&text);
                    self.doc
                        .blocks
                        .push(Block::Code(text.trim_end_matches('\n').to_string()));
                }
                "br" => buffer.push('\n'),
                _ => {}
            }
            return TokenSinkResult::Continue;
        }
        let page_break = start
            && (attribute(tag, "class")
                .is_some_and(|c| c.split_whitespace().any(|c| c == "page-break"))
                || style.as_deref().is_some_and(|s| {
                    s.contains("page-break-after:always")
                        || s.contains("page-break-before:always")
                        || s.contains("break-after:page")
                        || s.contains("break-before:page")
                }));
        if page_break && self.tables.is_empty() {
            self.flush();
            self.doc.blocks.push(Block::PageBreak);
        }
        let count = |n: &mut u32| {
            *n = if start { *n + 1 } else { n.saturating_sub(1) };
        };
        match name {
            "b" | "strong" => count(&mut self.bold),
            "i" | "em" | "cite" | "var" | "dfn" => count(&mut self.italic),
            "code" | "kbd" | "samp" | "tt" => count(&mut self.code),
            "q" => self.text(if start { "“" } else { "”" }),
            "a" => {
                self.link = start
                    .then(|| attribute(tag, "href"))
                    .flatten()
                    .filter(|h| !h.is_empty() && !h.starts_with('#'));
            }
            "br" => self.push("\n"),
            "img" => {
                if let Some(alt) = attribute(tag, "alt").filter(|a| !a.trim().is_empty()) {
                    self.text(&format!("[Image: {}]", alt.trim()));
                }
            }
            "table" => self.table(start, tag),
            "caption" => self.flush(),
            "tr" => {
                if let Some(table) = self.tables.last_mut() {
                    close_cell(table);
                    if start {
                        table.rows.push(Vec::new());
                    }
                } else {
                    self.flush();
                }
            }
            "td" | "th" => {
                if let Some(table) = self.tables.last_mut() {
                    close_cell(table);
                    if start {
                        if table.rows.is_empty() {
                            table.rows.push(Vec::new());
                        }
                        table.cell = Some(String::new());
                        table.span = attribute(tag, "colspan")
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(1)
                            .clamp(1, 64);
                    }
                } else {
                    self.flush();
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                self.heading = start.then(|| name.as_bytes()[1] - b'0');
            }
            "ul" | "ol" | "menu" => {
                self.flush();
                if start {
                    self.lists.push((name == "ol", false));
                } else {
                    self.lists.pop();
                }
            }
            "li" => {
                self.flush();
                if start && self.lists.is_empty() {
                    self.lists.push((false, false));
                }
                if let Some(list) = self.lists.last_mut() {
                    list.1 = start;
                }
            }
            "blockquote" => {
                self.flush();
                count(&mut self.quote);
            }
            "pre" if start => {
                self.flush();
                if self.tables.is_empty() {
                    self.pre = Some(String::new());
                }
            }
            "hr" => {
                self.flush();
                if self.tables.is_empty() {
                    self.doc.blocks.push(Block::Rule);
                }
            }
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside"
            | "nav" | "figure" | "figcaption" | "dl" | "dt" | "dd" | "address" | "form"
            | "fieldset" | "details" | "summary" | "center" | "body" | "html" => self.flush(),
            _ => {}
        }
        TokenSinkResult::Continue
    }

    fn table(&mut self, start: bool, tag: &Tag) {
        // A table used only to arrange the page is read as ordinary text.
        if start && attribute(tag, "role").is_some_and(|r| r == "presentation") {
            self.flush();
            return;
        }
        if start {
            self.flush();
            self.tables.push(Table::default());
        } else {
            self.end_table();
        }
    }

    fn end_table(&mut self) {
        let Some(mut table) = self.tables.pop() else {
            self.flush();
            return;
        };
        close_cell(&mut table);
        table.rows.retain(|r| !r.is_empty());
        if table.rows.is_empty() {
            return;
        }
        match self.tables.last_mut() {
            // A table inside a cell becomes lines of that cell.
            Some(parent) => {
                let text = table
                    .rows
                    .iter()
                    .map(|r| r.join(" "))
                    .collect::<Vec<_>>()
                    .join("\n");
                let cell = parent.cell.get_or_insert_default();
                if !cell.is_empty() {
                    cell.push('\n');
                }
                cell.push_str(&text);
            }
            None => self.doc.blocks.push(Block::Table(table.rows)),
        }
    }

    fn text(&mut self, text: &str) {
        if self.raw.is_some() {
            if self.in_title {
                let title = self.doc.title.get_or_insert_default();
                title.push_str(text);
            }
            return;
        }
        if self.hidden.is_some() {
            return;
        }
        if let Some(buffer) = &mut self.pre {
            buffer.push_str(text);
            return;
        }
        // Runs of whitespace in the source are one space on the page.
        let mut out = String::with_capacity(text.len());
        let mut space = match self.tables.last() {
            Some(table) => table
                .cell
                .as_ref()
                .is_none_or(|c| c.is_empty() || c.ends_with([' ', '\n'])),
            None => self
                .spans
                .last()
                .is_none_or(|s| s.text.ends_with([' ', '\n'])),
        };
        for c in text.chars() {
            if c.is_ascii_whitespace() {
                if !space {
                    out.push(' ');
                    space = true;
                }
            } else {
                out.push(c);
                space = false;
            }
        }
        self.push(&out);
    }

    fn push(&mut self, text: &str) {
        if text.is_empty() || self.hidden.is_some() {
            return;
        }
        if let Some(table) = self.tables.last_mut() {
            if let Some(cell) = &mut table.cell {
                cell.push_str(text);
            }
            return;
        }
        self.spans.push(Span {
            text: text.into(),
            bold: self.bold > 0,
            italic: self.italic > 0,
            code: self.code > 0,
            link: self.link.clone(),
        });
    }

    fn flush(&mut self) {
        if let Some(table) = self.tables.last_mut() {
            // Paragraphs inside a cell stay on their own lines.
            if let Some(cell) = &mut table.cell
                && !cell.is_empty()
                && !cell.ends_with('\n')
            {
                cell.push('\n');
            }
            return;
        }
        let mut spans = tidy(std::mem::take(&mut self.spans));
        if let Some(first) = spans.first_mut() {
            first.text = first.text.trim_start_matches([' ', '\n']).to_string();
        }
        if let Some(last) = spans.last_mut() {
            last.text
                .truncate(last.text.trim_end_matches([' ', '\n']).len());
        }
        let spans = tidy(spans);
        if spans.iter().all(|s| s.text.trim().is_empty()) {
            return;
        }
        let block = if let Some(level) = self.heading {
            Block::Heading(level, spans)
        } else if let Some(&(ordered, true)) = self.lists.last() {
            Block::Item(ordered, (self.lists.len() - 1).min(8) as u8, spans)
        } else if self.quote > 0 {
            Block::Quote(spans)
        } else {
            Block::Paragraph(spans)
        };
        self.doc.blocks.push(block);
    }

    fn finish(mut self) -> Doc {
        while !self.tables.is_empty() {
            self.end_table();
        }
        if let Some(text) = self.pre.take() {
            self.doc.blocks.push(Block::Code(text));
        }
        self.flush();
        self.doc.title = self
            .doc
            .title
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty());
        self.doc
    }
}

fn close_cell(table: &mut Table) {
    let Some(cell) = table.cell.take() else {
        return;
    };
    if let Some(row) = table.rows.last_mut() {
        row.push(cell.trim().to_string());
        row.extend(std::iter::repeat_n(String::new(), table.span.max(1) - 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::doc::to_markdown;

    #[test]
    fn a_web_page_keeps_its_structure() {
        let doc = read(
            "<html><head><title>T&#8217;s</title><style>p{}</style><script>var x = '<p>no</p>'</script></head>\
             <body><h1>Top</h1><p>A <b>bold</b>, <i>it</i> and <a href=\"https://x.org/a_b\">link</a>.</p>\
             <ul><li>one<ul><li>nested</ul><li>two</ul><ol><li>three</li></ol>\
             <table><tr><th>Name</th><th>Qty</th></tr><tr><td>Apple pie with a long name</td><td>2</td></tr></table>\
             <pre>\n  indented\n    more</pre><blockquote><p>quoted</p></blockquote>\
             <div style=\"display: none\">secret <div>x</div></div><p>1999. A year &amp; 3&lt;4</p></body></html>",
        );
        assert_eq!(doc.title.as_deref(), Some("T\u{2019}s"));
        assert_eq!(
            to_markdown(&doc),
            "# Top\n\nA **bold**, *it* and [link](<https://x.org/a_b>).\n\n- one\n    - nested\n- two\n1. three\n\n\
             | Name | Qty |\n| --- | --- |\n| Apple pie with a long name | 2 |\n\n\
             ```\n  indented\n    more\n```\n\n> quoted\n\n1999\\. A year & 3\\<4\n"
        );
    }
}
