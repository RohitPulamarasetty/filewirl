//! Offline tools for documents, spreadsheets, presentations, data, archives,
//! audio and video. Every tool reads its inputs, writes new files beside them
//! or in a chosen folder through the exclusive no-clobber commit, and validates
//! what it wrote before reporting success. Originals are never modified.
use crate::{Cancellation, Error, output};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsStr,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

mod archive;
mod barcode;
pub(crate) mod clock;
#[cfg(test)]
mod codec_tests;
mod data;
mod doc;
mod document;
pub use data::{DataProblem, data_problem};
pub use document::document_preview;
mod gif_edit;
mod html;
mod media;
mod media_preview;
pub use media_preview::{MediaPreview, media_preview};
mod ocr_tool;
mod office;
mod pdf_crop;
pub(crate) mod pdf_fonts;
mod pdf_media;
mod pdf_repair;
mod pdf_sheets;
mod pdf_target;
pub(crate) mod pdf_text;
mod pdf_writer;
mod picture;
mod provenance;
mod qr;
mod reformat;
#[cfg(test)]
mod settings_tests;
mod sheet;
mod strip;
mod subtitle_text;
mod subtitles;
mod table_edit;
mod workbook;
pub use sheet::{ColumnFacts, TablePreview, TableView, table_preview};
pub use table_edit::{
    CellEdit as TableCell, Filter as TableFilter, Rename as TableRename, Sort as TableSort,
    TableEdit,
};
mod system_video;
mod utilities;
pub use system_video::{CodecSupport, media_codecs};
mod video;
mod video_colour;
pub use video::{system_video_outputs_with, video_codecs_with, video_outputs_with};
mod video_mute;

pub use media::{
    MediaInfo, aac_bitrates_with, audio_outputs_with, available_audio_outputs, media_engine,
    silent, system_media_available,
};

