//! Bounded RGB ICC handling shared by image editing and previews.
use crate::Error;
use moxcms::{
    ColorProfile, DataColorSpace, ParsingOptions, ToneCurveEvaluator, TransferCharacteristics,
};

pub fn rgb_profile(bytes: &[u8]) -> Result<ColorProfile, Error> {
    if bytes.len() < 128 || bytes.len() > 4 * 1024 * 1024 {
        return Err(crate::Error::Colour);
    }
    let source = ColorProfile::new_from_slice_with_options(
        bytes,
        ParsingOptions {
            max_profile_size: 4 * 1024 * 1024,
            max_allowed_clut_size: 65536,
            max_allowed_trc_size: 4096,
        },
    )
    .map_err(|_| crate::Error::Colour)?;
    if source.cicp.is_some_and(|cicp| {
        matches!(
            cicp.transfer_characteristics,
            TransferCharacteristics::Smpte2084 | TransferCharacteristics::Hlg
        )
    }) || source.color_space != DataColorSpace::Rgb
        || source.lut_a_to_b_perceptual.is_some()
        || source.lut_a_to_b_colorimetric.is_some()
        || source.lut_a_to_b_saturation.is_some()
        || source.lut_b_to_a_perceptual.is_some()
        || source.lut_b_to_a_colorimetric.is_some()
        || source.lut_b_to_a_saturation.is_some()
    {
        return Err(crate::Error::Colour);
    }
    if source.pcs != DataColorSpace::Xyz
        || source.red_trc.is_none()
        || source.green_trc.is_none()
        || source.blue_trc.is_none()
        || !source
            .rgb_to_xyz_matrix()
            .determinant()
            .is_some_and(|v| v.is_finite() && v.abs() > 1e-10)
    {
        return Err(crate::Error::Colour);
    }
    Ok(source)
}

pub(crate) struct RgbTransfer {
    linear: [[f32; 256]; 3],
    gamma: Vec<Box<dyn ToneCurveEvaluator + Send + Sync>>,
    from_srgb: [[f64; 3]; 3],
    luminance: [f32; 3],
}
impl RgbTransfer {
    pub fn new(bytes: &[u8]) -> Result<Self, Error> {
        let source = rgb_profile(bytes)?;
        let curves = [
            source.red_trc.as_ref().unwrap(),
            source.green_trc.as_ref().unwrap(),
            source.blue_trc.as_ref().unwrap(),
        ];
        let mut linear = [[0.; 256]; 3];
        let mut gamma = Vec::with_capacity(3);
        for (channel, curve) in curves.into_iter().enumerate() {
            let forward = curve.make_linear_evaluator().map_err(|_| Error::Colour)?;
            let inverse = curve.make_gamma_evaluator().map_err(|_| Error::Colour)?;
            for (sample, value) in linear[channel].iter_mut().enumerate() {
                *value = forward.evaluate_value(sample as f32 / 255.);
                let encoded = inverse.evaluate_value(sample as f32 / 255.);
                if !value.is_finite() || !encoded.is_finite() || *value < -1e-5 || *value > 1.001 {
                    return Err(Error::Colour);
                }
            }
            if linear[channel].windows(2).any(|pair| pair[1] < pair[0]) {
                return Err(Error::Colour);
            }
            gamma.push(inverse);
        }
        let from_srgb = ColorProfile::new_srgb().transform_matrix(&source).v;
        if from_srgb.iter().flatten().any(|v| !v.is_finite()) {
            return Err(Error::Colour);
        }
        let luminance = luminance(&source)?;
        Ok(Self {
            luminance,
            linear,
            gamma,
            from_srgb,
        })
    }
    pub fn luminance(&self) -> [f32; 3] {
        self.luminance
    }
    pub fn linear(&self, channel: usize, value: u8) -> f32 {
        self.linear[channel][value as usize]
    }
    pub fn encoded(&self, channel: usize, value: f32) -> u8 {
        (self.gamma[channel].evaluate_value(value.clamp(0., 1.)) * 255.)
            .round()
            .clamp(0., 255.) as u8
    }
    pub fn background(&self, srgb_linear: [f32; 3]) -> [f32; 3] {
        self.from_srgb.map(|row| {
            row.into_iter()
                .zip(srgb_linear)
                .map(|(m, v)| m * f64::from(v))
                .sum::<f64>()
                .clamp(0., 1.) as f32
        })
    }
}

pub(crate) fn luminance(profile: &ColorProfile) -> Result<[f32; 3], Error> {
    let values = profile.rgb_to_xyz_matrix().v[1];
    let sum = values.iter().sum::<f64>();
    if !sum.is_finite() || sum <= 0. {
        return Err(Error::Colour);
    }
    Ok(values.map(|v| (v / sum) as f32))
}

pub(crate) fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
pub(crate) fn encoded(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Convert an owned 8-bit RGB image to sRGB without changing alpha.
pub fn to_srgb(
    image: image::DynamicImage,
    profile: &[u8],
    cancel: &crate::Cancellation,
) -> Result<image::DynamicImage, Error> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels == 0 || pixels * 8 > crate::MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
    }
    let source = rgb_profile(profile)?;
    let transform = source
        .create_transform_8bit(
            moxcms::Layout::Rgba,
            &ColorProfile::new_srgb(),
            moxcms::Layout::Rgba,
            moxcms::TransformOptions {
                rendering_intent: moxcms::RenderingIntent::RelativeColorimetric,
                allow_use_cicp_transfer: false,
                ..Default::default()
            },
        )
        .map_err(|_| Error::Colour)?;
    let alpha = image.color().has_alpha();
    let mut rgba = image.into_rgba8();
    let mut row = vec![0; rgba.width() as usize * 4];
    for values in rgba.as_mut().chunks_exact_mut(row.len()) {
        cancel.check()?;
        transform
            .transform(values, &mut row)
            .map_err(|_| Error::Colour)?;
        for (pixel, converted) in values
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row.as_chunks::<4>().0)
        {
            pixel[..3].copy_from_slice(&converted[..3]);
        }
    }
    rgba.set_color_space(image::metadata::Cicp::SRGB)?;
    Ok(if alpha {
        image::DynamicImage::ImageRgba8(rgba)
    } else {
        image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(rgba).into_rgb8())
    })
}
