//! Fonts for text the standard PDF fonts can't draw.
//!
//! The PDF writer prefers Helvetica and Courier, which every viewer already
//! has. Any other character (Greek, Cyrillic, Chinese, Arabic, Devanagari,
//! symbols and so on) is drawn with a font installed on this computer. Only
//! the glyphs the document uses are embedded, with a ToUnicode map so the text
//! can still be searched and copied. Nothing is downloaded and no font ships
//! with Filewirl; a font whose licence forbids embedding or subsetting is never
//! used. Text is shaped with rustybuzz, so joining scripts and combining marks
//! are drawn correctly.
use lopdf::{Document, Object, ObjectId, Stream, dictionary};
use rustybuzz::ttf_parser;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use subsetter::GlyphRemapper;

/// Look for a font in these families first, in this order, before searching
/// every installed font. Covers the common fonts of macOS, Windows and Linux.
const SANS: &[&str] = &[
    "Helvetica",
    "Helvetica Neue",
    "Arial",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Segoe UI",
    "Arial Unicode MS",
    "Lucida Grande",
    "PingFang SC",
    "Hiragino Sans",
    "Hiragino Sans GB",
    "Apple SD Gothic Neo",
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Geeza Pro",
    "SF Arabic",
    "Noto Sans Arabic",
    "Arial Hebrew",
    "Noto Sans Hebrew",
    "Kohinoor Devanagari",
    "Devanagari Sangam MN",
    "Noto Sans Devanagari",
    "Nirmala UI",
    "Kohinoor Bangla",
    "Tamil Sangam MN",
    "Thonburi",
    "Noto Sans Thai",
    "Tahoma",
    "Apple Symbols",
    "Segoe UI Symbol",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "STIX Two Text",
    "STIX Two Math",
    "Cambria Math",
    "Times New Roman",
];
const MONO: &[&str] = &[
    "Menlo",
    "SF Mono",
    "Monaco",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Consolas",
    "Noto Sans Mono",
];

/// The style a fallback font should match.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

/// A shaped glyph in an embedded font.
pub(crate) struct Shaped {
    pub gid: u16,
    /// The advance after shaping, in 1/1000 em.
    pub advance: f32,
    /// The advance the PDF's width table gives this glyph, in 1/1000 em.
    pub nominal: f32,
}

struct Embedded {
    data: Vec<u8>,
    index: u32,
    postscript: String,
    remapper: GlyphRemapper,
    widths: BTreeMap<u16, f32>,
    unicode: BTreeMap<u16, String>,
}

/// Filewirl's own font, always available so Latin text can be stamped and
/// written on a computer with no fonts installed. Installed fonts are tried
/// first for any family a caller names; this one covers what they don't.
const BUNDLED: &[u8] = include_bytes!("../../../../assets/fonts/filewirl-sans.ttf");

pub(crate) fn system() -> &'static std::sync::Arc<fontdb::Database> {
    static DB: OnceLock<std::sync::Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        INSTALLED.set(db.len()).ok();
        db.load_font_data(BUNDLED.to_vec());
        std::sync::Arc::new(db)
    })
}

/// How many faces the computer itself provided, before the bundled font.
static INSTALLED: OnceLock<usize> = OnceLock::new();

/// Whether a face may be embedded and has outlines a PDF can carry.
fn usable(face: &ttf_parser::Face) -> bool {
    let tables = face.tables();
    !matches!(
        face.permissions(),
        Some(ttf_parser::Permissions::Restricted)
    ) && face.is_subsetting_allowed()
        // Colour emoji keep their pictures in tables a PDF can't carry, so
        // their glyphs would print as nothing.
        && [b"sbix", b"CBDT"]
            .iter()
            .all(|t| face.raw_face().table(ttf_parser::Tag::from_bytes(t)).is_none())
        && (tables.glyf.is_some() || tables.cff.is_some())
}

