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
use lopdf::{Document, Object, ObjectId, Stream, StringFormat, content::Operation, dictionary};
use rustybuzz::ttf_parser;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use subsetter::GlyphRemapper;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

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
    "Noto Sans Bengali",
    "Tamil Sangam MN",
    "Noto Sans Tamil",
    "Kohinoor Telugu",
    "Noto Sans Telugu",
    "Kohinoor Gujarati",
    "Noto Sans Gujarati",
    "Kannada Sangam MN",
    "Noto Sans Kannada",
    "Malayalam Sangam MN",
    "Noto Sans Malayalam",
    "Gurmukhi Sangam MN",
    "Noto Sans Gurmukhi",
    "Oriya Sangam MN",
    "Noto Sans Oriya",
    "Sinhala Sangam MN",
    "Noto Sans Sinhala",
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

/// Scripts whose letters change shape or place beside each other, with the
/// names fonts give their rules. A font may list the letters without the
/// rules, as Arial Unicode does for Telugu; its text falls apart.
const JOINING: &[(std::ops::RangeInclusive<char>, &[&[u8; 4]])] = &[
    ('\u{0600}'..='\u{06FF}', &[b"arab"]),
    ('\u{0700}'..='\u{074F}', &[b"syrc"]),
    ('\u{0750}'..='\u{077F}', &[b"arab"]),
    ('\u{0900}'..='\u{097F}', &[b"deva", b"dev2"]),
    ('\u{0980}'..='\u{09FF}', &[b"beng", b"bng2"]),
    ('\u{0A00}'..='\u{0A7F}', &[b"guru", b"gur2"]),
    ('\u{0A80}'..='\u{0AFF}', &[b"gujr", b"gjr2"]),
    ('\u{0B00}'..='\u{0B7F}', &[b"orya", b"ory2"]),
    ('\u{0B80}'..='\u{0BFF}', &[b"taml", b"tml2"]),
    ('\u{0C00}'..='\u{0C7F}', &[b"telu", b"tel2"]),
    ('\u{0C80}'..='\u{0CFF}', &[b"knda", b"knd2"]),
    ('\u{0D00}'..='\u{0D7F}', &[b"mlym", b"mlm2"]),
    ('\u{0D80}'..='\u{0DFF}', &[b"sinh"]),
    ('\u{0F00}'..='\u{0FFF}', &[b"tibt"]),
    ('\u{1000}'..='\u{109F}', &[b"mymr", b"mym2"]),
    ('\u{1780}'..='\u{17FF}', &[b"khmr"]),
];

/// A shaped glyph in an embedded font.
#[derive(Clone, Copy)]
pub(crate) struct Shaped {
    /// What the page writes for it.
    pub code: u16,
    /// The advance after shaping, in 1/1000 em.
    pub advance: f32,
    /// The advance the PDF's width table gives this glyph, in 1/1000 em.
    pub nominal: f32,
    /// How far from its place on the line it is drawn, in 1/1000 em. Marks sit
    /// above, below or before their letter this way.
    pub shift: (f32, f32),
}

/// The operations that draw glyphs of the current font at `size`, each where
/// shaping put it.
pub(crate) fn show(glyphs: impl IntoIterator<Item = Shaped>, size: f32, ops: &mut Vec<Operation>) {
    let mut array = Vec::new();
    let mut bytes = Vec::new();
    let mut rise = 0.;
    let hex = |bytes: &mut Vec<u8>, array: &mut Vec<Object>| {
        if !bytes.is_empty() {
            array.push(Object::String(
                std::mem::take(bytes),
                StringFormat::Hexadecimal,
            ));
        }
    };
    let mut draw = |array: &mut Vec<Object>, rise: Option<f32>| {
        if !array.is_empty() {
            ops.push(Operation::new(
                "TJ",
                vec![Object::Array(std::mem::take(array))],
            ));
        }
        if let Some(rise) = rise {
            ops.push(Operation::new("Ts", vec![(rise * size / 1000.).into()]));
        }
    };
    for g in glyphs {
        let (dx, dy) = g.shift;
        if (dy - rise).abs() > 0.01 {
            hex(&mut bytes, &mut array);
            draw(&mut array, Some(dy));
            rise = dy;
        }
        if dx.abs() > 0.01 {
            hex(&mut bytes, &mut array);
            array.push(Object::Real(f64::from(-dx)));
        }
        bytes.extend(g.code.to_be_bytes());
        // Shaping can change an advance (kerning, joining forms); the number
        // moves the next glyph to where it belongs.
        let adjust = g.nominal - g.advance + dx;
        if adjust.abs() > 0.01 {
            hex(&mut bytes, &mut array);
            array.push(Object::Real(f64::from(adjust)));
        }
    }
    hex(&mut bytes, &mut array);
    draw(&mut array, (rise != 0.).then_some(0.));
}

