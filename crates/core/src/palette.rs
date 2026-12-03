use crate::{Cancellation, Error, Palette, PaletteColour};
use image::{DynamicImage, GenericImageView};
#[derive(Clone, Copy, Default)]
struct Bin {
    weight: u64,
    sums: [u64; 3],
}
impl Bin {
    fn mean(&self) -> [f64; 3] {
        self.sums.map(|sum| sum as f64 / self.weight as f64)
    }
    fn add(&mut self, other: &Self) {
        self.weight += other.weight;
        for channel in 0..3 {
            self.sums[channel] += other.sums[channel];
        }
    }
}
fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}
fn nearest(bin: &Bin, centers: &[[f64; 3]]) -> usize {
    let mean = bin.mean();
    centers
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(mean, **a).total_cmp(&distance(mean, **b)))
        .unwrap()
        .0
}
pub(crate) fn extract(
    image: &DynamicImage,
    count: u8,
    cancel: &Cancellation,
) -> Result<Palette, Error> {
    let mut bins = vec![Bin::default(); 32768];
    let mut visible_pixels = 0;
    for y in 0..image.height() {
        cancel.check()?;
        for x in 0..image.width() {
            let p = image.get_pixel(x, y).0;
            let alpha = u64::from(p[3]);
            if alpha == 0 {
                continue;
            }
            visible_pixels += 1;
            let index = (usize::from(p[0] >> 3) << 10)
                | (usize::from(p[1] >> 3) << 5)
                | usize::from(p[2] >> 3);
            let bin = &mut bins[index];
            bin.weight += alpha;
            for channel in 0..3 {
                bin.sums[channel] += u64::from(p[channel]) * alpha;
            }
        }
    }
    let bins: Vec<_> = bins.into_iter().filter(|b| b.weight > 0).collect();
    let mut result = Palette {
        colours: Vec::new(),
        visible_pixels,
        pixel_count: u64::from(image.width()) * u64::from(image.height()),
        colour_space: "srgb".into(),
    };
    let Some(first) = bins.iter().max_by_key(|b| b.weight) else {
        return Ok(result);
    };
    let mut centers = vec![first.mean()];
    while centers.len() < usize::from(count) {
        cancel.check()?;
        let candidate = bins
            .iter()
            .map(|b| {
                let score = distance(b.mean(), centers[nearest(b, &centers)]) * b.weight as f64;
                (b, score)
            })
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap();
        if candidate.1 < 0.000001 {
            break;
        }
        centers.push(candidate.0.mean());
    }
    for _ in 0..8 {
        let mut groups = vec![Bin::default(); centers.len()];
        for (index, bin) in bins.iter().enumerate() {
            if index % 1024 == 0 {
                cancel.check()?;
            }
            groups[nearest(bin, &centers)].add(bin);
        }
        let next: Vec<_> = groups
            .iter()
            .zip(&centers)
            .map(|(bin, old)| if bin.weight == 0 { *old } else { bin.mean() })
            .collect();
        if next == centers {
            break;
        }
        centers = next;
    }
    let mut groups = vec![Bin::default(); centers.len()];
    for (index, bin) in bins.iter().enumerate() {
        if index % 1024 == 0 {
            cancel.check()?;
        }
        groups[nearest(bin, &centers)].add(bin);
    }
    let total: u64 = groups.iter().map(|b| b.weight).sum();
    groups.sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.sums.cmp(&b.sums)));
    result.colours = groups
        .into_iter()
        .filter(|b| b.weight > 0)
        .map(|bin| {
            let rgb = bin.mean().map(|v| v.round().clamp(0., 255.) as u8);
            PaletteColour {
                hex: format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]),
                rgb,
                weight_percent: bin.weight as f64 / total as f64 * 100.,
            }
        })
        .collect();
    Ok(result)
}
