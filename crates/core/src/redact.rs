//! Permanent hiding of chosen areas. Pixels inside an area are replaced in the
//! image itself, never covered by a layer, so the original detail is not in
//! the saved file. Embedded EXIF thumbnails are never copied to outputs.
use crate::{Cancellation, Error, MAX_DECODE_BYTES, RedactStyle, Redaction};
use image::{DynamicImage, GenericImage, GenericImageView, Rgba, Rgba32FImage};

pub(crate) fn apply(
    mut image: DynamicImage,
    areas: &[Redaction],
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if areas.is_empty() {
        return Ok(image);
    }
    let (w, h) = image.dimensions();
    if areas
        .iter()
        .any(|a| a.x >= w || a.y >= h || a.width > w - a.x || a.height > h - a.y)
    {
        return Err(Error::InvalidOptions(
            "A hidden area extends beyond the image.".into(),
        ));
    }
    for area in areas {
        cancel.check()?;
        if u64::from(area.width) * u64::from(area.height) * 16 > MAX_DECODE_BYTES {
            return Err(Error::TooLarge);
        }
        let mut region = image
            .crop_imm(area.x, area.y, area.width, area.height)
            .into_rgba32f();
        let cell = cell(area);
        match area.style {
            RedactStyle::Fill => {
                let [r, g, b] = area.colour.map(|c| f32::from(c) / 255.);
                region.pixels_mut().for_each(|p| *p = Rgba([r, g, b, 1.]));
            }
            RedactStyle::Pixelate => pixelate(&mut region, cell, cancel)?,
            RedactStyle::Blur => {
                pixelate(&mut region, cell, cancel)?;
                for _ in 0..2 {
                    smooth(&mut region, cell / 2, cancel)?;
                }
            }
        }
        let region = DynamicImage::ImageRgba32F(region).into_rgba8();
        image
            .copy_from(&region, area.x, area.y)
            .map_err(|_| Error::InvalidOutput)?;
    }
    Ok(image)
}

/// Block size: 3% to 25% of the area's shorter side, never under 4 pixels.
fn cell(area: &Redaction) -> u32 {
    let side = area.width.min(area.height) as f32;
    let fraction = 0.03 + 0.22 * f32::from(area.strength) / 100.;
    ((side * fraction).round() as u32)
        .max(4)
        .min(area.width.max(area.height))
}

/// Replaces each block with its average, discarding the detail inside it.
fn pixelate(region: &mut Rgba32FImage, cell: u32, cancel: &Cancellation) -> Result<(), Error> {
    let (w, h) = region.dimensions();
    for by in (0..h).step_by(cell as usize) {
        cancel.check()?;
        for bx in (0..w).step_by(cell as usize) {
            let (ex, ey) = ((bx + cell).min(w), (by + cell).min(h));
            let mut sum = [0f64; 4];
            for y in by..ey {
                for x in bx..ex {
                    for (s, v) in sum.iter_mut().zip(region.get_pixel(x, y).0) {
                        *s += f64::from(v);
                    }
                }
            }
            let count = f64::from((ex - bx) * (ey - by));
            let mean = Rgba(sum.map(|s| (s / count) as f32));
            for y in by..ey {
                for x in bx..ex {
                    region.put_pixel(x, y, mean);
                }
            }
        }
    }
    Ok(())
}

