/**
 * A picture of PowerPoint slides for preview: backgrounds, text boxes,
 * pictures and tables where the file places them. Charts, effects and
 * animations are not drawn. Nothing here touches the network, and the result
 * is plain data, so no markup from the file ever reaches the page.
 */
import JSZip from "jszip";

export type Run = { text: string; size: number; bold: boolean; italic: boolean; color: string };
export type Paragraph = { runs: Run[]; align: string; bullet: boolean; level: number };
export type Box = { x: number; y: number; w: number; h: number };
export type Item = Box & (
  | { kind: "text"; paragraphs: Paragraph[]; fill: string; anchor: string }
  | { kind: "picture"; src: string }
  | { kind: "table"; rows: string[][]; size: number; color: string }
  | { kind: "placeholder"; label: string }
);
export type Slide = { background: string; picture: string; items: Item[]; /** Speaker notes, as plain text. */ notes: string; hidden: boolean };
export type Deck = { ratio: number; slides: Slide[]; total: number };

const MAX_SLIDES = 60;
const MAX_ENTRY = 12 * 1024 * 1024;

const kids = (node: Element | null | undefined, name?: string) =>
  node ? [...node.children].filter((c) => !name || c.localName === name) : [];
const kid = (node: Element | null | undefined, ...path: string[]): Element | null =>
  path.reduce<Element | null>((at, name) => kids(at, name)[0] ?? null, node ?? null);
const attr = (node: Element | null | undefined, name: string) => node?.getAttribute(name) ?? "";
const relationId = (node: Element | null, name: string) =>
  node?.getAttributeNS("http://schemas.openxmlformats.org/officeDocument/2006/relationships", name) ?? "";

type Part = { path: string; root: Element; rels: Map<string, { target: string; type: string }> };

function resolve(from: string, target: string): string {
  if (target.startsWith("/")) return target.slice(1);
  const out = from.split("/").slice(0, -1);
  for (const piece of target.split("/")) {
    if (piece === "..") out.pop();
    else if (piece !== ".") out.push(piece);
  }
  return out.join("/");
}

function entry(zip: JSZip, path: string) {
  const file = zip.file(path);
  const size = (file as unknown as { _data?: { uncompressedSize?: number } })?._data?.uncompressedSize ?? 0;
  return file && size <= MAX_ENTRY ? file : null;
}

async function xml(zip: JSZip, path: string): Promise<Element | null> {
  const text = await entry(zip, path)?.async("string");
  return text ? new DOMParser().parseFromString(text, "application/xml").documentElement : null;
}

async function part(zip: JSZip, path: string, cache: Map<string, Part | null>): Promise<Part | null> {
  if (cache.has(path)) return cache.get(path)!;
  const root = await xml(zip, path);
  let found: Part | null = null;
  if (root) {
    const slash = path.lastIndexOf("/");
    const relations = await xml(zip, `${path.slice(0, slash)}/_rels/${path.slice(slash + 1)}.rels`);
    const rels = new Map<string, { target: string; type: string }>();
    for (const r of kids(relations)) {
      if (attr(r, "TargetMode") === "External") continue;
      rels.set(attr(r, "Id"), { target: resolve(path, attr(r, "Target")), type: attr(r, "Type") });
    }
    found = { path, root, rels };
  }
  cache.set(path, found);
  return found;
}

const related = (from: Part | null, type: string) =>
  [...(from?.rels.values() ?? [])].find((r) => r.type.endsWith(`/${type}`))?.target ?? "";

type Theme = Record<string, string>;
const schemeAlias: Record<string, string> = { tx1: "dk1", bg1: "lt1", tx2: "dk2", bg2: "lt2" };

function color(fill: Element | null, theme: Theme): string {
  const choice = kids(fill)[0];
  if (!choice) return "";
  if (choice.localName === "srgbClr") return `#${attr(choice, "val")}`;
  if (choice.localName === "sysClr") return `#${attr(choice, "lastClr") || "000000"}`;
  if (choice.localName !== "schemeClr") return "";
  const name = attr(choice, "val");
  const base = theme[schemeAlias[name] ?? name] ?? "";
  const lumMod = Number(attr(kid(choice, "lumMod"), "val") || 100000) / 1000;
  const lumOff = Number(attr(kid(choice, "lumOff"), "val") || 0) / 1000;
  if (!base || (lumMod === 100 && !lumOff)) return base;
  return `color-mix(in srgb, ${base} ${Math.min(100, lumMod)}%, ${lumOff ? "white" : "black"})`;
}
const solid = (props: Element | null, theme: Theme) => color(kid(props, "solidFill"), theme);

async function picture(zip: JSZip, owner: Part, blip: Element | null): Promise<string> {
  const target = owner.rels.get(relationId(blip, "embed"))?.target ?? "";
  const extension = target.split(".").pop()?.toLowerCase() ?? "";
  const types: Record<string, string> = { png: "png", jpg: "jpeg", jpeg: "jpeg", gif: "gif", bmp: "bmp", svg: "svg+xml", webp: "webp" };
  const data = types[extension] ? await entry(zip, target)?.async("base64") : undefined;
  return data ? `data:image/${types[extension]};base64,${data}` : "";
}