fn hidden(info: &fontdb::FaceInfo) -> bool {
    // Last Resort draws a placeholder box for every character; using it would
    // hide that the text could not be drawn.
    info.families
        .iter()
        .any(|(name, _)| name.trim_start_matches('.').replace(' ', "") == "LastResort")
}

#[derive(Default)]
pub(crate) struct Fonts {
    embedded: Vec<Embedded>,
    by_face: HashMap<fontdb::ID, usize>,
    /// Which installed face draws a character in a style.
    covering: HashMap<(String, Style), Option<fontdb::ID>>,
    /// Faces the subsetter can't read.
    broken: std::collections::HashSet<fontdb::ID>,
    family: HashMap<(&'static str, Style), Option<fontdb::ID>>,
}

impl Fonts {
    fn family(&mut self, name: &'static str, style: Style) -> Option<fontdb::ID> {
        *self.family.entry((name, style)).or_insert_with(|| {
            system().query(&fontdb::Query {
                families: &[fontdb::Family::Name(name)],
                weight: if style.bold {
                    fontdb::Weight::BOLD
                } else {
                    fontdb::Weight::NORMAL
                },
                stretch: fontdb::Stretch::Normal,
                style: if style.italic {
                    fontdb::Style::Italic
                } else {
                    fontdb::Style::Normal
                },
            })
        })
    }

    fn covers(id: fontdb::ID, text: &str) -> bool {
        let db = system();
        if db.face(id).is_none_or(hidden) {
            return false;
        }
        db.with_face_data(id, |data, index| {
            ttf_parser::Face::parse(data, index).is_ok_and(|face| {
                usable(&face)
                    && text.chars().filter(|c| !ignorable(*c)).all(|c| {
                        // Colour emoji fonts list a glyph with no outline,
                        // which would print as nothing.
                        face.glyph_index(c).is_some_and(|glyph| {
                            c.is_whitespace() || face.glyph_bounding_box(glyph).is_some()
                        })
                    })
            })
        })
        .unwrap_or(false)
    }

