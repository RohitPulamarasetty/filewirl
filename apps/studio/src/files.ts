/** Families of the Files workspace: documents, spreadsheets, data, archives, audio and video. */
export type FileFamilyId = "documents" | "spreadsheets" | "data" | "archives" | "audio" | "video";

export type FileFamily = {
  id: FileFamilyId;
  /** Navigation index in tools.ts. */
  index: number;
  title: string;
  icon: string;
  /** Registry groups whose tools this family lists. */
  groups: string[];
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
    groups: ["Documents", "Presentations"],
    description: "Convert and combine Word, OpenDocument, RTF, Markdown, HTML, e-books and slides. Every tool works on copies, offline.",
    extensions: ["docx", "docm", "odt", "rtf", "md", "markdown", "txt", "text", "html", "htm", "epub", "pptx", "pptm", "odp", "xlsx", "xlsm", "ods", "csv", "tsv"],
  },
  {
    id: "spreadsheets",
    index: 12,
    title: "Spreadsheets",
    icon: "sheet",
    groups: ["Spreadsheets"],
    description: "Convert Excel and OpenDocument sheets, combine workbooks, and merge, split or clean CSV files.",
    extensions: ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv", "json", "yaml", "yml", "toml", "xml"],
  },
  {
    id: "data",
    index: 13,
    title: "Data and text",
    icon: "data",
    groups: ["Data"],
    description: "Convert JSON, YAML, TOML, XML and CSV, format or minify them, fix text encodings and work with Base64.",
    extensions: ["json", "jsonl", "ndjson", "yaml", "yml", "toml", "xml", "csv", "tsv", "txt", "text", "log", "srt", "md", "html", "b64", "base64", "*"],
  },
  {
    id: "archives",
    index: 14,
    title: "Archives",
    icon: "archive",
    groups: ["Archives"],
    description: "Create ZIP, TAR and TAR.GZ archives, extract them safely, or repack one as another.",
    extensions: ["*"],
  },
  {
    id: "audio",
    index: 15,
    title: "Audio",
    icon: "audio",
    groups: ["Audio"],
    description: "Convert, trim, join, normalise and fade audio. Decoding is built in; FLAC, AAC, ALAC, AIFF and CAF use the encoders built into macOS.",
    extensions: ["mp3", "m4a", "aac", "wav", "flac", "ogg", "aiff", "aif", "caf", "mp4", "mov", "m4v", "mkv", "webm"],
  },
  {
    id: "video",
    index: 16,
    title: "Video",
    icon: "video",
    groups: ["Video"],
    description: "Re-encode, resize, compress and trim MP4 and MOV video with the video engine built into macOS, or save a video's soundtrack.",
    extensions: ["mp4", "mov", "m4v", "3gp", "mkv", "webm"],
  },
];

export const familyForIndex = (index: number) => fileFamilies.find((f) => f.index === index);
export const familyForGroup = (group: string) => fileFamilies.find((f) => f.groups.includes(group));
/** The family a file belongs in, from the engine's report. */
export function familyForReport(family: string): FileFamily {
  const id: FileFamilyId =
    family === "document" || family === "presentation" ? "documents"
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
    wav: "WAV",
    flac: "FLAC",
    m4a: "M4A (AAC)",
    alac: "Apple Lossless (M4A)",
    aac: "AAC (ADTS)",
    aiff: "AIFF",
    caf: "CAF",
    mp4: "MP4",
    mov: "MOV",
    m4v: "M4V",
  })[f] ?? f.toUpperCase();

/** Parse "1:23", "1:02:03" or "83.5" into seconds; empty gives null. */
export function parseTime(text: string): number | null | "invalid" {
  const t = text.trim();
  if (!t) return null;
  const parts = t.split(":");
  if (parts.length > 3 || parts.some((p) => !/^\d+(\.\d+)?$/.test(p))) return "invalid";
  return parts.reduce((total, p) => total * 60 + Number(p), 0);
}
