/** Colours for a line of a text file. One line at a time, so long files stay quick. */
export type Piece = { t: string; c: "" | "key" | "str" | "num" | "lit" | "pun" | "com" };

type Rule = [RegExp, (m: RegExpExecArray) => Piece[]];
const one = (c: Piece["c"]) => (m: RegExpExecArray): Piece[] => [{ t: m[0], c }];
/** A name, then the space and sign that make it one. */
const named = (m: RegExpExecArray): Piece[] => [{ t: m[1], c: "key" }, { t: m[2], c: "pun" }];
const number: Rule = [/-?\b\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?\b/y, one("num")];
const quoted: Rule = [/"(?:\\.|[^"\\])*"?|'(?:''|[^'])*'?/y, one("str")];
const constant: Rule = [/\b(?:true|false|null|yes|no|nan|inf)\b|~(?=\s*$)/iy, one("lit")];

const json: Rule[] = [
  [/("(?:\\.|[^"\\])*")(\s*:)/y, named],
  [/"(?:\\.|[^"\\])*"?/y, one("str")],
  number,
  [/\b(?:true|false|null)\b/y, one("lit")],
  [/[{}[\],:]/y, one("pun")],
];
const markup: Rule[] = [
  [/<!--.*?(?:-->|$)|<[!?][^>]*>?/y, one("com")],
  [/(<\/?)([\w:.-]+)/y, (m) => [{ t: m[1], c: "pun" }, { t: m[2], c: "key" }]],
  [/([\w:.-]+)(=)("[^"]*"?|'[^']*'?)/y, (m) => [{ t: m[1], c: "lit" }, { t: m[2], c: "pun" }, { t: m[3], c: "str" }]],
  [/\/?>/y, one("pun")],
  [/&#?\w+;/y, one("num")],
];
const rules: Record<string, Rule[]> = {
  json,
  jsonl: json,
  yaml: [
    [/(?<!\S)#.*$/y, one("com")],
    [/("(?:\\.|[^"\\])*"|'[^']*'|[\w./-][^:#"'{}[\],]*?)(\s*:)(?=\s|$)/y, named],
    quoted,
    [/[&*!][\w-]+/y, one("lit")],
    constant,
    number,
    [/^\s*(?:---|\.\.\.)|[{}[\],|>]|-(?=\s)/y, one("pun")],
  ],
  toml: [
    [/#.*$/y, one("com")],
    [/^\s*\[\[?[^\]]*\]?\]?/y, one("lit")],
    [/((?:"[^"]*"|'[^']*'|[\w-]+)(?:\.(?:"[^"]*"|[\w-]+))*)(\s*=)/y, named],
    quoted,
    [/\b\d{4}-\d\d-\d\d(?:[T ][\d:.]+(?:Z|[+-]\d\d:\d\d)?)?/y, one("num")],
    constant,
    number,
    [/[{}[\],]/y, one("pun")],
  ],
  xml: markup,
  html: markup,
  md: [
    [/^#{1,6}\s.*$/y, one("key")],
    [/`[^`]*`?/y, one("str")],
    [/\*\*[^*]+\*\*|__[^_]+__/y, one("lit")],
    [/!?\[[^\]]*\]\([^)]*\)/y, one("num")],
    [/^\s*(?:[-*+]|\d+\.)(?=\s)|^\s*>|^\s*(?:---+|\*\*\*+)\s*$|\|/y, one("pun")],
  ],
  csv: [[/"(?:""|[^"])*"?/y, one("str")], [/[,;\t|]/y, one("pun")], [/-?\d+(?:\.\d+)?(?=[,;\t|]|$)/y, one("num")]],
  subtitle: [[/^[\d:.,]+\s*-->\s*[\d:.,]+.*$/y, one("key")], [/^\d+$/y, one("num")], [/<[^>]*>/y, one("pun")]],
};
const same: Record<string, string> = { yml: "yaml", ndjson: "jsonl", htm: "html", svg: "xml", markdown: "md", tsv: "csv", srt: "subtitle", vtt: "subtitle" };

/** The colouring for a file extension, or "" when it is shown plain. */
export const languageOf = (extension: string) => {
  const name = same[extension] ?? extension;
  return name in rules ? name : "";
};

/** Splits a line into coloured pieces that join back into exactly that line. */
export function pieces(line: string, language: string): Piece[] {
  const table = rules[language];
  // A minified file can be one enormous line; colouring it would only slow things down.
  if (!table || line.length > 20_000) return [{ t: line, c: "" }];
  const out: Piece[] = [];
  const plain = (t: string) => {
    const last = out[out.length - 1];
    if (last && !last.c) last.t += t;
    else out.push({ t, c: "" });
  };
  let at = 0;
  next: while (at < line.length) {
    // Words are taken whole, so a rule never starts in the middle of one.
    if (at === 0 || !/[\p{L}\p{N}_]/u.test(line[at - 1]) || !/[\p{L}\p{N}_]/u.test(line[at]) || out[out.length - 1]?.c)
      for (const [rule, read] of table) {
        rule.lastIndex = at;
        const m = rule.exec(line);
        if (m?.[0]) {
          out.push(...read(m));
          at += m[0].length;
          continue next;
        }
      }
    plain(line[at++]);
  }
  return out;
}
