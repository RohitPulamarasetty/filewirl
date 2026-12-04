/** Navigation describes shipped workspaces only. Engine admission remains native. */
export const tools = [
  { index: 4, title: "Home", icon: "home", keywords: "home start welcome", group: "home" },
  { index: 0, title: "Images", icon: "image", keywords: "images convert compress resize crop rotate flip watermark metadata palette icons", group: "images" },
  { index: 3, title: "Animation frames", icon: "image", keywords: "animation frames gif extract", group: "images" },
  { index: 2, title: "File utilities", icon: "checksum", keywords: "file utilities sha256 checksum hash verify integrity", group: "utilities" },
  { index: 1, title: "This session", icon: "history", keywords: "this session recent results history", group: "session" },
] as const;
export function findTools(query: string) {
  const words = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
  return tools.filter(tool => words.every(word => tool.keywords.includes(word)));
}
