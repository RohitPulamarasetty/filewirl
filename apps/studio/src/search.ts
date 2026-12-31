import { MAX_SIDE } from "./limits.ts";
/**
 * Offline tool search. Everyday wording, synonyms, typos, plurals, partial
 * words, format pairs, sizes, dimensions, grids and page ranges map onto the
 * tool registry. Understood requests carry settings that the opened tool shows
 * for review; nothing here runs an operation, and nothing leaves the computer.
 *
 * The approach is deliberately deterministic: normalise → rewrite known
 * phrases → recognise intents with their parameters → score every tool by
 * weighted word matches → prune weak results. Requests for work Filewirl does
 * not do yet get a notice instead of a misleading list.
 */
export type SearchTool = {
  id: string;
  title: string;
  description: string;
  group: string;
  /** The tool's own category from the core registry. */
  category?: string;
  keywords: string;
  input_formats: string[];
};
export type SearchParams = {
  /** Output format for Convert images. */
  format?: string;
  /** Start time in seconds for audio and video tools. */
  start?: number;
  /** Target file size for Compress images, in kilobytes. */
  targetKB?: number;
  /** Resize to this width in pixels. */
  width?: number;
  /** Resize to fit within this height in pixels (with `width`). */
  height?: number;
  /** Resize by this percentage. */
  percent?: number;
  /** Grid for Split image or Combine images. */
  columns?: number;
  rows?: number;
  /** Combine images arrangement. */
  layout?: "row" | "column" | "grid" | "sheet";
  /** Print resolution in pixels per inch for JPEG/PNG output. */
  dpi?: number;
  /** PDF pages to select, such as “2-5” or “4”. Selection only: nothing is deleted. */
  pages?: string;
  /** Video size preset for Convert video, such as “720p”. */
  preset?: string;
};
export type SearchResult<T extends SearchTool = SearchTool> = {
  tool: T;
  score: number;
  params?: SearchParams;
  /** Short description of the settings understood from the request. */
  summary?: string;
  /** False when files are selected and this tool opens none of their formats. */
  compatible?: boolean;
};
/** high: an understood request or a clear match; low: closest guesses only. */
export type Confidence = "high" | "medium" | "low" | "none";
export type SearchOutcome<T extends SearchTool = SearchTool> = {
  results: SearchResult<T>[];
  /** Explains a request Filewirl cannot do yet, instead of an empty list. */
  notice?: string;
  confidence: Confidence;
  /** File families worth browsing when the request was unclear. */
  suggestions?: Family[];
};
export type Family = "images" | "pdf" | "documents" | "presentations" | "spreadsheets" | "data" | "archives" | "audio" | "video" | "utilities";

/** Format spellings people use, mapped to registry format names. */
const FORMATS: Record<string, string> = {
  jpg: "jpeg", jpeg: "jpeg", jpe: "jpeg", jfif: "jpeg", png: "png", webp: "webp",
  tif: "tiff", tiff: "tiff", bmp: "bmp", bitmap: "bmp", ico: "ico", icon: "ico", favicon: "ico", gif: "gif",
  svg: "svg", pdf: "pdf", heic: "heic", heif: "heic", iphone: "heic", avif: "avif", jxl: "jxl",
  jp2: "jp2", j2k: "jp2", jpeg2000: "jp2", jpegxl: "jxl", raw: "raw", dng: "raw", cr2: "raw", cr3: "raw", nef: "raw", arw: "raw", orf: "raw", raf: "raw", rw2: "raw", psd: "psd",
  // Other families carry their family: “video:mp4”, “sheet:xlsx”.
  mp4: "video:mp4", mov: "video:mov", m4v: "video:m4v", mkv: "video:mkv", webm: "video:webm", avi: "video:avi", wmv: "video:wmv", mpeg: "video:mpeg", mpg: "video:mpeg", "3gp": "video:3gp",
  mp3: "audio:mp3", wav: "audio:wav", wave: "audio:wav", flac: "audio:flac", aac: "audio:aac", m4a: "audio:m4a", alac: "audio:alac", ogg: "audio:ogg", opus: "audio:opus", aiff: "audio:aiff", aif: "audio:aiff", caf: "audio:caf", wma: "audio:wma",
  docx: "doc:docx", docm: "doc:docm", doc: "doc:doc", word: "doc:docx", odt: "doc:odt", rtf: "doc:rtf", txt: "doc:txt", markdown: "doc:md", md: "doc:md", html: "doc:html", htm: "doc:html", webpage: "doc:html", epub: "doc:epub", ebook: "doc:epub",
  pptx: "slides:pptx", pptm: "slides:pptm", ppt: "slides:ppt", odp: "slides:odp", powerpoint: "slides:pptx", keynote: "slides:key", slides: "slides:pptx",
  xlsx: "sheet:xlsx", xlsm: "sheet:xlsm", xls: "sheet:xls", xlsb: "sheet:xlsb", ods: "sheet:ods", excel: "sheet:xlsx", spreadsheet: "sheet:xlsx", numbers: "sheet:numbers",
  zip: "archive:zip", rar: "archive:rar", "7z": "archive:7z", "7zip": "archive:7z", tar: "archive:tar", tgz: "archive:tar.gz", gz: "archive:tar.gz", gzip: "archive:tar.gz",
  bz2: "archive:tar.bz2", bzip2: "archive:tar.bz2", tbz2: "archive:tar.bz2", xz: "archive:tar.xz", txz: "archive:tar.xz",
  json: "data:json", jsonl: "data:jsonl", csv: "data:csv", tsv: "data:tsv", xml: "data:xml", yaml: "data:yaml", yml: "data:yaml", toml: "data:toml",
};
/** A format word, allowing plurals such as “jpgs” or “pngs”. */
const format = (word: string): string | undefined => FORMATS[word] ?? (word.length > 3 && word.endsWith("s") ? FORMATS[word.slice(0, -1)] : undefined);
/** HEIC needs the computer's own codec; heic.svelte.ts says what it can do. */
let heic = { open: true, save: true };
export function heicSearch(found: { open: boolean; save: boolean }) {
  heic = found;
}
const HEIC_NEEDS = "On Windows that is Microsoft’s HEIF Image Extensions and HEVC Video Extensions; on Linux, libheif with its HEVC plugins.";
const cannotOpen = (format?: string) =>
  format === "heic" && !heic.open ? `Opening HEIC photos needs a codec this computer doesn’t have. ${HEIC_NEEDS}` : undefined;
const cannotSave = (format?: string) =>
  format === "heic" && !heic.save ? `Saving HEIC photos needs a codec this computer doesn’t have. ${HEIC_NEEDS}` : undefined;
