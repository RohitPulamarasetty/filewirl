//! Bounded RGB ICC handling shared by image editing and previews.
use crate::Error;
use image::{DynamicImage, RgbImage, RgbaImage};
use moxcms::{
    CicpColorPrimaries, CicpProfile, ColorProfile, DataColorSpace, Layout, MatrixCoefficients,
    ParsingOptions, ToneCurveEvaluator, ToneReprCurve, TransferCharacteristics, TransformExecutor,
};
use std::sync::Arc;

/// Real profiles for printers and scanners reach a few megabytes.
const MAX_PROFILE_BYTES: usize = 16 * 1024 * 1024;

fn parse(bytes: &[u8]) -> Result<ColorProfile, Error> {
    if bytes.len() < 128 || bytes.len() > MAX_PROFILE_BYTES {
        return Err(Error::Colour);
    }
    let mut profile = ColorProfile::new_from_slice_with_options(
        bytes,
        ParsingOptions {
            max_profile_size: MAX_PROFILE_BYTES,
            ..Default::default()
        },
    )
    .map_err(|_| Error::Colour)?;
    // A curve given as one number is a plain gamma. moxcms's short cut for that
    // kind returns a huge negative value for black with gammas under 2.2, such
    // as ProPhoto's 1.8; written as a formula the same curve is exact.
    for curve in [
        &mut profile.red_trc,
        &mut profile.green_trc,
        &mut profile.blue_trc,
        &mut profile.gray_trc,
    ] {
        if let Some(ToneReprCurve::Lut(values)) = curve
            && let [gamma] = values[..]
        {
            *curve = Some(ToneReprCurve::Parametric(vec![f32::from(gamma) / 256.]));
        }
    }
    Ok(profile)
}

/// Whether an unused profile was at least made for this kind of picture: print
/// inks are converted with theirs while the picture is read.
pub(crate) fn fits(icc: &[u8], print: bool) -> bool {
    print && parse(icc).is_ok_and(|p| p.color_space == DataColorSpace::Cmyk)
}

