//! Turning pictures by any angle: straightening a photo and angled watermarks.
use crate::{Cancellation, Error, MAX_DECODE_BYTES};
use image::{DynamicImage, RgbaImage};

/// Straightens by up to 45° either way, in tenths of a degree, clockwise.
/// The result is the largest picture of the same shape with no empty corners.
pub(crate) fn straighten(
    image: DynamicImage,
    tenths: i16,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if tenths == 0 {
        return Ok(image);
    }
    let (w, h) = (image.width(), image.height());
    if u64::from(w) * u64::from(h) * 8 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
    }
    let alpha = image.color().has_alpha();
    let source = premultiplied(image.into_rgba8());
    let angle = f64::from(tenths) / 10.;
    let (nw, nh) = straightened(w, h, tenths);
    let turned = sample(&source, nw, nh, angle, cancel)?;
    let turned = straight(turned);
    Ok(if alpha {
        DynamicImage::ImageRgba8(turned)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(turned).into_rgb8())
    })
}

/// The size `straighten` gives a picture.
pub fn straightened(w: u32, h: u32, tenths: i16) -> (u32, u32) {
    if tenths == 0 {
        return (w, h);
    }
    let (sin, cos) = (f64::from(tenths) / 10.).to_radians().abs().sin_cos();
    let (fw, fh) = (f64::from(w), f64::from(h));
    let scale = (fw / (fw * cos + fh * sin)).min(fh / (fw * sin + fh * cos));
    let side = |v: f64| ((v * scale).floor() as u32).max(1);
    (side(fw), side(fh))
}

