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
    for row in rgba.rows_mut() {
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
    Ok(if alpha {
        DynamicImage::ImageRgba8(rgba)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(rgba).into_rgb8())
    })
}
