//! Text from scans, photos and screenshots, read with the computer's own
//! recogniser (`crate::ocr`), saved as text, a Word document or a PDF that
//! looks the same but can be searched and copied from.
use super::{
    Context, FileToolCompleted, display_name, doc, document, pdf_text, read_bounded, stem,
};
use crate::ocr::{self, Line};
use crate::pdf_edit::{SIGNED_WARNING, page as pages, signed};
use crate::{Error, image_pdf};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings, render};
use image::RgbImage;
use lopdf::content::Operation;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const READS: &[&str] = &[
    "pdf", "png", "jpeg", "jpg", "webp", "heic", "heif", "avif", "tiff", "bmp", "gif",
];
pub(crate) const WRITES: &[&str] = &["pdf", "txt", "docx", "md", "json"];

/// Pages are drawn at 300 pixels per inch, less when they are very large.
const DPI: f32 = 300.0;
const MAX_EDGE: f32 = 5000.0;
const MAX_PAGES: usize = crate::pdf_tools::MAX_PDF_PAGES;

/// What was read on one page or picture.
struct Page {
    number: u32,
    /// Already had text that can be selected, so it was used as it is.
    kept: Option<String>,
    lines: Vec<Line>,
}

struct Source {
    path: PathBuf,
    pdf: bool,
    pages: Vec<Page>,
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "pdf".into());
    if !WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Save the text as a searchable PDF, TXT, Word, Markdown or JSON.".into(),
        ));
    }
    if ocr::ocr_languages().is_empty() {
        return Err(ocr::missing());
    }
    let is_pdf = |p: &Path| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
            || std::fs::File::open(p).is_ok_and(|mut f| {
                let mut head = [0; 5];
                std::io::Read::read_exact(&mut f, &mut head).is_ok() && &head == b"%PDF-"
            })
    };
    let combine = ctx.options().combine.unwrap_or(false) && ctx.inputs().len() > 1;
    if combine && to == "pdf" && ctx.inputs().iter().any(|p| is_pdf(p)) {
        return Err(Error::InvalidOptions(
            "Only pictures can be put into one searchable PDF. Save a PDF for each file, then join them with Merge PDFs.".into(),
        ));
    }
    let mut sources = Vec::new();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        let source = if is_pdf(input) {
            read_pdf(ctx, input, index)?
        } else {
            ctx.step("Reading text", index, ctx.inputs().len());
            read_picture(ctx, input)?
        };
        if combine {
            sources.push(source);
        } else {
            save(ctx, done, &[source], &to)?;
        }
    }
    if combine {
        save(ctx, done, &sources, &to)?;
    }
    Ok(())
}

fn read_picture(ctx: &Context, input: &Path) -> Result<Source, Error> {
    let source = crate::codec::read_srgb(input, ctx.cancel)?;
    // See-through areas count as white, as they look on a page.
    let rgba = source.image.to_rgba8();
    let picture = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |v: u8| ((u32::from(v) * u32::from(a) + 255 * (255 - u32::from(a))) / 255) as u8;
        image::Rgb([over(r), over(g), over(b)])
    });
    let lines = ocr::read(&picture, ctx.options().language.as_deref(), ctx.cancel)?;
    crate::codec::unchanged(&source.path, &source.before)?;
    Ok(Source {
        path: input.to_path_buf(),
        pdf: false,
        pages: vec![Page {
            number: 1,
            kept: None,
            lines,
        }],
    })
}

fn read_pdf(ctx: &Context, input: &Path, index: usize) -> Result<Source, Error> {
    let options = ctx.options();
    let pdf = pdf_text::open(read_bounded(input)?, options.password.as_deref())?;
    let wanted = pdf_text::parse_pages(options.pages.as_deref(), pdf.pages().len() as u32)?;
    if wanted.len() > MAX_PAGES {
        return Err(Error::InvalidOptions(format!(
            "Read up to {MAX_PAGES} pages at a time. Choose a range of pages."
        )));
    }
    let (files, total) = (ctx.inputs().len(), wanted.len());
    let mut found = Vec::with_capacity(total);
    for (at, number) in wanted.into_iter().enumerate() {
        ctx.cancel.check()?;
        // One file counts its pages; several count files.
        if files == 1 {
            ctx.step("Reading page", at, total);
        } else if at == 0 {
            ctx.step("Reading text", index, files);
        }
        let text = pdf_text::page_text(&pdf, number);
        let (kept, lines) = if text.trim().is_empty() {
            let picture = draw(&pdf, number, DPI)?;
            let lines = ocr::read(&picture, options.language.as_deref(), ctx.cancel)?;
            (None, lines)
        } else {
            (Some(text), Vec::new())
        };
        found.push(Page {
            number,
            kept,
            lines,
        });
    }
    Ok(Source {
        path: input.to_path_buf(),
        pdf: true,
        pages: found,
    })
}

