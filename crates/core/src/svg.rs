//! Static, self-contained SVG input. No filesystem/font/network resource loading.
use crate::files::pdf_fonts;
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
/// Checks that a style or attribute asks for nothing outside the file, and says
/// whether it describes movement.
fn references(value: &str) -> Result<bool, Error> {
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
    let moves = lower.contains("@keyframes")
        || lower.contains("animation:")
        || lower.contains("animation-");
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
    Ok(moves)
}
fn too_complex(what: &str) -> Error {
    Error::OverLimit(format!(
        "This SVG has {what} than Filewirl can draw safely. Simplify it, or export it as PNG from the program that made it."
    ))
}
/// A checked SVG, whether it moves, and whether it has characters the bundled
/// font lacks.
struct Checked<'a> {
    doc: roxmltree::Document<'a>,
    animated: bool,
    other_script: bool,
}
fn document(bytes: &[u8]) -> Result<Checked<'_>, Error> {
    if bytes.len() as u64 > MAX_SVG_INPUT_BYTES {
        return Err(Error::OverLimit(format!(
            "This SVG is {} MB. Filewirl reads SVGs of up to {} MB.",
            bytes.len() / 1_000_000,
            MAX_SVG_INPUT_BYTES / 1_000_000
        )));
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
                    return Err(too_complex("more nested groups"));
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
            _ => {}
        }
    }
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            // Illustrator and Inkscape write a document type, often with a few
            // short names in it. The parser never opens another file and
            // bounds how far such names may expand.
            allow_dtd: true,
            nodes_limit: MAX_SVG_NODES,
            ..Default::default()
        },
    )
    .map_err(|error| match error {
        roxmltree::Error::NodesLimitReached => too_complex("more shapes"),
        _ => invalid("The SVG XML is malformed."),
    })?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg"
        || root.tag_name().namespace() != Some("http://www.w3.org/2000/svg")
    {
        return Err(invalid("Choose an SVG with the standard SVG namespace."));
    }
    let face = rustybuzz::Face::from_slice(FONT, 0)
        .ok_or_else(|| invalid("The bundled SVG font is unavailable."))?;
    let (mut animated, mut other_script) = (false, false);
    for node in doc.descendants() {
        // Names in the document type can hold elements of their own.
        if node.ancestors().take(MAX_SVG_DEPTH as usize + 2).count() > MAX_SVG_DEPTH as usize + 1 {
            return Err(too_complex("more nested groups"));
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
            animated = true;
            continue;
        }
        // Scripts are never run. HTML inside an SVG can't be drawn, except where
        // it is private data for one program with an ordinary drawing beside it.
        if name == "foreignObject" && node.attribute("requiredExtensions").is_none() {
            return Err(invalid(
                "This SVG contains HTML, which only a browser can draw. Export it as PNG from the program that made it.",
            ));
        }
        for attribute in node.attributes() {
            let value = attribute.value();
            // A clickable link loads nothing, and a picture may be stored in the
            // file itself. Anything else must stay inside the file.
            let inside = value.starts_with('#')
                || name == "a"
                || name == "script"
                || (matches!(name, "image" | "feImage") && value.trim_start().starts_with("data:"));
            if (attribute.name() == "base"
                && attribute.namespace() == Some("http://www.w3.org/XML/1998/namespace"))
                || (attribute.name() == "href" && !inside)
            {
                return Err(invalid(
                    "This SVG links to other files, which Filewirl doesn't load. Embed the pictures in the program that made it.",
                ));
            }
            // Long picture data is not a style, and is checked when it is drawn.
            if attribute.name() != "href" && !attribute.name().starts_with("on") {
                animated |= references(value)?;
            }
        }
        if name == "style" {
            for child in node.children().filter(|n| n.is_text()) {
                animated |= references(child.text().unwrap_or_default())?;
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
                    other_script = true;
                }
            }
        }
    }
    // Bound repeated <use> expansion before handing the tree to usvg.
    let mut ids: Ids = HashMap::new();
    for node in doc.descendants().filter(|n| n.is_element()) {
        if let Some(id) = node.attribute("id") {
            ids.entry(id).or_default().push(node);
        }
    }
    projected_cost(root, &ids, &mut HashMap::new(), &mut HashSet::new(), 0)?;
    Ok(Checked {
        doc,
        animated,
        other_script,
    })
}
/// Elements by name. Programs do repeat names, so all of them are counted.
type Ids<'a> = HashMap<&'a str, Vec<roxmltree::Node<'a, 'a>>>;
fn projected_cost<'a>(
    node: roxmltree::Node<'a, 'a>,
    ids: &Ids<'a>,
    memo: &mut HashMap<roxmltree::NodeId, u64>,
    active: &mut HashSet<roxmltree::NodeId>,
    depth: u32,
) -> Result<u64, Error> {
    if depth > MAX_SVG_DEPTH * 2 {
        return Err(too_complex("more nested groups"));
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
            return Err(too_complex("more repeated shapes"));
        }
    }
    if node.tag_name().name() == "use" {
        // A name that leads nowhere draws nothing.
        let targets = node
            .attributes()
            .find(|a| a.name() == "href")
            .and_then(|a| a.value().strip_prefix('#'))
            .and_then(|id| ids.get(id));
        for target in targets.into_iter().flatten() {
            cost = cost.saturating_add(projected_cost(*target, ids, memo, active, depth + 1)?);
        }
    }
    if cost > MAX_SVG_EXPANDED_NODES {
        return Err(too_complex("more repeated shapes"));
    }
    active.remove(&node.id());
    memo.insert(node.id(), cost);
    Ok(cost)
}
/// Whether the SVG moves; an error when it can't be drawn.
pub(crate) fn check(bytes: &[u8]) -> Result<bool, Error> {
    deep(|| document(bytes).map(|checked| checked.animated))
}
/// Runs work that calls itself once for every nested group with room for the
/// deepest drawing accepted, whichever thread asked for it.
fn deep<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn_scoped(scope, work)
            .expect("a thread can be started")
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