struct Embedded {
    data: Vec<u8>,
    index: u32,
    postscript: String,
    remapper: GlyphRemapper,
    /// Whether one glyph may have several codes. Fonts with CFF outlines name
    /// their glyphs themselves, so there a code is the glyph.
    aliases: bool,
    /// The code for a glyph that stands for these letters. The same shape can
    /// stand for different letters, and a reader copies text by the code.
    codes: HashMap<(u16, String, u32), u16>,
    /// Glyph and width by code.
    used: Vec<(u16, f32)>,
    unicode: BTreeMap<u16, String>,
}

impl Embedded {
    /// The code for a glyph and the width the PDF gives it. `width` is the
    /// font's own and `advance` the room it takes here.
    fn code(&mut self, glyph: u16, text: String, width: f32, advance: f32) -> (u16, f32) {
        let gid = self.remapper.remap(glyph);
        if !self.aliases {
            if self.used.len() <= usize::from(gid) {
                self.used.resize(usize::from(gid) + 1, (0, 0.));
            }
            self.used[usize::from(gid)] = (gid, width);
            if !text.is_empty() {
                self.unicode.entry(gid).or_insert(text);
            }
            return (gid, width);
        }
        // Some fonts call a mark 0 wide and give it room when it is used. With
        // the font's width, readers take that room for a space.
        let width = if advance - width > 100. {
            advance
        } else {
            width
        };
        let key = (gid, text, width.to_bits());
        if let Some(code) = self.codes.get(&key) {
            return (*code, width);
        }
        let Ok(code) = u16::try_from(self.used.len()) else {
            // Every code is taken: draw it right, whatever a copy then says.
            let same = self.used.iter().position(|(g, _)| *g == gid).unwrap_or(0);
            return (same as u16, self.used[same].1);
        };
        self.used.push((gid, width));
        if !key.1.is_empty() {
            self.unicode.insert(code, key.1.clone());
        }
        self.codes.insert(key, code);
        (code, width)
    }
}