/// Inputs read into memory are bounded; archives and media stream instead.
pub(crate) fn max_in_memory() -> u64 {
    crate::decode_bytes()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileFamily {
    Document,
    Spreadsheet,
    Presentation,
    Data,
    Archive,
    Audio,
    Video,
    Image,
    Pdf,
    Other,
}

/// Settings shared by the file tools. Each tool reads only what applies to it
/// and rejects settings that make no sense for it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FileToolOptions {
    /// Target format as a file extension, such as `docx`, `csv` or `m4a`.
    pub to: Option<String>,
    /// Output name without extension, for tools that write one file from many.
    pub name: Option<String>,
    /// Pretty-print structured data instead of minifying it.
    pub pretty: Option<bool>,
    /// Indentation width for pretty output, 1 to 8.
    pub indent: Option<u8>,
    /// Field delimiter for delimited text output, one character.
    pub delimiter: Option<String>,
    /// The first CSV row names the columns.
    pub header: Option<bool>,
    /// Rows per file when splitting tables.
    pub rows_per_file: Option<u64>,
    /// Remove repeated rows.
    pub dedupe: Option<bool>,
    /// Trim spaces around values.
    pub trim: Option<bool>,
    /// Remove rows where every value is empty.
    pub drop_empty: Option<bool>,
    /// Worksheet to read; every worksheet when omitted.
    pub sheet: Option<String>,
    /// Source text encoding label, such as `windows-1252` or `shift_jis`.
    pub encoding: Option<String>,
    /// Field delimiter of delimited text being read: one character, `tab`, or
    /// `auto` (the default) to detect it.
    pub input_delimiter: Option<String>,
    /// Edits applied by the table editor.
    pub edit: Option<TableEdit>,
    /// Line endings for text output: `lf`, `crlf` or `keep`.
    pub line_endings: Option<String>,
    /// Compression level, 0 (store) to 9 (smallest).
    pub level: Option<u8>,
    /// Password to open a protected archive, or to protect a new ZIP or 7Z.
    /// Used for one run only; never stored or logged.
    pub password: Option<String>,
    /// Include speaker notes when converting slides.
    pub notes: Option<bool>,
    /// Page size for PDF output: `a4` or `letter`, and `a3` for sheets of pages.
    pub page: Option<String>,
    /// Start time in seconds for audio and video.
    pub start: Option<f64>,
    /// End time in seconds for audio and video.
    pub end: Option<f64>,
    /// Gain in decibels, -60 to 30.
    pub gain_db: Option<f64>,
    /// Raise the loudest peak to -1 dBFS.
    pub normalize: Option<bool>,
    /// Output channels, 1 (mono) to 8; stereo is 2.
    pub channels: Option<u8>,
    /// Output sample rate in hertz.
    pub sample_rate: Option<u32>,
    /// Fade in, in seconds.
    pub fade_in: Option<f64>,
    /// Fade out, in seconds.
    pub fade_out: Option<f64>,
    /// Encoder bitrate in kilobits per second, for lossy audio.
    pub bitrate: Option<u32>,
    /// Video size and codec preset: `2160p`, `1080p`, `720p`, `540p`, `480p`,
    /// `hevc-1080p`, `hevc-2160p`, `hevc-best`, `best`, `medium`, `small`, `prores`.
    pub preset: Option<String>,
    /// Video quality: `smaller`, `balanced` or `high`.
    pub quality: Option<String>,
    /// Video bitrate in kilobits per second.
    pub video_bitrate: Option<u32>,
    /// Video frames per second, or how many pictures per second to save.
    pub fps: Option<f64>,
    /// Turn video clockwise by 90, 180 or 270 degrees.
    pub rotate: Option<u16>,
    /// Mirror video `horizontal` or `vertical`.
    pub flip: Option<String>,
    /// Pixels to cut from a video: top, right, bottom, left.
    pub crop: Option<Vec<u32>>,
    /// Leave the sound out of a converted video.
    pub mute: Option<bool>,
    /// Combine every input into one output.
    pub combine: Option<bool>,
    /// Checksum algorithm: `sha256` (default), `sha512`, `sha1` or `md5`.
    pub algorithm: Option<String>,
    /// Also group pictures that look alike when finding duplicates.
    pub similar: Option<bool>,
    /// How different two alike pictures may be, 0 to 16 of 64 hash bits.
    pub threshold: Option<u8>,
    /// Batch rename pattern with `{name}`, `{n}`, `{date}`, `{folder}`, `{ext}`.
    pub pattern: Option<String>,
    /// Text to find in each name before the pattern is applied.
    pub find: Option<String>,
    /// Replacement for `find`.
    pub replace: Option<String>,
    /// Ignore letter case: in `find` when renaming, or when comparing lines.
    pub ignore_case: Option<bool>,
    /// Compare lines without regard to spaces, tabs and line endings.
    pub ignore_space: Option<bool>,
    /// Spaces in new names: `keep`, `dash`, `underscore` or `remove`.
    pub spaces: Option<String>,
    /// Characters to drop from the start and the end of each name.
    pub drop_start: Option<u16>,
    pub drop_end: Option<u16>,
    /// The order files are numbered in: `list`, `name` or `date`.
    pub order: Option<String>,
    /// How far apart the numbers in `{n}` are.
    pub number_step: Option<u32>,
    /// Letter case for new names: `keep`, `lower`, `upper` or `title`.
    pub case: Option<String>,
    /// First number for `{n}`.
    pub start_number: Option<u64>,
    /// Minimum digits for `{n}`, padded with zeros.
    pub digits: Option<u8>,
    /// Rename the originals instead of making renamed copies.
    pub in_place: Option<bool>,
    /// Plan only: report what would happen without writing.
    pub preview: Option<bool>,
    /// Part size in bytes when splitting a file.
    pub part_bytes: Option<u64>,
    /// Text or a link to put in a QR code.
    pub text: Option<String>,
    /// Picture size in pixels, such as a QR code's width.
    pub size: Option<u32>,
    /// QR error correction: `low`, `medium`, `quartile` or `high`.
    pub error_correction: Option<String>,
    /// Files and folders to take out of an archive; everything when omitted.
    pub entries: Option<Vec<String>>,
    /// Playback speed keeping the pitch: audio 0.5 to 3, video 0.5 to 2.
    pub speed: Option<f64>,
    /// Shorten silent stretches of audio.
    pub remove_silence: Option<bool>,
    /// Level counted as silence in decibels, -80 to -20.
    pub silence_db: Option<f64>,
    /// Silences at least this long, in seconds, are shortened.
    pub silence_seconds: Option<f64>,
    /// Length in seconds of each part when splitting audio or video.
    pub segment: Option<f64>,
    /// How many equal parts to split audio or video into, 2 to 100.
    pub parts: Option<u16>,
    /// Times in seconds where splitting starts a new part, in order.
    pub cuts: Option<Vec<f64>>,
    /// Audio tags to set; an empty value removes the tag.
    pub tags: Option<std::collections::BTreeMap<String, String>>,
    /// Video aspect ratio, such as `16:9` or `1:1`.
    pub aspect: Option<String>,
    /// How to reach the aspect ratio: `crop` (default) or `pad`.
    pub fit: Option<String>,
    /// Colours in an edited GIF, 2 to 256.
    pub colors: Option<u16>,
    /// Integrated loudness to bring audio to, in LUFS, -36 to -8.
    pub loudness: Option<f64>,
    /// When removing media metadata, keep the title and artist.
    pub keep_title_artist: Option<bool>,
    /// When removing media metadata, keep the cover picture.
    pub keep_cover: Option<bool>,
    /// How added audio meets a video's own: `replace` (default) or `mix`.
    pub audio_mode: Option<String>,
    /// Gain for the video's own sound when mixing, in decibels, -60 to 30.
    pub original_gain_db: Option<f64>,
    /// Seconds into the video where added audio starts; negative skips that
    /// much of the added audio instead. Subtitle tools move every subtitle
    /// by this many seconds.
    pub offset: Option<f64>,
    /// Repeat added audio until the video ends.
    pub loop_audio: Option<bool>,
    /// Barcode type: `code128`, `code39`, `ean13`, `ean8`, `upca`, `itf`,
    /// `datamatrix` or `pdf417`.
    pub symbology: Option<String>,
    /// Print the text under a barcode made of bars.
    pub show_text: Option<bool>,
    /// Three-letter language of subtitles added to a video, or the language
    /// of the text to recognise, as `ocr_languages` names it.
    pub language: Option<String>,
    /// Largest size in bytes a compressed PDF or a converted video may have.
    pub target_bytes: Option<u64>,
    /// Lowest picture quality, 20 to 95, a target size may use.
    pub min_quality: Option<u8>,
    /// PDF pages to use, such as `1-3, 5`; every page when empty.
    pub pages: Option<String>,
    /// PDF pages on each side of a sheet: 2, 4, 6, 8, 9 or 16.
    pub per_sheet: Option<u8>,
    /// Order PDF pages so the printed sheets fold into a booklet.
    pub booklet: Option<bool>,
    /// Draw a thin line round each page on a sheet.
    pub border: Option<bool>,
    /// Millimetres left between pages on a sheet, 0 to 30.
    pub gap_mm: Option<f64>,
    /// Millimetres to trim from a PDF page: top, right, bottom, left.
    pub margins: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileToolRequest {
    pub protocol: u8,
    /// Always `file_tool`; routes the worker request.
    pub operation: String,
    /// A tool id from the registry, such as `document-convert`.
    pub tool: String,
    pub inputs: Vec<PathBuf>,
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    #[serde(default)]
    pub options: FileToolOptions,
    /// Folders the inputs were chosen as part of. A new archive keeps their
    /// structure and is saved beside them.
    #[serde(default)]
    pub roots: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileToolOutput {
    pub path: PathBuf,
    pub bytes: u64,
    /// The output is a folder of files.
    pub directory: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileToolCompleted {
    pub outputs: Vec<FileToolOutput>,
    pub source_bytes: u64,
    /// Things the person should know, such as characters a PDF font lacks.
    pub notices: Vec<String>,
    /// Before and after pairs, such as old and new names, for review.
    #[serde(default)]
    pub preview: Vec<(String, String)>,
    /// Files that belong together, such as copies of one another.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<FileGroup>,
    /// Files of a batch that could not be processed; the others were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<FileFailure>,
    /// Stopped part way through a batch: `outputs` were finished before that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
}

/// One file of a batch that could not be processed, and why.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileFailure {
    /// Its place among the inputs.
    pub file: usize,
    pub name: String,
    pub message: String,
}

/// Files that are identical or look alike, by their place among the inputs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileGroup {
    pub identical: bool,
    pub files: Vec<usize>,
    /// The name of the folder each one is in, to tell same-named files apart.
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileToolProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
}

/// A description of one file: what it is and what is inside, without writing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileReport {
    pub family: FileFamily,
    pub format: String,
    pub bytes: u64,
    /// Label and value pairs, such as ("Pages", "4") or ("Duration", "3:12").
    pub details: Vec<(String, String)>,
    /// Archive entries, worksheet names, slides, tracks.
    pub items: Vec<String>,
    /// A video that certainly has no sound. Told by `recognise_file` only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// A picture that moves or holds several, which the picture tools refuse.
    /// Told by `recognise_file` only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub animated: bool,
}

pub type Progress<'a> = &'a dyn Fn(FileToolProgress);