/** Where a shape sits, as fractions of the slide. */
type Place = (box: Box) => Box;

function xfrmBox(xfrm: Element | null): Box | null {
  const off = kid(xfrm, "off"), ext = kid(xfrm, "ext");
  if (!off || !ext) return null;
  return { x: Number(attr(off, "x")), y: Number(attr(off, "y")), w: Number(attr(ext, "cx")), h: Number(attr(ext, "cy")) };
}

const placeholder = (shape: Element) => {
  const nv = kids(shape).find((c) => c.localName.startsWith("nv"));
  return kid(nv, "nvPr", "ph");
};

/** The same placeholder on the layout or master, which holds what the slide leaves out. */
function inherited(from: Part | null, ph: Element | null): Element | null {
  if (!from || !ph) return null;
  const type = attr(ph, "type") || "body", idx = attr(ph, "idx");
  const shapes = kids(kid(from.root, "cSld", "spTree"), "sp");
  return (
    shapes.find((s) => idx && attr(placeholder(s), "idx") === idx) ??
    shapes.find((s) => placeholder(s) && (attr(placeholder(s), "type") || "body").replace("ctrTitle", "title") === type.replace("ctrTitle", "title")) ??
    null
  );
}

/** The first template style that sets this for a paragraph level. */
function styled(styles: (Element | null)[], level: number, read: (props: Element) => string): string {
  for (const style of styles) {
    const props = kid(style, `lvl${level + 1}pPr`);
    const value = props ? read(props) : "";
    if (value) return value;
  }
  return "";
}

function paragraphs(
  body: Element,
  theme: Theme,
  defaults: { size: number; color: string; bold: boolean; bullet: boolean; align: string },
  scale: number,
  styles: (Element | null)[],
): Paragraph[] {
  return kids(body, "p").map((p) => {
    const props = kid(p, "pPr");
    const level = Number(attr(props, "lvl") || 0);
    const inheritedSize = Number(styled(styles, level, (s) => attr(kid(s, "defRPr"), "sz"))) / 100;
    const runs: Run[] = kids(p)
      .filter((c) => c.localName === "r" || c.localName === "fld" || c.localName === "br")
      .map((r) => {
        const style = kid(r, "rPr");
        const size = Number(attr(style, "sz")) / 100 || inheritedSize || defaults.size;
        return {
          text: r.localName === "br" ? "\n" : kid(r, "t")?.textContent ?? "",
          size: size * scale,
          bold: attr(style, "b") ? attr(style, "b") === "1" : defaults.bold,
          italic: attr(style, "i") === "1",
          color: solid(style, theme) || defaults.color,
        };
      });
    const bullet = !!runs.length && !kid(props, "buNone") && (defaults.bullet || !!kid(props, "buChar") || !!kid(props, "buAutoNum"));
    const algn = attr(props, "algn") || styled(styles, level, (s) => attr(s, "algn"));
    const align = { ctr: "center", r: "right", just: "justify", l: "left" }[algn] ?? defaults.align;
    return { runs, align, bullet, level };
  });
}

