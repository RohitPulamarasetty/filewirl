//! Office Open XML, OpenDocument and EPUB packages: reading their text into
//! the shared document model, writing DOCX and ODT, and extracting embedded
//! pictures and media. Packages are ZIP files read in memory with bounded
//! entry sizes; XML is parsed without external entities or DTDs.
use super::doc::{Block, Doc, Span, escape_xml, tidy};
use super::picture::Picture;
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::Error;
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    collections::HashMap,
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Largest single part read from a package.
const MAX_PART: u64 = 256 * 1024 * 1024;

pub(crate) struct Package {
    zip: ZipArchive<Cursor<Vec<u8>>>,
}
impl Package {
    pub fn open(bytes: Vec<u8>) -> Result<Self, Error> {
        ZipArchive::new(Cursor::new(bytes))
            .map(|zip| Self { zip })
            .map_err(|_| Error::InvalidInput("This file isn't a readable document package.".into()))
    }
    pub fn names(&self) -> Vec<String> {
        self.zip
            .file_names()
            .filter_map(|n| n.ok().map(|n| n.into_owned()))
            .collect()
    }
    pub fn has(&self, name: &str) -> bool {
        self.zip.index_for_name(name).is_some()
    }
    pub fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let Ok(mut entry) = self.zip.by_name(name) else {
            return Ok(None);
        };
        if entry.size() > MAX_PART {
            return Err(Error::InvalidInput(
                "A part of this document is too large.".into(),
            ));
        }
        let mut out = Vec::with_capacity(entry.size() as usize);
        (&mut entry)
            .take(MAX_PART + 1)
            .read_to_end(&mut out)
            .map_err(|_| Error::InvalidInput("This document package is damaged.".into()))?;
        if out.len() as u64 > MAX_PART {
            return Err(Error::InvalidInput(
                "A part of this document is too large.".into(),
            ));
        }
        Ok(Some(out))
    }
    pub fn text(&mut self, name: &str) -> Result<Option<String>, Error> {
        self.read(name)?
            .map(|b| super::decode_text(&b, None))
            .transpose()
    }
}

/// Elements may nest this deep. Real documents stay far below it; every reader
/// here walks the tree recursively, so a hostile file nested tens of thousands
/// deep would otherwise overflow the stack and abort the whole process.
pub(crate) const MAX_XML_DEPTH: usize = 400;

/// The most text a document's own shortcuts (`&name;`) may expand to.
const MAX_XML_EXPANSION: usize = 256 * 1024 * 1024;

/// Refuse XML that would exhaust the stack or memory. This runs before parsing:
/// the parser itself recurses with the nesting.
pub(crate) fn check_shape(xml: &str) -> Result<(), Error> {
    let mut open = 0usize;
    let (mut longest, mut nested) = (0usize, false);
    for token in xmlparser::Tokenizer::from(xml) {
        match token {
            Ok(xmlparser::Token::ElementStart { .. }) => {
                open += 1;
                if open > MAX_XML_DEPTH {
                    return Err(Error::InvalidInput(
                        "This document nests its XML elements too deeply to read safely.".into(),
                    ));
                }
            }
            Ok(xmlparser::Token::ElementEnd {
                end: xmlparser::ElementEnd::Close(..) | xmlparser::ElementEnd::Empty,
                ..
            }) => open = open.saturating_sub(1),
            Ok(xmlparser::Token::EntityDeclaration {
                definition: xmlparser::EntityDefinition::EntityValue(value),
                ..
            }) => {
                // Its elements would escape the depth check above.
                if value.contains('<') {
                    return Err(Error::InvalidInput(
                        "This document defines shortcuts that hold XML elements, which Filewirl can't read safely.".into(),
                    ));
                }
                longest = longest.max(value.len());
                nested |= value.contains('&');
            }
            _ => {}
        }
    }
    if longest > 0 {
        // The parser follows at most 255 shortcuts inside another one.
        let each = longest.saturating_mul(if nested { 256 } else { 1 });
        if xml.matches('&').count().saturating_mul(each) > MAX_XML_EXPANSION {
            return Err(Error::InvalidInput(
                "This document's shortcuts would expand to far more text than it holds.".into(),
            ));
        }
    }
    Ok(())
}

pub(crate) fn parse(xml: &str) -> Result<Document<'_>, Error> {
    check_shape(xml)?;
    Document::parse_with_options(
        xml,
        ParsingOptions {
            // Common in XML from other programs. Files it points to are never read.
            allow_dtd: true,
            // Far above real documents; a repeated-tag bomb stops here instead
            // of taking gigabytes.
            nodes_limit: 8_000_000,
            ..ParsingOptions::default()
        },
    )
    .map_err(|_| Error::InvalidInput("This document contains XML that can't be read.".into()))
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| c.tag_name().name() == name)
}
fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}

/// Resolve a relative part path against the folder of `base`.
fn resolve(base: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.into();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for piece in target.split('/') {
        match piece {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Relationship id → (target, external) for a part.
fn relationships(pkg: &mut Package, part: &str) -> Result<HashMap<String, (String, bool)>, Error> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels = if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    };
    let mut map = HashMap::new();
    if let Some(xml) = pkg.text(&rels)? {
        let doc = parse(&xml)?;
        for rel in doc
            .descendants()
            .filter(|n| n.tag_name().name() == "Relationship")
        {
            if let (Some(id), Some(target)) = (attr(rel, "Id"), attr(rel, "Target")) {
                let external = attr(rel, "TargetMode") == Some("External");
                let target = if external {
                    target.to_string()
                } else {
                    resolve(part, target)
                };
                map.insert(id.to_string(), (target, external));
            }
        }
    }
    Ok(map)
}

// Word ------------------------------------------------------------------------

pub(crate) fn read_docx(bytes: Vec<u8>) -> Result<Doc, Error> {
    let mut pkg = Package::open(bytes)?;
    let main = main_part(&mut pkg, "word/document.xml")?;
    let xml = pkg
        .text(&main)?
        .ok_or_else(|| Error::InvalidInput("This Word file has no document body.".into()))?;
    let rels = relationships(&mut pkg, &main)?;
    let bullets = docx_bullets(&mut pkg)?;
    let styles = docx_heading_styles(&mut pkg)?;
    let lists = docx_style_lists(&mut pkg)?;
    let doc_xml = parse(&xml)?;
    let mut doc = Doc {
        // A damaged title is no reason to refuse the document.
        title: core_title(&mut pkg).unwrap_or_default(),
        ..Doc::default()
    };
    let Some(body) = doc_xml
        .descendants()
        .find(|n| n.tag_name().name() == "body")
    else {
        return Ok(doc);
    };
    for node in body.children().filter(Node::is_element) {
        docx_block(node, &rels, &bullets, &styles, &lists, &mut doc);
    }
    docx_notes(&mut pkg, &mut doc)?;
    for name in pkg.names() {
        let part = name.strip_prefix("word/").unwrap_or_default();
        let header = part.starts_with("header") || part.starts_with("footer");
        if !part.ends_with(".xml") || !(header || part == "comments.xml") {
            continue;
        }
        // These are only named in the result, so damage in one must not refuse
        // the document.
        let xml = pkg.text(&name).ok().flatten().unwrap_or_default();
        let Ok(parsed) = parse(&xml) else {
            doc.left_out.insert(if header {
                super::doc::LeftOut::Headers
            } else {
                super::doc::LeftOut::Comments
            });
            continue;
        };
        if header {
            for p in parsed.descendants().filter(|n| n.tag_name().name() == "p") {
                doc.header(&docx_text(p, &HashMap::new()));
            }
        } else if parsed
            .descendants()
            .any(|n| n.tag_name().name() == "comment")
        {
            doc.left_out.insert(super::doc::LeftOut::Comments);
        }
    }
    super::picture::resolve(&mut doc, |part| pkg.read(part).ok().flatten());
    doc.left_out.extend(super::doc::left_out_of(&pkg.names()));
    Ok(doc)
}

/// Footnotes and endnotes, listed after the text under the marks used in it.
fn docx_notes(pkg: &mut Package, doc: &mut Doc) -> Result<(), Error> {
    let mut first = true;
    for (part, tag, prefix) in [
        ("word/footnotes.xml", "footnote", ""),
        ("word/endnotes.xml", "endnote", "end "),
    ] {
        let Some(xml) = pkg.text(part)? else { continue };
        let rels = relationships(pkg, part)?;
        let parsed = parse(&xml)?;
        for note in parsed.descendants().filter(|n| n.tag_name().name() == tag) {
            // The separator lines are stored as notes of a special type.
            if attr(note, "type").is_some_and(|t| t != "normal") {
                continue;
            }
            let Some(id) = attr(note, "id") else { continue };
            let text = note
                .descendants()
                .filter(|n| n.tag_name().name() == "p" && !is_fallback(*n))
                .map(|p| docx_text(p, &rels))
                .collect::<Vec<_>>()
                .join(" ");
            if text.trim().is_empty() {
                continue;
            }
            if std::mem::take(&mut first) {
                doc.blocks.push(Block::Rule);
            }
            doc.blocks.push(Block::Paragraph(vec![Span::plain(format!(
                "[{prefix}{id}] {}",
                text.trim()
            ))]));
        }
    }
    Ok(())
}

fn docx_text(paragraph: Node, rels: &HashMap<String, (String, bool)>) -> String {
    let mut spans = Vec::new();
    docx_runs(paragraph, rels, &mut spans, None, &mut false);
    super::doc::spans_text(&tidy(spans))
}

/// Children called `name`, looking through the wrappers Word puts around rows
/// and cells (content controls, custom XML, tracked insertions).
fn wrapped<'a, 'i>(node: Node<'a, 'i>, name: &'static str, out: &mut Vec<Node<'a, 'i>>) {
    for c in node.children().filter(Node::is_element) {
        match c.tag_name().name() {
            n if n == name => out.push(c),
            "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" | "smartTag" => {
                wrapped(c, name, out)
            }
            _ => {}
        }
    }
}

/// Whether a node sits in the old-format copy Word keeps beside newer drawing.
fn is_fallback(node: Node) -> bool {
    node.ancestors().any(|a| a.tag_name().name() == "Fallback")
}

/// The pictures inside a Word or PowerPoint element, in order.
fn ooxml_pictures(node: Node, rels: &HashMap<String, (String, bool)>) -> Vec<Block> {
    node.descendants()
        .filter(|n| matches!(n.tag_name().name(), "blip" | "imagedata") && !is_fallback(*n))
        .map(|n| {
            // Linked pictures live outside the file and stay there.
            let part = attr(n, "embed")
                .or_else(|| attr(n, "id"))
                .and_then(|id| rels.get(id))
                .filter(|(_, external)| !external)
                .map(|(target, _)| target.clone())
                .unwrap_or_default();
            // Word keeps the shown size beside the drawing, PowerPoint on the shape.
            let size = n.ancestors().find_map(|a| match a.tag_name().name() {
                "inline" | "anchor" => child(a, "extent"),
                "pic" | "sp" => child(a, "spPr")
                    .and_then(|s| child(s, "xfrm"))
                    .and_then(|x| child(x, "ext")),
                _ => None,
            });
            let points = |name: &str| {
                size.and_then(|s| attr(s, name))
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|emu| emu / 12_700.0)
            };
            Block::Image(Picture::placeholder(part, points("cx").zip(points("cy"))))
        })
        .collect()
}

