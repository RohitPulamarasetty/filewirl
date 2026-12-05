/**
 * Offline tool search. Everyday wording, synonyms, typos, plurals, partial
 * words, format pairs, sizes, dimensions, grids and page ranges map onto the
 * tool registry. Understood requests carry settings that the opened tool shows
 * for review; nothing here runs an operation, and nothing leaves the computer.
 *
 * The approach is deliberately deterministic: normalise → rewrite known
 * phrases → recognise intents with their parameters → score every tool by
 * weighted word matches → prune weak results. Requests for work Filewirl does
 * not do yet get an honest notice instead of a misleading list.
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
export type Family = "images" | "pdf" | "utilities";

/** Format spellings people use, mapped to registry format names. */
const FORMATS: Record<string, string> = {
  jpg: "jpeg", jpeg: "jpeg", jpe: "jpeg", jfif: "jpeg", png: "png", webp: "webp",
  tif: "tiff", tiff: "tiff", bmp: "bmp", bitmap: "bmp", ico: "ico", icon: "ico", favicon: "ico", gif: "gif",
  svg: "svg", pdf: "pdf", heic: "heic", heif: "heic", iphone: "heic", avif: "avif", jxl: "jxl",
  jp2: "jp2", j2k: "jp2", jpeg2000: "jp2", jpegxl: "jxl", raw: "raw", dng: "raw", cr2: "raw", cr3: "raw", nef: "raw", arw: "raw", orf: "raw", raf: "raw", rw2: "raw", psd: "psd",
  mp4: "video", mov: "video", mkv: "video", webm: "video", avi: "video", wmv: "video", mpeg: "video", mpg: "video", m4v: "video",
  mp3: "audio", wav: "audio", flac: "audio", aac: "audio", m4a: "audio", ogg: "audio", opus: "audio", aiff: "audio", wma: "audio",
  docx: "document", doc: "document", odt: "document", rtf: "document", txt: "document", word: "document", epub: "document", markdown: "document", md: "document",
  pptx: "document", ppt: "document", odp: "document", powerpoint: "document", xlsx: "document", xls: "document", ods: "document", excel: "document",
  zip: "archive", rar: "archive", "7z": "archive", tar: "archive", gz: "archive", gzip: "archive",
  json: "data", csv: "data", tsv: "data", xml: "data", yaml: "data", yml: "data", toml: "data",
};
/** A format word, allowing plurals such as “jpgs” or “pngs”. */
const format = (word: string): string | undefined => FORMATS[word] ?? (word.length > 3 && word.endsWith("s") ? FORMATS[word.slice(0, -1)] : undefined);
/** Formats that need a platform codec, and where Filewirl has one. */
const PLATFORM_CODEC: Record<string, { mac: boolean; notice: string }> = {
  heic: { mac: true, notice: "HEIC and HEIF photos open and save on macOS today. Windows and Linux support is planned." },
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
  jp2: "Saving as JPEG 2000 isn't available yet. Filewirl opens JPEG 2000 files and saves them as JPG, PNG, WebP and more.",
};
const OUTPUTS = new Set(["jpeg", "png", "webp", "avif", "jxl", "heic", "tiff", "bmp", "ico", "gif"]);
const LABEL: Record<string, string> = { jpeg: "JPG", png: "PNG", webp: "WebP", tiff: "TIFF", bmp: "BMP", ico: "ICO", gif: "GIF", svg: "SVG", pdf: "PDF", heic: "HEIC", avif: "AVIF", jxl: "JPEG XL", jp2: "JPEG 2000", raw: "camera RAW" };
const TODAY = "Filewirl handles images, PDFs and file checksums today.";
const PLANNED: Record<string, string> = {
  raw: "Camera RAW files aren't supported yet.",
  psd: "Photoshop files aren't supported yet.",
  video: `Video tools are planned. ${TODAY}`,
  audio: `Audio tools are planned. ${TODAY}`,
  document: `Office and text documents are planned. ${TODAY}`,
  archive: `Archive tools are planned. ${TODAY}`,
  data: `Data tools such as JSON, CSV and XML are planned. ${TODAY}`,
};
/** Words that name a file family Filewirl does not process yet. */
const PLANNED_WORDS: [RegExp, string][] = [
  [/\b(audio|sounds?|songs?|music|podcasts?|voice|soundtrack|ringtone)\b/, "audio"],
  [/\b(videos?|movies?|clips?|footage|720p|1080p|2160p|4k video|youtube)\b/, "video"],
  [/\b(spreadsheets?|presentations?|slide ?decks?|slideshows?|word documents?|ebooks?)\b/, "document"],
  [/\b(zip|unzip|archives?|zipped|rar|7z|tarball|extract archive)\b/, "archive"],
  [/\b(json|csv|xml|yaml|toml|base64|tsv)\b/, "data"],
];
/** Requests for capabilities that are planned, with the closest tool today. */
const PLANNED_TASKS: { test: RegExp; notice: string; fallback?: string[]; unless?: RegExp }[] = [
  { test: /\b(ocr|extract (the )?(text|words)|read (the )?(text|words)|(text|words) from|copy text|searchable|recogni[sz]e text)\b/, notice: "Reading text from images and scans (OCR) is planned." },
  { test: /\b(qr|barcodes?)\b/, notice: "QR code and barcode tools are planned." },
  { test: /\b(upscale|upscaling|super resolution|increase\b.*\bresolution|(higher|more|better) resolution|unblur|deblur|restore)\b/, notice: "AI upscaling and restoration are planned. Enhance images can sharpen, and Resize can enlarge, today.", fallback: ["resize", "enhance"] },
  { test: /transparent|remove (the )?(white )?background|background remov|cut ?out (the )?(person|subject|background)|erase background|no background/, notice: "Background removal is planned. Canvas and borders can add a transparent canvas today.", fallback: ["canvas"], unless: /canvas|border/ },
  { test: /\bmemes?\b/, notice: "Meme captions are planned. Watermark images can add text today.", fallback: ["watermark"] },
  { test: /\b(sign|signature|e ?sign)\b.*\b(pdf|document|contract|form)s?\b|\b(pdf|document)s?\b.*\b(sign|signature)\b/, notice: "Signing PDFs is planned." },
  { test: /\b(pdf|document)s?\b.*\b(to|into|as)\s+(word|docx|excel|xlsx|powerpoint|pptx|text|txt|markdown|md)\b/, notice: "Converting PDFs to text and Office files is planned." },
  { test: /\b(duplicates?|dedupe|deduplicate)\b/, notice: "Finding duplicate files is planned. Verify a file can compare checksums today.", fallback: ["checksum"] },
  { test: /\b(rename|renaming)\b/, notice: "Batch renaming is planned. Image exports can name copies with a template today.", fallback: ["convert"] },
  { test: /\b(watermark|stamp|page numbers?|add text|annotate|fill (in )?form|edit|change (the )?(text|words|wording))\b.*\bpdfs?\b|\bpdfs?\b.*\b(watermark|stamp|page numbers?|add text|annotate|fill (in )?form|edit)\b/, notice: "Editing PDF content is planned. Filewirl arranges, compresses and protects PDFs today." },
  { test: /\b(redact|black out|blackout|censor)\b.*\bpdfs?\b|\bpdfs?\b.*\b(redact|black out|blackout)\b/, notice: "Permanent PDF redaction is planned." },
];

