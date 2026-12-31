mod pdf;
mod pdf_edit;
mod worker_gate;
use clap::{Parser, Subcommand};
use filewirl_core::resources::{PerformanceMode, SystemResources, plan};
use filewirl_core::{
    Adjustments, Anchor, Border, Cancellation, Canvas, ColourPolicy, Crop, FileRequest, Format,
    GifTransparency, ImageWatermark, MarkLayout, Options, PngCompression, RedactStyle, Redaction,
    Request, TextWatermark, capabilities, checksum_with_progress, convert, inspect, palette,
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
};

#[derive(Parser)]
#[command(
    name = "filewirl",
    version,
    about = "Offline file tools. Outputs never overwrite existing files."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Show exact currently implemented conversion capabilities.
    Capabilities,
    /// Show how many files a batch would process at once on this computer, and
    /// the largest picture and PDF it takes.
    Resources {
        #[arg(long, default_value = "automatic")]
        performance: PerformanceMode,
        /// Estimated peak memory of one worker, in MiB.
        #[arg(long, default_value_t = 300)]
        worker_mib: u64,
    },
    /// Run a document, spreadsheet, data, archive, audio, video or file
    /// utility tool, such as `document-convert`, `archive-create` or
    /// `duplicates`. `filewirl tool --list` shows every tool id.
    Tool {
        /// A tool id; omit with --list.
        #[arg(required_unless_present = "list")]
        tool: Option<String>,
        inputs: Vec<PathBuf>,
        /// Target format as an extension, such as pdf, docx, csv, 7z or m4a.
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        /// Further settings as JSON, shared with Studio, such as '{"pretty":true}'.
        #[arg(long, default_value = "{}")]
        options: String,
        /// List the tool ids with their inputs and outputs.
        #[arg(long)]
        list: bool,
    },
    /// Combine ordered images into a verified PDF; JSON options are shared with Studio.
    ImagesToPdf {
        #[arg(required = true)]
        input: Vec<PathBuf>,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long, default_value = "{}")]
        options: String,
    },
    /// Combine images into one new image: a row, column, grid or labelled contact sheet.
    CombineImages {
        #[arg(required = true)]
        input: Vec<PathBuf>,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long, default_value = "{}")]
        options: String,
    },
    /// Print the combined sheet geometry for image sizes such as `640x480,300x600`.
    CombineLayout {
        #[arg(long)]
        dimensions: String,
        #[arg(long, default_value = "{}")]
        options: String,
    },
    /// Split one image into a folder of tiles: an even grid or fixed-size tiles.
    SplitImage {
        input: PathBuf,
        #[arg(long)]
        output_dir: Option<PathBuf>,
        #[arg(long, default_value = "{}")]
        options: String,
    },
    /// Print the tiles an image of `WIDTHxHEIGHT` splits into.
    SplitLayout {
        #[arg(long)]
        dimensions: String,
        #[arg(long, default_value = "{}")]
        options: String,
    },
    /// Inspect a supported static image without converting it.
    Inspect { input: PathBuf },
    /// Create a validated image beside the input, or in an existing directory.
    Convert(Box<ConvertArgs>),
    /// Calculate a streaming SHA-256 checksum.
    Checksum { input: PathBuf },
    /// Inspect bounded image metadata without changing the input.
    Metadata { input: PathBuf },
    /// Extract an alpha-weighted dominant sRGB palette without writing a file.
    Palette {
        input: PathBuf,
        #[arg(long, default_value_t = 5)]
        colours: u8,
    },
    /// Inspect bounded GIF animation frames and raw timing without writing files.
    AnimationInfo { input: PathBuf },
    /// Extract all composited GIF frames and a timing manifest into a new folder.
    ExtractFrames {
        input: PathBuf,
        #[arg(long)]
        output_dir: Option<PathBuf>,
    },
    /// Save an explicitly selected GIF frame as a new composited PNG.
    ExtractFrame {
        input: PathBuf,
        /// One-based frame number.
        #[arg(long, value_parser=clap::value_parser!(u16).range(1..))]
        frame: u16,
        #[arg(long)]
        output_dir: Option<PathBuf>,
    },
    /// Merge, reorder, rotate, extract or split PDF pages.
    Pdf {
        #[command(subcommand)]
        command: pdf::PdfCommand,
    },
    /// Bounded, versioned JSON stdin/stdout interface for native frontends.
    #[command(hide = true)]
    Worker,
}
#[derive(clap::Args)]
struct ConvertArgs {
    #[arg(required = true)]
    input: Vec<PathBuf>,
    /// How much of the computer a batch may use: automatic (default),
    /// resource-saver or maximum. Output quality is the same in every mode.
    #[arg(long, default_value = "automatic")]
    performance: PerformanceMode,
    /// The format to save: jpg, png, webp, tiff, bmp, gif, ico, avif, jxl or heic.
    #[arg(long)]
    to: Format,
    /// Crop oriented input pixels before resizing: X,Y,WIDTH,HEIGHT.
    #[arg(long, value_parser = parse_crop)]
    crop: Option<Crop>,
    /// Hide an area for good before any other edit: X,Y,WIDTH,HEIGHT in
    /// oriented input pixels. Repeat for more areas.
    #[arg(long, value_parser = parse_crop)]
    redact: Vec<Crop>,
    /// How hidden areas look: pixelate, blur or fill.
    #[arg(long, default_value = "pixelate", value_parser = parse_redact_style, requires = "redact")]
    redact_style: RedactStyle,
    /// Block size for pixelate and blur, 1–100.
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u8).range(1..=100), requires = "redact")]
    redact_strength: u8,
    /// Fill colour: RRGGBB.
    #[arg(long, default_value = "000000", value_parser = parse_background, requires = "redact")]
    redact_colour: [u8; 3],
    /// Text to stamp on the picture, up to 512 characters on 8 lines.
    #[arg(long)]
    watermark_text: Option<String>,
    /// Image selected locally as the watermark (never modified).
    #[arg(long)]
    watermark_image: Option<PathBuf>,
    /// Width of the picture watermark in percent of the picture, 1..100; 20 by default. It isn't enlarged past its own size without --watermark-image-upscale.
    #[arg(long, requires = "watermark_image")]
    watermark_image_width: Option<u8>,
    /// Opacity of the picture watermark, 1..100; 80 by default.
    #[arg(long, requires = "watermark_image")]
    watermark_image_opacity: Option<u8>,
    /// Where the picture watermark goes, such as center or top_left; bottom_right by default.
    #[arg(long, requires = "watermark_image")]
    watermark_image_anchor: Option<Anchor>,
    /// Pixels between the picture watermark and the edge; 24 by default.
    #[arg(long, requires = "watermark_image")]
    watermark_image_margin: Option<u32>,
    /// Let the picture watermark grow past its own size.
    #[arg(long, requires = "watermark_image")]
    watermark_image_upscale: bool,
    /// Text size in pixels, 8..512; 32 by default.
    #[arg(long, requires = "watermark_text")]
    watermark_size: Option<u16>,
    /// Opacity of the text, 1..100; 80 by default.
    #[arg(long, requires = "watermark_text")]
    watermark_opacity: Option<u8>,
    /// Where the text goes, such as center or top_left; bottom_right by default.
    #[arg(long, requires = "watermark_text")]
    watermark_anchor: Option<Anchor>,
    /// Pixels between the text and the edge; 24 by default.
    #[arg(long, requires = "watermark_text")]
    watermark_margin: Option<u32>,
    /// Text colour: RRGGBB; white by default.
    #[arg(long, requires="watermark_text", value_parser=parse_background)]
    watermark_colour: Option<[u8; 3]>,
    /// Keep the original ICC profile, or explicitly convert to sRGB.
    #[arg(long, default_value = "preserve")]
    colour_policy: ColourPolicy,
    /// Resize the canvas: WIDTHxHEIGHT; smaller canvases clip edges.
    #[arg(long, value_parser=parse_dimensions)]
    canvas: Option<[u32; 2]>,
    /// Where the picture sits on the new canvas, such as top_left; center by default.
    #[arg(long, requires = "canvas")]
    canvas_anchor: Option<Anchor>,
    /// RRGGBB, RRGGBBAA, or transparent.
    #[arg(long, requires="canvas", value_parser=parse_rgba)]
    canvas_background: Option<[u8; 4]>,
    /// Border width in pixels.
    #[arg(long)]
    border: Option<u32>,
    /// Border colour: RRGGBB, RRGGBBAA, or transparent; white by default.
    #[arg(long, requires="border", value_parser=parse_rgba)]
    border_colour: Option<[u8; 4]>,
    /// Convert to grayscale using linear-light luminance.
    #[arg(long)]
    grayscale: bool,
    /// Exposure in EV, -5..5 in increments of 0.1.
    #[arg(long, default_value="0", value_parser=parse_exposure, allow_negative_numbers=true)]
    exposure: i16,
    /// Contrast, -100..100.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    contrast: i16,
    /// Saturation, -100..100; -100 leaves no colour.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    saturation: i16,
    /// White balance, -100 (cooler) to 100 (warmer).
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    temperature: i16,
    /// White balance, -100 (greener) to 100 (pinker).
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    tint: i16,
    /// Saturation that spares strong colours, -100..100.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    vibrance: i16,
    /// Brightness of the light parts, -100..100.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    highlights: i16,
    /// Brightness of the dark parts, -100..100.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    shadows: i16,
    /// Brown toning, 0..100.
    #[arg(long, default_value_t = 0)]
    sepia: u8,
    /// Straighten by -45 to 45 degrees clockwise, in steps of 0.1; the corners
    /// are trimmed so none are empty.
    #[arg(long, default_value = "0", value_parser=parse_straighten, allow_negative_numbers = true)]
    straighten: i16,
    /// Turn the text and image watermark anticlockwise, in degrees.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    watermark_angle: i16,
    /// Repeat the watermark over the whole picture, this many pixels apart.
    #[arg(long)]
    watermark_repeat: Option<u16>,
    /// Print resolution in pixels per inch for JPEG or PNG output; pixels are not resampled.
    #[arg(long)]
    dpi: Option<u16>,
    /// Sharpen edges, 0..100.
    #[arg(long, default_value_t = 0)]
    sharpen: u8,
    /// Reduce noise while keeping edges, 0..100.
    #[arg(long, default_value_t = 0)]
    denoise: u8,
    /// Stretch the tonal range automatically.
    #[arg(long)]
    auto_levels: bool,
    /// JPEG background in sRGB: RRGGBB or #RRGGBB.
    #[arg(long, default_value="ffffff", value_parser=parse_background)]
    background: [u8; 3],
    /// Encoding quality, 1..100, for the formats that lose detail.
    #[arg(long)]
    quality: Option<u8>,
    /// Lossless PNG encoding effort: fast, balanced or high. PNG output only.
    #[arg(long)]
    png_compression: Option<PngCompression>,
    /// Explicitly use lossy WebP RGB compression; --quality defaults to 80.
    #[arg(long)]
    webp_lossy: bool,
    /// Square ICO sizes, 1–256 pixels each; contain and centre the image.
    #[arg(long,value_delimiter=',',num_args=1..)]
    icon_sizes: Vec<u16>,
    /// GIF alpha: preserve binary transparency, threshold, or matte background.
    #[arg(long)]
    gif_alpha: Option<GifTransparency>,
    /// Opacity, 1..255, from which --gif-alpha threshold makes a pixel solid; 128 by default.
    #[arg(long, requires = "gif_alpha")]
    gif_cutoff: Option<u8>,
    /// New width in pixels; the height follows unless it is given too.
    #[arg(long)]
    width: Option<u32>,
    /// New height in pixels; the width follows unless it is given too.
    #[arg(long)]
    height: Option<u32>,
    /// Scale oriented/cropped dimensions; excludes --width/--height.
    #[arg(long, conflicts_with_all = ["width", "height", "exact_size"])]
    resize_percent: Option<u16>,
    /// Use exact pixel dimensions; may distort the image.
    #[arg(long, requires_all = ["width", "height"])]
    exact_size: bool,
    /// Permit enlargement, subject to image resource limits.
    #[arg(long)]
    allow_upscale: bool,
    /// Maximum encoded bytes, including metadata; JPEG, AVIF or lossy WebP.
    #[arg(long)]
    target_bytes: Option<u64>,
    /// As --target-bytes in units: 100KB, 200KB, 500KB, 1MB or any other
    /// size. KB is 1,000 bytes and MB 1,000,000, as in Studio.
    #[arg(long, value_parser = parse_size, conflicts_with = "target_bytes")]
    target_size: Option<u64>,
    /// The lowest quality a size limit may use, 1..100.
    #[arg(long, default_value_t = 40)]
    min_quality: u8,
    /// Let a size limit make the picture smaller in pixels too.
    #[arg(long)]
    allow_downscale: bool,
    /// Turn clockwise by 90, 180 or 270 degrees.
    #[arg(long, default_value_t = 0)]
    rotate: u16,
    /// Mirror left to right.
    #[arg(long)]
    flip_horizontal: bool,
    /// Mirror top to bottom.
    #[arg(long)]
    flip_vertical: bool,
    /// An existing folder for the results; beside each original by default.
    #[arg(long)]
    output_dir: Option<PathBuf>,
    /// Filename stem using {name}, {width}, {height}, {format} and n in braces for the file number; extension is added.
    #[arg(long)]
    name_template: Option<String>,
    /// Keep the author and copyright fields.
    #[arg(long)]
    keep_authorship: bool,
    /// Keep the camera and lens fields.
    #[arg(long)]
    keep_camera: bool,
    /// Keep when the picture was taken.
    #[arg(long)]
    keep_capture_time: bool,
    /// Retain GPS fields, including their timestamps.
    #[arg(long)]
    keep_gps: bool,
    /// The first file number for --name-template.
    #[arg(long, default_value_t = 1)]
    start_number: u32,
    /// Print one JSON object for each file.
    #[arg(long)]
    json: bool,
}
fn parse_size(value: &str) -> Result<u64, String> {
    let text = value.trim().to_ascii_uppercase();
    let (number, unit) = if let Some(n) = text.strip_suffix("KB") {
        (n, 1_000.0)
    } else if let Some(n) = text.strip_suffix("MB") {
        (n, 1_000_000.0)
    } else {
        (text.strip_suffix('B').unwrap_or(&text), 1.0)
    };
    number
        .trim()
        .parse::<f64>()
        .ok()
        .map(|n| n * unit)
        .filter(|n| n.is_finite() && *n >= 1.0 && *n < 1e15)
        .map(|n| n as u64)
        .ok_or_else(|| "Give a size such as 200KB, 1.5MB or a number of bytes.".into())
}
fn parse_dimensions(value: &str) -> Result<[u32; 2], String> {
    let (width, height) = value
        .split_once('x')
        .ok_or("Use WIDTHxHEIGHT.".to_string())?;
    Ok([
        width
            .parse()
            .map_err(|_| "Use whole canvas dimensions.".to_string())?,
        height
            .parse()
            .map_err(|_| "Use whole canvas dimensions.".to_string())?,
    ])
}
fn parse_rgba(value: &str) -> Result<[u8; 4], String> {
    if value == "transparent" {
        return Ok([0, 0, 0, 0]);
    }
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() == 6 {
        let rgb = parse_background(value)?;
        return Ok([rgb[0], rgb[1], rgb[2], 255]);
    }
    if value.len() != 8 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Use RRGGBB, RRGGBBAA, or transparent.".into());
    }
    Ok([
        u8::from_str_radix(&value[0..2], 16).unwrap(),
        u8::from_str_radix(&value[2..4], 16).unwrap(),
        u8::from_str_radix(&value[4..6], 16).unwrap(),
        u8::from_str_radix(&value[6..8], 16).unwrap(),
    ])
}
fn parse_straighten(value: &str) -> Result<i16, String> {
    let message = "Straighten by -45 to 45 degrees in steps of 0.1.";
    let tenths = value.parse::<f64>().map_err(|_| message)? * 10.;
    if !(-450. ..=450.).contains(&tenths) || (tenths - tenths.round()).abs() > 1e-6 {
        return Err(message.into());
    }
    Ok(tenths.round() as i16)
}
fn parse_exposure(value: &str) -> Result<i16, String> {
    let ev = value
        .parse::<f32>()
        .map_err(|_| "Use exposure -5..5 EV in steps of 0.1.".to_string())?;
    if !ev.is_finite()
        || !(-5.0..=5.0).contains(&ev)
        || (ev * 10. - (ev * 10.).round()).abs() > 0.0001
    {
        return Err("Use exposure -5..5 EV in steps of 0.1.".into());
    }
    Ok((ev * 10.).round() as i16)
}
fn parse_background(value: &str) -> Result<[u8; 3], String> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Use an sRGB background: RRGGBB or #RRGGBB.".into());
    }
    Ok([
        u8::from_str_radix(&value[0..2], 16).unwrap(),
        u8::from_str_radix(&value[2..4], 16).unwrap(),
        u8::from_str_radix(&value[4..6], 16).unwrap(),
    ])
}
fn parse_redact_style(value: &str) -> Result<RedactStyle, String> {
    match value {
        "pixelate" => Ok(RedactStyle::Pixelate),
        "blur" => Ok(RedactStyle::Blur),
        "fill" => Ok(RedactStyle::Fill),
        _ => Err("Use pixelate, blur or fill.".into()),
    }
}
fn parse_crop(value: &str) -> Result<Crop, String> {
    let values = value
        .split(',')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Use whole pixels: X,Y,WIDTH,HEIGHT.".to_string())?;
    match values.as_slice() {
        &[x, y, width, height] if width > 0 && height > 0 => Ok(Crop {
            x,
            y,
            width,
            height,
        }),
        _ => Err("Use X,Y,WIDTH,HEIGHT with positive dimensions.".into()),
    }
}
fn safe_message(error: impl std::fmt::Display) -> String {
    error
        .to_string()
        .chars()
        .filter(|c| !c.is_control())
        .take(1000)
        .collect()
}
fn emit(value: &Value) {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    if serde_json::to_writer(&mut out, value).is_err() {
        return;
    }
    let _ = writeln!(out);
    let _ = out.flush();
}
#[global_allocator]
static MEMORY: filewirl_core::memory::Capped = filewirl_core::memory::Capped;
fn out_of_memory() {
    emit(
        &json!({"protocol":1,"event":"failed","error":"resource_limit","message":"This file needs more memory than Filewirl allows. Nothing was saved."}),
    );
    std::process::exit(1);
}
fn main() -> ExitCode {
    // Windows gives the main thread 1 MiB, which the command parser alone can
    // overrun; run on a thread with the 8 MiB the other systems give.
    if cfg!(windows) {
        let thread = std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(engine)
            .expect("start the engine thread");
        return thread.join().unwrap_or(ExitCode::FAILURE);
    }
    let code = engine();
    // The usual way out would free what macOS's video system still holds.
    #[cfg(target_os = "macos")]
    if filewirl_core::video_system_stuck() {
        // SAFETY: ends the process; every reply is flushed when written.
        unsafe { libc::_exit(i32::from(code != ExitCode::SUCCESS)) }
    }
    code
}