fn main_part(pkg: &mut Package, fallback: &str) -> Result<String, Error> {
    let rels = relationships(pkg, "")?;
    // The package relationship names the main part; templates and macros vary.
    Ok(rels
        .values()
        .map(|(t, _)| t.clone())
        .find(|t| t.ends_with("document.xml") || t.ends_with("presentation.xml"))
        .filter(|t| pkg.has(t))
        .unwrap_or_else(|| fallback.into()))
}

fn core_title(pkg: &mut Package) -> Result<Option<String>, Error> {
    let Some(xml) = pkg.text("docProps/core.xml")? else {
        return Ok(None);
    };
    let doc = parse(&xml)?;
    Ok(doc
        .descendants()
        .find(|n| n.tag_name().name() == "title")
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned))
}

/// numId → set of levels that are bullets.
fn docx_bullets(pkg: &mut Package) -> Result<HashMap<String, Vec<bool>>, Error> {
    let mut out = HashMap::new();
    let Some(xml) = pkg.text("word/numbering.xml")? else {
        return Ok(out);
    };
    let doc = parse(&xml)?;
    let mut abstracts: HashMap<String, Vec<bool>> = HashMap::new();
    for abs in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "abstractNum")
    {
        let mut levels = vec![true; 9];
        for lvl in abs.children().filter(|n| n.tag_name().name() == "lvl") {
            let index: usize = attr(lvl, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
            let fmt = child(lvl, "numFmt")
                .and_then(|n| attr(n, "val"))
                .unwrap_or("bullet");
            if index < 9 {
                levels[index] = fmt == "bullet" || fmt == "none";
            }
        }
        if let Some(id) = attr(abs, "abstractNumId") {
            abstracts.insert(id.into(), levels);
        }
    }
    for num in doc.descendants().filter(|n| n.tag_name().name() == "num") {
        let abs = child(num, "abstractNumId").and_then(|n| attr(n, "val"));
        if let (Some(id), Some(abs)) = (attr(num, "numId"), abs)
            && let Some(levels) = abstracts.get(abs)
        {
            out.insert(id.into(), levels.clone());
        }
    }
    Ok(out)
}

/// styleId → heading level, from style names like "heading 2" or "Title".
fn docx_heading_styles(pkg: &mut Package) -> Result<HashMap<String, u8>, Error> {
    let mut out = HashMap::new();
    let Some(xml) = pkg.text("word/styles.xml")? else {
        return Ok(out);
    };
    let doc = parse(&xml)?;
    for style in doc.descendants().filter(|n| n.tag_name().name() == "style") {
        let (Some(id), Some(name)) = (
            attr(style, "styleId"),
            child(style, "name").and_then(|n| attr(n, "val")),
        ) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let level = if lower == "title" {
            Some(1)
        } else if lower == "subtitle" {
            Some(2)
        } else {
            lower
                .strip_prefix("heading ")
                .and_then(|n| n.trim().parse::<u8>().ok())
                .map(|n| n.clamp(1, 6))
        };
        if let Some(level) = level {
            out.insert(id.into(), level);
        }
        let outline = child(style, "pPr")
            .and_then(|p| child(p, "outlineLvl"))
            .and_then(|o| attr(o, "val"))
            .and_then(|v| v.parse::<u8>().ok());
        if let Some(o) = outline
            && o < 9
        {
            out.entry(id.into()).or_insert((o + 1).min(6));
        }
    }
    Ok(out)
}

/// styleId → (numId, level) for styles that make their paragraphs list items,
/// such as "List Bullet", including what a style takes from the one it is based on.
fn docx_style_lists(pkg: &mut Package) -> Result<HashMap<String, (String, u8)>, Error> {
    let mut out = HashMap::new();
    let Some(xml) = pkg.text("word/styles.xml")? else {
        return Ok(out);
    };
    let doc = parse(&xml)?;
    let styles: HashMap<&str, Node> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "style")
        .filter_map(|n| attr(n, "styleId").map(|id| (id, n)))
        .collect();
    for (id, style) in &styles {
        let (mut node, mut number, mut level) = (Some(*style), None, None);
        // A bounded walk, so styles based on each other cannot loop.
        for _ in 0..16 {
            let Some(current) = node else { break };
            if let Some(num) = child(current, "pPr").and_then(|p| child(p, "numPr")) {
                number = number.or_else(|| child(num, "numId").and_then(|n| attr(n, "val")));
                level = level.or_else(|| {
                    child(num, "ilvl")
                        .and_then(|n| attr(n, "val"))
                        .and_then(|v| v.parse::<u8>().ok())
                });
            }
            node = child(current, "basedOn")
                .and_then(|b| attr(b, "val"))
                .and_then(|b| styles.get(b).copied());
        }
        // "List Bullet 2" is the second level even with a numbering of its own.
        let named = child(*style, "name")
            .and_then(|n| attr(n, "val"))
            .filter(|n| n.to_ascii_lowercase().starts_with("list "))
            .and_then(|n| n.rsplit(' ').next())
            .and_then(|n| n.parse::<u8>().ok())
            .map(|n| n.saturating_sub(1));
        if let Some(number) = number {
            out.insert(
                (*id).to_owned(),
                (number.to_owned(), level.or(named).unwrap_or(0)),
            );
        }
    }
    Ok(out)
}

fn docx_block(
    node: Node,
    rels: &HashMap<String, (String, bool)>,
    bullets: &HashMap<String, Vec<bool>>,
    styles: &HashMap<String, u8>,
    lists: &HashMap<String, (String, u8)>,
    doc: &mut Doc,
) {
    match node.tag_name().name() {
        "p" => {
            let ppr = child(node, "pPr");
            let style = ppr
                .and_then(|p| child(p, "pStyle"))
                .and_then(|s| attr(s, "val"))
                .unwrap_or("");
            let mut spans = Vec::new();
            let mut page_break = false;
            docx_runs(node, rels, &mut spans, None, &mut page_break);
            let spans = tidy(spans);
            let numbering = ppr.and_then(|p| child(p, "numPr"));
            let block = if let Some(level) = styles.get(style).copied().or_else(|| {
                style
                    .to_ascii_lowercase()
                    .strip_prefix("heading")
                    .and_then(|n| n.parse::<u8>().ok())
            }) {
                Block::Heading(level.clamp(1, 6), spans)
            } else if numbering.is_some() || lists.contains_key(style) {
                // The paragraph's own numbering wins over its style's.
                let own = |name: &str| {
                    numbering
                        .and_then(|n| child(n, name))
                        .and_then(|n| attr(n, "val"))
                };
                let styled = lists.get(style);
                let level: u8 = own("ilvl")
                    .and_then(|v| v.parse().ok())
                    .or_else(|| styled.map(|(_, level)| *level))
                    .unwrap_or(0);
                let id = own("numId")
                    .or_else(|| styled.map(|(id, _)| id.as_str()))
                    .unwrap_or("");
                if id.is_empty() || id == "0" {
                    Block::Paragraph(spans)
                } else {
                    let bullet = bullets
                        .get(id)
                        .and_then(|l| l.get(usize::from(level)).copied())
                        .unwrap_or(true);
                    // A style such as "List Number 2" counts from its numbering's
                    // first level, and shows at its own.
                    let bullet = if own("ilvl").is_none() && styled.is_some() {
                        bullets
                            .get(id)
                            .and_then(|l| l.first().copied())
                            .unwrap_or(bullet)
                    } else {
                        bullet
                    };
                    Block::Item(!bullet, level.min(8), spans)
                }
            } else if style.to_ascii_lowercase().contains("quote") {
                Block::Quote(spans)
            } else {
                Block::Paragraph(spans)
            };
            let empty = matches!(&block, Block::Paragraph(s) | Block::Heading(_, s) | Block::Item(_, _, s) | Block::Quote(s) if s.is_empty());
            if !empty {
                doc.blocks.push(block);
            }
            doc.blocks.extend(ooxml_pictures(node, rels));
            // Text boxes follow the paragraph they are anchored to.
            for text_box in node
                .descendants()
                .filter(|n| n.tag_name().name() == "txbxContent" && !is_fallback(*n))
            {
                for c in text_box.children().filter(Node::is_element) {
                    docx_block(c, rels, bullets, styles, lists, doc);
                }
            }
            if page_break {
                doc.blocks.push(Block::PageBreak);
            }
        }
        "tbl" => {
            let mut table_rows = Vec::new();
            wrapped(node, "tr", &mut table_rows);
            let rows = table_rows
                .into_iter()
                .map(|tr| {
                    let mut cells = Vec::new();
                    wrapped(tr, "tc", &mut cells);
                    cells
                        .into_iter()
                        .flat_map(|tc| {
                            let text = tc
                                .descendants()
                                .filter(|n| n.tag_name().name() == "p" && !is_fallback(*n))
                                .map(|p| docx_text(p, rels))
                                .collect::<Vec<_>>()
                                .join("\n");
                            // A merged cell keeps the columns after it in place.
                            let span = child(tc, "tcPr")
                                .and_then(|p| child(p, "gridSpan"))
                                .and_then(|g| attr(g, "val"))
                                .and_then(|v| v.parse::<usize>().ok())
                                .unwrap_or(1)
                                .clamp(1, 64);
                            std::iter::once(text)
                                .chain(std::iter::repeat_n(String::new(), span - 1))
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|r: &Vec<String>| !r.is_empty())
                .collect::<Vec<_>>();
            if !rows.is_empty() {
                doc.blocks.push(Block::Table(rows));
            }
            // Cells hold text only here, so their pictures follow the table.
            doc.blocks.extend(ooxml_pictures(node, rels));
        }
        "sdt" | "sdtContent" | "customXml" | "ins" | "moveTo" | "smartTag" => {
            for c in node.children().filter(Node::is_element) {
                docx_block(c, rels, bullets, styles, lists, doc);
            }
        }
        _ => {}
    }
}

fn docx_runs(
    node: Node,
    rels: &HashMap<String, (String, bool)>,
    spans: &mut Vec<Span>,
    link: Option<&str>,
    page_break: &mut bool,
) {
    for c in node.children().filter(Node::is_element) {
        match c.tag_name().name() {
            "r" => {
                let rpr = child(c, "rPr");
                let on = |name: &str| {
                    rpr.and_then(|r| child(r, name))
                        .is_some_and(|b| !matches!(attr(b, "val"), Some("0" | "false" | "off")))
                };
                let (bold, italic) = (on("b"), on("i"));
                let code = rpr
                    .and_then(|r| child(r, "rFonts"))
                    .and_then(|f| attr(f, "ascii"))
                    .is_some_and(|f| {
                        let f = f.to_ascii_lowercase();
                        f.contains("courier") || f.contains("mono") || f.contains("consolas")
                    });
                for part in c.children().filter(Node::is_element) {
                    let text = match part.tag_name().name() {
                        "t" => part.text().unwrap_or("").to_string(),
                        "tab" => "\t".into(),
                        "br" | "cr" => {
                            if attr(part, "type") == Some("page") {
                                *page_break = true;
                                continue;
                            }
                            "\n".into()
                        }
                        "noBreakHyphen" => "-".into(),
                        "footnoteReference" => {
                            format!("[{}]", attr(part, "id").unwrap_or("*"))
                        }
                        "endnoteReference" => {
                            format!("[end {}]", attr(part, "id").unwrap_or("*"))
                        }
                        _ => continue,
                    };
                    spans.push(Span {
                        text,
                        bold,
                        italic,
                        code,
                        link: link.map(str::to_owned),
                    });
                }
            }
            "hyperlink" => {
                // A link to a bookmark inside the file has nowhere to point
                // once converted, so only its words are kept.
                let url = attr(c, "id")
                    .and_then(|id| rels.get(id))
                    .map(|(t, _)| t.as_str());
                docx_runs(c, rels, spans, url, page_break);
            }
            "smartTag" | "ins" | "moveTo" | "fldSimple" | "customXml" | "sdt" | "sdtContent"
            | "dir" | "bdo" => docx_runs(c, rels, spans, link, page_break),
            // Equations keep their letters and symbols, on one line.
            "oMath" | "oMathPara" => spans.push(Span::plain(
                c.descendants()
                    .filter(|n| n.tag_name().name() == "t")
                    .filter_map(|n| n.text())
                    .collect::<String>(),
            )),
            _ => {}
        }
    }
}

// OpenDocument ----------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct OdfStyle {
    bold: bool,
    italic: bool,
    code: bool,
}

fn odf_styles(doc: &Document) -> HashMap<String, OdfStyle> {
    let mut out = HashMap::new();
    for style in doc.descendants().filter(|n| n.tag_name().name() == "style") {
        let Some(name) = attr(style, "name") else {
            continue;
        };
        let Some(props) = child(style, "text-properties") else {
            continue;
        };
        let bold = attr(props, "font-weight")
            .is_some_and(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600));
        let italic = attr(props, "font-style").is_some_and(|s| s == "italic" || s == "oblique");
        let code = attr(props, "font-name")
            .or_else(|| attr(props, "font-family"))
            .is_some_and(|f| {
                let f = f.to_ascii_lowercase();
                f.contains("mono") || f.contains("courier")
            });
        out.insert(name.into(), OdfStyle { bold, italic, code });
    }
    out
}

/// List style name → whether each of its levels is numbered.
fn odf_lists(doc: &Document, out: &mut HashMap<String, [bool; 10]>) {
    for style in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "list-style")
    {
        let Some(name) = attr(style, "name") else {
            continue;
        };
        let mut numbered = [false; 10];
        for level in style.children().filter(Node::is_element) {
            let index = attr(level, "level")
                .and_then(|l| l.parse::<usize>().ok())
                .unwrap_or(1);
            if (1..=10).contains(&index) {
                numbered[index - 1] = level.tag_name().name() == "list-level-style-number"
                    && attr(level, "num-format").is_some_and(|f| !f.is_empty());
            }
        }
        out.entry(name.into()).or_insert(numbered);
    }
}

