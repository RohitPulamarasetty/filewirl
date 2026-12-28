//! QR codes: make them from text, and read them from pictures.
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::Error;
use image::{GrayImage, Luma};
use qrcode::{Color, EcLevel, QrCode};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub(crate) const WRITES: &[&str] = &["png", "svg"];
/// The most codes one task makes from the lines of text files.
const MAX_CODES: usize = 10_000;
/// The longest text one code carries; QR codes hold about 2,900 bytes at
/// the lowest error correction, less at higher levels.
const MAX_TEXT: usize = 2_900;

fn level(name: Option<&str>) -> Result<EcLevel, Error> {
    Ok(match name.unwrap_or("medium") {
        "low" => EcLevel::L,
        "medium" => EcLevel::M,
        "quartile" => EcLevel::Q,
        "high" => EcLevel::H,
        other => {
            return Err(Error::InvalidOptions(format!(
                "Error correction is low, medium, quartile or high, not {other}."
            )));
        }
    })
}

fn encode(text: &str, ec: EcLevel) -> Result<QrCode, Error> {
    if text.len() > MAX_TEXT {
        return Err(Error::InvalidInput(format!(
            "A QR code holds at most about {MAX_TEXT} bytes; this text has {}.",
            text.len()
        )));
    }
    QrCode::with_error_correction_level(text.as_bytes(), ec).map_err(|_| {
        Error::InvalidInput(
            "This text is too long for one QR code at this error correction. Choose low error correction or shorten it.".into(),
        )
    })
}

/// Modules with a four-module quiet zone, as `true` for dark.
fn modules(code: &QrCode) -> (usize, Vec<bool>) {
    let width = code.width();
    let quiet = 4;
    let full = width + quiet * 2;
    let colors = code.to_colors();
    let mut dark = vec![false; full * full];
    for y in 0..width {
        for x in 0..width {
            dark[(y + quiet) * full + x + quiet] = colors[y * width + x] == Color::Dark;
        }
    }
    (full, dark)
}

fn png(code: &QrCode, size: u32) -> Result<Vec<u8>, Error> {
    let (full, dark) = modules(code);
    // Whole pixels per module keep edges sharp for scanners; the white border
    // takes up the remainder, so the picture is exactly the chosen size.
    let scale = (size as usize / full).max(1);
    let drawn = full * scale;
    let side = drawn.max(size as usize);
    let margin = (side - drawn) / 2;
    let image = GrayImage::from_fn(side as u32, side as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let inside = (margin..margin + drawn).contains(&x) && (margin..margin + drawn).contains(&y);
        let black = inside && dark[(y - margin) / scale * full + (x - margin) / scale];
        Luma([if black { 0 } else { 255 }])
    });
    let mut bytes = Vec::new();
    image::DynamicImage::ImageLuma8(image).write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    Ok(bytes)
}

