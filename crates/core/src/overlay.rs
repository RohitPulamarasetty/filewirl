use crate::colour::{RgbTransfer, encoded, linear};
use crate::{Cancellation, Error, ImageWatermark, MAX_DECODE_BYTES};
use image::{DynamicImage, GenericImageView};

pub(crate) fn apply(
    base: DynamicImage,
    overlay: DynamicImage,
    settings: &ImageWatermark,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    settings.validate()?;
    let repeats = settings.layout.repeat_gap.is_some();
    let margin = if repeats { 0 } else { settings.margin };
    let inset = margin.checked_mul(2).ok_or(Error::TooLarge)?;
    let width = base.width().checked_sub(inset).filter(|v| *v > 0);
    let height = base.height().checked_sub(inset).filter(|v| *v > 0);
    let (Some(width), Some(height)) = (width, height) else {
        return Err(Error::InvalidOptions(
            "Image watermark margins leave no space. Reduce the margin.".into(),
        ));
    };
    let target_width = (u64::from(base.width()) * u64::from(settings.width_percent) / 100)
        .max(1)
        .min(u64::from(width)) as u32;
    // The turned mark, not the upright one, has to fit.
    let (sin, cos) = f64::from(settings.layout.angle).to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    let (ow, oh) = (f64::from(overlay.width()), f64::from(overlay.height()));
    let mut scale = (f64::from(target_width) / ow)
        .min(f64::from(width) / (ow * cos + oh * sin))
        .min(f64::from(height) / (ow * sin + oh * cos));
    if !settings.allow_upscale {
        scale = scale.min(1.);
    }
    let w = (f64::from(overlay.width()) * scale)
        .round()
        .max(1.)
        .min(f64::from(width)) as u32;
    let h = (f64::from(overlay.height()) * scale)
        .round()
        .max(1.)
        .min(f64::from(height)) as u32;
    if u64::from(base.width()) * u64::from(base.height()) * 8
        + (u64::from(overlay.width()) * u64::from(overlay.height()) + u64::from(w) * u64::from(h))
            * 8
        > MAX_DECODE_BYTES * 2
    {
        return Err(Error::TooLarge);
    }
    let overlay = crate::codec::resize(&overlay, w, h, None, cancel)?.into_rgba8();
    let overlay = crate::turn::turned(overlay, -f64::from(settings.layout.angle), cancel)?;
    let places = crate::turn::places(
        base.dimensions(),
        overlay.dimensions(),
        settings.anchor,
        margin,
        settings.layout.repeat_gap,
    );
    let alpha = base.color().has_alpha();
    let mut output = base.into_rgba8();
    for (left, top) in places {
        cancel.check()?;
        for (x, y, foreground) in overlay.enumerate_pixels() {
            let (x, y) = (left + i64::from(x), top + i64::from(y));
            if x < 0 || y < 0 || x >= i64::from(output.width()) || y >= i64::from(output.height()) {
                continue;
            }
            let opacity = f32::from(foreground[3]) / 255. * f32::from(settings.opacity) / 100.;
            if opacity == 0. {
                continue;
            }
            let mut rgb =
                [foreground[0], foreground[1], foreground[2]].map(|v| linear(f32::from(v) / 255.));
            if let Some(c) = colour {
                rgb = c.background(rgb);
            }
            let p = output.get_pixel_mut(x as u32, y as u32);
            let old_alpha = f32::from(p[3]) / 255.;
            let alpha = opacity + old_alpha * (1. - opacity);
            for channel in 0..3 {
                let old = colour.map_or_else(
                    || linear(f32::from(p[channel]) / 255.),
                    |c| c.linear(channel, p[channel]),
                );
                let value = (rgb[channel] * opacity + old * old_alpha * (1. - opacity)) / alpha;
                p[channel] = colour.map_or_else(|| encoded(value), |c| c.encoded(channel, value));
            }
            p[3] = (alpha * 255.).round() as u8;
        }
    }
    Ok(if alpha {
        DynamicImage::ImageRgba8(output)
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(output).into_rgb8())
    })
}