pub(crate) fn read_odt(bytes: Vec<u8>) -> Result<Doc, Error> {
    let mut pkg = Package::open(bytes)?;
    let xml = pkg
        .text("content.xml")?
        .ok_or_else(|| Error::InvalidInput("This OpenDocument file has no content.".into()))?;
    let styles_xml = pkg.text("styles.xml")?.unwrap_or_default();
    let doc_xml = parse(&xml)?;
    let mut styles = odf_styles(&doc_xml);
    let mut lists = HashMap::new();
    odf_lists(&doc_xml, &mut lists);
    let mut headers = String::new();
    if let Ok(s) = parse(&styles_xml) {
        for page in s
            .descendants()
            .filter(|n| {
                n.tag_name().name().starts_with("header")
                    || n.tag_name().name().starts_with("footer")
            })
            .filter(|n| {
                n.parent()
                    .is_some_and(|p| p.tag_name().name() == "master-page")
            })
        {
            for text in page.descendants().filter(Node::is_text) {
                headers.push_str(text.text().unwrap_or_default());
            }
        }
        odf_lists(&s, &mut lists);
        for (k, v) in odf_styles(&s) {
            styles.entry(k).or_insert(v);
        }
    }
    let mut doc = Doc {
        title: odf_title(&mut pkg).unwrap_or_default(),
        ..Doc::default()
    };
    if let Some(text) = doc_xml.descendants().find(|n| {
        n.tag_name().name() == "text" && n.parent().is_some_and(|p| p.tag_name().name() == "body")
    }) {
        odf_blocks(text, &styles, &lists, &mut doc, 0, None);
        odf_notes(text, &styles, &mut doc);
        doc.header(&headers);
        if text
            .descendants()
            .any(|n| n.tag_name().name() == "annotation")
        {
            doc.left_out.insert(super::doc::LeftOut::Comments);
        }
        super::picture::resolve(&mut doc, |part| pkg.read(part).ok().flatten());
        doc.left_out.extend(super::doc::left_out_of(&pkg.names()));
    }
    Ok(doc)
}

/// Footnotes and endnotes, listed after the text under their own marks.
fn odf_notes(body: Node, styles: &HashMap<String, OdfStyle>, doc: &mut Doc) {
    let mut first = true;
    for note in body.descendants().filter(|n| {
        n.tag_name().name() == "note"
            && !n
                .ancestors()
                .any(|a| a.tag_name().name() == "tracked-changes")
    }) {
        let mark = child(note, "note-citation")
            .and_then(|c| c.text())
            .unwrap_or("*");
        let Some(content) = child(note, "note-body") else {
            continue;
        };
        let text = content
            .descendants()
            .filter(|n| matches!(n.tag_name().name(), "p" | "h"))
            .map(|p| super::doc::spans_text(&odf_spans(p, styles, OdfStyle::default(), None)))
            .collect::<Vec<_>>()
            .join(" ");
        if text.trim().is_empty() {
            continue;
        }
        if std::mem::take(&mut first) {
            doc.blocks.push(Block::Rule);
        }
        doc.blocks.push(Block::Paragraph(vec![Span::plain(format!(
            "[{mark}] {}",
            text.trim()
        ))]));
    }
}

fn odf_title(pkg: &mut Package) -> Result<Option<String>, Error> {
    let Some(xml) = pkg.text("meta.xml")? else {
        return Ok(None);
    };
    let doc = parse(&xml)?;
    Ok(doc
        .descendants()
        .find(|n| n.tag_name().name() == "title")
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned))
}

/// The pictures inside an OpenDocument element; a frame may offer several
/// forms of one picture, and the first that is not a vector drawing is used.
fn odf_pictures(node: Node) -> Vec<Block> {
    node.descendants()
        .filter(|n| n.tag_name().name() == "frame")
        .filter_map(|frame| {
            let hrefs: Vec<&str> = frame
                .children()
                .filter(|n| n.tag_name().name() == "image")
                .filter_map(|n| attr(n, "href"))
                .collect();
            let href = hrefs
                .iter()
                .find(|h| !h.ends_with(".svg"))
                .or_else(|| hrefs.first())?;
            // A table or chart drawn as a replacement picture is not a picture.
            if frame
                .children()
                .any(|n| matches!(n.tag_name().name(), "table" | "object"))
            {
                return None;
            }
            let points = |name: &str| attr(frame, name).and_then(odf_length);
            Some(Block::Image(Picture::placeholder(
                href.trim_start_matches("./"),
                points("width").zip(points("height")),
            )))
        })
        .collect()
}

/// A length such as "2.5cm" in points.
fn odf_length(value: &str) -> Option<f32> {
    let split = value.find(|c: char| c.is_ascii_alphabetic())?;
    let number: f32 = value[..split].parse().ok()?;
    let unit = match &value[split..] {
        "cm" => 28.3465,
        "mm" => 2.83465,
        "in" => 72.0,
        "pt" => 1.0,
        "pc" => 12.0,
        "px" => 0.75,
        _ => return None,
    };
    Some(number * unit)
}

