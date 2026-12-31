use serde::{Deserialize, Serialize};
use std::{fmt, path::PathBuf, str::FromStr};

pub const MAX_SVG_INPUT_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_SVG_NODES: u32 = 1_000_000;
pub const MAX_SVG_DEPTH: u32 = 256;
pub const MAX_SVG_PIXELS: u64 = 100_000_000;
pub const MAX_SVG_EXPANDED_NODES: u64 = 2_000_000;
/// The most pixels whose two 8-bit RGBA copies, which an edit needs at once,
/// fit in [`decode_bytes`]: 268 million on any computer, more with more memory.
pub fn max_pixels() -> u64 {
    decode_bytes() / 8
}
/// The largest picture file read or written. TIFF, BMP and WebP store sizes in
/// 32 bits, so nothing is over 4 GiB.
pub fn max_input_bytes() -> u64 {
    decode_bytes().min(u32::MAX.into())
}
pub const MAX_GIF_PIXELS: u64 = 200_000_000;
/// The longest side JPEG and GIF can store. Memory follows from the number of
/// pixels, not from the side.
pub const MAX_DIMENSION: u32 = 65_535;
/// Memory for one decoded picture on this computer.
pub fn decode_bytes() -> u64 {
    crate::resources::picture_memory()
}
/// Largest typed request a worker reads. Large enough for thousands of paths.
pub const MAX_WORKER_REQUEST: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Tiff,
    Bmp,
    Ico,
    Gif,
    /// Input-only vector format. Outputs must use a raster format.
    Svg,
    /// AVIF still images.
    Avif,
    /// JPEG XL still images; written losslessly.
    Jxl,
    /// JPEG 2000 (JP2 container or raw codestream); input only.
    Jp2,
    /// HEIC/HEIF still images. Pixels are decoded and encoded by the
    /// operating system's HEIF codec, so availability depends on the platform.
    #[serde(alias = "heic")]
    Heif,
}
impl Format {
    /// Every output format on some platform. Use [`Format::outputs`] for
    /// the ones this build can write here.
    pub const ALL: [Self; 10] = [
        Self::Jpeg,
        Self::Png,
        Self::Webp,
        Self::Avif,
        Self::Jxl,
        Self::Heif,
        Self::Tiff,
        Self::Bmp,
        Self::Ico,
        Self::Gif,
    ];
    pub const INPUTS: [Self; 12] = [
        Self::Jpeg,
        Self::Png,
        Self::Webp,
        Self::Tiff,
        Self::Bmp,
        Self::Ico,
        Self::Gif,
        Self::Svg,
        Self::Avif,
        Self::Jxl,
        Self::Jp2,
        Self::Heif,
    ];
    /// Inputs this build can decode on this platform.
    pub fn inputs() -> Vec<Self> {
        Self::INPUTS
            .into_iter()
            .filter(|f| *f != Self::Heif || crate::system_codec::heif_available())
            .collect()
    }
    /// Outputs this build can write on this platform.
    pub fn outputs() -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|f| *f != Self::Heif || crate::system_codec::heif_encode_available())
            .collect()
    }
    /// Formats decoded by Filewirl's own modern-codec adapters.
    pub fn is_modern(self) -> bool {
        matches!(self, Self::Avif | Self::Jxl | Self::Jp2 | Self::Heif)
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Gif => "gif",
            Self::Svg => "svg",
            Self::Avif => "avif",
            Self::Jxl => "jxl",
            Self::Jp2 => "jp2",
            Self::Heif => "heic",
        }
    }
    pub fn supports_icc(self) -> bool {
        // AVIF, JPEG XL and HEIC output are written as sRGB; their encoders
        // here do not embed other ICC profiles.
        !matches!(
            self,
            Self::Bmp | Self::Ico | Self::Gif | Self::Svg | Self::Avif | Self::Jxl | Self::Heif
        )
    }
    pub(crate) fn image_format(self) -> Result<image::ImageFormat, Error> {
        Ok(match self {
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Png => image::ImageFormat::Png,
            Self::Webp => image::ImageFormat::WebP,
            Self::Tiff => image::ImageFormat::Tiff,
            Self::Bmp => image::ImageFormat::Bmp,
            Self::Ico => image::ImageFormat::Ico,
            Self::Gif => image::ImageFormat::Gif,
            Self::Svg | Self::Avif | Self::Jxl | Self::Jp2 | Self::Heif => {
                return Err(Error::InvalidOptions(format!(
                    "{} is an input format here. Choose another output.",
                    self.extension().to_uppercase()
                )));
            }
        })
    }
}
impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.extension())
    }
}
impl FromStr for Format {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "png" => Ok(Self::Png),
            "webp" => Ok(Self::Webp),
            "tif" | "tiff" => Ok(Self::Tiff),
            "bmp" => Ok(Self::Bmp),
            "ico" => Ok(Self::Ico),
            "gif" => Ok(Self::Gif),
            "svg" => Ok(Self::Svg),
            "avif" => Ok(Self::Avif),
            "jxl" => Ok(Self::Jxl),
            "jp2" | "j2k" | "j2c" | "jpf" | "jpx" => Ok(Self::Jp2),
            "heic" | "heif" | "hif" => Ok(Self::Heif),
            _ => Err("Choose jpeg, png, webp, tiff, bmp, ico, gif, avif, jxl or heic.".into()),
        }
    }
}