/// The page as it is displayed, on white.
fn draw(pdf: &Pdf, number: u32, dpi: f32) -> Result<RgbImage, Error> {
    let all = pdf.pages();
    let page = &all[number as usize - 1];
    let (w, h) = page.render_dimensions();
    if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0) {
        return Err(Error::InvalidInput(format!(
            "Page {number} has no visible size."
        )));
    }
    let scale = (dpi / 72.0).min(MAX_EDGE / w.max(h));
    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let rgb = pixmap
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .collect();
    RgbImage::from_raw(u32::from(pixmap.width()), u32::from(pixmap.height()), rgb)
        .ok_or(Error::InvalidOutput)
}

/// The page's lines as text, with a blank line where the page leaves a gap.
/// `flow` joins the lines of a paragraph, for a document that wraps its own.
fn text(page: &Page, flow: bool) -> String {
    if let Some(kept) = &page.kept {
        return kept.clone();
    }
    let edge = page
        .lines
        .iter()
        .map(|l| l.area[0] + l.area[2])
        .fold(0.0f32, f32::max);
    let mut out = String::new();
    let mut last: Option<&Line> = None;
    for line in &page.lines {
        if let Some(before) = last {
            let height = before.area[3].min(line.area[3]);
            let gap = line.area[1] - (before.area[1] + before.area[3]);
            let near = (line.area[0] - before.area[0]).abs() < 0.03;
            if gap > 0.9 * height || gap < -2.0 * height {
                out.push_str("\n\n");
            } else if flow && near && before.area[0] + before.area[2] > 0.88 * edge {
                out.push(' ');
            } else {
                out.push('\n');
            }
        }
        out.push_str(&line.text);
        last = Some(line);
    }
    out
}

fn save(
    ctx: &Context,
    done: &mut FileToolCompleted,
    sources: &[Source],
    to: &str,
) -> Result<(), Error> {
    let first = &sources[0].path;
    let empty = |p: &Page| p.kept.is_none() && p.lines.is_empty();
    let every = || sources.iter().flat_map(|s| &s.pages);
    if every().all(empty) {
        return Err(Error::InvalidInput(format!(
            "No text was found in {}. Try a sharper, straighter picture, or choose its language.",
            display_name(first)
        )));
    }
    for source in sources {
        let name = display_name(&source.path);
        let list = |test: &dyn Fn(&Page) -> bool| -> Vec<String> {
            source
                .pages
                .iter()
                .filter(|p| test(p))
                .map(|p| p.number.to_string())
                .collect()
        };
        let blank = list(&empty);
        if !blank.is_empty() {
            done.notices.push(if source.pdf {
                format!(
                    "{name}: no text found on page{} {}.",
                    if blank.len() == 1 { "" } else { "s" },
                    blank.join(", ")
                )
            } else {
                format!("{name}: no text found.")
            });
        }
        let kept = list(&|p| p.kept.is_some());
        if !kept.is_empty() {
            done.notices.push(format!(
                "{name}: page{} {} already had text, which was kept.",
                if kept.len() == 1 { "" } else { "s" },
                kept.join(", ")
            ));
        }
        let (sum, count) = source
            .pages
            .iter()
            .flat_map(|p| &p.lines)
            .filter_map(|l| l.sure)
            .fold((0.0, 0u32), |(s, n), v| (s + v, n + 1));
        if count > 0 && sum / (count as f32) < 0.5 {
            done.notices.push(format!(
                "{name}: some of this text was hard to read. Check it before relying on it."
            ));
        }
    }
    let bytes = match to {
        "pdf" if sources[0].pdf => searchable_pdf(ctx, done, &sources[0])?,
        "pdf" => searchable_pictures(ctx, sources)?,
        "json" => {
            let entries: Vec<_> = sources
                .iter()
                .flat_map(|s| {
                    s.pages.iter().map(|p| {
                        serde_json::json!({
                            "file": display_name(&s.path),
                            "page": p.number,
                            "text": text(p, false),
                            "lines": p.lines.iter().map(|l| serde_json::json!({
                                "text": l.text, "area": l.area, "confidence": l.sure,
                            })).collect::<Vec<_>>(),
                        })
                    })
                })
                .collect();
            serde_json::to_vec_pretty(&entries).map_err(|_| Error::InvalidOutput)?
        }
        "txt" => {
            let mut out = every()
                .map(|p| text(p, false))
                .collect::<Vec<_>>()
                .join("\n\u{c}");
            out.push('\n');
            out.into_bytes()
        }
        _ => {
            let mut whole = doc::Doc::default();
            for page in every() {
                whole.append(doc::from_text(&text(page, true)), true);
            }
            document::render_doc(&whole, to, ctx, &mut done.notices)?
        }
    };
    let name = match (&ctx.options().name, sources.len() == ctx.inputs().len()) {
        (Some(name), true) => name.clone(),
        _ if to == "pdf" => format!("{} searchable", stem(first)),
        _ => format!("{} text", stem(first)),
    };
    ctx.publish(done, &bytes, first, to, Some(&name))?;
    Ok(())
}