fn odf_blocks(
    node: Node,
    styles: &HashMap<String, OdfStyle>,
    lists: &HashMap<String, [bool; 10]>,
    doc: &mut Doc,
    depth: u8,
    list: Option<&str>,
) {
    for c in node.children().filter(Node::is_element) {
        match c.tag_name().name() {
            "h" => {
                let level: u8 = attr(c, "outline-level")
                    .and_then(|l| l.parse().ok())
                    .unwrap_or(1);
                let spans = odf_spans(c, styles, OdfStyle::default(), None);
                if !spans.is_empty() {
                    doc.blocks.push(Block::Heading(level.clamp(1, 6), spans));
                }
            }
            "p" => {
                let base = attr(c, "style-name")
                    .and_then(|s| styles.get(s).copied())
                    .unwrap_or_default();
                let spans = odf_spans(c, styles, base, None);
                if !spans.is_empty() {
                    if depth > 0 {
                        let ordered = list
                            .and_then(|name| lists.get(name))
                            .is_some_and(|l| l[usize::from(depth - 1).min(9)]);
                        doc.blocks
                            .push(Block::Item(ordered, (depth - 1).min(8), spans));
                    } else {
                        doc.blocks.push(Block::Paragraph(spans));
                    }
                }
                doc.blocks.extend(odf_pictures(c));
            }
            "frame" => doc.blocks.extend(odf_pictures(c)),
            // A nested list without a style of its own continues its parent's.
            "list" => odf_blocks(
                c,
                styles,
                lists,
                doc,
                depth.saturating_add(1),
                attr(c, "style-name").or(list),
            ),
            "list-item" | "list-header" | "section" | "numbered-paragraph" | "index-body"
            | "index-title" | "table-of-content" | "illustration-index" | "table-index"
            | "alphabetical-index" | "user-index" | "object-index" | "bibliography" => {
                odf_blocks(c, styles, lists, doc, depth, list)
            }
            "table" => {
                let rows: Vec<Vec<String>> = c
                    .descendants()
                    .filter(|n| n.tag_name().name() == "table-row")
                    .map(|row| {
                        row.children()
                            .filter(|n| {
                                matches!(n.tag_name().name(), "table-cell" | "covered-table-cell")
                            })
                            .flat_map(|cell| {
                                // Neighbouring equal cells are stored once.
                                let repeat = attr(cell, "number-columns-repeated")
                                    .and_then(|n| n.parse::<usize>().ok())
                                    .unwrap_or(1)
                                    .clamp(1, 64);
                                let text = cell
                                    .children()
                                    .filter(Node::is_element)
                                    .map(|p| {
                                        super::doc::spans_text(&odf_spans(
                                            p,
                                            styles,
                                            OdfStyle::default(),
                                            None,
                                        ))
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                std::iter::repeat_n(text, repeat)
                            })
                            .collect()
                    })
                    .collect();
                if !rows.is_empty() {
                    doc.blocks.push(Block::Table(rows));
                }
                doc.blocks.extend(odf_pictures(c));
            }
            "soft-page-break" => {}
            _ => {}
        }
    }
}

fn odf_spans(
    node: Node,
    styles: &HashMap<String, OdfStyle>,
    base: OdfStyle,
    link: Option<&str>,
) -> Vec<Span> {
    let mut out = Vec::new();
    for c in node.children() {
        if c.is_text() {
            out.push(Span {
                text: c.text().unwrap_or("").to_string(),
                bold: base.bold,
                italic: base.italic,
                code: base.code,
                link: link.map(str::to_owned),
            });
            continue;
        }
        let text = match c.tag_name().name() {
            "s" => " ".repeat(
                attr(c, "c")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1)
                    .min(1000),
            ),
            "tab" => "\t".into(),
            "line-break" => "\n".into(),
            "span" => {
                let style = attr(c, "style-name").and_then(|s| styles.get(s).copied());
                let merged = style.map_or(base, |s| OdfStyle {
                    bold: base.bold || s.bold,
                    italic: base.italic || s.italic,
                    code: base.code || s.code,
                });
                out.extend(odf_spans(c, styles, merged, link));
                continue;
            }
            "a" => {
                let href = c
                    .attributes()
                    .find(|a| a.name() == "href")
                    .map(|a| a.value());
                out.extend(odf_spans(c, styles, base, href));
                continue;
            }
            // The note itself is listed after the text.
            "note" => format!(
                "[{}]",
                child(c, "note-citation")
                    .and_then(|n| n.text())
                    .unwrap_or("*")
            ),
            // A picture's title and description are not part of the text.
            "annotation" | "bookmark" | "bookmark-start" | "bookmark-end" | "title" | "desc"
            | "binary-data" => continue,
            _ => {
                out.extend(odf_spans(c, styles, base, link));
                continue;
            }
        };
        out.push(Span {
            text,
            bold: base.bold,
            italic: base.italic,
            code: base.code,
            link: link.map(str::to_owned),
        });
    }
    tidy(out)
}

// Presentations ----------------------------------------------------------------

pub(crate) fn read_pptx(bytes: Vec<u8>, notes: bool) -> Result<Doc, Error> {
    let mut pkg = Package::open(bytes)?;
    let main = main_part(&mut pkg, "ppt/presentation.xml")?;
    let xml = pkg
        .text(&main)?
        .ok_or_else(|| Error::InvalidInput("This presentation has no slide list.".into()))?;
    let rels = relationships(&mut pkg, &main)?;
    let pres = parse(&xml)?;
    let slides: Vec<String> = pres
        .descendants()
        .filter(|n| n.tag_name().name() == "sldId")
        .filter_map(|n| {
            n.attributes()
                .find(|a| a.name() == "id" && a.namespace().is_some())
                .and_then(|a| rels.get(a.value()))
                .map(|(t, _)| t.clone())
        })
        .collect();
    let mut doc = Doc {
        // A damaged title is no reason to refuse the document.
        title: core_title(&mut pkg).unwrap_or_default(),
        ..Doc::default()
    };
    for (index, slide) in slides.iter().enumerate() {
        let Some(xml) = pkg.text(slide)? else {
            continue;
        };
        let sx = parse(&xml)?;
        let slide_rels = relationships(&mut pkg, slide)?;
        let mut title = String::new();
        let mut body = Vec::new();
        for shape in sx.descendants().filter(|n| {
            matches!(n.tag_name().name(), "sp" | "graphicFrame" | "pic") && !is_fallback(*n)
        }) {
            if shape.tag_name().name() != "graphicFrame" {
                // Picture shapes and shapes filled with a picture.
                body.extend(ooxml_pictures(shape, &slide_rels));
            }
            if shape.tag_name().name() == "pic" {
                continue;
            }
            let ph = shape
                .descendants()
                .find(|n| n.tag_name().name() == "ph")
                .and_then(|p| attr(p, "type"))
                .unwrap_or("");
            // Slide numbers, dates and footers repeat on every slide.
            if matches!(ph, "sldNum" | "dt" | "ftr") {
                continue;
            }
            if shape.tag_name().name() == "graphicFrame" {
                if let Some(tbl) = shape.descendants().find(|n| n.tag_name().name() == "tbl") {
                    let rows: Vec<Vec<String>> = tbl
                        .children()
                        .filter(|n| n.tag_name().name() == "tr")
                        .map(|tr| {
                            tr.children()
                                .filter(|n| n.tag_name().name() == "tc")
                                .map(|tc| drawing_text(tc))
                                .collect()
                        })
                        .collect();
                    body.push(Block::Table(rows));
                }
                continue;
            }
            let Some(tx) = shape
                .descendants()
                .find(|n| n.tag_name().name() == "txBody")
            else {
                continue;
            };
            if matches!(ph, "title" | "ctrTitle") {
                title = drawing_text(tx).replace('\n', " ");
                continue;
            }
            for p in tx.children().filter(|n| n.tag_name().name() == "p") {
                let spans = drawing_spans(p, &slide_rels);
                if spans.iter().all(|s| s.text.trim().is_empty()) {
                    continue;
                }
                let level: u8 = child(p, "pPr")
                    .and_then(|pp| attr(pp, "lvl"))
                    .and_then(|l| l.parse().ok())
                    .unwrap_or(0);
                let numbered = child(p, "pPr").is_some_and(|pp| child(pp, "buAutoNum").is_some());
                let no_bullet = child(p, "pPr").is_some_and(|pp| child(pp, "buNone").is_some());
                if matches!(ph, "subTitle")
                    || (no_bullet && level == 0)
                    || ph.is_empty()
                        && level == 0
                        && !numbered
                        && tx.children().filter(|n| n.tag_name().name() == "p").count() == 1
                {
                    body.push(Block::Paragraph(spans));
                } else {
                    body.push(Block::Item(numbered, level.min(8), spans));
                }
            }
        }
        let heading = if title.trim().is_empty() {
            format!("Slide {}", index + 1)
        } else {
            title.trim().to_string()
        };
        doc.blocks
            .push(Block::Heading(2, vec![Span::plain(heading)]));
        doc.blocks.extend(body);
        if notes
            && let Some((notes_part, _)) = slide_rels
                .values()
                .find(|(t, ext)| !ext && t.contains("notesSlide"))
            && let Some(nx) = pkg.text(&notes_part.clone())?
        {
            let nd = parse(&nx)?;
            let text: Vec<String> = nd
                .descendants()
                .filter(|n| n.tag_name().name() == "sp")
                .filter(|sp| {
                    sp.descendants()
                        .find(|n| n.tag_name().name() == "ph")
                        .and_then(|p| attr(p, "type"))
                        == Some("body")
                })
                .filter_map(|sp| sp.descendants().find(|n| n.tag_name().name() == "txBody"))
                .map(drawing_text)
                .filter(|t| !t.trim().is_empty())
                .collect();
            if !text.is_empty() {
                doc.blocks.push(Block::Quote(vec![Span {
                    text: format!("Notes: {}", text.join("\n")),
                    italic: true,
                    ..Span::default()
                }]));
            }
        }
    }
    if doc.blocks.is_empty() {
        return Err(Error::InvalidInput(
            "This presentation has no readable slides.".into(),
        ));
    }
    super::picture::resolve(&mut doc, |part| pkg.read(part).ok().flatten());
    doc.left_out.extend(super::doc::left_out_of(&pkg.names()));
    Ok(doc)
}

fn drawing_text(node: Node) -> String {
    node.children()
        .filter(|n| n.tag_name().name() == "p" || n.tag_name().name() == "txBody")
        .map(|p| {
            if p.tag_name().name() == "txBody" {
                return drawing_text(p);
            }
            p.descendants()
                .filter(|t| t.tag_name().name() == "t" || t.tag_name().name() == "br")
                .map(|t| {
                    if t.tag_name().name() == "br" {
                        "\n"
                    } else {
                        t.text().unwrap_or("")
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn drawing_spans(p: Node, rels: &HashMap<String, (String, bool)>) -> Vec<Span> {
    let mut out = Vec::new();
    for r in p.children().filter(Node::is_element) {
        match r.tag_name().name() {
            "r" | "fld" => {
                let rpr = child(r, "rPr");
                let flag = |n: &str| {
                    rpr.and_then(|x| attr(x, n))
                        .is_some_and(|v| v == "1" || v == "true")
                };
                let link = rpr
                    .and_then(|x| child(x, "hlinkClick"))
                    .and_then(|h| h.attributes().find(|a| a.name() == "id").map(|a| a.value()))
                    .and_then(|id| rels.get(id))
                    .map(|(t, _)| t.clone());
                out.push(Span {
                    text: child(r, "t").and_then(|t| t.text()).unwrap_or("").into(),
                    bold: flag("b"),
                    italic: flag("i"),
                    code: false,
                    link,
                });
            }
            "br" => out.push(Span::plain("\n")),
            _ => {}
        }
    }
    tidy(out)
}

pub(crate) fn read_odp(bytes: Vec<u8>, notes: bool) -> Result<Doc, Error> {
    let mut pkg = Package::open(bytes)?;
    let xml = pkg
        .text("content.xml")?
        .ok_or_else(|| Error::InvalidInput("This presentation has no content.".into()))?;
    let x = parse(&xml)?;
    let styles = odf_styles(&x);
    let mut lists = HashMap::new();
    odf_lists(&x, &mut lists);
    let mut doc = Doc {
        title: odf_title(&mut pkg).unwrap_or_default(),
        ..Doc::default()
    };
    for (index, page) in x
        .descendants()
        .filter(|n| n.tag_name().name() == "page")
        .enumerate()
    {
        let mut title = String::new();
        let mut body = Doc::default();
        // Frames inside groups count too; those of the notes page do not.
        // Words typed into drawn shapes count as well as those in text boxes.
        for frame in page.descendants().filter(|n| {
            matches!(
                n.tag_name().name(),
                "frame"
                    | "custom-shape"
                    | "rect"
                    | "ellipse"
                    | "circle"
                    | "polygon"
                    | "regular-polygon"
                    | "path"
                    | "caption"
                    | "connector"
            ) && !n.ancestors().any(|a| a.tag_name().name() == "notes")
        }) {
            if frame.tag_name().name() != "frame" {
                odf_blocks(frame, &styles, &lists, &mut body, 0, None);
                continue;
            }
            let class = frame
                .attributes()
                .find(|a| a.name() == "class")
                .map(|a| a.value())
                .unwrap_or("");
            let Some(text_box) = child(frame, "text-box") else {
                if let Some(table) = child(frame, "table") {
                    let wrapper = table.parent().unwrap_or(frame);
                    odf_blocks(wrapper, &styles, &lists, &mut body, 0, None);
                } else {
                    body.blocks.extend(odf_pictures(frame));
                }
                continue;
            };
            if class == "title" {
                let mut t = Doc::default();
                odf_blocks(text_box, &styles, &lists, &mut t, 0, None);
                title = super::doc::to_text(&t).trim().replace('\n', " ");
                continue;
            }
            odf_blocks(text_box, &styles, &lists, &mut body, 0, None);
        }
        let heading = if title.is_empty() {
            format!("Slide {}", index + 1)
        } else {
            title
        };
        doc.blocks
            .push(Block::Heading(2, vec![Span::plain(heading)]));
        doc.blocks.extend(body.blocks);
        if notes && let Some(n) = child(page, "notes") {
            let mut nd = Doc::default();
            for frame in n.children().filter(|n| n.tag_name().name() == "frame") {
                if let Some(tb) = child(frame, "text-box") {
                    odf_blocks(tb, &styles, &lists, &mut nd, 0, None);
                }
            }
            let text = super::doc::to_text(&nd);
            if !text.trim().is_empty() {
                doc.blocks.push(Block::Quote(vec![Span {
                    text: format!("Notes: {}", text.trim()),
                    italic: true,
                    ..Span::default()
                }]));
            }
        }
    }
    if doc.blocks.is_empty() {
        return Err(Error::InvalidInput(
            "This presentation has no readable slides.".into(),
        ));
    }
    super::picture::resolve(&mut doc, |part| pkg.read(part).ok().flatten());
    doc.left_out.extend(super::doc::left_out_of(&pkg.names()));
    Ok(doc)
}

// EPUB ------------------------------------------------------------------------

pub(crate) fn read_epub(bytes: Vec<u8>) -> Result<Doc, Error> {
    let mut pkg = Package::open(bytes)?;
    let container = pkg
        .text("META-INF/container.xml")?
        .ok_or_else(|| Error::InvalidInput("This e-book has no container.".into()))?;
    let cx = parse(&container)?;
    let opf_path = cx
        .descendants()
        .find(|n| n.tag_name().name() == "rootfile")
        .and_then(|n| attr(n, "full-path"))
        .ok_or_else(|| Error::InvalidInput("This e-book has no package file.".into()))?
        .to_string();
    let opf = pkg
        .text(&opf_path)?
        .ok_or_else(|| Error::InvalidInput("This e-book's package file is missing.".into()))?;
    let ox = parse(&opf)?;
    let manifest: HashMap<&str, &str> = ox
        .descendants()
        .filter(|n| n.tag_name().name() == "item")
        .filter_map(|n| Some((attr(n, "id")?, attr(n, "href")?)))
        .collect();
    let spine: Vec<String> = ox
        .descendants()
        .filter(|n| n.tag_name().name() == "itemref")
        .filter_map(|n| attr(n, "idref"))
        .filter_map(|id| manifest.get(id))
        .map(|href| resolve(&opf_path, &percent_decode(href)))
        .collect();
    // Font obfuscation also uses encryption.xml; only encrypted chapters (DRM)
    // make the text unreadable.
    if let Some(enc) = pkg.text("META-INF/encryption.xml")? {
        let ex = parse(&enc)?;
        let locked = ex
            .descendants()
            .filter(|n| n.tag_name().name() == "CipherReference")
            .filter_map(|n| attr(n, "URI"))
            .map(|uri| resolve("", &percent_decode(uri)))
            .any(|part| spine.contains(&part));
        if locked {
            return Err(Error::InvalidInput(
                "This e-book is protected by DRM, so its text can't be read.".into(),
            ));
        }
    }
    let mut doc = Doc {
        title: ox
            .descendants()
            .find(|n| n.tag_name().name() == "title")
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty()),
        ..Doc::default()
    };
    for (i, part) in spine.iter().enumerate() {
        let Some(html) = pkg.text(part)? else {
            continue;
        };
        let (html, pictures) = mark_epub_pictures(&html, part);
        let chapter = super::doc::from_html_marked(&html, pictures);
        if i > 0 && !chapter.blocks.is_empty() {
            doc.blocks.push(Block::PageBreak);
        }
        doc.blocks.extend(chapter.blocks);
    }
    super::picture::resolve(&mut doc, |part| {
        if part.starts_with("data:") {
            super::doc::data_uri(part)
        } else {
            pkg.read(part).ok().flatten()
        }
    });
    Ok(doc)
}

/// Replace each picture in a chapter with a mark that survives the reading of
/// its text, and say which part of the book every mark stands for.
fn mark_epub_pictures(html: &str, chapter: &str) -> (String, Vec<String>) {
    super::doc::mark_pictures(html, |source| {
        if source.starts_with("data:") {
            Some(source.to_string())
        } else if source.contains(':') {
            None
        } else {
            let source = source.split(['#', '?']).next().unwrap_or(source);
            Some(resolve(chapter, &percent_decode(source)))
        }
    })
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            // Bytes, not `text`: a multi-byte letter may follow the `%`.
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
            && let Ok(digits) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(digits, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod percent_tests {
    #[test]
    fn a_percent_before_a_multibyte_letter_is_kept() {
        assert_eq!(super::percent_decode("a%20b.png"), "a b.png");
        for odd in ["%a\u{e9}.png", "%\u{20ac}", "100%", "%+5x"] {
            assert_eq!(super::percent_decode(odd), odd);
        }
    }
}

// Writers ---------------------------------------------------------------------

fn zip_options(level: u8) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(level.into()))
        .last_modified_time(zip::DateTime::default())
}

fn run_xml(span: &Span) -> String {
    let mut props = String::new();
    if span.bold {
        props.push_str("<w:b/>");
    }
    if span.italic {
        props.push_str("<w:i/>");
    }
    if span.code {
        props.push_str(
            "<w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/>",
        );
    }
    if span.link.is_some() {
        props.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
    }
    let mut out = String::new();
    for (i, line) in span.text.split('\n').enumerate() {
        if i > 0 {
            out.push_str(&format!("<w:r><w:rPr>{props}</w:rPr><w:br/></w:r>"));
        }
        for (j, piece) in line.split('\t').enumerate() {
            if j > 0 {
                out.push_str(&format!("<w:r><w:rPr>{props}</w:rPr><w:tab/></w:r>"));
            }
            if !piece.is_empty() {
                out.push_str(&format!(
                    "<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                    escape_xml(piece)
                ));
            }
        }
    }
    out
}

pub(crate) fn write_docx(doc: &Doc) -> Result<Vec<u8>, Error> {
    let mut links: Vec<String> = Vec::new();
    let mut media = Media::default();
    let mut body = String::new();
    // Numbered lists seen so far; each separate one counts from the start.
    let mut numbered_lists = 0usize;
    let mut in_numbered = false;
    let spans_xml = |spans: &[Span], links: &mut Vec<String>| {
        let mut out = String::new();
        for span in spans {
            match &span.link {
                Some(url) => {
                    links.push(url.clone());
                    out.push_str(&format!(
                        "<w:hyperlink r:id=\"rLink{}\">{}</w:hyperlink>",
                        links.len(),
                        run_xml(span)
                    ));
                }
                None => out.push_str(&run_xml(span)),
            }
        }
        out
    };
    for block in &doc.blocks {
        match block {
            Block::Item(true, ..) if !in_numbered => {
                in_numbered = true;
                numbered_lists += 1;
            }
            // Bullets nested in a numbered list don't end it.
            Block::Item(false, level, _) if *level > 0 => {}
            Block::Item(true, ..) => {}
            _ => in_numbered = false,
        }
        match block {
            Block::Heading(level, s) => body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"Heading{}\"/></w:pPr>{}</w:p>",
                level.clamp(&1, &6),
                spans_xml(s, &mut links)
            )),
            Block::Paragraph(s) => {
                body.push_str(&format!("<w:p>{}</w:p>", spans_xml(s, &mut links)))
            }
            Block::Item(ordered, level, s) => body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/><w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{}\"/></w:numPr></w:pPr>{}</w:p>",
                if *ordered { numbered_lists + 1 } else { 1 },
                spans_xml(s, &mut links)
            )),
            Block::Quote(s) => body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"Quote\"/></w:pPr>{}</w:p>",
                spans_xml(s, &mut links)
            )),
            Block::Code(c) => {
                for line in c.split('\n') {
                    body.push_str(&format!(
                        "<w:p><w:pPr><w:pStyle w:val=\"Code\"/></w:pPr>{}</w:p>",
                        run_xml(&Span { text: line.into(), code: true, ..Span::default() })
                    ));
                }
            }
            Block::Table(rows) => {
                let width = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                body.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr><w:tblGrid>");
                for _ in 0..width {
                    body.push_str(&format!("<w:gridCol w:w=\"{}\"/>", 9000 / width));
                }
                body.push_str("</w:tblGrid>");
                for (i, row) in rows.iter().enumerate() {
                    body.push_str("<w:tr>");
                    for col in 0..width {
                        let text = row.get(col).map(String::as_str).unwrap_or("");
                        body.push_str(&format!(
                            "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/></w:tcPr><w:p>{}</w:p></w:tc>",
                            9000 / width,
                            run_xml(&Span { text: text.into(), bold: i == 0, ..Span::default() })
                        ));
                    }
                    body.push_str("</w:tr>");
                }
                body.push_str("</w:tbl><w:p/>");
            }
            Block::Image(p) => {
                // The page's text width and most of its height.
                let (w, h) = p.fit(451.0, 680.0);
                let (cx, cy) = ((w * 12_700.0) as u64, (h * 12_700.0) as u64);
                let file = media.add(p) + 1;
                let id = body.len() + 1;
                body.push_str(&format!("<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"Picture {id}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rImage{file}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>", escape_xml(&p.alt)));
            }
            Block::Rule => body.push_str("<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>"),
            Block::PageBreak => body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>"),
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let mut doc_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/><Relationship Id=\"rNumbering\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>",
    );
    for (i, url) in links.iter().enumerate() {
        doc_rels.push_str(&format!(
            "<Relationship Id=\"rLink{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
            i + 1,
            escape_xml(url)
        ));
    }
    for (i, p) in media.0.iter().enumerate() {
        doc_rels.push_str(&format!(
            "<Relationship Id=\"rImage{0}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{0}.{1}\"/>",
            i + 1,
            p.extension()
        ));
    }
    doc_rels.push_str("</Relationships>");
    let mut styles = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>",
    );
    for (level, size) in [(1, 40), (2, 32), (3, 28), (4, 24), (5, 22), (6, 22)] {
        styles.push_str(&format!("<w:style w:type=\"paragraph\" w:styleId=\"Heading{level}\"><w:name w:val=\"heading {level}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"80\"/><w:outlineLvl w:val=\"{}\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr></w:style>", level - 1));
    }
    styles.push_str("<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"40\"/></w:pPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:ind w:left=\"720\"/></w:pPr><w:rPr><w:i/><w:color w:val=\"555555\"/></w:rPr></w:style><w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:shd w:val=\"clear\" w:fill=\"F4F4F6\"/></w:pPr><w:rPr><w:rFonts w:ascii=\"Courier New\" w:hAnsi=\"Courier New\" w:cs=\"Courier New\"/><w:sz w:val=\"20\"/></w:rPr></w:style><w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style><w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/></w:style></w:styles>");
    let mut numbering = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    );
    for (id, ordered) in [(1, false), (2, true)] {
        numbering.push_str(&format!("<w:abstractNum w:abstractNumId=\"{id}\">"));
        for lvl in 0..9 {
            let (fmt, text) = if ordered {
                ("decimal", format!("%{}.", lvl + 1))
            } else {
                ("bullet", ["•", "◦", "▪"][lvl % 3].to_string())
            };
            numbering.push_str(&format!("<w:lvl w:ilvl=\"{lvl}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>", 720 * (lvl + 1)));
        }
        numbering.push_str("</w:abstractNum>");
    }
    numbering.push_str("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"1\"/></w:num>");
    for list in 0..numbered_lists.max(1) {
        numbering.push_str(&format!(
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"2\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/></w:lvlOverride></w:num>",
            list + 2
        ));
    }
    numbering.push_str("</w:numbering>");
    let title = escape_xml(&doc.inferred_title().unwrap_or_default());
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{title}</dc:title></cp:coreProperties>"
    );
    let parts: [(&str, &str); 7] = [
        (
            "[Content_Types].xml",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>",
        ),
        ("word/document.xml", &document),
        ("word/_rels/document.xml.rels", &doc_rels),
        ("word/styles.xml", &styles),
        ("word/numbering.xml", &numbering),
        ("docProps/core.xml", &core),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in parts {
        zip.start_file(name, zip_options(6)).map_err(zip_error)?;
        zip.write_all(xml.as_bytes())?;
    }
    media.write(&mut zip, "word/media/image")?;
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

/// The pictures of a document being written, each stored once.
#[derive(Default)]
struct Media(Vec<Picture>);

impl Media {
    fn add(&mut self, picture: &Picture) -> usize {
        self.0
            .iter()
            .position(|p| p.data == picture.data)
            .unwrap_or_else(|| {
                self.0.push(picture.clone());
                self.0.len() - 1
            })
    }
    fn write(&self, zip: &mut ZipWriter<Cursor<Vec<u8>>>, prefix: &str) -> Result<(), Error> {
        for (i, p) in self.0.iter().enumerate() {
            // Pictures are already compressed.
            let stored = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .last_modified_time(zip::DateTime::default());
            zip.start_file(format!("{prefix}{}.{}", i + 1, p.extension()), stored)
                .map_err(zip_error)?;
            zip.write_all(&p.data)?;
        }
        Ok(())
    }
}

/// OpenDocument collapses runs of spaces, so all but a single space between
/// words are written as space elements.
fn odf_escape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let words = rest.find(' ').unwrap_or(rest.len());
        out.push_str(&escape_xml(&rest[..words]));
        rest = &rest[words..];
        let spaces = rest.len() - rest.trim_start_matches(' ').len();
        if spaces == 0 {
            continue;
        }
        let mut count = spaces;
        if words > 0 && spaces < rest.len() {
            out.push(' ');
            count -= 1;
        }
        if count > 0 {
            out.push_str(&format!("<text:s text:c=\"{count}\"/>"));
        }
        rest = &rest[spaces..];
    }
    out
}