    /// The installed face that draws all of `text` in `style`, preferring
    /// `current`, then fonts already embedded, then the usual fonts for each
    /// platform, then any installed font.
    pub fn find(&mut self, text: &str, style: Style, current: Option<usize>) -> Option<usize> {
        if let Some(i) = current
            && let Some((&id, _)) = self.by_face.iter().find(|(_, v)| **v == i)
            && Self::covers(id, text)
        {
            return Some(i);
        }
        let key = (text.to_owned(), style);
        if let Some(found) = self.covering.get(&key) {
            return found.and_then(|id| self.by_face.get(&id).copied());
        }
        let mut candidates: Vec<fontdb::ID> = Vec::new();
        // Faces already embedded keep the document consistent.
        let mut embedded: Vec<(fontdb::ID, usize)> =
            self.by_face.iter().map(|(k, v)| (*k, *v)).collect();
        embedded.sort_by_key(|(_, v)| *v);
        let first: &[&'static str] = if style.mono { MONO } else { &[] };
        for name in first.iter().chain(SANS) {
            if let Some(id) = self.family(name, style) {
                candidates.push(id);
            }
        }
        candidates.extend(embedded.iter().map(|(id, _)| *id));
        let mut found = None;
        for id in candidates {
            if Self::covers(id, text)
                && let Some(i) = self.load(id)
            {
                found = Some((id, i));
                break;
            }
        }
        if found.is_none() {
            let mut faces: Vec<&fontdb::FaceInfo> = system().faces().collect();
            // Upright faces of the right weight first, so a stray italic isn't picked.
            faces.sort_by_key(|f| {
                (
                    f.style != fontdb::Style::Normal,
                    f.weight.0.abs_diff(if style.bold { 700 } else { 400 }),
                )
            });
            for id in faces.into_iter().map(|f| f.id) {
                if Self::covers(id, text)
                    && let Some(i) = self.load(id)
                {
                    found = Some((id, i));
                    break;
                }
            }
        }
        self.covering.insert(key, found.map(|(id, _)| id));
        found.map(|(_, i)| i)
    }

    fn load(&mut self, id: fontdb::ID) -> Option<usize> {
        if let Some(i) = self.by_face.get(&id) {
            return Some(*i);
        }
        if self.broken.contains(&id) {
            return None;
        }
        let (data, index) = system().with_face_data(id, |data, index| (data.to_vec(), index))?;
        // Text drawn with a font that then fails to embed would vanish.
        if subsetter::subset(&data, index, &GlyphRemapper::new()).is_err() {
            self.broken.insert(id);
            return None;
        }
        let postscript = {
            let face = ttf_parser::Face::parse(&data, index).ok()?;
            face.names()
                .into_iter()
                .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .and_then(|n| n.to_string())
                .unwrap_or_else(|| "Font".into())
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect::<String>()
        };
        self.embedded.push(Embedded {
            data,
            index,
            postscript,
            remapper: GlyphRemapper::new(),
            widths: BTreeMap::new(),
            unicode: BTreeMap::new(),
        });
        let i = self.embedded.len() - 1;
        self.by_face.insert(id, i);
        Some(i)
    }

    /// Shape `text` with embedded font `font`, recording the glyphs it uses.
    /// Glyphs come back in visual order (right to left scripts reversed).
    pub fn shape(&mut self, font: usize, text: &str) -> Vec<Shaped> {
        let e = &mut self.embedded[font];
        let Some(face) = rustybuzz::Face::from_slice(&e.data, e.index) else {
            return Vec::new();
        };
        let upem = face.units_per_em().max(1) as f32;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let output = rustybuzz::shape(&face, &[], buffer);
        let infos = output.glyph_infos();
        // Each cluster's text runs to the next larger cluster start.
        let mut starts: Vec<usize> = infos.iter().map(|g| g.cluster as usize).collect();
        starts.sort_unstable();
        starts.dedup();
        let cluster_text = |start: usize| {
            let end = starts
                .iter()
                .find(|s| **s > start)
                .copied()
                .unwrap_or(text.len());
            text.get(start..end).unwrap_or_default().to_owned()
        };
        let mut seen_cluster = std::collections::HashSet::new();
        let mut glyphs = Vec::with_capacity(infos.len());
        for (info, pos) in infos.iter().zip(output.glyph_positions()) {
            let old = info.glyph_id as u16;
            let gid = e.remapper.remap(old);
            let nominal = f32::from(
                face.glyph_hor_advance(ttf_parser::GlyphId(old))
                    .unwrap_or(0),
            ) * 1000.0
                / upem;
            e.widths.insert(gid, nominal);
            if seen_cluster.insert(info.cluster) {
                let text = cluster_text(info.cluster as usize);
                if !text.is_empty() {
                    e.unicode.entry(gid).or_insert(text);
                }
            }
            glyphs.push(Shaped {
                gid,
                advance: pos.x_advance as f32 * 1000.0 / upem,
                nominal,
            });
        }
        glyphs
    }

    /// The resource name of embedded font `i`.
    pub fn name(i: usize) -> Vec<u8> {
        format!("E{i}").into_bytes()
    }

    /// Embed every font used, returning resource names and objects.
    pub fn write(self, pdf: &mut Document) -> Vec<(Vec<u8>, ObjectId)> {
        let mut out = Vec::new();
        for (i, e) in self.embedded.into_iter().enumerate() {
            if let Some(id) = embed(pdf, &e) {
                out.push((Self::name(i), id));
            }
        }
        out
    }
}

/// Zero-width characters that shape with their neighbours but need no glyph
/// of their own for coverage.
pub(crate) fn ignorable(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

fn tag(e: &Embedded) -> String {
    // A subset name is six capitals plus "+"; derive it from the glyphs used.
    let mut hash: u32 = 2_166_136_261;
    for gid in e.remapper.remapped_gids() {
        for b in gid.to_be_bytes() {
            hash = (hash ^ u32::from(b)).wrapping_mul(16_777_619);
        }
    }
    (0..6)
        .map(|k| (b'A' + ((hash >> (k * 5)) % 26) as u8) as char)
        .collect()
}

fn to_unicode(e: &Embedded) -> Vec<u8> {
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<_> = e.unicode.iter().collect();
    for chunk in entries.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, text) in chunk {
            let hex: String = text.encode_utf16().map(|u| format!("{u:04X}")).collect();
            cmap.push_str(&format!("<{gid:04X}> <{hex}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    cmap.into_bytes()
}

fn embed(pdf: &mut Document, e: &Embedded) -> Option<ObjectId> {
    let face = ttf_parser::Face::parse(&e.data, e.index).ok()?;
    let cff = face.tables().glyf.is_none();
    let subset = subsetter::subset(&e.data, e.index, &e.remapper).ok()?;
    let upem = face.units_per_em().max(1) as f32;
    let scale = |v: i16| Object::Real(f64::from(f32::from(v) * 1000.0 / upem));
    let bbox = face.global_bounding_box();
    let base = format!("{}+{}", tag(e), e.postscript);
    let mut file = Stream::new(dictionary! {}, subset);
    if cff {
        file.dict.set("Subtype", "OpenType");
    } else {
        file.dict.set("Length1", file.content.len() as i64);
    }
    let _ = file.compress();
    let file = pdf.add_object(file);
    let mut flags = 4;
    if face.is_monospaced() {
        flags |= 1;
    }
    if face.is_italic() {
        flags |= 64;
    }
    let descriptor = pdf.add_object(dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => Object::Name(base.clone().into_bytes()),
        "Flags" => flags,
        "FontBBox" => vec![scale(bbox.x_min), scale(bbox.y_min), scale(bbox.x_max), scale(bbox.y_max)],
        "ItalicAngle" => Object::Real(f64::from(face.italic_angle())),
        "Ascent" => scale(face.ascender()),
        "Descent" => scale(face.descender()),
        "CapHeight" => scale(face.capital_height().unwrap_or(face.ascender())),
        "StemV" => 80,
        if cff { "FontFile3" } else { "FontFile2" } => file,
    });
    let mut widths = Vec::new();
    for (gid, w) in &e.widths {
        widths.push(Object::Integer(i64::from(*gid)));
        widths.push(Object::Array(vec![Object::Real(f64::from(w.round()))]));
    }
    let mut cid = dictionary! {
        "Type" => "Font",
        "Subtype" => if cff { "CIDFontType0" } else { "CIDFontType2" },
        "BaseFont" => Object::Name(base.clone().into_bytes()),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => descriptor,
        "DW" => 0,
        "W" => widths,
    };
    if !cff {
        cid.set("CIDToGIDMap", "Identity");
    }
    let cid = pdf.add_object(cid);
    let mut cmap = Stream::new(dictionary! {}, to_unicode(e));
    let _ = cmap.compress();
    let cmap = pdf.add_object(cmap);
    Some(pdf.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => Object::Name(base.into_bytes()),
        "Encoding" => "Identity-H",
        "DescendantFonts" => vec![cid.into()],
        "ToUnicode" => cmap,
    }))
}

/// Whether this computer has any font Filewirl could embed. Tests use it to
/// skip checks on machines without fonts.
#[cfg(test)]
pub(crate) fn any_installed() -> bool {
    system();
    INSTALLED.get().is_some_and(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A computer with no fonts at all must still be able to stamp and write
    /// plain Latin text, because Filewirl carries a font of its own.
    #[test]
    fn the_bundled_font_draws_latin_text() {
        let mut fonts = Fonts::default();
        assert!(
            fonts
                .find(
                    "DRAFT 1 of 10",
                    Style {
                        bold: false,
                        italic: false,
                        mono: false
                    },
                    None
                )
                .is_some()
        );
        assert!(
            system()
                .faces()
                .any(|f| { f.families.iter().any(|(n, _)| n.contains("Filewirl")) })
        );
    }
}