fn engine() -> ExitCode {
    filewirl_core::memory::limit(filewirl_core::resources::process_ceiling(), out_of_memory);
    // Before anything else: this process may be a picture decoder child.
    filewirl_core::isolate_decoders();
    let cli = Cli::parse();
    let cancel = Arc::new(Cancellation::default());
    let c = cancel.clone();
    if let Err(error) = ctrlc::set_handler(move || {
        c.cancel();
        insist();
    }) {
        eprintln!(
            "Could not install cancellation handler: {}",
            safe_message(error)
        );
        return ExitCode::FAILURE;
    }
    // Any command can be cancelled through the file a host names, which is how
    // a process with no console (Studio on Windows) asks it to stop.
    watch_cancel_file(cancel.clone());
    match cli.command {
        Command::Pdf { command } => pdf::run(command, &cancel),
        Command::Tool {
            tool,
            inputs,
            to,
            output_dir,
            options,
            list,
        } => run_tool(tool, inputs, to, output_dir, &options, list, &cancel),
        Command::ImagesToPdf {
            input,
            output_dir,
            options,
        } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    return ExitCode::FAILURE;
                }
            };
            let options = match serde_json::from_str::<filewirl_core::ImagePdfOptions>(&options) {
                Ok(v) => v,
                Err(_) => {
                    emit(
                        &json!({"error":"invalid_options","message":"Expected typed image-to-PDF options."}),
                    );
                    return ExitCode::FAILURE;
                }
            };
            let request = filewirl_core::ImagePdfRequest {
                protocol: 1,
                operation: filewirl_core::ImagePdfOperation::ImagesToPdf,
                inputs: input
                    .into_iter()
                    .map(|input| filewirl_core::PdfImageInput { input, rotate: 0 })
                    .collect(),
                options,
                output_dir,
            };
            match filewirl_core::images_to_pdf(&request, &cancel, &|_| {}) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    emit(&json!({"error":e.code(),"message":safe_message(&e)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::CombineImages {
            input,
            output_dir,
            options,
        } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    return ExitCode::FAILURE;
                }
            };
            let options = match serde_json::from_str::<filewirl_core::CombineOptions>(&options) {
                Ok(v) => v,
                Err(_) => {
                    emit(
                        &json!({"error":"invalid_options","message":"Expected typed combine options."}),
                    );
                    return ExitCode::FAILURE;
                }
            };
            let request = filewirl_core::CombineRequest {
                protocol: 1,
                operation: filewirl_core::CombineOperation::CombineImages,
                inputs: input,
                options,
                output_dir,
            };
            match filewirl_core::combine_images(&request, &cancel, &|_| {}) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    emit(&json!({"error":e.code(),"message":safe_message(&e)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::CombineLayout {
            dimensions,
            options,
        } => {
            let parsed = dimensions
                .split(',')
                .map(|pair| {
                    let (w, h) = pair.trim().split_once('x')?;
                    Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
                })
                .collect::<Option<Vec<_>>>();
            let (Some(dimensions), Ok(options)) = (
                parsed,
                serde_json::from_str::<filewirl_core::CombineOptions>(&options),
            ) else {
                emit(
                    &json!({"error":"invalid_options","message":"Expected WIDTHxHEIGHT pairs and typed combine options."}),
                );
                return ExitCode::FAILURE;
            };
            match filewirl_core::combine_layout(&dimensions, &options) {
                Ok(sheet) => {
                    emit(&json!(sheet));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    emit(&json!({"error":e.code(),"message":safe_message(&e)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::SplitImage {
            input,
            output_dir,
            options,
        } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    return ExitCode::FAILURE;
                }
            };
            let Ok(options) = serde_json::from_str::<filewirl_core::SplitOptions>(&options) else {
                emit(&json!({"error":"invalid_options","message":"Expected typed split options."}));
                return ExitCode::FAILURE;
            };
            let request = filewirl_core::SplitRequest {
                protocol: 1,
                operation: filewirl_core::SplitOperation::SplitImage,
                input,
                options,
                output_dir,
            };
            match filewirl_core::split_image(&request, &cancel, &|_| {}) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    emit(&json!({"error":e.code(),"message":safe_message(&e)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::SplitLayout {
            dimensions,
            options,
        } => {
            let size = dimensions
                .trim()
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)));
            let (Some((width, height)), Ok(options)) = (
                size,
                serde_json::from_str::<filewirl_core::SplitOptions>(&options),
            ) else {
                emit(
                    &json!({"error":"invalid_options","message":"Expected WIDTHxHEIGHT and typed split options."}),
                );
                return ExitCode::FAILURE;
            };
            match filewirl_core::split_layout(width, height, &options) {
                Ok(plan) => {
                    emit(&json!(plan));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    emit(&json!({"error":e.code(),"message":safe_message(&e)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::AnimationInfo { input } => match filewirl_core::inspect_animation(&input, &cancel)
        {
            Ok(info) => {
                emit(&json!(info));
                ExitCode::SUCCESS
            }
            Err(error) => {
                emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                ExitCode::FAILURE
            }
        },
        Command::ExtractFrames { input, output_dir } => {
            match filewirl_core::extract_animation_frames(&input, output_dir.as_deref(), &cancel) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::ExtractFrame {
            input,
            frame,
            output_dir,
        } => match filewirl_core::extract_animation_frame(
            &input,
            frame - 1,
            output_dir.as_deref(),
            &cancel,
        ) {
            Ok(result) => {
                emit(&json!(result));
                ExitCode::SUCCESS
            }
            Err(error) => {
                emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                ExitCode::FAILURE
            }
        },
        Command::Resources {
            performance,
            worker_mib,
        } => {
            let system = SystemResources::detect();
            let chosen = plan(performance, system, worker_mib.saturating_mul(1024 * 1024));
            emit(&json!({
                "performance": performance,
                "workers": chosen.workers,
                "preview_edge": chosen.preview_edge,
                "cpus": system.cpus,
                "total_memory": system.total_memory,
                "available_memory": system.available_memory,
                "max_picture_pixels": filewirl_core::max_pixels(),
                "max_picture_bytes": filewirl_core::max_input_bytes(),
                "max_pdf_bytes": filewirl_core::max_pdf_bytes(),
            }));
            ExitCode::SUCCESS
        }
        Command::Capabilities => {
            emit(
                &json!({"protocol":1,"tools":filewirl_core::tool_capabilities(),"system_media":filewirl_core::files::system_media_available(),"ocr_languages":filewirl_core::ocr_languages(),"svg_input":{"input_only":true,"rasterization":"natural_dimensions_96_dpi_before_pixel_edits","max_input_bytes":filewirl_core::MAX_SVG_INPUT_BYTES,"max_pixels":filewirl_core::MAX_SVG_PIXELS,"max_xml_nodes":filewirl_core::MAX_SVG_NODES,"max_depth":filewirl_core::MAX_SVG_DEPTH,"max_expanded_nodes":filewirl_core::MAX_SVG_EXPANDED_NODES,"font":"Filewirl Sans","external_resources":false,"embedded_images":true,"animation":false},"capabilities":capabilities(),"file_tools":[{"id":"file.sha256","algorithm":"sha256","streaming":true,"writes_files":false}],"animation_tools":[{"id":"gif.extract_frames","output_format":"png","timing_manifest":true,"max_output_bytes":filewirl_core::MAX_FRAME_EXPORT_BYTES,"exclusive_folder_commit":true,"platforms":["macos","windows","linux"]},{"id":"gif.inspect","max_frames":65535,"max_canvas_pixels":filewirl_core::MAX_GIF_PIXELS,"writes_files":false},{"id":"gif.extract_frame","output_format":"png","explicit_frame":true,"preserves_animation":false}],"image_tools":[{"id":"image.palette","input_formats":Format::inputs(),"min_colours":1,"max_colours":16,"colour_space":"srgb","alpha_weighted":true,"writes_files":false},{"id":"image.metadata","input_formats":Format::inputs(),"writes_files":false,"field_limit":256}]}),
            );
            ExitCode::SUCCESS
        }
        Command::Inspect { input } => match inspect(&input, &cancel) {
            Ok(info) => {
                emit(&json!(info));
                ExitCode::SUCCESS
            }
            Err(error) => {
                emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                ExitCode::FAILURE
            }
        },
        Command::Metadata { input } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    return ExitCode::FAILURE;
                }
            };
            match filewirl_core::inspect_metadata(&input, &cancel) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::Palette { input, colours } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    return ExitCode::FAILURE;
                }
            };
            match palette(&input, colours, &cancel) {
                Ok(result) => {
                    emit(&json!(result));
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(error)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::Checksum { input } => {
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                    return ExitCode::FAILURE;
                }
            };
            match checksum_with_progress(&input, &cancel, |_, _| {}) {
                Ok(result) => {
                    emit(
                        &json!({"algorithm":"sha256","sha256":result.sha256,"bytes":result.bytes,"input":input}),
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                    ExitCode::FAILURE
                }
            }
        }
        Command::Worker => worker(&cancel),
        Command::Convert(args) => {
            let ConvertArgs {
                input,
                performance,
                to,
                crop,
                redact,
                redact_style,
                redact_strength,
                redact_colour,
                watermark_image,
                watermark_image_width,
                watermark_image_opacity,
                watermark_image_anchor,
                watermark_image_margin,
                watermark_image_upscale,
                watermark_text,
                watermark_size,
                watermark_opacity,
                watermark_anchor,
                watermark_margin,
                watermark_colour,
                colour_policy,
                canvas,
                canvas_anchor,
                canvas_background,
                border,
                border_colour,
                grayscale,
                exposure,
                contrast,
                saturation,
                sharpen,
                denoise,
                auto_levels,
                temperature,
                tint,
                vibrance,
                highlights,
                shadows,
                sepia,
                straighten,
                watermark_angle,
                watermark_repeat,
                dpi,
                background,
                quality,
                png_compression,
                webp_lossy,
                icon_sizes,
                mut gif_alpha,
                gif_cutoff,
                width,
                height,
                resize_percent,
                exact_size,
                allow_upscale,
                target_bytes,
                target_size,
                min_quality,
                allow_downscale,
                rotate,
                flip_horizontal,
                flip_vertical,
                output_dir,
                name_template,
                keep_authorship,
                keep_camera,
                keep_capture_time,
                keep_gps,
                start_number,
                json: as_json,
            } = *args;
            if let Some(cutoff) = gif_cutoff {
                match gif_alpha.as_mut() {
                    Some(GifTransparency::Threshold { cutoff: value }) => *value = cutoff,
                    _ => {
                        emit(
                            &json!({"error":"invalid_options","message":"--gif-cutoff requires --gif-alpha threshold."}),
                        );
                        return ExitCode::FAILURE;
                    }
                }
            }
            let layout = MarkLayout {
                angle: watermark_angle,
                repeat_gap: watermark_repeat,
            };
            let options = Options {
                metadata: filewirl_core::MetadataPolicy {
                    authorship: keep_authorship,
                    camera: keep_camera,
                    capture_time: keep_capture_time,
                    location: keep_gps,
                },
                name_template,
                name_index: start_number,
                image_watermark: watermark_image.as_ref().map(|_| ImageWatermark {
                    width_percent: watermark_image_width.unwrap_or(20),
                    opacity: watermark_image_opacity.unwrap_or(80),
                    anchor: watermark_image_anchor.unwrap_or(Anchor::BottomRight),
                    margin: watermark_image_margin.unwrap_or(24),
                    allow_upscale: watermark_image_upscale,
                    layout,
                }),
                text_watermark: watermark_text.map(|text| TextWatermark {
                    text,
                    font_size: watermark_size.unwrap_or(32),
                    opacity: watermark_opacity.unwrap_or(80),
                    anchor: watermark_anchor.unwrap_or(Anchor::BottomRight),
                    margin: watermark_margin.unwrap_or(24),
                    colour: watermark_colour.unwrap_or([255, 255, 255]),
                    layout,
                }),
                colour_policy,
                canvas: canvas.map(|size| Canvas {
                    width: size[0],
                    height: size[1],
                    anchor: canvas_anchor.unwrap_or_default(),
                    background: canvas_background.unwrap_or([0, 0, 0, 0]),
                }),
                border: border.map(|width| Border {
                    width,
                    colour: border_colour.unwrap_or([255, 255, 255, 255]),
                }),
                adjustments: Adjustments {
                    grayscale,
                    exposure,
                    contrast,
                    saturation,
                    sharpen,
                    denoise,
                    auto_levels,
                    temperature,
                    tint,
                    vibrance,
                    highlights,
                    shadows,
                    sepia,
                },
                straighten,
                background,
                crop,
                redactions: redact
                    .into_iter()
                    .map(|r| Redaction {
                        x: r.x,
                        y: r.y,
                        width: r.width,
                        height: r.height,
                        style: redact_style,
                        strength: redact_strength,
                        colour: redact_colour,
                    })
                    .collect(),
                quality,
                png_compression,
                webp_compression: webp_lossy.then_some(filewirl_core::WebpCompression::Lossy),
                icon_sizes,
                gif_transparency: gif_alpha,
                width,
                height,
                resize_percent,
                keep_aspect: !exact_size,
                allow_upscale,
                target_bytes: target_bytes.or(target_size),
                min_quality,
                allow_downscale,
                rotate,
                flip_horizontal,
                flip_vertical,
                dpi,
            };
            if let Err(error) = options.validate(to) {
                emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                return ExitCode::FAILURE;
            }
            if u32::try_from(input.len().saturating_sub(1))
                .ok()
                .and_then(|count| start_number.checked_add(count))
                .is_none_or(|n| n > 1_000_000)
            {
                emit(
                    &json!({"error":"invalid_options","message":"Filename sequence exceeds its supported range."}),
                );
                return ExitCode::FAILURE;
            }
            let _lease = match worker_gate::acquire(&cancel) {
                Ok(lease) => lease,
                Err(error) => {
                    emit(&json!({"error":error.code(),"message":safe_message(&error)}));
                    return ExitCode::FAILURE;
                }
            };
            // Files at once: the performance mode, the cores and the memory
            // the largest image is expected to need.
            let largest = input
                .iter()
                .filter_map(|path| inspect(path, &cancel).ok())
                .map(|info| u64::from(info.width) * u64::from(info.height) * 12 + 64 * 1024 * 1024)
                .max()
                .unwrap_or(0);
            let workers = plan(performance, SystemResources::detect(), largest)
                .workers
                .min(input.len())
                .max(1);
            struct Slot {
                ok: bool,
                line: Option<String>,
                json: Value,
            }
            let total = input.len();
            let queue = std::sync::Mutex::new(input.into_iter().enumerate());
            // Finished files are reported in the order they were given.
            let ready = std::sync::Mutex::new((
                0usize,
                (0..total).map(|_| None).collect::<Vec<Option<Slot>>>(),
                Vec::new(),
                false,
            ));
            let run = |index: usize, source: PathBuf| -> Slot {
                let mut options = options.clone();
                options.name_index = start_number + index as u32;
                let request = Request {
                    protocol: 1,
                    input: source.clone(),
                    to,
                    options,
                    output_dir: output_dir.clone(),
                    watermark_input: watermark_image.clone(),
                };
                match convert(&request, &cancel, &|_| {}) {
                    Ok(result) => Slot {
                        ok: true,
                        line: Some(
                            std::iter::once(format!(
                                "Saved {} ({} bytes)",
                                safe_message(result.output.display()),
                                result.output_bytes
                            ))
                            .chain(
                                result
                                    .notices
                                    .iter()
                                    .map(|n| format!("  {}", safe_message(n))),
                            )
                            .collect::<Vec<_>>()
                            .join("\n"),
                        ),
                        json: json!({"ok":true,"result":result}),
                    },
                    Err(error) => Slot {
                        ok: false,
                        line: Some(format!(
                            "{}: {}",
                            safe_message(source.display()),
                            safe_message(&error)
                        )),
                        json: json!({"ok":false,"input":source,"error":error.code(),"message":safe_message(&error)}),
                    },
                }
            };
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    scope.spawn(|| {
                        loop {
                            if cancel.check().is_err() {
                                break;
                            }
                            let Some((index, source)) = queue.lock().unwrap().next() else {
                                break;
                            };
                            let slot = run(index, source);
                            let mut guard = ready.lock().unwrap();
                            guard.1[index] = Some(slot);
                            while guard.0 < total && guard.1[guard.0].is_some() {
                                let next = guard.0;
                                let slot = guard.1[next].take().unwrap();
                                guard.0 += 1;
                                if !slot.ok {
                                    guard.3 = true;
                                }
                                if !as_json && let Some(line) = &slot.line {
                                    if slot.ok {
                                        let _ = writeln!(std::io::stdout(), "{line}");
                                    } else {
                                        eprintln!("{line}")
                                    }
                                }
                                guard.2.push(slot.json);
                            }
                        }
                    });
                }
            });
            let (_, _, outcomes, failed) = ready.into_inner().unwrap();
            if as_json {
                emit(&json!({"protocol":1,"results":outcomes}))
            }
            // Files not reached before a cancellation were not converted.
            if failed || cancel.check().is_err() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}
/// A host that can't signal the engine (Studio on Windows, where the worker has
/// no console) names a file in FILEWIRL_CANCEL_FILE and creates it to cancel.
fn watch_cancel_file(cancel: Arc<Cancellation>) {
    let Some(path) = std::env::var_os("FILEWIRL_CANCEL_FILE").map(PathBuf::from) else {
        return;
    };
    std::thread::spawn(move || {
        while !path.exists() {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        cancel.cancel();
        insist();
    });
}
/// How long a cancelled job may take to reach a safe point.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(15);
/// A system decoder can stay inside one damaged picture for good, where no
/// request reaches it. After [`PATIENCE`] the engine stops anyway. Results are
/// put in place in one step at the end, so nothing half-made is left behind
/// under a result's name.
fn insist() {
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            std::thread::sleep(PATIENCE);
            emit(
                &json!({"protocol":1,"event":"failed","error":"cancelled","message":safe_message(&filewirl_core::Error::Cancelled)}),
            );
            std::process::exit(130);
        });
    });
}

fn worker(cancel: &Cancellation) -> ExitCode {
    let mut bytes = Vec::new();
    if std::io::stdin()
        .take(filewirl_core::MAX_WORKER_REQUEST as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > filewirl_core::MAX_WORKER_REQUEST
    {
        emit(
            &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Worker request exceeds the 4 MiB limit or could not be read."}),
        );
        return ExitCode::FAILURE;
    }
    let operation = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|value| {
            value
                .get("operation")
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
    match operation.as_deref() {
        Some("images_to_pdf") => return image_pdf_worker(&bytes, cancel),
        Some("combine_images") => return combine_worker(&bytes, cancel),
        Some("split_image") => return split_worker(&bytes, cancel),
        Some(op) if op.starts_with("pdf_") => return pdf::worker(&bytes, cancel),
        Some("file_tool") => return file_tool_worker(&bytes, cancel),
        Some("file_inspect") => return file_inspect_worker(&bytes, cancel),
        Some("table_preview") => return table_preview_worker(&bytes),
        Some("media_preview") => return media_preview_worker(&bytes, cancel),
        _ => {}
    }
    if serde_json::from_slice::<Value>(&bytes).is_ok_and(|value| value.get("operation").is_some()) {
        return file_worker(&bytes, cancel);
    }
    let request: Request = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected a valid typed worker request."}),
            );
            return ExitCode::FAILURE;
        }
    };
    if request.protocol != 1 {
        emit(
            &json!({"protocol":1,"event":"failed","error":"protocol_version","message":"Unsupported worker protocol."}),
        );
        return ExitCode::FAILURE;
    }
    if let Err(error) = request.options.validate(request.to) {
        emit(
            &json!({"protocol":1,"event":"failed","error":error.code(),"message":safe_message(&error)}),
        );
        return ExitCode::FAILURE;
    }
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":error.code(),"message":safe_message(&error)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match convert(&request, cancel, &|stage| {
        emit(&json!({"protocol":1,"event":"stage","stage":stage}))
    }) {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":error.code(),"message":safe_message(&error)}),
            );
            ExitCode::FAILURE
        }
    }
}

fn fail(error: &str, message: impl std::fmt::Display) -> ExitCode {
    emit(&json!({"protocol":1,"event":"failed","error":error,"message":safe_message(message)}));
    ExitCode::FAILURE
}

/// `filewirl tool`: the file tools for people at a terminal.
fn run_tool(
    tool: Option<String>,
    inputs: Vec<PathBuf>,
    to: Option<String>,
    output_dir: Option<PathBuf>,
    options: &str,
    list: bool,
    cancel: &Cancellation,
) -> ExitCode {
    if list {
        let mut out = std::io::stdout().lock();
        // Image and PDF tools have their own commands.
        for t in filewirl_core::tool_capabilities().into_iter().filter(|t| {
            !matches!(t.category, "images" | "pdf") && t.id != "checksum" || t.id == "pdf-repair"
        }) {
            let to = if t.output_formats.is_empty() {
                String::new()
            } else {
                format!(" (--to {})", t.output_formats.join(", "))
            };
            // The reader may stop early, as `head` does.
            if writeln!(out, "{:<18} {}{to}", t.id, t.description).is_err() {
                break;
            }
        }
        return ExitCode::SUCCESS;
    }
    let mut options: filewirl_core::files::FileToolOptions = match serde_json::from_str(options) {
        Ok(v) => v,
        Err(e) => return fail("invalid_request", format!("Invalid --options: {e}")),
    };
    if to.is_some() {
        options.to = to;
    }
    // The engine works with absolute paths, as Studio sends them.
    let absolute = |p: PathBuf| std::path::absolute(&p).unwrap_or(p);
    let inputs = inputs.into_iter().map(absolute).collect();
    let output_dir = output_dir.map(absolute);
    let request = filewirl_core::files::FileToolRequest {
        protocol: 1,
        operation: "file_tool".into(),
        tool: tool.unwrap_or_default(),
        inputs,
        output_dir,
        options,
        roots: Vec::new(),
    };
    let _lease = match worker_gate::acquire(cancel) {
        Ok(v) => v,
        Err(e) => return fail(e.code(), &e),
    };
    match filewirl_core::files::run_file_tool(&request, cancel, &|_| {}) {
        Ok(result) => {
            // As with pictures: the files that worked are saved, and the exit
            // code still says that not everything did.
            let whole = result.failures.is_empty() && !result.stopped;
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            if whole {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => fail(e.code(), &e),
    }
}

/// Documents, spreadsheets, presentations, data, archives, audio and video.
fn file_tool_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: filewirl_core::files::FileToolRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(e) => {
            return fail(
                "invalid_request",
                format!("Expected a typed file tool request: {e}"),
            );
        }
    };
    if request.protocol != 1 {
        return fail("protocol_version", "Unsupported worker protocol version.");
    }
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let line = if request.options.preview == Some(true) {
        worker_gate::acquire_reading
    } else {
        worker_gate::acquire
    };
    let _lease = match line(cancel) {
        Ok(v) => v,
        Err(e) => return fail(e.code(), &e),
    };
    match filewirl_core::files::run_file_tool(&request, cancel, &|p| {
        emit(
            &json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}),
        )
    }) {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(e) => fail(e.code(), &e),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectRequest {
    protocol: u8,
    #[allow(dead_code)]
    operation: String,
    path: std::path::PathBuf,
    /// Only what the file is, without reading its contents.
    #[serde(default)]
    brief: bool,
}

#[derive(serde::Deserialize)]
struct TablePreviewRequest {
    protocol: u8,
    #[allow(dead_code)]
    operation: String,
    path: std::path::PathBuf,
    #[serde(default)]
    options: filewirl_core::files::FileToolOptions,
    #[serde(flatten)]
    view: filewirl_core::files::TableView,
}

/// Part of a table as the chosen settings would read it.
fn table_preview_worker(bytes: &[u8]) -> ExitCode {
    let request: TablePreviewRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) => return fail("invalid_request", "Expected a table to preview."),
    };
    if request.protocol != 1 {
        return fail("protocol_version", "Unsupported worker protocol version.");
    }
    if request.view.max_rows > 500 || request.view.max_columns > 100 {
        return fail("invalid_request", "That preview window is too large.");
    }
    match filewirl_core::files::table_preview(&request.path, &request.options, &request.view) {
        Ok(preview) => {
            emit(&json!({"protocol":1,"event":"completed","result":preview}));
            ExitCode::SUCCESS
        }
        Err(e) => fail(e.code(), &e),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaPreviewRequest {
    protocol: u8,
    #[allow(dead_code)]
    operation: String,
    path: std::path::PathBuf,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    waveform: bool,
}

/// Facts, a still picture and a waveform for one audio or video file.
fn media_preview_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: MediaPreviewRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) => return fail("invalid_request", "Expected a media file to preview."),
    };
    if request.protocol != 1 {
        return fail("protocol_version", "Unsupported worker protocol version.");
    }
    match filewirl_core::files::media_preview(&request.path, request.at, request.waveform, cancel) {
        Ok(preview) => {
            emit(&json!({"protocol":1,"event":"completed","result":preview}));
            ExitCode::SUCCESS
        }
        Err(e) => fail(e.code(), &e),
    }
}