/** Formats Filewirl opens but cannot save yet. */
const INPUT_ONLY: Record<string, string> = {
  jp2: "Saving as JPEG 2000 isn't available yet. Filewirl opens JPEG 2000 files and saves them as JPG, PNG, WebP and more.",
};
const OUTPUTS = new Set(["jpeg", "png", "webp", "avif", "jxl", "heic", "tiff", "bmp", "ico", "gif"]);
const LABEL: Record<string, string> = { jpeg: "JPG", png: "PNG", webp: "WebP", tiff: "TIFF", bmp: "BMP", ico: "ICO", gif: "GIF", svg: "SVG", pdf: "PDF", heic: "HEIC", avif: "AVIF", jxl: "JPEG XL", jp2: "JPEG 2000", raw: "camera RAW" };
const PLANNED: Record<string, string> = {
  raw: "Camera RAW files aren't supported yet.",
  psd: "Photoshop files aren't supported yet.",
};
/** Words that name a file family Filewirl does not process yet. */
const PLANNED_WORDS: [RegExp, string][] = [];
/** The family part of a format such as “video:mp4”. */
const kindOf = (f?: string) => (f?.includes(":") ? f.slice(0, f.indexOf(":")) : undefined);
const extOf = (f?: string) => (f?.includes(":") ? f.slice(f.indexOf(":") + 1) : f);
const FILE_LABEL: Record<string, string> = { md: "Markdown", txt: "text", html: "HTML", docx: "Word", xlsx: "Excel", "tar.gz": "TAR.GZ", "tar.bz2": "TAR.BZ2", "tar.xz": "TAR.XZ", "7z": "7Z", alac: "Apple Lossless", m4a: "M4A" };
const fileLabel = (ext: string) => FILE_LABEL[ext] ?? ext.toUpperCase();
/** What each file tool can save, mirroring the engine registry. */
const SAVES: Record<string, string[]> = {
  "audio-convert": ["wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"],
  "video-convert": ["mp4", "mov", "m4v", "webm", "mkv", "gif"],
  "document-convert": ["pdf", "docx", "odt", "html", "md", "txt", "rtf"],
  "slides-convert": ["pdf", "docx", "odt", "html", "md", "txt", "rtf"],
  "ebook-convert": ["pdf", "docx", "odt", "html", "md", "txt", "rtf"],
  "video-audio": ["wav", "flac", "mp3", "opus", "m4a", "alac", "aac", "aiff", "caf"],
  "sheet-convert": ["xlsx", "csv", "tsv", "json", "html", "md", "pdf", "docx", "odt", "txt"],
  "data-convert": ["json", "jsonl", "yaml", "toml", "xml", "csv", "tsv", "xlsx", "html", "md"],
  "archive-convert": ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"],
};
/** Tool and settings for a pair of non-image formats, such as “mp4 to m4a” or “word to pdf”. */
function fileRoute(from: string | undefined, to: string | undefined, text: string): { intent?: Intent; notice?: string } {
  const fk = kindOf(from), tk = kindOf(to);
  const fx = extOf(from), tx = extOf(to);
  // Naming only a source (“make json readable”, “open zip”) says less than a pair.
  const target = (tool: string, ext: string | undefined, boost = to ? 10 : 6): Intent => {
    const out = ext === "aac" && tool === "audio-convert" ? "m4a" : ext;
    return out && SAVES[tool]?.includes(out) ? { id: tool, params: { format: out }, summary: `To ${fileLabel(out)}`, boost } : { id: tool, boost: boost - 1 };
  };
  if (fx === "rar" || tx === "rar") return { notice: "RAR isn't supported: its licence doesn't fit Filewirl's. Filewirl opens ZIP, 7Z, TAR, GZ, BZ2 and XZ." };
  if (fx === "doc" || fx === "ppt") return { notice: `Older .${fx} files can't be read yet. Save them as ${fx === "doc" ? "DOCX" : "PPTX"} first, then convert.` };
  if ((fx === "key" || fx === "numbers") && !/\bpage numbers\b/.test(text)) return { notice: "Keynote and Numbers files can't be read yet. Export them as PowerPoint or Excel first." };
  const noMp3 = (tool: string) => ({ intent: { id: tool, boost: 9 }, notice: `Saving ${tx!.toUpperCase()} isn't available. MP3 and Opus are small and play almost everywhere.` });
  if (fk === "video") {
    if (tk === "audio") return ["ogg", "wma"].includes(tx!) ? noMp3("video-audio") : { intent: target("video-audio", tx === "aac" ? "m4a" : tx) };
    if (to === "gif") return { intent: { id: "video-convert", summary: "To GIF", boost: 10, params: { format: "gif" } } };
    if (to && OUTPUTS.has(to)) return { intent: { id: "video-frames", boost: 10 } };
    if (tk === "video" || !to) return SAVES["video-convert"].includes(tx ?? "mp4") || !to ? { intent: target("video-convert", tx) } : { intent: { id: "video-convert", boost: 9 }, notice: `Saving ${tx!.toUpperCase()} video isn't available yet. Filewirl saves MP4, MOV, M4V, WebM, MKV and GIF.` };
  }
  if (tk === "video") return { intent: target("video-convert", tx) };
  if (fk === "audio" || tk === "audio") {
    if (tk === "audio" && ["ogg", "wma"].includes(tx!)) return noMp3("audio-convert");
    return { intent: target("audio-convert", tk === "audio" ? tx : undefined) };
  }
  if (fk === "archive" || tk === "archive") {
    if (fk === "archive" && tk === "archive") return { intent: target("archive-convert", tx) };
    if (tk === "archive") return { intent: { id: "archive-create", summary: `As ${fileLabel(tx!)}`, boost: 10 } };
    if (!to && /\b(make|create|build|pack|bundle|compress)\b/.test(text)) return { intent: { id: "archive-create", summary: `As ${fileLabel(fx!)}`, boost: 8 } };
    return { intent: { id: "archive-extract", boost: to ? 10 : 6 } };
  }
  if (fk === "slides") {
    if (to && (OUTPUTS.has(to) || /\b(images?|pictures?)\b/.test(text))) return { intent: { id: "slides-convert", boost: 8 }, notice: "Saving slides as pictures is planned. Convert presentations can save them as PDF today." };
    return { intent: target("slides-convert", to === "pdf" ? "pdf" : tx) };
  }
  if (fx === "epub") return { intent: target("ebook-convert", to === "pdf" ? "pdf" : tx) };
  if (fk === "sheet") return { intent: target("sheet-convert", to === "pdf" ? "pdf" : tx) };
  if (fk === "data") {
    // A table saved as a document (“csv to pdf”) is the spreadsheet converter's work.
    if (to === "pdf" || tx === "docx" || tx === "odt" || tx === "txt") return { intent: target("sheet-convert", tx) };
    if (fx === "csv" || fx === "tsv") return tk === "sheet" ? { intent: target("sheet-convert", "xlsx") } : { intent: target("data-convert", tx) };
    return { intent: target("data-convert", tk === "sheet" ? "xlsx" : tx) };
  }
  if (from === "pdf" && (tx === "txt" || tx === "json")) return { intent: { id: "pdf-text", summary: `As ${fileLabel(tx)}`, boost: 10, params: { format: tx } } };
  if (from === "pdf" && (tk === "doc")) return { intent: target("document-convert", tx), notice: "Converting a PDF keeps its text and headings, not its page layout." };
  if (fk === "doc") return { intent: target("document-convert", to === "pdf" ? "pdf" : tx) };
  if (tk === "doc" || tk === "sheet" || tk === "data") return { intent: target(tk === "doc" ? "document-convert" : tk === "sheet" ? "sheet-convert" : "data-convert", tx, 8) };
  return {};
}
/** Requests for capabilities that are planned, with the closest tool today. */
const PLANNED_TASKS: { test: RegExp; notice: string; fallback?: string[]; unless?: RegExp }[] = [
  { test: /\b(upscale|upscaling|super resolution|increase\b.*\bresolution|(higher|more|better) resolution|unblur|deblur|restore)\b/, notice: "AI upscaling and restoration are planned. Enhance images can sharpen, and Resize can enlarge, today.", fallback: ["resize", "enhance"] },
  { test: /transparent|remove (the |a |an |my )?(white )?background|background remov|cut ?out (the )?(person|subject|background)|erase background|no background/, notice: "Background removal is planned. Canvas and borders can add a transparent canvas today.", fallback: ["canvas"], unless: /canvas|border/ },
  { test: /\b(burn(ed|t)?[- ]?in|burn(ing)?\b.*\b(subtitles?|captions?)|hard(coded?)?[- ]?(subs?|subtitles?|captions?))\b/, notice: "Drawing subtitles into the picture isn't available. Add subtitles to video puts them in as a track players can switch on.", fallback: ["subtitle-add"] },
  { test: /\b(aloud|out loud|text to speech|narrat\w*)\b/, notice: "Reading files aloud isn’t available." },
  { test: /\b(edit|change|correct|fix|replace) (the )?(text|words|wording|spelling)\b.*\b(word|docx?|document|odt)\b/, notice: "Filewirl converts and joins documents; it doesn't edit their text." },
  { test: /\bmemes?\b/, notice: "Meme captions are planned. Watermark images can add text today.", fallback: ["watermark"] },
  { test: /\bpdfs?\b.*\b(to|into|as)\s+(excel|xlsx|powerpoint|pptx)\b/, notice: "Converting PDFs to spreadsheets and slides is planned. Convert documents can save a PDF's text as Word, Markdown or text." },
  { test: /\b(edit|change (the )?(text|words|wording))\b.*\bpdfs?\b|\bpdfs?\b.*\bedit\b/, notice: "Editing PDF content is planned. Filewirl can sign, fill, annotate, redact and arrange PDFs today; it does not rewrite their text.", fallback: ["pdf-watermark", "pdf-number"], unless: /\b(fill|sign\w*|highlight\w*|annotat\w*|header|footer|resize|watermark|stamp|page numbers?|number (the )?pages|title|author|subject|keywords?|metadata|properties)\b/ },
];