/// The same PDF with the words laid invisibly over the pictures of them.
fn searchable_pdf(
    ctx: &Context,
    done: &mut FileToolCompleted,
    source: &Source,
) -> Result<Vec<u8>, Error> {
    let bytes = read_bounded(&source.path)?;
    let password = ctx.options().password.as_deref().filter(|p| !p.is_empty());
    let (mut doc, protected) = crate::pdf_tools::parse(&bytes, password)?;
    doc.encryption_state = None;
    if protected {
        done.notices.push(format!(
            "{}: the copy opens without a password. Use Protect PDF to add one.",
            display_name(&source.path)
        ));
    }
    if signed(&doc) {
        done.notices.push(SIGNED_WARNING.into());
    }
    write_layer(&mut doc, source.pages.iter().map(|p| (p.number, &p.lines)))
}

/// A PDF of the pictures, one to a page, with their words over them.
fn searchable_pictures(ctx: &Context, sources: &[Source]) -> Result<Vec<u8>, Error> {
    let scratch = tempfile::tempdir()?;
    let made = image_pdf::images_to_pdf(
        &image_pdf::ImagePdfRequest {
            protocol: 1,
            operation: image_pdf::ImagePdfOperation::ImagesToPdf,
            inputs: sources
                .iter()
                .map(|s| image_pdf::PdfImageInput {
                    input: s.path.clone(),
                    rotate: 0,
                })
                .collect(),
            options: image_pdf::ImagePdfOptions {
                paper: image_pdf::PdfPaper::Image,
                margin_mm: 0.0,
                dpi: DPI as _,
                ..Default::default()
            },
            output_dir: Some(scratch.path().to_path_buf()),
        },
        ctx.cancel,
        &|_| {},
    )?;
    let mut doc = Document::load(&made.output).map_err(|_| Error::InvalidOutput)?;
    if doc.get_pages().len() != sources.len() {
        return Err(Error::InvalidOutput);
    }
    write_layer(
        &mut doc,
        (1..).zip(sources).map(|(n, s)| (n, &s.pages[0].lines)),
    )
}