export async function readSlides(bytes: ArrayBuffer): Promise<Deck> {
  const zip = await JSZip.loadAsync(bytes);
  const cache = new Map<string, Part | null>();
  const presentation = await part(zip, "ppt/presentation.xml", cache);
  if (!presentation) throw new Error("This file has no slides to show.");
  const size = kid(presentation.root, "sldSz");
  const width = Number(attr(size, "cx")) || 12192000;
  const height = Number(attr(size, "cy")) || 6858000;
  const order = kids(kid(presentation.root, "sldIdLst"), "sldId")
    .map((s) => presentation.rels.get(relationId(s, "id"))?.target ?? "")
    .filter(Boolean);

  const slides: Slide[] = [];
  for (const path of order.slice(0, MAX_SLIDES)) {
    const slide = await part(zip, path, cache);
    if (!slide) continue;
    const layout = await part(zip, related(slide, "slideLayout"), cache);
    const master = await part(zip, related(layout, "slideMaster"), cache);
    const themeXml = await xml(zip, related(master, "theme"));
    const theme: Theme = {};
    for (const c of kids(kid(themeXml, "themeElements", "clrScheme"))) {
      const value = kids(c)[0];
      theme[c.localName] = `#${attr(value, value?.localName === "sysClr" ? "lastClr" : "val")}`;
    }
    const ink = theme.dk1 ?? "#000000";

    let background = "", backdrop = "";
    for (const owner of [slide, layout, master]) {
      if (!owner) continue;
      const bg = kid(owner.root, "cSld", "bg");
      if (!bg) continue;
      const props = kid(bg, "bgPr");
      background = solid(props, theme) || color(kid(bg, "bgRef"), theme) || color(kid(props, "gradFill", "gsLst", "gs"), theme);
      const blip = kid(props, "blipFill", "blip");
      if (blip) backdrop = await picture(zip, owner, blip);
      break;
    }

    const items: Item[] = [];
    const fraction = (b: Box): Box => ({ x: b.x / width, y: b.y / height, w: b.w / width, h: b.h / height });

    async function walk(owner: Part, tree: Element, place: Place, decoration: boolean) {
      for (const shape of kids(tree)) {
        const ph = placeholder(shape);
        // Layout and master placeholders are prompts, not content.
        if (decoration && ph) continue;
        if (shape.localName === "grpSp") {
          const xfrm = kid(shape, "grpSpPr", "xfrm");
          const outer = xfrmBox(xfrm);
          const off = kid(xfrm, "chOff"), ext = kid(xfrm, "chExt");
          let inner: Place = place;
          if (outer && off && ext) {
            const cx = Number(attr(off, "x")), cy = Number(attr(off, "y"));
            const sx = outer.w / (Number(attr(ext, "cx")) || outer.w), sy = outer.h / (Number(attr(ext, "cy")) || outer.h);
            inner = (b) => place({ x: outer.x + (b.x - cx) * sx, y: outer.y + (b.y - cy) * sy, w: b.w * sx, h: b.h * sy });
          }
          await walk(owner, shape, inner, decoration);
          continue;
        }
        const props = kid(shape, "spPr");
        const fromLayout = inherited(layout, ph);
        const fromMaster = inherited(master, ph);
        const raw =
          xfrmBox(kid(props, "xfrm") ?? kid(shape, "xfrm")) ??
          xfrmBox(kid(fromLayout, "spPr", "xfrm")) ??
          xfrmBox(kid(fromMaster, "spPr", "xfrm"));
        if (!raw) continue;
        const box = fraction(place(raw));
        if (shape.localName === "pic") {
          const src = await picture(zip, owner, kid(shape, "blipFill", "blip"));
          items.push(src ? { ...box, kind: "picture", src } : { ...box, kind: "placeholder", label: "Picture" });
        } else if (shape.localName === "graphicFrame") {
          const table = kid(shape, "graphic", "graphicData", "tbl");
          if (table) {
            const rows = kids(table, "tr").slice(0, 40).map((tr) =>
              kids(tr, "tc").map((tc) => kids(kid(tc, "txBody"), "p").map((p) => p.textContent ?? "").join("\n")),
            );
            items.push({ ...box, kind: "table", rows, size: (14 * 12700) / width, color: ink });
          } else items.push({ ...box, kind: "placeholder", label: "Chart or diagram" });
        } else if (shape.localName === "sp" || shape.localName === "cxnSp") {
          const fill = solid(props, theme);
          const body = kid(shape, "txBody");
          const type = attr(ph, "type") || (ph ? "body" : "");
          const title = type === "title" || type === "ctrTitle";
          const text = ph || body?.textContent
            ? paragraphs(
                body ?? shape,
                theme,
                {
                  size: title ? 40 : type === "subTitle" ? 24 : 18,
                  color: color(kid(shape, "style", "fontRef"), theme) || ink,
                  bold: false,
                  bullet: type === "body" || type === "obj",
                  align: type === "ctrTitle" || type === "subTitle" ? "center" : "left",
                },
                12700 / width,
                [
                  kid(body, "lstStyle"),
                  kid(fromLayout, "txBody", "lstStyle"),
                  kid(fromMaster, "txBody", "lstStyle"),
                  ph ? kid(master?.root, "txStyles", title ? "titleStyle" : type === "body" || type === "obj" || type === "subTitle" ? "bodyStyle" : "otherStyle") : null,
                ],
              )
            : [];
          if (!fill && !text.some((p) => p.runs.some((r) => r.text.trim()))) continue;
          const bodyPr = kid(body, "bodyPr") ?? kid(fromLayout, "txBody", "bodyPr");
          const anchor = { ctr: "center", b: "flex-end" }[attr(bodyPr, "anchor")] ?? (title ? "center" : "flex-start");
          items.push({ ...box, kind: "text", paragraphs: text, fill, anchor });
        }
      }
    }

    const same: Place = (b) => b;
    for (const [owner, decoration] of [[master, true], [layout, true], [slide, false]] as const) {
      const tree = kid(owner?.root, "cSld", "spTree");
      if (owner && tree) await walk(owner, tree, same, decoration);
    }
    const noteSheet = await part(zip, related(slide, "notesSlide"), cache);
    const notes = kids(kid(noteSheet?.root, "cSld", "spTree"), "sp")
      .filter((shape) => attr(placeholder(shape), "type") === "body")
      .flatMap((shape) => kids(kid(shape, "txBody"), "p").map((line) => line.textContent ?? ""))
      .join("\n").trim();
    slides.push({ background: background || theme.lt1 || "#ffffff", picture: backdrop, items, notes, hidden: attr(slide.root, "show") === "0" });
  }
  return { ratio: width / height, slides, total: order.length };
}