/** Everyday words and their registry meaning; several words can share one tool. */
const SYNONYMS: Record<string, string[]> = {
  convert: ["change", "save as", "export", "type", "extension", "file type", "transform", "switch", "turn into", "format", "converter", "jpg", "jpeg", "png", "webp"],
  compress: ["squash", "slow", "slowly", "loading", "page speed", "smaller", "reduce", "shrink", "optimise", "optimize", "lighter", "minify", "squeeze", "compact", "kb", "mb", "big", "heavy", "weight", "tinypng", "file size", "reduce size", "smaller size", "size limit", "photo size", "image size", "email", "upload", "whatsapp", "web", "website", "attachment"],
  resize: ["downsize", "upsize", "same size", "uniform", "smaller", "small", "bigger", "larger", "enlarge", "scale", "dimensions", "width", "height", "pixels", "downscale", "upscale", "resolution", "shrink", "thumbnail", "px"],
  crop: ["bars", "black bars", "remove border", "remove borders", "zoom in", "cut", "trim", "cutout", "aspect", "square", "frame"],
  rotate: ["turn", "mirror", "flip", "upside", "sideways", "straighten", "orientation", "degrees", "down"],
  adjust: ["desaturate", "saturate", "dark", "dim", "bright", "sepia", "tone", "warm", "cool", "too dark", "too bright", "brightness", "contrast", "saturation", "exposure", "grayscale", "greyscale", "black and white", "monochrome", "colour", "color", "edit", "enhance", "filter", "brighter", "darker", "vivid", "editor"],
  enhance: ["sharpen", "sharper", "sharp", "crisp", "crisper", "clearer", "clarity", "blurry", "soft", "out of focus", "grain", "grainy", "noise", "noisy", "denoise", "speckles", "night", "low light", "dull", "flat", "washed out", "auto fix", "auto enhance", "enhance", "improve", "better quality", "fix photo", "levels", "auto levels"],
  watermark: ["name", "corner", "credit", "my name", "logo", "stamp", "copyright", "brand", "overlay", "caption", "text on"],
  canvas: ["border", "padding", "frame", "margin", "background", "extend", "letterbox", "pad"],
  metadata: ["exif", "gps", "location", "camera", "private", "privacy", "information", "info", "geotag", "details", "strip", "taken", "date", "when taken", "date taken", "where taken"],
  redact: ["blur", "pixelate", "censor", "hide", "anonymise", "anonymize", "mosaic", "face", "faces", "plate", "black out", "mask", "conceal", "someone", "person", "people"],
  palette: ["colours", "colors", "hex", "swatch", "dominant", "scheme", "eyedropper", "picker"],
  icons: ["favicon", "ico", "app icon", "icon", "website icon"],
  combine: ["join", "merge", "stitch", "collage", "grid", "side by side", "together", "montage", "contact sheet", "tile", "stack", "panorama", "append", "vertically", "horizontally", "sprite", "sprite sheet", "one image"],
  split: ["in half", "halves", "panorama", "slides", "cut", "slice", "divide", "tiles", "pieces", "chop", "instagram grid", "carousel", "cut into", "split image", "split photo", "squares", "parts"],
  "images-pdf": ["photos to pdf", "images to pdf", "jpg to pdf", "png to pdf", "scan", "scans", "document from images", "print", "one pdf"],
  animation: ["frames", "frame", "animated", "gif frames", "extract frames", "stills"],
  "pdf-organize": ["order", "wrong order", "sequence", "first page", "last page", "front", "reorder", "rearrange", "organise", "organize", "sort pages", "delete pages", "remove pages", "move pages", "arrange", "delete", "remove", "duplicate"],
  "pdf-merge": ["to the end of", "end of another", "add pdf", "attach", "combine pdf", "join pdf", "merge pdf", "append pdf", "join", "combine", "together"],
  "pdf-split": ["separate", "divide", "break", "split", "each page", "every page"],
  "pdf-images": ["pdf to jpg", "pdf to png", "pdf to image", "page images", "pages as images", "render", "rasterise", "rasterize", "export pages"],
  "pdf-extract": ["extract", "pick pages", "select pages", "save pages", "keep"],
  "pdf-rotate": ["rotate pdf", "turn pages", "landscape", "portrait", "turn", "flip"],
  "pdf-compress": ["large", "big", "too large", "too big", "email", "heavy", "upload", "smaller pdf", "reduce pdf", "compress pdf", "shrink pdf", "smaller", "shrink", "reduce"],
  "pdf-properties": ["title", "author", "properties", "pdf metadata", "creator", "producer"],
  "pdf-protect": ["password", "encrypt", "lock", "secure", "protect", "restrict"],
  "pdf-unlock": ["asks for password", "without password", "password every time", "password prompt", "unlock", "decrypt", "remove password", "open protected", "unprotect", "unsecure"],
  checksum: ["identical", "same file", "match", "matches", "equal", "tampered", "corrupt", "corrupted", "hash", "sha256", "sha", "verify", "integrity", "checksum", "fingerprint", "md5", "compare"],
};
const STOP = new Set(["a", "an", "the", "my", "me", "i", "want", "need", "please", "how", "do", "can", "to", "into", "in", "of", "for", "from", "with", "and", "on", "it", "its", "this", "these", "those", "some", "all", "is", "are", "be", "so", "that", "too", "way", "just", "you", "your", "would", "like", "help", "should", "could", "there", "any", "every", "each", "one", "up", "at", "by", "as", "or", "very", "really", "our", "we", "us", "them", "they", "what", "which", "let", "lets", "im", "ive", "dont", "doesnt", "will", "via", "using", "use", "app", "tool", "tools", "online", "free", "quick", "quickly", "easy", "easily", "fast", "best", "good", "only", "number", "no", "was", "were", "been", "has", "have", "had", "when", "see", "show", "know", "if", "then", "than", "got", "does", "did", "batch", "bulk", "multiple", "several", "many", "lots",
  "photo", "photos", "image", "images", "picture", "pictures", "pic", "pics", "file", "files", "selfie", "selfies", "screenshot", "screenshots"]);