fn write_layer<'a>(
    doc: &mut Document,
    found: impl Iterator<Item = (u32, &'a Vec<Line>)>,
) -> Result<Vec<u8>, Error> {
    let numbers = doc.get_pages();
    let mut font = Glyphless::default();
    let id = doc.new_object_id();
    let mut wanted = Vec::new();
    for (number, lines) in found.filter(|(_, l)| !l.is_empty()) {
        let page = *numbers.get(&number).ok_or(Error::InvalidOutput)?;
        let frame = pages::Frame::of(doc, page);
        let mut ops = vec![
            Operation::new("q", vec![]),
            pages::op("cm", &frame.matrix()),
            Operation::new("BT", vec![]),
            // Mode 3 draws nothing: the words are there to find and copy.
            Operation::new("Tr", vec![3.into()]),
        ];
        for line in lines {
            let [x, y, width, height] = line.area;
            let (width, height) = (width * frame.width, height * frame.height);
            let codes = font.codes(&line.text);
            let size = (height * 0.8).max(1.0);
            let natural = codes.len() as f32 / 2.0 * size * 0.5;
            ops.push(pages::op("Tz", &[100.0 * width / natural.max(0.01)]));
            ops.push(Operation::new(
                "Tf",
                vec![Object::Name(NAME.to_vec()), size.into()],
            ));
            ops.push(pages::op(
                "Tm",
                &[
                    1.0,
                    0.0,
                    0.0,
                    1.0,
                    x * frame.width,
                    (1.0 - y) * frame.height - height * 0.8,
                ],
            ));
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(codes, lopdf::StringFormat::Hexadecimal)],
            ));
        }
        ops.push(Operation::new("ET", vec![]));
        ops.push(Operation::new("Q", vec![]));
        pages::append(doc, page, ops, &[("Font", NAME.to_vec(), id)])?;
        wanted.push((number, lines));
    }
    font.write(doc, id)?;
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|_| Error::InvalidOutput)?;
    // The copy must open with the same pages, and every page read must now
    // give its words back.
    let check = pdf_text::open(out.clone(), None).map_err(|_| Error::InvalidOutput)?;
    if check.pages().len() != numbers.len() {
        return Err(Error::InvalidOutput);
    }
    for (number, lines) in wanted {
        let squeezed = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
        let read = squeezed(&pdf_text::page_text(&check, number));
        let wrote: usize = lines.iter().map(|l| squeezed(&l.text)).sum();
        if read < wrote {
            return Err(Error::InvalidOutput);
        }
    }
    Ok(out)
}

const NAME: &[u8] = b"FwText";

/// A font whose every character is blank and half as wide as it is tall. It
/// can name any character without needing a font that draws it.
#[derive(Default)]
struct Glyphless {
    known: BTreeMap<char, u16>,
}

impl Glyphless {
    /// Two bytes per character, right-to-left words in the order they look.
    fn codes(&mut self, text: &str) -> Vec<u8> {
        let info = unicode_bidi::BidiInfo::new(text, None);
        let shown = match info.paragraphs.first() {
            Some(p) if info.has_rtl() => info.reorder_line(p, p.range.clone()).into_owned(),
            _ => text.to_owned(),
        };
        shown
            .chars()
            .flat_map(|c| {
                let next = self.known.len() as u16 + 1;
                self.known.entry(c).or_insert(next).to_be_bytes()
            })
            .collect()
    }

    fn write(&self, doc: &mut Document, id: ObjectId) -> Result<(), Error> {
        let mut names = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );
        let all: Vec<_> = self.known.iter().collect();
        for part in all.chunks(100) {
            names.push_str(&format!("{} beginbfchar\n", part.len()));
            for (c, code) in part {
                let mut units = [0; 2];
                let text: String = c
                    .encode_utf16(&mut units)
                    .iter()
                    .map(|u| format!("{u:04X}"))
                    .collect();
                names.push_str(&format!("<{code:04X}> <{text}>\n"));
            }
            names.push_str("endbfchar\n");
        }
        names.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        let mut stream = |dict: Dictionary, bytes: Vec<u8>| {
            let mut s = Stream::new(dict, bytes);
            let _ = s.compress();
            doc.add_object(s)
        };
        let names = stream(Dictionary::new(), names.into_bytes());
        // Every character uses glyph 1, which is blank.
        let map = stream(
            Dictionary::new(),
            std::iter::once([0, 0])
                .chain(self.known.iter().map(|_| [0, 1]))
                .flatten()
                .collect(),
        );
        let program = blank_font();
        let file = stream(dictionary! {"Length1" => program.len() as i64}, program);
        let descriptor = doc.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => "FWTEXT+Blank", "Flags" => 4,
            "FontBBox" => vec![0.into(), (-200).into(), 500.into(), 800.into()],
            "ItalicAngle" => 0, "Ascent" => 800, "Descent" => -200, "CapHeight" => 800,
            "StemV" => 80, "FontFile2" => file,
        });
        let inner = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "FWTEXT+Blank",
            "CIDSystemInfo" => dictionary!{
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"), "Supplement" => 0,
            },
            "FontDescriptor" => descriptor, "DW" => 500, "CIDToGIDMap" => map,
        });
        doc.set_object(
            id,
            dictionary! {
                "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "FWTEXT+Blank",
                "Encoding" => "Identity-H", "DescendantFonts" => vec![inner.into()],
                "ToUnicode" => names,
            },
        );
        Ok(())
    }
}

