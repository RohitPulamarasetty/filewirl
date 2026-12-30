//! Barcodes other than the QR tools' own: make them from text and read them
//! from pictures, with rxing (a Rust port of ZXing).
//!
//! Every code is read back before it is saved, and a code that does not read
//! as exactly what was asked for is never written.
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::{Cancellation, Error};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use image::{GrayImage, Luma};
use rxing::{BarcodeFormat, EncodeHints, MultiFormatWriter, Writer};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub(crate) const WRITES: &[&str] = &["png", "svg"];
const MAX_CODES: usize = 10_000;
const FONT: &[u8] = include_bytes!("../../../../assets/fonts/filewirl-sans.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Kind {
    pub id: &'static str,
    pub label: &'static str,
    format: BarcodeFormat,
    /// Bars only, so the height is free and the text can be printed below.
    linear: bool,
}

const KINDS: [Kind; 8] = [
    kind("code128", "Code 128", BarcodeFormat::CODE_128, true),
    kind("code39", "Code 39", BarcodeFormat::CODE_39, true),
    kind("ean13", "EAN-13", BarcodeFormat::EAN_13, true),
    kind("ean8", "EAN-8", BarcodeFormat::EAN_8, true),
    kind("upca", "UPC-A", BarcodeFormat::UPC_A, true),
    kind("itf", "ITF", BarcodeFormat::ITF, true),
    kind(
        "datamatrix",
        "Data Matrix",
        BarcodeFormat::DATA_MATRIX,
        false,
    ),
    kind("pdf417", "PDF417", BarcodeFormat::PDF_417, false),
];

const fn kind(id: &'static str, label: &'static str, format: BarcodeFormat, linear: bool) -> Kind {
    Kind {
        id,
        label,
        format,
        linear,
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidInput(message.into())
}

/// The check digit of an EAN or UPC number, weighted 3 from the right.
fn check_digit(digits: &[u8]) -> u8 {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| u32::from(d - b'0') * if i % 2 == 0 { 3 } else { 1 })
        .sum();
    b'0' + ((10 - sum % 10) % 10) as u8
}

/// What the code will hold, after checking the text suits this kind.
fn contents(kind: Kind, text: &str) -> Result<String, Error> {
    let digits = text.bytes().all(|b| b.is_ascii_digit());
    let numbered = |length: usize| -> Result<String, Error> {
        if !digits || !(length - 1..=length).contains(&text.len()) {
            return Err(invalid(format!(
                "{} needs {} digits, or {length} including the check digit.",
                kind.label,
                length - 1
            )));
        }
        let mut out = text.to_string();
        if out.len() == length - 1 {
            out.push(char::from(check_digit(out.as_bytes())));
        } else if check_digit(&text.as_bytes()[..length - 1]) != text.as_bytes()[length - 1] {
            return Err(invalid(format!(
                "The check digit of {text} is wrong; it should be {}.",
                char::from(check_digit(&text.as_bytes()[..length - 1]))
            )));
        }
        Ok(out)
    };
    match kind.id {
        "ean13" => numbered(13),
        "ean8" => numbered(8),
        "upca" => numbered(12),
        "itf" => {
            if !digits || !text.len().is_multiple_of(2) || !(6..=80).contains(&text.len()) {
                Err(invalid("ITF needs 6 to 80 digits, an even number of them."))
            } else {
                Ok(text.into())
            }
        }
        "code39" => {
            let allowed =
                |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || "-. $/+%".contains(c);
            if text.len() > 48 || !text.chars().all(allowed) {
                Err(invalid(
                    "Code 39 holds up to 48 capital letters, digits, spaces and - . $ / + %. Use Code 128 for anything else.",
                ))
            } else {
                Ok(text.into())
            }
        }
        "code128" => {
            if text.len() > 80 || !text.bytes().all(|b| (b' '..=b'~').contains(&b)) {
                Err(invalid(
                    "Code 128 holds up to 80 letters, digits and punctuation without accents.",
                ))
            } else {
                Ok(text.into())
            }
        }
        _ => {
            if text.len() > 1000 || !text.bytes().all(|b| (b' '..=b'~').contains(&b)) {
                Err(invalid(format!(
                    "{} here holds up to 1,000 letters, digits and punctuation without accents. Use Make QR codes for other text.",
                    kind.label
                )))
            } else {
                Ok(text.into())
            }
        }
    }
}

/// Dark and light modules, quiet zone included. One row for linear codes.
struct Modules {
    width: usize,
    height: usize,
    dark: Vec<bool>,
}

