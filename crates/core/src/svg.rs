//! Static, self-contained SVG input. No filesystem/font/network resource loading.
use crate::{
    Error, MAX_DIMENSION, MAX_SVG_DEPTH, MAX_SVG_EXPANDED_NODES, MAX_SVG_INPUT_BYTES,
    MAX_SVG_NODES, MAX_SVG_PIXELS,
};
use image::{ColorType, ImageDecoder, ImageResult};
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/filewirl-sans.ttf");

fn invalid(message: &str) -> Error {
    Error::InvalidInput(message.into())
}
pub(crate) fn looks_like_xml(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|s| {
        s.trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
    })
}
fn references(value: &str) -> Result<(), Error> {
    // CSS escapes could obscure a URL or import from this admission check.
    // Resource resolvers are disabled independently below.
    let mut plain = String::with_capacity(value.len());
    let mut remaining = value;
    while let Some(start) = remaining.find("/*") {
        plain.push_str(&remaining[..start]);
        let after = &remaining[start + 2..];
        let end = after
            .find("*/")
            .ok_or_else(|| invalid("The SVG contains an unclosed CSS comment."))?;
        remaining = &after[end + 2..];
    }
    plain.push_str(remaining);
    let lower: String = plain
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if lower.contains('\\') || lower.contains("@import") || lower.contains("@font-face") {
        return Err(invalid(
            "SVG stylesheet imports, embedded fonts and CSS escapes are unsupported. Use inline styles and outlined text.",
        ));
    }
    if lower.contains("@keyframes") || lower.contains("animation:") || lower.contains("animation-")
    {
        return Err(Error::Animation);
    }
    let mut tail = lower.as_str();
    while let Some(start) = tail.find("url(") {
        tail = &tail[start + 4..];
        let end = tail
            .find(')')
            .ok_or_else(|| invalid("The SVG contains an invalid resource reference."))?;
        let target = tail[..end].trim().trim_matches(['\'', '"']);
        if !target.starts_with('#') || target.len() < 2 {
            return Err(invalid(
                "SVG resources must be inside the same document. Linked files, fonts and images are not loaded.",
            ));
        }
        tail = &tail[end + 1..];
    }
    Ok(())
}
fn document(bytes: &[u8]) -> Result<roxmltree::Document<'_>, Error> {
    if bytes.len() as u64 > MAX_SVG_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("Choose a UTF-8 SVG file."))?;
    // Tokenize before recursive DOM construction. Reject deep inputs without
    // depending on the worker or test thread's available stack.
    let mut depth = 0u32;
    for token in xmlparser::Tokenizer::from(text) {
        match token.map_err(|_| invalid("The SVG XML is malformed."))? {
            xmlparser::Token::ElementStart { .. } => {
                depth += 1;
                if depth > MAX_SVG_DEPTH {
                    return Err(Error::TooLarge);
                }
            }
            xmlparser::Token::ElementEnd {
                end: xmlparser::ElementEnd::Empty | xmlparser::ElementEnd::Close(..),
                ..
            } => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid("The SVG XML is malformed."))?;
            }
            xmlparser::Token::DtdStart { .. }
            | xmlparser::Token::EmptyDtd { .. }
            | xmlparser::Token::EntityDeclaration { .. } => {
                return Err(invalid("SVG document types and entities are unsupported."));
            }
            _ => {}
        }
    }
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: MAX_SVG_NODES,
            ..Default::default()
        },
    )
    .map_err(|_| {
        invalid("The SVG is malformed, contains a document type, or exceeds the XML node limit.")
    })?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg"
        || root.tag_name().namespace() != Some("http://www.w3.org/2000/svg")
    {
        return Err(invalid("Choose an SVG with the standard SVG namespace."));
    }
    let face = rustybuzz::Face::from_slice(FONT, 0)
        .ok_or_else(|| invalid("The bundled SVG font is unavailable."))?;
    for node in doc.descendants() {
        if node.ancestors().take(34).count() > (MAX_SVG_DEPTH + 1) as usize {
            return Err(Error::TooLarge);
        }
        if node.pi().is_some_and(|pi| pi.target == "xml-stylesheet") {
            return Err(invalid(
                "Linked SVG stylesheets are unsupported. Include the styles in the SVG.",
            ));
        }
        if !node.is_element() {
            continue;
        }
        let name = node.tag_name().name();
        if matches!(
            name,
            "animate" | "animateMotion" | "animateTransform" | "set" | "discard"
        ) {
            return Err(Error::Animation);
        }
        if matches!(name, "script" | "foreignObject" | "image" | "feImage") {
            return Err(invalid(
                "This SVG contains scripts, embedded/linked images or HTML. Use a self-contained static vector SVG.",
            ));
        }
        for attribute in node.attributes() {
            let value = attribute.value();
            if (attribute.name() == "base"
                && attribute.namespace() == Some("http://www.w3.org/XML/1998/namespace"))
                || attribute.name().starts_with("on")
                // A clickable link loads nothing; other references must stay
                // inside the file.
                || (attribute.name() == "href" && name != "a" && !value.starts_with('#'))
            {
                return Err(invalid(
                    "SVG events and external links are unsupported. Use a self-contained static vector SVG.",
                ));
            }
            references(value)?;
        }
        if name == "style" {
            for child in node.children().filter(|n| n.is_text()) {
                references(child.text().unwrap_or_default())?;
            }
        }
        if name == "text" || name == "tspan" || name == "textPath" {
            for child in node.children().filter(|n| n.is_text()) {
                if child
                    .text()
                    .unwrap_or_default()
                    .chars()
                    .any(|c| !c.is_whitespace() && face.glyph_index(c).is_none())
                {
                    return Err(invalid(
                        "The bundled SVG font does not contain some characters. Convert text to outlines before importing.",
                    ));
                }
            }
        }
    }
    // Bound repeated <use> expansion before handing the tree to usvg.
    let mut ids = HashMap::new();
    for node in doc.descendants().filter(|n| n.is_element()) {
        if let Some(id) = node.attribute("id")
            && ids.insert(id, node).is_some()
        {
            return Err(invalid("The SVG contains duplicate element IDs."));
        }
    }
    projected_cost(root, &ids, &mut HashMap::new(), &mut HashSet::new(), 0)?;
    Ok(doc)
}
fn projected_cost<'a>(
    node: roxmltree::Node<'a, 'a>,
    ids: &HashMap<&'a str, roxmltree::Node<'a, 'a>>,
    memo: &mut HashMap<roxmltree::NodeId, u64>,
    active: &mut HashSet<roxmltree::NodeId>,
    depth: u32,
) -> Result<u64, Error> {
    if depth > MAX_SVG_DEPTH {
        return Err(Error::TooLarge);
    }
    if let Some(cost) = memo.get(&node.id()) {
        return Ok(*cost);
    }
    if !active.insert(node.id()) {
        return Err(invalid("The SVG contains a recursive element reference."));
    }
    let mut cost = 1u64;
    for child in node.children().filter(|n| n.is_element()) {
        cost = cost.saturating_add(projected_cost(child, ids, memo, active, depth + 1)?);
        if cost > MAX_SVG_EXPANDED_NODES {
            return Err(Error::TooLarge);
        }
    }
    if node.tag_name().name() == "use" {
        let reference = node
            .attributes()
            .find(|a| a.name() == "href")
            .map(|a| a.value())
            .ok_or_else(|| invalid("An SVG use element has no local reference."))?;
        let target = reference
            .strip_prefix('#')
            .and_then(|id| ids.get(id))
            .ok_or_else(|| invalid("The SVG references a missing element."))?;
        cost = cost.saturating_add(projected_cost(*target, ids, memo, active, depth + 1)?);
    }
    if cost > MAX_SVG_EXPANDED_NODES {
        return Err(Error::TooLarge);
    }
    active.remove(&node.id());
    memo.insert(node.id(), cost);
    Ok(cost)
}
pub(crate) fn check(bytes: &[u8]) -> Result<(), Error> {
    document(bytes).map(|_| ())
}

