/** Families of the Files workspace: documents, spreadsheets, data, archives, audio and video. */
export type FileFamilyId = "documents" | "presentations" | "spreadsheets" | "data" | "archives" | "audio" | "video" | "utilities";

export type FileFamily = {
  id: FileFamilyId;
  /** Navigation index in tools.ts. */
  index: number;
  title: string;
  icon: string;
  /** Registry category whose tools this family lists (a tool's `categories`). */
  category: FileFamilyId;
  description: string;
  /** Extensions its chooser offers. */
  extensions: string[];
};

export const fileFamilies: FileFamily[] = [
  {
    id: "documents",
    index: 11,
    title: "Documents",
    icon: "document",
    category: "documents",
    description: "Convert and combine Word, OpenDocument, RTF, Markdown, HTML and e-books. Every tool works on copies, offline.",
    extensions: ["docx", "docm", "odt", "rtf", "md", "markdown", "txt", "text", "html", "htm", "epub", "pdf", "pptx", "pptm", "odp", "xlsx", "xlsm", "ods", "csv", "tsv"],
  },
  {
    id: "presentations",
    index: 17,
    title: "Presentations",
    icon: "slides",
    category: "presentations",
    description: "Turn PowerPoint and OpenDocument slides into PDF, Word, Markdown or text, and save the pictures and media inside them.",
    extensions: ["pptx", "pptm", "odp"],
  },
  {
    id: "spreadsheets",
    index: 12,
    title: "Spreadsheets",
    icon: "sheet",
    category: "spreadsheets",
    description: "Convert Excel and OpenDocument sheets, combine workbooks, and merge, split or clean CSV files.",
    extensions: ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv", "json", "yaml", "yml", "toml", "xml"],
  },
  {
    id: "data",
    index: 13,
    title: "Data and text",
    icon: "data",
    category: "data",
    description: "Convert JSON, YAML, TOML, XML and CSV, format or minify them, fix text encodings and work with Base64.",
    extensions: ["json", "jsonl", "ndjson", "yaml", "yml", "toml", "xml", "csv", "tsv", "txt", "text", "log", "srt", "md", "html", "b64", "base64", "*"],
  },
  {
    id: "archives",
    index: 14,
    title: "Archives",
    icon: "archive",
    category: "archives",
    description: "Create archives, browse and extract them safely, check them for damage, or repack one as another.",
    extensions: ["*"],
  },
  {
    id: "audio",
    index: 15,
    title: "Audio",
    icon: "audio",
    category: "audio",
    description: "Convert, trim, split, join, tag and fade audio. Save as WAV, FLAC, MP3, Opus, AAC and more, depending on this computer.",
    extensions: ["mp3", "m4a", "aac", "wav", "flac", "ogg", "opus", "aiff", "aif", "caf", "mp4", "mov", "m4v", "mkv", "webm"],
  },
  {
    id: "video",
    index: 16,
    title: "Video",
    icon: "video",
    category: "video",
    description: "Convert, compress, crop, trim, split and join video, make and edit GIFs, save frames or the soundtrack.",
    extensions: ["mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi"],
  },
];

/** File utilities work on any file; Verify a file keeps its own workspace (index 19). */
fileFamilies.push({
  id: "utilities",
  index: 2,
  title: "File utilities",
  icon: "utilities",
  category: "utilities",
  description: "Rename, compare, de-duplicate, split, join and fingerprint any files. Nothing is deleted.",
  extensions: ["*"],
});

/** File extensions for a tool's input formats; "*" means any file. */
export function extensionsFor(formats: string[]): string[] {
  if (formats.includes("any_regular_file")) return ["*"];
  const names: Record<string, string[]> = {
    jpeg: ["jpg", "jpeg"], tiff: ["tif", "tiff"], heic: ["heic", "heif"], aiff: ["aiff", "aif"],
    "tar.gz": ["gz", "tgz"], "tar.bz2": ["bz2"], "tar.xz": ["xz"],
    yaml: ["yaml", "yml"], jsonl: ["jsonl", "ndjson"], html: ["html", "htm"],
    md: ["md", "markdown"], txt: ["txt", "text", "log"],
  };
  return [...new Set(formats.flatMap((f) => names[f] ?? [f]))];
}