fn modules(kind: Kind, contents: &str) -> Result<Modules, Error> {
    let hints = EncodeHints {
        // Modules of quiet zone on each side; scanners need it.
        Margin: Some(if kind.linear { "10" } else { "4" }.into()),
        ..Default::default()
    };
    let matrix = MultiFormatWriter
        .encode_with_hints(contents, &kind.format, 0, 0, &hints)
        .map_err(|_| invalid(format!("This text doesn't fit in {}.", kind.label)))?;
    let (width, height) = (matrix.getWidth() as usize, matrix.getHeight() as usize);
    let height = if kind.linear { 1 } else { height };
    let mut dark = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            dark[y * width + x] = matrix.get(x as u32, y as u32);
        }
    }
    Ok(Modules {
        width,
        height,
        dark,
    })
}

/// Where the code sits in a picture about `size` pixels wide.
struct Layout {
    width: usize,
    height: usize,
    /// Pixels per module, across and down.
    across: usize,
    down: usize,
    left: usize,
    top: usize,
    bars: usize,
    /// Height of the printed text below, zero without it.
    caption: usize,
}

fn layout(kind: Kind, m: &Modules, size: u32, caption: bool) -> Layout {
    let size = size as usize;
    let across = (size / m.width).max(1);
    let width = size.max(m.width * across);
    let left = (width - m.width * across) / 2;
    if kind.linear {
        let bars = (width * 3 / 10).max(40);
        let caption = if caption { (width / 14).max(14) } else { 0 };
        let top = (width / 40).max(4);
        Layout {
            width,
            height: top * 2 + bars + caption,
            across,
            down: bars,
            left,
            top,
            bars,
            caption,
        }
    } else {
        let bars = m.height * across;
        Layout {
            width,
            height: bars + left * 2,
            across,
            down: across,
            left,
            top: left,
            bars,
            caption: 0,
        }
    }
}

fn draw(kind: Kind, m: &Modules, size: u32, caption: Option<&str>) -> Result<GrayImage, Error> {
    let l = layout(kind, m, size, caption.is_some());
    let mut image = GrayImage::from_fn(l.width as u32, l.height as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let inside =
            x >= l.left && x < l.left + m.width * l.across && y >= l.top && y < l.top + l.bars;
        let black = inside && m.dark[(y - l.top) / l.down * m.width + (x - l.left) / l.across];
        Luma([if black { 0 } else { 255 }])
    });
    if let Some(text) = caption {
        write_caption(&mut image, text, &l)?;
    }
    Ok(image)
}

/// The text centred under the bars, shrunk if it is wider than the picture.
fn write_caption(image: &mut GrayImage, text: &str, l: &Layout) -> Result<(), Error> {
    let font = FontRef::try_from_slice(FONT).map_err(|_| Error::InvalidOutput)?;
    let mut size = l.caption as f32;
    let measure = |size: f32| {
        let scaled = font.as_scaled(PxScale::from(size));
        text.chars()
            .map(|c| scaled.h_advance(font.glyph_id(c)))
            .sum::<f32>()
    };
    let room = l.width as f32 * 0.94;
    if measure(size) > room {
        size *= room / measure(size);
    }
    let scaled = font.as_scaled(PxScale::from(size));
    let mut x = (l.width as f32 - measure(size)) / 2.0;
    let baseline = (l.top + l.bars) as f32 + scaled.ascent();
    for c in text.chars() {
        let id = font.glyph_id(c);
        let glyph = id.with_scale_and_position(PxScale::from(size), point(x, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i64 + i64::from(gx);
                let py = bounds.min.y as i64 + i64::from(gy);
                if px >= 0 && py >= 0 && px < l.width as i64 && py < l.height as i64 {
                    let pixel = image.get_pixel_mut(px as u32, py as u32);
                    let ink = (255.0 * (1.0 - coverage.clamp(0.0, 1.0))) as u8;
                    pixel.0[0] = pixel.0[0].min(ink);
                }
            });
        }
        x += scaled.h_advance(id);
    }
    Ok(())
}

fn png(image: &GrayImage) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageLuma8(image.clone()).write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    Ok(bytes)
}