/// Pixel rectangle in orientation-normalized input coordinates, before resize/rotation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// How a redacted area is hidden. Every style replaces the original pixels.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RedactStyle {
    #[default]
    Pixelate,
    /// Pixelated first, then smoothed, so detail is gone rather than softened.
    Blur,
    /// A solid colour.
    Fill,
}

/// An area to hide, in the same orientation-normalized input coordinates as [`Crop`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Redaction {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub style: RedactStyle,
    /// Block size for pixelate and blur, 1–100; larger hides more.
    #[serde(default = "default_redact_strength")]
    pub strength: u8,
    /// Fill colour.
    #[serde(default)]
    pub colour: [u8; 3],
}
fn default_redact_strength() -> u8 {
    50
}
/// Most areas hidden in one image.
pub const MAX_REDACTIONS: usize = 64;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}
impl Anchor {
    pub(crate) fn position(self) -> (u32, u32) {
        match self {
            Self::TopLeft => (0, 0),
            Self::Top => (1, 0),
            Self::TopRight => (2, 0),
            Self::Left => (0, 1),
            Self::Center => (1, 1),
            Self::Right => (2, 1),
            Self::BottomLeft => (0, 2),
            Self::Bottom => (1, 2),
            Self::BottomRight => (2, 2),
        }
    }
}
impl FromStr for Anchor {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "top_left" => Ok(Self::TopLeft),
            "top" => Ok(Self::Top),
            "top_right" => Ok(Self::TopRight),
            "left" => Ok(Self::Left),
            "center" => Ok(Self::Center),
            "right" => Ok(Self::Right),
            "bottom_left" => Ok(Self::BottomLeft),
            "bottom" => Ok(Self::Bottom),
            "bottom_right" => Ok(Self::BottomRight),
            _ => Err("Choose a canvas anchor, such as center or top_left.".into()),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default)]
    pub background: [u8; 4],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Border {
    pub width: u32,
    pub colour: [u8; 4],
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Adjustments {
    pub grayscale: bool,
    /// Exposure in tenths of a stop, -50..50.
    pub exposure: i16,
    /// Linear-light contrast and saturation, -100..100; zero is unchanged.
    pub contrast: i16,
    pub saturation: i16,
    /// Unsharp-mask strength, 0..100; zero leaves edges as they are.
    pub sharpen: u8,
    /// Edge-preserving noise reduction strength, 0..100.
    pub denoise: u8,
    /// Stretches the tonal range so the darkest and brightest 0.5% of pixels
    /// reach black and white; colours keep their balance.
    pub auto_levels: bool,
    /// White balance, -100..100: cooler to warmer, and greener to pinker.
    pub temperature: i16,
    pub tint: i16,
    /// Saturation that spares colours that are already strong, -100..100.
    pub vibrance: i16,
    /// Brightness of only the light or only the dark parts, -100..100.
    pub highlights: i16,
    pub shadows: i16,
    /// Brown toning, 0..100.
    pub sepia: u8,
}
impl Adjustments {
    pub fn is_neutral(&self) -> bool {
        self == &Self::default()
    }
    /// True when nothing but sharpness, noise and auto levels is set.
    pub fn colour_neutral(&self) -> bool {
        Self {
            sharpen: 0,
            denoise: 0,
            auto_levels: false,
            ..self.clone()
        }
        .is_neutral()
    }
    pub fn validate(&self) -> Result<(), Error> {
        if !(-50..=50).contains(&self.exposure)
            || [
                self.contrast,
                self.saturation,
                self.temperature,
                self.tint,
                self.vibrance,
                self.highlights,
                self.shadows,
            ]
            .iter()
            .any(|v| !(-100..=100).contains(v))
            || self.sepia > 100
            || self.sharpen > 100
            || self.denoise > 100
        {
            return Err(Error::InvalidOptions(
                "Exposure must be -5..5 EV; sharpen, noise reduction and sepia 0..100; every other adjustment -100..100.".into(),
            ));
        }
        Ok(())
    }
}

/// How a watermark is turned and repeated.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct MarkLayout {
    /// Degrees anticlockwise, -180..180.
    pub angle: i16,
    /// Repeats the mark over the whole picture this many pixels apart, 10..2000;
    /// the position and margin are then unused.
    pub repeat_gap: Option<u16>,
}
impl MarkLayout {
    pub fn validate(&self) -> Result<(), Error> {
        if !(-180..=180).contains(&self.angle)
            || self.repeat_gap.is_some_and(|g| !(10..=2000).contains(&g))
        {
            return Err(Error::InvalidOptions(
                "A watermark turns by -180–180° and repeats 10–2000 pixels apart.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageWatermark {
    pub width_percent: u8,
    pub opacity: u8,
    pub anchor: Anchor,
    pub margin: u32,
    pub allow_upscale: bool,
    #[serde(default)]
    pub layout: MarkLayout,
}
impl ImageWatermark {
    pub fn validate(&self) -> Result<(), Error> {
        self.layout.validate()?;
        if !(1..=100).contains(&self.width_percent)
            || !(1..=100).contains(&self.opacity)
            || self.margin > MAX_DIMENSION
        {
            return Err(Error::InvalidOptions(
                "Image watermark needs width 1–100%, opacity 1–100 and a valid margin.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextWatermark {
    pub text: String,
    pub font_size: u16,
    pub opacity: u8,
    pub anchor: Anchor,
    pub margin: u32,
    pub colour: [u8; 3],
    #[serde(default)]
    pub layout: MarkLayout,
}
impl TextWatermark {
    pub fn validate(&self) -> Result<(), Error> {
        self.layout.validate()?;
        let text = self.text.replace("\r\n", "\n").replace('\r', "\n");
        if text.trim().is_empty()
            || text.len() > 2048
            || text.chars().count() > 512
            || text.lines().count() > 8
            || text.chars().any(|c| c.is_control() && c != '\n')
            || !(8..=512).contains(&self.font_size)
            || !(1..=100).contains(&self.opacity)
            || self.margin > MAX_DIMENSION
        {
            return Err(Error::InvalidOptions("Watermark needs visible text (up to 512 characters/8 lines), size 8–512 pixels, opacity 1–100 and a valid margin.".into()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WebpCompression {
    Lossless,
    Lossy,
}
/// WebP stores at most 16,383 pixels on each side.
pub const MAX_LOSSY_WEBP_PIXELS: u64 = 16_383 * 16_383;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum GifTransparency {
    Preserve {},
    Threshold { cutoff: u8 },
    Matte {},
}
impl FromStr for GifTransparency {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "preserve" => Ok(Self::Preserve {}),
            "threshold" => Ok(Self::Threshold { cutoff: 128 }),
            "matte" => Ok(Self::Matte {}),
            _ => Err("Choose GIF alpha preserve, threshold or matte.".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PngCompression {
    Fast,
    Balanced,
    High,
}
impl FromStr for PngCompression {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "fast" => Ok(Self::Fast),
            "balanced" => Ok(Self::Balanced),
            "high" => Ok(Self::High),
            _ => Err("Choose PNG compression fast, balanced or high.".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ColourPolicy {
    #[default]
    Preserve,
    Srgb,
}
impl FromStr for ColourPolicy {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "preserve" => Ok(Self::Preserve),
            "srgb" => Ok(Self::Srgb),
            _ => Err("Choose preserve or srgb.".into()),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetadataGroup {
    Authorship,
    Camera,
    CaptureTime,
    Location,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MetadataPolicy {
    pub authorship: bool,
    pub camera: bool,
    pub capture_time: bool,
    pub location: bool,
}
impl MetadataPolicy {
    pub fn any(&self) -> bool {
        self.authorship || self.camera || self.capture_time || self.location
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataField {
    pub value_truncated: bool,
    pub id: String,
    pub name: String,
    pub value: String,
    pub group: Option<MetadataGroup>,
    pub ifd: u16,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataReport {
    pub fields: Vec<MetadataField>,
    pub total_fields: u32,
    pub has_gps: bool,
    pub has_icc_profile: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Options {
    pub metadata: MetadataPolicy,
    pub name_template: Option<String>,
    pub name_index: u32,
    pub image_watermark: Option<ImageWatermark>,
    pub text_watermark: Option<TextWatermark>,
    pub colour_policy: ColourPolicy,
    pub canvas: Option<Canvas>,
    pub border: Option<Border>,
    pub adjustments: Adjustments,
    pub crop: Option<Crop>,
    /// Areas hidden before cropping and every later edit.
    pub redactions: Vec<Redaction>,
    /// JPEG or explicitly lossy WebP quality, 1–100.
    pub quality: Option<u8>,
    pub png_compression: Option<PngCompression>,
    pub webp_compression: Option<WebpCompression>,
    pub icon_sizes: Vec<u16>,
    pub gif_transparency: Option<GifTransparency>,
    /// Bounding box; resize keeps aspect ratio and never upscales by default.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Percentage of oriented/cropped dimensions; mutually exclusive with pixel bounds.
    pub resize_percent: Option<u16>,
    /// False requires both pixel dimensions and explicitly permits distortion.
    pub keep_aspect: bool,
    /// Enlargement is opt-in; normal interpolation does not create image detail.
    pub allow_upscale: bool,
    pub target_bytes: Option<u64>,
    pub min_quality: u8,
    pub allow_downscale: bool,
    pub background: [u8; 3],
    /// Clockwise: 0, 90, 180 or 270 degrees, after orientation normalization.
    pub rotate: u16,
    /// Tenths of a degree clockwise as the finished picture is seen, -450..450.
    /// Keeps the shape and trims the corners; happens after cropping.
    pub straighten: i16,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    /// Print resolution in pixels per inch, written to JPEG and PNG headers.
    /// Pixels are not resampled.
    pub dpi: Option<u16>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            metadata: MetadataPolicy::default(),
            name_template: None,
            name_index: 1,
            image_watermark: None,
            text_watermark: None,
            colour_policy: ColourPolicy::Preserve,
            canvas: None,
            border: None,
            adjustments: Adjustments::default(),
            crop: None,
            redactions: vec![],
            quality: None,
            png_compression: None,
            webp_compression: None,
            icon_sizes: vec![],
            gif_transparency: None,
            width: None,
            height: None,
            resize_percent: None,
            keep_aspect: true,
            allow_upscale: false,
            target_bytes: None,
            min_quality: 40,
            allow_downscale: false,
            background: [255, 255, 255],
            rotate: 0,
            straighten: 0,
            flip_horizontal: false,
            flip_vertical: false,
            dpi: None,
        }
    }
}
impl Options {
    pub fn validate(&self, to: Format) -> Result<(), Error> {
        if let Some(dpi) = self.dpi {
            if !matches!(to, Format::Jpeg | Format::Png) {
                return Err(Error::InvalidOptions(
                    "Print resolution can be set on JPEG and PNG files.".into(),
                ));
            }
            if !(crate::dpi::MIN_DPI..=crate::dpi::MAX_DPI).contains(&dpi) {
                return Err(Error::InvalidOptions(
                    "Print resolution must be 1 to 10,000 pixels per inch.".into(),
                ));
            }
        }
        if to == Format::Svg {
            return Err(Error::InvalidOptions(
                "SVG is an input format. Choose PNG, WebP or another raster output.".into(),
            ));
        }
        self.adjustments.validate()?;
        if self.webp_compression.is_some() && to != Format::Webp {
            return Err(Error::InvalidOptions(
                "WebP compression settings require WebP output.".into(),
            ));
        }

        if self.gif_transparency.is_some() && to != Format::Gif
            || matches!(
                self.gif_transparency,
                Some(GifTransparency::Threshold { cutoff: 0 })
            )
        {
            return Err(Error::InvalidOptions(
                "GIF transparency settings need GIF output and a cutoff from 1 to 255.".into(),
            ));
        }
        if to != Format::Png && self.png_compression.is_some() {
            return Err(Error::InvalidOptions(
                "PNG compression is available only for PNG output.".into(),
            ));
        }
        if !self.icon_sizes.is_empty()
            && (to != Format::Ico
                || self.icon_sizes.len() > 16
                || self.icon_sizes.iter().any(|size| !(1..=256).contains(size))
                || self
                    .icon_sizes
                    .iter()
                    .enumerate()
                    .any(|(index, size)| self.icon_sizes[..index].contains(size)))
        {
            return Err(Error::InvalidOptions(
                "Choose up to 16 distinct ICO sizes from 1 to 256 pixels, for ICO output only."
                    .into(),
            ));
        }
        if matches!(
            to,
            Format::Bmp | Format::Ico | Format::Gif | Format::Avif | Format::Jxl | Format::Heif
        ) && self.metadata.any()
        {
            return Err(Error::InvalidOptions(
                "This output format cannot retain EXIF metadata. Turn off retention or choose another format."
                    .into(),
            ));
        }
        if !(1..=1_000_000).contains(&self.name_index) {
            return Err(Error::InvalidOptions(
                "Filename sequence must start between 1 and 1000000.".into(),
            ));
        }
        if let Some(template) = &self.name_template {
            crate::naming::validate(template)?;
        }
        if let Some(mark) = &self.image_watermark {
            mark.validate()?;
        }
        if let Some(mark) = &self.text_watermark {
            mark.validate()?;
        }
        if self.canvas.as_ref().is_some_and(|v| {
            v.width == 0
                || v.height == 0
                || v.width > MAX_DIMENSION
                || v.height > MAX_DIMENSION
                || u64::from(v.width) * u64::from(v.height) > max_pixels()
        }) {
            return Err(Error::InvalidOptions(
                "Canvas dimensions exceed the supported image bounds.".into(),
            ));
        }
        if self
            .border
            .as_ref()
            .is_some_and(|v| v.width == 0 || v.width > MAX_DIMENSION / 2)
        {
            return Err(Error::InvalidOptions(
                "Border width must be positive and within image bounds.".into(),
            ));
        }
        if let Some(crop) = self.crop
            && (crop.width == 0
                || crop.height == 0
                || crop.width > MAX_DIMENSION
                || crop.height > MAX_DIMENSION
                || crop.x >= MAX_DIMENSION
                || crop.y >= MAX_DIMENSION)
        {
            return Err(Error::InvalidOptions(
                "Crop needs positive dimensions and coordinates within the image.".into(),
            ));
        }
        if self.quality.is_some_and(|q| q == 0 || q > 100)
            || self.min_quality == 0
            || self.min_quality > 100
        {
            return Err(Error::InvalidOptions(
                "Quality must be between 1 and 100.".into(),
            ));
        }
        let lossy_webp =
            to == Format::Webp && self.webp_compression == Some(WebpCompression::Lossy);
        if !matches!(to, Format::Jpeg | Format::Avif) && !lossy_webp && self.target_bytes.is_some()
        {
            return Err(Error::InvalidOptions(
                "Target-byte compression requires JPEG, AVIF or explicitly lossy WebP output."
                    .into(),
            ));
        }
        if !matches!(to, Format::Jpeg | Format::Avif | Format::Heif)
            && !(to == Format::Webp && self.webp_compression == Some(WebpCompression::Lossy))
            && self.quality.is_some()
        {
            return Err(Error::InvalidOptions(
                "Quality requires JPEG, AVIF, HEIC or explicitly lossy WebP output.".into(),
            ));
        }
        if self
            .target_bytes
            .is_some_and(|n| n == 0 || n > max_input_bytes())
        {
            return Err(Error::InvalidOptions(format!(
                "Target size must be from 1 byte to {} GB.",
                max_input_bytes().div_ceil(1 << 30)
            )));
        }
        let maximum_quality = self.quality.unwrap_or(match to {
            Format::Avif => crate::codec::AVIF_QUALITY,
            _ if lossy_webp => 80,
            _ => 90,
        });
        if self.target_bytes.is_some() && self.min_quality > maximum_quality {
            return Err(Error::InvalidOptions(
                "Minimum quality exceeds maximum quality.".into(),
            ));
        }
        for n in [self.width, self.height].into_iter().flatten() {
            if n == 0 || n > MAX_DIMENSION {
                return Err(Error::InvalidOptions(format!(
                    "Dimensions must be 1–{MAX_DIMENSION} pixels."
                )));
            }
        }
        if let Some(percent) = self.resize_percent {
            if percent == 0 || self.width.is_some() || self.height.is_some() || !self.keep_aspect {
                return Err(Error::InvalidOptions(
                    "Choose percentage or pixel dimensions, with proportions kept for percentages."
                        .into(),
                ));
            }
            if percent > 100 && !self.allow_upscale {
                return Err(Error::InvalidOptions(
                    "Enable enlargement for percentages above 100.".into(),
                ));
            }
        }
        if !self.keep_aspect && (self.width.is_none() || self.height.is_none()) {
            return Err(Error::InvalidOptions(
                "Exact resizing needs both width and height.".into(),
            ));
        }
        if !(-450..=450).contains(&self.straighten) {
            return Err(Error::InvalidOptions(
                "Straighten by -45 to 45 degrees.".into(),
            ));
        }
        if ![0, 90, 180, 270].contains(&self.rotate) {
            return Err(Error::InvalidOptions(
                "Rotation must be 0, 90, 180 or 270 degrees.".into(),
            ));
        }
        if self.redactions.len() > MAX_REDACTIONS {
            return Err(Error::InvalidOptions(format!(
                "Hide at most {MAX_REDACTIONS} areas in one image."
            )));
        }
        if self
            .redactions
            .iter()
            .any(|r| r.width == 0 || r.height == 0 || !(1..=100).contains(&r.strength))
        {
            return Err(Error::InvalidOptions(
                "Each hidden area needs a size, and a strength of 1–100.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub protocol: u8,
    pub input: PathBuf,
    pub to: Format,
    #[serde(default)]
    pub options: Options,
    pub output_dir: Option<PathBuf>,
    /// Trusted caller attachment. Studio resolves a native selection token.
    #[serde(default)]
    pub watermark_input: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum FileOperation {
    Checksum,
    Palette {
        colours: u8,
    },
    Metadata,
    AnimationInfo,
    ExtractFrame {
        index: u16,
    },
    ExtractFrames,
    /// A bounded PNG preview, for decoders that must not run inside the app.
    Preview {
        width: u16,
        height: u16,
        /// Actual pixels from this point on instead of the whole picture.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<DetailPoint>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRequest {
    pub protocol: u8,
    pub operation: FileOperation,
    pub input: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecksumInfo {
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationFrameInfo {
    pub index: u16,
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub delay_ms: u32,
    pub disposal: u8,
    pub transparent: bool,
    pub interlaced: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationInfo {
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    /// None means one playback; zero means infinite repeats.
    pub loop_count: Option<u16>,
    pub duration_ms: u64,
    pub frames: Vec<AnimationFrameInfo>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedFrame {
    pub output: PathBuf,
    pub index: u16,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub delay_ms: u32,
}

/// Stops a small file from filling a drive; a full drive is reported by itself.
pub const MAX_FRAME_EXPORT_BYTES: u64 = 64 * 1024 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedAnimationFrames {
    pub output: PathBuf,
    pub frames: u16,
    pub width: u32,
    pub height: u32,
    /// Total PNG and manifest bytes; filesystem overhead is excluded.
    pub bytes: u64,
}

/// The top left pixel of a part of a picture, as the picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailPoint {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug)]
pub struct ImagePreview {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub has_icc_profile: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PaletteColour {
    pub rgb: [u8; 3],
    pub hex: String,
    pub weight_percent: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Palette {
    pub colours: Vec<PaletteColour>,
    pub pixel_count: u64,
    pub visible_pixels: u64,
    pub colour_space: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Capability {
    pub id: String,
    pub input_formats: Vec<Format>,
    pub output_format: Format,
    pub description: String,
    pub supports_crop: bool,
    pub supports_metadata_retention: bool,
    pub supports_output_directory: bool,
    pub supports_name_template: bool,
    pub supports_text_watermark: bool,
    pub supports_image_watermark: bool,
    pub supports_icc: bool,
    pub supports_canvas: bool,
    pub supports_border: bool,
    pub supports_colour_adjustments: bool,
    pub supports_resize_percent: bool,
    pub supports_exact_resize: bool,
    pub supports_quality: bool,
    pub quality_requires_lossy: bool,
    pub webp_encoder: Option<String>,
    pub supports_icon_sizes: bool,
    pub gif_transparency: Vec<String>,
    pub png_compression: Vec<PngCompression>,
    pub webp_compression: Vec<WebpCompression>,
    pub lossy_webp_max_pixels: Option<u64>,
    pub supports_target_bytes: bool,
    pub target_requires_lossy: bool,
    pub animation: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u16,
    pub encoding: String,
    pub selected: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct ImageInfo {
    pub icon_images: Vec<IconImage>,
    pub format: Format,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub has_alpha: bool,
    pub has_icc_profile: bool,
    pub colour_editable: bool,
    pub orientation_normalized: bool,
    /// The picture moves. Tools for still pictures use its first frame.
    pub animated: bool,
    /// Pictures stored in the file, such as the pages of a TIFF scan.
    pub pictures: u32,
}
/// What tools for one still picture leave out of a file.
pub(crate) fn left_out(animated: bool, pictures: u32) -> Option<String> {
    if animated {
        Some("This picture moves. Only its first frame was used.".into())
    } else if pictures > 1 {
        Some(format!(
            "This file holds {pictures} pages or pictures. Only the first was used."
        ))
    } else {
        None
    }
}
impl ImageInfo {
    pub(crate) fn left_out(&self) -> Option<String> {
        left_out(self.animated, self.pictures)
    }
    /// The same for one of several files, which has to be named.
    pub(crate) fn left_out_of(&self, path: &std::path::Path) -> Option<String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.left_out().map(|note| format!("{name}: {note}"))
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Completed {
    pub icon_images: Vec<IconImage>,
    pub input: PathBuf,
    pub output: PathBuf,
    pub format: Format,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub quality: Option<u8>,
    pub gif_transparency: Option<GifTransparency>,
    pub png_compression: Option<PngCompression>,
    pub webp_compression: Option<WebpCompression>,
    pub duration_ms: u128,
    pub metadata_removed: bool,
    pub metadata_retained: Vec<String>,
    pub icc_preserved: bool,
    pub colour_converted: bool,
    /// What the result leaves out or changes, in sentences for the person.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<String>,
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Reading,
    Decoding,
    Transforming,
    Encoding,
    Validating,
    Committing,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    InvalidOptions(String),
    /// The format is recognised, but this platform has no codec for it.
    #[error("{0}")]
    CodecUnavailable(String),
    #[error("This operation was cancelled.")]
    Cancelled,
    #[error(
        "Working on this file would need more memory than Filewirl may use. Choose a smaller size or a smaller file. Nothing was saved."
    )]
    TooLarge,
    /// A limit the message names, with what can be done instead.
    #[error("{0}")]
    OverLimit(String),
    #[error(
        "This isn't a picture Filewirl can open. It reads JPEG, PNG, WebP, AVIF, HEIC, JPEG XL, JPEG 2000, TIFF, BMP, ICO, GIF and self-contained SVG pictures."
    )]
    Unsupported,
    #[error(
        "This GIF moves, and this tool would keep only its first frame. Use Edit a GIF to resize or shrink it, or Extract GIF frames."
    )]
    Animation,
    #[error(
        "This picture stores its colours in a way Filewirl can't read. Open it in the program that made it and save it as RGB."
    )]
    Colour,
    #[error(
        "No acceptable image fits the requested byte limit. Try a larger limit or allow smaller dimensions."
    )]
    TargetTooSmall,
    /// The system ended the engine or one of its helpers to free memory.
    #[error(
        "This computer ran out of memory. Close other programs or use a smaller file, then try again. Your files are unchanged."
    )]
    OutOfMemory,
    #[error("The source changed during processing. No result was committed.")]
    InputChanged,
    #[error("PDF processing failed: {0}")]
    Pdf(String),
    #[error("{0}")]
    PasswordRequired(String),
    #[error("The completed output failed validation.")]
    InvalidOutput,
    #[error("No safe output name is available.")]
    CollisionLimit,
    #[error("{}", io_message(.0))]
    Io(#[from] std::io::Error),
    #[error("{}", codec_message(.0))]
    Codec(image::ImageError),
}
/// A reader that ran out of data or met nonsense reports it as a file error,
/// but the system didn't refuse anything: the file itself is broken.
fn io_message(error: &std::io::Error) -> String {
    use std::io::ErrorKind as Kind;
    if let Some(message) = error.raw_os_error().and_then(system_refusal) {
        return message.into();
    }
    match error.kind() {
        Kind::InvalidData | Kind::UnexpectedEof if error.raw_os_error().is_none() => {
            "This file is damaged or incomplete and can't be read."
        }
        Kind::PermissionDenied => {
            "Access was refused. Check that you may open the file and save in that folder."
        }
        Kind::NotFound => "A file or folder is no longer there. It may have been moved.",
        Kind::StorageFull | Kind::QuotaExceeded => {
            "There isn't enough space on the drive. Free some space or save elsewhere."
        }
        Kind::ReadOnlyFilesystem => "That drive can only be read. Save in another folder.",
        _ => return format!("File access failed: {error}"),
    }
    .into()
}
/// Refusals with a remedy of their own on this system.
fn system_refusal(code: i32) -> Option<&'static str> {
    // macOS answers EPERM, not EACCES, when its privacy settings refuse a folder.
    #[cfg(target_os = "macos")]
    if code == libc::EPERM {
        return Some(
            "macOS did not allow access to this folder. Allow Filewirl in System Settings, Privacy & Security, Files and Folders, or choose another folder. Your files are unchanged.",
        );
    }
    #[cfg(windows)]
    match code {
        // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION
        32 | 33 => {
            return Some("Another program is using this file. Close it there and try again.");
        }
        // ERROR_FILENAME_EXCED_RANGE
        206 => {
            return Some(
                "The file name or folder path is too long for Windows. Use a shorter name or a folder nearer the drive.",
            );
        }
        // ERROR_CLOUD_FILE_*: provider not running, authentication failed, network
        // unavailable, unsuccessful, request aborted, provider terminated, timeout
        362 | 386 | 388 | 389 | 393 | 404 | 426 => {
            return Some(
                "This file is stored online and could not be fetched. Open OneDrive (or the app that syncs it), choose Always keep on this device, and try again.",
            );
        }
        _ => {}
    }
    let _ = code;
    None
}
/// Decoder internals ("failed to fill whole buffer") mean nothing to someone
/// holding a broken picture.
fn codec_message(error: &image::ImageError) -> String {
    match error {
        image::ImageError::Decoding(_) => "This image is damaged and can't be read.".into(),
        image::ImageError::Unsupported(e) => match e.kind() {
            image::error::UnsupportedErrorKind::GenericFeature(message) => message,
            _ => format!("The image could not be read or encoded: {e}"),
        },
        image::ImageError::IoError(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
            "This image is incomplete and can't be read.".into()
        }
        other => format!("The image could not be read or encoded: {other}"),
    }
}
/// Whether a program was ended because memory ran out. It has no chance to say
/// so itself: Linux and macOS end it with SIGKILL, which nothing else here sends
/// to a program that is still wanted, and Windows leaves a status.
pub fn ran_out_of_memory(status: std::process::ExitStatus) -> bool {
    #[cfg(unix)]
    return std::os::unix::process::ExitStatusExt::signal(&status) == Some(libc::SIGKILL);
    // STATUS_NO_MEMORY, STATUS_COMMITMENT_LIMIT
    #[cfg(windows)]
    return matches!(
        status.code().map(|c| c as u32),
        Some(0xC000_0017 | 0xC000_012D)
    );
    #[cfg(not(any(unix, windows)))]
    return false;
}
impl Error {
    /// A picture with more pixels than fit in memory, or a side no format holds.
    pub(crate) fn picture_size(width: u32, height: u32) -> Self {
        Self::OverLimit(format!(
            "This picture is {width} × {height} pixels. Filewirl works with pictures of up to {} million pixels and {MAX_DIMENSION} pixels a side.",
            max_pixels() / 1_000_000
        ))
    }
    pub(crate) fn result_size(width: u32, height: u32) -> Self {
        Self::OverLimit(format!(
            "The result would be {width} × {height} pixels. Filewirl makes pictures of up to {} million pixels and {MAX_DIMENSION} pixels a side.",
            max_pixels() / 1_000_000
        ))
    }
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::InvalidOptions(_) => "invalid_options",
            Self::CodecUnavailable(_) => "codec_unavailable",
            Self::Cancelled => "cancelled",
            Self::TooLarge | Self::OverLimit(_) | Self::OutOfMemory => "resource_limit",
            Self::Unsupported => "unsupported",
            Self::Animation => "animation_requires_engine",
            Self::Colour => "unsupported_colour",
            Self::TargetTooSmall => "target_unreachable",
            Self::InputChanged => "input_changed",
            Self::Pdf(_) => "pdf_failure",
            Self::PasswordRequired(_) => "password_required",
            Self::InvalidOutput => "invalid_output",
            Self::CollisionLimit => "output_collision",
            Self::Io(_) => "file_access",
            Self::Codec(_) => "image_error",
        }
    }
}

impl From<image::ImageError> for Error {
    fn from(error: image::ImageError) -> Self {
        if matches!(error, image::ImageError::Limits(_))
            || matches!(&error,image::ImageError::IoError(e) if e.kind()==std::io::ErrorKind::FileTooLarge)
        {
            Self::TooLarge
        } else {
            Self::Codec(error)
        }
    }
}

#[cfg(test)]
mod access_messages {
    use super::Error;
    fn said(code: i32) -> String {
        Error::from(std::io::Error::from_raw_os_error(code)).to_string()
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn a_privacy_refusal_names_the_setting_and_a_file_permission_does_not() {
        assert!(said(libc::EPERM).contains("Files and Folders"));
        assert!(said(libc::EACCES).starts_with("Access was refused."));
    }
    #[cfg(windows)]
    #[test]
    fn locked_long_and_online_only_files_each_have_a_remedy() {
        assert!(said(32).contains("Another program"));
        assert!(said(33).contains("Another program"));
        assert!(said(206).contains("too long"));
        assert!(said(362).contains("OneDrive"));
        assert!(said(388).contains("OneDrive"));
        assert!(said(5).starts_with("Access was refused."));
        // Thread-mode codes sit among the cloud ones and are not about files.
        assert!(!said(400).contains("OneDrive"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_refused_folder_says_so() {
        assert!(said(libc::EACCES).starts_with("Access was refused."));
        assert!(said(libc::EROFS).contains("can only be read"));
    }
}

#[cfg(test)]
mod limit_tests {
    /// Studio checks sizes while they are typed, against the same numbers.
    #[test]
    fn studio_accepts_exactly_the_sizes_the_engine_does() {
        let page = include_str!("../../../apps/studio/src/limits.ts").replace('_', "");
        for (name, value) in [
            ("MAXSIDE", u64::from(super::MAX_DIMENSION)),
            ("MAXBORDER", u64::from(super::MAX_DIMENSION / 2)),
            ("MINPIXELLIMIT", crate::resources::MIN_PICTURE_MEMORY / 8),
            ("MAXPAGESIDE", u64::from(crate::pdf_render::MAX_EXPORT_EDGE)),
            ("MAXPAGEPIXELS", crate::pdf_render::MAX_EXPORT_PIXELS),
        ] {
            assert!(page.contains(&format!("{name} = {value};")), "{name}");
        }
    }
}
