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
    let part = |v: i16| f32::from(v) / 100.;
    let vibrance = if settings.grayscale {
        0.
    } else {
        part(settings.vibrance)
    };
    let balance = balance(part(settings.temperature), part(settings.tint), weights);
    let (highlights, shadows) = (part(settings.highlights), part(settings.shadows));
    let sepia = f32::from(settings.sepia) / 100.;
    let brown = toned([1., 0.83, 0.63].map(linear), weights);
    let mut rgba = image.into_rgba8();
    if settings.denoise > 0 {
        denoise(&mut rgba, settings.denoise, cancel)?;
    }
    if settings.auto_levels {
        auto_levels(&mut rgba, cancel)?;
    }
    // Only 256 values can come in, so each is made linear once.
    let light_in: [[f32; 256]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|v| {
            let v = v as u8;
            colour.map_or_else(|| linear(f32::from(v) / 255.), |c| c.linear(i, v))
                * exposure
                * balance[i]
        })
    });
    // Without colour the three channels come out the same.
    let one_grey = colour.is_none() && saturation == 0. && sepia == 0.;
    for row in rgba.rows_mut() {
        if settings.colour_neutral() {
            break;
        }
        cancel.check()?;
        for pixel in row {
            let channels: [f32; 3] = std::array::from_fn(|i| light_in[i][usize::from(pixel[i])]);
            let mut y = light(channels, weights);
            let mut channels = channels;
            if highlights != 0. || shadows != 0. {
                let gain = tone_gain(y, highlights, shadows);
                channels = channels.map(|v| v * gain);
                y *= gain;
            }
            if one_grey {
                let value = encoded((y - 0.18) * contrast + 0.18);
                pixel.0[..3].fill(value);
                continue;
            }
            let mut saturation = saturation;
            if vibrance != 0. {
                let most = channels.iter().copied().fold(0f32, f32::max);
                let least = channels.iter().copied().fold(f32::MAX, f32::min);
                let strength = if most > 0. { 1. - least / most } else { 0. };
                saturation *= 1. + vibrance * (1. - strength.clamp(0., 1.));
            }
            for i in 0..3 {
                let mut value = y + (channels[i] - y) * saturation;
                value += (y * brown[i] - value) * sepia;
                let value = (value - 0.18) * contrast + 0.18;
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

fn light(rgb: [f32; 3], weights: [f32; 3]) -> f32 {
    rgb.iter().zip(weights).map(|(v, w)| v * w).sum()
}

/// A colour scaled so that toning with it keeps the brightness.
fn toned(rgb: [f32; 3], weights: [f32; 3]) -> [f32; 3] {
    let y = light(rgb, weights);
    rgb.map(|v| v / y)
}

/// Channel gains for white balance; a neutral grey keeps its brightness.
fn balance(temperature: f32, tint: f32, weights: [f32; 3]) -> [f32; 3] {
    toned(
        [
            2f32.powf(0.45 * temperature),
            2f32.powf(-0.3 * tint),
            2f32.powf(-0.6 * temperature),
        ],
        weights,
    )
}

/// Up to 1½ stops for the dark parts and one stop for the light parts, fading
/// out towards the middle. Steps in tone never reverse, and black stays black.
fn tone_gain(y: f32, highlights: f32, shadows: f32) -> f32 {
    let seen = y.clamp(0., 1.).powf(1. / 2.2);
    let fade = |from: f32, to: f32| {
        let t = ((seen - from) / (to - from)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    2f32.powf(1.5 * shadows * (1. - fade(0., 0.6)) + highlights * fade(0.4, 1.))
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

    /// Neighbouring greys from black to white.
    fn ramp() -> RgbaImage {
        RgbaImage::from_fn(256, 1, |x, _| Rgba([x as u8, x as u8, x as u8, 255]))
    }

    #[test]
    fn white_balance_moves_colour_and_keeps_brightness() {
        let grey = RgbaImage::from_pixel(2, 2, Rgba([128, 128, 128, 255]));
        let at = |temperature, tint| {
            let settings = Adjustments {
                temperature,
                tint,
                ..Default::default()
            };
            run(grey.clone(), settings).get_pixel(0, 0).0
        };
        let (warm, cool) = (at(60, 0), at(-60, 0));
        assert!(warm[0] > 135 && warm[2] < 115, "{warm:?}");
        assert!(cool[0] < 120 && cool[2] > 140, "{cool:?}");
        let (pink, green) = (at(0, 60), at(0, -60));
        assert!(pink[1] < pink[0] && pink[1] < pink[2], "{pink:?}");
        assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
        for colour in [warm, cool, pink, green] {
            let rgb: [f32; 3] = std::array::from_fn(|i| linear(f32::from(colour[i]) / 255.));
            let y = light(rgb, [0.2126, 0.7152, 0.0722]);
            assert!((y - linear(128. / 255.)).abs() < 0.006, "{colour:?} {y}");
        }
    }

    #[test]
    fn highlights_and_shadows_act_on_their_own_end_without_reversing_tones() {
        for (highlights, shadows) in [(0, 100), (0, -100), (100, 0), (-100, 0), (-100, 100)] {
            let settings = Adjustments {
                highlights,
                shadows,
                ..Default::default()
            };
            let out = run(ramp(), settings);
            let v = |x: u32| i32::from(out.get_pixel(x, 0)[0]);
            assert_eq!(v(0), 0);
            for x in 1..256 {
                assert!(v(x) >= v(x - 1), "{highlights}/{shadows} reverses at {x}");
            }
            assert_eq!((v(40) - 40).signum(), i32::from(shadows.signum()));
            assert_eq!((v(215) - 215).signum(), i32::from(highlights.signum()));
        }
    }

    #[test]
    fn vibrance_lifts_dull_colours_more_than_strong_ones() {
        let spread = |c: [u8; 4], vibrance| {
            let settings = Adjustments {
                vibrance,
                ..Default::default()
            };
            let p = run(RgbaImage::from_pixel(1, 1, Rgba(c)), settings);
            let p = p.get_pixel(0, 0);
            i32::from(p[0]) - i32::from(p[2])
        };
        let (dull, strong) = ([140, 120, 110, 255], [200, 60, 20, 255]);
        let gained = |c| f64::from(spread(c, 80)) / f64::from(spread(c, 0));
        assert!(gained(dull) > 1.3 && gained(strong) < gained(dull) - 0.2);
        assert!(spread(dull, -100) < spread(dull, 0));
    }

    #[test]
    fn sepia_browns_a_picture_and_keeps_white_light() {
        let settings = Adjustments {
            sepia: 100,
            ..Default::default()
        };
        let out = run(ramp(), settings);
        let p = out.get_pixel(128, 0);
        assert!(p[0] > p[1] && p[1] > p[2], "{p:?}");
        assert!(out.get_pixel(255, 0)[1] > 240);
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
