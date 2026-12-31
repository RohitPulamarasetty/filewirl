use crate::colour::{RgbTransfer, encoded, linear};
use crate::{Border, Cancellation, Canvas, Error, MAX_DIMENSION, decode_bytes, max_pixels};
use image::{DynamicImage, Rgba, RgbaImage};

fn bounds(input: (u32, u32), width: u32, height: u32) -> Result<(), Error> {
    let output_pixels = u64::from(width) * u64::from(height);
    let input_pixels = u64::from(input.0) * u64::from(input.1);
    if width > MAX_DIMENSION || height > MAX_DIMENSION || output_pixels > max_pixels() {
        return Err(Error::result_size(width, height));
    }
    if width == 0
        || height == 0
        || ((input_pixels + output_pixels) * 4).max(input_pixels * 8) > decode_bytes()
    {
        return Err(Error::TooLarge);
    }
    Ok(())
}
fn background(pixel: [u8; 4], colour: Option<&RgbTransfer>) -> ([f32; 3], Rgba<u8>) {
    let mut values = [pixel[0], pixel[1], pixel[2]].map(|v| linear(v as f32 / 255.));
    if let Some(c) = colour {
        values = c.background(values);
    }
    let encoded = std::array::from_fn(|i| {
        if i == 3 {
            pixel[3]
        } else {
            colour.map_or_else(|| encoded(values[i]), |c| c.encoded(i, values[i]))
        }
    });
    (values, Rgba(encoded))
}
pub(crate) fn apply(
    mut image: DynamicImage,
    canvas: Option<&Canvas>,
    border: Option<&Border>,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if let Some(canvas) = canvas {
        bounds((image.width(), image.height()), canvas.width, canvas.height)?;
        let source = image.into_rgba8();
        let (bg, fill) = background(canvas.background, colour);
        let mut output = RgbaImage::from_pixel(canvas.width, canvas.height, fill);
        let (anchor_x, anchor_y) = canvas.anchor.position();
        let x_offset = ((i64::from(canvas.width) - i64::from(source.width()))
            * i64::from(anchor_x))
        .div_euclid(2);
        let y_offset = ((i64::from(canvas.height) - i64::from(source.height()))
            * i64::from(anchor_y))
        .div_euclid(2);
        for (y, row) in output.enumerate_rows_mut() {
            cancel.check()?;
            let sy = i64::from(y) - y_offset;
            if sy < 0 || sy >= i64::from(source.height()) {
                continue;
            }
            for (x, _, target) in row {
                let sx = i64::from(x) - x_offset;
                if sx < 0 || sx >= i64::from(source.width()) {
                    continue;
                }
                let p = source.get_pixel(sx as u32, sy as u32);
                if p[3] == 255 || fill[3] == 0 {
                    *target = *p;
                    continue;
                }
                let a = p[3] as f32 / 255.;
                let bg_alpha = fill[3] as f32 / 255.;
                let out_alpha = a + bg_alpha * (1. - a);
                if out_alpha <= 0. {
                    *target = Rgba([0, 0, 0, 0]);
                    continue;
                }
                *target = Rgba(std::array::from_fn(|i| {
                    if i == 3 {
                        (out_alpha * 255.).round() as u8
                    } else {
                        let value = colour
                            .map_or_else(|| linear(p[i] as f32 / 255.), |c| c.linear(i, p[i]));
                        let mixed = (value * a + bg[i] * bg_alpha * (1. - a)) / out_alpha;
                        colour.map_or_else(|| encoded(mixed), |c| c.encoded(i, mixed))
                    }
                }));
            }
        }
        image = DynamicImage::ImageRgba8(output);
    }
    if let Some(border) = border {
        let width = image
            .width()
            .checked_add(border.width.checked_mul(2).ok_or(Error::TooLarge)?)
            .ok_or(Error::TooLarge)?;
        let height = image
            .height()
            .checked_add(border.width.checked_mul(2).ok_or(Error::TooLarge)?)
            .ok_or(Error::TooLarge)?;
        bounds((image.width(), image.height()), width, height)?;
        let source = image.into_rgba8();
        let (_, fill) = background(border.colour, colour);
        let mut output = RgbaImage::from_pixel(width, height, fill);
        for (y, row) in source.enumerate_rows() {
            cancel.check()?;
            for (x, _, pixel) in row {
                output.put_pixel(x + border.width, y + border.width, *pixel);
            }
        }
        image = DynamicImage::ImageRgba8(output);
    }
    Ok(image)
}
