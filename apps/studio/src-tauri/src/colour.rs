use image::DynamicImage;
use moxcms::{
    ColorProfile, DataColorSpace, Layout, ParsingOptions, RenderingIntent, TransferCharacteristics,
    TransformOptions,
};

// Display previews use sRGB. Saved outputs retain their original profile and pixels.
// Limit this path to RGB matrix/TRC profiles; LUT, HDR and non-RGB inputs remain unavailable.
pub fn preview_srgb(image: DynamicImage, bytes: &[u8]) -> Option<DynamicImage> {
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels == 0 || pixels * 8 > filewirl_core::MAX_DECODE_BYTES {
        return None;
    }
    if bytes.len() < 128 || bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    let source = ColorProfile::new_from_slice_with_options(
        bytes,
        ParsingOptions {
            max_profile_size: 4 * 1024 * 1024,
            max_allowed_clut_size: 65536,
            max_allowed_trc_size: 4096,
        },
    )
    .ok()?;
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
        return None;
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
        return None;
    }
    let transform = source
        .create_transform_8bit(
            Layout::Rgba,
            &ColorProfile::new_srgb(),
            Layout::Rgba,
            TransformOptions {
                rendering_intent: RenderingIntent::RelativeColorimetric,
                allow_use_cicp_transfer: false,
                ..Default::default()
            },
        )
        .ok()?;
    let mut rgba = image.into_rgba8();
    let mut row = vec![0; rgba.width() as usize * 4];
    for pixels in rgba.as_mut().chunks_exact_mut(row.len()) {
        transform.transform(pixels, &mut row).ok()?;
        for (pixel, converted) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row.as_chunks::<4>().0)
        {
            // Alpha is coverage, never a colour channel or premultiplied input.
            pixel[..3].copy_from_slice(&converted[..3]);
        }
    }
    rgba.set_color_space(image::metadata::Cicp::SRGB).ok()?;
    Some(DynamicImage::ImageRgba8(rgba))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn display_p3_preview_matches_independent_srgb_reference_and_keeps_alpha() {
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
        let mut image = RgbaImage::from_fn(6, 1, |x, _| Rgba(pixels[x as usize]));
        image
            .set_color_space(image::metadata::Cicp::DISPLAY_P3)
            .unwrap();
        let profile = ColorProfile::new_display_p3().encode().unwrap();
        let output = preview_srgb(DynamicImage::ImageRgba8(image), &profile)
            .unwrap()
            .into_rgba8();
        assert_eq!(output.color_space(), image::metadata::Cicp::SRGB);
        for (index, pixel) in output.pixels().enumerate() {
            for (actual, expected) in pixel.0[..3].iter().zip(reference[index]) {
                assert!(actual.abs_diff(expected) <= 2, "{index}: {pixel:?}");
            }
            assert_eq!(pixel[3], pixels[index][3]);
        }
    }

    #[test]
    fn srgb_preview_keeps_rgb_and_alpha_and_rejects_invalid_profiles() {
        let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(3, 2, Rgba([80, 130, 210, 42])));
        let profile = ColorProfile::new_srgb().encode().unwrap();
        let output = preview_srgb(image.clone(), &profile).unwrap().into_rgba8();
        assert_eq!(output.dimensions(), (3, 2));
        assert!(output.pixels().all(|pixel| pixel.0 == [80, 130, 210, 42]));
        for bytes in [vec![], vec![0; 128], vec![0; 4 * 1024 * 1024 + 1]] {
            assert!(preview_srgb(image.clone(), &bytes).is_none());
        }
        let mut singular = ColorProfile::new_srgb();
        singular.green_colorant = singular.red_colorant;
        assert!(preview_srgb(image.clone(), &singular.encode().unwrap()).is_none());
        let hdr = ColorProfile::new_display_p3_pq().encode().unwrap();
        assert!(preview_srgb(image, &hdr).is_none());
    }
}