/** Everyday words and their registry meaning; several words can share one tool. */
const SYNONYMS: Record<string, string[]> = {
  convert: ["change", "save as", "export", "type", "extension", "file type", "transform", "switch", "turn into", "format", "converter", "jpg", "jpeg", "png", "webp"],
  compress: ["weight", "lighter", "image weight", "bring down", "space", "storage", "disk", "taking too much", "too much space", "squash", "slow", "slowly", "loading", "page speed", "smaller", "reduce", "shrink", "optimise", "optimize", "lighter", "minify", "squeeze", "compact", "kb", "mb", "big", "heavy", "weight", "tinypng", "file size", "reduce size", "smaller size", "size limit", "photo size", "image size", "email", "upload", "whatsapp", "web", "website", "attachment"],
  resize: ["wallpaper", "stretch", "wider", "taller", "banner", "downsize", "upsize", "same size", "uniform", "smaller", "small", "bigger", "larger", "enlarge", "scale", "dimensions", "width", "height", "pixels", "downscale", "upscale", "resolution", "shrink", "thumbnail", "px"],
  crop: ["cut away", "cut off", "cut out", "edges", "bars", "black bars", "remove border", "remove borders", "zoom in", "cut", "trim", "cutout", "aspect", "square", "frame"],
  rotate: ["turn", "mirror", "flip", "upside", "sideways", "straighten", "orientation", "degrees", "down"],
  adjust: ["desaturate", "saturate", "dark", "dim", "bright", "sepia", "tone", "warm", "cool", "too dark", "too bright", "brightness", "contrast", "saturation", "exposure", "grayscale", "greyscale", "black and white", "monochrome", "colour", "color", "edit", "enhance", "filter", "brighter", "darker", "vivid", "editor"],
  enhance: ["sharpen", "sharper", "sharp", "crisp", "crisper", "clearer", "clarity", "blurry", "soft", "out of focus", "grain", "grainy", "noise", "noisy", "denoise", "speckles", "night", "low light", "dull", "flat", "washed out", "auto fix", "auto enhance", "enhance", "improve", "better quality", "fix photo", "levels", "auto levels"],
  watermark: ["brand my", "name", "corner", "credit", "my name", "logo", "stamp", "copyright", "brand", "overlay", "caption", "text on"],
  canvas: ["border", "padding", "frame", "margin", "background", "extend", "letterbox", "pad"],
  metadata: ["exif", "gps", "location", "camera", "private", "privacy", "information", "info", "geotag", "details", "strip", "taken", "date", "when taken", "date taken", "where taken"],
  redact: ["cover", "scribble", "blur", "pixelate", "censor", "hide", "anonymise", "anonymize", "mosaic", "face", "faces", "plate", "black out", "mask", "conceal", "someone", "person", "people"],
  palette: ["colours", "colors", "hex", "swatch", "dominant", "scheme", "eyedropper", "picker"],
  icons: ["tab icon", "browser icon", "favicon", "ico", "app icon", "icon", "website icon"],
  combine: ["one long", "one picture", "join", "merge", "stitch", "collage", "grid", "side by side", "together", "montage", "contact sheet", "tile", "stack", "panorama", "append", "vertically", "horizontally", "sprite", "sprite sheet", "one image"],
  split: ["in half", "halves", "panorama", "slides", "cut", "slice", "divide", "tiles", "pieces", "chop", "instagram grid", "carousel", "cut into", "split image", "split photo", "squares", "parts"],
  "images-pdf": ["photos to pdf", "images to pdf", "jpg to pdf", "png to pdf", "scan", "scans", "document from images", "print", "one pdf"],
  animation: ["frames", "frame", "animated", "gif frames", "extract frames", "stills"],
  "pdf-organize": ["swap", "switch pages", "order", "wrong order", "sequence", "first page", "last page", "front", "reorder", "rearrange", "organise", "organize", "sort pages", "delete pages", "remove pages", "move pages", "arrange", "delete", "remove", "duplicate"],
  "pdf-merge": ["to the end of", "end of another", "add pdf", "attach", "combine pdf", "join pdf", "merge pdf", "append pdf", "join", "combine", "together"],
  "pdf-split": ["separate", "divide", "break", "split", "each page", "every page"],
  "pdf-images": ["pdf to jpg", "pdf to png", "pdf to image", "page images", "pages as images", "render", "rasterise", "rasterize", "export pages"],
  "pdf-extract": ["extract", "pick pages", "select pages", "save pages", "keep"],
  "pdf-rotate": ["rotate pdf", "turn pages", "landscape", "portrait", "turn", "flip"],
  "pdf-compress": ["large", "big", "too large", "too big", "email", "heavy", "upload", "smaller pdf", "reduce pdf", "compress pdf", "shrink pdf", "smaller", "shrink", "reduce"],
  "pdf-properties": ["title", "author", "properties", "pdf metadata", "creator", "producer"],
  "pdf-protect": ["password", "encrypt", "lock", "secure", "protect", "restrict"],
  "video-split": ["cut video into parts", "split video", "shorter clips", "status clips"],
  "video-merge": ["join videos", "combine videos", "merge clips", "stitch videos", "one video"],
  "video-gif-edit": ["resize gif", "speed up gif", "slow down gif", "smaller gif", "optimise gif"],
  "audio-split": ["cut audio into parts", "split podcast", "split mp3", "chapters"],
  "audio-tags": ["id3", "song title", "artist name", "album name", "music info", "rename artist"],
  "archive-test": ["check zip", "corrupt zip", "damaged archive", "verify archive", "test archive"],
  "video-mute": ["mute video", "remove sound", "remove audio from video", "silent video", "strip audio", "no sound"],
  "pdf-sheets": ["pages per sheet", "multiple pages per sheet", "2 up", "4 up", "n up", "booklet", "make a booklet", "print two pages on one", "imposition", "handout"],
  "pdf-crop": ["crop pdf", "trim pdf", "pdf margins", "remove margins", "cut pdf edges", "pdf whitespace"],
  "ocr": ["ocr", "text recognition", "text from image", "text from photo", "text from screenshot", "image to text", "scan to text", "scanned pdf", "searchable pdf", "copy text from picture"],
  "pdf-text": ["pdf text", "text from pdf", "pdf to text", "pdf to txt", "text out of pdf", "words in pdf"],
  "pdf-number": ["page numbers", "number pages", "numbering", "paginate", "page count", "footer", "bates"],
  "pdf-watermark": ["watermark", "stamp", "draft", "confidential", "overlay text", "mark pages"],
  "pdf-sign": ["sign pdf", "signature", "initials", "esign", "annotate", "highlight", "underline", "strikeout", "add text to pdf"],
  "pdf-fill": ["fill form", "fill in form", "form fields", "flatten form"],
  "pdf-redact": ["redact pdf", "censor pdf", "redaction"],
  "pdf-header-footer": ["header", "footer", "running header"],
  "pdf-image-watermark": ["logo on pdf", "picture watermark", "image watermark"],
  "pdf-resize": ["a4", "us letter", "paper size"],
  "pdf-target-size": ["pdf under", "pdf size limit"],
  "video-add-audio": ["add music", "add audio to video", "background music", "replace sound"],
  "media-strip": ["video metadata", "audio metadata", "remove tags"],
  "qr-create": ["qr", "qr code", "make qr", "generate qr", "qrcode", "wifi qr", "link to qr"],
  "qr-read": ["scan qr", "read qr", "decode qr", "qr from photo", "qr from screenshot"],
  "barcode-create": ["barcode", "make barcode", "generate barcode", "ean", "upc", "code 128", "code 39", "data matrix", "pdf417"],
  "barcode-read": ["scan barcode", "read barcode", "decode barcode", "barcode from photo"],
  "subtitle-convert": ["subtitles", "srt", "vtt", "captions", "subtitle sync", "shift subtitles", "srt to vtt"],
  "subtitle-extract": ["extract subtitles", "rip subtitles", "save subtitles from video"],
  "subtitle-add": ["add subtitles", "embed subtitles", "soft subtitles", "mux subtitles"],
  "pdf-repair": ["repair pdf", "fix pdf", "corrupt pdf", "damaged pdf", "broken pdf", "recover pdf"],
  "pdf-unlock": ["asks for password", "without password", "password every time", "password prompt", "unlock", "decrypt", "remove password", "open protected", "unprotect", "unsecure"],
  "document-convert": ["word to pdf", "docx to pdf", "doc to pdf", "markdown", "word document", "rich text", "export document", "save document as", "document converter"],
  "document-merge": ["combine documents", "merge documents", "join documents", "one document", "combine word"],
  "slides-convert": ["powerpoint", "slides", "deck", "slide deck", "presentation", "keynote", "speaker notes", "outline"],
  "ebook-convert": ["ebook", "kindle", "epub"],
  "office-media": ["embedded", "pictures inside", "images inside", "photos from word", "images from powerpoint", "save images from", "images from pdf", "extract images from pdf", "pictures from pdf"],
  "sheet-convert": ["excel", "workbook", "spreadsheet", "sheet", "table", "xlsx to csv", "excel to csv", "excel to pdf", "numbers"],
  "sheet-edit": ["edit csv", "edit table", "edit excel", "filter rows", "sort rows", "rename columns", "remove columns", "delete column", "find and replace", "transpose", "clean up data"],
  "sheet-merge": ["combine workbooks", "merge excel", "combine excel", "one workbook", "tabs"],
  "csv-merge": ["combine csv", "merge csv", "append rows", "stack tables"],
  "csv-split": ["large csv", "too many rows", "chunks", "split csv"],
  "csv-clean": ["duplicate rows", "empty rows", "blank rows", "whitespace", "tidy", "clean data", "dedupe"],
  "data-convert": ["json to csv", "csv to json", "yaml to json", "json to yaml", "xml to json", "config", "developer", "structured data"],
  "data-format": ["pretty print", "beautify", "readable json", "minify json", "validate json", "lint", "indent"],
  "text-encoding": ["utf-8", "utf8", "garbled", "weird characters", "mojibake", "encoding", "line endings", "accents broken"],
  base64: ["data uri", "encode", "decode", "base 64"],
  "archive-create": ["zip", "zip files", "make zip", "compress folder", "pack", "bundle", "tarball", "archive"],
  "archive-extract": ["unzip", "unpack", "decompress", "extract zip", "open zip", "zipped"],
  "archive-convert": ["repack", "zip to tar", "tar to zip", "tgz"],
  "audio-convert": ["song", "songs", "music", "sound", "podcast", "voice memo", "recording", "trim audio", "cut audio", "louder", "quieter", "volume", "normalise", "normalize", "fade", "ringtone", "mono", "stereo", "sample rate", "bitrate"],
  "audio-merge": ["join songs", "combine audio", "merge audio", "one track", "back to back", "concatenate"],
  "video-frames": ["thumbnail from video", "screenshot from video", "extract frames", "video to images", "video still", "poster frame"],
  "video-convert": ["movie", "clip", "footage", "film", "smaller video", "compress video", "trim video", "cut video", "720p", "1080p", "4k", "hevc", "h265", "prores", "screen recording"],
  "video-audio": ["soundtrack", "sound from video", "audio from video", "music from video", "extract audio", "mp4 to mp3", "video to audio"],
  checksum: ["modified", "altered", "unchanged", "not changed", "identical", "same file", "match", "matches", "equal", "tampered", "corrupt", "corrupted", "hash", "sha256", "sha", "verify", "integrity", "checksum", "fingerprint", "md5", "compare"],
};
const STOP = new Set(["a", "an", "the", "my", "me", "i", "want", "need", "please", "how", "do", "can", "to", "into", "in", "of", "for", "from", "with", "and", "on", "it", "its", "this", "these", "those", "some", "all", "is", "are", "be", "so", "that", "too", "way", "just", "you", "your", "would", "like", "help", "should", "could", "there", "any", "every", "each", "one", "up", "at", "by", "as", "or", "very", "really", "different", "other", "another", "certain", "main", "long", "sure", "certainly", "such", "something", "anything", "nothing", "our", "we", "us", "them", "they", "what", "which", "let", "lets", "im", "ive", "dont", "doesnt", "will", "via", "using", "use", "app", "tool", "tools", "online", "free", "quick", "quickly", "easy", "easily", "fast", "best", "good", "only", "number", "no", "was", "were", "been", "has", "have", "had", "when", "see", "show", "know", "if", "then", "than", "got", "does", "did", "batch", "bulk", "multiple", "several", "many", "lots",
  "photo", "photos", "image", "images", "picture", "pictures", "pic", "pics", "file", "files", "selfie", "selfies", "screenshot", "screenshots"]);
/** Verbs that say little on their own; they count only when nothing else matches. */
const GENERIC = new Set(["make", "change", "convert", "turn", "get", "create", "new", "put", "save", "open", "edit", "do", "fix", "add", "set", "give"]);
const NUMBERS: Record<string, string> = { two: "2", three: "3", four: "4", five: "5", six: "6", seven: "7", eight: "8", nine: "9", ten: "10", twelve: "12", sixteen: "16", twenty: "20" };

