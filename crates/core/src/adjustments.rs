use crate::colour::{RgbTransfer, encoded, linear, luminance};
use crate::{Adjustments, Cancellation, Error, MAX_DECODE_BYTES};
use image::DynamicImage;

pub(crate) fn apply(
    image: DynamicImage,
    settings: &Adjustments,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if settings.is_neutral() {
        return Ok(image);
    }
    let alpha = image.color().has_alpha();
    if u64::from(image.width()) * u64::from(image.height()) * 8 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
    }
    let weights = colour.map_or_else(
        || luminance(&moxcms::ColorProfile::new_srgb()),
        |c| Ok(c.luminance()),
    )?;
    let exposure = 2f32.powf(settings.exposure as f32 / 10.);
    let saturation = if settings.grayscale {
        0.
    } else {
        1. + settings.saturation as f32 / 100.
    };
    let contrast = 1. + settings.contrast as f32 / 100.;
    let mut rgba = image.into_rgba8();
    if settings.denoise > 0 {
        denoise(&mut rgba, settings.denoise, cancel)?;
    }
    if settings.auto_levels {
        auto_levels(&mut rgba, cancel)?;
    }
    for row in rgba.rows_mut() {
        if settings.colour_neutral() {
            break;
        }
        cancel.check()?;
        for pixel in row {
            let channels: [f32; 3] = std::array::from_fn(|i| {
                colour.map_or_else(|| linear(pixel[i] as f32 / 255.), |c| c.linear(i, pixel[i]))
                    * exposure
            });
            let y = channels
                .iter()
                .zip(weights)
                .map(|(v, w)| v * w)
                .sum::<f32>();
            for i in 0..3 {
                let value = (y + (channels[i] - y) * saturation - 0.18) * contrast + 0.18;
                pixel[i] = colour.map_or_else(|| encoded(value), |c| c.encoded(i, value));
            }
        }
    }
    if settings.sharpen > 0 {
        sharpen(&mut rgba, settings.sharpen, cancel)?;
    }
    Ok(if alpha {
        DynamicImage::ImageRgba8(rgba)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(rgba).into_rgb8())
    })
}

/// Range-weighted 3×3 (or 5×5 for strong settings) average: similar
/// neighbours are blended, edges with large differences are kept.
fn denoise(rgba: &mut image::RgbaImage, strength: u8, cancel: &Cancellation) -> Result<(), Error> {
    let (w, h) = (rgba.width() as i64, rgba.height() as i64);
    let radius: i64 = if strength > 60 { 2 } else { 1 };
    let sigma = 6. + f32::from(strength) * 0.34;
    let inv = -1. / (2. * sigma * sigma);
    let source = rgba.clone();
    let px = |x: i64, y: i64| source.get_pixel(x.clamp(0, w - 1) as u32, y.clamp(0, h - 1) as u32);
    for y in 0..h {
        cancel.check()?;
        for x in 0..w {
            let centre = px(x, y);
            let mut sum = [0f32; 3];
            let mut total = 0f32;
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let p = px(x + dx, y + dy);
                    let d: f32 = (0..3)
                        .map(|i| {
                            let v = f32::from(p[i]) - f32::from(centre[i]);
                            v * v
                        })
                        .sum::<f32>()
                        / 3.;
                    let weight = (d * inv).exp();
                    for i in 0..3 {
                        sum[i] += f32::from(p[i]) * weight;
                    }
                    total += weight;
                }
            }
            let out = rgba.get_pixel_mut(x as u32, y as u32);
            for i in 0..3 {
                out[i] = (sum[i] / total).round().clamp(0., 255.) as u8;
            }
        }
    }
    Ok(())
}

/// Maps the 0.5th–99.5th luminance percentiles to black and white with one
/// shared scale, so neutral greys stay neutral. Images that already span the
/// range are left unchanged.
fn auto_levels(rgba: &mut image::RgbaImage, cancel: &Cancellation) -> Result<(), Error> {
    let mut histogram = [0u64; 256];
    let mut count = 0u64;
    for p in rgba.pixels() {
        if p[3] == 0 {
            continue;
        }
        let y = (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]))
            .round() as usize;
        histogram[y.min(255)] += 1;
        count += 1;
    }
    if count == 0 {
        return Ok(());
    }
    let clip = (count as f64 * 0.005) as u64;
    let percentile = |from_top: bool| {
        let mut seen = 0;
        for i in 0..256 {
            let index = if from_top { 255 - i } else { i };
            seen += histogram[index];
            if seen > clip {
                return index as f32;
            }
        }
        if from_top { 255. } else { 0. }
    };
    let (low, high) = (percentile(false), percentile(true));
    if high - low < 8. || (low <= 1. && high >= 254.) {
        return Ok(());
    }
    let scale = 255. / (high - low);
    for row in rgba.rows_mut() {
        cancel.check()?;
        for p in row {
            for i in 0..3 {
                p[i] = ((f32::from(p[i]) - low) * scale).round().clamp(0., 255.) as u8;
            }
        }
    }
    Ok(())
}

