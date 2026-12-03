use crate::colour::{RgbTransfer, encoded, linear};
use crate::{Cancellation, Error, MAX_DECODE_BYTES, TextWatermark};
use ab_glyph::{Font, FontRef, Glyph, GlyphId, PxScale, point};
use image::DynamicImage;
const FONT: &[u8] = include_bytes!("../../../assets/fonts/filewirl-sans.ttf");

pub(crate) fn apply(
    image: DynamicImage,
    settings: Option<&TextWatermark>,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    let Some(settings) = settings else {
        return Ok(image);
    };
    settings.validate()?;
    cancel.check()?;
    if u64::from(image.width()) * u64::from(image.height()) * 12 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
    }
    let font = FontRef::try_from_slice(FONT)
        .map_err(|_| Error::InvalidOptions("The bundled watermark font is unavailable.".into()))?;
    let face = rustybuzz::Face::from_slice(FONT, 0).ok_or_else(|| {
        Error::InvalidOptions("The bundled watermark font is unavailable.".into())
    })?;
    let factor = f32::from(settings.font_size) / face.units_per_em() as f32;
    let scale = PxScale::from(
        f32::from(settings.font_size) * font.height_unscaled() / face.units_per_em() as f32,
    );
    let text = settings.text.replace("\r\n", "\n").replace('\r', "\n");
    let mut glyphs = Vec::new();
    let mut bounds: Option<(f32, f32, f32, f32)> = None;
    for (line_number, line) in text.lines().enumerate() {
        cancel.check()?;
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(line);
        buffer.guess_segment_properties();
        let shaped = rustybuzz::shape(&face, &[], buffer);
        let mut x = 0.;
        let mut y = line_number as f32 * f32::from(settings.font_size) * 1.25;
        for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            if info.glyph_id == 0 {
                return Err(Error::InvalidOptions(
                    "Some watermark characters are not covered by the included font.".into(),
                ));
            }
            let id = u16::try_from(info.glyph_id)
                .map_err(|_| Error::InvalidOptions("Invalid watermark glyph.".into()))?;
            let glyph = Glyph {
                id: GlyphId(id),
                scale,
                position: point(
                    x + position.x_offset as f32 * factor,
                    y - position.y_offset as f32 * factor,
                ),
            };
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                bounds = Some(match bounds {
                    Some((x0, y0, x1, y1)) => (
                        x0.min(b.min.x),
                        y0.min(b.min.y),
                        x1.max(b.max.x),
                        y1.max(b.max.y),
                    ),
                    None => (b.min.x, b.min.y, b.max.x, b.max.y),
                });
                glyphs.push(outline);
            }
            x += position.x_advance as f32 * factor;
            y -= position.y_advance as f32 * factor;
        }
    }
    let (min_x, min_y, max_x, max_y) =
        bounds.ok_or_else(|| Error::InvalidOptions("Watermark has no visible glyphs.".into()))?;
    let width = (max_x - min_x).ceil() as u32;
    let height = (max_y - min_y).ceil() as u32;
    let inset = settings.margin.checked_mul(2).ok_or(Error::TooLarge)?;
    if width.saturating_add(inset) > image.width() || height.saturating_add(inset) > image.height()
    {
        return Err(Error::InvalidOptions(
            "The watermark does not fit. Reduce its text size or margin.".into(),
        ));
    }
    let (anchor_x, anchor_y) = settings.anchor.position();
    let origin_x = settings.margin + (image.width() - inset - width) * anchor_x / 2;
    let origin_y = settings.margin + (image.height() - inset - height) * anchor_y / 2;
    let mut foreground = settings.colour.map(|v| linear(v as f32 / 255.));
    if let Some(c) = colour {
        foreground = c.background(foreground);
    }
    let opacity = f32::from(settings.opacity) / 100.;
    let alpha = image.color().has_alpha();
    let mut rgba = image.into_rgba8();
    let mut mask = vec![0_u8; width as usize * height as usize];
    for glyph in glyphs {
        cancel.check()?;
        let b = glyph.px_bounds();
        let left = (origin_x as f32 + b.min.x - min_x).round() as u32;
        let top = (origin_y as f32 + b.min.y - min_y).round() as u32;
        glyph.draw(|x, y, coverage| {
            let x = left + x;
            let y = top + y;
            if coverage <= 0. || x >= origin_x + width || y >= origin_y + height {
                return;
            }
            let index = (y - origin_y) as usize * width as usize + (x - origin_x) as usize;
            let coverage = (coverage.clamp(0., 1.) * 255.).round() as u8;
            mask[index] = mask[index].max(coverage);
        });
    }
    for y in 0..height {
        cancel.check()?;
        for x in 0..width {
            let coverage = mask[y as usize * width as usize + x as usize];
            if coverage == 0 {
                continue;
            }
            let p = rgba.get_pixel_mut(origin_x + x, origin_y + y);
            let foreground_alpha = f32::from(coverage) / 255. * opacity;
            let source_alpha = p[3] as f32 / 255.;
            let out_alpha = foreground_alpha + source_alpha * (1. - foreground_alpha);
            for channel in 0..3 {
                let old = colour.map_or_else(
                    || linear(p[channel] as f32 / 255.),
                    |c| c.linear(channel, p[channel]),
                );
                let value = (foreground[channel] * foreground_alpha
                    + old * source_alpha * (1. - foreground_alpha))
                    / out_alpha;
                p[channel] = colour.map_or_else(|| encoded(value), |c| c.encoded(channel, value));
            }
            p[3] = (out_alpha * 255.).round() as u8;
        }
    }
    Ok(if alpha {
        DynamicImage::ImageRgba8(rgba)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(rgba).into_rgb8())
    })
}