pub(crate) fn write_odt(doc: &Doc) -> Result<Vec<u8>, Error> {
    let span_xml = |s: &Span| {
        let mut text = String::new();
        for (i, line) in s.text.split('\n').enumerate() {
            if i > 0 {
                text.push_str("<text:line-break/>");
            }
            for (j, piece) in line.split('\t').enumerate() {
                if j > 0 {
                    text.push_str("<text:tab/>");
                }
                text.push_str(&odf_escape(piece));
            }
        }
        let style = match (s.bold, s.italic, s.code) {
            (_, _, true) => Some("TCode"),
            (true, true, _) => Some("TBoldItalic"),
            (true, false, _) => Some("TBold"),
            (false, true, _) => Some("TItalic"),
            _ => None,
        };
        if let Some(style) = style {
            text = format!("<text:span text:style-name=\"{style}\">{text}</text:span>");
        }
        if let Some(url) = &s.link {
            text = format!(
                "<text:a xlink:type=\"simple\" xlink:href=\"{}\">{text}</text:a>",
                escape_xml(url)
            );
        }
        text
    };
    let spans_xml = |spans: &[Span]| spans.iter().map(span_xml).collect::<String>();
    let mut media = Media::default();
    let mut body = String::new();
    let mut open: Vec<bool> = Vec::new();
    for block in &doc.blocks {
        if let Block::Item(ordered, level, s) = block {
            let depth = *level as usize + 1;
            while open.len() > depth {
                open.pop();
                body.push_str("</text:list></text:list-item>");
            }
            // Bullets turning into numbers at one depth start a new list.
            if open.len() == depth && open.last() != Some(ordered) {
                open.pop();
                body.push_str(if open.is_empty() {
                    "</text:list>"
                } else {
                    "</text:list></text:list-item>"
                });
            }
            while open.len() < depth {
                // Every level names its style, so a numbered list nested in
                // bullets (or the reverse) keeps its own markers.
                if !open.is_empty() {
                    body.push_str("<text:list-item>");
                }
                body.push_str(&format!(
                    "<text:list text:style-name=\"{}\">",
                    if *ordered { "LNumbered" } else { "LBullet" }
                ));
                open.push(*ordered);
            }
            body.push_str(&format!(
                "<text:list-item><text:p text:style-name=\"PList\">{}</text:p></text:list-item>",
                spans_xml(s)
            ));
            continue;
        }
        while open.pop().is_some() {
            body.push_str(if open.is_empty() {
                "</text:list>"
            } else {
                "</text:list></text:list-item>"
            });
        }
        match block {
            Block::Heading(level, s) => body.push_str(&format!(
                "<text:h text:style-name=\"H{0}\" text:outline-level=\"{0}\">{1}</text:h>",
                level.clamp(&1, &6),
                spans_xml(s)
            )),
            Block::Paragraph(s) => body.push_str(&format!(
                "<text:p text:style-name=\"PBody\">{}</text:p>",
                spans_xml(s)
            )),
            Block::Quote(s) => body.push_str(&format!(
                "<text:p text:style-name=\"PQuote\">{}</text:p>",
                spans_xml(s)
            )),
            Block::Code(c) => {
                for line in c.split('\n') {
                    body.push_str(&format!(
                        "<text:p text:style-name=\"PCode\">{}</text:p>",
                        span_xml(&Span::plain(line))
                    ));
                }
            }
            Block::Table(rows) => {
                let width = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                body.push_str(&format!("<table:table table:name=\"Table{}\"><table:table-column table:number-columns-repeated=\"{width}\"/>", body.len()));
                for (i, row) in rows.iter().enumerate() {
                    body.push_str("<table:table-row>");
                    for col in 0..width {
                        let cell = row.get(col).map(String::as_str).unwrap_or("");
                        let span = Span {
                            text: cell.into(),
                            bold: i == 0,
                            ..Span::default()
                        };
                        body.push_str(&format!("<table:table-cell table:style-name=\"CBorder\" office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>", span_xml(&span)));
                    }
                    body.push_str("</table:table-row>");
                }
                body.push_str("</table:table>");
            }
            Block::Image(p) => {
                let (w, h) = p.fit(453.0, 680.0);
                let file = media.add(p) + 1;
                body.push_str(&format!(
                    "<text:p text:style-name=\"PBody\"><draw:frame draw:name=\"Picture{}\" text:anchor-type=\"as-char\" svg:width=\"{w:.1}pt\" svg:height=\"{h:.1}pt\"><draw:image xlink:href=\"Pictures/image{file}.{}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/></draw:frame></text:p>",
                    body.len(),
                    p.extension()
                ));
            }
            Block::Rule => body.push_str("<text:p text:style-name=\"PRule\"/>"),
            Block::PageBreak => body.push_str("<text:p text:style-name=\"PBreak\"/>"),
            Block::Item(..) => {}
        }
    }
    while open.pop().is_some() {
        body.push_str(if open.is_empty() {
            "</text:list>"
        } else {
            "</text:list></text:list-item>"
        });
    }
    let ns = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" xmlns:style-ns=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\"";
    let mut auto = String::new();
    for (name, props) in [
        ("TBold", "fo:font-weight=\"bold\""),
        ("TItalic", "fo:font-style=\"italic\""),
        (
            "TBoldItalic",
            "fo:font-weight=\"bold\" fo:font-style=\"italic\"",
        ),
        (
            "TCode",
            "style:font-name=\"Courier New\" fo:font-family=\"'Courier New'\"",
        ),
    ] {
        auto.push_str(&format!("<style:style style:name=\"{name}\" style:family=\"text\"><style:text-properties {props}/></style:style>"));
    }
    for (level, size) in [(1, 20), (2, 16), (3, 14), (4, 12), (5, 11), (6, 11)] {
        auto.push_str(&format!("<style:style style:name=\"H{level}\" style:family=\"paragraph\"><style:paragraph-properties fo:margin-top=\"0.4cm\" fo:margin-bottom=\"0.15cm\" fo:keep-with-next=\"always\"/><style:text-properties fo:font-size=\"{size}pt\" fo:font-weight=\"bold\"/></style:style>"));
    }
    auto.push_str("<style:style style:name=\"PBody\" style:family=\"paragraph\"><style:paragraph-properties fo:margin-bottom=\"0.25cm\"/></style:style><style:style style:name=\"PList\" style:family=\"paragraph\"/><style:style style:name=\"PQuote\" style:family=\"paragraph\"><style:paragraph-properties fo:margin-left=\"1cm\" fo:margin-bottom=\"0.25cm\"/><style:text-properties fo:font-style=\"italic\" fo:color=\"#555555\"/></style:style><style:style style:name=\"PCode\" style:family=\"paragraph\"><style:paragraph-properties fo:background-color=\"#f4f4f6\"/><style:text-properties style:font-name=\"Courier New\" fo:font-family=\"'Courier New'\" fo:font-size=\"10pt\"/></style:style><style:style style:name=\"PRule\" style:family=\"paragraph\"><style:paragraph-properties fo:border-bottom=\"0.5pt solid #999999\" fo:margin-bottom=\"0.25cm\"/></style:style><style:style style:name=\"PBreak\" style:family=\"paragraph\"><style:paragraph-properties fo:break-after=\"page\"/></style:style><style:style style:name=\"CBorder\" style:family=\"table-cell\"><style:table-cell-properties fo:border=\"0.5pt solid #999999\" fo:padding=\"0.1cm\"/></style:style>");
    let level = |n: usize, numbered: bool| {
        let indent = format!(
            "<style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" fo:text-indent=\"-0.6cm\" fo:margin-left=\"{:.1}cm\"/></style:list-level-properties>",
            1.2 * n as f32
        );
        if numbered {
            format!(
                "<text:list-level-style-number text:level=\"{n}\" style:num-format=\"1\" style:num-suffix=\".\">{indent}</text:list-level-style-number>"
            )
        } else {
            format!(
                "<text:list-level-style-bullet text:level=\"{n}\" text:bullet-char=\"{}\">{indent}</text:list-level-style-bullet>",
                ["•", "◦", "▪"][(n - 1) % 3]
            )
        }
    };
    let lists = format!(
        "<text:list-style style:name=\"LBullet\">{}</text:list-style><text:list-style style:name=\"LNumbered\">{}</text:list-style>",
        (1..=9).map(|n| level(n, false)).collect::<String>(),
        (1..=9).map(|n| level(n, true)).collect::<String>()
    );
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content {ns} office:version=\"1.3\"><office:font-face-decls/><office:automatic-styles>{auto}{lists}</office:automatic-styles><office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let title = escape_xml(&doc.inferred_title().unwrap_or_default());
    let meta = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-meta {ns} office:version=\"1.3\"><office:meta><dc:title>{title}</dc:title><meta:generator>Filewirl</meta:generator></office:meta></office:document-meta>"
    );
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-styles {ns} office:version=\"1.3\"><office:styles><style:default-style style:family=\"paragraph\"><style:text-properties fo:font-size=\"11pt\"/></style:default-style></office:styles><office:automatic-styles><style:page-layout style:name=\"PM1\"><style:page-layout-properties fo:page-width=\"21cm\" fo:page-height=\"29.7cm\" fo:margin-top=\"2.5cm\" fo:margin-bottom=\"2.5cm\" fo:margin-left=\"2.5cm\" fo:margin-right=\"2.5cm\"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name=\"Standard\" style:page-layout-name=\"PM1\"/></office:master-styles></office:document-styles>"
    );
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/><manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>";
    let mut manifest = manifest.to_string();
    for (i, p) in media.0.iter().enumerate() {
        manifest.push_str(&format!(
            "<manifest:file-entry manifest:full-path=\"Pictures/image{}.{}\" manifest:media-type=\"{}\"/>",
            i + 1,
            p.extension(),
            p.mime()
        ));
    }
    manifest.push_str("</manifest:manifest>");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    // The mimetype entry comes first and uncompressed, as the format requires.
    zip.start_file(
        "mimetype",
        SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .last_modified_time(zip::DateTime::default()),
    )
    .map_err(zip_error)?;
    zip.write_all(b"application/vnd.oasis.opendocument.text")?;
    for (name, xml) in [
        ("content.xml", content.as_str()),
        ("styles.xml", styles.as_str()),
        ("meta.xml", meta.as_str()),
        ("META-INF/manifest.xml", manifest.as_str()),
    ] {
        zip.start_file(name, zip_options(6)).map_err(zip_error)?;
        zip.write_all(xml.as_bytes())?;
    }
    media.write(&mut zip, "Pictures/image")?;
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

