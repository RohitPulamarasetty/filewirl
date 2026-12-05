//! Bounded row caching for raster transforms that cannot afford a full float copy.
use crate::colour::{RgbTransfer, encoded, linear};
use crate::{Cancellation, Error, MAX_DECODE_BYTES, MAX_DIMENSION, MAX_PIXELS};
use image::{DynamicImage, GenericImageView, RgbImage, RgbaImage};
use std::collections::{HashMap, VecDeque};

type Weights = Vec<Vec<(u32, f32)>>;
fn buffer<T: Clone + Default>(length: usize) -> Result<Vec<T>, Error> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(length)
        .map_err(|_| Error::TooLarge)?;
    values.resize(length, T::default());
    Ok(values)
}
fn weights(input: u32, output: u32, cancel: &Cancellation) -> Result<Weights, Error> {
    let ratio = f64::from(input) / f64::from(output);
    let stretch = ratio.max(1.0);
    let radius = 3.0 * stretch;
    let mut result = Vec::new();
    result
        .try_reserve_exact(output as usize)
        .map_err(|_| Error::TooLarge)?;
    for pixel in 0..output {
        if pixel % 256 == 0 {
            cancel.check()?;
        }
        let centre = (f64::from(pixel) + 0.5) * ratio;
        let left = (centre - radius).floor().max(0.0) as u32;
        let right = (centre + radius).ceil().min(f64::from(input)) as u32;
        let mut taps = Vec::new();
        taps.try_reserve_exact((right - left) as usize)
            .map_err(|_| Error::TooLarge)?;
        let mut total = 0.0;
        for source in left..right {
            let distance = (f64::from(source) + 0.5 - centre) / stretch;
            let sinc = |x: f64| {
                if x.abs() < 1e-12 {
                    1.0
                } else {
                    (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
                }
            };
            let weight = if distance.abs() < 3.0 {
                sinc(distance) * sinc(distance / 3.0)
            } else {
                0.0
            };
            taps.push((source, weight as f32));
            total += weight;
        }
        if !total.is_finite() || total.abs() < 1e-12 {
            return Err(Error::InvalidOutput);
        }
        for (_, weight) in &mut taps {
            *weight = (*weight as f64 / total) as f32;
        }
        result.push(taps);
    }
    Ok(result)
}

pub(crate) fn resize(
    img: &DynamicImage,
    width: u32,
    height: u32,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    cancel.check()?;
    let pixels = u64::from(width) * u64::from(height);
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || pixels > MAX_PIXELS
    {
        return Err(Error::TooLarge);
    }
    // Account conservatively for the source, destination, filter tables, row
    // buffers and cache bookkeeping. No float allocation scales with source area.
    let fixed = (u64::from(img.width()) * u64::from(img.height()) + pixels) * 4 + 8 * 1024 * 1024;
    let available = MAX_DECODE_BYTES.checked_sub(fixed).ok_or(Error::TooLarge)?;
    let row_bytes = u64::from(width) * 16;
    let cache_limit = available.min(32 * 1024 * 1024);
    if cache_limit < row_bytes {
        return Err(Error::TooLarge);
    }
    let cache_rows = (cache_limit / row_bytes).min(u64::from(img.height())) as usize;
    let x_weights = weights(img.width(), width, cancel)?;
    let y_weights = weights(img.height(), height, cancel)?;
    let lut: [[f32; 256]; 3] = std::array::from_fn(|channel| {
        std::array::from_fn(|code| {
            colour.map_or_else(
                || linear(code as f32 / 255.0),
                |c| c.linear(channel, code as u8),
            )
        })
    });
    let alpha = img.color().has_alpha();
    let channels = if alpha { 4 } else { 3 };
    let mut output = buffer::<u8>(pixels as usize * channels)?;
    let mut accumulated = buffer::<[f32; 4]>(width as usize)?;
    let mut source_row = buffer::<[f32; 4]>(img.width() as usize)?;
    let mut cache: HashMap<u32, Vec<[f32; 4]>> = HashMap::new();
    cache.try_reserve(cache_rows).map_err(|_| Error::TooLarge)?;
    let mut fifo = VecDeque::new();
    fifo.try_reserve(cache_rows).map_err(|_| Error::TooLarge)?;
    for (y, taps) in y_weights.iter().enumerate() {
        cancel.check()?;
        accumulated.fill([0.0; 4]);
        for &(source_y, weight_y) in taps {
            cancel.check()?;
            if !cache.contains_key(&source_y) {
                for (x, linear_pixel) in source_row.iter_mut().enumerate() {
                    let pixel = img.get_pixel(x as u32, source_y).0;
                    let a = f32::from(pixel[3]) / 255.0;
                    *linear_pixel = [
                        lut[0][pixel[0] as usize] * a,
                        lut[1][pixel[1] as usize] * a,
                        lut[2][pixel[2] as usize] * a,
                        a,
                    ];
                }
                let mut row = buffer::<[f32; 4]>(width as usize)?;
                for (x, (weights, destination)) in x_weights.iter().zip(&mut row).enumerate() {
                    if x % 256 == 0 {
                        cancel.check()?;
                    }
                    for &(source_x, weight) in weights {
                        for channel in 0..4 {
                            destination[channel] += source_row[source_x as usize][channel] * weight;
                        }
                    }
                }
                while cache.len() >= cache_rows {
                    if let Some(old) = fifo.pop_front() {
                        cache.remove(&old);
                    } else {
                        return Err(Error::InvalidOutput);
                    }
                }
                cache.insert(source_y, row);
                fifo.push_back(source_y);
            }
            let row = cache.get(&source_y).ok_or(Error::InvalidOutput)?;
            for (destination, pixel) in accumulated.iter_mut().zip(row) {
                for channel in 0..4 {
                    destination[channel] += pixel[channel] * weight_y;
                }
            }
        }
        for (x, pixel) in accumulated.iter().enumerate() {
            let a = pixel[3].clamp(0.0, 1.0);
            let at = (y * width as usize + x) * channels;
            if a >= 1e-6 {
                for channel in 0..3 {
                    let value = pixel[channel] / pixel[3];
                    output[at + channel] =
                        colour.map_or_else(|| encoded(value), |c| c.encoded(channel, value));
                }
            }
            if alpha {
                output[at + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    cancel.check()?;
    if alpha {
        Ok(DynamicImage::ImageRgba8(
            RgbaImage::from_raw(width, height, output).ok_or(Error::InvalidOutput)?,
        ))
    } else {
        Ok(DynamicImage::ImageRgb8(
            RgbImage::from_raw(width, height, output).ok_or(Error::InvalidOutput)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    #[test]
    fn row_filter_agrees_with_existing_linear_alpha_resampling() {
        let source = DynamicImage::ImageRgba8(RgbaImage::from_fn(17, 11, |x, y| {
            Rgba([
                (x * 13) as u8,
                (y * 21) as u8,
                90,
                ((x * 17 + y * 13) % 256) as u8,
            ])
        }));
        for (width, height) in [(3, 2), (1, 1), (31, 21), (1, 8)] {
            let a = resize(&source, width, height, None, &Cancellation::default())
                .unwrap()
                .into_rgba8();
            let premultiplied =
                image::Rgba32FImage::from_fn(source.width(), source.height(), |x, y| {
                    let p = source.get_pixel(x, y);
                    let alpha = f32::from(p[3]) / 255.0;
                    image::Rgba([
                        linear(f32::from(p[0]) / 255.0) * alpha,
                        linear(f32::from(p[1]) / 255.0) * alpha,
                        linear(f32::from(p[2]) / 255.0) * alpha,
                        alpha,
                    ])
                });
            let reference = image::imageops::resize(
                &premultiplied,
                width,
                height,
                image::imageops::FilterType::Lanczos3,
            );
            let b = RgbaImage::from_fn(width, height, |x, y| {
                let p = reference.get_pixel(x, y);
                let alpha = p[3];
                if alpha < 1e-6 {
                    Rgba([0, 0, 0, 0])
                } else {
                    Rgba([
                        encoded(p[0] / alpha),
                        encoded(p[1] / alpha),
                        encoded(p[2] / alpha),
                        (alpha * 255.0).round() as u8,
                    ])
                }
            });
            for (a, b) in a.pixels().zip(b.pixels()) {
                assert!(a[3].abs_diff(b[3]) <= 1);
                // The generic float sampler clamps overshoot before unpremultiplication.
                // Compare colour only away from that clipping boundary; the analytic
                // transparency fixture below checks our unclipped colour contract.
                if a[3] > 5 && b[3] > 5 && a[3] < 250 && b[3] < 250 {
                    for channel in 0..3 {
                        assert!(a[channel].abs_diff(b[channel]) <= 2, "{a:?} != {b:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn hidden_red_does_not_tint_visible_blue_and_cancellation_is_checked() {
        let source = DynamicImage::ImageRgba8(RgbaImage::from_fn(16, 8, |x, _| {
            if x < 8 {
                Rgba([255, 0, 0, 0])
            } else {
                Rgba([40, 90, 170, 255])
            }
        }));
        let result = resize(&source, 5, 3, None, &Cancellation::default())
            .unwrap()
            .into_rgba8();
        for pixel in result.pixels().filter(|p| p[3] > 0) {
            for (a, b) in pixel.0[..3].iter().zip([40u8, 90, 170]) {
                assert!(a.abs_diff(b) <= 1, "unexpected visible colour {pixel:?}");
            }
        }
        let cancel = Cancellation::default();
        cancel.cancel();
        assert!(matches!(
            resize(&source, 5, 3, None, &cancel),
            Err(Error::Cancelled)
        ));
    }
}