/// Describe any file without writing anything.
fn file_inspect_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: InspectRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) => return fail("invalid_request", "Expected a file to inspect."),
    };
    if request.protocol != 1 {
        return fail("protocol_version", "Unsupported worker protocol version.");
    }
    let report = if request.brief {
        filewirl_core::files::recognise_file(&request.path, cancel)
    } else {
        filewirl_core::files::inspect_file(&request.path, cancel)
    };
    match report {
        Ok(report) => {
            emit(&json!({"protocol":1,"event":"completed","result":report}));
            ExitCode::SUCCESS
        }
        Err(e) => fail(e.code(), &e),
    }
}

fn image_pdf_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: filewirl_core::ImagePdfRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected typed image-to-PDF inputs and settings."}),
            );
            return ExitCode::FAILURE;
        }
    };
    if request.protocol != 1 {
        emit(
            &json!({"protocol":1,"event":"failed","error":"protocol_version","message":"Unsupported worker protocol version."}),
        );
        return ExitCode::FAILURE;
    }
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match worker_gate::acquire(cancel) {
        Ok(v) => v,
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match filewirl_core::images_to_pdf(&request, cancel, &|p| {
        emit(
            &json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}),
        )
    }) {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            ExitCode::FAILURE
        }
    }
}

fn combine_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: filewirl_core::CombineRequest = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(_) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected typed images and combine settings."}),
            );
            return ExitCode::FAILURE;
        }
    };
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match worker_gate::acquire(cancel) {
        Ok(v) => v,
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match filewirl_core::combine_images(&request, cancel, &|p| {
        emit(
            &json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}),
        )
    }) {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            ExitCode::FAILURE
        }
    }
}