/// The format of a file from its signature, falling back to its extension.
pub fn detect_format(path: &Path) -> Result<String, Error> {
    let mut head = [0u8; 512];
    let mut file = crate::open_regular(path)?;
    let mut read = 0;
    while read < head.len() {
        let n = file.read(&mut head[read..])?;
        if n == 0 {
            break;
        }
        read += n;
    }
    Ok(sniff(&head[..read], &extension(path)))
}

pub(crate) fn extension(path: &Path) -> String {
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    for compound in ["tar.gz", "tar.bz2", "tar.xz"] {
        if name.ends_with(&format!(".{compound}")) {
            return compound.into();
        }
    }
    path.extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn sniff(head: &[u8], ext: &str) -> String {
    let ext = match ext {
        "jpg" => "jpeg",
        "htm" | "xhtml" => "html",
        "yml" => "yaml",
        "ndjson" => "jsonl",
        "markdown" | "mdown" | "mkd" => "md",
        "text" | "log" => "txt",
        "tgz" => "tar.gz",
        "aif" => "aiff",
        "oga" => "ogg",
        e => e,
    };
    let starts = |s: &[u8]| head.starts_with(s);
    if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        // Office and EPUB packages are ZIP archives; the extension says which.
        return match ext {
            "docx" | "docm" | "xlsx" | "xlsm" | "pptx" | "pptm" | "odt" | "ods" | "odp"
            | "epub" | "xlsb" => ext.into(),
            _ => "zip".into(),
        };
    }
    if starts(&[0x1f, 0x8b]) {
        return if ext == "tar.gz" {
            ext.into()
        } else {
            "gz".into()
        };
    }
    if starts(b"7z\xBC\xAF\x27\x1C") {
        return "7z".into();
    }
    if starts(b"BZh") && head.get(3).is_some_and(|b| (b'1'..=b'9').contains(b)) {
        return if ext == "tar.bz2" || ext == "tbz2" || ext == "tbz" {
            "tar.bz2".into()
        } else {
            "bz2".into()
        };
    }
    if starts(b"\xFD7zXZ\x00") {
        return if ext == "tar.xz" || ext == "txz" {
            "tar.xz".into()
        } else {
            "xz".into()
        };
    }
    if starts(b"Rar!\x1A\x07") {
        return "rar".into();
    }
    if head.len() > 262 && &head[257..262] == b"ustar" {
        return "tar".into();
    }
    if starts(b"\x89PNG\r\n\x1a\n") {
        return "png".into();
    }
    if starts(&[0xFF, 0xD8, 0xFF]) {
        return "jpeg".into();
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return "gif".into();
    }
    if starts(b"RIFF") && head.len() >= 12 && &head[8..12] == b"WEBP" {
        return "webp".into();
    }
    if starts(b"%PDF-") {
        return "pdf".into();
    }
    if starts(b"{\\rtf") {
        return "rtf".into();
    }
    if starts(&[0xD0, 0xCF, 0x11, 0xE0]) {
        // OLE compound files: legacy Office.
        return match ext {
            "xls" | "doc" | "ppt" => ext.into(),
            _ => "ole".into(),
        };
    }
    if starts(b"RIFF") && head.len() >= 12 && &head[8..12] == b"WAVE" {
        return "wav".into();
    }
    if starts(b"FORM") && head.len() >= 12 && (&head[8..12] == b"AIFF" || &head[8..12] == b"AIFC") {
        return "aiff".into();
    }
    if starts(b"fLaC") {
        return "flac".into();
    }
    if starts(b"OggS") {
        return if ext == "opus" {
            "opus".into()
        } else {
            "ogg".into()
        };
    }
    if starts(b"caff") {
        return "caf".into();
    }
    if starts(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return if ext == "webm" {
            "webm".into()
        } else {
            "mkv".into()
        };
    }
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        let brand = &head[8..12];
        return match brand {
            b"M4A " | b"M4B " => "m4a".into(),
            b"qt  " => "mov".into(),
            b"M4V " | b"M4VH" | b"M4VP" => "m4v".into(),
            // Still pictures use the same container as MP4 video.
            b"avif" | b"avis" => "avif".into(),
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" => still(ext, "heic"),
            b"mif1" | b"msf1" => still(ext, "heic"),
            _ if matches!(ext, "m4a" | "mov" | "m4v" | "3gp" | "mp4") => ext.into(),
            _ => "mp4".into(),
        };
    }
    // FF FE is the UTF-16 LE byte-order mark as well as an MP3 frame sync, so a
    // text file such as Excel's "Unicode Text" export is only audio when its
    // extension says so.
    let utf16_text = starts(&[0xFF, 0xFE]) && !matches!(ext, "mp3" | "mp2" | "mpga");
    if starts(b"ID3")
        || (head.len() > 1
            && head[0] == 0xFF
            && head[1] & 0xE0 == 0xE0
            && ext != "aac"
            && !utf16_text)
    {
        return if ext == "aac" {
            "aac".into()
        } else {
            "mp3".into()
        };
    }
    ext.into()
}

/// The name a HEIF-family picture goes by, trusting its own extension.
fn still(ext: &str, otherwise: &str) -> String {
    match ext {
        "heic" | "heif" | "avif" => ext.into(),
        _ => otherwise.into(),
    }
}

pub fn family(format: &str) -> FileFamily {
    match format {
        "docx" | "docm" | "doc" | "odt" | "rtf" | "md" | "txt" | "html" | "epub" => {
            FileFamily::Document
        }
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" | "csv" | "tsv" => FileFamily::Spreadsheet,
        "pptx" | "pptm" | "ppt" | "odp" => FileFamily::Presentation,
        "json" | "jsonl" | "yaml" | "toml" | "xml" => FileFamily::Data,
        "zip" | "tar" | "tar.gz" | "gz" | "7z" | "rar" | "bz2" | "xz" | "tar.bz2" | "tar.xz" => {
            FileFamily::Archive
        }
        "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" | "opus" | "aiff" | "caf" => {
            FileFamily::Audio
        }
        "mp4" | "mov" | "m4v" | "mkv" | "webm" | "3gp" | "avi" => FileFamily::Video,
        "pdf" => FileFamily::Pdf,
        "jpeg" | "png" | "webp" | "gif" | "tiff" | "tif" | "bmp" | "ico" | "svg" | "avif"
        | "heic" | "heif" | "jxl" | "jp2" => FileFamily::Image,
        _ => FileFamily::Other,
    }
}

/// Videos the media engine reads and anything with sound.
const ADD_AUDIO_READS: &[&str] = &[
    "mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi", "mp3", "m4a", "aac", "wav", "flac", "ogg",
    "aiff", "caf",
];