pub(crate) fn zip_error(e: zip::result::ZipError) -> Error {
    use std::io::ErrorKind::{InvalidData, UnexpectedEof};
    let damaged =
        || Error::InvalidInput("This file is damaged or incomplete and can't be opened.".into());
    match e {
        zip::result::ZipError::Io(io) if matches!(io.kind(), UnexpectedEof | InvalidData) => {
            damaged()
        }
        zip::result::ZipError::Io(io) => Error::Io(io),
        zip::result::ZipError::InvalidArchive(_) => damaged(),
        other => Error::InvalidInput(format!("The archive could not be processed: {other}")),
    }
}

// Embedded media -----------------------------------------------------------------

/// Pictures, audio and video stored inside DOCX, XLSX, PPTX, OpenDocument and
/// EPUB packages, saved into a new folder per input.
pub(crate) fn extract_media(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("extracting", index, total);
        if input
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            pdf_pictures(ctx, done, input)?;
            continue;
        }
        let mut pkg = Package::open(read_bounded(input)?)?;
        let media: Vec<String> = pkg
            .names()
            .into_iter()
            .filter(|n| {
                let lower = n.to_ascii_lowercase();
                let folder = lower.contains("/media/")
                    || lower.starts_with("pictures/")
                    || lower.contains("/images/")
                    || lower.starts_with("media/")
                    || lower.contains("/image/");
                let ext = lower.rsplit('.').next().unwrap_or("");
                let media_ext = matches!(
                    ext,
                    "png"
                        | "jpg"
                        | "jpeg"
                        | "gif"
                        | "bmp"
                        | "tif"
                        | "tiff"
                        | "webp"
                        | "svg"
                        | "emf"
                        | "wmf"
                        | "mp3"
                        | "m4a"
                        | "wav"
                        | "mp4"
                        | "mov"
                        | "m4v"
                        | "avi"
                        | "wmv"
                        | "ogg"
                        | "webm"
                );
                // The preview picture of the document itself is not part of it.
                (folder || lower.ends_with(".jpeg") || lower.ends_with(".png"))
                    && !lower.starts_with("docprops/")
                    && !lower.starts_with("thumbnails/")
                    && media_ext
                    && !n.ends_with('/')
            })
            .collect();
        if media.is_empty() {
            done.notices.push(format!(
                "{} has no embedded pictures or media.",
                display_name(input)
            ));
            continue;
        }
        let stage = ctx.stage_directory(input)?;
        let mut used = std::collections::HashSet::new();
        for name in &media {
            ctx.cancel.check()?;
            let Some(bytes) = pkg.read(name)? else {
                continue;
            };
            let base = name.rsplit('/').next().unwrap_or(name);
            let safe = match base.rsplit_once('.') {
                Some((name, ext)) if !name.is_empty() => {
                    format!("{}.{ext}", crate::naming::portable_stem(name))
                }
                _ => format!("media{base}"),
            };
            let mut candidate = safe.clone();
            let mut n = 1;
            while !used.insert(candidate.to_ascii_lowercase()) {
                n += 1;
                let (s, e) = safe.rsplit_once('.').unwrap_or((&safe, ""));
                candidate = format!("{s} ({n}).{e}");
            }
            std::fs::write(stage.path().join(&candidate), &bytes)?;
        }
        let folder = ctx.name_or(format!("{} media", stem(input)));
        ctx.publish_directory(done, stage, input, &folder)?;
    }
    // With nothing to save, say why instead of reporting a failed result.
    if done.outputs.is_empty() {
        return Err(Error::InvalidInput(done.notices.join(" ")));
    }
    ctx.step("extracting", total, total);
    Ok(())
}