fn split_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let Ok(request) = serde_json::from_slice::<filewirl_core::SplitRequest>(bytes) else {
        emit(
            &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected a typed image and split settings."}),
        );
        return ExitCode::FAILURE;
    };
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match worker_gate::acquire(cancel) {
        Ok(v) => v,
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match filewirl_core::split_image(&request, cancel, &|p| {
        emit(
            &json!({"protocol":1,"event":"stage","stage":p.stage,"completed_items":p.completed,"total_items":p.total}),
        )
    }) {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(e) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":e.code(),"message":safe_message(&e)}),
            );
            ExitCode::FAILURE
        }
    }
}

fn file_worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: FileRequest = match serde_json::from_slice(bytes) {
        Ok(request) => request,
        Err(_) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected a typed file operation request."}),
            );
            return ExitCode::FAILURE;
        }
    };
    if request.protocol != 1 {
        emit(
            &json!({"protocol":1,"event":"failed","error":"protocol_version","message":"Unsupported worker protocol."}),
        );
        return ExitCode::FAILURE;
    }
    emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":error.code(),"message":safe_message(&error)}),
            );
            return ExitCode::FAILURE;
        }
    };
    let result = match request.operation {
        filewirl_core::FileOperation::Checksum => {
            let mut last_percent: Option<u8> = None;
            checksum_with_progress(&request.input, cancel, |completed, total| {
        let percent = if total == 0 {
            100
        } else {
            ((u128::from(completed) * 100 / u128::from(total)).min(100)) as u8
        };
        if last_percent.is_none_or(|last| percent >= last.saturating_add(4)) || percent == 100 {
            last_percent = Some(percent);
            emit(
                &json!({"protocol":1,"event":"stage","stage":"hashing","completed_bytes":completed,"total_bytes":total}),
            );
        }
    }).map(|result|json!(result))
        }
        filewirl_core::FileOperation::AnimationInfo => {
            filewirl_core::inspect_animation(&request.input, cancel).map(|r| json!(r))
        }
        filewirl_core::FileOperation::ExtractFrames => {
            emit(&json!({"protocol":1,"event":"stage","stage":"decoding"}));
            filewirl_core::extract_animation_frames_with_progress(&request.input,None,cancel,|completed,total| {
                emit(&json!({"protocol":1,"event":"stage","stage":"encoding","completed_frames":completed,"total_frames":total}));
            }).map(|result|json!(result))
        }
        filewirl_core::FileOperation::ExtractFrame { index } => {
            emit(&json!({"protocol":1,"event":"stage","stage":"decoding"}));
            filewirl_core::extract_animation_frame(&request.input, index, None, cancel)
                .map(|r| json!(r))
        }
        filewirl_core::FileOperation::Metadata => {
            emit(&json!({"protocol":1,"event":"stage","stage":"analysing"}));
            filewirl_core::inspect_metadata(&request.input, cancel).map(|result| json!(result))
        }
        filewirl_core::FileOperation::Preview {
            width,
            height,
            from,
        } => {
            emit(&json!({"protocol":1,"event":"stage","stage":"decoding"}));
            match from {
                Some(point) => filewirl_core::make_detail(&request.input, point, width.into(), height.into(), cancel),
                None => filewirl_core::make_preview(&request.input, width.into(), height.into(), cancel),
            }
            .map(|p| {
                use base64::Engine;
                json!({"png": base64::engine::general_purpose::STANDARD.encode(p.png), "width": p.width, "height": p.height})
            })
        }
        filewirl_core::FileOperation::Palette { colours } => {
            emit(&json!({"protocol":1,"event":"stage","stage":"analysing"}));
            palette(&request.input, colours, cancel).map(|result| json!(result))
        }
    };
    match result {
        Ok(result) => {
            emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => {
            emit(
                &json!({"protocol":1,"event":"failed","error":error.code(),"message":safe_message(&error)}),
            );
            ExitCode::FAILURE
        }
    }
}
