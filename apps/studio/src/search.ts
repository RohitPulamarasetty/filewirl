/**
 * Offline tool search: everyday words, synonyms, typos, partial words and
 * format pairs map onto the tool registry. Understood requests carry settings
 * (a target format or file size) that the opened tool shows before anything
 * runs. Nothing here processes files or leaves the computer.
 */
export type SearchTool = {
  id: string;
  title: string;
  description: string;
  group: string;
  keywords: string;
  input_formats: string[];
};
export type SearchParams = {
  /** Output format for Convert images. */
  format?: string;
  /** Target file size for Compress images, in kilobytes. */
  targetKB?: number;
  /** Resize to this width in pixels. */
  width?: number;
  /** Resize by this percentage. */
  percent?: number;
};
export type SearchResult<T extends SearchTool = SearchTool> = {
  tool: T;
  score: number;
  params?: SearchParams;
  /** Short description of the settings understood from the request. */
  summary?: string;
};
export type SearchOutcome<T extends SearchTool = SearchTool> = {
  results: SearchResult<T>[];
  /** Explains a request Filewirl cannot do yet, instead of an empty list. */
  notice?: string;
};

/** Format spellings people use, mapped to registry format names. */
const FORMATS: Record<string, string> = {
  jpg: "jpeg", jpeg: "jpeg", jpe: "jpeg", jfif: "jpeg", png: "png", webp: "webp",
  tif: "tiff", tiff: "tiff", bmp: "bmp", ico: "ico", icon: "ico", favicon: "ico", gif: "gif",
  svg: "svg", pdf: "pdf", heic: "heic", heif: "heic", avif: "avif", jxl: "jxl",
  jp2: "jp2", j2k: "jp2", jpeg2000: "jp2", jpegxl: "jxl", raw: "raw", dng: "raw", cr2: "raw", nef: "raw", arw: "raw",
  mp4: "video", mov: "video", mkv: "video", webm: "video", avi: "video",
  mp3: "audio", wav: "audio", flac: "audio", aac: "audio", m4a: "audio", ogg: "audio", opus: "audio",
  docx: "document", doc: "document", odt: "document", pptx: "document", xlsx: "document", txt: "document",
  zip: "archive", rar: "archive", "7z": "archive", tar: "archive",
};
/** Formats that need a platform codec, and where Filewirl has one. */
const PLATFORM_CODEC: Record<string, { mac: boolean; notice: string }> = {
  heic: { mac: true, notice: "HEIC and HEIF photos open on macOS today. Windows and Linux support is planned." },
};
let platform = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent) ? "mac" : "other";
/** For tests: search as a given desktop platform. */
export function searchPlatform(name: "mac" | "other") {
  platform = name;
}
const platformNotice = (format?: string) => {
  const codec = format ? PLATFORM_CODEC[format] : undefined;
  return codec && !(codec.mac && platform === "mac") ? codec.notice : undefined;
};
/** Formats Filewirl opens but cannot save yet. */
const INPUT_ONLY: Record<string, string> = {
  avif: "Saving as AVIF isn't available yet. Filewirl opens AVIF files and saves them as JPG, PNG, WebP and more.",
  jxl: "Saving as JPEG XL isn't available yet. Filewirl opens JPEG XL files and saves them as JPG, PNG, WebP and more.",
  heic: "Saving as HEIC isn't available yet. Filewirl opens HEIC photos and saves them as JPG, PNG, WebP and more.",
  jp2: "Saving as JPEG 2000 isn't available yet. Filewirl opens JPEG 2000 files and saves them as JPG, PNG, WebP and more.",
};
const OUTPUTS = new Set(["jpeg", "png", "webp", "tiff", "bmp", "ico", "gif"]);
const LABEL: Record<string, string> = { jpeg: "JPG", png: "PNG", webp: "WebP", tiff: "TIFF", bmp: "BMP", ico: "ICO", gif: "GIF", svg: "SVG", pdf: "PDF", heic: "HEIC", avif: "AVIF", jxl: "JPEG XL", jp2: "JPEG 2000", raw: "camera RAW" };
const PLANNED: Record<string, string> = {
  raw: "Camera RAW files aren't supported yet.",
  video: "Video tools are planned. Filewirl handles images and PDFs today.",
  audio: "Audio tools are planned. Filewirl handles images and PDFs today.",
  document: "Office and text documents are planned. Filewirl handles images and PDFs today.",
  archive: "Archive tools are planned. Filewirl handles images and PDFs today.",
};