/// A whole picture turned clockwise on a transparent ground.
pub(crate) fn turned(
    image: RgbaImage,
    degrees: f64,
    cancel: &Cancellation,
) -> Result<RgbaImage, Error> {
    if degrees % 360. == 0. {
        return Ok(image);
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (w, h) = (f64::from(image.width()), f64::from(image.height()));
    let side = |v: f64| (v - 1e-6).ceil().max(1.);
    let (nw, nh) = (
        side(w * cos.abs() + h * sin.abs()),
        side(w * sin.abs() + h * cos.abs()),
    );
    if nw * nh * 32. > MAX_DECODE_BYTES as f64 {
        return Err(Error::TooLarge);
    }
    let source = premultiplied(image);
    Ok(straight(sample(
        &source, nw as u32, nh as u32, degrees, cancel,
    )?))
}

/// Colour under transparent pixels must not bleed into the edges.
fn premultiplied(mut image: RgbaImage) -> RgbaImage {
    for p in image.pixels_mut().filter(|p| p[3] < 255) {
        for i in 0..3 {
            p[i] = ((u16::from(p[i]) * u16::from(p[3]) + 127) / 255) as u8;
        }
    }
    image
}
fn straight(mut image: RgbaImage) -> RgbaImage {
    for p in image.pixels_mut().filter(|p| p[3] < 255) {
        let alpha = u16::from(p[3]).max(1);
        for i in 0..3 {
            p[i] = ((u16::from(p[i]) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
    image
}

/// Bicubic (Catmull-Rom) sampling about both centres; outside is transparent.
fn sample(
    source: &RgbaImage,
    width: u32,
    height: u32,
    degrees: f64,
    cancel: &Cancellation,
) -> Result<RgbaImage, Error> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (w, h) = (i64::from(source.width()), i64::from(source.height()));
    let (cx, cy) = (w as f64 / 2., h as f64 / 2.);
    let weights = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        [
            0.5 * (-t3 + 2. * t2 - t),
            0.5 * (3. * t3 - 5. * t2 + 2.),
            0.5 * (-3. * t3 + 4. * t2 + t),
            0.5 * (t3 - t2),
        ]
    };
    // Beyond the edge the last pixel repeats; `cover` below softens the outline.
    let pixel = |x: i64, y: i64| -> [f32; 4] {
        let p = source.get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
        p.0.map(f32::from)
    };
    let mut out = RgbaImage::new(width, height);
    for (y, row) in out.rows_mut().enumerate() {
        cancel.check()?;
        let dy = y as f64 + 0.5 - f64::from(height) / 2.;
        for (x, target) in row.enumerate() {
            let dx = x as f64 + 0.5 - f64::from(width) / 2.;
            let sx = dx * cos + dy * sin + cx - 0.5;
            let sy = -dx * sin + dy * cos + cy - 0.5;
            if sx < -1. || sy < -1. || sx > w as f64 || sy > h as f64 {
                continue;
            }
            // How much of this pixel lies on the picture.
            let cover = |v: f64, size: i64| (v + 1.).min(size as f64 - v).clamp(0., 1.);
            let cover = (cover(sx, w) * cover(sy, h)) as f32;
            let (ix, iy) = (sx.floor(), sy.floor());
            let (wx, wy) = (weights((sx - ix) as f32), weights((sy - iy) as f32));
            let mut sum = [0f32; 4];
            for (j, wy) in wy.iter().enumerate() {
                for (i, wx) in wx.iter().enumerate() {
                    let p = pixel(ix as i64 + i as i64 - 1, iy as i64 + j as i64 - 1);
                    for c in 0..4 {
                        sum[c] += p[c] * wx * wy;
                    }
                }
            }
            let alpha = sum[3].clamp(0., 255.);
            for c in 0..4 {
                target[c] = (sum[c].clamp(0., alpha) * cover).round() as u8;
            }
        }
    }
    Ok(out)
}

/// Where a mark goes: once at an anchor, or repeated in offset rows over the
/// whole picture. Positions may lie partly outside.
pub(crate) fn places(
    (width, height): (u32, u32),
    (w, h): (u32, u32),
    anchor: crate::Anchor,
    margin: u32,
    gap: Option<u16>,
) -> Vec<(i64, i64)> {
    let Some(gap) = gap else {
        let (ax, ay) = anchor.position();
        let at = |size: u32, mark: u32, side: u32| {
            i64::from(margin)
                + (i64::from(size) - 2 * i64::from(margin) - i64::from(mark)) * i64::from(side) / 2
        };
        return vec![(at(width, w, ax), at(height, h, ay))];
    };
    let (step_x, step_y) = (i64::from(w) + i64::from(gap), i64::from(h) + i64::from(gap));
    // Counting out from the middle keeps the pattern centred.
    let (mid_x, mid_y) = (
        (i64::from(width) - i64::from(w)) / 2,
        (i64::from(height) - i64::from(h)) / 2,
    );
    let rows = mid_y.max(0) / step_y + 1;
    let columns = mid_x.max(0) / step_x + 2;
    let mut places = Vec::new();
    for row in -rows..=rows {
        let shift = if row % 2 == 0 { 0 } else { step_x / 2 };
        for column in -columns..=columns {
            let (x, y) = (mid_x + column * step_x + shift, mid_y + row * step_y);
            if x < i64::from(width)
                && y < i64::from(height)
                && x + i64::from(w) > 0
                && y + i64::from(h) > 0
            {
                places.push((x, y));
            }
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn straightening_keeps_the_shape_and_leaves_no_empty_corner() {
        for (w, h) in [(400, 300), (300, 400), (500, 90), (64, 64)] {
            for tenths in [-450, -123, -5, 5, 80, 450] {
                let image =
                    DynamicImage::ImageRgba8(RgbaImage::from_pixel(w, h, Rgba([200, 90, 30, 255])));
                let out = straighten(image, tenths, &Cancellation::default()).unwrap();
                assert_eq!((out.width(), out.height()), straightened(w, h, tenths));
                let shape = f64::from(out.width()) / f64::from(out.height());
                assert!((shape / (f64::from(w) / f64::from(h)) - 1.).abs() < 0.05);
                assert!(out.width() <= w && out.height() <= h);
                for p in out.into_rgba8().pixels() {
                    assert_eq!(p.0, [200, 90, 30, 255], "{w}x{h} at {tenths}");
                }
            }
        }
    }

    #[test]
    fn a_positive_angle_turns_clockwise() {
        // A dot right of the centre moves down.
        let mut image = RgbaImage::from_pixel(201, 201, Rgba([0, 0, 0, 255]));
        for (x, y) in [(150, 100), (151, 100), (150, 101), (151, 101)] {
            image.put_pixel(x, y, Rgba([255, 255, 255, 255]));
        }
        let out = straighten(image.into(), 100, &Cancellation::default())
            .unwrap()
            .into_rgba8();
        let (x, y, _) = out.enumerate_pixels().max_by_key(|(_, _, p)| p[0]).unwrap();
        let from_centre = f64::from(y) - f64::from(out.height()) / 2.;
        assert!(
            (from_centre - 50. * 10f64.to_radians().sin()).abs() < 1.5,
            "{x},{y}"
        );
    }

    #[test]
    fn a_turned_mark_keeps_its_colour_to_the_edge() {
        let mark = RgbaImage::from_pixel(40, 20, Rgba([10, 200, 60, 255]));
        let out = turned(mark.clone(), 30., &Cancellation::default()).unwrap();
        assert!(
            out.pixels()
                .filter(|p| p[3] > 40)
                .all(|p| p[1].abs_diff(200) < 6)
        );
        let area: f64 = out.pixels().map(|p| f64::from(p[3]) / 255.).sum();
        assert!((area - 800.).abs() < 12., "{area}");
        let quarter = turned(mark.clone(), 90., &Cancellation::default()).unwrap();
        assert_eq!(quarter.dimensions(), (20, 40));
        assert_eq!(
            turned(mark.clone(), 0., &Cancellation::default()).unwrap(),
            mark
        );
    }

    #[test]
    fn repeated_marks_cover_every_quarter() {
        let places = places((400, 300), (60, 20), crate::Anchor::Center, 0, Some(20));
        for (x, y) in [(0, 0), (200, 0), (0, 150), (200, 150)] {
            assert!(
                places
                    .iter()
                    .any(|p| (x..x + 200).contains(&p.0) && (y..y + 150).contains(&p.1))
            );
        }
        assert!(places.contains(&(170, 140)), "one mark sits in the middle");
    }
}
