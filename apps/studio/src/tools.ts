/** Navigation describes shipped workspaces only. Engine admission remains native. */
export const tools = [
  { index: 4, title: "Home", icon: "home", keywords: "home start welcome", group: "home" },
  { index: 10, title: "All tools", icon: "grid", keywords: "all tools catalogue catalog browse everything", group: "home" },
  { index: 0, title: "Images", icon: "image", keywords: "images convert compress resize crop rotate flip watermark metadata palette icons", group: "images" },
  { index: 6, title: "PDF", icon: "pdf", keywords: "pdf merge combine split organise organize reorder rotate extract pages compress properties metadata", group: "pdf" },
  { index: 11, title: "Documents", icon: "document", keywords: "documents word docx odt rtf markdown md html text epub ebook convert combine", group: "documents" },
  { index: 17, title: "Presentations", icon: "slides", keywords: "presentations slides powerpoint pptx ppt odp keynote deck convert", group: "documents" },
  { index: 12, title: "Spreadsheets", icon: "sheet", keywords: "spreadsheets excel xlsx xls ods csv tsv sheet workbook table convert merge split clean", group: "documents" },
  { index: 13, title: "Data and text", icon: "data", keywords: "data json yaml toml xml jsonl text encoding utf-8 base64 format minify developer", group: "documents" },
  { index: 14, title: "Archives", icon: "archive", keywords: "archives zip unzip tar gz tgz extract compress pack", group: "documents" },
  { index: 15, title: "Audio", icon: "audio", keywords: "audio sound music mp3 wav flac m4a aac alac aiff convert trim join normalize fade", group: "media" },
  { index: 16, title: "Video", icon: "video", keywords: "video movie mp4 mov m4v convert compress resize trim soundtrack hevc", group: "media" },
  { index: 2, title: "File utilities", icon: "utilities", keywords: "file utilities sha256 checksum hash verify integrity", group: "utilities" },
  { index: 1, title: "History", icon: "history", keywords: "history recent activity results previous session open again repeat", group: "session" },
] as const;
export function findTools(query: string) {
  const words = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
  return tools.filter(tool => words.every(word => tool.keywords.includes(word)));
}
