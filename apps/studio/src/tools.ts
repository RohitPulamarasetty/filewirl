/** Navigation describes shipped workspaces only. Engine admission remains native. */
export const tools = [
  { index: 4, title: "Home", icon: "home", keywords: "home start welcome", group: "home" },
  { index: 10, title: "All tools", icon: "grid", keywords: "all tools catalogue catalog browse everything", group: "home" },
  { index: 0, title: "Images", icon: "image", keywords: "images convert compress resize crop rotate flip watermark metadata palette icons", group: "images" },
  { index: 6, title: "PDF", icon: "pdf", keywords: "pdf merge combine split organise organize reorder rotate extract pages compress properties metadata", group: "pdf" },
  { index: 2, title: "File utilities", icon: "checksum", keywords: "file utilities sha256 checksum hash verify integrity", group: "utilities" },
  { index: 1, title: "History", icon: "history", keywords: "history recent activity results previous session open again repeat", group: "session" },
] as const;
export function findTools(query: string) {
  const words = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
  return tools.filter(tool => words.every(word => tool.keywords.includes(word)));
}