fn svg(code: &QrCode, size: u32) -> Vec<u8> {
    let (full, dark) = modules(code);
    let mut path = String::new();
    for y in 0..full {
        let mut x = 0;
        while x < full {
            if dark[y * full + x] {
                let start = x;
                while x < full && dark[y * full + x] {
                    x += 1;
                }
                let _ = write!(path, "M{start} {y}h{}v1h-{}z", x - start, x - start);
            } else {
                x += 1;
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 {full} {full}\" shape-rendering=\"crispEdges\"><rect width=\"{full}\" height=\"{full}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>\n"
    )
    .into_bytes()
}

fn render(code: &QrCode, to: &str, size: u32) -> Result<Vec<u8>, Error> {
    if to == "svg" {
        Ok(svg(code, size))
    } else {
        png(code, size)
    }
}

/// A file-name-safe label for a code, from the start of its text. Wi-Fi
/// codes are named after the network only, never their password.
fn label(text: &str) -> String {
    let text = match text.strip_prefix("WIFI:") {
        Some(rest) => {
            let network = rest
                .split(';')
                .find_map(|part| part.strip_prefix("S:"))
                .unwrap_or("network");
            return format!("wifi-{}", label(network));
        }
        None => text,
    };
    let mut out: String = text
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    out = out.chars().take(40).collect();
    if out.is_empty() {
        "qr-code".into()
    } else {
        out
    }
}

/// Make QR codes from `text`, or one per non-empty line of each input.
pub(crate) fn create(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let options = ctx.options();
    let to = ctx.target().unwrap_or_else(|| "png".into());
    if !WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions("QR codes save as PNG or SVG.".into()));
    }
    let size = options.size.unwrap_or(1024);
    if !(64..=8192).contains(&size) {
        return Err(Error::InvalidOptions(
            "QR code size must be 64 to 8192 pixels.".into(),
        ));
    }
    let ec = level(options.error_correction.as_deref())?;
    if let Some(text) = options.text.as_deref() {
        let text = text.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            return Err(Error::InvalidInput(
                "Type the text or link to encode.".into(),
            ));
        }
        let code = encode(text, ec)?;
        let bytes = render(&code, &to, size)?;
        let anchor = match ctx.inputs().first() {
            Some(input) => input.clone(),
            None => ctx
                .request
                .output_dir
                .clone()
                .ok_or_else(|| Error::InvalidOptions("Choose a folder for the QR code.".into()))?
                .join("qr-code"),
        };
        let name = options.name.clone().unwrap_or_else(|| label(text));
        ctx.publish(done, &bytes, &anchor, &to, Some(&name))?;
        return Ok(());
    }
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let bytes = read_bounded(input)?;
        let text = String::from_utf8(bytes).map_err(|_| {
            Error::InvalidInput(format!(
                "{} isn't UTF-8 text. Save it as UTF-8 first, or use Text encoding.",
                display_name(input)
            ))
        })?;
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            return Err(Error::InvalidInput(format!(
                "{} has no text to encode.",
                display_name(input)
            )));
        }
        if lines.len() > MAX_CODES {
            return Err(Error::InvalidInput(format!(
                "Make at most {MAX_CODES} QR codes at a time."
            )));
        }
        if lines.len() == 1 {
            let code = encode(lines[0], ec)?;
            let bytes = render(&code, &to, size)?;
            let name = ctx.name_or(format!("{} QR", stem(input)));
            ctx.publish(done, &bytes, input, &to, Some(&name))?;
            continue;
        }
        let stage = ctx.stage_directory(input)?;
        let width = lines.len().to_string().len().max(3);
        for (i, line) in lines.iter().enumerate() {
            ctx.cancel.check()?;
            ctx.step("Making QR codes", i, lines.len());
            let code = encode(line, ec).map_err(|e| match e {
                Error::InvalidInput(m) => Error::InvalidInput(format!("Line {}: {m}", i + 1)),
                other => other,
            })?;
            let bytes = render(&code, &to, size)?;
            let file = format!("{:0width$} {}.{to}", i + 1, label(line));
            std::fs::write(stage.path().join(file), bytes)?;
        }
        let folder = ctx.name_or(format!("{} QR codes", stem(input)));
        ctx.publish_directory(done, stage, input, &folder)?;
    }
    Ok(())
}

