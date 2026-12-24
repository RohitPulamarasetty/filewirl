// Held-out search requests (round 3). These were written without running them
// against search and must never be used to tune rules. A miss here is fixed by
// generalising search and adding a *different* phrasing to search-corpus.mjs;
// once a round has been used to diagnose search, it moves into the corpus and
// a new unseen round replaces it. check-search reports this set's metrics
// separately and only enforces minimum rates.
//
// Fields match search-corpus.mjs: `top` (intended tool; with `any`, one of
// several), `within` (how early it must appear), `params` (settings that
// should be understood), `notice` (an unsupported request that should be
// recognised), `none` (no tool should be listed).
export const heldout = [
  // Convert
  { q: "need these as png files", top: "convert", params: { format: "png" } },
  { q: "webp pictures won't open, convert them", top: "convert" },
  { q: "transform bmp into jpg", top: "convert", params: { format: "jpeg" } },
  { q: "export photo in avif format", top: "convert", params: { format: "avif" } },
  { q: "turn tiff scans into png", top: "convert", params: { format: "png" } },
  { q: "different image format", top: "convert" },
  // Compress
  { q: "file is too heavy", top: "compress", within: 2 },
  { q: "decrease jpeg size without losing quality", top: "compress" },
  { q: "compress to 50kb", top: "compress", params: { targetKB: 50 } },
  { q: "photos are taking too much space", top: "compress" },
  { q: "smaller png for my blog", top: "compress", within: 2 },
  // Resize
  { q: "change resolution to 1024x768", top: "resize", params: { width: 1024, height: 768 } },
  { q: "shrink picture to 25%", top: "resize", params: { percent: 25 } },
  { q: "make wallpaper size", top: "resize" },
  { q: "stretch image wider", top: "resize" },
  { q: "pixel dimensions", top: "resize" },
  // Crop, rotate, adjust, canvas
  { q: "crop photo to a circle", top: "crop" },
  { q: "cut away the sky", top: "crop" },
  { q: "straighten a tilted photo", top: "rotate" },
  { q: "rotate pictures clockwise", top: "rotate" },
  { q: "warmer colours", top: "adjust" },
  { q: "convert photo to black and white", top: "adjust", within: 2 },
  { q: "add space around image", top: "canvas" },
  { q: "frame my photo", top: ["canvas", "crop"], within: 2, any: true },
  // Watermark, metadata, redact, palette, icons
  { q: "text overlay on pictures", top: "watermark" },
  { q: "brand my product photos", top: "watermark" },
  { q: "remove gps coordinates", top: "metadata" },
  { q: "what camera took this", top: "metadata" },
  { q: "hide a face in a photo", top: "redact" },
  { q: "cover email address in screenshot", top: "redact" },
  { q: "main colours of a logo", top: "palette" },
  { q: "generate favicons", top: "icons" },
  // Combine, split, images to PDF, animation
  { q: "put photos in a collage 2 by 2", top: "combine" },
  { q: "one long image from screenshots", top: "combine" },
  { q: "divide picture into 6 equal parts", top: "split" },
  { q: "cut a wide photo into instagram posts", top: "split" },
  { q: "convert jpgs to one pdf document", top: "images-pdf" },
  { q: "photo album as pdf", top: "images-pdf" },
  { q: "gif to frames", top: "animation" },
  // PDF
  { q: "merge pdf documents into one", top: "pdf-merge" },
  { q: "pdf binder from several files", top: "pdf-merge" },
  { q: "split pdf in two", top: "pdf-split" },
  { q: "copy pages 5 to 8 into another pdf", top: ["pdf-extract", "pdf-split"], within: 2, any: true },
  { q: "drop the cover page", top: "pdf-organize" },
  { q: "swap two pages in pdf", top: "pdf-organize" },
  { q: "pdf scanned upside down", top: "pdf-rotate" },
  { q: "compress a pdf for whatsapp", top: "pdf-compress" },
  { q: "edit pdf author name", top: "pdf-properties" },
  { q: "restrict printing of pdf", top: "pdf-protect" },
  { q: "decrypt a pdf", top: "pdf-unlock" },
  // Utilities
  // Checksum manifests offer SHA-512; Verify a file computes SHA-256 only.
  { q: "sha512 checksum", top: "file-hashes" },
  { q: "confirm file was not modified", top: "checksum" },
  // Typos
  { q: "compresss", top: "compress" },
  { q: "spilt image", top: "split" },
  { q: "watermak photos", top: "watermark" },
  { q: "pdf protcet", top: "pdf-protect" },
  // Unsupported intents
  { q: "compress a video", top: "video-convert" },
  { q: "mp3 to wav", top: "audio-convert", params: { format: "wav" } },
  { q: "make a zip file", top: "archive-create" },
  { q: "convert docx to pdf", top: "document-convert", params: { format: "pdf" } },
  { q: "pdf to jpg", top: "pdf-images", params: { format: "jpeg" } },
  { q: "read text from screenshot", top: "ocr" },
  { q: "compose an email to my landlord", none: true },
  { q: "find duplicate photos", top: "duplicates" },
  { q: "sign this contract pdf", top: "pdf-sign" },
  { q: "turn this pdf into powerpoint", notice: /slides/i },
  // Nonsense and unrelated
  { q: "play music", notice: /audio/i, none: true },
  { q: "xkcd lorem ipsum", none: true },
  { q: "what time is it", none: true },
];
