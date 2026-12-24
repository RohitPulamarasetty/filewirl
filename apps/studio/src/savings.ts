/** Tools that take something out, cut or make something new. A smaller result is not a saving there. */
export const noSaving = new Set([
  "combine", "split", "images-pdf", "animation", "icons", "palette",
  "ocr", "pdf-text", "pdf-split", "pdf-extract", "pdf-images", "pdf-organize",
  "office-media", "file-split", "file-report", "file-hashes", "file-compare", "duplicates",
  "hash-verify", "archive-extract", "archive-test", "audio-split", "video-split", "video-audio",
  "video-frames", "video-mute", "subtitle-extract", "qr-read", "barcode-read", "csv-split",
]);