/// Read every QR code in each picture into one text report.
pub(crate) fn read(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "txt".into());
    if !["txt", "csv", "json"].contains(&to.as_str()) {
        return Err(Error::InvalidOptions(
            "Read QR codes into TXT, CSV or JSON.".into(),
        ));
    }
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let mut empty = Vec::new();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Reading QR codes", i, ctx.inputs().len());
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
        for code in codes {
            found.push((input.clone(), code));
        }
    }
    if found.is_empty() {
        if done.failures.len() == ctx.inputs().len() {
            let first = &done.failures[0];
            return Err(Error::InvalidInput(format!(
                "{}: {}",
                first.name, first.message
            )));
        }
        return Err(Error::InvalidInput(
            "No QR code was found. Try a sharper, straighter picture with the whole code in view."
                .into(),
        ));
    }
    if !empty.is_empty() {
        done.notices
            .push(format!("No QR code found in {}.", empty.join(", ")));
    }
    let bytes = match to.as_str() {
        "json" => serde_json::to_vec_pretty(
            &found
                .iter()
                .map(|(p, t)| serde_json::json!({"file": display_name(p), "text": t}))
                .collect::<Vec<_>>(),
        )
        .map_err(|_| Error::InvalidOutput)?,
        "csv" => {
            // The mark lets Excel show non-English text correctly.
            let mut writer = csv::Writer::from_writer("\u{feff}".as_bytes().to_vec());
            writer
                .write_record(["file", "text"])
                .map_err(|_| Error::InvalidOutput)?;
            for (p, t) in &found {
                writer
                    .write_record([display_name(p).as_str(), t.as_str()])
                    .map_err(|_| Error::InvalidOutput)?;
            }
            writer.into_inner().map_err(|_| Error::InvalidOutput)?
        }
        _ => {
            let mut out = String::new();
            let many = ctx.inputs().len() > 1;
            for (p, t) in &found {
                if many {
                    let _ = writeln!(out, "{}: {t}", display_name(p));
                } else {
                    let _ = writeln!(out, "{t}");
                }
            }
            out.into_bytes()
        }
    };
    let first = &ctx.inputs()[0];
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} QR text", stem(first)));
    ctx.publish(done, &bytes, first, &to, Some(&name))?;
    Ok(())
}

fn scan(path: &Path, cancel: &crate::Cancellation) -> Result<Vec<String>, Error> {
    let source = crate::codec::read_srgb(path, cancel)?;
    // See-through areas count as white, as they look on a page.
    let rgba = source.image.to_rgba8();
    let mut luma = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let grey = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
        let a = u32::from(a);
        Luma([((grey * a + 255 * (255 - a)) / 255) as u8])
    });
    // Very large photos are scanned at a size the detector handles well.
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
    let mut out = Vec::new();
    // Light codes on a dark background are found in the negative.
    for negative in [false, true] {
        if negative {
            image::imageops::invert(&mut luma);
        }
        let mut prepared = rqrr::PreparedImage::prepare(luma.clone());
        for grid in prepared.detect_grids() {
            cancel.check()?;
            if let Ok((_, text)) = grid.decode()
                && !out.contains(&text)
            {
                out.push(text);
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_through_png_and_detector() {
        let code = encode("https://filewirl.app/?q=ünïcode", EcLevel::M).unwrap();
        let bytes = png(&code, 600).unwrap();
        let image = image::load_from_memory(&bytes).unwrap().to_luma8();
        let mut prepared = rqrr::PreparedImage::prepare(image);
        let grids = prepared.detect_grids();
        assert_eq!(grids.len(), 1);
        assert_eq!(
            grids[0].decode().unwrap().1,
            "https://filewirl.app/?q=ünïcode"
        );
        let svg = String::from_utf8(svg(&code, 300)).unwrap();
        assert!(svg.starts_with("<svg") && svg.contains("<path d=\"M"));
        assert!(encode(&"x".repeat(5000), EcLevel::L).is_err());
        assert!(level(Some("extreme")).is_err());
        assert_eq!(label("https://example.com/a b"), "https-example-com-a-b");
        assert_eq!(label("WIFI:T:WPA;S:Home Net;P:secret;;"), "wifi-Home-Net");
    }
    #[test]
    fn see_through_and_light_on_dark_codes_are_read() {
        let code = encode("hello", EcLevel::M).unwrap();
        let plain = image::load_from_memory(&png(&code, 256).unwrap())
            .unwrap()
            .to_luma8();
        let dir = tempfile::tempdir().unwrap();
        let clear = image::RgbaImage::from_fn(256, 256, |x, y| {
            image::Rgba([0, 0, 0, 255 - plain.get_pixel(x, y).0[0]])
        });
        let negative =
            image::GrayImage::from_fn(256, 256, |x, y| Luma([255 - plain.get_pixel(x, y).0[0]]));
        clear.save(dir.path().join("clear.png")).unwrap();
        negative.save(dir.path().join("negative.png")).unwrap();
        for name in ["clear.png", "negative.png"] {
            let found = scan(&dir.path().join(name), &Default::default()).unwrap();
            assert_eq!(found, ["hello"], "{name}");
        }
    }
}
