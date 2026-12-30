//! Split one image into tiles: an even grid, or fixed-size tiles with smaller
//! remainders at the right and bottom edges. The source is read once through
//! the shared oriented sRGB path; every tile is encoded, decoded back and
//! checked before the whole folder is published with an exclusive commit, so
//! a cancelled or failed split leaves nothing behind and never touches the
//! original.
use crate::{Cancellation, Error, Format, MAX_FRAME_EXPORT_BYTES, codec, output};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{ffi::OsString, path::PathBuf};

/// Enough for a 100 × 100 grid; more tiles than this are not a useful split.
pub const MAX_SPLIT_TILES: u32 = 10_000;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SplitMode {
    /// A number of columns and rows; tiles differ by at most one pixel.
    #[default]
    Grid,
    /// Tiles of a fixed pixel size; the last column and row hold the remainder.
    Size,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SplitOptions {
    pub mode: SplitMode,
    pub columns: u16,
    pub rows: u16,
    pub tile_width: u32,
    pub tile_height: u32,
    pub format: Format,
    pub quality: u8,
    /// RGB used under transparent areas when saving JPEG tiles.
    pub background: [u8; 3],
    /// Folder name; tiles take the source name with their row and column.
    pub name: Option<String>,
}
impl Default for SplitOptions {
    fn default() -> Self {
        Self {
            mode: SplitMode::Grid,
            columns: 2,
            rows: 2,
            tile_width: 512,
            tile_height: 512,
            format: Format::Png,
            quality: 90,
            background: [255, 255, 255],
            name: None,
        }
    }
}
impl SplitOptions {
    pub fn validate(&self) -> Result<(), Error> {
        if !matches!(self.format, Format::Png | Format::Jpeg | Format::Webp) {
            return Err(Error::InvalidOptions(
                "Tiles save as PNG, JPEG or WebP.".into(),
            ));
        }
        if !(1..=100).contains(&self.quality) {
            return Err(Error::InvalidOptions(
                "Quality must be from 1 to 100.".into(),
            ));
        }
        match self.mode {
            SplitMode::Grid if self.columns == 0 || self.rows == 0 => {
                return Err(Error::InvalidOptions(
                    "Use at least one column and one row.".into(),
                ));
            }
            SplitMode::Size if self.tile_width == 0 || self.tile_height == 0 => {
                return Err(Error::InvalidOptions(
                    "Tiles must be at least 1 pixel wide and tall.".into(),
                ));
            }
            _ => {}
        }
        if let Some(name) = &self.name
            && !crate::naming::safe_stem(name)
        {
            return Err(Error::InvalidOptions(
                "Use a folder name without slashes or reserved characters.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitTile {
    pub row: u32,
    pub column: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitPlan {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub tiles: Vec<SplitTile>,
}

/// Edges of `parts` near-equal spans covering `length`.
fn even(length: u32, parts: u32) -> Vec<u32> {
    (0..=parts)
        .map(|i| (u64::from(length) * u64::from(i) / u64::from(parts)) as u32)
        .collect()
}
/// Edges of `step`-sized spans covering `length`, the last one shorter.
fn stepped(length: u32, step: u32) -> Vec<u32> {
    let mut edges: Vec<u32> = (0..length).step_by(step as usize).collect();
    edges.push(length);
    edges
}

/// The tiles an image of `width × height` splits into, in reading order.
pub fn split_layout(width: u32, height: u32, options: &SplitOptions) -> Result<SplitPlan, Error> {
    options.validate()?;
    if width == 0 || height == 0 {
        return Err(Error::InvalidInput("The image has no pixels.".into()));
    }
    let (xs, ys) = match options.mode {
        SplitMode::Grid => {
            let (columns, rows) = (u32::from(options.columns), u32::from(options.rows));
            if columns > width || rows > height {
                return Err(Error::InvalidOptions(format!(
                    "A {width} × {height} image can be split into at most {width} columns and {height} rows."
                )));
            }
            (even(width, columns), even(height, rows))
        }
        SplitMode::Size => {
            let (columns, rows) = (
                width.div_ceil(options.tile_width.min(width)),
                height.div_ceil(options.tile_height.min(height)),
            );
            if u64::from(columns) * u64::from(rows) > u64::from(MAX_SPLIT_TILES) {
                return Err(Error::InvalidOptions(format!(
                    "Those tiles would make more than {MAX_SPLIT_TILES} files. Use larger tiles."
                )));
            }
            (
                stepped(width, options.tile_width.min(width)),
                stepped(height, options.tile_height.min(height)),
            )
        }
    };
    let (columns, rows) = (xs.len() as u32 - 1, ys.len() as u32 - 1);
    if u64::from(columns) * u64::from(rows) > u64::from(MAX_SPLIT_TILES) {
        return Err(Error::InvalidOptions(format!(
            "Split into {MAX_SPLIT_TILES} tiles or fewer."
        )));
    }
    let mut tiles = Vec::with_capacity((columns * rows) as usize);
    for (row, span) in ys.windows(2).enumerate() {
        for (column, columns_span) in xs.windows(2).enumerate() {
            tiles.push(SplitTile {
                row: row as u32,
                column: column as u32,
                x: columns_span[0],
                y: span[0],
                width: columns_span[1] - columns_span[0],
                height: span[1] - span[0],
            });
        }
    }
    Ok(SplitPlan {
        width,
        height,
        columns,
        rows,
        tiles,
    })
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SplitOperation {
    SplitImage,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitRequest {
    pub protocol: u8,
    pub operation: SplitOperation,
    pub input: PathBuf,
    #[serde(default)]
    pub options: SplitOptions,
    pub output_dir: Option<PathBuf>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitCompleted {
    /// The new folder holding every tile.
    pub output: PathBuf,
    pub tiles: u32,
    pub columns: u32,
    pub rows: u32,
    pub width: u32,
    pub height: u32,
    /// Total tile bytes; filesystem overhead is excluded.
    pub bytes: u64,
    /// Frames and pages that were left out, in sentences for the person.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
}

/// The file name of a tile, padded so names sort in reading order.
pub fn tile_name(stem: &str, plan: &SplitPlan, tile: &SplitTile, format: Format) -> String {
    let digits = plan.rows.max(plan.columns).to_string().len().max(2);
    let extension = match format {
        Format::Jpeg => "jpg",
        Format::Webp => "webp",
        _ => "png",
    };
    format!(
        "{stem}-r{:0digits$}-c{:0digits$}.{extension}",
        tile.row + 1,
        tile.column + 1
    )
}

/// Split the input into a new `<name>-tiles` folder beside it or in `output_dir`.
pub fn split_image(
    request: &SplitRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(SplitProgress),
) -> Result<SplitCompleted, Error> {
    if request.protocol != 1 {
        return Err(Error::InvalidOptions(
            "Unsupported request protocol.".into(),
        ));
    }
    let options = &request.options;
    options.validate()?;
    // Measure first, so an impossible split fails before decoding.
    let info = codec::inspect(&request.input, cancel)?;
    split_layout(info.width, info.height, options)?;
    progress(SplitProgress {
        stage: "reading".into(),
        completed: 0,
        total: 0,
    });
    let source = codec::read_srgb(&request.input, cancel)?;
    let (width, height) = source.image.dimensions();
    // Orientation can swap the measured sides, so plan from the decoded image.
    let plan = split_layout(width, height, options)?;
    let total = plan.tiles.len();
    let directory = match &request.output_dir {
        Some(dir) => dir.canonicalize()?,
        None => source
            .path
            .parent()
            .map(PathBuf::from)
            .ok_or_else(|| Error::InvalidInput("Choose a folder for the tiles.".into()))?
            .canonicalize()?,
    };
    if !directory.is_dir() {
        return Err(Error::InvalidInput(
            "Choose an existing output directory.".into(),
        ));
    }
    let stem = source
        .path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| Error::InvalidInput("The source needs a name.".into()))?;
    let stage = tempfile::Builder::new()
        .prefix(".filewirl-tiles-")
        .tempdir_in(&directory)?;
    let rgba = source.image.to_rgba8();
    let opaque = options.format == Format::Jpeg;
    let [r, g, b] = options.background;
    let mut bytes_total = 0u64;
    for (index, tile) in plan.tiles.iter().enumerate() {
        cancel.check()?;
        progress(SplitProgress {
            stage: "writing".into(),
            completed: index,
            total,
        });
        let cut =
            image::imageops::crop_imm(&rgba, tile.x, tile.y, tile.width, tile.height).to_image();
        let mut image = if opaque {
            DynamicImage::ImageRgb8(flatten(&cut, Rgba([r, g, b, 255])))
        } else {
            DynamicImage::ImageRgba8(cut)
        };
        let bytes = codec::encode_at_quality(&mut image, options.format, options.quality, cancel)?;
        let decoded = image::load_from_memory(&bytes)?;
        if decoded.dimensions() != (tile.width, tile.height)
            || (options.format == Format::Png && decoded.to_rgba8() != image.to_rgba8())
        {
            return Err(Error::InvalidOutput);
        }
        drop(decoded);
        bytes_total = bytes_total
            .checked_add(bytes.len() as u64)
            .filter(|sum| *sum <= MAX_FRAME_EXPORT_BYTES)
            .ok_or(Error::TooLarge)?;
        let name = tile_name(&stem, &plan, tile, options.format);
        crate::animation::write_stage(&stage.path().join(name), &bytes, cancel)?;
    }
    drop(rgba);
    codec::unchanged(&source.path, &source.before)?;
    progress(SplitProgress {
        stage: "saving".into(),
        completed: total,
        total,
    });
    cancel.check()?;
    let folder = match &options.name {
        Some(name) => OsString::from(name),
        None => OsString::from(format!("{stem}-tiles")),
    };
    let output = output::commit_directory(
        stage,
        &directory,
        &folder,
        output::Audience::of([&source.path]),
        cancel,
    )?;
    Ok(SplitCompleted {
        output,
        tiles: total as u32,
        columns: plan.columns,
        rows: plan.rows,
        width,
        height,
        bytes: bytes_total,
        notices: info.left_out().into_iter().collect(),
    })
}

/// Composite over an opaque colour for formats without transparency.
fn flatten(image: &RgbaImage, under: Rgba<u8>) -> image::RgbImage {
    image::RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let p = image.get_pixel(x, y);
        let a = u32::from(p[3]);
        let mix = |c: u8, u: u8| ((u32::from(c) * a + u32::from(u) * (255 - a) + 127) / 255) as u8;
        image::Rgb([
            mix(p[0], under[0]),
            mix(p[1], under[1]),
            mix(p[2], under[2]),
        ])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn request(input: PathBuf, options: SplitOptions) -> SplitRequest {
        SplitRequest {
            protocol: 1,
            operation: SplitOperation::SplitImage,
            input,
            options,
            output_dir: None,
        }
    }

    #[test]
    fn grids_spread_remainders_and_sizes_keep_edge_tiles() {
        let grid = split_layout(
            101,
            50,
            &SplitOptions {
                columns: 3,
                rows: 2,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((grid.columns, grid.rows, grid.tiles.len()), (3, 2, 6));
        let widths: Vec<u32> = grid.tiles[..3].iter().map(|t| t.width).collect();
        assert_eq!(widths, [33, 34, 34]);
        assert_eq!(
            grid.tiles[5],
            SplitTile {
                row: 1,
                column: 2,
                x: 67,
                y: 25,
                width: 34,
                height: 25
            }
        );

        let sized = split_layout(
            100,
            50,
            &SplitOptions {
                mode: SplitMode::Size,
                tile_width: 40,
                tile_height: 40,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((sized.columns, sized.rows), (3, 2));
        assert_eq!(sized.tiles[2].width, 20);
        assert_eq!(sized.tiles[5].height, 10);
        // A tile larger than the image is the whole image.
        let whole = split_layout(
            30,
            20,
            &SplitOptions {
                mode: SplitMode::Size,
                tile_width: 500,
                tile_height: 500,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            whole.tiles,
            [SplitTile {
                row: 0,
                column: 0,
                x: 0,
                y: 0,
                width: 30,
                height: 20
            }]
        );
    }

    #[test]
    fn impossible_splits_are_refused() {
        let too_many_columns = SplitOptions {
            columns: 11,
            rows: 1,
            ..Default::default()
        };
        assert!(split_layout(10, 10, &too_many_columns).is_err());
        let tiny = SplitOptions {
            mode: SplitMode::Size,
            tile_width: 1,
            tile_height: 1,
            ..Default::default()
        };
        assert!(split_layout(200, 200, &tiny).is_err());
        assert!(split_layout(100, 100, &tiny).is_ok());
        let unsafe_name = SplitOptions {
            name: Some("../out".into()),
            ..Default::default()
        };
        assert!(unsafe_name.validate().is_err());
    }

    #[test]
    fn split_writes_exact_tiles_into_a_new_folder() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("map.png");
        let source = RgbaImage::from_fn(64, 40, |x, y| Rgba([x as u8 * 3, y as u8 * 5, 90, 255]));
        source.save(&input).unwrap();
        let before = fs::read(&input).unwrap();
        let options = SplitOptions {
            columns: 3,
            rows: 2,
            ..Default::default()
        };
        let done = split_image(
            &request(input.clone(), options.clone()),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(done.output.file_name().unwrap(), "map-tiles");
        assert_eq!((done.tiles, done.columns, done.rows), (6, 3, 2));
        let mut names: Vec<String> = fs::read_dir(&done.output)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names[0], "map-r01-c01.png");
        assert_eq!(names[5], "map-r02-c03.png");
        let last = image::open(done.output.join("map-r02-c03.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!(last.dimensions(), (22, 20));
        assert_eq!(last.get_pixel(0, 0), source.get_pixel(42, 20));
        assert_eq!(fs::read(&input).unwrap(), before);
        // A second split never reuses the first folder.
        let again =
            split_image(&request(input, options), &Cancellation::default(), &|_| {}).unwrap();
        assert_eq!(again.output.file_name().unwrap(), "map-tiles-1");
    }

    #[test]
    fn jpeg_tiles_use_the_background_and_cancel_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("clear.png");
        RgbaImage::from_pixel(20, 20, Rgba([0, 0, 0, 0]))
            .save(&input)
            .unwrap();
        let options = SplitOptions {
            format: Format::Jpeg,
            quality: 100,
            background: [200, 40, 40],
            ..Default::default()
        };
        let done = split_image(
            &request(input.clone(), options.clone()),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        let tile = image::open(done.output.join("clear-r01-c01.jpg"))
            .unwrap()
            .to_rgb8();
        let p = tile.get_pixel(5, 5);
        assert!(p[0] > 190 && p[1] < 55 && p[2] < 55, "{p:?}");

        let cancel = Cancellation::default();
        cancel.cancel();
        let entries = fs::read_dir(dir.path()).unwrap().count();
        assert!(matches!(
            split_image(&request(input, options), &cancel, &|_| {}),
            Err(Error::Cancelled)
        ));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), entries);
    }

    #[test]
    fn webp_tiles_follow_the_quality_and_keep_every_pixel_at_100() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("noise.png");
        RgbaImage::from_fn(96, 96, |x, y| {
            let v = (x * 7919 + y * 104_729 + x * y * 31) as u8;
            Rgba([v, v.wrapping_mul(3), v.wrapping_add(90), 255])
        })
        .save(&input)
        .unwrap();
        let source = image::open(&input).unwrap().to_rgba8();
        let tile = |quality| {
            let options = SplitOptions {
                format: Format::Webp,
                quality,
                ..Default::default()
            };
            let done = split_image(
                &request(input.clone(), options),
                &Cancellation::default(),
                &|_| {},
            )
            .unwrap();
            fs::read(done.output.join("noise-r01-c01.webp")).unwrap()
        };
        let (low, high, exact) = (tile(10), tile(95), tile(100));
        assert!(low.len() * 2 < high.len(), "{} {}", low.len(), high.len());
        let decoded = image::load_from_memory(&exact).unwrap().to_rgba8();
        assert!(
            decoded
                .enumerate_pixels()
                .all(|(x, y, p)| p == source.get_pixel(x, y))
        );
    }
}