/// A picture stored inside the SVG, once its size is known to be reasonable.
/// Another SVG inside is not opened.
fn stored_picture(data: &[u8], budget: &std::sync::Mutex<u64>) -> Option<image::ImageFormat> {
    let format = image::guess_format(data).ok()?;
    let (width, height) = image::ImageReader::with_format(std::io::Cursor::new(data), format)
        .into_dimensions()
        .ok()?;
    let cost = u64::from(width) * u64::from(height) * 4;
    let mut left = budget.lock().ok()?;
    *left = left.checked_sub(cost)?;
    Some(format)
}

/// The SVG with the joining scripts in its text set apart, if it mixes them
/// with others. Text that places its letters one by one is left alone.
fn scripts_apart(bytes: &[u8]) -> Option<Vec<u8>> {
    let doc = document(bytes).ok().filter(|d| d.other_script)?.doc;
    let source = doc.input_text();
    let placed = |n: roxmltree::Node| {
        ["x", "y", "dx", "dy", "rotate"].iter().any(|name| {
            n.attribute(*name)
                .is_some_and(|v| v.trim().contains([' ', ',', '\n', '\t']))
        })
    };
    let mut out = String::with_capacity(source.len() + 64);
    let mut done = 0;
    for node in doc.descendants().filter(|n| n.is_text()) {
        let range = node.range();
        let drawn = node
            .ancestors()
            .any(|n| n.tag_name().name() == "text" && n.is_element());
        // Names in the document type put text where the name is.
        if !drawn || range.start < done || node.ancestors().any(placed) {
            continue;
        }
        if let Some(text) = pdf_fonts::set_apart(&source[range.clone()]) {
            out.push_str(&source[done..range.start]);
            out.push_str(&text);
            done = range.end;
        }
    }
    if done == 0 {
        return None;
    }
    out.push_str(&source[done..]);
    Some(out.into_bytes())
}

