use crate::colour::{RgbTransfer, encoded, linear};
use crate::{Cancellation, Error, MAX_DECODE_BYTES};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};

// Area sampling keeps only one pixel accumulator, plus the bounded output.
// Filter in the retained profile's linear RGB before converting to display sRGB.
pub(crate) fn thumbnail(
    image: &DynamicImage,
    width: u32,
    height: u32,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if image.dimensions() == (width, height) {
        return Ok(image.clone());
    }
    if width == 0
        || height == 0
        || width > image.width()
        || height > image.height()
        || u64::from(image.width()) * u64::from(image.height()) * 4
            + u64::from(width) * u64::from(height) * 8
            > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge);
    }
    let alpha = image.color().has_alpha();
    let source_width = f64::from(image.width()) / f64::from(width);
    let source_height = f64::from(image.height()) / f64::from(height);
    let transfers: [[f64; 256]; 3] = std::array::from_fn(|channel| {
        std::array::from_fn(|value| {
            colour.map_or_else(
                || f64::from(linear(value as f32 / 255.)),
                |c| f64::from(c.linear(channel, value as u8)),
            )
        })
    });
    let mut output = RgbaImage::new(width, height);
    for y in 0..height {
        cancel.check()?;
        let top = f64::from(y) * source_height;
        let bottom = f64::from(y + 1) * source_height;
        for x in 0..width {
            let left = f64::from(x) * source_width;
            let right = f64::from(x + 1) * source_width;
            let mut sum = [0f64; 4];
            for sy in top.floor() as u32..(bottom.ceil() as u32).min(image.height()) {
                cancel.check()?;
                let vertical = (bottom.min(f64::from(sy + 1)) - top.max(f64::from(sy))).max(0.);
                for sx in left.floor() as u32..(right.ceil() as u32).min(image.width()) {
                    let horizontal =
                        (right.min(f64::from(sx + 1)) - left.max(f64::from(sx))).max(0.);
                    let p = image.get_pixel(sx, sy).0;
                    let weight = horizontal * vertical * f64::from(p[3]) / 255.;
                    sum[3] += weight;
                    for channel in 0..3 {
                        sum[channel] += transfers[channel][usize::from(p[channel])] * weight;
                    }
                }
            }
            let a = (sum[3] / (source_width * source_height)).clamp(0., 1.);
            let rgb = if sum[3] < 1e-12 {
                [0; 3]
            } else {
                std::array::from_fn(|channel| {
                    let value = (sum[channel] / sum[3]) as f32;
                    colour.map_or_else(|| encoded(value), |c| c.encoded(channel, value))
                })
            };
            output.put_pixel(
                x,
                y,
                Rgba([rgb[0], rgb[1], rgb[2], (a * 255.).round() as u8]),
            );
        }
    }
    Ok(if alpha {
        DynamicImage::ImageRgba8(output)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(output).into_rgb8())
    })
}
