//! A line of text as a picture: shaped, in the right reading order, and drawn
//! with an installed font wherever Filewirl's own has no letters for it.
use crate::files::pdf_fonts;
use image::{Rgba, RgbaImage};
use resvg::{tiny_skia, usvg};
use rustybuzz::ttf_parser;
use std::sync::{Arc, OnceLock};
use usvg::fontdb;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/filewirl-sans.ttf");
const FAMILY: &str = "Filewirl Sans";

fn bundled() -> &'static Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_font_data(FONT.to_vec());
        Arc::new(db)
    })
}

/// The computer's fonts are only read for a name that needs them.
fn fonts(text: &str) -> Arc<fontdb::Database> {
    let own = ttf_parser::Face::parse(FONT, 0)
        .is_ok_and(|face| text.chars().all(|c| face.glyph_index(c).is_some()));
    if own { bundled() } else { pdf_fonts::system() }.clone()
}

/// The first other font with a letter for `c`. macOS has one that draws a
/// placeholder box for everything, which is no help.
fn fallback(c: char, tried: &[fontdb::ID], db: &fontdb::Database) -> Option<fontdb::ID> {
    db.faces()
        .filter(|face| !tried.contains(&face.id) && !face.post_script_name.contains("LastResort"))
        .find(|face| {
            db.with_face_data(face.id, |data, index| {
                ttf_parser::Face::parse(data, index).is_ok_and(|f| f.glyph_index(c).is_some())
            }) == Some(true)
        })
        .map(|face| face.id)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

struct Line {
    db: Arc<fontdb::Database>,
    /// Font size, in pixels per em.
    em: f32,
    baseline: f32,
    size: (u32, u32),
    ink: Rgba<u8>,
}

impl Line {
    fn tree(&self, text: &str) -> Option<usvg::Tree> {
        let ((width, height), [r, g, b, _]) = (self.size, self.ink.0);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><text x="{}" y="{}" text-anchor="middle" xml:space="preserve" font-family="{FAMILY}" font-variation-settings="'wght' 560" font-size="{}" fill="rgb({r},{g},{b})">{}</text></svg>"#,
            width as f32 / 2.,
            self.baseline,
            self.em,
            escape(text),
        );
        let options = usvg::Options {
            font_family: FAMILY.into(),
            fontdb: self.db.clone(),
            font_resolver: usvg::FontResolver {
                select_font: usvg::FontResolver::default_font_selector(),
                select_fallback: Box::new(|c, tried, db| fallback(c, tried, db)),
            },
            ..Default::default()
        };
        usvg::Tree::from_str(&svg, &options).ok()
    }

    fn fits(&self, text: &str) -> bool {
        self.tree(text)
            .is_some_and(|t| t.root().bounding_box().width() <= self.size.0 as f32 - 4.)
    }
}

/// `text` centred in a picture of `size`, shortened with an ellipsis to fit.
/// `None` when there is nothing to draw.
pub(crate) fn draw(text: &str, font_px: u32, size: (u32, u32), ink: Rgba<u8>) -> Option<RgbaImage> {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let face = ttf_parser::Face::parse(FONT, 0).ok()?;
    // `font_px` is the height from the top of the letters to the bottom.
    let em = font_px as f32 / f32::from(face.ascender() - face.descender());
    let (up, down) = (
        f32::from(face.ascender()) * em,
        f32::from(face.descender()) * em,
    );
    let line = Line {
        db: fonts(&text),
        em: em * f32::from(face.units_per_em()),
        baseline: (size.1 as f32 + up + down) / 2.,
        size,
        ink,
    };
    let mut shown = text.clone();
    if !line.fits(&text) {
        let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let short = |n: usize| format!("{}…", &text[..ends.get(n).copied().unwrap_or(text.len())]);
        let (mut keep, mut over) = (0, ends.len());
        while over - keep > 1 {
            let middle = (keep + over) / 2;
            if line.fits(&short(middle)) {
                keep = middle;
            } else {
                over = middle;
            }
        }
        shown = short(keep);
    }
    let mut pixmap = tiny_skia::Pixmap::new(size.0, size.1)?;
    resvg::render(
        &line.tree(&shown)?,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    RgbaImage::from_raw(
        size.0,
        size.1,
        pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let p = p.demultiply();
                [p.red(), p.green(), p.blue(), p.alpha()]
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink_columns(text: &str) -> (u32, u32, usize) {
        let picture = draw(text, 40, (400, 72), Rgba([0, 0, 0, 255])).unwrap();
        let columns: Vec<u32> = (0..400)
            .filter(|&x| (0..72).any(|y| picture.get_pixel(x, y).0[3] > 60))
            .collect();
        let solid = picture.pixels().filter(|p| p.0[3] > 127).count();
        (
            columns.first().copied().unwrap_or(0),
            columns.last().copied().unwrap_or(0),
            solid,
        )
    }

    #[test]
    fn accents_stored_apart_are_drawn_like_whole_letters() {
        // macOS hands out names this way; drawn one by one, the accent stood
        // beside its letter.
        let whole = ink_columns("Caf\u{e9} \u{fc}ber");
        let apart = ink_columns("Cafe\u{301} u\u{308}ber");
        assert!(whole.2 > 200);
        assert!(whole.0.abs_diff(apart.0) <= 1 && whole.1.abs_diff(apart.1) <= 1);
        assert!(
            whole.2.abs_diff(apart.2) < whole.2 / 20,
            "{whole:?} {apart:?}"
        );
    }

    #[test]
    fn a_long_name_is_shortened_inside_its_cell() {
        let (left, right, _) = ink_columns(&"a very long file name ".repeat(12));
        assert!(
            left >= 1 && right <= 398 && right - left > 320,
            "{left} {right}"
        );
        assert!(draw("a & <b> \u{202e}c", 40, (400, 72), Rgba([0, 0, 0, 255])).is_some());
    }

    #[test]
    fn arabic_letters_join_where_a_font_has_them() {
        // "beh" three times: joined, they are narrower than three alone.
        if fallback('\u{628}', &[], pdf_fonts::system()).is_none() {
            eprintln!("no Arabic font on this computer");
            return;
        }
        let width = |t: &str| {
            let (a, b, solid) = ink_columns(t);
            assert!(solid > 20, "{t} should be drawn");
            b - a
        };
        assert!(width("\u{628}\u{628}\u{628}") < width("\u{628}\u{200c}\u{628}\u{200c}\u{628}"));
    }
}