/// File extensions the file tools open, for choosers and drops. Images and
/// PDFs have their own workspaces and are not listed.
pub const OPEN_EXTENSIONS: &[&str] = &[
    "docx", "docm", "odt", "rtf", "md", "markdown", "txt", "text", "log", "srt", "html", "htm",
    "epub", "xlsx", "xlsm", "xlsb", "xls", "ods", "pptx", "pptm", "odp", "csv", "tsv", "json",
    "jsonl", "ndjson", "yaml", "yml", "toml", "xml", "zip", "tar", "gz", "tgz", "7z", "bz2", "xz",
    "mp3", "m4a", "aac", "wav", "flac", "ogg", "aiff", "aif", "caf", "mp4", "mov", "m4v", "mkv",
    "vtt", "ass", "ssa", "webm", "3gp", "avi", "b64", "base64", "opus", "tbz2", "tbz", "txz",
    "xhtml",
];

/// What each file tool reads and can save, for discovery. The engines check
/// the actual file when it is opened.
pub fn file_tool_formats(tool: &str) -> Option<(Vec<&'static str>, Vec<&'static str>)> {
    const SHEETS: &[&str] = &[
        "xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv", "json", "yaml", "toml", "xml",
    ];
    let (reads, writes): (&[&str], &[&str]) = match tool {
        "data-convert" => (data::READS, data::WRITES),
        "data-format" => (&["json", "jsonl", "yaml", "toml", "xml"], &[]),
        "csv-merge" | "csv-split" | "csv-clean" => (&["csv", "tsv"], &["csv", "tsv"]),
        "text-encoding" => (
            &[
                "txt", "csv", "tsv", "md", "html", "xml", "json", "srt", "log",
            ],
            &[],
        ),
        "base64" => (&["any_regular_file"], &[]),
        "archive-create" => (&["any_regular_file"], archive::WRITES),
        "archive-extract" => (archive::READS, &[]),
        "archive-test" => (archive::READS, &["txt"]),
        "archive-convert" => (archive::REPACKS, archive::WRITES),
        "document-convert" => (
            &["docx", "docm", "odt", "rtf", "md", "txt", "html", "pdf"],
            document::WRITES,
        ),
        "document-merge" => (document::READS, document::WRITES),
        "slides-convert" => (&["pptx", "pptm", "odp"], document::WRITES),
        "ebook-convert" => (&["epub"], document::WRITES),
        "office-media" => (
            &[
                "docx", "docm", "pptx", "pptm", "xlsx", "xlsm", "odt", "odp", "ods", "epub", "pdf",
            ],
            &[],
        ),
        "sheet-convert" => (SHEETS, sheet::WRITES),
        "sheet-merge" => (SHEETS, &["xlsx"]),
        "sheet-edit" => (SHEETS, table_edit::WRITES),
        "audio-convert" | "audio-merge" => (media::AUDIO_READS, media::AUDIO_WRITES),
        "audio-split" => (media::AUDIO_READS, media::AUDIO_WRITES),
        "audio-tags" => (&["mp3", "m4a", "flac", "ogg", "opus"], &[]),
        "video-convert" => (video::ENGINE_READS, video::ENGINE_WRITES),
        "video-split" | "video-merge" => (video::ENGINE_READS, video::JOIN_WRITES),
        "video-gif-edit" => (&["gif"], &["gif"]),
        "video-frames" => (video::ENGINE_READS, video::FRAME_WRITES),
        "video-audio" => (video::ENGINE_READS, media::AUDIO_WRITES),
        "file-report" => (&["any_regular_file"], &["csv", "txt", "json"]),
        "file-hashes" => (&["any_regular_file"], utilities::ALGORITHMS),
        "hash-verify" => (&["sha256", "sha512", "sha1", "md5", "txt"], &["txt"]),
        "duplicates" => (&["any_regular_file"], &["csv"]),
        "file-compare" => (&["any_regular_file"], &["txt"]),
        "batch-rename" => (&["any_regular_file"], &[]),
        "file-split" => (&["any_regular_file"], &[]),
        "file-join" => (&["any_regular_file"], &[]),
        "pdf-text" => (&["pdf"], pdf_text::WRITES),
        "pdf-sheets" => (&["pdf"], &[]),
        "ocr" => (ocr_tool::READS, ocr_tool::WRITES),
        "pdf-crop" => (&["pdf"], &[]),
        "pdf-target-size" => (&["pdf"], &[]),
        "video-mute" => (video_mute::READS, &[]),
        "media-strip" => (strip::READS, &[]),
        // The first file is the video; the second is any recording with sound.
        "video-add-audio" => (ADD_AUDIO_READS, video::JOIN_WRITES),
        "qr-create" => (&["txt", "csv", "md"], qr::WRITES),
        "barcode-create" => (&["txt", "csv", "md"], barcode::WRITES),
        "subtitle-convert" => (subtitles::READS, subtitles::WRITES),
        "subtitle-extract" => (subtitles::VIDEO_READS, subtitles::WRITES),
        // One video and its subtitle files.
        "subtitle-add" => (subtitles::ADD_READS, subtitles::ADD_WRITES),
        "pdf-repair" => (&["pdf"], &[]),
        "qr-read" | "barcode-read" => (
            &[
                "png", "jpeg", "jpg", "webp", "heic", "heif", "avif", "tiff", "bmp", "gif",
            ],
            &["txt", "csv", "json"],
        ),
        _ => return None,
    };
    Some((reads.to_vec(), writes.to_vec()))
}

/// What a file is and its size, and what decides which quick actions can work.
pub fn recognise_file(path: &Path, cancel: &Cancellation) -> Result<FileReport, Error> {
    let mut report = basics(path)?;
    match report.family {
        FileFamily::Video => report.silent = silent(path),
        FileFamily::Image => {
            report.animated = crate::inspect(path, cancel).is_ok_and(|info| info.animated);
        }
        _ => {}
    }
    Ok(report)
}

fn basics(path: &Path) -> Result<FileReport, Error> {
    let format = detect_format(path)?;
    Ok(FileReport {
        family: family(&format),
        format,
        bytes: fs::metadata(path)?.len(),
        details: Vec::new(),
        items: Vec::new(),
        silent: false,
        animated: false,
    })
}