/** Verbs that say little on their own; they count only when nothing else matches. */
const GENERIC = new Set(["make", "change", "convert", "turn", "get", "create", "new", "put", "save", "open", "edit", "do", "fix", "add", "set", "give"]);
const NUMBERS: Record<string, string> = { two: "2", three: "3", four: "4", five: "5", six: "6", seven: "7", eight: "8", nine: "9", ten: "10", twelve: "12", sixteen: "16", twenty: "20" };

const normalise = (text: string) =>
  text.toLowerCase().normalize("NFKD").replace(/[̀-ͯ]/g, "").replace(/[’']/g, "").replace(/×/g, "x");
/** Joins names and units written in several words so later rules see one token. */
function rewrite(text: string) {
  return normalise(text)
    .replace(/\bjpe?g\s*xl\b/g, "jpegxl")
    .replace(/\bjpe?g\s*2000\b/g, "jpeg2000")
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

type Entry<T> = { tool: T; title: Set<string>; words: Set<string>; phrases: string[]; sounds: [string, string][] };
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
    return { tool, title, words, phrases: synonyms.filter((s) => s.includes(" ")).map(normalise), sounds: [...words].map((w): [string, string] => [w, fold(w)]) };
  });
  cache.set(tools, entries);
  return entries;
}

/** How well one query word matches a tool: exact, prefix or a small typo. */
function wordScore(word: string, entry: Entry<SearchTool>): number {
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
      const d = distance(sound, folded, limit);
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
  const pictures = PICTURES.test(text), documents = DOCUMENTS.test(text);
  const pdf = /\bpdfs?\b/.test(text);

  // File size targets: “under 100 KB”, “less than 1 MB”, “compress to 200kb”.
  const size = /(?:under|below|less than|smaller than|at most|max(?:imum)?|within|up to|<|to|no more than|around|about)\s*(\d+(?:\.\d+)?)\s*(kb|k|mb|m)\b/.exec(text) ?? /\b(\d+(?:\.\d+)?)\s*(kb|mb|k)\b/.exec(text);
  if (size) {
    const kb = Math.round(Number(size[1]) * (size[2].startsWith("m") ? 1000 : 1));
    if (kb > 0 && kb <= 1_000_000)
      found.push(pdf ? { id: "pdf-compress", boost: 8 } : { id: "compress", params: { targetKB: kb }, summary: `Target ${kbLabel(kb)}`, boost: 8 });
  }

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
  if (to) {
    const source = from ?? (/^(photos?|images?|pictures?|pics?|scans?|screenshots?|graphics?|logos?|selfies?|it|them|this|file|files)$/.test((pair?.[1] ?? "it")) ? "image" : undefined);
    if (from && PLANNED[from]) notice = PLANNED[from];
    else if (platformNotice(from)) notice = platformNotice(from);
    else if (PLANNED[to]) notice = PLANNED[to];
    else if (platformNotice(to)) notice = platformNotice(to);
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
    else if (platformNotice(from)) notice = platformNotice(from);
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
  if (pixels && !dims && Number(pixels[1]) <= 16384) found.push({ id: "resize", params: { width: Number(pixels[1]) }, summary: `${pixels[1]} px wide`, boost: 7 });

  // PDF pages. Page requests select pages; nothing is deleted until the user saves.
  const pages = documents ? pageRange(text) : undefined;
  const pageSummary = pages ? `Page${/[-,]/.test(pages) ? "s" : ""} ${pages.replace("-", "–")} selected` : undefined;
  const pageParams = pages ? { pages } : undefined;
  if (documents && /\b(remove|delete|drop|discard|get rid|erase|reorder|move|rearrange|sort|duplicate)\b/.test(text))
    found.push({ id: "pdf-organize", params: pageParams, summary: pageSummary, boost: 8 });
  if (documents && /\b(extract|keep|pick|save|copy|take out|pull out|only)\b/.test(text) && !/\b(text|words|images?)\b/.test(text))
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
  if (pdf && !pictures && /\b(join|combine|merge|append|together)\b/.test(text))
    found.push({ id: "pdf-merge", boost: 8 });
  if (/\b(documents?)\b/.test(text) && /\b(join|combine|merge|together)\b/.test(text))
    found.push({ id: "pdf-merge", boost: 7 });
  if (pdf && /\b(smaller|reduce|shrink|compress|lighter|size)\b/.test(text) && !found.some((f) => f.id === "pdf-compress"))
    found.push({ id: "pdf-compress", boost: 8 });
  if (documents && /\b(password|encrypt|lock|protect|secure)\b/.test(text) && !/\b(remove|unlock|decrypt|without|asks?|asking|prompts?|forgot|every time)\b/.test(text))
    found.push({ id: "pdf-protect", boost: 8 });
  if (documents && /\b(unlock|decrypt|remove (the )?password|without (a )?password|unprotect|asks? for (a )?password|keeps? asking|password (prompt|every time)|forgot (the )?password)\b/.test(text))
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

  // A specific planned task (“pdf to word”) explains more than its file family.
  for (const task of PLANNED_TASKS)
    if (task.test.test(text) && !(task.unless?.test(text))) {
      notice = task.notice;
      if (task.fallback) fallback.push(...task.fallback);
      break;
    }
  return { found, notice, fallback };
}

/** Words that only name a file family; matching one says little about the task. */
const FAMILY_WORD = /^(pdfs?|pages?|documents?|docs?|images?|photos?)$/;
const FAMILY_OF = (tool: SearchTool): Family => (tool.group === "PDF" ? "pdf" : tool.group === "Utilities" ? "utilities" : "images");

/**
 * Ranks `tools` for a request. Most query words should match something;
 * when nothing matches well, the closest partial matches are returned with
 * low confidence and suggested families.
 */
export function searchTools<T extends SearchTool>(query: string, tools: T[], recent: string[] = [], favourites: string[] = [], selected: string[] = []): SearchOutcome<T> {
  const text = rewrite(query);
  if (!text) return { results: tools.map((tool) => ({ tool, score: 0 })), confidence: "none" };
  const entries = index(tools);
  const { found, notice, fallback } = understand(text);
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
  const values = words.map((word) => entries.map((entry) => wordScore(word, entry)));
  const weights = values.map((row) => 1.1 - (0.25 * row.filter((v) => v > 0).length) / entries.length);
  const scored = entries.map((entry, e) => {
    let matched = 0, score = 0, titleHit = false;
    for (const [w, word] of words.entries()) {
      const value = values[w][e];
      if (value > 0) matched++;
      if (value >= 3 && !FAMILY_WORD.test(word)) titleHit = true;
      score += value * weights[w];
    }
    if (specific.length) for (const word of all) if (GENERIC.has(word)) score += wordScore(word, entry) * 0.2;
    for (const phrase of entry.phrases) if (text.includes(phrase)) { score += 3; matched = Math.max(matched, words.length); }
    const family = FAMILY_OF(entry.tool);
    if (pictures && !documents && family === "pdf") score -= 2.5;
    if (documents && !pictures && family === "images" && entry.tool.id !== "images-pdf") score -= 2.5;
    // Several intents may name one tool (“page 4” and “delete”); the strongest wins.
    const intents = found.filter((f) => f.id === entry.tool.id);
    const intent = intents.sort((a, b) => b.boost - a.boost || Number(!!b.params) - Number(!!a.params))[0];
    if (intent) score += intent.boost;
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
