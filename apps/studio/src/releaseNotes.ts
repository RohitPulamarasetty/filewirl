/**
 * What changed, from a release's Markdown notes. Downloads, checksums and other parts meant for the
 * release page are left out. Everything is returned as plain text, never as HTML.
 */
export type NotesPart = { heading: string; text: string[]; items: string[] };

const plain = (line: string) =>
  line
    .replace(/<!--.*?-->/g, "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|__|`/g, "")
    .trim();

export function releaseNotes(markdown: string): NotesPart[] {
  const parts: NotesPart[] = [{ heading: "", text: [], items: [] }];
  for (const raw of markdown.replace(/<!--[\s\S]*?-->/g, "").split(/\r?\n/)) {
    const heading = /^(#{1,6})\s+(.*)$/.exec(raw);
    if (heading) {
      if (/^(downloads?|good to know|install|checksums?)\b/i.test(plain(heading[2]))) break;
      // The first line names the version, which the panel already shows.
      if (heading[1].length > 2) parts.push({ heading: plain(heading[2]), text: [], items: [] });
      continue;
    }
    const part = parts[parts.length - 1], line = plain(raw);
    if (!line || /^[>|]/.test(line) || /^-{3,}$/.test(line)) continue;
    const item = /^[-*+]\s+(.*)$/.exec(line);
    if (item) part.items.push(item[1]);
    else if (/^\s+/.test(raw) && part.items.length) part.items[part.items.length - 1] += ` ${line}`;
    else part.text.push(line);
  }
  return parts.filter((p) => p.text.length || p.items.length);
}