/// Saves the pictures inside a PDF into a new folder beside it.
fn pdf_pictures(
    ctx: &Context,
    done: &mut FileToolCompleted,
    input: &std::path::Path,
) -> Result<(), Error> {
    let (pictures, skipped) = super::pdf_media::pictures(&read_bounded(input)?)?;
    if skipped > 0 {
        done.notices.push(format!(
            "{} picture{} in {} use a format Filewirl can't save faithfully (such as fax or JBIG2 scans, or special colour spaces) and {} skipped.",
            skipped,
            if skipped == 1 { "" } else { "s" },
            display_name(input),
            if skipped == 1 { "was" } else { "were" },
        ));
    }
    if pictures.is_empty() {
        if skipped == 0 {
            done.notices
                .push(format!("{} has no embedded pictures.", display_name(input)));
        }
        return Ok(());
    }
    let stage = ctx.stage_directory(input)?;
    let width = pictures.len().to_string().len().max(3);
    for (i, picture) in pictures.iter().enumerate() {
        ctx.cancel.check()?;
        let name = format!("picture-{:0width$}.{}", i + 1, picture.ext);
        std::fs::write(stage.path().join(name), &picture.bytes)?;
    }
    let folder = ctx.name_or(format!("{} pictures", stem(input)));
    ctx.publish_directory(done, stage, input, &folder)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::doc::from_markdown;
    fn sample() -> Doc {
        from_markdown(
            "# Report\n\nIntro with **bold**, *italic* and [link](https://example.com).\n\n- a\n- b\n    1. c\n\n| h1 | h2 |\n|---|---|\n| x | y |\n\n> note\n",
        )
    }
    #[test]
    fn docx_writer_round_trips_through_the_reader() {
        let doc = sample();
        let bytes = write_docx(&doc).unwrap();
        let back = read_docx(bytes).unwrap();
        assert_eq!(back.title.as_deref(), Some("Report"));
        assert_eq!(back.blocks, doc.blocks);
    }
    #[test]
    fn odt_writer_round_trips_through_the_reader() {
        let doc = sample();
        let back = read_odt(write_odt(&doc).unwrap()).unwrap();
        assert_eq!(back.title.as_deref(), Some("Report"));
        let text = super::super::doc::to_text(&back);
        for needle in [
            "Report",
            "Intro with bold, italic and link.",
            "• a",
            "1. c",
            "h1\th2",
            "note",
        ] {
            assert!(text.contains(needle), "{needle} missing from {text}");
        }
        let Block::Paragraph(spans) = &back.blocks[1] else {
            panic!()
        };
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(
            spans
                .iter()
                .any(|s| s.link.as_deref() == Some("https://example.com"))
        );
    }
    fn epub(extra: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip_options(1);
        let mut files = vec![
            (
                "META-INF/container.xml",
                r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#,
            ),
            (
                "OEBPS/book.opf",
                r#"<package xmlns="http://www.idpf.org/2007/opf"><metadata><title>Tale</title></metadata><manifest><item id="c1" href="c1.xhtml"/></manifest><spine><itemref idref="c1"/></spine></package>"#,
            ),
            (
                "OEBPS/c1.xhtml",
                "<html><body><h1>One</h1><p>Once upon a time.</p></body></html>",
            ),
        ];
        files.extend_from_slice(extra);
        for (name, body) in files {
            zip.start_file(name, opts).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    fn package(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in parts {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn word_style_lists_merged_cells_and_text_boxes_are_read() {
        let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
        let paragraph = |style: &str, text: &str| {
            format!(
                "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"
            )
        };
        let body = format!(
            "<w:document {w}><w:body>{}{}<w:p><w:sdt><w:sdtContent><w:r><w:t>filled in</w:t></w:r></w:sdtContent></w:sdt></w:p><w:p><w:r><w:drawing><w:txbxContent>{}</w:txbxContent></w:drawing></w:r></w:p><w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val=\"2\"/></w:tcPr><w:p><w:r><w:t>wide</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>end</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>",
            paragraph("Dots", "dot"),
            paragraph("Count2", "count"),
            paragraph("Normal", "boxed"),
        );
        let styles = format!(
            "<w:styles {w}><w:style w:styleId=\"Dots\"><w:name w:val=\"List Bullet\"/><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:style><w:style w:styleId=\"Count\"><w:name w:val=\"List Number\"/><w:pPr><w:numPr><w:numId w:val=\"2\"/></w:numPr></w:pPr></w:style><w:style w:styleId=\"Count2\"><w:name w:val=\"List Number 2\"/><w:basedOn w:val=\"Count\"/></w:style></w:styles>"
        );
        let numbering = format!(
            "<w:numbering {w}><w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"bullet\"/></w:lvl></w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"decimal\"/></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num></w:numbering>"
        );
        let doc = read_docx(package(&[
            ("word/document.xml", &body),
            ("word/styles.xml", &styles),
            ("word/numbering.xml", &numbering),
        ]))
        .unwrap();
        let item =
            |ordered, level, text: &str| Block::Item(ordered, level, vec![Span::plain(text)]);
        assert_eq!(
            doc.blocks,
            vec![
                item(false, 0, "dot"),
                item(true, 1, "count"),
                Block::Paragraph(vec![Span::plain("filled in")]),
                Block::Paragraph(vec![Span::plain("boxed")]),
                Block::Table(vec![vec!["wide".into(), String::new(), "end".into()]]),
            ]
        );
    }

    #[test]
    fn opendocument_list_kinds_come_from_the_list_style() {
        let ns = "xmlns:office=\"o\" xmlns:text=\"t\" xmlns:style=\"s\" xmlns:table=\"b\"";
        // Names as LibreOffice writes them, which say nothing about the kind.
        let content = format!(
            "<office:document-content {ns}><office:automatic-styles><text:list-style style:name=\"L1\"><text:list-level-style-number text:level=\"1\" style:num-format=\"1\"/></text:list-style><text:list-style style:name=\"WWNum1\"><text:list-level-style-bullet text:level=\"1\"/></text:list-style></office:automatic-styles><office:body><office:text><text:list text:style-name=\"L1\"><text:list-item><text:p>first</text:p></text:list-item></text:list><text:list text:style-name=\"WWNum1\"><text:list-item><text:p>point</text:p></text:list-item></text:list><table:table><table:table-row><table:table-cell><text:p>wide</text:p></table:table-cell><table:covered-table-cell/><table:table-cell><text:p>end</text:p></table:table-cell></table:table-row></table:table></office:text></office:body></office:document-content>"
        );
        let doc = read_odt(package(&[("content.xml", &content)])).unwrap();
        assert_eq!(
            doc.blocks,
            vec![
                Block::Item(true, 0, vec![Span::plain("first")]),
                Block::Item(false, 0, vec![Span::plain("point")]),
                Block::Table(vec![vec!["wide".into(), String::new(), "end".into()]]),
            ]
        );
    }

    #[test]
    fn pictures_survive_word_opendocument_and_html() {
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(12, 8)
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut doc = Doc::default();
        doc.blocks
            .push(Block::Paragraph(vec![Span::plain("before")]));
        for _ in 0..2 {
            doc.blocks
                .push(Block::Image(Picture::placeholder("a", Some((72.0, 48.0)))));
        }
        crate::files::picture::resolve(&mut doc, |_| Some(png.clone()));
        let word = read_docx(write_docx(&doc).unwrap()).unwrap();
        let open = read_odt(write_odt(&doc).unwrap()).unwrap();
        let web = crate::files::doc::from_html(&crate::files::doc::to_html(&doc));
        for back in [word, open, web] {
            let pictures: Vec<&Picture> = back
                .blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Image(p) => Some(p),
                    _ => None,
                })
                .collect();
            assert_eq!((pictures.len(), back.lost_pictures), (2, 0));
            assert_eq!(pictures[0].pixels, (12, 8));
            assert_eq!(*pictures[0].data, png);
        }
    }

    #[test]
    fn epub_reads_spine_and_refuses_drm_chapters_only() {
        let doc = read_epub(epub(&[])).unwrap();
        assert_eq!(doc.title.as_deref(), Some("Tale"));
        assert!(super::super::doc::to_text(&doc).contains("Once upon a time."));
        let fonts = r#"<encryption><EncryptedData><CipherData><CipherReference URI="OEBPS/font.otf"/></CipherData></EncryptedData></encryption>"#;
        assert!(read_epub(epub(&[("META-INF/encryption.xml", fonts)])).is_ok());
        let drm = r#"<encryption><EncryptedData><CipherData><CipherReference URI="OEBPS/c1.xhtml"/></CipherData></EncryptedData></encryption>"#;
        let err = read_epub(epub(&[("META-INF/encryption.xml", drm)])).unwrap_err();
        assert!(err.to_string().contains("DRM"), "{err}");
    }
    #[test]
    fn relative_part_paths_resolve() {
        assert_eq!(
            resolve("ppt/slides/slide1.xml", "../notesSlides/n1.xml"),
            "ppt/notesSlides/n1.xml"
        );
        assert_eq!(
            resolve("word/document.xml", "media/a.png"),
            "word/media/a.png"
        );
        assert_eq!(resolve("", "word/document.xml"), "word/document.xml");
        assert_eq!(percent_decode("a%20b.xhtml"), "a b.xhtml");
    }
    #[test]
    fn pptx_slides_titles_bullets_and_notes() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip_options(1);
        let files = [
            (
                "_rels/.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="x" Target="ppt/presentation.xml"/></Relationships>"#,
            ),
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst><p:sldId id="256" r:id="rS1"/></p:sldIdLst></p:presentation>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rS1" Type="x" Target="slides/slide1.xml"/></Relationships>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Quarterly plan</a:t></a:r></a:p></p:txBody></p:sp><p:sp><p:nvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:rPr b="1"/><a:t>Grow</a:t></a:r></a:p><a:p><a:pPr lvl="1"/><a:r><a:t>Hire</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
            ),
            (
                "ppt/slides/_rels/slide1.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rN" Type="x" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#,
            ),
            (
                "ppt/notesSlides/notesSlide1.xml",
                r#"<p:notes xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Say hello</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#,
            ),
        ];
        for (n, x) in files {
            zip.start_file(n, opts).unwrap();
            zip.write_all(x.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let doc = read_pptx(bytes.clone(), true).unwrap();
        assert_eq!(
            doc.blocks[0],
            Block::Heading(2, vec![Span::plain("Quarterly plan")])
        );
        assert!(
            matches!(&doc.blocks[1], Block::Item(false, 0, s) if s[0].bold && s[0].text == "Grow")
        );
        assert!(matches!(&doc.blocks[2], Block::Item(false, 1, s) if s[0].text == "Hire"));
        assert!(matches!(&doc.blocks[3], Block::Quote(s) if s[0].text == "Notes: Say hello"));
        assert_eq!(read_pptx(bytes, false).unwrap().blocks.len(), 3);
    }
    #[test]
    fn written_documents_keep_spaces_and_restart_numbering() {
        let item = |text: &str| Block::Item(true, 0, vec![Span::plain(text)]);
        let doc = Doc {
            blocks: vec![
                Block::Code("fn a() {\n    b();\n}".into()),
                item("one"),
                Block::Paragraph(vec![Span::plain("between")]),
                item("again"),
            ],
            ..Doc::default()
        };
        let odt = read_odt(write_odt(&doc).unwrap()).unwrap();
        assert!(
            super::super::doc::to_text(&odt).contains("    b();"),
            "{odt:?}"
        );
        let mut pkg = Package::open(write_docx(&doc).unwrap()).unwrap();
        let body = pkg.text("word/document.xml").unwrap().unwrap();
        assert!(body.contains("<w:numId w:val=\"2\"/>"));
        assert!(body.contains("<w:numId w:val=\"3\"/>"));
    }

    #[test]
    fn headers_and_comments_are_named_as_left_out() {
        use crate::files::doc::LeftOut::{Comments, Headers};
        let left = |doc: Doc| doc.left_out.into_iter().collect::<Vec<_>>();
        let word = |name: &str, inner: &str| {
            package(&[
                (
                    "word/document.xml",
                    r#"<w:document xmlns:w="w"><w:body><w:p><w:r><w:t>Body</w:t></w:r></w:p></w:body></w:document>"#,
                ),
                (name, &format!(r#"<w:x xmlns:w="w">{inner}</w:x>"#)),
            ])
        };
        let text = |t: &str| format!("<w:p><w:r><w:t>{t}</w:t></w:r></w:p>");
        let read = |name: &str, inner: &str| left(read_docx(word(name, inner)).unwrap());
        assert_eq!(read("word/header1.xml", &text("Company")), [Headers]);
        assert_eq!(read("word/footer2.xml", &text("12")), []);
        let comment = format!("<w:comment>{}</w:comment>", text("Why?"));
        assert_eq!(read("word/comments.xml", &comment), [Comments]);
        assert_eq!(read("word/comments.xml", ""), []);
        // Damage in one of these, or in the title, still gives the text.
        assert_eq!(read("word/header1.xml", "<w:p"), [Headers]);
        assert_eq!(read("docProps/core.xml", "<w:p"), []);
        let odt = package(&[
            (
                "content.xml",
                r#"<o:d xmlns:o="o" xmlns:t="t"><o:body><o:text><t:p>Body<o:annotation><t:p>Why?</t:p></o:annotation></t:p></o:text></o:body></o:d>"#,
            ),
            (
                "styles.xml",
                r#"<o:s xmlns:o="o" xmlns:s="s" xmlns:t="t"><s:master-page><s:header><t:p>Company</t:p></s:header></s:master-page></o:s>"#,
            ),
        ]);
        assert_eq!(left(read_odt(odt).unwrap()), [Headers, Comments]);
        let names = [
            "ppt/charts/chart1.xml",
            "ppt/charts/_rels/chart1.xml.rels",
            "ppt/comments/comment1.xml",
            "ppt/diagrams/data1.xml",
            "ppt/media/image1.png",
            "xl/media/image1.png",
            "Object 1/content.xml",
        ];
        let parts = crate::files::doc::left_out_of(&names.map(String::from));
        assert_eq!(
            crate::files::doc::left_out_notice(&parts).unwrap(),
            "Not carried over, only in the original: comments, charts, SmartArt, embedded objects, pictures."
        );
    }

    #[test]
    fn footnotes_equations_and_wrapped_rows_are_read() {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, xml) in [
            (
                "word/document.xml",
                "<document xmlns=\"urn:w\"><body><p><r><t>Claim</t><footnoteReference id=\"1\"/></r><oMath><r><t>x=1</t></r></oMath></p><tbl><sdt><sdtContent><tr><tc><p><r><t>a</t><br/><t>b</t></r></p></tc></tr></sdtContent></sdt></tbl></body></document>",
            ),
            (
                "word/footnotes.xml",
                "<footnotes xmlns=\"urn:w\"><footnote type=\"separator\" id=\"-1\"><p><r><t>-</t></r></p></footnote><footnote id=\"1\"><p><r><t>Source.</t></r></p></footnote></footnotes>",
            ),
        ] {
            zip.start_file(name, zip_options(6)).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        let doc = read_docx(zip.finish().unwrap().into_inner()).unwrap();
        let text = super::super::doc::to_text(&doc);
        for kept in ["Claim[1]x=1", "[1] Source."] {
            assert!(text.contains(kept), "{kept} in {text}");
        }
        assert!(
            doc.blocks
                .contains(&Block::Table(vec![vec!["a\nb".into()]])),
            "{doc:?}"
        );
    }
}