pub(crate) struct SvgDecoder {
    tree: usvg::Tree,
    width: u32,
    height: u32,
}
impl SvgDecoder {
    pub(crate) fn new(bytes: &[u8]) -> Result<Self, Error> {
        deep(|| Self::read(bytes))
    }
    fn read(bytes: &[u8]) -> Result<Self, Error> {
        let apart = scripts_apart(bytes);
        let bytes = apart.as_deref().unwrap_or(bytes);
        let Checked {
            doc, other_script, ..
        } = document(bytes)?;
        static BUNDLED: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
        static WITH_SYSTEM: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
        // The bundled font draws the same everywhere. Only scripts it lacks are
        // drawn with the computer's own fonts.
        let fonts = if other_script { &WITH_SYSTEM } else { &BUNDLED };
        let fonts = fonts.get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(FONT.to_vec());
            db.set_sans_serif_family("Filewirl Sans");
            db.set_serif_family("Filewirl Sans");
            db.set_monospace_family("Filewirl Sans");
            if other_script {
                db.load_system_fonts();
            }
            Arc::new(db)
        });
        let denied = Arc::new(AtomicBool::new(false));
        let string_denied = denied.clone();
        let data_denied = denied.clone();
        let budget = std::sync::Mutex::new(crate::decode_bytes() / 2);
        let usual = usvg::FontResolver::default_fallback_selector();
        let options = usvg::Options {
            resources_dir: None,
            font_family: "Filewirl Sans".into(),
            fontdb: fonts.clone(),
            font_resolver: usvg::FontResolver {
                select_font: usvg::FontResolver::default_font_selector(),
                // The usual choice may have the letters without the rules
                // that join them.
                select_fallback: Box::new(move |c, tried, db| {
                    usual(c, tried, db)
                        .filter(|id| pdf_fonts::joins(db, *id, c.encode_utf8(&mut [0; 4])))
                        .or_else(|| pdf_fonts::fallback(c, tried, db))
                }),
            },
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(move |_, data, _| {
                    let kind = match stored_picture(&data, &budget) {
                        Some(image::ImageFormat::Png) => Some(usvg::ImageKind::PNG(data)),
                        Some(image::ImageFormat::Jpeg) => Some(usvg::ImageKind::JPEG(data)),
                        Some(image::ImageFormat::Gif) => Some(usvg::ImageKind::GIF(data)),
                        Some(image::ImageFormat::WebP) => Some(usvg::ImageKind::WEBP(data)),
                        _ => None,
                    };
                    if kind.is_none() {
                        data_denied.store(true, Ordering::Relaxed);
                    }
                    kind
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
            return Err(invalid(
                "This SVG holds a picture that Filewirl can't read or that is too large to draw.",
            ));
        }
        let size = tree.size().to_int_size();
        let (width, height) = (size.width(), size.height());
        if width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || u64::from(width) * u64::from(height) > MAX_SVG_PIXELS
        {
            return Err(Error::OverLimit(format!(
                "This SVG asks to be drawn at {width} × {height} pixels. Filewirl draws SVGs of up to {} million pixels. Give it a smaller width and height.",
                MAX_SVG_PIXELS / 1_000_000
            )));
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
        if *budget > crate::decode_bytes() {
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
        deep(move || self.draw(buf))
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> ImageResult<()> {
        (*self).read_image(buf)
    }
}
impl SvgDecoder {
    fn draw(self, buf: &mut [u8]) -> ImageResult<()> {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_scripts_are_set_apart_unless_letters_are_placed() {
        let svg = |attributes: &str, text: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><title>A తె</title><text {attributes}>{text}</text></svg>"#
            )
            .into_bytes()
        };
        let apart = scripts_apart(&svg(r#"x="1""#, "Draft తెలుగు &amp; ok")).unwrap();
        assert_eq!(
            String::from_utf8(apart).unwrap(),
            String::from_utf8(svg(r#"x="1""#, "Draft \u{2066}తెలుగు\u{2069} &amp; ok")).unwrap()
        );
        assert!(scripts_apart(&svg(r#"x="1 2 3""#, "Draft తెలుగు")).is_none());
        assert!(scripts_apart(&svg(r#"x="1""#, "Draft")).is_none());
        assert!(scripts_apart(&svg(r#"x="1""#, "తెలుగు")).is_none());
    }
}