fn svg(kind: Kind, m: &Modules, size: u32, caption: Option<&str>) -> Vec<u8> {
    let l = layout(kind, m, size, caption.is_some());
    let mut path = String::new();
    for y in 0..m.height {
        let mut x = 0;
        while x < m.width {
            if m.dark[y * m.width + x] {
                let start = x;
                while x < m.width && m.dark[y * m.width + x] {
                    x += 1;
                }
                let _ = write!(
                    path,
                    "M{} {}h{}v{}h-{}z",
                    l.left + start * l.across,
                    l.top + y * l.down,
                    (x - start) * l.across,
                    l.down,
                    (x - start) * l.across
                );
            } else {
                x += 1;
            }
        }
    }
    let text = caption.map_or_else(String::new, |t| {
        let escaped = t
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"monospace\" font-size=\"{}\" text-anchor=\"middle\" xml:space=\"preserve\">{escaped}</text>",
            l.width / 2,
            l.top + l.bars + l.caption * 4 / 5,
            l.caption * 4 / 5
        )
    });
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\" shape-rendering=\"crispEdges\"/>{text}</svg>\n",
        w = l.width,
        h = l.height
    )
    .into_bytes()
}

/// The codes in a greyscale picture, as (kind name, text).
fn decode(luma: &GrayImage) -> Vec<(String, String)> {
    let (width, height) = luma.dimensions();
    let pixels = luma.as_raw().clone();
    // A decoder fault on an odd picture means nothing was found in it.
    let found = std::panic::catch_unwind(|| {
        rxing::helpers::detect_multiple_in_luma(pixels, width, height).unwrap_or_default()
    })
    .unwrap_or_default();
    let mut out: Vec<(String, String)> = Vec::new();
    for result in found {
        let format = *result.getBarcodeFormat();
        let label = KINDS.iter().find(|k| k.format == format).map_or_else(
            || match format {
                BarcodeFormat::QR_CODE => "QR code".into(),
                BarcodeFormat::UPC_E => "UPC-E".into(),
                BarcodeFormat::CODE_93 => "Code 93".into(),
                BarcodeFormat::CODABAR => "Codabar".into(),
                other => format!("{other:?}"),
            },
            |k| k.label.to_string(),
        );
        let entry = (label, result.getText().to_string());
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

/// The picture of one code, checked by reading it back.
fn render(kind: Kind, text: &str, to: &str, size: u32, show: bool) -> Result<Vec<u8>, Error> {
    let data = contents(kind, text)?;
    let m = modules(kind, &data)?;
    let caption = (show && kind.linear).then_some(data.as_str());
    // Read the bars alone, at a size every reader handles.
    let check = draw(kind, &m, m.width as u32 * 3, None)?;
    // UPC-A is EAN-13 with a leading zero; readers may name either.
    let reads = decode(&check)
        .iter()
        .any(|(_, t)| *t == data || *t == format!("0{data}") || format!("0{t}") == data);
    if !reads {
        return Err(invalid(format!(
            "A {} code of this text could not be read back, so it wasn't saved. Try a shorter text or another kind.",
            kind.label
        )));
    }
    if to == "svg" {
        Ok(svg(kind, &m, size, caption))
    } else {
        png(&draw(kind, &m, size, caption)?)
    }
}

fn file_label(text: &str) -> String {
    let name = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect::<String>();
    if name.is_empty() {
        "barcode".into()
    } else {
        name
    }
}

/// Make a barcode from `text`, or one per non-empty line of each input.
pub(crate) fn create(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let options = ctx.options();
    let to = ctx.target().unwrap_or_else(|| "png".into());
    if !WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions("Barcodes save as PNG or SVG.".into()));
    }
    let size = options.size.unwrap_or(1024);
    if !(128..=8192).contains(&size) {
        return Err(Error::InvalidOptions(
            "Barcode width must be 128 to 8192 pixels.".into(),
        ));
    }
    let chosen = options.symbology.as_deref().unwrap_or("code128");
    let kind = KINDS.into_iter().find(|k| k.id == chosen).ok_or_else(|| {
        Error::InvalidOptions(format!(
            "{chosen} isn't a barcode type. Choose {}.",
            KINDS.map(|k| k.id).join(", ")
        ))
    })?;
    let show = options.show_text.unwrap_or(true);
    if let Some(text) = options.text.as_deref() {
        let text = text.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            return Err(invalid("Type the text or number to encode."));
        }
        let bytes = render(kind, text, &to, size, show)?;
        let anchor = match ctx.inputs().first() {
            Some(input) => input.clone(),
            None => ctx
                .request
                .output_dir
                .clone()
                .ok_or_else(|| Error::InvalidOptions("Choose a folder for the barcode.".into()))?
                .join("barcode"),
        };
        let name = options.name.clone().unwrap_or_else(|| file_label(text));
        ctx.publish(done, &bytes, &anchor, &to, Some(&name))?;
        return Ok(());
    }
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let text = String::from_utf8(read_bounded(input)?).map_err(|_| {
            invalid(format!(
                "{} isn't UTF-8 text. Save it as UTF-8 first, or use Text encoding.",
                display_name(input)
            ))
        })?;
        let lines: Vec<&str> = text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            return Err(invalid(format!(
                "{} has no text to encode.",
                display_name(input)
            )));
        }
        if lines.len() > MAX_CODES {
            return Err(invalid(format!(
                "Make at most {MAX_CODES} barcodes at a time."
            )));
        }
        let numbered = |i: usize, e: Error| match e {
            Error::InvalidInput(m) if lines.len() > 1 => invalid(format!("Line {}: {m}", i + 1)),
            other => other,
        };
        if lines.len() == 1 {
            let bytes = render(kind, lines[0], &to, size, show)?;
            let name = ctx.name_or(format!("{} barcode", stem(input)));
            ctx.publish(done, &bytes, input, &to, Some(&name))?;
            continue;
        }
        let stage = ctx.stage_directory(input)?;
        let width = lines.len().to_string().len().max(3);
        for (i, line) in lines.iter().enumerate() {
            ctx.cancel.check()?;
            ctx.step("Making barcodes", i, lines.len());
            let bytes = render(kind, line, &to, size, show).map_err(|e| numbered(i, e))?;
            let file = format!("{:0width$} {}.{to}", i + 1, file_label(line));
            std::fs::write(stage.path().join(file), bytes)?;
        }
        let folder = ctx.name_or(format!("{} barcodes", stem(input)));
        ctx.publish_directory(done, stage, input, &folder)?;
    }
    Ok(())
}