/** Everyday words and their registry meaning; several words can share one tool. */
const SYNONYMS: Record<string, string[]> = {
  convert: ["change", "save as", "export", "transform", "switch", "turn into", "format"],
  compress: ["smaller", "reduce", "shrink", "optimise", "optimize", "lighter", "minify", "squeeze", "compact", "kb", "mb", "size"],
  resize: ["smaller", "small", "bigger", "larger", "enlarge", "scale", "dimensions", "width", "height", "pixels", "downscale", "upscale"],
  crop: ["cut", "trim", "cutout"],
  rotate: ["turn", "mirror", "flip", "upside", "sideways", "straighten"],
  adjust: ["brightness", "contrast", "saturation", "exposure", "grayscale", "greyscale", "black and white", "colour", "color", "edit", "enhance", "filter"],
  watermark: ["logo", "stamp", "copyright", "brand", "overlay", "signature"],
  canvas: ["border", "padding", "frame", "margin", "background", "extend"],
  metadata: ["exif", "gps", "location", "camera", "private", "privacy", "information", "info", "geotag", "details", "strip"],
  redact: ["blur", "pixelate", "censor", "hide", "anonymise", "anonymize", "mosaic", "face", "faces", "plate", "black out", "mask", "conceal"],
  palette: ["colours", "colors", "hex", "swatch", "dominant", "scheme", "eyedropper"],
  icons: ["favicon", "ico", "app icon", "icon"],
  combine: ["join", "merge", "stitch", "collage", "grid", "side by side", "together", "montage", "contact sheet", "tile", "stack", "panorama", "append"],
  split: ["cut", "slice", "divide", "tiles", "pieces", "chop", "instagram grid", "carousel", "cut into", "split image", "split photo", "squares"],
  "images-pdf": ["photos to pdf", "images to pdf", "jpg to pdf", "png to pdf", "scan", "document from images", "print"],
  animation: ["frames", "frame", "animated", "gif frames", "extract frames", "stills"],
  "pdf-organize": ["reorder", "rearrange", "organise", "organize", "sort pages", "delete pages", "remove pages", "move pages", "arrange"],
  "pdf-merge": ["combine pdf", "join pdf", "merge pdf", "append pdf"],
  "pdf-split": ["separate", "divide", "break", "split"],
  "pdf-extract": ["extract", "pick pages", "select pages", "save pages"],
  "pdf-rotate": ["rotate pdf", "turn pages", "landscape", "portrait"],
  "pdf-compress": ["smaller pdf", "reduce pdf", "compress pdf", "shrink pdf"],
  "pdf-properties": ["title", "author", "properties", "pdf metadata"],
  "pdf-protect": ["password", "encrypt", "lock", "secure", "protect"],
  "pdf-unlock": ["unlock", "decrypt", "remove password", "open protected"],
  checksum: ["hash", "sha256", "sha", "verify", "integrity", "checksum", "fingerprint"],
};
const STOP = new Set(["a", "an", "the", "my", "me", "i", "want", "need", "please", "how", "do", "can", "to", "into", "in", "of", "for", "from", "with", "and", "on", "it", "this", "these", "make", "file", "files", "some", "all", "is", "be", "so", "that", "too", "way", "photo", "photos", "image", "images", "picture", "pictures", "pic", "pics"]);

