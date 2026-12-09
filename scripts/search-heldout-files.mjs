// Held-out search requests for documents, sheets, data, archives, media and
// file utilities (files round 1). Written before being run against search and
// never used to tune rules; the rules in search-heldout.mjs apply. check-search
// reports this set separately and enforces only floors set just under its
// first measurement.
export const heldoutFiles = [
  // Documents and presentations
  { q: "save my word file as a pdf", top: "document-convert", params: { format: "pdf" } },
  { q: "odt into docx please", top: "document-convert", params: { format: "docx" } },
  { q: "get the plain text out of this document", top: "document-convert" },
  { q: "markdown notes to a word document", top: "document-convert", params: { format: "docx" } },
  { q: "stitch several word documents into one pdf", top: "document-merge" },
  { q: "powerpoint as pdf", top: "slides-convert", params: { format: "pdf" } },
  { q: "pull the text from my slide deck", top: "slides-convert" },
  // Spreadsheets and data
  { q: "excel sheet to csv", top: "sheet-convert", params: { format: "csv" } },
  { q: "put these workbooks together", top: "sheet-merge" },
  { q: "csv into an excel file", top: ["sheet-convert", "data-convert"], any: true, params: { format: "xlsx" } },
  { q: "yaml config to json", top: "data-convert", params: { format: "json" } },
  { q: "pretty print this json", top: "data-format" },
  { q: "join several csv files into one", top: "csv-merge" },
  { q: "break a huge csv into smaller files", top: "csv-split" },
  { q: "get rid of duplicate rows in my csv", top: "csv-clean" },
  { q: "text file shows weird symbols instead of accents", top: "text-encoding" },
  // Archives
  { q: "unpack this tarball", top: "archive-extract" },
  { q: "squash these files into one zip", top: "archive-create" },
  { q: "zip a folder with a password on it", top: "archive-create" },
  { q: "turn a 7z into a zip", top: "archive-convert", params: { format: "zip" } },
  { q: "can't open this .rar", notice: /RAR/ },
  { q: "save this recording as ogg", top: "audio-convert", notice: /OGG/ },
  { q: "convert this song to wma", top: "audio-convert", notice: /WMA/ },
  // Audio and video
  { q: "change flac songs to m4a", top: "audio-convert", params: { format: "m4a" } },
  { q: "make the recording louder", top: "audio-convert" },
  { q: "glue two audio tracks together", top: "audio-merge" },
  { q: "grab just the sound from this movie", top: "video-audio" },
  { q: "shrink a 4k video down to 1080p", top: "video-convert" },
  { q: "convert mov to mp4", top: "video-convert", params: { format: "mp4" } },
  { q: "skip the first 30 seconds of this song", top: "audio-convert", params: { start: 30 } },
  { q: "save my podcast as mp3", top: "audio-convert", params: { format: "mp3" } },
  // File utilities
  { q: "which files in this folder are the same", top: "duplicates" },
  { q: "number my files 001 002 003", top: "batch-rename" },
  { q: "check the sha256 of a download", top: ["file-hashes", "hash-verify", "checksum"], any: true },
  { q: "verify files against a checksum list", top: "hash-verify" },
  { q: "what's different between these two text files", top: "file-compare" },
  { q: "chop a big file into pieces for email", top: "file-split" },
  { q: "put split parts back together", top: "file-join" },
  { q: "list file sizes and dates for a folder", top: "file-report" },
  // Not supported
  { q: "convert keynote to powerpoint", notice: /Keynote/ },
  { q: "edit the text inside a word document", none: true },
  { q: "burn subtitles into a video", none: true },
];
