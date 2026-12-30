//! Which quick actions Wirl offers for a selection. Pure: callers inspect the
//! files and report what this computer can write, so every front end gets the
//! same six positions. Five are contextual; the sixth is always More tools.
//! A position with nothing real to offer is disabled, never padded.
use crate::files::{FileFamily, file_tool_formats};
use crate::{Format, Options, WebpCompression};
use serde::Serialize;

pub const SLOTS: usize = 6;
/// Larger selections are for Studio, which pages through them.
pub const MAX_FILES: usize = 10_000;
const MAX_PDF_MERGE: usize = crate::pdf_tools::MAX_PDF_INPUTS;
const MAX_SUBTITLE_FILES: usize = 16;
const PART: &str = "part";

fn subtitle(file: &WirlFile) -> bool {
    matches!(file.format.as_str(), "srt" | "vtt" | "ass" | "ssa")
}

/// Whether a file name ends like a numbered part (`.001`).
pub fn numbered_part(extension: &str) -> bool {
    extension.len() >= 3 && extension.bytes().all(|b| b.is_ascii_digit())
}

/// One selected file, as the engine recognised it.
#[derive(Debug, Clone)]
pub struct WirlFile {
    /// Engine format name, such as `jpeg`, `pdf` or `docx`.
    pub format: String,
    pub family: FileFamily,
    /// Images only: the engine can edit its colours safely.
    pub editable: bool,
    /// Images only.
    pub alpha: bool,
    /// A PDF that needs a password before anything else.
    pub locked: bool,
    /// A PDF that could not be read, which Repair may recover.
    pub damaged: bool,
    /// A video that certainly has no sound, such as most screen recordings.
    pub silent: bool,
    /// A moving picture, which the picture tools can't edit.
    pub animated: bool,
}

impl WirlFile {
    pub fn new(format: &str) -> Self {
        Self {
            format: format.into(),
            family: crate::files::family(format),
            editable: true,
            alpha: false,
            locked: false,
            damaged: false,
            silent: false,
            animated: false,
        }
    }
    /// A numbered part, such as `video.mp4.001`, whatever its bytes look like.
    pub fn part() -> Self {
        Self::new(PART)
    }
    /// A file nothing could read; it can still be archived.
    pub fn unreadable() -> Self {
        Self {
            family: FileFamily::Other,
            ..Self::new("unknown")
        }
    }
}