/// An RGB profile made of a matrix and three curves, the kind the editing
/// steps can work in directly.
pub fn rgb_profile(bytes: &[u8]) -> Result<ColorProfile, Error> {
    let source = parse(bytes)?;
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
pub(crate) fn to_srgb(
    image: image::DynamicImage,
    profile: &[u8],
    cancel: &crate::Cancellation,
) -> Result<image::DynamicImage, Error> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels == 0 || pixels * 8 > crate::decode_bytes() {
        return Err(Error::TooLarge);
    }
    let source = parse(profile)?;
    let transform = to_screen(&source, Layout::Rgba, Layout::Rgba)?;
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

/// What a picture's numbers mean, decided once from its file. A profile that
/// is damaged or describes another kind of picture is ignored, as every viewer
/// does, rather than keeping the picture from being used.
pub(crate) enum SourceColour {
    /// Ordinary screen colour (sRGB), stated or assumed.
    Screen,
    /// An RGB profile the editing steps can work in.
    Matrix(Vec<u8>),
    /// An RGB profile made of tables. It can be carried into the result as it
    /// is; any edit converts the picture to sRGB first.
    Table(Vec<u8>),
    /// A greyscale profile, converted while the picture is read.
    Grey(Box<ColorProfile>),
    /// High dynamic range, fitted to a standard screen while it is read.
    Hdr { hlg: bool, primaries: u8 },
}
impl SourceColour {
    pub fn from_icc(icc: Option<Vec<u8>>) -> Self {
        let Some(bytes) = icc else {
            return Self::Screen;
        };
        let Ok(profile) = parse(&bytes) else {
            return Self::Screen;
        };
        if let Some(cicp) = profile.cicp
            && let Some(hlg) = high_range(cicp.transfer_characteristics as u8)
        {
            return Self::Hdr {
                hlg,
                primaries: cicp.color_primaries as u8,
            };
        }
        match profile.color_space {
            DataColorSpace::Rgb if RgbTransfer::new(&bytes).is_ok() => Self::Matrix(bytes),
            // Without tables the profile is a matrix that can't work.
            DataColorSpace::Rgb
                if (profile.lut_a_to_b_perceptual.is_some()
                    || profile.lut_a_to_b_colorimetric.is_some()
                    || profile.lut_a_to_b_saturation.is_some())
                    && to_screen(&profile, Layout::Rgba, Layout::Rgba).is_ok() =>
            {
                Self::Table(bytes)
            }
            DataColorSpace::Gray if to_screen(&profile, Layout::Gray, Layout::Rgb).is_ok() => {
                Self::Grey(Box::new(profile))
            }
            _ => Self::Screen,
        }
    }
    /// Colour named by the numbers video and newer picture formats share
    /// (ITU-T H.273), read as browsers read them for still pictures.
    pub fn from_cicp(primaries: u8, transfer: u8) -> Self {
        if let Some(hlg) = high_range(transfer) {
            return Self::Hdr { hlg, primaries };
        }
        // Camera curves are shown with the sRGB curve.
        let transfer = if matches!(transfer, 4 | 5 | 8) {
            transfer
        } else {
            13
        };
        let profile = match (primaries, transfer) {
            (0..=3, 13) => return Self::Screen,
            (12, 13) => ColorProfile::new_display_p3(),
            _ => {
                let (Ok(primaries), Ok(transfer)) = (
                    CicpColorPrimaries::try_from(if primaries < 4 { 1 } else { primaries }),
                    TransferCharacteristics::try_from(transfer),
                ) else {
                    return Self::Screen;
                };
                ColorProfile::new_from_cicp(CicpProfile {
                    color_primaries: primaries,
                    transfer_characteristics: transfer,
                    matrix_coefficients: MatrixCoefficients::Identity,
                    full_range: true,
                })
            }
        };
        Self::from_icc(profile.encode().ok())
    }
    /// Colour from a PNG's gamma and primaries, in hundred-thousandths.
    pub fn from_gamma(gamma: u32, primaries: Option<[u32; 8]>) -> Self {
        const SRGB: [u32; 8] = [31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000];
        let usual = |v: &[u32; 8]| v.iter().zip(SRGB).all(|(a, b)| a.abs_diff(b) <= 200);
        let primaries = primaries.filter(|v| !usual(v));
        // Values outside this range come from faulty writers.
        if !(10_000..=500_000).contains(&gamma)
            || (gamma.abs_diff(45_455) <= 500 && primaries.is_none())
        {
            return Self::Screen;
        }
        let mut profile = ColorProfile::new_srgb();
        profile.cicp = None;
        profile.description = None;
        if let Some(v) = primaries {
            let at = |n: usize| moxcms::Chromaticity {
                x: v[n] as f32 / 100_000.,
                y: v[n + 1] as f32 / 100_000.,
            };
            if [1, 3, 5, 7].iter().any(|n| v[*n] == 0) {
                return Self::Screen;
            }
            profile.update_rgb_colorimetry(
                at(0).to_xyyb(),
                moxcms::ColorPrimaries {
                    red: at(2),
                    green: at(4),
                    blue: at(6),
                },
            );
        }
        let curve = moxcms::curve_from_gamma(100_000. / gamma as f32);
        profile.red_trc = Some(curve.clone());
        profile.green_trc = Some(curve.clone());
        profile.blue_trc = Some(curve);
        Self::from_icc(profile.encode().ok())
    }
    /// The profile that still describes the picture once it has been read.
    pub fn icc(&self) -> Option<&[u8]> {
        match self {
            Self::Matrix(icc) | Self::Table(icc) => Some(icc),
            _ => None,
        }
    }
    pub fn is_tagged(&self) -> bool {
        !matches!(self, Self::Screen)
    }
    /// Turns decoded pixels into 8-bit ones that [`Self::icc`] describes.
    pub fn settle(
        &self,
        image: DynamicImage,
        cancel: &crate::Cancellation,
    ) -> Result<DynamicImage, Error> {
        match self {
            Self::Hdr { hlg, primaries } => fit_high_range(&image, *hlg, *primaries, cancel),
            Self::Grey(profile) => grey_to_screen(eight_bits(image), profile, cancel),
            // An RGB profile says nothing about a single grey channel.
            Self::Matrix(_) | Self::Table(_) => Ok(match eight_bits(image) {
                DynamicImage::ImageLuma8(v) => {
                    DynamicImage::ImageRgb8(DynamicImage::ImageLuma8(v).into_rgb8())
                }
                DynamicImage::ImageLumaA8(v) => {
                    DynamicImage::ImageRgba8(DynamicImage::ImageLumaA8(v).into_rgba8())
                }
                other => other,
            }),
            Self::Screen => Ok(eight_bits(image)),
        }
    }
}

/// Whether a transfer number is HLG (`true`) or PQ (`false`), the two HDR ones.
fn high_range(transfer: u8) -> Option<bool> {
    match transfer {
        16 => Some(false),
        18 => Some(true),
        _ => None,
    }
}

/// 8 bits per colour, keeping the channels.
pub(crate) fn eight_bits(image: DynamicImage) -> DynamicImage {
    use image::ColorType;
    match image.color() {
        ColorType::L16 => DynamicImage::ImageLuma8(image.into_luma8()),
        ColorType::La16 => DynamicImage::ImageLumaA8(image.into_luma_alpha8()),
        ColorType::Rgb16 | ColorType::Rgb32F => DynamicImage::ImageRgb8(image.into_rgb8()),
        ColorType::Rgba16 | ColorType::Rgba32F => DynamicImage::ImageRgba8(image.into_rgba8()),
        _ => image,
    }
}

fn to_screen(
    source: &ColorProfile,
    from: Layout,
    to: Layout,
) -> Result<Arc<dyn TransformExecutor<u8> + Send + Sync>, Error> {
    // A profile need not hold a table for every intent. The ICC rules name the
    // perceptual one as the table to use then, which moxcms leaves to us.
    [
        moxcms::RenderingIntent::RelativeColorimetric,
        moxcms::RenderingIntent::Perceptual,
        moxcms::RenderingIntent::Saturation,
    ]
    .into_iter()
    .find_map(|rendering_intent| {
        source
            .create_transform_8bit(
                from,
                &ColorProfile::new_srgb(),
                to,
                moxcms::TransformOptions {
                    rendering_intent,
                    allow_use_cicp_transfer: false,
                    ..Default::default()
                },
            )
            .ok()
    })
    .ok_or(Error::Colour)
}

fn grey_to_screen(
    image: DynamicImage,
    profile: &ColorProfile,
    cancel: &crate::Cancellation,
) -> Result<DynamicImage, Error> {
    // Every grey maps to a grey, so 256 answers cover the whole picture.
    let greys: Vec<u8> = (0..=255).collect();
    let mut rgb = vec![0; 256 * 3];
    to_screen(profile, Layout::Gray, Layout::Rgb)?
        .transform(&greys, &mut rgb)
        .map_err(|_| Error::Colour)?;
    let map: Vec<u8> = rgb.as_chunks::<3>().0.iter().map(|p| p[1]).collect();
    cancel.check()?;
    let grey = |v: &mut u8| *v = map[usize::from(*v)];
    Ok(match image {
        DynamicImage::ImageLuma8(mut v) => {
            v.as_mut().iter_mut().for_each(grey);
            DynamicImage::ImageLuma8(v)
        }
        DynamicImage::ImageLumaA8(mut v) => {
            v.pixels_mut().for_each(|p| grey(&mut p.0[0]));
            DynamicImage::ImageLumaA8(v)
        }
        // Some decoders spread grey over three channels. A picture with real
        // colour was never described by a greyscale profile.
        DynamicImage::ImageRgb8(mut v) if v.pixels().all(|p| p[0] == p[1] && p[1] == p[2]) => {
            v.as_mut().iter_mut().for_each(grey);
            DynamicImage::ImageRgb8(v)
        }
        DynamicImage::ImageRgba8(mut v) if v.pixels().all(|p| p[0] == p[1] && p[1] == p[2]) => {
            v.pixels_mut()
                .for_each(|p| p.0[..3].iter_mut().for_each(grey));
            DynamicImage::ImageRgba8(v)
        }
        other => other,
    })
}

/// Print colours to sRGB. `inks` holds cyan, magenta, yellow and black for each
/// pixel, 255 being full ink. Without a usable profile the inks are simply
/// subtracted from white, as browsers do.
pub(crate) fn inks_to_screen(inks: &[u8], profile: Option<&[u8]>) -> Result<Vec<u8>, Error> {
    let pixels = inks.len() / 4;
    let transform = profile
        .and_then(|bytes| parse(bytes).ok())
        .filter(|p| p.color_space == DataColorSpace::Cmyk)
        .and_then(|p| to_screen(&p, Layout::Rgba, Layout::Rgb).ok());
    let mut rgb = vec![0; pixels * 3];
    if let Some(transform) = transform {
        const RUN: usize = 1 << 16;
        for (from, to) in inks.chunks(RUN * 4).zip(rgb.chunks_mut(RUN * 3)) {
            transform.transform(from, to).map_err(|_| Error::Colour)?;
        }
        return Ok(rgb);
    }
    for (ink, out) in inks
        .as_chunks::<4>()
        .0
        .iter()
        .zip(rgb.as_chunks_mut::<3>().0)
    {
        let light = 255 - u32::from(ink[3]);
        *out = std::array::from_fn(|i| (((255 - u32::from(ink[i])) * light + 127) / 255) as u8);
    }
    Ok(rgb)
}

/// CIE Lab under D50, as TIFF stores it, to sRGB. `a` and `b` are signed.
pub(crate) fn lab_to_screen(l: f32, a: f32, b: f32) -> [u8; 3] {
    let y = (l + 16.) / 116.;
    let inverse = |t: f32| {
        if t > 6. / 29. {
            t * t * t
        } else {
            (t - 16. / 116.) * 3. * (6f32 / 29.).powi(2)
        }
    };
    let xyz = [
        0.9642 * inverse(y + a / 500.),
        inverse(y),
        0.8249 * inverse(y - b / 200.),
    ];
    // XYZ under D50 to linear sRGB, Bradford adapted.
    [
        [3.133_856, -1.616_867, -0.490_615],
        [-0.978_768, 1.916_142, 0.033_454],
        [0.071_945, -0.228_991, 1.405_243],
    ]
    .map(|row: [f32; 3]| encoded(row.iter().zip(xyz).map(|(m, v)| m * v).sum()))
}

/// Luminance of ordinary white in an HDR picture, in candelas per square metre
/// (ITU-R BT.2408).
const HDR_WHITE: f32 = 203.;
/// The brightest level kept apart from white, the usual mastering peak.
const HDR_PEAK: f32 = 1000. / HDR_WHITE;

/// Fits an HDR picture to a standard screen: ordinary white stays white, tones
/// up to it keep their place and brighter ones are gathered just below it.
fn fit_high_range(
    image: &DynamicImage,
    hlg: bool,
    primaries: u8,
    cancel: &crate::Cancellation,
) -> Result<DynamicImage, Error> {
    let (width, height) = (image.width(), image.height());
    if u64::from(width) * u64::from(height) * 16 > crate::decode_bytes() * 2 {
        return Err(Error::TooLarge);
    }
    let curve: Vec<f32> = (0..=u16::MAX)
        .map(|v| {
            let v = f32::from(v) / 65535.;
            if hlg { hlg_scene(v) } else { pq_light(v) }
        })
        .collect();
    let named = |primaries| {
        CicpColorPrimaries::try_from(primaries)
            .ok()
            .map(|color_primaries| {
                ColorProfile::new_from_cicp(CicpProfile {
                    color_primaries,
                    transfer_characteristics: TransferCharacteristics::Linear,
                    matrix_coefficients: MatrixCoefficients::Identity,
                    full_range: true,
                })
            })
    };
    // HDR without stated primaries is BT.2020, the only set in use for it.
    let source = named(if primaries < 4 && primaries != 1 {
        9
    } else {
        primaries
    })
    .ok_or(Error::Colour)?;
    let matrix = source.transform_matrix(&ColorProfile::new_srgb()).v;
    let light = luminance(&source)?;
    const KNEE: f32 = 0.75;
    let slope = (HDR_PEAK - KNEE) / (1. - KNEE);
    let fit = |p: [u16; 3]| -> [u8; 3] {
        let mut v = p.map(|c| curve[usize::from(c)]);
        if hlg {
            // The display's own curve for a 1000 cd/m² screen.
            let y: f32 = v.iter().zip(light).map(|(a, b)| a * b).sum();
            let gain = HDR_PEAK * y.max(1e-6).powf(0.2);
            v = v.map(|c| c * gain);
        }
        let mut rgb = matrix.map(|row| {
            row.iter()
                .zip(v)
                .map(|(m, c)| *m as f32 * c)
                .sum::<f32>()
                .max(0.)
        });
        let top = rgb[0].max(rgb[1]).max(rgb[2]);
        if top > KNEE {
            let over = ((top - KNEE) / (HDR_PEAK - KNEE)).min(1.);
            let fitted = KNEE + (1. - KNEE) * (1. - (1. - over).powf(slope));
            rgb = rgb.map(|c| c * fitted / top);
        }
        rgb.map(encoded)
    };
    if image.color().has_alpha() {
        let source = image.to_rgba16();
        let mut out = RgbaImage::new(width, height);
        for (from, to) in source.rows().zip(out.rows_mut()) {
            cancel.check()?;
            for (p, q) in from.zip(to) {
                let [r, g, b] = fit([p[0], p[1], p[2]]);
                q.0 = [r, g, b, (u32::from(p[3]) * 255 / 65535) as u8];
            }
        }
        return Ok(DynamicImage::ImageRgba8(out));
    }
    let source = image.to_rgb16();
    let mut out = RgbImage::new(width, height);
    for (from, to) in source.rows().zip(out.rows_mut()) {
        cancel.check()?;
        for (p, q) in from.zip(to) {
            q.0 = fit(p.0);
        }
    }
    Ok(DynamicImage::ImageRgb8(out))
}
/// PQ (SMPTE ST 2084) signal to light, with ordinary white at 1.
fn pq_light(v: f32) -> f32 {
    let p = v.powf(1. / 78.84375);
    let light = ((p - 0.8359375).max(0.) / (18.851_563 - 18.6875 * p)).powf(1. / 0.159_301_76);
    light * 10_000. / HDR_WHITE
}
/// HLG (ARIB STD-B67) signal to scene light from 0 to 1.
fn hlg_scene(v: f32) -> f32 {
    if v <= 0.5 {
        v * v / 3.
    } else {
        (((v - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use image::{GrayAlphaImage, GrayImage, Luma, LumaA, Rgb};

    fn none() -> crate::Cancellation {
        crate::Cancellation::default()
    }

    #[test]
    fn a_profile_with_one_gamma_number_is_used() {
        for gamma in [1.0f32, 1.4, 1.8, 2.0, 2.2, 2.6] {
            let mut profile = ColorProfile::new_pro_photo_rgb();
            profile.cicp = None;
            let curve = ToneReprCurve::Lut(vec![(gamma * 256.).round() as u16]);
            profile.red_trc = Some(curve.clone());
            profile.green_trc = Some(curve.clone());
            profile.blue_trc = Some(curve);
            let icc = profile.encode().unwrap();
            let source = SourceColour::from_icc(Some(icc.clone()));
            assert!(matches!(source, SourceColour::Matrix(_)), "{gamma}");
            let picture = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                2,
                1,
                Rgb([128, 128, 128]),
            ));
            let grey = to_srgb(picture, &icc, &none()).unwrap().into_rgb8()[(0, 0)][1];
            let expected = encoded((128f32 / 255.).powf((gamma * 256.).round() / 256.));
            assert!(
                grey.abs_diff(expected) <= 1,
                "{gamma}: {grey}, not {expected}"
            );
        }
    }

    #[test]
    fn a_damaged_or_foreign_profile_leaves_the_picture_usable() {
        let mut broken = ColorProfile::new_display_p3().encode().unwrap();
        broken.truncate(200);
        for icc in [vec![], vec![1; 40], vec![7; 4000], broken] {
            assert!(matches!(
                SourceColour::from_icc(Some(icc)),
                SourceColour::Screen
            ));
        }
    }

    /// A scanner profile that holds only the perceptual table (made by
    /// `scripts/check-picture-variants.py`; Adobe RGB colours).
    #[test]
    fn a_table_profile_with_one_table_is_converted() {
        let icc = include_bytes!("../tests/fixtures/table.icc").to_vec();
        let colour = SourceColour::from_icc(Some(icc));
        assert!(matches!(colour, SourceColour::Table(_)));
        let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(2, 2, Rgb([200, 40, 40])));
        let shown = to_srgb(image, colour.icc().unwrap(), &none())
            .unwrap()
            .into_rgb8();
        // LittleCMS gives 233, 37, 36.
        for (actual, expected) in shown.get_pixel(1, 1).0.into_iter().zip([233u8, 37, 36]) {
            assert!(
                actual.abs_diff(expected) <= 2,
                "{:?}",
                shown.get_pixel(1, 1)
            );
        }
    }

    #[test]
    fn grey_profiles_are_converted_in_every_layout_a_decoder_uses() {
        let icc = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
        let colour = SourceColour::from_icc(Some(icc));
        assert!(matches!(colour, SourceColour::Grey(_)));
        assert!(colour.icc().is_none());
        // Linear 128 is sRGB 188.
        let near = |v: u8| assert!(v.abs_diff(188) <= 1, "{v}");
        let read = |image| colour.settle(image, &none()).unwrap();
        near(read(GrayImage::from_pixel(2, 2, Luma([128])).into()).into_luma8()[(0, 0)][0]);
        let clear = read(GrayAlphaImage::from_pixel(2, 2, LumaA([128, 9])).into());
        near(clear.to_luma_alpha8()[(0, 0)][0]);
        assert_eq!(clear.to_luma_alpha8()[(0, 0)][1], 9);
        near(read(RgbImage::from_pixel(2, 2, Rgb([128; 3])).into()).into_rgb8()[(0, 0)][2]);
        let coloured = RgbImage::from_pixel(2, 2, Rgb([128, 10, 10]));
        assert_eq!(read(coloured.clone().into()).into_rgb8(), coloured);
    }

    #[test]
    fn png_gamma_is_honoured_and_the_usual_values_mean_srgb() {
        for gamma in [45_454, 45_455, 45_456, 45_000, 0, 1] {
            assert!(
                !SourceColour::from_gamma(gamma, None).is_tagged(),
                "{gamma}"
            );
        }
        let colour = SourceColour::from_gamma(100_000, None);
        let picture = RgbImage::from_pixel(1, 1, Rgb([128; 3]));
        let shown = to_srgb(picture.into(), colour.icc().unwrap(), &none()).unwrap();
        assert!(shown.to_rgb8()[(0, 0)][0].abs_diff(188) <= 1);
    }

    #[test]
    fn hdr_white_stays_white_and_dark_tones_keep_their_place() {
        let read = |hlg, v: u16| {
            let picture = image::ImageBuffer::from_pixel(1, 1, Rgb([v; 3]));
            SourceColour::from_cicp(9, if hlg { 18 } else { 16 })
                .settle(DynamicImage::ImageRgb16(picture), &none())
                .unwrap()
                .to_rgb8()[(0, 0)][0]
        };
        // PQ 0.58 is 203 cd/m², HLG 0.75 the same on a 1000 cd/m² screen.
        assert!((235..=255).contains(&read(false, 38_050)));
        assert!((235..=255).contains(&read(true, 49_151)));
        assert_eq!(read(false, u16::MAX), 255);
        assert_eq!(read(false, 0), 0);
        // PQ 0.3445 is a tenth of white: linear 0.1, sRGB 89.
        assert!(
            read(false, 23_000).abs_diff(89) <= 6,
            "{}",
            read(false, 23_000)
        );
        // Brighter stays brighter.
        let steps: Vec<_> = (0..16).map(|n| read(true, n * 4095)).collect();
        assert!(steps.is_sorted());
    }

    #[test]
    fn inks_without_a_profile_are_taken_from_white() {
        let rgb = inks_to_screen(&[0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255], None).unwrap();
        assert_eq!(rgb, [255, 255, 255, 0, 255, 255, 0, 0, 0]);
    }

    #[test]
    fn lab_reference_colours() {
        assert_eq!(lab_to_screen(100., 0., 0.), [255; 3]);
        assert_eq!(lab_to_screen(0., 0., 0.), [0; 3]);
        // sRGB red is L 54.29, a 80.81, b 69.89 under D50.
        let red = lab_to_screen(54.29, 80.81, 69.89);
        assert!(red[0] >= 253 && red[1] <= 4 && red[2] <= 4, "{red:?}");
    }

    #[test]
    fn display_p3_matches_an_independent_reference_and_keeps_alpha() {
        let pixels = [
            [180, 130, 90, 255],
            [220, 60, 40, 127],
            [30, 200, 120, 0],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [128, 128, 128, 255],
        ];
        // Relative-colorimetric Display P3 → sRGB values from LittleCMS 2.
        let reference = [
            [189u8, 127, 83],
            [239, 35, 17],
            [0, 204, 112],
            [0, 0, 0],
            [255, 255, 255],
            [128, 128, 128],
        ];
        let image = image::RgbaImage::from_fn(6, 1, |x, _| image::Rgba(pixels[x as usize]));
        let profile = ColorProfile::new_display_p3().encode().unwrap();
        let shown = to_srgb(image.into(), &profile, &none())
            .unwrap()
            .into_rgba8();
        for ((pixel, expected), before) in shown.pixels().zip(reference).zip(pixels) {
            for (actual, expected) in pixel.0[..3].iter().zip(expected) {
                assert!(actual.abs_diff(expected) <= 2, "{before:?}: {pixel:?}");
            }
            assert_eq!(pixel[3], before[3]);
        }
    }

    #[test]
    fn a_profile_that_cannot_work_is_left_aside() {
        let mut singular = ColorProfile::new_srgb();
        singular.green_colorant = singular.red_colorant;
        for bytes in [vec![], vec![0; 128], singular.encode().unwrap()] {
            assert!(matches!(
                SourceColour::from_icc(Some(bytes)),
                SourceColour::Screen
            ));
        }
        let hdr = ColorProfile::new_display_p3_pq().encode().unwrap();
        assert!(matches!(
            SourceColour::from_icc(Some(hdr)),
            SourceColour::Hdr { hlg: false, .. }
        ));
    }
}
