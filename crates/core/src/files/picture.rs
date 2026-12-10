//! Pictures carried through document conversions.
use super::doc::{Block, Doc};
use image::{ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};
use std::{io::Cursor, sync::Arc};

/// Larger pictures are left out rather than decoded into memory.
const MAX_PIXELS: u64 = 40_000_000;
/// All the pictures of one document together.
const MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Picture {
    /// Where the source keeps it, until it is loaded.
    pub source: String,
    /// A PNG, or a JPEG when `jpeg` is set; empty until loaded.
    pub data: Arc<Vec<u8>>,
    pub jpeg: bool,
    pub grey: bool,
    pub pixels: (u32, u32),
    /// The size the source shows it at, in points.
    pub shown: Option<(f32, f32)>,
    pub alt: String,
}

impl Picture {
    pub fn placeholder(source: impl Into<String>, shown: Option<(f32, f32)>) -> Self {
        Self {
            source: source.into(),
            shown: shown.filter(|(w, h)| *w >= 1.0 && *h >= 1.0),
            ..Self::default()
        }
    }

    /// Width and height in points, shrunk to fit inside the given box.
    pub fn fit(&self, width: f32, height: f32) -> (f32, f32) {
        // Without a size of its own, a picture is shown at 96 dots per inch.
        let (w, h) = self
            .shown
            .unwrap_or((self.pixels.0 as f32 * 0.75, self.pixels.1 as f32 * 0.75));
        let scale = (width / w).min(height / h).min(1.0);
        ((w * scale).max(1.0), (h * scale).max(1.0))
    }

    pub fn extension(&self) -> &'static str {
        if self.jpeg { "jpg" } else { "png" }
    }

    pub fn mime(&self) -> &'static str {
        if self.jpeg { "image/jpeg" } else { "image/png" }
    }
}

/// Keep JPEG and PNG as they are and turn other raster formats into PNG.
/// `None` for what can't be drawn, such as EMF, WMF or SVG.
fn load(bytes: Vec<u8>, picture: &Picture) -> Option<Picture> {
    let format = image::guess_format(&bytes).ok()?;
    let mut decoder = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_decoder()
        .ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let upright = orientation == Orientation::NoTransforms;
    let color = decoder.original_color_type();
    let grey = color == image::ExtendedColorType::L8;
    let keep = upright
        && match format {
            ImageFormat::Jpeg => grey || color == image::ExtendedColorType::Rgb8,
            ImageFormat::Png => true,
            _ => false,
        };
    if keep {
        drop(decoder);
        return Some(Picture {
            jpeg: format == ImageFormat::Jpeg,
            grey: grey && format == ImageFormat::Jpeg,
            pixels: (w, h),
            data: Arc::new(bytes),
            source: picture.source.clone(),
            shown: picture.shown,
            alt: picture.alt.clone(),
        });
    }
    let mut decoded = image::DynamicImage::from_decoder(decoder).ok()?;
    decoded.apply_orientation(orientation);
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(decoded.to_rgba8())
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(Picture {
        jpeg: false,
        grey: false,
        pixels: (decoded.width(), decoded.height()),
        data: Arc::new(png),
        source: picture.source.clone(),
        shown: picture.shown,
        alt: picture.alt.clone(),
    })
}

/// Load every placeholder through `read`, counting the ones that can't be kept.
pub(crate) fn resolve(doc: &mut Doc, mut read: impl FnMut(&str) -> Option<Vec<u8>>) {
    let mut seen: std::collections::HashMap<String, Option<Picture>> = Default::default();
    let mut total = 0usize;
    let mut lost = 0;
    doc.blocks.retain_mut(|block| {
        let Block::Image(picture) = block else {
            return true;
        };
        if !picture.data.is_empty() {
            return true;
        }
        let loaded = seen
            .entry(picture.source.clone())
            .or_insert_with(|| {
                let loaded = read(&picture.source).and_then(|b| load(b, picture))?;
                total += loaded.data.len();
                (total <= MAX_BYTES).then_some(loaded)
            })
            .clone();
        match loaded {
            Some(mut p) => {
                p.shown = picture.shown;
                *picture = p;
                true
            }
            None => {
                lost += 1;
                false
            }
        }
    });
    doc.lost_pictures += lost;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_raster_pictures_and_counts_the_rest() {
        let mut bmp = Vec::new();
        image::DynamicImage::new_rgb8(4, 2)
            .write_to(&mut Cursor::new(&mut bmp), ImageFormat::Bmp)
            .unwrap();
        let mut doc = Doc::default();
        for name in ["a.bmp", "logo.svg", "a.bmp"] {
            doc.blocks
                .push(Block::Image(Picture::placeholder(name, None)));
        }
        resolve(&mut doc, |name| match name {
            "a.bmp" => Some(bmp.clone()),
            _ => Some(b"<svg/>".to_vec()),
        });
        assert_eq!((doc.blocks.len(), doc.lost_pictures), (2, 1));
        let Block::Image(p) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!((p.pixels, p.extension()), ((4, 2), "png"));
        assert_eq!(p.fit(2.25, 100.0), (2.25, 1.125));
    }
}