/// A box blur inside the area, with edges clamped to the area itself.
fn smooth(region: &mut Rgba32FImage, radius: u32, cancel: &Cancellation) -> Result<(), Error> {
    if radius == 0 {
        return Ok(());
    }
    let (w, h) = region.dimensions();
    let mut line = Vec::new();
    for horizontal in [true, false] {
        let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
        for o in 0..outer {
            cancel.check()?;
            line.clear();
            line.extend((0..inner).map(|i| {
                let (x, y) = if horizontal { (i, o) } else { (o, i) };
                region.get_pixel(x, y).0
            }));
            let r = radius as i64;
            for i in 0..inner {
                let mut sum = [0f32; 4];
                for k in -r..=r {
                    let at = (i64::from(i) + k).clamp(0, i64::from(inner) - 1) as usize;
                    for (s, v) in sum.iter_mut().zip(line[at]) {
                        *s += v;
                    }
                }
                let n = (2 * r + 1) as f32;
                let (x, y) = if horizontal { (i, o) } else { (o, i) };
                region.put_pixel(x, y, Rgba(sum.map(|s| s / n)));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, RgbImage};

    fn detailed(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([
                (x * 37 % 256) as u8,
                (y * 53 % 256) as u8,
                ((x ^ y) * 11 % 256) as u8,
            ])
        }))
    }
    fn area(style: RedactStyle) -> Redaction {
        Redaction {
            x: 10,
            y: 20,
            width: 40,
            height: 30,
            style,
            strength: 50,
            colour: [0, 0, 0],
        }
    }
    fn distinct(image: &DynamicImage, a: &Redaction) -> usize {
        let mut seen = std::collections::HashSet::new();
        for y in a.y..a.y + a.height {
            for x in a.x..a.x + a.width {
                seen.insert(image.get_pixel(x, y).0);
            }
        }
        seen.len()
    }

    #[test]
    fn areas_lose_their_detail_and_nothing_else_changes() {
        let original = detailed(80, 60);
        let cancel = Cancellation::default();
        for style in [RedactStyle::Pixelate, RedactStyle::Blur, RedactStyle::Fill] {
            let a = area(style);
            let out = apply(original.clone(), &[a], &cancel).unwrap();
            assert_eq!(
                out.color(),
                original.color(),
                "{style:?} keeps the pixel type"
            );
            assert!(distinct(&original, &a) > 1000);
            let left = distinct(&out, &a);
            match style {
                RedactStyle::Fill => assert_eq!(left, 1),
                // 40×30 at strength 50 gives 4-pixel blocks: at most 10×8 values.
                RedactStyle::Pixelate => assert!(left <= 80, "{left}"),
                RedactStyle::Blur => {}
            }
            if style != RedactStyle::Fill {
                // Mirror every 4-pixel block: same block averages, different detail.
                let mut shuffled = original.to_rgb8();
                for y in a.y..a.y + a.height {
                    for x in a.x..a.x + a.width {
                        let bx = a.x + (x - a.x) / 4 * 4;
                        let mirrored = bx + 3 - (x - bx);
                        if mirrored < a.x + a.width {
                            shuffled.put_pixel(x, y, *original.to_rgb8().get_pixel(mirrored, y));
                        }
                    }
                }
                let other = apply(DynamicImage::ImageRgb8(shuffled), &[a], &cancel).unwrap();
                assert_eq!(
                    other, out,
                    "{style:?} output must not depend on detail inside blocks"
                );
            }
            for (x, y, p) in original.pixels() {
                let inside =
                    (a.x..a.x + a.width).contains(&x) && (a.y..a.y + a.height).contains(&y);
                if !inside {
                    assert_eq!(out.get_pixel(x, y), p, "{style:?} changed ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn fill_is_opaque_and_uses_the_colour() {
        let image = DynamicImage::ImageRgba8(image::RgbaImage::new(20, 20));
        let mut a = area(RedactStyle::Fill);
        (a.x, a.y, a.width, a.height, a.colour) = (2, 2, 5, 5, [200, 10, 30]);
        let out = apply(image, &[a], &Cancellation::default()).unwrap();
        assert_eq!(out.get_pixel(4, 4).0, [200, 10, 30, 255]);
        assert_eq!(out.get_pixel(0, 0).0, [0, 0, 0, 0]);
    }

    #[test]
    fn areas_outside_the_image_are_refused() {
        let mut a = area(RedactStyle::Pixelate);
        a.width = 75;
        assert!(matches!(
            apply(detailed(80, 60), &[a], &Cancellation::default()),
            Err(Error::InvalidOptions(_))
        ));
    }
}