/// Describe a file without writing anything.
pub fn inspect_file(path: &Path, cancel: &Cancellation) -> Result<FileReport, Error> {
    let mut report = basics(path)?;
    let format = report.format.clone();
    let details = match report.family {
        FileFamily::Archive => archive::inspect(path, &format, &mut report, cancel),
        FileFamily::Audio | FileFamily::Video => media::inspect(path, &format, &mut report),
        FileFamily::Spreadsheet => sheet::inspect(path, &mut report),
        FileFamily::Document | FileFamily::Presentation => {
            document::inspect(path, &format, &mut report)
        }
        FileFamily::Data => data::inspect(path, &format, &mut report),
        _ => Ok(()),
    };
    // A file whose details can't be read still opens, so it can be archived
    // or encoded; the tools that need its contents check it again and explain.
    match details {
        Err(Error::Cancelled) => Err(Error::Cancelled),
        Err(Error::Io(e)) => Err(Error::Io(e)),
        Err(e) => {
            report.details.push(("Note".into(), e.to_string()));
            Ok(report)
        }
        Ok(()) => Ok(report),
    }
}

const AUDIO_EDITS: &[&str] = &[
    "start",
    "end",
    "gain_db",
    "normalize",
    "channels",
    "sample_rate",
    "fade_in",
    "fade_out",
    "bitrate",
    "speed",
    "remove_silence",
    "silence_db",
    "silence_seconds",
    "loudness",
];
const TABLE_READ: &[&str] = &["input_delimiter", "encoding", "header"];

/// The settings each file tool reads, besides `to`, `name` and `preview`,
/// which every tool takes. A setting outside this list would be accepted and
/// do nothing, so it is refused instead. Studio sends only these per tool.
fn tool_settings(tool: &str) -> Option<Vec<&'static str>> {
    let own: &[&str] = match tool {
        "document-convert" | "slides-convert" | "ebook-convert" => {
            &["combine", "page", "line_endings", "notes"]
        }
        "document-merge" => &["notes", "page", "line_endings"],
        "office-media" | "file-report" | "file-join" | "qr-read" | "video-mute" | "base64" => &[],
        "sheet-convert" => &[
            "page",
            "line_endings",
            "delimiter",
            "sheet",
            "pretty",
            "indent",
        ],
        "sheet-merge" => &["page", "line_endings", "delimiter", "sheet"],
        "sheet-edit" => &["trim", "dedupe", "drop_empty", "sheet", "delimiter", "edit"],
        "data-convert" => &["pretty", "indent", "line_endings", "delimiter"],
        "data-format" => &["pretty", "indent"],
        "csv-merge" => &["delimiter"],
        "csv-split" => &["rows_per_file", "delimiter"],
        "csv-clean" => &["trim", "dedupe", "drop_empty", "delimiter"],
        "text-encoding" => &["encoding", "line_endings"],
        "archive-create" | "archive-convert" => &["level", "password"],
        "archive-extract" => &["password", "entries"],
        "archive-test" => &["password"],
        "audio-convert" => &["combine"],
        "audio-merge" | "video-audio" => &[],
        "audio-split" => &["segment", "parts", "cuts", "bitrate"],
        "audio-tags" => &["tags"],
        "video-convert" => &[
            "preset",
            "quality",
            "video_bitrate",
            "target_bytes",
            "mute",
            "fps",
            "rotate",
            "flip",
            "aspect",
            "fit",
            "crop",
            "start",
            "end",
            "speed",
        ],
        "video-split" => &["segment", "parts", "cuts", "preset", "quality", "mute"],
        "video-merge" => &["preset", "quality", "mute", "fps"],
        "video-gif-edit" => &["size", "speed", "fps", "colors"],
        "video-frames" => &["preset", "start", "end", "fps"],
        "media-strip" => &["keep_title_artist", "keep_cover"],
        "video-add-audio" => &[
            "audio_mode",
            "gain_db",
            "original_gain_db",
            "offset",
            "loop_audio",
        ],
        "file-hashes" | "hash-verify" => &["algorithm"],
        "duplicates" => &["similar", "threshold"],
        "batch-rename" => &[
            "pattern",
            "find",
            "replace",
            "case",
            "start_number",
            "digits",
            "in_place",
            "ignore_case",
            "spaces",
            "drop_start",
            "drop_end",
            "order",
            "number_step",
        ],
        "file-compare" => &["ignore_case", "ignore_space"],
        "file-split" => &["part_bytes"],
        "pdf-text" => &["pages", "password"],
        "pdf-sheets" => &[
            "pages",
            "password",
            "per_sheet",
            "booklet",
            "border",
            "gap_mm",
            "page",
        ],
        "ocr" => &["language", "pages", "password", "combine"],
        "pdf-crop" => &["pages", "margins"],
        "pdf-target-size" => &["target_bytes", "min_quality", "password"],
        "qr-create" => &["text", "size", "error_correction"],
        "barcode-create" => &["text", "size", "symbology", "show_text"],
        "barcode-read" | "subtitle-extract" => &[],
        "subtitle-convert" => &["offset", "encoding"],
        "subtitle-add" => &["offset", "encoding", "language"],
        "pdf-repair" => &["password"],
        _ => return None,
    };
    let mut all = own.to_vec();
    if matches!(tool, "audio-convert" | "audio-merge" | "video-audio") {
        all.extend_from_slice(AUDIO_EDITS);
    }
    if matches!(
        tool,
        "sheet-convert"
            | "sheet-merge"
            | "sheet-edit"
            | "data-convert"
            | "csv-merge"
            | "csv-split"
            | "csv-clean"
    ) {
        all.extend_from_slice(TABLE_READ);
    }
    Some(all)
}

fn reject_unused_settings(tool: &str, options: &FileToolOptions) -> Result<(), Error> {
    let Some(allowed) = tool_settings(tool) else {
        return Ok(());
    };
    let serde_json::Value::Object(set) = serde_json::to_value(options)
        .map_err(|_| Error::InvalidOptions("The settings could not be read.".into()))?
    else {
        return Ok(());
    };
    for (key, value) in set {
        if value.is_null() || matches!(key.as_str(), "to" | "name" | "preview") {
            continue;
        }
        if !allowed.contains(&key.as_str()) {
            return Err(Error::InvalidOptions(format!(
                "{tool} has no setting called \"{key}\"; it would be ignored. Remove it."
            )));
        }
    }
    Ok(())
}

/// Whether each of several files gets a result of its own, so that they can be
/// processed one by one. Other tools make one result from all of them.
fn one_by_one(request: &FileToolRequest) -> bool {
    let options = &request.options;
    request.inputs.len() > 1
        && matches!(
            request.tool.as_str(),
            "data-convert"
                | "data-format"
                | "csv-split"
                | "csv-clean"
                | "text-encoding"
                | "base64"
                | "archive-extract"
                | "archive-convert"
                | "document-convert"
                | "slides-convert"
                | "ebook-convert"
                | "office-media"
                | "sheet-convert"
                | "sheet-edit"
                | "audio-convert"
                | "audio-split"
                | "audio-tags"
                | "video-convert"
                | "video-split"
                | "video-gif-edit"
                | "video-frames"
                | "video-audio"
                | "video-mute"
                | "media-strip"
                | "pdf-text"
                | "pdf-sheets"
                | "pdf-crop"
                | "pdf-target-size"
                | "pdf-repair"
                | "ocr"
                | "subtitle-convert"
                | "subtitle-extract"
        )
        && options.combine != Some(true)
        // These belong to one file; the tools say so when given several.
        && options.preview != Some(true)
        && options.entries.is_none()
        && options.edit.as_ref().is_none_or(|e| e.cells.is_empty())
}