/// A complete TrueType font with two empty glyphs.
fn blank_font() -> Vec<u8> {
    fn words(values: &[i32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|v| (*v as u16).to_be_bytes())
            .collect()
    }
    let head = [
        words(&[1, 0, 1, 0]),
        // The checksum is filled in below; then the format's fixed number.
        vec![0; 4],
        0x5F0F_3CF5u32.to_be_bytes().to_vec(),
        words(&[0, 1000]),
        vec![0; 16],
        words(&[0, -200, 500, 800, 0, 8, 2, 0, 0]),
    ]
    .concat();
    let name = {
        let text: Vec<u8> = "Blank".encode_utf16().flat_map(u16::to_be_bytes).collect();
        let records: Vec<u8> = [1, 2, 4, 6]
            .iter()
            .flat_map(|id| words(&[3, 1, 0x409, *id, text.len() as i32, 0]))
            .collect();
        [words(&[0, 4, 6 + 4 * 12]), records, text].concat()
    };
    let tables: [(&[u8; 4], Vec<u8>); 9] = [
        // One segment, mapping nothing.
        (
            b"cmap",
            words(&[
                0, 1, 3, 1, 0, 12, 4, 24, 0, 2, 2, 0, 0, 0xFFFF, 0, 0xFFFF, 1, 0,
            ]),
        ),
        (b"glyf", vec![0; 4]),
        (b"head", head),
        (
            b"hhea",
            words(&[
                1, 0, 800, -200, 0, 500, 0, 0, 500, 1, 0, 0, 0, 0, 0, 0, 0, 1,
            ]),
        ),
        (b"hmtx", words(&[500, 0, 0])),
        (b"loca", words(&[0, 0, 0])),
        (
            b"maxp",
            words(&[1, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]),
        ),
        (b"name", name),
        (b"post", [words(&[3, 0]), vec![0; 28]].concat()),
    ];
    let sum = |bytes: &[u8]| {
        bytes.chunks(4).fold(0u32, |total, part| {
            let mut word = [0; 4];
            word[..part.len()].copy_from_slice(part);
            total.wrapping_add(u32::from_be_bytes(word))
        })
    };
    let count = tables.len();
    let mut out = [words(&[
        1,
        0,
        count as i32,
        128,
        3,
        count as i32 * 16 - 128,
    ])]
    .concat();
    let mut offset = 12 + count * 16;
    let mut body = Vec::new();
    let mut head_at = 0;
    for (tag, bytes) in &tables {
        if *tag == b"head" {
            head_at = offset;
        }
        out.extend_from_slice(*tag);
        for v in [sum(bytes), offset as u32, bytes.len() as u32] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        body.extend_from_slice(bytes);
        body.resize(body.len().next_multiple_of(4), 0);
        offset = 12 + count * 16 + body.len();
    }
    out.extend(body);
    let adjust = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
    out[head_at + 8..head_at + 12].copy_from_slice(&adjust.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests_support::*;
    use crate::files::{FileToolOptions, FileToolRequest};
    use rustybuzz::ttf_parser;

    fn line(text: &str, area: [f32; 4]) -> Line {
        Line {
            text: text.into(),
            area,
            sure: Some(1.0),
        }
    }

    #[test]
    fn the_blank_font_is_a_valid_font() {
        let bytes = blank_font();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        assert_eq!(face.number_of_glyphs(), 2);
        assert_eq!(face.glyph_hor_advance(ttf_parser::GlyphId(1)), Some(500));
        assert_eq!(face.units_per_em(), 1000);
    }

    fn blank_page(rotate: i64) -> Document {
        let mut doc = Document::with_version("1.5");
        let parent = doc.new_object_id();
        let page = doc.add_object(dictionary! {
            "Type"=>"Page","Parent"=>parent,"Rotate"=>rotate,
            "MediaBox"=>vec![0.into(),0.into(),600.into(),800.into()],
        });
        doc.objects.insert(
            parent,
            dictionary! {"Type"=>"Pages","Kids"=>vec![page.into()],"Count"=>1}.into(),
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>parent});
        doc.trailer.set("Root", root);
        doc
    }

    /// Words land where they were read, on every turn of the page and in
    /// every script, without drawing anything.
    #[test]
    fn words_are_found_where_they_were_read() {
        for rotate in [0, 90, 180, 270] {
            let lines = vec![
                line("Invoice 2041", [0.1, 0.1, 0.19, 0.03]),
                line("Straße 日本 😀", [0.2, 0.5, 0.23, 0.04]),
                line("שלום עולם", [0.5, 0.8, 0.14, 0.03]),
            ];
            let bytes = write_layer(&mut blank_page(rotate), [(1, &lines)].into_iter()).unwrap();
            let pdf = pdf_text::open(bytes, None).unwrap();
            let read = pdf_text::page_text(&pdf, 1);
            assert_eq!(
                read, "Invoice 2041\n\nStraße 日本 😀\n\nשלום עולם",
                "turned {rotate}"
            );
            let words = pdf_text::page_words(&pdf, 1);
            let first = &words[0];
            assert_eq!(first.text, "Invoice");
            assert!((first.area[0] - 0.1).abs() < 0.01, "{:?}", first.area);
            assert!((first.area[1] - 0.1).abs() < 0.02, "{:?}", first.area);
            let picture = draw(&pdf, 1, 36.0).unwrap();
            assert!(
                picture.pixels().all(|p| p.0 == [255; 3]),
                "nothing is drawn"
            );
        }
    }

    #[test]
    fn paragraphs_follow_the_gaps_on_the_page() {
        let page = Page {
            number: 1,
            kept: None,
            lines: vec![
                line("Heading", [0.1, 0.1, 0.2, 0.04]),
                line("The first line reaches", [0.1, 0.2, 0.8, 0.02]),
                line("the edge and goes on.", [0.1, 0.225, 0.5, 0.02]),
                line("Short", [0.1, 0.25, 0.1, 0.02]),
            ],
        };
        assert_eq!(
            text(&page, true),
            "Heading\n\nThe first line reaches the edge and goes on.\nShort"
        );
        assert!(text(&page, false).contains("reaches\nthe edge"));
    }

    /// Needs the computer's own recogniser: always there on a Mac.
    #[test]
    fn a_scan_becomes_searchable() {
        if ocr::ocr_languages().is_empty() {
            if cfg!(target_os = "macos") {
                panic!("every Mac can recognise text");
            }
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        // A page of real text, drawn, then kept only as its picture.
        let doc = crate::files::doc::from_markdown("# Quarterly report\n\nRevenue grew in Oslo.\n");
        let mut layout = crate::files::pdf_writer::Layout {
            page: (320.0, 200.0),
            margin: 30.0,
            replaced: 0,
        };
        let bytes = crate::files::pdf_writer::write_pdf(&doc, &mut layout).unwrap();
        let picture = draw(&pdf_text::open(bytes, None).unwrap(), 1, 200.0).unwrap();
        let scan = dir.path().join("scan.png");
        picture.save(&scan).unwrap();
        let original = std::fs::read(&scan).unwrap();
        let go = |input: &Path, to: &str| -> PathBuf {
            let done = run(&request(
                "ocr",
                vec![input.to_path_buf()],
                FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            done.outputs[0].path.clone()
        };
        fn run(r: &FileToolRequest) -> Result<FileToolCompleted, Error> {
            crate::files::tests_support::run(r)
        }
        let made = go(&scan, "pdf");
        let said = |p: &Path| {
            pdf_text::page_text(&pdf_text::open(std::fs::read(p).unwrap(), None).unwrap(), 1)
        };
        assert!(said(&made).contains("Quarterly report"), "{}", said(&made));
        assert!(said(&made).contains("Revenue grew in Oslo"));
        assert_eq!(std::fs::read(&scan).unwrap(), original);
        for to in ["txt", "md", "json"] {
            let read = std::fs::read_to_string(go(&scan, to)).unwrap();
            assert!(read.contains("Revenue grew in Oslo"), "{to}: {read}");
        }
        assert!(go(&scan, "docx").exists());
        // The searchable copy already has its text: it is kept, not doubled.
        let again = go(&made, "txt");
        assert_eq!(
            std::fs::read_to_string(again)
                .unwrap()
                .matches("Quarterly")
                .count(),
            1
        );
    }
}