fn scan(path: &Path, cancel: &Cancellation) -> Result<Vec<(String, String)>, Error> {
    let source = crate::codec::read_srgb(path, cancel)?;
    // See-through areas count as white, as they look on a page.
    let rgba = source.image.to_rgba8();
    let mut luma = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let grey = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
        let a = u32::from(a);
        Luma([((grey * a + 255 * (255 - a)) / 255) as u8])
    });
    let longest = luma.width().max(luma.height());
    if longest > 3000 {
        let scale = 3000.0 / longest as f32;
        luma = image::imageops::resize(
            &luma,
            (luma.width() as f32 * scale).round().max(1.0) as u32,
            (luma.height() as f32 * scale).round().max(1.0) as u32,
            image::imageops::FilterType::Triangle,
        );
    }
    cancel.check()?;
    let mut found = decode(&luma);
    if found.is_empty() {
        // Light codes on a dark background are found in the negative.
        cancel.check()?;
        image::imageops::invert(&mut luma);
        found = decode(&luma);
    }
    Ok(found)
}

/// Read every barcode in each picture into one report.
pub(crate) fn read(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "txt".into());
    if !["txt", "csv", "json"].contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Read barcodes into TXT, CSV or JSON.".into(),
        ));
    }
    let mut found: Vec<(PathBuf, String, String)> = Vec::new();
    let mut empty = Vec::new();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Reading barcodes", i, ctx.inputs().len());
        let codes = match scan(input, ctx.cancel) {
            Ok(codes) => codes,
            Err(e) if ctx.inputs().len() == 1 || matches!(e, Error::Cancelled) => return Err(e),
            // One damaged picture among several must not hide what the others say.
            Err(e) => {
                done.failures.push(super::FileFailure {
                    file: i,
                    name: display_name(input),
                    message: e.to_string(),
                });
                continue;
            }
        };
        if codes.is_empty() {
            empty.push(display_name(input));
        }
        found.extend(codes.into_iter().map(|(k, t)| (input.clone(), k, t)));
    }
    if found.is_empty() {
        if done.failures.len() == ctx.inputs().len() {
            let first = &done.failures[0];
            return Err(invalid(format!("{}: {}", first.name, first.message)));
        }
        return Err(invalid(
            "No barcode was found. Try a sharper, straighter picture with the whole code and its white border in view.",
        ));
    }
    if !empty.is_empty() {
        done.notices
            .push(format!("No barcode found in {}.", empty.join(", ")));
    }
    let bytes = match to.as_str() {
        "json" => serde_json::to_vec_pretty(
            &found
                .iter()
                .map(|(p, k, t)| serde_json::json!({"file": display_name(p), "type": k, "text": t}))
                .collect::<Vec<_>>(),
        )
        .map_err(|_| Error::InvalidOutput)?,
        "csv" => {
            // The mark lets Excel show non-English text correctly.
            let mut writer = csv::Writer::from_writer("\u{feff}".as_bytes().to_vec());
            writer
                .write_record(["file", "type", "text"])
                .map_err(|_| Error::InvalidOutput)?;
            for (p, k, t) in &found {
                writer
                    .write_record([display_name(p).as_str(), k, t])
                    .map_err(|_| Error::InvalidOutput)?;
            }
            writer.into_inner().map_err(|_| Error::InvalidOutput)?
        }
        _ => {
            let mut out = String::new();
            let many = ctx.inputs().len() > 1;
            for (p, k, t) in &found {
                if many {
                    let _ = write!(out, "{}: ", display_name(p));
                }
                let _ = writeln!(out, "{k}: {t}");
            }
            out.into_bytes()
        }
    };
    let first = &ctx.inputs()[0];
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} barcodes", stem(first)));
    ctx.publish(done, &bytes, first, &to, Some(&name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader of EAN-13 written from the specification, sharing no code with
    /// rxing: it samples the middle row of the picture.
    fn read_ean13(image: &GrayImage) -> String {
        let row: Vec<bool> = (0..image.width())
            .map(|x| image.get_pixel(x, image.height() / 3).0[0] < 128)
            .collect();
        let first = row.iter().position(|d| *d).unwrap();
        let last = row.iter().rposition(|d| *d).unwrap();
        let module = (last - first + 1) as f32 / 95.0;
        let bit = |i: usize| row[first + ((i as f32 + 0.5) * module) as usize];
        let group = |start: usize| (0..7).fold(0u8, |v, i| v << 1 | u8::from(bit(start + i)));
        const L: [u8; 10] = [13, 25, 19, 61, 35, 49, 47, 59, 55, 11];
        const PARITY: [&str; 10] = [
            "LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG",
            "LGLGGL", "LGGLGL",
        ];
        let g = |d: u8| (0..7).fold(0u8, |v, i| v << 1 | ((!L[d as usize] >> i) & 1));
        let mut parity = String::new();
        let mut out = String::new();
        for i in 0..6 {
            let seen = group(3 + i * 7);
            let (digit, set) = (0..10u8)
                .find_map(|d| {
                    (L[d as usize] == seen)
                        .then_some((d, 'L'))
                        .or((g(d) == seen).then_some((d, 'G')))
                })
                .unwrap();
            parity.push(set);
            out.push(char::from(b'0' + digit));
        }
        for i in 0..6 {
            let seen = !group(50 + i * 7) & 0x7f;
            let digit = L.iter().position(|p| *p == seen).unwrap();
            out.push(char::from(b'0' + digit as u8));
        }
        let lead = PARITY.iter().position(|p| *p == parity).unwrap();
        format!("{lead}{out}")
    }

    fn picture(kind: &str, text: &str, show: bool) -> GrayImage {
        let kind = KINDS.into_iter().find(|k| k.id == kind).unwrap();
        image::load_from_memory(&render(kind, text, "png", 900, show).unwrap())
            .unwrap()
            .to_luma8()
    }

    #[test]
    fn an_independent_reader_reads_the_ean_bars() {
        for (given, holds) in [
            ("400638133393", "4006381333931"),
            ("9780306406157", "9780306406157"),
        ] {
            assert_eq!(read_ean13(&picture("ean13", given, true)), holds);
        }
        assert_eq!(
            read_ean13(&picture("upca", "03600029145", false)),
            "0036000291452"
        );
    }

    #[test]
    fn every_kind_reads_back_as_itself() {
        for (kind, text) in [
            ("code128", "Filewirl-1.1 ~ ok"),
            ("code39", "FILE 42-A"),
            ("ean13", "4006381333931"),
            ("ean8", "96385074"),
            ("upca", "036000291452"),
            ("itf", "0012345678"),
            ("datamatrix", "https://filewirl.app/x?y=1"),
            ("pdf417", "Parcel 00123, shelf B"),
        ] {
            let found = decode(&picture(kind, text, true));
            assert!(
                found
                    .iter()
                    .any(|(_, t)| t == text || *t == format!("0{text}")),
                "{kind}: {found:?}"
            );
        }
    }

    #[test]
    fn unsuitable_text_is_refused() {
        let by = |id: &str| KINDS.into_iter().find(|k| k.id == id).unwrap();
        for (kind, text) in [
            ("ean13", "4006381333932"),
            ("ean13", "12ab"),
            ("ean8", "1"),
            ("itf", "123"),
            ("code39", "lower"),
            ("code128", "é"),
        ] {
            assert!(contents(by(kind), text).is_err(), "{kind} {text}");
        }
    }
}