/// The letters each of `count` glyphs of one group stands for, so that reading
/// them in order gives the text back. A glyph left without letters looks like
/// a gap to a reader, so a vowel drawn in two parts is given as two.
fn share(text: &str, count: usize) -> Vec<String> {
    let mut letters: Vec<char> = text.chars().collect();
    if letters.len() < count {
        letters = text.nfd().collect();
    }
    // Joined letters are one shape, drawn before the marks that follow them.
    let first = (letters.len() + 1).saturating_sub(count).max(1);
    let first: String = letters.drain(..first.min(letters.len())).collect();
    let mut shares = vec![first];
    shares.extend(letters.into_iter().map(String::from));
    shares.resize(count, String::new());
    shares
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

/// Which of `JOINING` a letter belongs to; `None` for all other characters.
fn joining(c: char) -> Option<usize> {
    JOINING.iter().position(|(letters, _)| letters.contains(&c))
}

pub(crate) fn joins(db: &fontdb::Database, id: fontdb::ID, text: &str) -> bool {
    let mut needed: Vec<usize> = text.chars().filter_map(joining).collect();
    needed.sort_unstable();
    needed.dedup();
    needed.is_empty()
        || db
            .with_face_data(id, |data, index| {
                ttf_parser::Face::parse(data, index).is_ok_and(|face| {
                    let tables = face.tables();
                    let has = |name: &[u8; 4]| {
                        tables.gsub.is_some_and(|rules| {
                            let name = ttf_parser::Tag::from_bytes(name);
                            rules.scripts.index(name).is_some()
                        })
                    };
                    tables.morx.is_some()
                        || needed.iter().all(|n| JOINING[*n].1.iter().any(|t| has(t)))
                })
            })
            .unwrap_or(false)
}

/// The first other font with a letter for `c`, and with the rules for joining
/// it to its neighbours if there is one.
pub(crate) fn fallback(c: char, tried: &[fontdb::ID], db: &fontdb::Database) -> Option<fontdb::ID> {
    let has = |face: &&fontdb::FaceInfo| {
        !tried.contains(&face.id)
            && !hidden(face)
            && db.with_face_data(face.id, |data, index| {
                ttf_parser::Face::parse(data, index).is_ok_and(|f| f.glyph_index(c).is_some())
            }) == Some(true)
    };
    let mut first = None;
    for face in db.faces().filter(has) {
        if joins(db, face.id, c.encode_utf8(&mut [0; 4])) {
            return Some(face.id);
        }
        first = first.or(Some(face.id));
    }
    first
}

/// A base character with its combining marks stays together.
pub(crate) fn clusters(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if i > 0 && !is_combining_mark(c) && !ignorable(c) {
            out.push(&text[start..i]);
            start = i;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// The stretches of `text` that read one way, in the order they are drawn
/// from left to right, and whether each reads right to left.
pub(crate) fn visual_runs(text: &str) -> Vec<(bool, &str)> {
    let info = unicode_bidi::BidiInfo::new(text, None);
    if !info.has_rtl() {
        return vec![(false, text)];
    }
    let mut out = Vec::new();
    for paragraph in &info.paragraphs {
        let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
        out.extend(
            runs.into_iter()
                .map(|run| (levels[run.start].is_rtl(), &text[run])),
        );
    }
    out
}

/// `text` cut where one joining script gives way to another script. A font's
/// rules are chosen by script, so each piece is shaped by itself.
fn by_script(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut current) = (0, None);
    for (i, c) in text.char_indices() {
        // Spaces, digits and marks belong to whatever is before them.
        if !c.is_alphabetic() || is_combining_mark(c) || ignorable(c) {
            continue;
        }
        let script = joining(c);
        if current.is_some_and(|before| before != script) {
            out.push(&text[start..i]);
            start = i;
        }
        current = Some(script);
    }
    out.push(&text[start..]);
    out
}

/// `text` with each stretch in a joining script set apart by invisible marks,
/// if it also holds letters of another script. The SVG library shapes a line
/// by its first script and starts again only where the direction may change.
pub(crate) fn set_apart(text: &str) -> Option<String> {
    let script = |c: char| joining(c).filter(|_| !is_rtl(c));
    let mut kinds = text.chars().filter(|c| c.is_alphabetic()).map(script);
    let first = kinds.next()?;
    if kinds.all(|kind| kind == first) {
        return None;
    }
    let mut out = String::with_capacity(text.len() + 24);
    let mut done = 0;
    while let Some((at, kind)) = text[done..]
        .char_indices()
        .find_map(|(i, c)| script(c).map(|kind| (done + i, kind)))
    {
        // Up to the last letter before another script or a character that
        // may belong to the markup.
        let mut end = at;
        for (i, c) in text[at..].char_indices() {
            if script(c) == Some(kind) || ignorable(c) {
                end = at + i + c.len_utf8();
            } else if c != ' ' {
                break;
            }
        }
        out.push_str(&text[done..at]);
        out.push('\u{2066}');
        out.push_str(&text[at..end]);
        out.push('\u{2069}');
        done = end;
    }
    out.push_str(&text[done..]);
    Some(out)
}

pub(crate) fn is_rtl(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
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
    /// Filewirl's own font, once `own` has used it.
    own: Option<usize>,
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

    /// Whether a face has the rules for joining the letters of `text`.
    fn joins(id: fontdb::ID, text: &str) -> bool {
        joins(system(), id, text)
    }

    /// `text` shaped with Filewirl's own font, if that has all its letters.
    pub fn own(&mut self, text: &str) -> Option<crate::pdf_stamp::Line> {
        let face = ttf_parser::Face::parse(BUNDLED, 0).ok()?;
        if !text.chars().all(|c| face.glyph_index(c).is_some()) {
            return None;
        }
        let font = match self.own {
            Some(font) => font,
            None => self.open(BUNDLED.to_vec(), 0)?,
        };
        self.own = Some(font);
        let glyphs = self.shape(font, text);
        Some(crate::pdf_stamp::Line {
            width: glyphs.iter().map(|g| g.advance).sum(),
            runs: vec![(font, glyphs)],
        })
    }

    /// An embedded font's file, the face in it, and the glyph a code draws.
    pub fn outline(&self, font: usize, code: u16) -> Option<(&[u8], u32, u16)> {
        let e = &self.embedded[font];
        let (gid, _) = *e.used.get(usize::from(code))?;
        let glyph = e.remapper.remapped_gids().nth(usize::from(gid))?;
        Some((&e.data, e.index, glyph))
    }

    /// The installed face that draws all of `text` in `style`, preferring
    /// `current`, then fonts already embedded, then the usual fonts for each
    /// platform, then any installed font.
    pub fn find(&mut self, text: &str, style: Style, current: Option<usize>) -> Option<usize> {
        if let Some(i) = current
            && let Some((&id, _)) = self.by_face.iter().find(|(_, v)| **v == i)
            && Self::covers(id, text)
            && Self::joins(id, text)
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
        let mut faces: Vec<&fontdb::FaceInfo> = system().faces().collect();
        // Upright faces of the right weight first, so a stray italic isn't picked.
        faces.sort_by_key(|f| {
            (
                f.style != fontdb::Style::Normal,
                f.weight.0.abs_diff(if style.bold { 700 } else { 400 }),
            )
        });
        candidates.extend(faces.into_iter().map(|f| f.id));
        let mut found = None;
        // Letters that don't join are still better than none.
        let mut apart = None;
        for id in candidates {
            if !Self::covers(id, text) {
                continue;
            }
            if !Self::joins(id, text) {
                apart = apart.or(Some(id));
            } else if let Some(i) = self.load(id) {
                found = Some((id, i));
                break;
            }
        }
        if let (None, Some(id)) = (found, apart) {
            found = self.load(id).map(|i| (id, i));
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
        let Some(i) = self.open(data, index) else {
            self.broken.insert(id);
            return None;
        };
        self.by_face.insert(id, i);
        Some(i)
    }

    fn open(&mut self, data: Vec<u8>, index: u32) -> Option<usize> {
        // Text drawn with a font that then fails to embed would vanish.
        subsetter::subset(&data, index, &GlyphRemapper::new()).ok()?;
        let (postscript, aliases) = {
            let face = ttf_parser::Face::parse(&data, index).ok()?;
            let name = face
                .names()
                .into_iter()
                .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .and_then(|n| n.to_string())
                .unwrap_or_else(|| "Font".into())
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect::<String>();
            (name, face.tables().glyf.is_some())
        };
        self.embedded.push(Embedded {
            data,
            index,
            postscript,
            remapper: GlyphRemapper::new(),
            aliases,
            codes: HashMap::new(),
            // Code 0 is the "no such letter" box.
            used: vec![(0, 0.)],
            unicode: BTreeMap::new(),
        });
        Some(self.embedded.len() - 1)
    }

    /// Shape `text` with embedded font `font`, recording the glyphs it uses.
    /// Glyphs come back in visual order (right to left scripts reversed).
    pub fn shape(&mut self, font: usize, text: &str) -> Vec<Shaped> {
        let e = &mut self.embedded[font];
        let data = std::mem::take(&mut e.data);
        let mut glyphs = Vec::new();
        for (backward, run) in visual_runs(text) {
            let mut pieces = by_script(run);
            if backward {
                pieces.reverse();
            }
            for piece in pieces {
                glyphs.extend(Self::shape_with(e, &data, piece, backward));
            }
        }
        e.data = data;
        glyphs
    }

    fn shape_with(e: &mut Embedded, data: &[u8], text: &str, backward: bool) -> Vec<Shaped> {
        let Some(face) = rustybuzz::Face::from_slice(data, e.index) else {
            return Vec::new();
        };
        let upem = face.units_per_em().max(1) as f32;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.set_direction(if backward {
            rustybuzz::Direction::RightToLeft
        } else {
            rustybuzz::Direction::LeftToRight
        });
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
        let mut letters: Vec<String> = Vec::with_capacity(infos.len());
        for group in infos.chunk_by(|a, b| a.cluster == b.cluster) {
            let text = cluster_text(group[0].cluster as usize);
            if backward {
                // Readers turn right-to-left text round themselves; within one
                // letter and its marks they are not asked to.
                letters.push(text);
                letters.resize(letters.len() + group.len() - 1, String::new());
            } else {
                letters.extend(share(&text, group.len()));
            }
        }
        let scale = 1000.0 / upem;
        infos
            .iter()
            .zip(output.glyph_positions())
            .zip(letters)
            .map(|((info, pos), text)| {
                let old = info.glyph_id as u16;
                let nominal = f32::from(
                    face.glyph_hor_advance(ttf_parser::GlyphId(old))
                        .unwrap_or(0),
                ) * scale;
                let advance = pos.x_advance as f32 * scale;
                let (code, nominal) = e.code(old, text, nominal, advance);
                Shaped {
                    code,
                    advance,
                    nominal,
                    shift: (pos.x_offset as f32 * scale, pos.y_offset as f32 * scale),
                }
            })
            .collect()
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
    for (code, (_, w)) in e.used.iter().enumerate() {
        widths.push(Object::Integer(code as i64));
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
        let glyphs = e.used.iter().flat_map(|(gid, _)| gid.to_be_bytes());
        let mut map = Stream::new(dictionary! {}, glyphs.collect());
        let _ = map.compress();
        cid.set("CIDToGIDMap", pdf.add_object(map));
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

    #[test]
    fn every_glyph_of_a_group_is_given_letters() {
        assert_eq!(share("ab", 1), ["ab"]);
        assert_eq!(share("ab", 2), ["a", "b"]);
        // Joined letters go with the first shape, the marks with the rest.
        assert_eq!(share("abc", 2), ["ab", "c"]);
        assert_eq!(share("a", 3), ["a", "", ""]);
        // Tamil "o" is drawn on both sides of its letter.
        assert_eq!(
            share("\u{0B95}\u{0BCA}", 3),
            ["\u{0B95}", "\u{0BC6}", "\u{0BBE}"]
        );
    }

    /// Text in joining scripts must be drawn with a font that has the rules
    /// for them, and must read back from the PDF as it was written.
    #[test]
    fn joining_scripts_keep_their_letters() {
        let dir = tempfile::tempdir().unwrap();
        let style = Style {
            bold: false,
            italic: false,
            mono: false,
        };
        let (mut checked, mut wrong) = (0, Vec::new());
        for (name, text) in [
            ("hindi", "नमस्ते दुनिया, यह एक परीक्षा है। क्षत्रिय"),
            ("telugu", "తెలుగు పరీక్ష వాక్యం"),
            ("tamil", "தமிழ் சோதனை வாக்கியம்"),
            ("bengali", "বাংলা পরীক্ষা বাক্য"),
            ("gujarati", "ગુજરાતી પરીક્ષા વાક્ય"),
            ("kannada", "ಕನ್ನಡ ಪರೀಕ್ಷೆ ವಾಕ್ಯ"),
            ("malayalam", "മലയാളം പരീക്ഷ വാക്യം"),
            ("punjabi", "ਪੰਜਾਬੀ ਪ੍ਰੀਖਿਆ ਵਾਕ"),
            ("thai", "สวัสดีชาวโลก"),
            ("arabic", "مرحبا بالعالم هذا اختبار"),
            ("hebrew", "שלום עולם"),
        ] {
            let words: Vec<&str> = text.split(' ').collect();
            let able = system().faces().any(|f| {
                words
                    .iter()
                    .all(|w| Fonts::covers(f.id, w) && Fonts::joins(f.id, w))
            });
            if !able {
                eprintln!("{name}: no installed font has its rules");
                continue;
            }
            for word in &words {
                let mut fonts = Fonts::default();
                let font = fonts.find(word, style, None).unwrap();
                let (id, _) = fonts.by_face.iter().find(|(_, v)| **v == font).unwrap();
                assert!(Fonts::joins(*id, word), "{name}: {word}");
            }
            let source = dir.path().join(format!("{name}.txt"));
            std::fs::write(&source, text).unwrap();
            let convert = |tool: &str, input: std::path::PathBuf, to: &str| {
                let options = crate::files::FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                };
                let request = crate::files::tests_support::request(tool, vec![input], options);
                let done = crate::files::tests_support::run(&request).unwrap();
                done.outputs[0].path.clone()
            };
            let pdf = convert("document-convert", source, "pdf");
            let back = std::fs::read_to_string(convert("pdf-text", pdf, "txt")).unwrap();
            if !back.contains(text) {
                wrong.push(format!("{name}: {back:?}"));
            }
            checked += 1;
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // The checks on GitHub have the fonts, so there none may be left out.
        if cfg!(target_os = "macos") || std::env::var_os("FILEWIRL_REQUIRE_FONTS").is_some() {
            assert_eq!(checked, 11);
        }
    }

    /// Nirmala UI on Windows calls the lower part of "క్య" 0 wide and gives it
    /// 446 units; a PDF that says 0 reads as "క్య ం".
    #[test]
    fn room_given_to_a_mark_is_its_width_in_the_pdf() {
        let mut fonts = Fonts::default();
        let font = fonts.open(BUNDLED.to_vec(), 0).unwrap();
        let e = &mut fonts.embedded[font];
        let roomy = e.code(5, "a".into(), 0., 446.);
        let usual = e.code(5, "a".into(), 0., 0.);
        let kerned = e.code(5, "a".into(), 0., -20.);
        assert_eq!((roomy.1, usual.1), (446., 0.));
        assert_ne!(roomy.0, usual.0);
        assert_eq!(usual, kerned);
        assert_eq!(e.used[usize::from(roomy.0)].1, 446.);
    }

    #[test]
    fn a_line_in_two_scripts_is_shaped_in_pieces() {
        assert_eq!(by_script("DRAFT 1"), ["DRAFT 1"]);
        assert_eq!(
            by_script("DRAFT తెలుగు 12 ok"),
            ["DRAFT ", "తెలుగు 12 ", "ok"]
        );
        assert_eq!(visual_runs("DRAFT తెలుగు"), [(false, "DRAFT తెలుగు")]);
        assert_eq!(
            visual_runs("Draft مرحبا بك 12"),
            [(false, "Draft "), (false, "12"), (true, "مرحبا بك ")]
        );
    }

    #[test]
    fn scripts_are_set_apart_without_touching_the_markup() {
        assert_eq!(set_apart("DRAFT 1"), None);
        assert_eq!(set_apart("తెలుగు 12 పరీక్ష"), None);
        assert_eq!(set_apart("Draft مرحبا"), None);
        assert_eq!(
            set_apart("A తెలుగు పరీక్ష &amp; హ b").as_deref(),
            Some("A \u{2066}తెలుగు పరీక్ష\u{2069} &amp; \u{2066}హ\u{2069} b")
        );
    }

    /// The same words must get the same shapes beside another script.
    #[test]
    fn mixed_lines_keep_their_shapes() {
        for (word, before) in [("తెలుగు", "DRAFT "), ("क्षत्रिय", "No. "), ("مرحبا", "Draft ")]
        {
            let text = format!("{before}{word}");
            let glyphs = |text: &str| -> Option<Vec<u16>> {
                let mut fonts = Fonts::default();
                let mut found = None;
                let font = system().faces().find_map(|f| {
                    (Fonts::covers(f.id, before.trim())
                        && Fonts::covers(f.id, word)
                        && Fonts::joins(f.id, word))
                    .then(|| fonts.load(f.id))
                    .flatten()
                })?;
                for g in fonts.shape(font, text) {
                    found
                        .get_or_insert_with(Vec::new)
                        .push(fonts.outline(font, g.code)?.2);
                }
                found
            };
            let (Some(alone), Some(mixed)) = (glyphs(word), glyphs(&text)) else {
                assert_ne!(std::env::consts::OS, "macos", "{word}");
                continue;
            };
            assert!(mixed.ends_with(&alone), "{text}: {mixed:?} {alone:?}");
        }
    }
}