/// What this computer can write. Empty lists mean the encoder is missing.
#[derive(Debug, Clone, Default)]
pub struct WirlCapabilities {
    pub audio_outputs: Vec<&'static str>,
    pub video_outputs: Vec<&'static str>,
    /// The bundled media engine is present (frames and GIFs).
    pub media_engine: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WirlOperation {
    /// Each image to `format`; `rotate` turns it clockwise.
    Image {
        format: Format,
        rotate: u16,
    },
    ImagesToPdf,
    Combine,
    PdfMerge,
    PdfCompress,
    PdfToImages,
    FileTool {
        tool: &'static str,
        to: Option<&'static str>,
    },
    /// Needs settings: open this Studio tool with the files loaded.
    Studio {
        tool: &'static str,
    },
    /// Open Studio with the files loaded.
    MoreTools,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WirlSlot {
    /// Stable identifier; empty for a disabled position.
    pub id: &'static str,
    pub title: &'static str,
    pub detail: &'static str,
    /// `None` is a disabled position.
    pub operation: Option<WirlOperation>,
}

const EMPTY: WirlSlot = WirlSlot {
    id: "",
    title: "",
    detail: "",
    operation: None,
};

/// Formats whose pixels were already compressed lossily.
fn photographic(format: &str) -> bool {
    matches!(format, "jpeg" | "heif" | "heic" | "avif" | "jp2")
}

/// Safe default settings for one quick image conversion. Dimensions never
/// change; photos stay lossy so a converted copy does not balloon.
pub fn image_options(target: Format, source: &str, rotate: u16) -> Options {
    let mut options = Options {
        rotate,
        ..Options::default()
    };
    match target {
        Format::Jpeg => options.quality = Some(if rotate == 0 { 85 } else { 92 }),
        Format::Webp if photographic(source) => {
            options.webp_compression = Some(WebpCompression::Lossy);
            options.quality = Some(82);
        }
        _ => {}
    }
    options
}

struct Ranked(Vec<(u8, WirlSlot)>);
impl Ranked {
    fn add(
        &mut self,
        relevance: u8,
        id: &'static str,
        title: &'static str,
        detail: &'static str,
        operation: WirlOperation,
    ) {
        self.0.push((
            relevance,
            WirlSlot {
                id,
                title,
                detail,
                operation: Some(operation),
            },
        ));
    }
}

fn reads(tool: &str, files: &[WirlFile]) -> bool {
    file_tool_formats(tool).is_some_and(|(reads, _)| {
        reads.contains(&"any_regular_file")
            || files.iter().all(|f| reads.contains(&f.format.as_str()))
    })
}

fn writes(tool: &str, format: &str) -> bool {
    file_tool_formats(tool).is_some_and(|(_, writes)| writes.contains(&format))
}

/// The six positions for a selection, clockwise from the top.
pub fn wirl_slots(files: &[WirlFile], capabilities: &WirlCapabilities) -> [WirlSlot; SLOTS] {
    let mut ranked = Ranked(Vec::new());
    if !files.is_empty() && files.len() <= MAX_FILES {
        let family = files[0].family;
        if files.iter().all(subtitle) {
            subtitles(&mut ranked, files);
        } else if files.iter().all(|f| f.format == PART) {
            parts(&mut ranked, files);
        } else if files.iter().any(|f| f.family != family) || family == FileFamily::Other {
            add_audio(&mut ranked, files, capabilities);
            add_subtitles(&mut ranked, files, capabilities);
            zip(&mut ranked, files);
        } else {
            match family {
                // A moving GIF has tools that keep it moving. Anywhere else a
                // moving picture is used as its first frame.
                FileFamily::Image
                    if files.len() == 1 && files[0].animated && files[0].format == "gif" =>
                {
                    moving(&mut ranked, files, capabilities)
                }
                FileFamily::Image => images(&mut ranked, files),
                FileFamily::Pdf => pdfs(&mut ranked, files),
                _ => others(&mut ranked, files, family, capabilities),
            }
        }
    }
    // Stable: equal relevance keeps the order the rules added them.
    ranked.0.sort_by_key(|(relevance, _)| 255 - relevance);
    let mut slots = [EMPTY; SLOTS];
    for (slot, (_, action)) in slots.iter_mut().zip(ranked.0.into_iter().take(SLOTS - 1)) {
        *slot = action;
    }
    slots[SLOTS - 1] = WirlSlot {
        id: "more",
        title: "More tools",
        detail: "Open these files in Studio",
        operation: Some(WirlOperation::MoreTools),
    };
    slots
}

/// One video and one recording: the video can take the recording's sound.
fn add_audio(ranked: &mut Ranked, files: &[WirlFile], can: &WirlCapabilities) {
    let of = |family| files.iter().filter(|f| f.family == family).count();
    if can.media_engine
        && files.len() == 2
        && of(FileFamily::Video) == 1
        && of(FileFamily::Audio) == 1
    {
        ranked.add(
            90,
            "video.add-audio",
            "Add audio…",
            "Put this sound on the video",
            WirlOperation::Studio {
                tool: "video-add-audio",
            },
        );
    }
}

/// One video with its subtitle files: Studio puts them inside it.
fn add_subtitles(ranked: &mut Ranked, files: &[WirlFile], can: &WirlCapabilities) {
    let videos = files
        .iter()
        .filter(|f| f.family == FileFamily::Video)
        .count();
    let subtitles = files.iter().filter(|f| subtitle(f)).count();
    if can.media_engine
        && videos == 1
        && videos + subtitles == files.len()
        && (1..=MAX_SUBTITLE_FILES).contains(&subtitles)
    {
        ranked.add(
            90,
            "video.add-subtitles",
            "Add subtitles…",
            "Put them inside the video",
            WirlOperation::Studio {
                tool: "subtitle-add",
            },
        );
    }
}

fn subtitles(ranked: &mut Ranked, files: &[WirlFile]) {
    for (relevance, format, id, title, detail) in [
        (
            90,
            "srt",
            "subtitle.srt",
            "To SRT",
            "Works with most players",
        ),
        (80, "vtt", "subtitle.vtt", "To VTT", "For web video"),
    ] {
        if !files.iter().all(|f| f.format == format) && writes("subtitle-convert", format) {
            ranked.add(
                relevance,
                id,
                title,
                detail,
                WirlOperation::FileTool {
                    tool: "subtitle-convert",
                    to: Some(format),
                },
            );
        }
    }
    ranked.add(
        70,
        "subtitle.shift",
        "Shift timing…",
        "Move the times in Studio",
        WirlOperation::Studio {
            tool: "subtitle-convert",
        },
    );
    zip(ranked, files);
}

fn parts(ranked: &mut Ranked, files: &[WirlFile]) {
    if files.len() > 1 {
        ranked.add(
            95,
            "files.join",
            "Join parts",
            "Rebuild the original file",
            WirlOperation::FileTool {
                tool: "file-join",
                to: None,
            },
        );
    }
    zip(ranked, files);
}

/// Without the media engine only these containers can be rewritten.
fn strips_without_engine(format: &str) -> bool {
    matches!(
        format,
        "mp4" | "mov" | "m4v" | "m4a" | "3gp" | "mp3" | "aac" | "flac" | "wav" | "aiff" | "caf"
    )
}

fn zip(ranked: &mut Ranked, files: &[WirlFile]) {
    if writes("archive-create", "zip") {
        ranked.add(
            30,
            "files.zip",
            "ZIP",
            if files.len() > 1 {
                "One archive of these files"
            } else {
                "A compressed copy"
            },
            WirlOperation::FileTool {
                tool: "archive-create",
                to: Some("zip"),
            },
        );
    }
}

/// A moving picture has tools of its own; the others would refuse it.
fn moving(ranked: &mut Ranked, files: &[WirlFile], can: &WirlCapabilities) {
    if files.len() == 1 && files[0].format == "gif" {
        if can.media_engine {
            ranked.add(
                90,
                "gif.edit",
                "Edit GIF…",
                "Size, speed and colours in Studio",
                WirlOperation::Studio {
                    tool: "video-gif-edit",
                },
            );
        }
        ranked.add(
            80,
            "gif.frames",
            "Get frames…",
            "Save its pictures in Studio",
            WirlOperation::Studio { tool: "animation" },
        );
    }
    zip(ranked, files);
}

fn images(ranked: &mut Ranked, files: &[WirlFile]) {
    let all = |format: &str| files.iter().all(|f| f.format == format);
    let any = |format: &str| files.iter().any(|f| f.format == format);
    let photo = files.iter().any(|f| photographic(&f.format));
    let phone = files
        .iter()
        .any(|f| matches!(f.format.as_str(), "heif" | "heic" | "avif" | "jp2"));
    let editable = files.iter().all(|f| f.editable);
    // Flattening transparency needs colours the engine can edit.
    let flatten = !files.iter().any(|f| f.alpha && !f.editable);
    let to = |format| WirlOperation::Image { format, rotate: 0 };
    let studio = |tool| WirlOperation::Studio { tool };
    if !all("jpeg") && flatten {
        ranked.add(
            if phone { 92 } else { 50 },
            "image.jpeg",
            "JPEG",
            "Quality 85 · white behind transparency",
            to(Format::Jpeg),
        );
    }
    if !all("webp") {
        ranked.add(
            if photo { 68 } else { 58 },
            "image.webp",
            "WebP",
            "Same size in pixels",
            to(Format::Webp),
        );
    }
    if !all("png") {
        ranked.add(
            if photo { 30 } else { 62 },
            "image.png",
            "PNG",
            "Lossless copy",
            to(Format::Png),
        );
    }
    if editable {
        if files.len() > 1 {
            ranked.add(
                72,
                "image.combine",
                "Combine",
                "One image from these",
                WirlOperation::Combine,
            );
        }
        ranked.add(
            if files.len() > 1 { 86 } else { 40 },
            "image.pdf",
            "Make PDF",
            "One page per image",
            WirlOperation::ImagesToPdf,
        );
    }
    // Same-format edits cannot write SVG, and would drop ICO or GIF content.
    if any("svg") {
        return;
    }
    ranked.add(
        if photo { 82 } else { 45 },
        "image.compress",
        "Compress…",
        "Choose a size limit in Studio",
        studio("compress"),
    );
    if any("ico") || any("gif") {
        return;
    }
    if editable {
        ranked.add(
            60,
            "image.resize",
            "Resize…",
            "Choose a size in Studio",
            studio("resize"),
        );
    }
    ranked.add(
        28,
        "image.crop",
        "Crop…",
        "Draw the area in Studio",
        studio("crop"),
    );
    let same = [
        ("jpeg", Format::Jpeg),
        ("png", Format::Png),
        ("webp", Format::Webp),
    ]
    .into_iter()
    .find(|(name, _)| all(name));
    if let Some((_, format)) = same {
        ranked.add(
            35,
            "image.rotate",
            "Rotate 90°",
            "New rotated copy",
            WirlOperation::Image { format, rotate: 90 },
        );
    }
}

fn pdfs(ranked: &mut Ranked, files: &[WirlFile]) {
    let studio = |tool| WirlOperation::Studio { tool };
    if files.iter().any(|f| f.locked) {
        if files.len() == 1 {
            ranked.add(
                90,
                "pdf.unlock",
                "Unlock…",
                "Enter the password in Studio",
                studio("pdf-unlock"),
            );
        }
        return;
    }
    if files.iter().any(|f| f.damaged) {
        if files.len() == 1 {
            ranked.add(
                90,
                "pdf.repair",
                "Repair",
                "Rebuild a damaged PDF as a copy",
                WirlOperation::FileTool {
                    tool: "pdf-repair",
                    to: None,
                },
            );
        }
        return;
    }
    if files.len() > 1 {
        if files.len() <= MAX_PDF_MERGE {
            ranked.add(
                95,
                "pdf.merge",
                "Merge",
                "One PDF in this order",
                WirlOperation::PdfMerge,
            );
        }
        ranked.add(
            60,
            "pdf.organize",
            "Organise…",
            "Reorder pages in Studio",
            studio("pdf-organize"),
        );
        return;
    }
    ranked.add(
        90,
        "pdf.compress",
        "Compress",
        "Lossless · pictures unchanged",
        WirlOperation::PdfCompress,
    );
    ranked.add(
        80,
        "pdf.sign",
        "Sign…",
        "Add a signature or text in Studio",
        studio("pdf-sign"),
    );
    ranked.add(
        75,
        "pdf.images",
        "To images",
        "Every page as PNG · 150 ppi",
        WirlOperation::PdfToImages,
    );
    ranked.add(
        70,
        "pdf.split",
        "Split…",
        "Choose pages in Studio",
        studio("pdf-split"),
    );
    ranked.add(
        65,
        "pdf.organize",
        "Organise…",
        "Reorder or rotate pages",
        studio("pdf-organize"),
    );
    ranked.add(
        50,
        "pdf.rotate",
        "Rotate…",
        "Turn pages in Studio",
        studio("pdf-rotate"),
    );
}

fn others(ranked: &mut Ranked, files: &[WirlFile], family: FileFamily, can: &WirlCapabilities) {
    let many = files.len() > 1;
    let all = |formats: &[&str]| files.iter().all(|f| formats.contains(&f.format.as_str()));
    macro_rules! tool {
        ($relevance:expr, $id:expr, $title:expr, $detail:expr, $tool:expr, $to:expr) => {{
            let to: Option<&'static str> = $to;
            if reads($tool, files) && to.is_none_or(|to| writes($tool, to)) {
                ranked.add(
                    $relevance,
                    $id,
                    $title,
                    $detail,
                    WirlOperation::FileTool { tool: $tool, to },
                );
            }
        }};
    }
    match family {
        FileFamily::Document => {
            if all(&["epub"]) {
                tool!(
                    90,
                    "book.pdf",
                    "To PDF",
                    "A PDF copy",
                    "ebook-convert",
                    Some("pdf")
                );
                tool!(
                    50,
                    "book.txt",
                    "Plain text",
                    "Just the words",
                    "ebook-convert",
                    Some("txt")
                );
            } else {
                tool!(
                    90,
                    "doc.pdf",
                    "To PDF",
                    "A PDF copy",
                    "document-convert",
                    Some("pdf")
                );
                if !all(&["docx", "docm"]) {
                    tool!(
                        70,
                        "doc.docx",
                        "To Word",
                        "DOCX copy · text and tables",
                        "document-convert",
                        Some("docx")
                    );
                }
                if !all(&["txt"]) {
                    tool!(
                        40,
                        "doc.txt",
                        "Plain text",
                        "Just the words",
                        "document-convert",
                        Some("txt")
                    );
                }
            }
            if !many && all(&["txt"]) {
                for (relevance, id, title, detail, tool) in [
                    (
                        25,
                        "text.qr",
                        "QR codes…",
                        "From this text, in Studio",
                        "qr-create",
                    ),
                    (
                        20,
                        "text.barcode",
                        "Barcodes…",
                        "From this text, in Studio",
                        "barcode-create",
                    ),
                ] {
                    ranked.add(relevance, id, title, detail, WirlOperation::Studio { tool });
                }
            }
            if many {
                tool!(
                    85,
                    "doc.merge",
                    "Merge",
                    "One PDF in this order",
                    "document-merge",
                    Some("pdf")
                );
            }
        }
        FileFamily::Presentation => {
            tool!(
                90,
                "slides.pdf",
                "To PDF",
                "Slide text as a PDF",
                "slides-convert",
                Some("pdf")
            );
            tool!(
                50,
                "slides.docx",
                "Outline",
                "Slide text as a Word document",
                "slides-convert",
                Some("docx")
            );
        }
        FileFamily::Spreadsheet => {
            let delimited = all(&["csv", "tsv"]);
            if delimited {
                tool!(
                    80,
                    "sheet.xlsx",
                    "To Excel",
                    "An XLSX workbook",
                    "sheet-convert",
                    Some("xlsx")
                );
                tool!(
                    65,
                    "data.json",
                    "To JSON",
                    "One object per row",
                    "data-convert",
                    Some("json")
                );
                if many {
                    tool!(
                        75,
                        "csv.merge",
                        "Combine",
                        "One table, rows in order",
                        "csv-merge",
                        None
                    );
                }
            } else {
                tool!(
                    80,
                    "sheet.csv",
                    "To CSV",
                    "A CSV for each worksheet",
                    "sheet-convert",
                    Some("csv")
                );
                if many {
                    tool!(
                        75,
                        "sheet.merge",
                        "Merge",
                        "One workbook, a sheet per file",
                        "sheet-merge",
                        None
                    );
                }
            }
            tool!(
                60,
                "sheet.pdf",
                "To PDF",
                "Tables on printable pages",
                "sheet-convert",
                Some("pdf")
            );
        }
        FileFamily::Data => {
            tool!(
                80,
                "data.format",
                "Format",
                "Readable indentation",
                "data-format",
                None
            );
            if !all(&["json"]) {
                tool!(
                    65,
                    "data.json",
                    "To JSON",
                    "Same data as JSON",
                    "data-convert",
                    Some("json")
                );
            }
            if !all(&["yaml"]) {
                tool!(
                    50,
                    "data.yaml",
                    "To YAML",
                    "Same data as YAML",
                    "data-convert",
                    Some("yaml")
                );
            }
        }
        FileFamily::Archive => {
            tool!(
                95,
                "archive.extract",
                "Extract",
                "Into a new folder",
                "archive-extract",
                None
            );
            if !all(&["zip"]) {
                tool!(
                    50,
                    "archive.zip",
                    "To ZIP",
                    "Repack for any computer",
                    "archive-convert",
                    Some("zip")
                );
            }
            // Zipping an archive again is not useful.
            return;
        }
        FileFamily::Audio => {
            let can_write = |format: &str| can.audio_outputs.contains(&format);
            for (relevance, format, id, title, detail) in [
                (85, "m4a", "audio.m4a", "To M4A", "AAC · small"),
                (80, "mp3", "audio.mp3", "To MP3", "Plays everywhere"),
                (55, "wav", "audio.wav", "To WAV", "Uncompressed"),
                (45, "flac", "audio.flac", "To FLAC", "Lossless, smaller"),
            ] {
                if can_write(format) && !all(&[format]) {
                    tool!(relevance, id, title, detail, "audio-convert", Some(format));
                }
            }
            if many
                && let Some(format) = ["m4a", "mp3", "flac", "wav"]
                    .into_iter()
                    .find(|f| can_write(f))
            {
                tool!(
                    70,
                    "audio.join",
                    "Join",
                    "One track, in this order",
                    "audio-merge",
                    Some(format)
                );
            }
            if !many && reads("audio-convert", files) {
                ranked.add(
                    65,
                    "audio.trim",
                    "Trim…",
                    "Set start and end in Studio",
                    WirlOperation::Studio {
                        tool: "audio-convert",
                    },
                );
            }
        }
        FileFamily::Video => {
            if !files.iter().any(|f| f.silent)
                && let Some(format) = ["m4a", "mp3", "wav"]
                    .into_iter()
                    .find(|f| can.audio_outputs.contains(f))
            {
                tool!(
                    90,
                    "video.audio",
                    "Audio only",
                    "Save the soundtrack",
                    "video-audio",
                    Some(format)
                );
            }
            let can_write = |format: &str| can.video_outputs.contains(&format);
            if can_write("mp4") && !all(&["mp4"]) {
                tool!(
                    75,
                    "video.mp4",
                    "To MP4",
                    "For sharing",
                    "video-convert",
                    Some("mp4")
                );
            }
            if can.media_engine {
                tool!(
                    60,
                    "video.frame",
                    "Thumbnail",
                    "First frame as JPG",
                    "video-frames",
                    Some("jpg")
                );
                if can_write("gif") {
                    tool!(
                        55,
                        "video.gif",
                        "To GIF",
                        "Up to 480p",
                        "video-convert",
                        Some("gif")
                    );
                }
            }
            if !many && !can.video_outputs.is_empty() && reads("video-convert", files) {
                ranked.add(
                    70,
                    "video.trim",
                    "Trim…",
                    "Set start and end in Studio",
                    WirlOperation::Studio {
                        tool: "video-convert",
                    },
                );
            }
        }
        FileFamily::Image | FileFamily::Pdf | FileFamily::Other => {}
    }
    if matches!(family, FileFamily::Audio | FileFamily::Video)
        && reads("media-strip", files)
        && (can.media_engine || files.iter().all(|f| strips_without_engine(&f.format)))
    {
        ranked.add(
            35,
            "media.strip",
            "Remove metadata",
            "Copies without tags or location",
            WirlOperation::FileTool {
                tool: "media-strip",
                to: None,
            },
        );
    }
    zip(ranked, files);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(formats: &[&str]) -> Vec<WirlFile> {
        formats.iter().map(|f| WirlFile::new(f)).collect()
    }
    fn everything() -> WirlCapabilities {
        WirlCapabilities {
            audio_outputs: vec!["wav", "flac", "mp3", "m4a"],
            video_outputs: vec!["mp4", "webm", "gif"],
            media_engine: true,
        }
    }
    fn ids(formats: &[&str], can: &WirlCapabilities) -> Vec<&'static str> {
        wirl_slots(&files(formats), can)
            .iter()
            .map(|s| s.id)
            .collect()
    }

    #[test]
    fn subtitles_parts_and_damaged_pdfs_have_real_actions() {
        let can = everything();
        assert_eq!(
            ids(&["srt"], &can),
            [
                "subtitle.vtt",
                "subtitle.shift",
                "files.zip",
                "",
                "",
                "more"
            ]
        );
        assert_eq!(
            ids(&["vtt", "ass"], &can)[..2],
            ["subtitle.srt", "subtitle.vtt"]
        );
        assert_eq!(ids(&["mkv", "srt"], &can)[0], "video.add-subtitles");
        assert_eq!(ids(&["mkv", "srt", "mp4"], &can)[0], "files.zip");
        assert_eq!(ids(&["part", "part"], &can)[0], "files.join");
        assert_eq!(ids(&["part"], &can)[0], "files.zip");
        assert_eq!(ids(&["txt"], &can)[3..5], ["text.qr", "text.barcode"]);
        let mut broken = WirlFile::new("pdf");
        broken.damaged = true;
        let slots = wirl_slots(&[broken], &can);
        assert_eq!(slots[0].id, "pdf.repair");
        assert!(slots[1].operation.is_none());
        assert!(numbered_part("001") && !numbered_part("1") && !numbered_part("7z"));
    }

    #[test]
    fn six_positions_ending_in_more_tools_without_duplicates() {
        for selection in [
            &["jpeg"][..],
            &["png", "png"],
            &["svg"],
            &["gif"],
            &["pdf"],
            &["pdf", "pdf"],
            &["docx"],
            &["epub"],
            &["pptx"],
            &["xlsx", "ods"],
            &["csv", "csv"],
            &["json"],
            &["srt"],
            &["part", "part"],
            &["zip"],
            &["mp3", "wav"],
            &["mov"],
            &["png", "docx"],
            &["unknown"],
            &[],
        ] {
            let slots = wirl_slots(&files(selection), &everything());
            assert_eq!(slots[5].operation, Some(WirlOperation::MoreTools));
            let real: Vec<_> = slots.iter().filter(|s| s.operation.is_some()).collect();
            for (i, slot) in real.iter().enumerate() {
                assert!(
                    real[i + 1..].iter().all(|o| o.id != slot.id
                        && (o.title != slot.title || o.operation != slot.operation)),
                    "{selection:?} repeats {}",
                    slot.id
                );
            }
            // Disabled positions are blank and only sit after the actions.
            let first_empty = slots[..5].iter().position(|s| s.operation.is_none());
            if let Some(at) = first_empty {
                assert!(
                    slots[at..5]
                        .iter()
                        .all(|s| s.operation.is_none() && s.id.is_empty())
                );
            }
        }
    }

    #[test]
    fn every_engine_action_names_a_registered_tool_that_reads_the_files() {
        let registry: Vec<_> = crate::tool_capabilities().iter().map(|t| t.id).collect();
        for format in [
            "jpeg", "pdf", "docx", "epub", "pptx", "xlsx", "csv", "json", "zip", "7z", "wav", "mp4",
        ] {
            for slot in wirl_slots(&files(&[format]), &everything()) {
                match slot.operation {
                    Some(WirlOperation::FileTool { tool, to }) => {
                        assert!(registry.contains(&tool), "{tool}");
                        assert!(reads(tool, &files(&[format])), "{tool} {format}");
                        assert!(to.is_none_or(|to| writes(tool, to)), "{tool} {to:?}");
                    }
                    Some(WirlOperation::Studio { tool }) => {
                        assert!(registry.contains(&tool), "{tool}")
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn new_media_actions_need_something_that_can_run_them() {
        let mixed = ids(&["mp4", "mp3"], &everything());
        assert_eq!(mixed[0], "video.add-audio");
        let none = WirlCapabilities::default();
        assert!(!ids(&["mp4", "mp3"], &none).contains(&"video.add-audio"));
        assert!(ids(&["mp3"], &none).contains(&"media.strip"));
        assert!(!ids(&["mkv"], &none).contains(&"media.strip"));
    }

    #[test]
    fn format_and_count_choose_the_actions() {
        let can = everything();
        assert_eq!(ids(&["heif"], &can)[0], "image.jpeg");
        assert_eq!(
            &ids(&["png", "jpeg"], &can)[..2],
            ["image.pdf", "image.compress"]
        );
        assert!(!ids(&["png"], &can).contains(&"image.combine"));
        assert_eq!(
            ids(&["pdf"], &can),
            [
                "pdf.compress",
                "pdf.sign",
                "pdf.images",
                "pdf.split",
                "pdf.organize",
                "more"
            ]
        );
        assert_eq!(
            ids(&["pdf", "pdf"], &can),
            ["pdf.merge", "pdf.organize", "", "", "", "more"]
        );
        assert_eq!(
            ids(&["svg"], &can),
            [
                "image.png",
                "image.webp",
                "image.jpeg",
                "image.pdf",
                "",
                "more"
            ]
        );
        assert_eq!(
            ids(&["png", "docx"], &can),
            ["files.zip", "", "", "", "", "more"]
        );
        assert_eq!(ids(&[], &can), ["", "", "", "", "", "more"]);
    }

    #[test]
    fn recommendations_rank_by_file_type_and_count() {
        let can = everything();
        // One photo: shrink it or change its format first. PNG and Crop lose to the five better fits.
        assert_eq!(
            ids(&["jpeg"], &can),
            [
                "image.compress",
                "image.webp",
                "image.resize",
                "image.pdf",
                "image.rotate",
                "more"
            ]
        );
        // Several photos: one PDF, then compress, then combine.
        assert_eq!(
            &ids(&["jpeg", "jpeg", "jpeg"], &can)[..3],
            ["image.pdf", "image.compress", "image.combine"]
        );
        // Several mixed image formats still work as a set.
        let mixed_images = ids(&["png", "jpeg", "webp"], &can);
        assert_eq!(mixed_images[0], "image.pdf");
        assert!(mixed_images.contains(&"image.combine"));
        // Mixed families (images with PDFs, documents with audio) only offer a ZIP and Studio.
        for selection in [
            &["png", "pdf"][..],
            &["jpeg", "docx", "mp3"],
            &["pdf", "csv"],
        ] {
            assert_eq!(
                ids(selection, &can),
                ["files.zip", "", "", "", "", "more"],
                "{selection:?}"
            );
        }
        // Unknown formats are zipped or handed to Studio, never guessed at.
        assert_eq!(
            ids(&["unknown"], &can),
            ["files.zip", "", "", "", "", "more"]
        );
    }

    #[test]
    fn the_whole_wheel_of_every_other_family() {
        for (formats, wanted) in [
            ("docx", "doc.pdf doc.txt files.zip"),
            ("md", "doc.pdf doc.docx doc.txt files.zip"),
            ("docx docx", "doc.pdf doc.merge doc.txt files.zip"),
            ("epub", "book.pdf book.txt files.zip"),
            ("pptx", "slides.pdf slides.docx files.zip"),
            ("xlsx", "sheet.csv sheet.pdf files.zip"),
            ("xlsx xlsx", "sheet.csv sheet.merge sheet.pdf files.zip"),
            ("csv", "sheet.xlsx data.json sheet.pdf files.zip"),
            (
                "csv csv",
                "sheet.xlsx csv.merge data.json sheet.pdf files.zip",
            ),
            ("json", "data.format data.yaml files.zip"),
            ("yaml", "data.format data.json files.zip"),
            ("zip", "archive.extract"),
            ("7z", "archive.extract archive.zip"),
            (
                "wav",
                "audio.m4a audio.mp3 audio.trim audio.flac media.strip",
            ),
            (
                "mp3",
                "audio.m4a audio.trim audio.wav audio.flac media.strip",
            ),
            (
                "mp3 mp3",
                "audio.m4a audio.join audio.wav audio.flac media.strip",
            ),
            (
                "mp4",
                "video.audio video.trim video.frame video.gif media.strip",
            ),
            (
                "mov",
                "video.audio video.mp4 video.trim video.frame video.gif",
            ),
            (
                "mov mkv",
                "video.audio video.mp4 video.frame video.gif media.strip",
            ),
            (
                "gif",
                "image.png image.webp image.jpeg image.compress image.pdf",
            ),
            (
                "heif heif",
                "image.jpeg image.pdf image.compress image.combine image.webp",
            ),
        ] {
            let formats: Vec<_> = formats.split(' ').collect();
            let ids = ids(&formats, &everything());
            let real: Vec<_> = ids[..5]
                .iter()
                .filter(|id| !id.is_empty())
                .copied()
                .collect();
            assert_eq!(real.join(" "), wanted, "{formats:?}");
        }
    }

    #[test]
    fn a_moving_gif_alone_is_offered_what_keeps_it_moving() {
        let mut gif = files(&["gif"]);
        gif[0].animated = true;
        let shown = |files: &[WirlFile], can: &WirlCapabilities| {
            let ids = wirl_slots(files, can).map(|s| s.id);
            ids[..5].join(" ").trim_end().to_owned()
        };
        assert_eq!(shown(&gif, &everything()), "gif.edit gif.frames files.zip");
        let none = WirlCapabilities::default();
        assert_eq!(shown(&gif, &none), "gif.frames files.zip");
        // Beside other pictures it counts as one of them.
        gif.push(WirlFile::new("jpeg"));
        assert_eq!(
            shown(&gif, &everything()),
            shown(&files(&["gif", "jpeg"]), &everything())
        );
        let mut webp = files(&["webp"]);
        webp[0].animated = true;
        assert_eq!(
            shown(&webp, &everything()),
            shown(&files(&["webp"]), &everything())
        );
    }

    #[test]
    fn a_video_without_sound_is_not_offered_its_sound() {
        let mut film = files(&["mov"]);
        assert_eq!(wirl_slots(&film, &everything())[0].id, "video.audio");
        film[0].silent = true;
        let slots = wirl_slots(&film, &everything());
        assert_eq!(slots[0].id, "video.mp4");
        assert!(slots.iter().all(|s| s.id != "video.audio"));
        // One silent video among several would stop the whole action.
        film.push(WirlFile::new("mp4"));
        assert!(
            wirl_slots(&film, &everything())
                .iter()
                .all(|s| s.id != "video.audio")
        );
    }

    #[test]
    fn never_more_than_five_actions_and_always_a_studio_route() {
        let can = everything();
        for formats in [
            &["jpeg"][..],
            &["png", "png"],
            &["heif"],
            &["svg", "svg"],
            &["pdf"],
            &["pdf", "pdf", "pdf"],
            &["docx", "docx"],
            &["xlsx"],
            &["wav"],
            &["mp4", "mov"],
            &["zip"],
            &["png", "pdf"],
        ] {
            let slots = wirl_slots(&files(formats), &can);
            let real = slots[..5].iter().filter(|s| s.operation.is_some()).count();
            assert!(real <= 5, "{formats:?}");
            assert_eq!(slots[5].operation, Some(WirlOperation::MoreTools));
            // The visible wheel keeps the worker's order: actions first, blanks after.
            let blanks = slots[..5].iter().filter(|s| s.operation.is_none()).count();
            assert_eq!(real + blanks, 5);
            assert!(slots[..real].iter().all(|s| s.operation.is_some()));
        }
    }

    #[test]
    fn missing_encoders_remove_actions() {
        let bare = WirlCapabilities {
            audio_outputs: vec!["wav", "flac"],
            ..Default::default()
        };
        let video = ids(&["mov"], &bare);
        for missing in ["video.mp4", "video.frame", "video.gif", "video.trim"] {
            assert!(!video.contains(&missing), "{missing}");
        }
        assert_eq!(video[0], "video.audio");
        let audio = ids(&["wav"], &bare);
        assert!(!audio.contains(&"audio.m4a") && !audio.contains(&"audio.mp3"));
        assert!(audio.contains(&"audio.flac"));
    }

    #[test]
    fn locked_pdfs_and_huge_selections_go_to_studio() {
        let mut locked = files(&["pdf"]);
        locked[0].locked = true;
        assert_eq!(wirl_slots(&locked, &everything())[0].id, "pdf.unlock");
        let many = vec![WirlFile::new("png"); MAX_FILES + 1];
        let slots = wirl_slots(&many, &everything());
        assert!(slots[..5].iter().all(|s| s.operation.is_none()));
    }

    #[test]
    fn quick_conversions_use_safe_settings() {
        assert_eq!(image_options(Format::Webp, "jpeg", 0).quality, Some(82));
        assert_eq!(image_options(Format::Webp, "png", 0).quality, None);
        for (format, source) in [
            (Format::Jpeg, "png"),
            (Format::Webp, "jpeg"),
            (Format::Png, "jpeg"),
        ] {
            image_options(format, source, 0).validate(format).unwrap();
        }
        image_options(Format::Jpeg, "jpeg", 90)
            .validate(Format::Jpeg)
            .unwrap();
    }
}