const normalise = (text: string) =>
  text.toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "").replace(/[’']/g, "").replace(/×/g, "x");
/** Words the rules below look for. A misspelt request is read as the nearest one. */
const KEYWORDS = [..."compress convert resize picture photo image video audio sound music merge combine remove delete password protect unlock watermark rotate extract document excel spreadsheet powerpoint presentation subtitles split background transparent signature metadata location duplicate rename archive checksum barcode smaller reduce quality format unzip crop file files word pages mute redact encrypt screenshot change subtitle favicon footage recording corrupt broken".split(" ")];
/** Common misspellings too short or too far off for the distance rule. */
const MISSPELT: Record<string, string> = { pfd: "pdf", dpf: "pdf", pdff: "pdf", ppdf: "pdf", jpge: "jpeg", jepg: "jpeg", jgp: "jpg", gpj: "jpg", pgn: "png", foto: "photo", fotos: "photos", poto: "photo", potos: "photos", pix: "pictures", vid: "video", vids: "videos", vdo: "video", vedio: "video", exel: "excel", exell: "excel", xcel: "excel", zipp: "zip", cod: "code", ziped: "zipped", spilt: "split", heci: "heic", hiec: "heic", mp: "mb" };
/** Real words that look like a misspelt keyword, and must stay as they are. */
const REAL = new Set("fill fils film films field filed fire five fine life while mile world work wood ward would words lord wide videos phone photon phones mage page paged pager stage images imaged sort spit spot slit split merged remote removed music muse mule minute route rotated crow drop chop crops creep corp unless passage message voice void video found round bound ground pound sounds sent second play plays former formal formats reform convent concert convers inverse adult edit exact extra expect extent cell excess exceed except refuse produce reduced renamed remain reside residue design delate relate picnic feature capture structure texture mixture fixture archived arrive chive place places clear clean clearer smell small mall smaller filter filler tiles title piles smiles miles lines words sword war dates data rate mate gate gates pads achieve archival audit auditor checkout checkup cocaine combat columbine commune compile comprise compass congress concept concern connect consent consort contact content contest context contort convene converge converse convict covert crap crocodile crow deflate deplete delicate duplicity encrust expel extinct filet foremast foreman imagine imagery location legation lobation music musical mere mote mute password passport picturesque posture puncture plicate photon proto portent prefect pretest pretext product products project projects prosect prospect protein protest qualify quantity react redraft refract retract remorse resolve revolve relove reflame restate respite reside resident signatory sampler smarter smaller smelter speller spiller stapler stealer sounder splat splint spilt stable unblock unluck unlucky waterway wordy wore worm worn waterman impose impress process progress profile premium preset recipe rescue review rewrite context".split(" "));
let vocabulary: Set<string> | undefined;
/** Every word search knows by itself, which spelling repair leaves alone. */
function known(word: string) {
  vocabulary ??= new Set([...KEYWORDS, ...Object.keys(FORMATS), ...Object.entries(SYNONYMS).flatMap(([id, list]) => [...id.split("-"), ...list.flatMap(tokens)]), ...STOP, ...GENERIC, ...Object.keys(NUMBERS)].flatMap((w) => [w, stem(w)]));
  return vocabulary.has(word) || vocabulary.has(stem(word));
}
/** “jpgtopdf” and “compressvideo” are words run together: split only where every piece is known. */
function apart(word: string): string | undefined {
  const pair = /^([a-z0-9]+?)(to|into|2)([a-z0-9]+)$/.exec(word);
  if (pair && FORMATS[pair[1]] && (FORMATS[pair[3]] || /^(text|image|images)$/.test(pair[3]))) return `${pair[1]} to ${pair[3]}`;
  for (let i = 3; i <= word.length - 3; i++) {
    const [a, b] = [word.slice(0, i), word.slice(i)];
    if (FORMATS[a] && b.startsWith("to") && FORMATS[b.slice(2)]) return `${a} to ${b.slice(2)}`;
    const whole = (w: string) => KEYWORDS.includes(w) || KEYWORDS.includes(stem(w)) || !!FORMATS[w] || GENERIC.has(w);
    if (whole(a) && whole(b)) return `${a} ${b}`;
    // One of the two may be misspelt by a letter: “compresimage”.
    const near = (w: string) => w.length >= 5 && KEYWORDS.find((k) => k[0] === w[0] && distance(w, k, 1) === 1);
    if (whole(b) && near(a)) return `${near(a)} ${b}`;
    if (whole(a) && near(b)) return `${a} ${near(b)}`;
  }
  return undefined;
}
/** Reads one word as it was probably meant. */
function spelled(word: string): string {
  if (Object.hasOwn(MISSPELT, word)) return MISSPELT[word];
  if (word.length < 4 || /^\d/.test(word) || known(word) || REAL.has(word)) return word;
  const split = word.length >= 6 ? apart(word) : undefined;
  if (split) return split;
  if (/\d/.test(word)) return word;
  let best = word, least = word.length >= 7 ? 3 : 2;
  for (const key of KEYWORDS) {
    if (key.length < 4 || key[0] !== word[0]) continue;
    const d = distance(word, key, least - 1);
    if (d < least) [best, least] = [key, d];
  }
  return best;
}
/** Joins names and units written in several words so later rules see one token. */
function rewrite(text: string) {
  return normalise(text)
    .replace(/[a-z0-9]+/g, spelled)
    // “pdf to word do”: the broken-English ending says nothing.
    .replace(/ (do|please|plz|pls|karo|kijiye|na)$/g, "")
    // “less mb”, “small kb”, “size do less”: broken ways to ask for a smaller file.
    .replace(/\b(less|small|smaller|low|lower|fewer|reduced?) (mb|kb|size)\b/g, "smaller file size")
    .replace(/\b(mb|kb|size) (kam|chhota|chota)\b|\b(kam|chhota|chota) (mb|kb|size)\b/g, "smaller file size")
    .replace(/\b(mb|kb|size) (do |make |be )?(less|small|smaller|low|lower|fewer)\b/g, "smaller file size")
    .replace(/\bjpe?g\s*xl\b/g, "jpegxl")
    .replace(/\bjpe?g\s*2000\b/g, "jpeg2000")
    .replace(/\btar\.gz\b/g, "tgz")
    .replace(/\btar ?balls?\b/g, "tgz")
    // “excel sheet to csv” names the same pair as “excel to csv”.
    .replace(/\b(excel|word|powerpoint|pdf|json|csv) (sheet|spreadsheet|workbook|document|doc|file|deck|presentation)s? (to|into|as) /g, "$1 $3 ")
    .replace(/\be-books?\b/g, "ebook")
    .replace(/\b(kilo ?bytes?|kbs)\b/g, "kb")
    .replace(/\b(mega ?bytes?|mbs|megs?)\b/g, "mb")
    .replace(/\b(\d+(?:\.\d+)?)\s*(kb|mb|k|m)\b/g, "$1 $2")
    .replace(/\b(two|three|four|five|six|seven|eight|nine|ten|twelve|sixteen|twenty)\b/g, (w) => NUMBERS[w])
    .replace(/\biphone (photos?|pictures?|pics?|images?)\b/g, "heic")
    .replace(/\s+/g, " ")
    .trim();
}
const tokens = (text: string) => normalise(text).split(/[^a-z0-9]+/).filter(Boolean);
/** Light stemming: plural and simple verb endings, never short abbreviations. */
export function stem(word: string) {
  if (word.length < 4 || /\d/.test(word)) return word;
  if (word.endsWith("ies") && word.length > 4) return word.slice(0, -3) + "y";
  if (/(ss|us|is)$/.test(word)) return word;
  if (/(ches|shes|xes|sses)$/.test(word)) return word.slice(0, -2);
  if (word.endsWith("s")) return word.slice(0, -1);
  if (word.endsWith("ing") && word.length > 5) return word.slice(0, -3);
  return word;
}

/** Damerau–Levenshtein distance, stopping early once it exceeds `limit`. */
export function distance(a: string, b: string, limit = 2): number {
  if (Math.abs(a.length - b.length) > limit) return limit + 1;
  const rows: number[][] = [Array.from({ length: b.length + 1 }, (_, j) => j)];
  for (let i = 1; i <= a.length; i++) {
    rows[i] = [i];
    let best = i;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let value = Math.min(rows[i - 1][j] + 1, rows[i][j - 1] + 1, rows[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) value = Math.min(value, rows[i - 2][j - 2] + 1);
      rows[i][j] = value;
      best = Math.min(best, value);
    }
    if (best > limit) return limit + 1;
  }
  return rows[a.length][b.length];
}

type Entry<T> = { tool: T; name: string; title: Set<string>; words: Set<string>; phrases: string[]; sounds: [string, string][] };
/** Letters people confuse by sound, folded together before typo matching (“rezise”). */
const fold = (word: string) => word.replace(/ph/g, "f").replace(/ck/g, "k").replace(/z/g, "s").replace(/c(?=[aou]|$)/g, "k");
const cache = new WeakMap<object, Entry<SearchTool>[]>();
function index<T extends SearchTool>(tools: T[]): Entry<T>[] {
  const known = cache.get(tools);
  if (known) return known as Entry<T>[];
  const entries = tools.map((tool) => {
    const synonyms = SYNONYMS[tool.id] ?? [];
    // Multi-word synonyms match as phrases only, so “smaller pdf” does not make
    // every request with “smaller” look like a PDF task.
    const plain = [...tokens(`${tool.title} ${tool.description} ${tool.keywords} ${tool.id} ${tool.group} ${tool.input_formats.join(" ")}`), ...synonyms.filter((s) => !s.includes(" ")).flatMap(tokens)];
    const words = new Set(plain.flatMap((w) => [w, stem(w)]));
    const title = new Set(tokens(tool.title).flatMap((w) => [w, stem(w)]));
    return { tool, name: normalise(tool.title), title, words, phrases: synonyms.filter((s) => s.includes(" ")).map(normalise), sounds: [...words].map((w): [string, string] => [w, fold(w)]) };
  });
  cache.set(tools, entries);
  return entries;
}

/** How well one query word matches a tool: exact, prefix or a small typo. */
/** `near` remembers typo distances for one word: tools share most of their words. */
function wordScore(word: string, entry: Entry<SearchTool>, near: Map<string, number>): number {
  const base = stem(word);
  if (entry.title.has(word) || entry.title.has(base)) return 3;
  if (entry.words.has(word) || entry.words.has(base)) return 2;
  if (word.length >= 3) {
    for (const known of entry.title) if (known.startsWith(word)) return 2;
    for (const known of entry.words) if (known.startsWith(word)) return 1.4;
  }
  if (word.length >= 4) {
    const limit = word.length >= 7 ? 2 : 1;
    const sound = fold(word);
    let best = 0;
    for (const [known, folded] of entry.sounds) {
      if (Math.abs(folded.length - sound.length) > limit) continue;
      let d = near.get(folded);
      if (d === undefined) near.set(folded, (d = distance(sound, folded, limit)));
      if (d <= limit) best = Math.max(best, (entry.title.has(known) ? 2 : 1.2) - (Math.max(d, 1) - 1) * 0.3);
    }
    return best;
  }
  return 0;
}

type Intent = { id: string; params?: SearchParams; summary?: string; boost: number };
const kbLabel = (kb: number) => (kb >= 1000 ? `${kb / 1000} MB` : `${kb} KB`);
const PICTURES = /\b(photos?|images?|pictures?|pics?|jpe?gs?|pngs?|webps?|gifs?|tiff?s?|bmps?|svgs?|heics?|heifs?|avifs?|selfies?|screenshots?|graphics?|logos?|drawings?|scans?)\b/;
const DOCUMENTS = /\b(pdfs?|pages?|documents?|docs?)\b/;

/** Page selection such as “pages 2 to 5”, “page 4” or “the 3rd page”. */
function pageRange(text: string): string | undefined {
  const range = /\bpages?\s*(?:number|no|#)?\s*(\d{1,4})\s*(?:-|to|through|thru|until|and)\s*(\d{1,4})\b/.exec(text);
  if (range) {
    const [a, b] = [Number(range[1]), Number(range[2])];
    if (a >= 1 && b >= 1) return a === b ? `${a}` : `${Math.min(a, b)}-${Math.max(a, b)}`;
  }
  const list = /\bpages?\s*((?:\d{1,4}\s*,\s*)+\d{1,4})\b/.exec(text);
  if (list) return list[1].replace(/\s+/g, "");
  const one = /\bpages?\s*(?:number|no|#)?\s*(\d{1,4})\b/.exec(text) ?? /\b(\d{1,4})(?:st|nd|rd|th)\s+pages?\b/.exec(text);
  if (one && Number(one[1]) >= 1) return one[1];
  if (/\bfirst pages?\b/.test(text)) return "1";
  return undefined;
}

/** Settings and tool implied by phrases such as “HEIC to JPG” or “under 100 KB”. */
function understand(text: string) {
  const found: Intent[] = [];
  let notice: string | undefined;
  const fallback: string[] = [];
  /** The request is understood but nothing listed would do it. */
  let alone = false;
  const pictures = PICTURES.test(text), documents = DOCUMENTS.test(text);
  const pdf = /\bpdfs?\b/.test(text);
  const archived = !pdf && /\b(zip|zipped|7z|7zip|7-zip|archives?|tar)\b/.test(text);

  // File size targets: “under 100 KB”, “less than 1 MB”, “compress to 200kb”.
  const size = /(?:under|below|less than|smaller than|at most|max(?:imum)?|within|up to|<|to|no more than|around|about)\s*(\d+(?:\.\d+)?)\s*(kb|k|mb|m)\b/.exec(text) ?? /\b(\d+(?:\.\d+)?)\s*(kb|mb|k)\b/.exec(text);
  if (size) {
    const kb = Math.round(Number(size[1]) * (size[2].startsWith("m") ? 1000 : 1));
    if (kb > 0 && kb <= 1_000_000)
      found.push(pdf ? { id: "pdf-compress", boost: 8 } : { id: "compress", params: { targetKB: kb }, summary: `Target ${kbLabel(kb)}`, boost: 8 });
  }

  if (!pdf && pictures && /\b(change|set|choose|pick|adjust|edit|exact|custom|new|different)\b.*\b(size|dimensions?)\b/.test(text) && !/\b(smaller|file size|kb|mb)\b/.test(text))
    found.push({ id: "resize", boost: 8 }, { id: "compress", boost: 5 });

  // Print resolution: “300 dpi”, “set dpi to 600”, “72 ppi”.
  const dpi = /\b(\d{2,5})\s*(?:dpi|ppi)\b/.exec(text) ?? /\b(?:dpi|ppi|print resolution)\s*(?:to|of|=|at)?\s*(\d{2,5})\b/.exec(text);
  if (dpi) {
    const value = Number(dpi[1]);
    if (value >= 1 && value <= 10000) found.push({ id: "convert", params: { dpi: value }, summary: `${value} DPI`, boost: 9 });
  } else if (/\b(dpi|ppi|print resolution|print size)\b/.test(text)) {
    found.push({ id: "convert", boost: 6 });
  }

  // Format pairs: “HEIC to JPG”, “png into webp”, “heic jpg”, “photo as png”.
  // The first “X to Y” whose target is a format wins, so “want to turn png into jpg” reads png → jpg.
  const reverse = /\b([a-z0-9]+)\s+from\s+(?:an?\s+|my\s+|the\s+)?([a-z0-9]+)\b/.exec(text);
  const pairs = reverse && format(reverse[1]) && format(reverse[2]) ? [[reverse[0], reverse[2], reverse[1]] as unknown as RegExpExecArray] : [...text.matchAll(/\b([a-z0-9]+)\s*(?:to|into|2|->|→|as|in)\s*([a-z0-9]+)\b/g)];
  const pair = pairs.find((m) => format(m[2])) ?? /\b([a-z0-9]+)\s+([a-z0-9]+)\b/.exec(text.split(" ").filter((w) => format(w)).slice(0, 2).join(" "));
  let from = pair ? format(pair[1]) : undefined, to = pair ? format(pair[2]) : undefined;
  if (pair && !to && !from) to = undefined;
  // “Convert iPhone photo” or “open heic” names a source without a target.
  if (!to) {
    const words = text.split(" ");
    const named = words.map((w, i) => ({ f: format(w), before: words[i - 1], after: words[i + 1] })).filter((n) => n.f);
    // “make it an AVIF” or “need a PNG” names the result; “open heic” names the source.
    if (named.length === 1 && OUTPUTS.has(named[0].f!) && (/^(an?|as|need|want|get|into)$/.test(named[0].before ?? "") || /^(versions?|copy|copies)$/.test(named[0].after ?? ""))) to = named[0].f;
    else if (named.length === 1) from = named[0].f;
  }
  // “Word document to pdf”: the source format may sit before the pair.
  if (to && !from && kindOf(to) === undefined) {
    const named = text.split(" ").map(format).find((f) => kindOf(f));
    if (named) from = named;
  }
  const routed = kindOf(from) || kindOf(to) ? fileRoute(from, to, text) : undefined;
  if (routed) {
    if (routed.intent) found.push(routed.intent);
    if (routed.notice) notice = routed.notice;
  } else if (to) {
    const source = from ?? (/^(photos?|images?|pictures?|pics?|scans?|screenshots?|graphics?|logos?|selfies?|it|them|this|file|files)$/.test((pair?.[1] ?? "it")) ? "image" : undefined);
    if (from && PLANNED[from]) notice = PLANNED[from];
    else if (cannotOpen(from)) notice = cannotOpen(from);
    else if (PLANNED[to]) notice = PLANNED[to];
    else if (cannotSave(to)) notice = cannotSave(to);
    else if (INPUT_ONLY[to]) notice = INPUT_ONLY[to];
    else if (source === "pdf" && to !== "pdf")
      found.push(
        to === "png" || to === "jpeg"
          ? { id: "pdf-images", params: { format: to }, summary: `Pages as ${LABEL[to]}`, boost: 10 }
          : { id: "pdf-images", summary: "Pages as PNG or JPEG", boost: 9 },
      );
    else if (to === "pdf" && source && source !== "pdf") found.push({ id: "images-pdf", summary: from ? `${LABEL[from]} pages` : undefined, boost: 9 });
    else if (OUTPUTS.has(to) && (source || !from || /\b(convert|change|save|export|turn|make|switch|transform)\b/.test(text))) {
      found.push({ id: "convert", params: { format: to }, summary: `To ${LABEL[to]}`, boost: 9 });
      // “App icon”, “favicon”: the icon set is meant, not one .ico file.
      if (to === "ico") found.push({ id: "icons", boost: /\b(icons?|favicons?)\b/.test(text) ? 10 : 7 });
    }
  } else if (from) {
    if (PLANNED[from]) notice = PLANNED[from];
    else if (cannotOpen(from)) notice = cannotOpen(from);
    else if (from === "heic" && /\b(convert|change|open|turn|save)\b/.test(text))
      found.push({ id: "convert", params: { format: "jpeg" }, summary: "To JPG", boost: 8 });
  }
  if (!notice) for (const [pattern, family] of PLANNED_WORDS) if (pattern.test(text)) { notice = PLANNED[family]; break; }

  // Dimensions: “1920x1080”, “800 by 600”. Small numbers are grids instead.
  const dims = /\b(\d{1,5})\s*(?:x|by|\*)\s*(\d{1,5})\b/.exec(text);
  const tiling = /\b(grid|tiles?|pieces?|squares?|parts?|split|slice|cut|chop|divide|instagram|carousel)\b/.test(text);
  const joining = /\b(combine|join|merge|stitch|collage|contact sheet|montage|sprite|together|next to|side by side|on top of)\b/.test(text);
  if (dims) {
    const [a, b] = [Number(dims[1]), Number(dims[2])];
    if (a <= 20 && b <= 20 && a >= 1 && b >= 1) {
      if (joining) found.push({ id: "combine", params: { layout: "grid", columns: a }, summary: `${a} columns`, boost: 9 });
      else if (!documents) {
        found.push({ id: "split", params: { columns: a, rows: b }, summary: `${a} × ${b} grid`, boost: 9 });
        // “Photo grid 3x3” may mean either; only split words settle it.
        if (!tiling) found.push({ id: "combine", params: { layout: "grid", columns: a }, summary: `${a} columns`, boost: 7 });
      }
    } else if (a >= 16 && b >= 16 && a <= 65535 && b <= 65535 && !tiling)
      found.push({ id: "resize", params: { width: a, height: b }, summary: `Fit ${a} × ${b}`, boost: 9 });
  }
  if (!dims || Number(dims[1]) > 20) {
    if (/\binstagram (grid|carousel|post)\b|\binstagram\b.*\b(grid|split|cut|tiles?)\b/.test(text) && !joining)
      found.push({ id: "split", params: { columns: 3, rows: 3 }, summary: "3 × 3 grid", boost: 9 });
    else {
      const pieces = /\b(\d{1,3})\s*(?:equal\s*)?(pieces?|squares?|tiles?|parts?|sections?|slices?|slides?)\b/.exec(text);
      if (pieces && !documents && !joining) {
        const n = Number(pieces[1]), root = Math.round(Math.sqrt(n));
        if (n >= 2 && n <= 400) {
          const [c, r] = root * root === n ? [root, root] : n <= 12 ? [n, 1] : [Math.ceil(Math.sqrt(n)), Math.ceil(n / Math.ceil(Math.sqrt(n)))];
          if (c * r === n) found.push({ id: "split", params: { columns: c, rows: r }, summary: `${c} × ${r} grid`, boost: 9 });
        }
      }
    }
  }

  if (!pdf && /\b(add|more|extra|empty|white|blank)\b.*\b(space|room|margins?|area)\b.*\b(around|beside|above|below|sides?)\b/.test(text)) found.push({ id: "canvas", boost: 10 });
  if (/\b(main|dominant|which|what) colou?rs?\b/.test(text)) found.push({ id: "palette", boost: 9 });
  if (!to && from && !kindOf(from) && !cannotOpen(from) && !PLANNED[from] && from !== "pdf" && /\b(convert|converter|change format|won ?t open|cant open|can ?t open|open)\b/.test(text) && !/\b(crop|compress|smaller|icons?)\b/.test(text) && !found.length) found.push({ id: "convert", boost: 8 });
  // Combine arrangements.
  if (joining && pictures || /\bcollage|contact sheet|sprite\b/.test(text)) {
    const layout = /\bcontact sheet|with (names|labels)\b/.test(text) ? "sheet"
      : /\b(vertical(ly)?|on top of|top to bottom|stack(ed)?|column|underneath|below each other|one above)\b/.test(text) ? "column"
      : /\b(horizontal(ly)?|side by side|next to|left to right|row|panorama)\b/.test(text) ? "row"
      : /\b(grid|collage|sprite)\b/.test(text) ? "grid" : undefined;
    if (layout && !found.some((f) => f.id === "combine"))
      found.push({ id: "combine", params: { layout }, summary: { sheet: "Contact sheet", column: "Stacked vertically", row: "Side by side", grid: "Grid" }[layout], boost: 8 });
    else if (!pdf && !found.some((f) => f.id === "combine")) found.push({ id: "combine", boost: 6 });
  }

  // Images into one PDF: “put all photos in one pdf”.
  if (pdf && pictures && !/\bpdfs?\s*(to|into|as)\b/.test(text) && !found.some((f) => f.id === "images-pdf"))
    found.push({ id: "images-pdf", boost: 8 });

  // Scaling: “50%”, “1080 px wide”, “width 800”, “half size”.
  const scale = /\b(\d{1,3})\s*(?:%|percent)/.exec(text);
  if (scale && Number(scale[1]) > 0 && !size) found.push({ id: "resize", params: { percent: Number(scale[1]) }, summary: `${scale[1]}% size`, boost: 7 });
  else if (/\bhalf (the )?size\b|\bhalve\b/.test(text)) found.push({ id: "resize", params: { percent: 50 }, summary: "50% size", boost: 7 });
  const pixels = /\b(\d{2,5})\s*(?:px|pixels?)\b(?:\s*wide)?/.exec(text) ?? /\bwidth\s*(?:of|to|=|:)?\s*(\d{2,5})\b/.exec(text) ?? /\b(\d{2,5})\s*wide\b/.exec(text);
  if (pixels && !dims && Number(pixels[1]) <= MAX_SIDE) found.push({ id: "resize", params: { width: Number(pixels[1]) }, summary: `${pixels[1]} px wide`, boost: 7 });

  // PDF pages. Page requests select pages; nothing is deleted until the user saves.
  const pages = documents ? pageRange(text) : undefined;
  const pageSummary = pages ? `Page${/[-,]/.test(pages) ? "s" : ""} ${pages.replace("-", "–")} selected` : undefined;
  const pageParams = pages ? { pages } : undefined;
  if (documents && /\b(remove|delete|drop|discard|get rid|erase|reorder|move|rearrange|sort|duplicate)\b/.test(text))
    found.push({ id: "pdf-organize", params: pageParams, summary: pageSummary, boost: 8 });
  if (documents && /\b(extract|keep|pick|save|copy|take\b.*\bout|pull\b.*\bout|only)\b/.test(text) && !/\b(text|words|images?)\b/.test(text))
    found.push({ id: "pdf-extract", params: pageParams, summary: pageSummary, boost: 8 });
  if (documents && /\b(split|separate|each page|every page|individual|break)\b/.test(text) && !/\b(images?|pictures?|pngs?|jpe?gs?)\b/.test(text))
    found.push({ id: "pdf-split", boost: 8 });
  // Pages as pictures: “pdf to jpg”, “save each page as an image”, “render page 3”.
  if (
    !found.some((f) => f.id === "pdf-images") &&
    ((pdf && /\b(to|into|as)\s+(an?\s+)?(images?|pictures?|photos?|jpe?gs?|pngs?|screenshots?)\b/.test(text)) ||
      (documents && /\b(render|rasteri[sz]e|snapshot|screenshot)\b/.test(text)) ||
      (documents && /\bpages?\b/.test(text) && /\b(images?|pictures?|pngs?|jpe?gs?)\b/.test(text) && !/\b(from|of)\s+(images?|pictures?|photos?)\b/.test(text)))
  )
    found.push({ id: "pdf-images", params: pageParams, summary: pageSummary, boost: 9 });
  if (documents && !pictures && /\b(rotate|turn|landscape|portrait|sideways|upside)\b/.test(text))
    found.push({ id: "pdf-rotate", boost: 8 });
  if (pdf && !pictures && /\b(one|1|a single) pdf\b.*\b(from|out of|of)\b.*\bpdfs\b|\b(many|several|multiple|all|\d+) pdfs?\b.*\b(in|into|to|as) (one|1|a single)\b/.test(text))
    found.push({ id: "pdf-merge", boost: 16 });
  if (!pdf && !pictures && /\b(plain )?text\b.*\b(out of|from|in)\b.*\b(document|doc|word)\b/.test(text))
    found.push({ id: "document-convert", params: { format: "txt" }, summary: "To text", boost: 10 });
  if (/\b(passport|visa|id|profile) (photo|picture|image)\b.*\bsize\b|\bsize\b.*\b(passport|visa|id card) (photo|picture)\b/.test(text))
    found.push({ id: "resize", boost: 12 }, { id: "crop", boost: 11 });
  if (pdf && !pictures && /\b(join|combine|merge|append|together)\b/.test(text))
    found.push({ id: "pdf-merge", boost: 8 });
  if (/\b(documents?)\b/.test(text) && /\b(join|combine|merge|together)\b/.test(text))
    found.push({ id: "pdf-merge", boost: 7 });
  if (pdf && /\b(smaller|reduce|shrink|compress|lighter|size)\b/.test(text) && !found.some((f) => f.id === "pdf-compress"))
    found.push({ id: "pdf-compress", boost: 8 });
  if (documents && !archived && /\b(password|encrypt|lock|protect|secure)\b/.test(text) && !/\b(remove|unlock|decrypt|without|asks?|asking|prompts?|forgot|every time)\b/.test(text))
    found.push({ id: "pdf-protect", boost: 8 });
  if (/\b(mute|silent|soundless|(remove|strip|delete|without|drop|no) (the )?(audio|sound))\b/.test(text) && /\b(videos?|movies?|clips?|footage|mp4|mov|m4v)\b/.test(text))
    found.push({ id: "video-mute", boost: 10 });
  if (pdf && /\b(crop\w*|trim\w*|margins?|white ?space)\b/.test(text) && !/\b(pages?|rotate|split|extract)\b.*\b(trim|crop)/.test(text))
    found.push({ id: "pdf-crop", boost: 10 });
  if (pdf && /\b(text|words|txt)\b/.test(text) && /\b(extract|copy|get|save|pull|export|to txt|to text|into text|as text|plain)\b|\bto (txt|text)\b/.test(text) && !/\b(scan\w*|searchable|ocr|word document|docx|powerpoint)\b/.test(text))
    found.push({ id: "pdf-text", boost: 10 });
  if (/\b(ocr|searchable|recogni[sz]e (the )?(text|words)|(copy|extract|read|get|save|pull|grab) (the |all )?(text|words)|(text|words) (from|in|out of)|(photo|picture|image|scan|screenshot|jpe?g|png|heic) to (text|txt|word|docx))\b/.test(text) && (/\b(ocr|searchable|recogni[sz]e|scan\w*|photos?|pictures?|images?|screenshots?|jpe?gs?|pngs?|heics?|receipts?|handwrit\w*)\b/.test(text)) && !/\b(qr|bar ?codes?|exif|metadata|office|slides?|pptx|powerpoint|word document|epub|censor|blur|hide|cover|redact|translate|add|put|write)\b/.test(text))
    found.push({ id: "ocr", boost: 14 });
  if (documents && /\b(page ?numbers?|number (the |my |all )?pages|paginat\w*|bates)\b/.test(text) && !/\b(remove|delete|drop)\b/.test(text))
    found.push({ id: "pdf-number", boost: 10 });
  if (documents && /\b(e ?sign|sign|signature|initials)\b/.test(text)) found.push({ id: "pdf-sign", boost: 11 });
  if (pdf && /\b(highlight\w*|underline|strike ?(out|through)|annotat\w*)\b/.test(text)) found.push({ id: "pdf-sign", boost: 9 });
  if (documents && /\bfill(ing)?\b.*\bforms?\b|\bfill(ing)? (in |out )?(a |the |my )?pdfs?\b|\bflatten\b/.test(text)) found.push({ id: "pdf-fill", boost: 11 });
  if (pdf && /\b(redact\w*|black ?out|censor)\b/.test(text)) found.push({ id: "pdf-redact", boost: 11 });
  if (documents && /\b(headers?|footers?)\b/.test(text) && !/\b(remove|delete|drop)\b/.test(text)) found.push({ id: "pdf-header-footer", boost: 11 });
  if (pdf && /\b(watermark\w*|stamp\w*)\b/.test(text) && /\b(logo|image|picture|photo)\b/.test(text)) found.push({ id: "pdf-image-watermark", boost: 12 });
  if (pdf && /\b(a4|a5|a3|letter|legal|paper size|page size)\b/.test(text)) found.push({ id: "pdf-resize", boost: 9 });
  if (pdf && /\b(under|below|less than|max\w*|limit)\b.*\d\s*(kb|mb|k|m)\b/.test(text)) found.push({ id: "pdf-target-size", boost: 12 });
  if (/\b(add|put|mix|replace|overlay)\b.*\b(audio|music|song|sound|soundtrack|voice ?over)\b.*\b(to|into|on|onto|in|behind|under|over) (a |the |my )?(video|movie|clip|footage|mp4|mov)\b/.test(text)) found.push({ id: "video-add-audio", boost: 14 });
  if (/\b(remove|strip|delete|clear)\b.*\b(metadata|tags|location|gps)\b/.test(text) && /\b(videos?|audio|mp3s?|mp4s?|movs?|m4as?|songs?|recordings?)\b/.test(text)) found.push({ id: "media-strip", boost: 12 });
  if (pdf && /\b(watermark\w*|stamp\w*|draft|confidential)\b/.test(text) || documents && !pictures && /\b(watermark\w*|stamp\w*|confidential)\b/.test(text))
    found.push({ id: "pdf-watermark", boost: 10 });
  if (/\b(bar ?codes?|ean(8|13)?|upc|code ?(128|39)|data ?matrix|pdf417)\b/.test(text) && !/\bqr\b/.test(text))
    found.push({ id: /\b(read|scan|decode|from (a |the |my )?(photo|picture|image|screenshot)s?|in (a |the |my )?(photo|picture|image|screenshot)s?)\b/.test(text) ? "barcode-read" : "barcode-create", boost: 10 });
  if (/\b(subtitles?|captions?|srt|vtt)\b/.test(text) && !/\b(burn|hardcode|generate|transcribe|translate)\w*\b/.test(text))
    found.push({ id: /\b(extract|rip|pull|get|save)\b.*\bfrom\b/.test(text) ? "subtitle-extract" : /\b(add|put|embed|attach|mux|insert)\b.*\b(to|into|in)\b.*\b(video|movie|mkv|mp4|webm|clip)\b/.test(text) ? "subtitle-add" : "subtitle-convert", boost: 12 });
  if (pdf && /\b(repair\w*|fix\w*|corrupt\w*|damaged|broken|recover\w*|won ?t open|cannot open|can ?t open)\b/.test(text) && !/\b(password|unlock)\b/.test(text))
    found.push({ id: "pdf-repair", boost: 12 });
  if (/\bqr\b|\bqrcodes?\b/.test(text))
    found.push({ id: /\b(read|scan|decode|from (a |the |my )?(photo|picture|image|screenshot)s?|in (a |the |my )?(photo|picture|image|screenshot)s?)\b/.test(text) ? "qr-read" : "qr-create", boost: 10 });
  if (documents && !archived && /\b(unlock|decrypt|remove (the )?password|without (a )?password|unprotect|asks? for (a )?password|keeps? asking|password (prompt|every time)|forgot (the )?password)\b/.test(text))
    found.push({ id: "pdf-unlock", boost: 9 });
  if (documents && /\b(author|title|properties|metadata|creator|subject)\b/.test(text))
    found.push({ id: "pdf-properties", boost: 8 });

  // Images: privacy and edits written as sentences.
  if (!pdf && /\b(gps|location|geotag|exif|where (it|the photo) was taken|camera (info|details|data)|metadata)\b/.test(text))
    found.push({ id: "metadata", boost: 7 });
  if (!pdf && /\b(faces?|plates?|licen[cs]e plate|blur (out )?(someone|people|person)|pixelate|censor|anonymi[sz]e)\b/.test(text))
    found.push({ id: "redact", boost: 7 });
  if (/\b(too big|too large|too heavy|smaller|reduce (the )?size|file size|lighter)\b/.test(text) && !pdf && !found.some((f) => f.id === "compress"))
    found.push({ id: "compress", boost: 5 }, { id: "resize", boost: 4 });
  if (pictures && !documents && /\b(upside down|sideways|rotate|flip|mirror|wrong way|orientation)\b/.test(text))
    found.push({ id: "rotate", boost: 7 });
  if (/\b(get|extract|pick|find|grab|copy)\b.*\bcolou?rs?\b|\bcolou?rs?\b.*\bfrom\b|\b(hex|palette|swatch(es)?)\b/.test(text))
    found.push({ id: "palette", boost: 6 });
  if (/\bgif\b.*\bframes?\b|\bframes?\b.*\bgif\b|\banimated\b/.test(text)) found.push({ id: "animation", boost: 7 });

  // Documents, sheets, data, archives, audio and video written as sentences.
  const media = /\b(audio|sounds?|songs?|music|podcasts?|voice|recordings?|tracks?|ringtones?|mp3s?|wavs?|flacs?|m4as?)\b/.test(text);
  // “Audio clip” is sound; a clip on its own is video.
  const video = /\b(videos?|movies?|footage|films?|mp4s?|movs?|screen recordings?)\b/.test(text) || (/\bclips?\b/.test(text) && !/\b(audio|sound|voice|music)\s+clips?\b/.test(text));
  // “Cut the first 10 seconds”: trimming from the start is a setting of the convert tools.
  const lead = /\b(cut|trim|remove|skip|drop|chop|delete)\b(?:\s+off)?(?:\s+the)?\s+(?:first|opening|initial)\s+(\d+(?:\.\d+)?)\s*(seconds?|secs?|s|minutes?|mins?)\b/.exec(text);
  if (lead) {
    const start = Number(lead[2]) * (/^m/.test(lead[3]) ? 60 : 1);
    const summary = `Start at ${lead[2]} ${/^m/.test(lead[3]) ? "min" : "s"}`;
    if (video || !media) found.push({ id: "video-convert", params: { start }, summary, boost: video ? 10 : 8 });
    if (media || !video) found.push({ id: "audio-convert", params: { start }, summary, boost: media ? 10 : 8 });
  }
  if (video && /\b(sound|audio|soundtrack|music|voice)\b/.test(text) && /\b(remove|mute|silence|without|strip|delete|no|off|not? want)\b/.test(text)) {
    found.push({ id: "video-mute", boost: 12 });
  } else if ((media || video) && /\b(play|listen|watch|stream|record)\b/.test(text)) {
    notice = "Filewirl converts audio and video files; it doesn't play or record them.";
    alone = true;
  }
  else if (video && /\b(sound|audio|soundtrack|music|voice|mp3|m4a|wav)\b/.test(text))
    found.push({ id: "video-audio", boost: 9 });
  else if (video && /\bgifs?\b/.test(text)) found.push({ id: "video-convert", params: { format: "gif" }, summary: "To GIF", boost: 10 });
  else if (video && /\b(thumbnails?|stills?|frames?|screenshots?)\b/.test(text)) found.push({ id: "video-frames", boost: 10 });
  else if (video) {
    const preset = /\b(4k|2160p?)\b/.test(text) ? "2160p" : /\b1080p?\b/.test(text) ? "1080p" : /\b720p?\b/.test(text) ? "720p" : /\b(540p?)\b/.test(text) ? "540p" : /\b480p?\b/.test(text) ? "480p" : /\b(hevc|h\.?265)\b/.test(text) ? "hevc-1080p" : undefined;
    found.push({ id: "video-convert", params: preset ? { preset } : undefined, summary: preset ? `Up to ${preset}` : undefined, boost: 8 });
  }
  // A GIF is made from a video; “gif frames” goes the other way, above.
  if (!video && /^(make|create)( (a|an|animated))? gifs?$/.test(text.trim())) found.push({ id: "video-convert", params: { format: "gif" }, summary: "To GIF", boost: 12 });
  if (media && !video) {
    if (/\b(join|merge|combine|together|concatenate|stitch|glue|one after another|back to back)\b/.test(text)) found.push({ id: "audio-merge", boost: 13 });
    else found.push({ id: "audio-convert", boost: 8 });
  }
  // Splitting, joining, tags, GIF edits and archive checks.
  const cutting = !lead && /\b(split|cut|divide|chop|break)\b.*\b(parts?|pieces|segments?|chunks?|every|minutes?|seconds?)\b|\bsplit\b/.test(text);
  if (video && cutting && !/\b(audio|sound)\b/.test(text)) found.push({ id: "video-split", boost: 12 });
  if (media && !video && cutting) found.push({ id: "audio-split", boost: 12 });
  if (video && /\b(join|merge|combine|concatenate|stitch|glue|attach|together)\b/.test(text)) found.push({ id: "video-merge", boost: 12 });
  if (/\bgifs?\b/.test(text) && !video && /\b(resize|smaller|shrink|compress|optimi[sz]e|speed|faster|slower|slow)\b/.test(text)) found.push({ id: "video-gif-edit", boost: 12 });
  if (/\bid3\b|\b(mp3|song|music|audio|track)\b.*\b(tags?|artist|album)\b|\b(tags?|artist|album)\b.*\b(mp3|song|music|audio|track)\b/.test(text)) found.push({ id: "audio-tags", boost: 11 });
  if (/\b(zip|archive|7z|tar|tgz|rar)\b.*\b(damaged|corrupt(ed)?|broken|intact|integrity)\b|\b(damaged|corrupt(ed)?|broken|test|verify)\b.*\b(zip|archive|7z|tarball)\b/.test(text)) found.push({ id: "archive-test", boost: 11 });
  if (/\b(unzip|unpack|decompress|extract)\b.*\b(zip|archives?|tar|tgz|gz|zipped|7z|7zip|bz2|xz)\b|\b(open|extract|unpack)\b.*\bzip\b|\bunzip\b/.test(text)) found.push({ id: "archive-extract", boost: 9 });
  else if (/\b(zip|archive|tar|tarball)\b/.test(text) && /\b(make|create|pack|compress|put|bundle|into|together|these|files|folder)\b/.test(text)) found.push({ id: "archive-create", boost: 9 });
  if (/\brar\b/.test(text)) notice = "RAR isn't supported: its licence doesn't fit Filewirl's. Filewirl opens ZIP, 7Z, TAR, GZ, BZ2 and XZ.";
  // Password-protected archives: making one, or opening one.
  if (/\b(zip|zipped|7z|7zip|7-zip|archives?)\b/.test(text) && /\b(password|passwords|encrypt|encrypted|lock|locked|protect|protected|secure)\b/.test(text)) {
    if (/\b(open|extract|unzip|unpack|asks?|forgot|have the password|with (a|the|my) password)\b/.test(text)) found.push({ id: "archive-extract", boost: 10 });
    else found.push({ id: "archive-create", summary: "With a password", boost: 10 });
  }
  const data = /\b(json|yaml|yml|toml|xml|jsonl|config)\b/.test(text);
  if (data && /\b(readable|pretty|prettify|beautify|indent|format|formatter|minify|compact|validate|lint|check)\b/.test(text)) found.push({ id: "data-format", boost: 9 });
  const csv = /\b(csvs?|tsvs?)\b/.test(text);
  if (csv && /\b(merge|combine|join|append|stack|together)\b/.test(text)) found.push({ id: "csv-merge", boost: 9 });
  if (csv && /\b(split|chunks?|break|divide|parts|smaller files)\b/.test(text)) found.push({ id: "csv-split", boost: 9 });
  if ((csv || /\brows?\b/.test(text)) && /\b(clean|tidy|dedupe|duplicates?|duplicated|trim|whitespace|(empty|blank) (rows?|lines?))\b/.test(text)) found.push({ id: "csv-clean", boost: 9 });
  if (/\b(excel|xlsx|workbooks?|spreadsheets?|sheets)\b/.test(text) && /\b(merge|combine|join|together|one workbook)\b/.test(text)) found.push({ id: "sheet-merge", boost: 9 });
  if (/\b(word|docx|odt|markdown|rtf|text files?)\b/.test(text) && /\b(merge|combine|join|together|into one|into 1|stitch|append)\b|\b(several|many|all|multiple|\d+)\b.*\b(documents|files|docs)\b.*\b(in|into|as) (a single|one|1)\b/.test(text)) found.push({ id: "document-merge", boost: 11 });
  if (/\b(images?|pictures?|photos?|media|videos?)\b.*\b(from|out of|inside|in)\b.*\b(word|docx|pptx|powerpoint|excel|xlsx|odt|epub|presentation|document|pdf)\b/.test(text)) found.push({ id: "office-media", boost: /\b(out of|inside)\b/.test(text) ? 14 : 10 });
  if (/\b(encoding|utf ?8|utf ?16|mojibake|garbled|weird characters|strange characters|latin ?1|windows ?1252|line endings?|crlf)\b/.test(text)) found.push({ id: "text-encoding", boost: 9 });
  if (/\bbase ?64\b/.test(text)) found.push({ id: "base64", boost: 10 });
  // File utilities: names, copies, checksums and parts.
  const tabular = /\b(csvs?|tsvs?|rows?|lines?|spreadsheets?|sheets?|columns?)\b/.test(text);
  if (/\b(duplicates?|dupes?|dedupe|deduplicate|duplicated|identical copies|same (photos?|pictures?|files?))\b/.test(text) && !tabular) found.push({ id: "duplicates", boost: 9 });
  if (/\b(rename[ds]?|renaming|file ?names?|numbering)\b/.test(text) && !/\b(pdf properties|title|author)\b/.test(text)) found.push({ id: "batch-rename", boost: 9 });
  if (/\b(compare|comparing|diff|differences?|what changed)\b/.test(text) || /\b(two|2|both|these)\b.*\bfiles?\b.*\b(same|identical|differ|different|match)\b/.test(text)) found.push({ id: "file-compare", boost: 8 });
  const hashWords = /\b(checksums?|hash(es)?|sha-?\d+|md5|integrity|fingerprints?)\b/.test(text);
  const hashList = /\b(lists?|manifest|sums|sha256sums|md5sums|\.sha256|\.md5|many files|all files|folder)\b/.test(text);
  if (hashWords && hashList && /\b(verify|check|compare|validate|test)\b/.test(text)) found.push({ id: "hash-verify", boost: 9 });
  else if (hashWords && (hashList || /\b(md5|sha-?1|sha-?512)\b/.test(text))) found.push({ id: "file-hashes", boost: 8 });
  else if (hashWords) found.push({ id: "checksum", boost: 7 });
  if (/\b(split|cut|break|chop|divide)\b.*\b(large|big|huge)?\s*files?\b.*\b(parts?|pieces|chunks?|smaller)\b|\bfile into (parts|pieces|chunks)\b/.test(text) && !tabular && !PICTURES.test(text)) found.push({ id: "file-split", boost: 9 });
  if (/\b(join|reassemble|combine|merge|put)\b.*\b(parts?|pieces|chunks?|\.?00\d)\b/.test(text) && !tabular) found.push({ id: "file-join", boost: 9 });
  if (/\b(recover|restore|rebuild|rejoin|reassemble|reunite|undo|put back|get back|join|combine|merge)\b.*\b(split|cut|divided|chopped)\b/.test(text) && /\b(files?|parts?|pieces)\b/.test(text) && !tabular && !pdf && !video && !media) found.push({ id: "file-join", boost: 14 });
  if (/\b(big|large|huge|one)\b.*\bfile\b.*\b(many|several|small|smaller)\b.*\bfiles?\b|\bfile\b.*\binto (many|several|small|smaller)\b/.test(text) && !tabular && !pdf && !PICTURES.test(text)) found.push({ id: "file-split", boost: 9 });
  if (/\b(which|find|any|are there)\b.*\bfiles?\b.*\bsame\b/.test(text) && !tabular && !/\b2 files?\b/.test(text)) found.push({ id: "duplicates", boost: 10 });
  if (/\bnumber (my |the |all |these )*(files|photos|pictures|images|songs)\b|\b(files|photos|pictures|images|songs)\b.*\b(proper|better|new|different) names?\b/.test(text)) found.push({ id: "batch-rename", boost: 11 });
  if (/\b(downloads?|downloaded|copied|arrived?)\b.*\b(correct|correctly|intact|complete|undamaged|damaged|corrupt|corrupted|safe|genuine)\b/.test(text)) found.push({ id: "checksum", boost: 8 }, { id: "hash-verify", boost: 6 });
  if (/\b(crooked|tilted|slanted|skewed|not straight|straighten)\b/.test(text) && !pdf) found.push({ id: "rotate", boost: 8 });
  if (/\b(file (info|information|details)|what (kind|type) of file is|wrong extension|real (file )?type)\b/.test(text)) found.push({ id: "file-report", boost: 8 });
  if (/\b(presentations?|slide ?decks?|slideshows?|powerpoints?)\b/.test(text) && !found.some((f) => f.id === "slides-convert")) found.push({ id: "slides-convert", boost: 7 });
  if (/\b(ebooks?|e-books?|epubs?)\b/.test(text) && !found.some((f) => f.id === "ebook-convert")) found.push({ id: "ebook-convert", boost: 7 });

  if (/\b(download|save)\b.*\b(youtube|instagram|tiktok|facebook|spotify|netflix)\b|\b(youtube|tiktok|spotify)\b.*\bdownload/.test(text)) {
    notice = "Filewirl works on files already on your computer; it doesn't download from websites.";
    alone = true;
  }
  if (/\btranslate\b/.test(text) && !/\bsubtitles?\b/.test(text)) {
    notice = "Filewirl doesn't translate between languages.";
    alone = true;
  }
  // A specific planned task (“pdf to word”) explains more than its file family.
  for (const task of PLANNED_TASKS)
    if (task.test.test(text) && !(task.unless?.test(text))) {
      notice = task.notice;
      if (task.fallback) fallback.push(...task.fallback);
      break;
    }
  return { found, notice, fallback, alone };
}

/** Words that only name a file family; matching one says little about the task. */
const FAMILY_WORD = /^(pdfs?|pages?|documents?|docs?|images?|photos?)$/;
/** Words that name documents, sheets, data, archives, audio or video. */
const OTHER_FILES = /\b(docx?|docm|pptm|xlsm|word|odt|rtf|markdown|md|html?|txt|text files?|data files?|epub|e-?books?|pptx?|powerpoint|slides?|presentations?|decks?|odp|keynote|xlsx?|xlsb|ods|excel|spreadsheets?|workbooks?|sheets?|csvs?|tsvs?|json|jsonl|yaml|yml|toml|xml|config|base ?64|encoding|utf ?8|zip|zipped|unzip|archives?|tar|tgz|gz|gzip|rar|7z|audio|sounds?|songs?|music|podcasts?|voice|recordings?|tracks?|mp3s?|wavs?|flacs?|m4as?|aac|aiff|ogg|opus|alac|videos?|movies?|clips?|footage|films?|mp4s?|movs?|m4v|mkv|webm|hevc|720p|1080p|4k|rows?|columns?|documents?)\b/;
/** Words that make a request about files as files rather than their content. */
const UTILITY_WORDS = /\b(duplicates?|dupes?|identical|same files?|copies|rename[ds]?|renaming|file ?names?|compare|comparing|diff|differences?|checksums?|hash(es)?|sha-?\d*|md5|manifest|parts?|chunks?|pieces|reassemble|file info(rmation)?|extension)\b/;
const OTHER_FAMILIES = new Set<Family>(["documents", "presentations", "spreadsheets", "data", "archives", "audio", "video"]);
const GROUP_OF_TOOL: Record<string, string> = Object.fromEntries(
  ["document-convert", "document-merge", "slides-convert", "ebook-convert", "office-media", "sheet-convert", "sheet-edit", "sheet-merge", "csv-merge", "csv-split", "csv-clean", "data-convert", "data-format", "text-encoding", "base64", "archive-create", "archive-extract", "archive-convert", "audio-convert", "audio-merge", "video-convert", "video-audio"].map((id) => [id, id]),
);
const GROUP_FAMILY: Record<string, Family> = { PDF: "pdf", Utilities: "utilities", Documents: "documents", Presentations: "documents", Spreadsheets: "spreadsheets", Data: "data", Archives: "archives", Audio: "audio", Video: "video" };
const FAMILY_OF = (tool: SearchTool): Family => (tool.category as Family | undefined) ?? GROUP_FAMILY[tool.group] ?? "images";

/**
 * Ranks `tools` for a request. Most query words should match something;
 * when nothing matches well, the closest partial matches are returned with
 * low confidence and suggested families.
 */
export function searchTools<T extends SearchTool>(query: string, tools: T[], recent: string[] = [], favourites: string[] = [], selected: string[] = []): SearchOutcome<T> {
  const text = rewrite(query);
  if (!text) return { results: tools.map((tool) => ({ tool, score: 0 })), confidence: "none" };
  const entries = index(tools);
  const { found, notice, fallback, alone } = understand(text);
  if (alone) return { results: [], notice, confidence: "none" };
  // Without a word naming another file type, generic requests (“convert”,
  // “trim the edges”) mean images first, as they always have.
  const otherFiles = OTHER_FILES.test(text) || found.some((f) => !!GROUP_OF_TOOL[f.id]);
  const all = tokens(text).filter((w) => !STOP.has(w) && !/^\d+(kb|mb|k|m|px|%)?$/.test(w) && !["kb", "mb", "k", "m", "px", "x"].includes(w));
  const specific = all.filter((w) => !GENERIC.has(w));
  // Generic verbs only count when they are all the query says (“convert”).
  const words = specific.length ? specific : all;
  const pictures = PICTURES.test(text);
  const documents = DOCUMENTS.test(text);
  // A planned file family (“make video smaller”) must not list image tools.
  const plannedFamily = notice && PLANNED_WORDS.some(([p]) => p.test(text)) && !pictures && !documents;
  // A word that matches few tools says more than one that matches many
  // (“thumbnail” versus “size”), so its matches weigh a little more.
  const near = new Map(all.map((word) => [word, new Map<string, number>()]));
  const values = words.map((word) => entries.map((entry) => wordScore(word, entry, near.get(word)!)));
  const typed = normalise(query);
  const weights = values.map((row) => 1.1 - (0.25 * row.filter((v) => v > 0).length) / entries.length);
  const scored = entries.map((entry, e) => {
    let matched = 0, score = 0, titleHit = false;
    for (const [w, word] of words.entries()) {
      const value = values[w][e];
      if (value > 0) matched++;
      if (value >= 3 && !FAMILY_WORD.test(word)) titleHit = true;
      score += value * weights[w];
    }
    if (specific.length) for (const word of all) if (GENERIC.has(word)) score += wordScore(word, entry, near.get(word)!) * 0.2;
    for (const phrase of entry.phrases) if (text.includes(phrase)) { score += 3; matched = Math.max(matched, words.length); }
    const family = FAMILY_OF(entry.tool);
    // These are PDF tools; “text”, “trim” or “edges” alone mean other tools.
    if (["pdf-text", "pdf-crop", "pdf-redact", "pdf-resize", "pdf-image-watermark", "pdf-target-size"].includes(entry.tool.id) && !/\bpdfs?\b/.test(text)) score -= 3;
    // “Book a flight” is not a booklet.
    if (entry.tool.id === "pdf-sheets" && !/\b(pdfs?|pages?|sheets?|booklets?|handouts?|imposition|\d+[ -]?up|n-?up)\b/.test(text)) score -= 6;
    // Newer PDF tools share ordinary words (“size”, “image”) with image tools.
    if (["pdf-redact", "pdf-resize", "pdf-image-watermark", "pdf-target-size"].includes(entry.tool.id) && !/\bpdfs?\b/.test(text)) score -= 4;
    if (!otherFiles && OTHER_FAMILIES.has(family)) score -= pictures ? 2.5 : 1.2;
    if (pictures && !documents && family === "pdf") score -= 2.5;
    if (documents && !pictures && family === "images" && entry.tool.id !== "images-pdf") score -= 2.5;
    // General file utilities answer requests about files as files (names,
    // copies, checksums, parts); a request about a picture means an image tool.
    if (family === "utilities" && entry.tool.id !== "checksum" && (pictures || documents) && !UTILITY_WORDS.test(text)) score -= 2.5;
    // Several intents may name one tool (“page 4” and “delete”); the strongest wins.
    const intents = found.filter((f) => f.id === entry.tool.id);
    const intent = intents.sort((a, b) => b.boost - a.boost || Number(!!b.params) - Number(!!a.params))[0];
    if (intent) score += intent.boost;
    // A tool's own name, typed in full, always finds that tool first.
    if (typed === entry.name) { score += 30; titleHit = true; }
    if (fallback.includes(entry.tool.id)) score += 5 - fallback.indexOf(entry.tool.id) * 0.5;
    if (recent.includes(entry.tool.id)) score += 0.4 * (1 - recent.indexOf(entry.tool.id) / Math.max(10, recent.length));
    if (favourites.includes(entry.tool.id)) score += 0.3;
    // With files selected, tools that open them come first; others stay findable.
    const compatible = selected.length ? entry.tool.input_formats.some((f) => selected.includes(f)) : undefined;
    if (compatible === true && score > 0) score += 0.6;
    if (compatible === false && score > 0) score -= 1;
    return { entry, score, compatible, matched, intent, titleHit, fallback: fallback.includes(entry.tool.id) };
  });
  // Only a family word (“photos”, “pdf files”): show that family, ready to narrow.
  if (!words.length && !found.length && !notice) {
    const family: Family | undefined = pictures ? "images" : documents ? "pdf" : undefined;
    const members = family ? tools.filter((t) => FAMILY_OF(t) === family) : [];
    return { results: members.map((tool) => ({ tool, score: 1 })), confidence: members.length ? "low" : "none", suggestions: family ? [family] : ["images", "pdf", "utilities"] };
  }
  if (plannedFamily) return { results: [], notice, confidence: "none", suggestions: ["images", "pdf", "utilities"] };
  const enough = (s: (typeof scored)[number]) => words.length > 0 && s.matched >= Math.max(1, Math.ceil(words.length * 0.6));
  const strict = scored.filter((s) => s.score > 0 && (s.intent || s.fallback || s.titleHit || enough(s)));
  const pool = strict.length ? strict : scored.filter((s) => s.score >= 1 && s.matched >= Math.ceil(words.length / 2));
  pool.sort((a, b) => b.score - a.score || a.entry.tool.title.localeCompare(b.entry.tool.title));
  // Keep results that are plausibly what was meant; a strong first match
  // should not drag a long tail of single-word coincidences behind it.
  const best = pool[0]?.score ?? 0;
  const kept = pool.filter((s) => s.score >= Math.max(1, best * 0.3));
  const results = kept.map(({ entry, score, intent, compatible }) => ({ tool: entry.tool, score, params: intent?.params, summary: intent?.summary, compatible }));
  const top = kept[0];
  const confidence: Confidence = !top ? "none"
    : top.intent || (strict.length && top.matched === words.length && top.score >= 3) ? "high"
    : strict.length ? "medium" : "low";
  const families = [...new Set(kept.slice(0, 6).map((s) => FAMILY_OF(s.entry.tool)))];
  return {
    results,
    notice,
    confidence,
    suggestions: confidence === "low" || confidence === "none" ? (families.length ? families : ["images", "pdf", "utilities"]) : undefined,
  };
}

/** Query words worth highlighting in result titles. */
export function highlightTerms(query: string): string[] {
  const words = tokens(rewrite(query)).filter((w) => w.length >= 2 && !STOP.has(w) && !GENERIC.has(w));
  return [...new Set([...words, ...words.map(stem)])].sort((a, b) => b.length - a.length);
}
/** Splits `text` into plain and highlighted runs for the given terms (prefix matches). */
export function highlight(text: string, terms: string[]): { text: string; hit: boolean }[] {
  if (!terms.length) return [{ text, hit: false }];
  const parts: { text: string; hit: boolean }[] = [];
  for (const piece of text.split(/(\s+)/)) {
    const word = normalise(piece);
    const term = terms.find((t) => word.startsWith(t) || (t.length >= 4 && stem(word.replace(/[^a-z0-9]/g, "")) === t));
    if (term && piece.trim()) {
      const n = word.startsWith(term) ? term.length : piece.length;
      parts.push({ text: piece.slice(0, n), hit: true });
      if (n < piece.length) parts.push({ text: piece.slice(n), hit: false });
    } else parts.push({ text: piece, hit: false });
  }
  return parts;
}
