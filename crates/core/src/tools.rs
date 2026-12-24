//! Shipped tool discovery. Processing admission remains specific to each engine.
use crate::{Format, ImageInfo};
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
pub struct ToolCapability {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    /// The one category a tool belongs to (images, pdf, documents,
    /// presentations, spreadsheets, audio, video, archives, data, utilities).
    pub category: &'static str,
    /// Every category page that lists the tool: its own first, then any
    /// other category whose files it reads or writes.
    pub categories: Vec<&'static str>,
    pub icon: &'static str,
    pub keywords: &'static str,
    pub input_formats: Vec<&'static str>,
    /// Formats the tool can save; empty when it keeps the input's format or
    /// writes a report.
    pub output_formats: Vec<&'static str>,
    pub animation: &'static str,
}
pub fn tool_capabilities() -> Vec<ToolCapability> {
    // Platform-neutral: the registry is shared by every build. Engines report
    // a missing platform codec when a file is opened.
    let inputs = Format::INPUTS
        .iter()
        .map(|f| match f {
            Format::Jpeg => "jpeg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Ico => "ico",
            Format::Gif => "gif",
            Format::Svg => "svg",
            Format::Avif => "avif",
            Format::Jxl => "jxl",
            Format::Jp2 => "jp2",
            Format::Heif => "heic",
        })
        .collect::<Vec<_>>();
    let records = [
        (
            "convert",
            "Convert images",
            "Save images in another format.",
            "Convert",
            "convert",
            "jpg jpeg png webp tiff tif bmp ico gif svg format conversion",
        ),
        (
            "compress",
            "Compress images",
            "Choose quality or a measured file-size limit.",
            "Optimise",
            "compress",
            "smaller size compression 100kb 200kb 500kb 1mb quality jpeg webp png",
        ),
        (
            "resize",
            "Resize images",
            "Change dimensions while keeping proportions.",
            "Edit",
            "resize",
            "width height dimensions percentage scale enlarge",
        ),
        (
            "crop",
            "Crop images",
            "Keep the part you want with a visual crop.",
            "Edit",
            "crop",
            "cut trim rectangle aspect ratio",
        ),
        (
            "rotate",
            "Rotate and flip",
            "Turn, mirror or straighten images.",
            "Edit",
            "rotate",
            "rotation clockwise counterclockwise horizontal vertical straighten level tilt horizon angle flip mirror",
        ),
        (
            "adjust",
            "Adjust colours",
            "Change brightness, contrast and warmth, or apply a ready-made style.",
            "Edit",
            "adjust",
            "photo editor grayscale exposure contrast saturation colour color white balance warmth tint vibrance highlights shadows sepia black and white filter",
        ),
        (
            "enhance",
            "Enhance images",
            "Sharpen, reduce noise and fix flat, dull photos.",
            "Edit",
            "enhance",
            "sharpen sharper crisp clear clearer clarity blurry denoise noise grain grainy auto levels auto enhance improve fix dull flat photo quality",
        ),
        (
            "watermark",
            "Watermark images",
            "Add text or a logo to a batch, at any angle, once or repeated.",
            "Privacy",
            "watermark",
            "branding overlay text logo opacity repeat tiled diagonal angle",
        ),
        (
            "canvas",
            "Canvas and borders",
            "Add padding, backgrounds or a border.",
            "Create",
            "canvas",
            "padding border frame background canvas",
        ),
        (
            "metadata",
            "Image metadata",
            "Inspect EXIF/GPS or remove it from new copies.",
            "Privacy",
            "metadata",
            "privacy exif gps camera copyright metadata remove",
        ),
        (
            "redact",
            "Blur and redact",
            "Pixelate, blur or black out faces, plates and text for good.",
            "Privacy",
            "redact",
            "privacy blur pixelate redact hide censor mosaic face licence license number plate text black out anonymise anonymize",
        ),
        (
            "palette",
            "Extract colours",
            "Find dominant colours without changing a file.",
            "Create",
            "palette",
            "palette dominant colors colours hex",
        ),
        (
            "icons",
            "Create icons",
            "Build ICO files with multiple sizes.",
            "Create",
            "icons",
            "favicon ico app icons resolutions",
        ),
        (
            "combine",
            "Combine images",
            "Join images in a row, column, grid or labelled contact sheet.",
            "Create",
            "combine",
            "combine merge join stitch append side by side horizontal vertical stack grid collage contact sheet montage tile panorama photos together",
        ),
        (
            "split",
            "Split image",
            "Cut one image into a grid or fixed-size tiles in a new folder.",
            "Create",
            "split",
            "split cut slice divide chop crop into tiles grid pieces parts squares carousel panorama instagram grid sprite",
        ),
        (
            "images-pdf",
            "Images to PDF",
            "Arrange mixed images into one document or separate PDFs.",
            "Create",
            "pdf",
            "document pages pdf print combine merge images to pdf",
        ),
        (
            "animation",
            "Extract GIF frames",
            "Save one frame or a complete frame collection.",
            "Create",
            "frames",
            "animated gif animation frame extraction",
        ),
        (
            "pdf-organize",
            "Organise PDF pages",
            "Reorder, rotate, repeat or delete pages.",
            "PDF",
            "pdf-pages",
            "pdf pages reorder rearrange sort delete remove rotate arrange organize organise",
        ),
        (
            "pdf-merge",
            "Merge PDFs",
            "Combine PDFs into one document in any order.",
            "PDF",
            "pdf-merge",
            "pdf merge combine join append documents blank page double sided",
        ),
        (
            "pdf-split",
            "Split PDF",
            "Split by pages, ranges, chapters or file size into new PDFs.",
            "PDF",
            "pdf-split",
            "pdf split separate divide break pages ranges chapters size limit email",
        ),
        (
            "pdf-images",
            "PDF to images",
            "Save pages as PNG or JPEG pictures at the resolution you choose.",
            "PDF",
            "pdf-images",
            "pdf to images pictures png jpg jpeg export pages render rasterise rasterize convert screenshot",
        ),
        (
            "pdf-extract",
            "Extract PDF pages",
            "Pick pages and save them as a new PDF.",
            "PDF",
            "pdf-extract",
            "pdf extract select pick copy pages subset",
        ),
        (
            "pdf-rotate",
            "Rotate PDF",
            "Turn all pages or only the ones you choose.",
            "PDF",
            "rotate",
            "pdf rotate turn landscape portrait sideways upside down",
        ),
        (
            "pdf-compress",
            "Compress PDF",
            "Shrink pictures and repack the file, with a lossless option.",
            "PDF",
            "compress",
            "pdf compress smaller reduce size optimise optimize lossless",
        ),
        (
            "pdf-properties",
            "PDF properties",
            "Edit or remove the title, author and other details.",
            "PDF",
            "metadata",
            "pdf metadata properties title author subject keywords remove privacy information strip",
        ),
        (
            "pdf-protect",
            "Protect PDF",
            "Add a password that's needed to open the file.",
            "PDF",
            "lock",
            "pdf protect password encrypt lock secure aes permissions",
        ),
        (
            "pdf-number",
            "Add page numbers",
            "Number pages, like 3, Page 3 of 12 or a Bates number, in any corner.",
            "PDF",
            "pdf-number",
            "pdf page numbers numbering paginate footer header bates count stamp legal",
        ),
        (
            "pdf-watermark",
            "Watermark PDF",
            "Stamp text such as DRAFT across pages, once or repeated all over.",
            "PDF",
            "watermark",
            "pdf watermark stamp draft confidential text overlay mark repeat tiled pattern",
        ),
        (
            "pdf-sign",
            "Sign and add to PDF",
            "Draw, type or upload a signature, and add text, pictures, highlights and notes.",
            "PDF",
            "pdf-sign",
            "pdf sign signature initials date fill and sign add text image picture annotate highlight underline strikeout rectangle note stamp",
        ),
        (
            "pdf-fill",
            "Fill PDF form",
            "Fill text boxes, ticks and lists in a PDF form, and optionally flatten it.",
            "PDF",
            "pdf-form",
            "pdf form fill forms fields checkbox flatten acroform application",
        ),
        (
            "pdf-redact",
            "Redact PDF",
            "Permanently remove what is under marked areas. Marked pages become pictures.",
            "PDF",
            "redact",
            "pdf redact redaction black out blackout hide censor remove sensitive private text permanently",
        ),
        (
            "pdf-header-footer",
            "Headers and footers",
            "Add running text, page numbers or the date to the top and bottom of pages.",
            "PDF",
            "text",
            "pdf header footer running title date page number margin letterhead",
        ),
        (
            "pdf-image-watermark",
            "Image watermark on PDF",
            "Put a faint logo or picture on every page or a chosen range.",
            "PDF",
            "watermark",
            "pdf image watermark logo picture stamp brand overlay",
        ),
        (
            "pdf-resize",
            "Resize PDF pages",
            "Change pages to A4, US Letter or another size, scaling the content to suit.",
            "PDF",
            "resize",
            "pdf page size resize a4 a3 a5 letter legal tabloid scale paper dimensions",
        ),
        (
            "pdf-text",
            "Extract PDF text",
            "Save the text in a PDF as plain text, Markdown or JSON, page by page.",
            "Documents",
            "text",
            "pdf text extract copy txt markdown json selectable",
        ),
        (
            "pdf-sheets",
            "Pages per sheet",
            "Put 2 to 16 PDF pages on each sheet to save paper, or lay them out as a booklet.",
            "Documents",
            "combine",
            "pdf pages per sheet n-up nup 2-up 4-up multiple pages print booklet fold imposition handout save paper",
        ),
        (
            "ocr",
            "Read text in scans",
            "Turn scans, photos and screenshots into a searchable PDF, text or a Word document.",
            "Documents",
            "text",
            "ocr text recognition recognise recognize scan scanned photo picture image screenshot searchable pdf copy words",
        ),
        (
            "pdf-crop",
            "Crop PDF",
            "Trim margins from every page or a chosen range.",
            "Documents",
            "crop",
            "pdf crop trim margins whitespace cut edges page size",
        ),
        (
            "pdf-target-size",
            "Compress PDF to a size",
            "Make a PDF fit a size limit for email or uploads, lowering picture quality if needed.",
            "Documents",
            "compress",
            "pdf compress target size limit smaller 100kb 200kb 500kb 1mb 2mb email upload reduce",
        ),
        (
            "pdf-unlock",
            "Unlock PDF",
            "Save a copy without its password, using the password you know.",
            "PDF",
            "unlock",
            "pdf unlock remove password decrypt open protected",
        ),
        (
            "document-convert",
            "Convert documents",
            "Turn Word, OpenDocument, RTF, Markdown, HTML, text or PDF text into another document format.",
            "Documents",
            "document",
            "doc docx word odt rtf markdown md html txt text pdf convert export document to pdf word to pdf",
        ),
        (
            "document-merge",
            "Combine documents",
            "Join documents, slides and sheets into one PDF, Word or text file.",
            "Documents",
            "combine",
            "merge combine join documents word docx pdf markdown into one",
        ),
        (
            "ebook-convert",
            "Convert ebooks",
            "Save EPUB files as PDF, Word, Markdown, HTML or text.",
            "Documents",
            "document",
            "epub ebook kindle convert pdf word text",
        ),
        (
            "office-media",
            "Extract embedded media",
            "Save the pictures, audio and video inside PDF, Office and OpenDocument files.",
            "Documents",
            "image",
            "extract images pictures photos media from pdf docx pptx xlsx odt epub embedded",
        ),
        (
            "sheet-convert",
            "Convert spreadsheets",
            "Save Excel, OpenDocument or data sheets as XLSX, CSV, JSON, HTML, PDF and more.",
            "Spreadsheets",
            "sheet",
            "excel xlsx xls ods spreadsheet sheet csv json pdf convert table workbook export",
        ),
        (
            "sheet-merge",
            "Combine spreadsheets",
            "Put sheets from several files into one Excel workbook.",
            "Spreadsheets",
            "combine",
            "merge combine workbooks sheets excel xlsx csv into one workbook tabs",
        ),
        (
            "sheet-edit",
            "Edit a table",
            "Choose and rename columns, filter and sort rows, find and replace, fill gaps, remove duplicates or flip rows and columns. Values stay exactly as written.",
            "Spreadsheets",
            "sheet",
            "edit table csv xlsx columns rename filter sort find replace transpose dedupe clean fill missing rows",
        ),
        (
            "csv-merge",
            "Merge CSV files",
            "Stack CSV or TSV files into one, matching columns by header.",
            "Spreadsheets",
            "pdf-merge",
            "csv tsv merge combine append join rows tables",
        ),
        (
            "csv-split",
            "Split CSV",
            "Break a large CSV into parts of the size you choose, each with the header.",
            "Spreadsheets",
            "split",
            "csv tsv split chunk divide rows parts large file",
        ),
        (
            "csv-clean",
            "Clean CSV",
            "Trim spaces, drop empty rows and remove duplicate rows.",
            "Spreadsheets",
            "enhance",
            "csv tsv clean tidy trim whitespace duplicates dedupe empty rows delimiter",
        ),
        (
            "slides-convert",
            "Convert presentations",
            "Save PowerPoint or OpenDocument slides as PDF, Word, Markdown or text, with speaker notes.",
            "Presentations",
            "document",
            "pptx ppt powerpoint odp slides presentation deck convert pdf outline notes text",
        ),
        (
            "data-convert",
            "Convert data files",
            "Convert between JSON, YAML, TOML, XML, CSV and JSON Lines, or make a spreadsheet.",
            "Data",
            "data",
            "json yaml yml toml xml csv tsv jsonl convert data developer config",
        ),
        (
            "data-format",
            "Format or minify data",
            "Pretty-print or minify JSON, YAML, TOML and XML, and see where a file isn't valid.",
            "Data",
            "text",
            "json yaml xml toml pretty print beautify minify format validate lint indent error line syntax check",
        ),
        (
            "text-encoding",
            "Fix text encoding",
            "Convert text from Windows, Latin or UTF-16 encodings to UTF-8 and choose line endings.",
            "Data",
            "text",
            "encoding utf-8 utf8 utf-16 latin windows-1252 line endings crlf lf mojibake text",
        ),
        (
            "base64",
            "Base64 encode or decode",
            "Encode any file as Base64 text, or turn Base64 back into a file.",
            "Data",
            "data",
            "base64 encode decode text binary data uri",
        ),
        (
            "archive-create",
            "Create an archive",
            "Pack files into a ZIP, 7Z or TAR archive, with an optional password.",
            "Archives",
            "archive",
            "zip compress pack archive tar gz tgz create folder encrypt encryption password protect lock file secure aes",
        ),
        (
            "archive-extract",
            "Extract an archive",
            "Browse ZIP, 7Z and TAR contents, then unpack everything or only what you pick.",
            "Archives",
            "folder",
            "unzip extract unpack decompress zip tar gz tgz open archive list contents browse select files decrypt unlock encrypted",
        ),
        (
            "archive-test",
            "Check an archive",
            "Read a ZIP, 7Z or TAR archive end to end and report any damage.",
            "Archives",
            "checksum",
            "test check verify integrity damaged corrupt broken zip 7z tar archive crc",
        ),
        (
            "archive-convert",
            "Convert archives",
            "Repack an archive as ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 or TAR.XZ.",
            "Archives",
            "convert",
            "zip tar gz tgz repack convert archive format",
        ),
        (
            "audio-convert",
            "Convert audio",
            "Convert, trim, change speed or volume, remove silence, fade and resample audio.",
            "Audio",
            "audio",
            "mp3 wav flac m4a aac alac aiff ogg convert audio music sound trim cut normalize volume fade sample rate mono stereo speed faster slower tempo remove silence pauses loudness lufs normalise loudness",
        ),
        (
            "audio-merge",
            "Join audio",
            "Put audio files one after another in a single file.",
            "Audio",
            "pdf-merge",
            "join merge combine concatenate audio songs tracks mp3 wav",
        ),
        (
            "audio-split",
            "Split audio",
            "Cut a recording by length, into equal parts or at points you choose.",
            "Audio",
            "split",
            "split cut divide audio mp3 podcast recording into parts chunks segments minutes points equal chapters",
        ),
        (
            "audio-tags",
            "Edit audio tags",
            "Change the title, artist, album and other tags in copies, without re-encoding.",
            "Audio",
            "metadata",
            "audio tags id3 metadata title artist album genre year track composer mp3 m4a flac edit music info",
        ),
        (
            "video-convert",
            "Convert video",
            "Convert, compress, resize, crop, reshape, rotate or trim video, or make a GIF.",
            "Video",
            "video",
            "mp4 mov m4v webm mkv avi gif video convert compress smaller resize 1080p 720p 4k hevc h265 prores trim cut crop rotate flip frame rate bitrate aspect ratio square vertical widescreen speed up slow down slow motion timelapse target size limit under mb email discord whatsapp",
        ),
        (
            "video-split",
            "Split video",
            "Cut a video by length, into equal parts or at points you choose.",
            "Video",
            "split",
            "split cut divide video into parts clips segments minutes story status points equal scenes",
        ),
        (
            "video-merge",
            "Join videos",
            "Put videos one after another in a single file.",
            "Video",
            "pdf-merge",
            "join merge combine concatenate append videos clips together",
        ),
        (
            "video-gif-edit",
            "Edit a GIF",
            "Resize an animated GIF, change its speed, or use fewer frames and colours.",
            "Video",
            "frames",
            "animated gif resize optimise optimize compress smaller speed faster slower frame rate colours colors",
        ),
        (
            "video-frames",
            "Video to pictures",
            "Save a thumbnail or a series of frames from a video as JPG or PNG.",
            "Video",
            "video",
            "video thumbnail screenshot frame extract still picture poster jpg png",
        ),
        (
            "video-audio",
            "Video to audio",
            "Save the soundtrack of a video as M4A, WAV, FLAC and more.",
            "Video",
            "audio",
            "extract audio from video soundtrack mp4 to mp3 m4a wav sound music",
        ),
        (
            "video-mute",
            "Remove sound from video",
            "Save a silent copy of a video without re-encoding the picture.",
            "Video",
            "video",
            "mute remove audio sound from video silent soundless strip audio track mp4 mov without sound",
        ),
        (
            "video-add-audio",
            "Add audio to video",
            "Replace a video's sound or mix in music, without re-encoding the picture.",
            "Video",
            "audio",
            "add audio music soundtrack to video replace sound mix voiceover background dub",
        ),
        (
            "media-strip",
            "Remove media metadata",
            "Save copies of audio and video without tags, location and other details.",
            "Video",
            "metadata",
            "remove metadata audio video tags location gps privacy strip clean id3 mp3 mp4 mov",
        ),
        (
            "checksum",
            "Verify a file",
            "Calculate SHA-256 and compare an expected hash.",
            "Utilities",
            "checksum",
            "integrity checksum sha256 hash verify",
        ),
        (
            "file-hashes",
            "Checksum manifest",
            "Save SHA-256, SHA-512, SHA-1 or MD5 checksums for many files.",
            "Utilities",
            "checklist",
            "checksum manifest sha256sum md5sum sha1 sha512 md5 hash list integrity",
        ),
        (
            "hash-verify",
            "Verify a checksum list",
            "Check files against a .sha256, .md5 or SHA256SUMS list.",
            "Utilities",
            "checklist",
            "verify checksum list manifest sha256sums md5sums check download integrity corrupted",
        ),
        (
            "duplicates",
            "Find duplicates",
            "Find identical files and similar pictures. Nothing is deleted.",
            "Utilities",
            "duplicates",
            "duplicate duplicates same identical copies dedupe similar photos pictures free space",
        ),
        (
            "file-compare",
            "Compare files",
            "See if two files match, and what changed in text, documents or PDFs.",
            "Utilities",
            "compare",
            "compare diff difference identical same changed two files text side by side changes word docx pdf versions",
        ),
        (
            "batch-rename",
            "Rename files",
            "Rename many files with a pattern or find and replace. Preview first.",
            "Utilities",
            "rename",
            "rename batch bulk names numbering sequence prefix suffix replace lowercase spaces dashes underscore sort date",
        ),
        (
            "file-report",
            "File information",
            "List types, sizes, dates and checksums; spot wrong extensions.",
            "Utilities",
            "file-info",
            "file information info details type size date created modified extension mismatch report inspect folder total largest biggest files disk usage",
        ),
        (
            "file-split",
            "Split a file",
            "Cut a large file into numbered parts for email or small drives.",
            "Utilities",
            "split",
            "split large file parts chunks pieces 001 smaller email usb",
        ),
        (
            "qr-create",
            "Make QR codes",
            "Turn a link or text into a QR code, or one per line of a list.",
            "Utilities",
            "qr",
            "qr code qrcode generate make create link url barcode wifi",
        ),
        (
            "qr-read",
            "Read QR codes",
            "Find QR codes in photos and screenshots and save their text.",
            "Utilities",
            "qr-scan",
            "qr code qrcode read scan decode photo screenshot barcode",
        ),
        (
            "barcode-create",
            "Make barcodes",
            "Turn a number or text into a barcode: EAN, UPC, Code 128, Data Matrix and more.",
            "Utilities",
            "barcode",
            "barcode generate make create ean ean13 ean8 upc code128 code39 itf data matrix pdf417 label",
        ),
        (
            "barcode-read",
            "Read barcodes",
            "Find barcodes in photos and screenshots and save their numbers or text.",
            "Utilities",
            "barcode-scan",
            "barcode read scan decode photo screenshot ean upc code128 code39 data matrix pdf417",
        ),
        (
            "subtitle-convert",
            "Convert subtitles",
            "Change SRT, VTT and ASS subtitle files, or move their timing.",
            "Video",
            "subtitles",
            "subtitle subtitles captions srt vtt webvtt ass ssa convert shift timing sync delay",
        ),
        (
            "subtitle-extract",
            "Extract subtitles",
            "Save a video's subtitle tracks as SRT, VTT or ASS files.",
            "Video",
            "subtitles",
            "subtitle subtitles captions extract rip save from video mkv srt",
        ),
        (
            "subtitle-add",
            "Add subtitles to video",
            "Put subtitle files into a video, without re-encoding it.",
            "Video",
            "subtitles",
            "subtitle subtitles captions add embed soft mux video mkv srt",
        ),
        (
            "pdf-repair",
            "Repair PDF",
            "Rebuild a damaged PDF and save the pages that can still be read.",
            "Documents",
            "pdf",
            "repair fix recover damaged corrupt broken pdf will not open",
        ),
        (
            "file-join",
            "Join file parts",
            "Put numbered parts (.001, .002) back together and check them.",
            "Utilities",
            "combine",
            "join parts reassemble merge 001 002 split file chunks",
        ),
    ];
    records
        .into_iter()
        .map(
            |(id, title, description, group, icon, keywords)| ToolCapability {
                id,
                title,
                description,
                group,
                category: category_of(id, group),
                categories: categories_of(id, group),
                icon,
                keywords,
                input_formats: match (id, crate::files::file_tool_formats(id)) {
                    (_, Some((reads, _))) => reads,
                    ("animation", _) => vec!["gif"],
                    ("checksum", _) => vec!["any_regular_file"],
                    (id, _) if id.starts_with("pdf-") => vec!["pdf"],
                    _ => inputs.clone(),
                },
                output_formats: crate::files::file_tool_formats(id)
                    .map(|(_, writes)| writes)
                    .unwrap_or_default(),
                animation: if id == "animation" {
                    "gif_frames"
                } else if image_tool(id) {
                    "static_only"
                } else {
                    "any"
                },
            },
        )
        .collect()
}
/// Every category a tool can be listed in.
pub const CATEGORIES: [&str; 10] = [
    "images",
    "pdf",
    "documents",
    "presentations",
    "spreadsheets",
    "audio",
    "video",
    "archives",
    "data",
    "utilities",
];
/// A tool's own category, from the registry group that describes what it
/// works on. Unknown groups are a programming error caught by the tests.
fn category_of(id: &str, group: &str) -> &'static str {
    match group {
        "Convert" | "Optimise" | "Edit" | "Privacy" | "Create"
            if image_tool(id) || id == "animation" =>
        {
            "images"
        }
        "PDF" => "pdf",
        "Documents" => "documents",
        "Presentations" => "presentations",
        "Spreadsheets" => "spreadsheets",
        "Audio" => "audio",
        "Video" => "video",
        "Archives" => "archives",
        "Data" => "data",
        "Utilities" => "utilities",
        _ => "unknown",
    }
}
/// Secondary listings for tools that genuinely cross two kinds of file, such
/// as images to PDF. Nothing else is listed outside its own category.
fn categories_of(id: &str, group: &str) -> Vec<&'static str> {
    let mut all = vec![category_of(id, group)];
    let extra: &[&'static str] = match id {
        "images-pdf" => &["pdf"],
        "pdf-images" => &["images"],
        "document-convert" | "document-merge" | "pdf-text" | "pdf-crop" | "pdf-sheets"
        | "pdf-target-size" | "pdf-repair" => &["pdf"],
        "ocr" => &["pdf", "images"],
        "office-media" => &["presentations", "spreadsheets"],
        "slides-convert" => &["documents"],
        "ebook-convert" => &[],
        "sheet-convert" | "sheet-edit" | "csv-merge" | "csv-split" | "csv-clean" => &["data"],
        "data-convert" => &["spreadsheets"],
        "video-audio" | "video-add-audio" | "media-strip" => &["audio"],
        "base64" | "checksum" => &[],
        _ => &[],
    };
    for c in extra {
        if !all.contains(c) {
            all.push(c);
        }
    }
    all
}
/// Tools that work on decoded images, as opposed to PDFs and other files.
fn image_tool(id: &str) -> bool {
    id != "checksum" && !id.starts_with("pdf-") && crate::files::file_tool_formats(id).is_none()
}
pub fn compatible_tools(infos: &[ImageInfo]) -> Vec<ToolCapability> {
    tool_capabilities()
        .into_iter()
        .filter(|t| match t.id {
            "checksum" => true,
            id if crate::files::file_tool_formats(id).is_some() => false,
            "animation" => false,
            id if id.starts_with("pdf-") => false,
            "resize" | "adjust" | "enhance" | "canvas" | "watermark" | "palette" | "icons"
            | "images-pdf" | "combine" | "split" => {
                !infos.is_empty() && infos.iter().all(|i| i.colour_editable)
            }
            _ => !infos.is_empty(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Category pages list only tools for their own files, plus the few
    /// tools that convert between two kinds (images to PDF and back).
    #[test]
    fn categories_are_complete_and_never_contaminated() {
        let image_inputs: std::collections::HashSet<&str> = tool_capabilities()
            .into_iter()
            .find(|t| t.id == "convert")
            .unwrap()
            .input_formats
            .into_iter()
            .collect();
        for tool in tool_capabilities() {
            assert!(
                CATEGORIES.contains(&tool.category),
                "{}: {}",
                tool.id,
                tool.category
            );
            assert_eq!(tool.categories[0], tool.category, "{}", tool.id);
            assert!(
                tool.categories.iter().all(|c| CATEGORIES.contains(c)),
                "{}",
                tool.id
            );
            if tool.categories.contains(&"images") {
                // Reads images, or writes them (PDF to images), or reads scans of both kinds.
                let reads_images = tool.input_formats.iter().all(|f| image_inputs.contains(f));
                assert!(
                    reads_images || matches!(tool.id, "pdf-images" | "ocr"),
                    "{} is not an image tool",
                    tool.id
                );
            }
            for (category, family) in [
                ("audio", ["audio-", "video-a"]),
                ("video", ["video-", "subtitle-"]),
                ("archives", ["archive-", "archive-"]),
            ] {
                if tool.categories.contains(&category) {
                    assert!(
                        family.iter().any(|p| tool.id.starts_with(p))
                            || (tool.id == "media-strip" && category != "archives"),
                        "{} listed under {category}",
                        tool.id
                    );
                }
            }
        }
        let in_images = tool_capabilities()
            .into_iter()
            .filter(|t| t.categories.contains(&"images"))
            .map(|t| t.id)
            .collect::<Vec<_>>();
        for foreign in [
            "audio-convert",
            "video-convert",
            "document-convert",
            "archive-create",
            "data-convert",
            "checksum",
            "office-media",
            "sheet-convert",
        ] {
            assert!(
                !in_images.contains(&foreign),
                "{foreign} leaked into Images"
            );
        }
        assert!(in_images.contains(&"images-pdf") && in_images.contains(&"pdf-images"));
        // Every category has at least one tool.
        for c in CATEGORIES {
            assert!(
                tool_capabilities()
                    .iter()
                    .any(|t| t.categories.contains(&c)),
                "{c} is empty"
            );
        }
    }
    #[test]
    fn compatibility_filters_profile_dependent_routes_and_static_animation() {
        let mut info = ImageInfo {
            format: Format::Png,
            width: 40,
            height: 20,
            bytes: 200,
            has_alpha: true,
            has_icc_profile: false,
            colour_editable: true,
            orientation_normalized: false,
            icon_images: Vec::new(),
        };
        let ids = |infos: &[ImageInfo]| {
            compatible_tools(infos)
                .into_iter()
                .map(|t| t.id)
                .collect::<Vec<_>>()
        };
        assert!(ids(&[info.clone()]).contains(&"images-pdf"));
        assert!(!ids(&[info.clone()]).contains(&"animation"));
        info.colour_editable = false;
        let filtered = ids(&[info]);
        for id in [
            "images-pdf",
            "combine",
            "split",
            "adjust",
            "resize",
            "watermark",
            "palette",
        ] {
            assert!(!filtered.contains(&id));
        }
        assert!(filtered.contains(&"convert"));
        assert_eq!(ids(&[]), vec!["checksum"]);
        assert!(!filtered.iter().any(|id| id.starts_with("pdf-")));
        assert!(!filtered.contains(&"audio-convert") && !filtered.contains(&"data-convert"));
        // Every file tool the worker runs is discoverable, with its formats.
        for tool in tool_capabilities()
            .iter()
            .filter(|t| crate::files::file_tool_formats(t.id).is_some())
        {
            assert!(!tool.input_formats.is_empty(), "{}", tool.id);
            assert_eq!(tool.animation, "any");
        }
        let tools = tool_capabilities();
        let unique = tools
            .iter()
            .map(|t| t.id)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(unique.len(), tools.len());
        assert!(tools.iter().all(|t| !t.input_formats.contains(&"raw")));
        // Decoded modern formats reach the pixel tools. AVIF and JPEG XL are
        // also encoded everywhere, HEIC where the system encoder exists;
        // JPEG 2000 stays input-only.
        let convert = tools.iter().find(|t| t.id == "convert").unwrap();
        for format in ["avif", "jxl", "jp2", "heic"] {
            assert!(convert.input_formats.contains(&format));
        }
        for capability in crate::capabilities() {
            assert_ne!(capability.output_format, Format::Jp2);
            assert!(capability.input_formats.contains(&Format::Avif));
        }
        assert!(
            crate::capabilities()
                .iter()
                .filter(|c| matches!(c.output_format, Format::Avif | Format::Jxl))
                .count()
                == 2
        );
        assert_eq!(
            crate::capabilities()
                .iter()
                .any(|c| c.output_format == Format::Heif),
            crate::system_codec::heif_encode_available()
        );
    }
}