/// Processes several files one after the other. A file that can't be processed
/// is reported and the rest still are; it is an error only when none could be.
fn run_batch(
    request: &FileToolRequest,
    cancel: &Cancellation,
    progress: Progress,
) -> Result<FileToolCompleted, Error> {
    let files = request.inputs.len();
    let mut done = FileToolCompleted::default();
    let mut first_error = None;
    let mut notices: Vec<(usize, String)> = Vec::new();
    for (index, input) in request.inputs.iter().enumerate() {
        let one = FileToolRequest {
            inputs: vec![input.clone()],
            options: FileToolOptions {
                // A typed name is for a single result.
                name: None,
                ..request.options.clone()
            },
            ..request.clone()
        };
        let step = |p: FileToolProgress| {
            // A long encode counts in thousandths; everything else counts files.
            if p.stage == "encoding" && p.total == 1000 {
                progress(p)
            } else {
                progress(FileToolProgress {
                    completed: index + usize::from(p.total > 0 && p.completed >= p.total),
                    total: files,
                    ..p
                })
            }
        };
        let result = cancel.check().and_then(|()| {
            progress(FileToolProgress {
                stage: "working".into(),
                completed: index,
                total: files,
            });
            run_file_tool(&one, cancel, &step)
        });
        match result {
            Ok(made) => {
                done.outputs.extend(made.outputs);
                done.source_bytes += made.source_bytes;
                done.preview.extend(made.preview);
                notices.extend(made.notices.into_iter().map(|n| (index, n)));
            }
            Err(Error::Cancelled) if done.outputs.is_empty() => return Err(Error::Cancelled),
            Err(Error::Cancelled) => {
                done.stopped = true;
                break;
            }
            Err(error) => {
                done.failures.push(FileFailure {
                    file: index,
                    name: display_name(input),
                    message: error.to_string(),
                });
                first_error.get_or_insert(error);
            }
        }
    }
    if done.outputs.is_empty() {
        return Err(first_error.unwrap_or(Error::InvalidOutput));
    }
    // What holds for every file is said once; the rest names its file.
    for (index, notice) in &notices {
        let everywhere = (0..files)
            .filter(|i| done.failures.iter().all(|f| f.file != *i))
            .all(|i| notices.contains(&(i, notice.clone())));
        let name = display_name(&request.inputs[*index]);
        let text = if everywhere || notice.contains(&name) {
            notice.clone()
        } else {
            format!("{name}: {notice}")
        };
        if !done.notices.contains(&text) {
            done.notices.push(text);
        }
    }
    if !done.stopped {
        progress(FileToolProgress {
            stage: "finishing".into(),
            completed: files,
            total: files,
        });
    }
    Ok(done)
}

/// Run one file tool.
pub fn run_file_tool(
    request: &FileToolRequest,
    cancel: &Cancellation,
    progress: Progress,
) -> Result<FileToolCompleted, Error> {
    if request.protocol != 1 || request.operation != "file_tool" {
        return Err(Error::InvalidOptions(
            "Unsupported file tool request.".into(),
        ));
    }
    // A QR code made from typed text needs no input file.
    let typed = matches!(request.tool.as_str(), "qr-create" | "barcode-create")
        && request.options.text.is_some();
    if request.inputs.is_empty() && !typed {
        return Err(Error::InvalidInput("Choose at least one file.".into()));
    }
    if request.inputs.len() > 10_000 {
        return Err(Error::InvalidInput(
            "Choose at most 10,000 files at a time.".into(),
        ));
    }
    validate_name(request.options.name.as_deref())?;
    reject_unused_settings(&request.tool, &request.options)?;
    if let Some(dir) = &request.output_dir
        && !dir.is_dir()
    {
        return Err(Error::InvalidOptions(
            "The folder to save into isn't there. Choose a folder that exists.".into(),
        ));
    }
    if one_by_one(request) {
        return run_batch(request, cancel, progress);
    }
    // A folder given to a new archive stands for the visible files inside it.
    let expanded;
    let request = if request.tool == "archive-create" && request.inputs.iter().any(|i| i.is_dir()) {
        expanded = archive::expand_folders(request, cancel)?;
        &expanded
    } else {
        request
    };
    let mut done = FileToolCompleted::default();
    for input in &request.inputs {
        let meta = fs::metadata(input)?;
        if !meta.is_file() {
            return Err(Error::InvalidInput("Choose regular files.".into()));
        }
        done.source_bytes += meta.len();
    }
    // Remember the last count a tool reported, so that a batch counted in files
    // always ends on "all of them", whichever way the tool counted its last step.
    let last = std::cell::Cell::new((0usize, 0usize));
    let tracked = |p: FileToolProgress| {
        last.set((p.completed, p.total));
        progress(p)
    };
    let ctx = Context {
        request,
        cancel,
        progress: &tracked,
    };
    match request.tool.as_str() {
        "data-convert" => data::convert(&ctx, &mut done)?,
        "data-format" => data::format(&ctx, &mut done)?,
        "csv-merge" => data::csv_merge(&ctx, &mut done)?,
        "csv-split" => data::csv_split(&ctx, &mut done)?,
        "csv-clean" => data::csv_clean(&ctx, &mut done)?,
        "text-encoding" => data::text_encoding(&ctx, &mut done)?,
        "base64" => data::base64(&ctx, &mut done)?,
        "archive-create" => archive::create(&ctx, &mut done)?,
        "archive-extract" => archive::extract(&ctx, &mut done).map_err(archive::explain)?,
        "archive-convert" => archive::convert(&ctx, &mut done).map_err(archive::explain)?,
        "archive-test" => archive::test(&ctx, &mut done).map_err(archive::explain)?,
        "document-convert" | "slides-convert" | "ebook-convert" => {
            document::convert(&ctx, &mut done)?
        }
        "document-merge" => document::merge(&ctx, &mut done)?,
        "office-media" => office::extract_media(&ctx, &mut done)?,
        "sheet-convert" => sheet::convert(&ctx, &mut done)?,
        "sheet-merge" => sheet::merge(&ctx, &mut done)?,
        "sheet-edit" => table_edit::edit_table(&ctx, &mut done)?,
        "audio-convert" => media::audio_convert(&ctx, &mut done)?,
        "audio-merge" => media::audio_merge(&ctx, &mut done)?,
        "audio-split" => media::audio_split(&ctx, &mut done)?,
        "audio-tags" => media::audio_tags(&ctx, &mut done)?,
        "video-convert" => media::video_convert(&ctx, &mut done)?,
        "video-split" => video::split(&ctx, &mut done)?,
        "video-merge" => video::merge(&ctx, &mut done)?,
        "video-add-audio" => media::add_audio(&ctx, &mut done)?,
        "video-gif-edit" => gif_edit::run(&ctx, &mut done)?,
        "video-frames" => video::frames(&ctx, &mut done)?,
        "video-audio" => media::video_audio(&ctx, &mut done)?,
        "file-report" => utilities::report(&ctx, &mut done)?,
        "file-hashes" => utilities::checksums(&ctx, &mut done)?,
        "hash-verify" => utilities::verify(&ctx, &mut done)?,
        "duplicates" => utilities::duplicates(&ctx, &mut done)?,
        "file-compare" => utilities::compare(&ctx, &mut done)?,
        "batch-rename" => utilities::rename(&ctx, &mut done)?,
        "file-split" => utilities::split(&ctx, &mut done)?,
        "file-join" => utilities::join(&ctx, &mut done)?,
        "pdf-text" => pdf_text::extract(&ctx, &mut done)?,
        "pdf-sheets" => pdf_sheets::run(&ctx, &mut done)?,
        "ocr" => ocr_tool::run(&ctx, &mut done)?,
        "pdf-crop" => pdf_crop::crop(&ctx, &mut done)?,
        "pdf-target-size" => pdf_target::run(&ctx, &mut done)?,
        "video-mute" => video_mute::mute(&ctx, &mut done)?,
        "media-strip" => strip::run(&ctx, &mut done)?,
        "qr-create" => qr::create(&ctx, &mut done)?,
        "qr-read" => qr::read(&ctx, &mut done)?,
        "barcode-create" => barcode::create(&ctx, &mut done)?,
        "barcode-read" => barcode::read(&ctx, &mut done)?,
        "subtitle-convert" => subtitles::convert(&ctx, &mut done)?,
        "subtitle-extract" => subtitles::extract(&ctx, &mut done)?,
        "subtitle-add" => subtitles::add(&ctx, &mut done)?,
        "pdf-repair" => pdf_repair::run(&ctx, &mut done)?,
        other => {
            return Err(Error::InvalidOptions(format!(
                "{other} isn't a file tool Filewirl knows."
            )));
        }
    }
    let previewing = request.options.preview.unwrap_or(false) && !done.preview.is_empty();
    if done.outputs.is_empty() && !previewing {
        return Err(Error::InvalidOutput);
    }
    let (completed, total) = last.get();
    let files = request.inputs.len();
    if files > 1 && total == files && completed < total {
        progress(FileToolProgress {
            stage: "finishing".into(),
            completed: files,
            total: files,
        });
    }
    Ok(done)
}