export const familyForIndex = (index: number) => fileFamilies.find((f) => f.index === index);
/** The Files workspace family that owns a category, if it is one of them. */
export const familyForCategory = (category: string) => fileFamilies.find((f) => f.category === category);
/** The family a file belongs in, from the engine's report. */
export function familyForReport(family: string): FileFamily {
  const id: FileFamilyId =
    family === "document" ? "documents"
    : family === "presentation" ? "presentations"
    : family === "spreadsheet" ? "spreadsheets"
    : family === "archive" ? "archives"
    : family === "audio" ? "audio"
    : family === "video" ? "video"
    : "data";
  return fileFamilies.find((f) => f.id === id)!;
}

/** Display labels for output formats. */
export const formatLabel = (f: string) =>
  ({
    md: "Markdown",
    txt: "Plain text",
    html: "HTML",
    docx: "Word (DOCX)",
    odt: "OpenDocument (ODT)",
    rtf: "Rich Text (RTF)",
    pdf: "PDF",
    xlsx: "Excel (XLSX)",
    csv: "CSV",
    tsv: "TSV",
    json: "JSON",
    jsonl: "JSON Lines",
    yaml: "YAML",
    toml: "TOML",
    xml: "XML",
    zip: "ZIP",
    tar: "TAR",
    "tar.gz": "TAR.GZ",
    "tar.bz2": "TAR.BZ2",
    "tar.xz": "TAR.XZ",
    "7z": "7Z (7-Zip)",
    wav: "WAV",
    flac: "FLAC",
    mp3: "MP3",
    opus: "Opus",
    m4a: "M4A (AAC)",
    alac: "Apple Lossless (M4A)",
    aac: "AAC (ADTS)",
    aiff: "AIFF",
    caf: "CAF",
    mp4: "MP4",
    mov: "MOV",
    m4v: "M4V",
    sha256: "SHA-256",
    sha512: "SHA-512",
    sha1: "SHA-1",
    md5: "MD5",
  })[f] ?? f.toUpperCase();

/** "1:02.5" or "1:02:03", in a form parseTime reads back. */
export function clockTime(seconds: number): string {
  const tenths = Math.round(seconds * 10);
  const h = Math.floor(tenths / 36000), m = Math.floor(tenths / 600) % 60, s = (tenths % 600) / 10;
  const pad = (s < 10 ? "0" : "") + (tenths % 10 ? s.toFixed(1) : s.toFixed(0));
  return h ? `${h}:${String(m).padStart(2, "0")}:${pad}` : `${m}:${pad}`;
}

/** Like `clockTime`, keeping hundredths, for a time a person set exactly. */
export function exactTime(seconds: number): string {
  const hundredths = Math.round(seconds * 100);
  if (hundredths % 10 === 0) return clockTime(seconds);
  const m = Math.floor(hundredths / 6000) % 60, h = Math.floor(hundredths / 360000), s = ((hundredths % 6000) / 100).toFixed(2).padStart(5, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** Parse "1:23", "1:02:03" or "83.5" into seconds; empty gives null. */
export function parseTime(text: string): number | null | "invalid" {
  const t = text.trim();
  if (!t) return null;
  const parts = t.split(":");
  if (parts.length > 3 || parts.some((p) => !/^\d+(\.\d+)?$/.test(p))) return "invalid";
  return parts.reduce((total, p) => total * 60 + Number(p), 0);
}

/** Image types the image tools open, for their empty screens. HEIC needs macOS's decoder. */
export const imageInputs = (heic: boolean) =>
  ["JPEG", "PNG", "WebP", "AVIF", ...(heic ? ["HEIC"] : []), "JPEG XL", "JPEG 2000", "TIFF", "BMP", "ICO", "GIF", "SVG"];

/** A saving in whole percent, worded the same wherever a size is compared.
    Never 100: some of the file is always left. */
export const percentSmaller = (saved: number) => Math.min(99, Math.round(saved * 100));