/// Unsharp mask on a separable Gaussian blur. A small threshold keeps flat
/// areas and noise from being amplified.
fn sharpen(rgba: &mut image::RgbaImage, strength: u8, cancel: &Cancellation) -> Result<(), Error> {
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let sigma = 0.8 + f32::from(strength) / 100.;
    let amount = f32::from(strength) / 100. * 1.6;
    let radius = (sigma * 3.).ceil() as i64;
    let kernel: Vec<f32> = {
        let raw: Vec<f32> = (-radius..=radius)
            .map(|i| (-(i * i) as f32 / (2. * sigma * sigma)).exp())
            .collect();
        let total: f32 = raw.iter().sum();
        raw.into_iter().map(|v| v / total).collect()
    };
    let mut horizontal = vec![0f32; w * h * 3];
    for y in 0..h {
        cancel.check()?;
        for x in 0..w {
            for c in 0..3 {
                let mut acc = 0.;
                for (k, weight) in kernel.iter().enumerate() {
                    let sx = (x as i64 + k as i64 - radius).clamp(0, w as i64 - 1) as u32;
                    acc += f32::from(rgba.get_pixel(sx, y as u32)[c]) * weight;
                }
                horizontal[(y * w + x) * 3 + c] = acc;
            }
        }
    }
    for y in 0..h {
        cancel.check()?;
        for x in 0..w {
            let pixel = rgba.get_pixel_mut(x as u32, y as u32);
            for c in 0..3 {
                let mut blur = 0.;
                for (k, weight) in kernel.iter().enumerate() {
                    let sy = (y as i64 + k as i64 - radius).clamp(0, h as i64 - 1) as usize;
                    blur += horizontal[(sy * w + x) * 3 + c] * weight;
                }
                let value = f32::from(pixel[c]);
                let detail = value - blur;
                if detail.abs() > 2. {
                    pixel[c] = (value + detail * amount).round().clamp(0., 255.) as u8;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn run(image: RgbaImage, settings: Adjustments) -> RgbaImage {
        apply(
            DynamicImage::ImageRgba8(image),
            &settings,
            None,
            &Cancellation::default(),
        )
        .unwrap()
        .into_rgba8()
    }

    #[test]
    fn sharpen_increases_edge_contrast_and_keeps_flat_areas() {
        let image = RgbaImage::from_fn(20, 4, |x, _| {
            if x < 10 {
                Rgba([100, 100, 100, 255])
            } else {
                Rgba([150, 150, 150, 255])
            }
        });
        let out = run(
            image.clone(),
            Adjustments {
                sharpen: 80,
                ..Default::default()
            },
        );
        assert!(
            out.get_pixel(9, 1)[0] < 100,
            "dark side of the edge gets darker"
        );
        assert!(out.get_pixel(10, 1)[0] > 150, "bright side gets brighter");
        assert_eq!(
            out.get_pixel(1, 1),
            image.get_pixel(1, 1),
            "flat areas are unchanged"
        );
    }

    #[test]
    fn denoise_smooths_speckles_but_keeps_strong_edges() {
        let mut image = RgbaImage::from_pixel(9, 9, Rgba([120, 120, 120, 255]));
        image.put_pixel(4, 4, Rgba([132, 132, 132, 255]));
        for y in 0..9 {
            image.put_pixel(8, y, Rgba([250, 250, 250, 255]));
        }
        let out = run(
            image,
            Adjustments {
                denoise: 50,
                ..Default::default()
            },
        );
        assert!(
            out.get_pixel(4, 4)[0] < 128,
            "a speckle is pulled towards its surroundings"
        );
        assert!(out.get_pixel(8, 4)[0] > 240, "a strong edge is preserved");
    }

    #[test]
    fn auto_levels_stretches_a_flat_image_and_keeps_neutral_greys() {
        let image = RgbaImage::from_fn(10, 10, |x, _| {
            let v = 80 + (x * 10) as u8;
            Rgba([v, v, v, 255])
        });
        let out = run(
            image,
            Adjustments {
                auto_levels: true,
                ..Default::default()
            },
        );
        assert_eq!(out.get_pixel(0, 0)[0], 0);
        assert_eq!(out.get_pixel(9, 0)[0], 255);
        let p = out.get_pixel(5, 0);
        assert!(p[0] == p[1] && p[1] == p[2], "greys stay neutral");
    }

    #[test]
    fn alpha_is_untouched_and_out_of_range_settings_are_refused() {
        let image = RgbaImage::from_pixel(6, 6, Rgba([10, 200, 30, 77]));
        let out = run(
            image,
            Adjustments {
                sharpen: 100,
                denoise: 100,
                ..Default::default()
            },
        );
        assert!(out.pixels().all(|p| p[3] == 77));
        assert!(
            Adjustments {
                sharpen: 101,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
}