pub(crate) struct SvgDecoder {
    tree: usvg::Tree,
    width: u32,
    height: u32,
}
impl SvgDecoder {
    pub(crate) fn new(bytes: &[u8]) -> Result<Self, Error> {
        let doc = document(bytes)?;
        static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(FONT.to_vec());
            db.set_sans_serif_family("Filewirl Sans");
            db.set_serif_family("Filewirl Sans");
            db.set_monospace_family("Filewirl Sans");
            Arc::new(db)
        });
        let denied = Arc::new(AtomicBool::new(false));
        let string_denied = denied.clone();
        let data_denied = denied.clone();
        let options = usvg::Options {
            resources_dir: None,
            font_family: "Filewirl Sans".into(),
            fontdb: fonts.clone(),
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(move |_, _, _| {
                    data_denied.store(true, Ordering::Relaxed);
                    None
                }),
                resolve_string: Box::new(move |_, _| {
                    string_denied.store(true, Ordering::Relaxed);
                    None
                }),
            },
            ..Default::default()
        };
        let tree = usvg::Tree::from_xmltree(&doc, &options)
            .map_err(|_| invalid("This SVG could not be rendered."))?;
        if denied.load(Ordering::Relaxed) {
            return Err(invalid("The SVG references an unsupported image resource."));
        }
        let size = tree.size().to_int_size();
        let (width, height) = (size.width(), size.height());
        if width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || u64::from(width) * u64::from(height) > MAX_SVG_PIXELS
        {
            return Err(Error::TooLarge);
        }
        let mut budget = u64::from(width) * u64::from(height) * 8;
        render_budget(tree.root(), &mut budget, 0)?;
        Ok(Self {
            tree,
            width,
            height,
        })
    }
}
// Conservative layer/work admission, separate from an OS memory sandbox.
fn render_budget(group: &usvg::Group, budget: &mut u64, depth: u32) -> Result<(), Error> {
    if depth > MAX_SVG_DEPTH {
        return Err(Error::TooLarge);
    }
    if group.should_isolate() {
        let box_ = group.abs_layer_bounding_box();
        let width = box_.width().ceil();
        let height = box_.height().ceil();
        if !width.is_finite()
            || !height.is_finite()
            || width > (MAX_DIMENSION - 4) as f32
            || height > (MAX_DIMENSION - 4) as f32
        {
            return Err(Error::TooLarge);
        }
        let w = width as u64 + 4;
        let h = height as u64 + 4;
        if w > u64::from(MAX_DIMENSION) || h > u64::from(MAX_DIMENSION) {
            return Err(Error::TooLarge);
        }
        let filter_work: u64 = group
            .filters()
            .iter()
            .map(|f| f.primitives().len() as u64)
            .sum();
        if filter_work > 32 {
            return Err(Error::TooLarge);
        }
        *budget = budget.saturating_add(w.saturating_mul(h).saturating_mul(8 + 32 * filter_work));
        if *budget > crate::MAX_DECODE_BYTES {
            return Err(Error::TooLarge);
        }
    }
    for node in group.children() {
        if let usvg::Node::Group(child) = node {
            render_budget(child, budget, depth + 1)?;
        }
        let mut result = Ok(());
        node.subroots(|child| {
            if result.is_ok() {
                result = render_budget(child, budget, depth + 1);
            }
        });
        result?;
    }
    Ok(())
}
fn image_error(message: &str) -> image::ImageError {
    image::ImageError::Decoding(image::error::DecodingError::new(
        image::error::ImageFormatHint::Unknown,
        message,
    ))
}
impl ImageDecoder for SvgDecoder {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn color_type(&self) -> ColorType {
        ColorType::Rgba8
    }
    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        if buf.len() != self.width as usize * self.height as usize * 4 {
            return Err(image_error("Invalid SVG raster buffer."));
        }
        let mut pixmap = tiny_skia::Pixmap::new(self.width, self.height)
            .ok_or_else(|| image_error("The SVG raster could not be allocated."))?;
        resvg::render(
            &self.tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        for (source, target) in pixmap.pixels().iter().zip(buf.as_chunks_mut::<4>().0) {
            let p = source.demultiply();
            target.copy_from_slice(&[p.red(), p.green(), p.blue(), p.alpha()]);
        }
        Ok(())
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> ImageResult<()> {
        (*self).read_image(buf)
    }
}
