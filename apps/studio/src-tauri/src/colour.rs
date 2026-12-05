use image::DynamicImage;

pub fn preview_srgb(image: DynamicImage, bytes: &[u8]) -> Option<DynamicImage> {
    filewirl_core::colour::to_srgb(image, bytes, &filewirl_core::Cancellation::default()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use moxcms::ColorProfile;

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