pub(crate) struct Context<'a> {
    pub request: &'a FileToolRequest,
    pub cancel: &'a Cancellation,
    pub progress: Progress<'a>,
}
impl Context<'_> {
    pub fn options(&self) -> &FileToolOptions {
        &self.request.options
    }
    pub fn inputs(&self) -> &[PathBuf] {
        &self.request.inputs
    }
    pub fn step(&self, stage: &str, completed: usize, total: usize) {
        (self.progress)(FileToolProgress {
            stage: stage.into(),
            completed,
            total,
        });
    }
    /// The folder outputs for `input` go to.
    pub fn directory(&self, input: &Path) -> Result<PathBuf, Error> {
        match &self.request.output_dir {
            Some(dir) => Ok(dir.clone()),
            None => input
                .parent()
                .map(Path::to_path_buf)
                .ok_or_else(|| Error::InvalidInput("The file needs a folder.".into())),
        }
    }
    /// The typed file name for a single input, otherwise the tool's own.
    pub fn name_or(&self, default: String) -> String {
        match &self.request.options.name {
            Some(name) if self.inputs().len() == 1 => name.clone(),
            _ => default,
        }
    }
    /// The target extension, lower case and without a leading dot.
    pub fn target(&self) -> Option<String> {
        self.options()
            .to
            .as_deref()
            .map(|t| t.trim_start_matches('.').to_ascii_lowercase())
    }
    pub fn require_target(&self, allowed: &[&str]) -> Result<String, Error> {
        let to = self
            .target()
            .ok_or_else(|| Error::InvalidOptions("Choose a format to save as.".into()))?;
        if allowed.contains(&to.as_str()) {
            Ok(to)
        } else {
            Err(Error::InvalidOptions(format!(
                "This tool saves {}, not {to}.",
                allowed.join(", ")
            )))
        }
    }
    /// Publish bytes as a new file named after `input` (or the chosen name).
    pub fn publish(
        &self,
        done: &mut FileToolCompleted,
        bytes: &[u8],
        input: &Path,
        extension: &str,
        stem: Option<&str>,
    ) -> Result<PathBuf, Error> {
        let directory = self.directory(input)?;
        let path = output::commit(
            bytes,
            input,
            &directory,
            extension,
            stem.map(OsStr::new),
            output::Audience::of(self.inputs()),
            self.cancel,
        )?;
        done.outputs.push(FileToolOutput {
            bytes: bytes.len() as u64,
            path: path.clone(),
            directory: false,
        });
        Ok(path)
    }
    /// A private staging file in the destination folder, for writers that stream.
    pub fn stage(&self, input: &Path) -> Result<tempfile::NamedTempFile, Error> {
        let directory = fs::canonicalize(self.directory(input)?)?;
        Ok(tempfile::Builder::new()
            .prefix(".filewirl-")
            .suffix(".part")
            .tempfile_in(directory)?)
    }
    pub fn publish_stage(
        &self,
        done: &mut FileToolCompleted,
        stage: tempfile::NamedTempFile,
        input: &Path,
        extension: &str,
        stem: Option<&str>,
    ) -> Result<PathBuf, Error> {
        // System encoders may replace the staged file rather than write
        // through our handle, so size and sync it by path.
        // Windows only flushes through a handle with write access, and the
        // handle closes before publishing. Nothing is truncated.
        let bytes = {
            let staged = fs::OpenOptions::new().write(true).open(stage.path())?;
            staged.sync_all()?;
            staged.metadata()?.len()
        };
        if bytes == 0 {
            return Err(Error::InvalidOutput);
        }
        let directory = fs::canonicalize(self.directory(input)?)?;
        let path = output::commit_staged(
            stage,
            input,
            &directory,
            extension,
            stem.map(OsStr::new),
            output::Audience::of(self.inputs()),
            self.cancel,
        )?;
        done.outputs.push(FileToolOutput {
            bytes,
            path: path.clone(),
            directory: false,
        });
        Ok(path)
    }
    /// A private staging folder in the destination, published as a whole.
    pub fn stage_directory(&self, input: &Path) -> Result<tempfile::TempDir, Error> {
        let directory = fs::canonicalize(self.directory(input)?)?;
        Ok(tempfile::Builder::new()
            .prefix(".filewirl-")
            .tempdir_in(directory)?)
    }
    pub fn publish_directory(
        &self,
        done: &mut FileToolCompleted,
        stage: tempfile::TempDir,
        input: &Path,
        stem: &str,
    ) -> Result<PathBuf, Error> {
        let bytes = directory_bytes(stage.path())?;
        let directory = fs::canonicalize(self.directory(input)?)?;
        let path = output::commit_directory(
            stage,
            &directory,
            OsStr::new(stem),
            output::Audience::of(self.inputs()),
            self.cancel,
        )?;
        done.outputs.push(FileToolOutput {
            bytes,
            path: path.clone(),
            directory: true,
        });
        Ok(path)
    }
}