const normalise = (text: string) => text.toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "").replace(/[’']/g, "");
const tokens = (text: string) => normalise(text).split(/[^a-z0-9]+/).filter(Boolean);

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

type Entry<T> = { tool: T; title: Set<string>; words: Set<string>; phrases: string[] };
const cache = new WeakMap<object, Entry<SearchTool>[]>();
function index<T extends SearchTool>(tools: T[]): Entry<T>[] {
  const known = cache.get(tools);
  if (known) return known as Entry<T>[];
  const entries = tools.map((tool) => {
    const synonyms = SYNONYMS[tool.id] ?? [];
    // Multi-word synonyms match as phrases only, so “smaller pdf” does not make
    // every request with “smaller” look like a PDF task.
    const words = new Set([...tokens(`${tool.title} ${tool.description} ${tool.keywords} ${tool.id} ${tool.group} ${tool.input_formats.join(" ")}`), ...synonyms.filter((s) => !s.includes(" ")).flatMap(tokens)]);
    return { tool, title: new Set(tokens(tool.title)), words, phrases: synonyms.filter((s) => s.includes(" ")).map(normalise) };
  });
  cache.set(tools, entries);
  return entries;
}

/** How well one query word matches a tool: exact, prefix or a small typo. */
function wordScore(word: string, entry: Entry<SearchTool>): number {
  if (entry.title.has(word)) return 3;
  if (entry.words.has(word)) return 2;
  if (word.length >= 3) {
    for (const known of entry.title) if (known.startsWith(word)) return 2;
    for (const known of entry.words) if (known.startsWith(word)) return 1.4;
  }
  if (word.length >= 4) {
    const limit = word.length >= 6 ? 2 : 1;
    let best = 0;
    for (const known of entry.words) {
      if (Math.abs(known.length - word.length) > limit) continue;
      const d = distance(word, known, limit);
      if (d <= limit) best = Math.max(best, entry.title.has(known) ? 2 : 1.2) - (d - 1) * 0.3;
    }
    return best;
  }
  return 0;
}

/** Settings and tool implied by phrases such as “HEIC to JPG” or “under 100 KB”. */
function understand(query: string) {
  const text = normalise(query);
  const found: { id: string; params?: SearchParams; summary?: string; boost: number }[] = [];
  let notice: string | undefined;
  const size = /(?:under|below|less than|smaller than|at most|max(?:imum)?|within|up to|<|to|no more than)\s*(\d+(?:\.\d+)?)\s*(kb|k|mb|m)\b/.exec(text) ?? /\b(\d+(?:\.\d+)?)\s*(kb|mb)\b/.exec(text);
  if (size) {
    const kb = Math.round(Number(size[1]) * (size[2].startsWith("m") ? 1000 : 1));
    if (kb > 0 && kb <= 1_000_000) {
      const pdf = /\bpdf\b/.test(text);
      found.push(pdf ? { id: "pdf-compress", boost: 6 } : { id: "compress", params: { targetKB: kb }, summary: `Target ${kb >= 1000 ? `${kb / 1000} MB` : `${kb} KB`}`, boost: 8 });
    }
  }
  const pair = /\b([a-z0-9]+)\s*(?:to|into|2|->|→|as)\s*([a-z0-9]+)\b/.exec(text);
  const from = pair ? FORMATS[pair[1]] : undefined, to = pair ? FORMATS[pair[2]] : undefined;
  if (pair && to) {
    const source = from ?? (["photo", "photos", "image", "images", "picture", "pictures", "pics", "scan", "scans"].includes(pair[1]) ? "image" : undefined);
    if (from && PLANNED[from]) notice = PLANNED[from];
    else if (platformNotice(from)) notice = platformNotice(from);
    else if (PLANNED[to]) notice = PLANNED[to];
    else if (INPUT_ONLY[to]) notice = INPUT_ONLY[to];
    else if (source === "pdf" && to !== "pdf") notice = "Turning PDF pages into images is planned. Filewirl can preview PDF pages today.";
    else if (to === "pdf" && source && source !== "pdf") found.push({ id: "images-pdf", summary: from ? `${LABEL[from]} pages` : undefined, boost: 9 });
    else if (OUTPUTS.has(to) && source) {
      found.push({ id: "convert", params: { format: to }, summary: `To ${LABEL[to]}`, boost: 9 });
      if (to === "ico") found.push({ id: "icons", boost: 7 });
    }
  } else {
    const named = tokens(text).map((w) => FORMATS[w]).find((f) => f && (PLANNED[f] || platformNotice(f)));
    if (named) notice = PLANNED[named] ?? platformNotice(named);
  }
  const scale = /\b(\d{1,3})\s*%/.exec(text);
  if (scale && Number(scale[1]) > 0 && !size) found.push({ id: "resize", params: { percent: Number(scale[1]) }, summary: `${scale[1]}% size`, boost: 7 });
  const pixels = /\b(\d{2,5})\s*(?:px|pixels?)\b(?:\s*wide)?/.exec(text) ?? /\bwidth\s*(?:of\s*)?(\d{2,5})\b/.exec(text);
  if (pixels && Number(pixels[1]) <= 16384) found.push({ id: "resize", params: { width: Number(pixels[1]) }, summary: `${pixels[1]} px wide`, boost: 7 });
  // Page requests open the organiser; nothing is deleted until the user saves.
  if (/\bpages?\b/.test(text) && /\b(remove|delete|drop|reorder|move)\b/.test(text)) found.push({ id: "pdf-organize", boost: 8 });
  if (/\bpages?\b/.test(text) && /\b(extract|keep|pick|save)\b/.test(text)) found.push({ id: "pdf-extract", boost: 8 });
  if (/transparent|remove (the )?background|background remov|cut ?out/.test(text) && !/canvas|border/.test(text))
    notice ??= "Background removal is planned. Canvas and borders can add a transparent canvas today.";
  return { found, notice };
}

/**
 * Ranks `tools` for a request. Every query word should match something;
 * when nothing matches strictly, the closest partial matches are returned.
 */
export function searchTools<T extends SearchTool>(query: string, tools: T[], recent: string[] = []): SearchOutcome<T> {
  const text = normalise(query).trim();
  if (!text) return { results: tools.map((tool) => ({ tool, score: 0 })) };
  const entries = index(tools);
  const { found, notice } = understand(text);
  const words = tokens(text).filter((w) => !STOP.has(w) && !/^\d+(kb|mb|k|m|px|%)?$/.test(w));
  // Words about pictures or documents steer between the image and PDF families.
  const pictures = /\b(photos?|images?|pictures?|pics?|jpe?g|png|webp|gif|tiff?|bmp|svg|selfies?|screenshots?)\b/.test(text);
  const documents = /\b(pdfs?|pages?|documents?)\b/.test(text);
  const scored = entries.map((entry) => {
    let matched = 0, score = 0;
    for (const word of words) {
      const value = wordScore(word, entry);
      if (value > 0) matched++;
      score += value;
    }
    for (const phrase of entry.phrases) if (text.includes(phrase)) { score += 3; matched = Math.max(matched, words.length); }
    const pdfTool = entry.tool.id.startsWith("pdf-");
    if (pictures && !documents && pdfTool) score -= 2.5;
    if (documents && !pictures && !pdfTool && entry.tool.id !== "images-pdf" && entry.tool.group !== "Utilities") score -= 2.5;
    const intent = found.find((f) => f.id === entry.tool.id);
    if (intent) score += intent.boost;
    if (recent.includes(entry.tool.id)) score += 0.4 * (1 - recent.indexOf(entry.tool.id) / Math.max(10, recent.length));
    return { entry, score, matched, intent };
  });
  const strict = scored.filter((s) => s.score > 0 && (s.intent || (words.length > 0 && s.matched === words.length)));
  const pool = strict.length ? strict : scored.filter((s) => s.score >= 1 && s.matched >= Math.ceil(words.length / 2));
  const results = pool
    .sort((a, b) => b.score - a.score || a.entry.tool.title.localeCompare(b.entry.tool.title))
    .map(({ entry, score, intent }) => ({ tool: entry.tool, score, params: intent?.params, summary: intent?.summary }));
  return { results, notice };
}