fn directory_bytes(path: &Path) -> Result<u64, Error> {
    let mut total = 0;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        total += if meta.is_dir() {
            directory_bytes(&entry.path())?
        } else {
            meta.len()
        };
    }
    Ok(total)
}

/// Read a whole input, bounded.
pub(crate) fn read_bounded(path: &Path) -> Result<Vec<u8>, Error> {
    let file = crate::open_regular(path)?;
    let len = file.metadata()?.len();
    if len > max_in_memory() {
        return Err(Error::InvalidInput(format!(
            "{} is larger than {} MB, the limit for this tool.",
            display_name(path),
            max_in_memory() / 1024 / 1024
        )));
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(max_in_memory() + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Text from bytes: UTF-8 (with or without BOM) or UTF-16 with a BOM,
/// otherwise the given or Windows-1252 encoding.
pub(crate) fn decode_text(bytes: &[u8], label: Option<&str>) -> Result<String, Error> {
    if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(bytes) {
        let (text, _) = encoding.decode_without_bom_handling(&bytes[bom..]);
        return Ok(text.into_owned());
    }
    if let Some(label) = label {
        let encoding = encoding_rs::Encoding::for_label(label.as_bytes()).ok_or_else(|| {
            Error::InvalidOptions(format!("{label} isn't a known text encoding."))
        })?;
        let (text, _, _) = encoding.decode(bytes);
        return Ok(text.into_owned());
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_owned()),
        Err(_) => Ok(encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()),
    }
}

pub(crate) fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "This file".into())
}

pub(crate) fn stem(path: &Path) -> String {
    let name = display_name(path);
    for compound in [".tar.gz", ".tar.bz2", ".tar.xz"] {
        if name.to_ascii_lowercase().ends_with(compound) {
            return name[..name.len() - compound.len()].into();
        }
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into())
}

pub(crate) fn validate_name(name: Option<&str>) -> Result<(), Error> {
    let Some(name) = name else { return Ok(()) };
    // The same rules on every system, so a name made on a Mac also opens on
    // Windows: no device names such as CON, no trailing dot or space.
    if name.starts_with('.') || !crate::naming::safe_stem(name) {
        Err(Error::InvalidOptions(
            "Choose a file name without slashes, colons or other reserved characters.".into(),
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;
    use std::sync::Mutex;
    pub fn request(tool: &str, inputs: Vec<PathBuf>, options: FileToolOptions) -> FileToolRequest {
        FileToolRequest {
            protocol: 1,
            operation: "file_tool".into(),
            tool: tool.into(),
            inputs,
            output_dir: None,
            options,
            roots: Vec::new(),
        }
    }
    pub fn run(request: &FileToolRequest) -> Result<FileToolCompleted, Error> {
        let stages = Mutex::new(Vec::new());
        run_file_tool(request, &Cancellation::default(), &|p| {
            stages.lock().unwrap().push(p.stage)
        })
    }
    /// A mono 16-bit 48 kHz sine at half scale.
    pub fn tone(path: &Path, hertz: f32, seconds: f32) {
        let rate = 48_000u32;
        let frames = (rate as f32 * seconds) as u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(36 + frames * 2).to_le_bytes());
        wav.extend_from_slice(
            b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0",
        );
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(frames * 2).to_le_bytes());
        for i in 0..frames {
            let v = (i as f32 * hertz * std::f32::consts::TAU / rate as f32).sin();
            wav.extend_from_slice(&((v * 16_000.0) as i16).to_le_bytes());
        }
        fs::write(path, wav).unwrap();
    }
    pub fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sniffing_prefers_signatures_and_keeps_office_extensions() {
        assert_eq!(sniff(b"PK\x03\x04rest", "docx"), "docx");
        assert_eq!(sniff(b"PK\x03\x04rest", "jar"), "zip");
        assert_eq!(sniff(b"%PDF-1.7", "txt"), "pdf");
        assert_eq!(sniff(b"fLaC", "wav"), "flac");
        assert_eq!(sniff(b"plain", "yml"), "yaml");
        for (brand, ext, format) in [
            (b"heic", "heic", "heic"),
            (b"mif1", "heif", "heif"),
            (b"mif1", "avif", "avif"),
            (b"avif", "dat", "avif"),
            (b"isom", "mp4", "mp4"),
        ] {
            let head = [b"\0\0\0\x18ftyp".as_slice(), brand].concat();
            assert_eq!(sniff(&head, ext), format);
            assert_eq!(
                family(format),
                if format == "mp4" {
                    FileFamily::Video
                } else {
                    FileFamily::Image
                }
            );
        }
        assert!(validate_name(Some("CON")).is_err());
        assert!(validate_name(Some("notes.")).is_err());
        assert_eq!(family("tar.gz"), FileFamily::Archive);
        assert_eq!(stem(Path::new("/a/b.tar.gz")), "b");
        assert!(validate_name(Some("a/b")).is_err());
        assert!(validate_name(Some("Report 2026")).is_ok());
    }
    #[test]
    fn text_decoding_honours_boms_and_labels() {
        assert_eq!(decode_text(b"\xEF\xBB\xBFhi", None).unwrap(), "hi");
        assert_eq!(decode_text(b"caf\xE9", None).unwrap(), "café");
        assert_eq!(decode_text(b"\xFF\xFEh\0i\0", None).unwrap(), "hi");
        assert!(decode_text(b"x", Some("nonsense")).is_err());
    }
}
