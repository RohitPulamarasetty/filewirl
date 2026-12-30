<!--
  Sign and add, fill a form, redact, image watermark and resize. One PDF, one
  page shown at a time; the original is never changed.
-->
<script lang="ts" module>
  /** An editor as it was left: what lies on the pages and every setting, without passwords. */
  export type EditorLeft = Record<string, any>;
</script>

<script lang="ts">
  import ResetButton from "./workspace/ResetButton.svelte";
  import { watchSize } from "./watchSize";
  import { outputDefault, startDestination } from "./outputDefault.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import PageStage, { type StageBox } from "./PageStage.svelte";
  import ResultView from "./workspace/ResultView.svelte";
  import SignaturePad from "./SignaturePad.svelte";
  import MarkIcon from "./MarkIcon.svelte";
  import AnchorPicker from "./AnchorPicker.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import SliderField from "./SliderField.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import PictureField from "./controls/PictureField.svelte";
  import TextField from "./controls/TextField.svelte";
  import ColorField from "./controls/ColorField.svelte";
  import Advanced from "./controls/Advanced.svelte";
  import { ask } from "./dialog.svelte";
  import { ended, explain } from "./errors";
  import { freeSpot } from "./freeSpot";
  import { formatBytes, parseRanges } from "./pdfPages";
  import { cleaned, pictureSize, readPicture } from "./picture";
  import {
    type Area, type Field, type Mark, type MarkKind, type Point, type Rect, type Scope, type Word,
    annotationKinds, changedValues, clampRect, defaultStroke, engineRanges, fillable, onPage, picturedKinds, placeAction, redactAreas, rgb, startValue, strokedKinds, strokesWithin, within, wordKinds, wordsBetween,
  } from "./pdfEdit";
  import type { PdfSaved } from "./PdfToolsWorkspace.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";

  type Doc = { id: string; name: string; info: { pages: number; bytes: number } };
  type Info = { pages: { width: number; height: number; rotate: number }[]; digitally_signed: boolean; protected: boolean; xfa: "none" | "hybrid" | "only"; fields: Field[] };
  type Signature = { id: string; kind: "signature" | "initials"; data: string };

  let {
    mode,
    doc,
    busy = $bindable(false),
    error = $bindable(""),
    onsaved,
    onreset,
    memory,
  }: { mode: string; doc: Doc; memory: Map<string, EditorLeft>; busy?: boolean; error?: string; onsaved: (saved: PdfSaved) => void; onreset: () => void } = $props();

  let info = $state<Info | null>(null);
  let status = $state("");
  let page = $state(1);
  let pictures = $state<Record<number, string>>({});
  let selected = $state<number | null>(null);
  let next = 1;

  const size = $derived(info?.pages[page - 1] ?? { width: 595, height: 842, rotate: 0 });
  const count = $derived(doc.info.pages);

  onMount(() => {
    void invoke<Info>("pdf_edit_info", { id: doc.id })
      .then((found) => {
        info = found;
        values = { ...Object.fromEntries(found.fields.map((f) => [f.name, startValue(f)])), ...values };
      })
      .catch((e) => (error = explain(e)));
    if (mode === "pdf-sign") void invoke<Signature[]>("signature_list").then((list) => { if (Array.isArray(list)) signatures = list; }).catch(() => {});
  });

  // Pages are drawn one request at a time: the shown page first, then the
  // thumbnails that have scrolled into view.
  let thumbs = $state<Record<number, string>>({});
  let sharp = $state<Record<number, number>>({});
  let wantedThumbs: number[] = [];
  let drawing = false;
  let gone = false;
  onMount(() => () => (gone = true));
  async function render(pages: number[], maxEdge: number) {
    for (let attempt = 0; attempt < 40 && !gone; attempt++) {
      try {
        return await invoke<{ page: number; picture: string }[]>("pdf_pages", { id: doc.id, pages, maxEdge });
      } catch (e) {
        if (!String(e).includes("still drawing")) return [];
        await new Promise((r) => setTimeout(r, 150));
      }
    }
    return [];
  }
  /** Pixels wanted for the shown page: enough for the zoom, within the limit. */
  const wantedEdge = () => (shownWidth * devicePixelRatio * Math.max(1, size.height / size.width) > 1400 ? 2048 : 1400);
  async function pump() {
    if (drawing) return;
    drawing = true;
    try {
      while (!gone) {
        const number = page, edge = wantedEdge();
        if ((sharp[number] ?? 0) < edge) {
          const drawn = await render([number], edge);
          pictures[number] = drawn[0]?.picture ?? pictures[number] ?? "";
          sharp[number] = edge;
        } else if (wantedThumbs.length) {
          const batch = wantedThumbs.splice(0, 8);
          const drawn = await render(batch, 220);
          for (const n of batch) thumbs[n] = drawn.find((d) => d.page === n)?.picture ?? "";
        } else break;
      }
    } finally {
      drawing = false;
    }
  }
  $effect(() => {
    void [page, shownWidth];
    void pump();
  });
  /** Draws a thumbnail once it is near view. */
  function thumbnail(node: HTMLElement, number: number) {
    const watcher = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      watcher.disconnect();
      if (!(number in thumbs)) wantedThumbs.push(number);
      void pump();
    }, { root: node.closest(".page-rail"), rootMargin: "300px" });
    watcher.observe(node);
    return { destroy: () => watcher.disconnect() };
  }

  // Zoom ----------------------------------------------------------------------------
  let canvas = $state<HTMLElement>();
  let room = $state({ width: 0, height: 0 });
  let zoom = $state<"page" | "width" | number>("page");
  $effect(() => {
    if (!canvas) return;
    const node = canvas;
    return watchSize(node, () => (room = { width: node.clientWidth, height: node.clientHeight }));
  });
  /** CSS pixels at 100%: 96 to the inch. */
  const natural = $derived((size.width * 96) / 72);
  const shownWidth = $derived.by(() => {
    const across = Math.max(160, room.width - 48), down = Math.max(200, room.height - 40);
    if (zoom === "width") return across;
    if (zoom === "page") return Math.min(across, (down * size.width) / size.height);
    return natural * zoom;
  });
  const percent = $derived(Math.round((shownWidth / natural) * 100));
  function zoomBy(factor: number) {
    zoom = Math.min(4, Math.max(0.25, Math.round((shownWidth / natural) * factor * 20) / 20));
  }
  function wheel(e: WheelEvent) {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    zoom = Math.min(4, Math.max(0.25, (shownWidth / natural) * Math.exp(-e.deltaY / 300)));
  }
  $effect(() => {
    // Wheel listeners are passive unless asked for otherwise.
    canvas?.addEventListener("wheel", wheel, { passive: false });
    return () => canvas?.removeEventListener("wheel", wheel);
  });
  function go(number: number) {
    page = Math.min(count, Math.max(1, Math.floor(number) || 1));
    selected = null;
    penMark = null;
    document.querySelector(`.page-rail [data-page="${page}"]`)?.scrollIntoView({ block: "nearest" });
  }

  // Undo ------------------------------------------------------------------------------
  type Moment = { marks: Mark[]; areas: Area[] };
  let past = $state.raw<Moment[]>([]);
  let future = $state.raw<Moment[]>([]);
  let settled: Moment = { marks: [], areas: [] };
  let timer: ReturnType<typeof setTimeout> | undefined;
  const moment = (): Moment => $state.snapshot({ marks, areas }) as Moment;
  function settle() {
    clearTimeout(timer);
    timer = undefined;
    const now = moment();
    if (JSON.stringify(now) === JSON.stringify(settled)) return;
    past = [...past.slice(-99), settled];
    future = [];
    settled = now;
  }
  // A drag or a slider is one step: changes settle once they pause, or when
  // the next one starts.
  $effect(() => {
    moment();
    clearTimeout(timer);
    timer = setTimeout(settle, 350);
    return () => clearTimeout(timer);
  });
  function travel(back: boolean) {
    settle();
    const to = back ? past.at(-1) : future.at(-1);
    if (!to) return;
    if (back) [past, future] = [past.slice(0, -1), [...future, settled]];
    else [past, future] = [[...past, settled], future.slice(0, -1)];
    settled = to;
    ({ marks, areas } = structuredClone(to));
    selected = null;
    penMark = null;
    saved = null;
    status = back ? "Undone." : "Redone.";
  }
  const editable = $derived(mode === "pdf-sign" || mode === "pdf-redact");
  let board = $state<HTMLElement>();
  function shortcuts(e: KeyboardEvent) {
    if (!board?.offsetParent || busy || (e.target as HTMLElement).closest("input, textarea, select, dialog")) return;
    if (e.key === "Escape" && armed) {
      armed = null;
      return;
    }
    if (!(e.metaKey || e.ctrlKey)) return;
    const key = e.key.toLowerCase();
    if (editable && (key === "z" || key === "y")) travel(key === "z" && !e.shiftKey);
    else if (key === "=" || key === "+") zoomBy(1.25);
    else if (key === "-") zoomBy(0.8);
    else if (key === "0") zoom = "page";
    else return;
    e.preventDefault();
  }

  // Sign and add ------------------------------------------------------------------
  const addKinds: { kind: MarkKind; label: string }[] = [
    { kind: "signature", label: "Signature" }, { kind: "initials", label: "Initials" }, { kind: "date", label: "Date" },
    { kind: "text", label: "Text" }, { kind: "image", label: "Picture" }, { kind: "highlight", label: "Highlight" },
    { kind: "underline", label: "Underline" }, { kind: "strikeout", label: "Strike out" }, { kind: "ink", label: "Pen" },
    { kind: "line", label: "Line" }, { kind: "arrow", label: "Arrow" }, { kind: "rectangle", label: "Rectangle" },
    { kind: "ellipse", label: "Ellipse" }, { kind: "note", label: "Note" },
  ];
  const addGroups: { label: string; kinds: MarkKind[] }[] = [
    { label: "Sign and write", kinds: ["signature", "initials", "date", "text", "image"] },
    { label: "Mark up", kinds: ["highlight", "underline", "strikeout", "ink", "line", "arrow", "rectangle", "ellipse", "note"] },
  ];
  const kindName = (kind: MarkKind) => addKinds.find((k) => k.kind === kind)!.label;
  let marks = $state<Mark[]>([]);
  let armed = $state<MarkKind | null>(null);
  let ink = $state("#14213d");
  let signatures = $state<Signature[]>([]);
  let dateStyle = $state("long");
  let previews = $state<Record<number, string>>({});
  const current = $derived(marks.find((m) => m.key === selected));

  const dateText = (style: string) => {
    const now = new Date();
    const two = (n: number) => String(n).padStart(2, "0");
    if (style === "iso") return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
    return now.toLocaleDateString(undefined, style === "short" ? undefined : { day: "numeric", month: "long", year: "numeric" });
  };
  const defaultColour: Partial<Record<MarkKind, string>> = { highlight: "#ffe200", underline: "#d02020", strikeout: "#d02020", rectangle: "#d02020", ellipse: "#d02020", line: "#d02020", arrow: "#d02020", ink: "#1d4ed8", note: "#ffe200", text: "#000000", date: "#000000" };
  const defaultRect: Record<MarkKind, Rect> = {
    signature: { x: 0.56, y: 0.8, width: 0.3, height: 0.07 }, initials: { x: 0.8, y: 0.88, width: 0.12, height: 0.05 },
    date: { x: 0.1, y: 0.84, width: 0.2, height: 0.02 }, text: { x: 0.3, y: 0.45, width: 0.3, height: 0.02 },
    image: { x: 0.35, y: 0.4, width: 0.3, height: 0.2 }, highlight: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 },
    underline: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 }, strikeout: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 },
    rectangle: { x: 0.25, y: 0.25, width: 0.5, height: 0.2 }, ellipse: { x: 0.25, y: 0.25, width: 0.5, height: 0.2 },
    line: { x: 0.25, y: 0.45, width: 0.5, height: 0.008 }, arrow: { x: 0.25, y: 0.45, width: 0.5, height: 0.008 },
    ink: { x: 0.3, y: 0.42, width: 0.4, height: 0.06 }, note: { x: 0.8, y: 0.1, width: 0.045, height: 0.032 },
  };
  /** Colour and thickness for the next mark of each kind; a change is kept. */
  let nextColour = $state<Partial<Record<MarkKind, string>>>({ ...defaultColour });
  let nextStroke = $state(2);
  let snap = $state(true);
  /** The pen mark that further strokes join. */
  let penMark: number | null = null;
  const words = $state<Record<number, Word[]>>({});
  $effect(() => {
    const number = page;
    if (mode !== "pdf-sign" || !armed || !wordKinds.includes(armed) || number in words) return;
    words[number] = [];
    void invoke<{ words: Word[] } | null>("pdf_edit_text", { id: doc.id, page: number, find: null })
      .then((found) => (words[number] = found?.words ?? []))
      .catch(() => {});
  });
  const following = $derived(snap && !!armed && wordKinds.includes(armed) && !!words[page]?.length);
  function add(kind: MarkKind, rect: Rect, picture = "", uploaded = false, extra: Partial<Mark> = {}) {
    settle();
    const mark: Mark = {
      key: next++, kind, page, scope: "page", range: "", rect: clampRect(rect), picture,
      removeWhite: uploaded && kind !== "image", recolour: false,
      color: picturedKinds.includes(kind) ? ink : (nextColour[kind] ?? "#000000"),
      text: kind === "date" ? dateText(dateStyle) : kind === "text" ? "Text" : "",
      size: kind === "text" || kind === "date" ? 12 : 0, opacity: 1, angle: 0, align: "left", bold: false, italic: false,
      ...(strokedKinds.includes(kind) && { stroke: nextStroke }),
      ...(kind === "line" || kind === "arrow" ? { strokes: [[[0, 0.5], [1, 0.5]]] as Point[][] } : {}),
      ...extra,
    };
    marks.push(mark);
    selected = mark.key;
    hold(marks[marks.length - 1]);
    saved = null;
    status = `${kindName(kind)} added to page ${page}.`;
  }
  /** A box with the picture's own shape, at the usual width for its kind. */
  async function addPicture(kind: MarkKind, picture: string, uploaded: boolean, keep = false) {
    const { width, height } = await pictureSize(picture);
    const base = defaultRect[kind];
    let w = base.width;
    let h = (w * size.width * height) / (width * size.height);
    if (h > base.height * 2) {
      h = base.height * 2;
      w = (h * size.height * width) / (height * size.width);
    }
    add(kind, { x: base.x, y: Math.min(base.y, 0.97 - h), width: w, height: h }, picture, uploaded);
    armed = null;
    if (keep) await keepSignature(marks[marks.length - 1]);
  }
  function choose(kind: MarkKind) {
    error = "";
    penMark = null;
    if (kind === "signature" || kind === "initials" || annotationKinds.includes(kind) && kind !== "note") {
      armed = armed === kind ? null : kind;
      selected = null;
    } else if (kind === "image") armed = "image";
    else {
      armed = null;
      add(kind, defaultRect[kind]);
    }
  }
  function drawMark(rect: Rect, path: Point[]) {
    if (!armed || !annotationKinds.includes(armed)) return;
    if (armed === "ink") return addStroke(path);
    const base = defaultRect[armed];
    const click = path.length < 2;
    if (armed === "line" || armed === "arrow") {
      if (click) return add(armed, { ...base, x: rect.x, y: rect.y });
      const { rect: box, strokes } = strokesWithin([path]);
      return add(armed, box, "", false, { strokes });
    }
    if (following) {
      const covered = wordsBetween(words[page], path[0], path[path.length - 1]);
      if (covered.length) {
        const { rect: box, parts } = within(covered);
        return add(armed, box, "", false, { parts });
      }
    }
    add(armed, rect.width < 0.01 || rect.height < 0.005 ? { ...base, x: rect.x, y: rect.y, width: rect.width < 0.01 ? base.width : rect.width } : rect);
  }
  /** Strokes drawn one after another are one mark, so a word moves as one. */
  function addStroke(path: Point[]) {
    const last = marks.find((m) => m.key === penMark && m.page === page);
    const on = last ? last.strokes!.map((s) => s.map(([x, y]): Point => [last.rect.x + x * last.rect.width, last.rect.y + y * last.rect.height])) : [];
    const { rect, strokes } = strokesWithin([...on, path]);
    if (last) Object.assign(last, { rect, strokes });
    else {
      add("ink", rect, "", false, { strokes });
      penMark = marks[marks.length - 1].key;
    }
    selected = null;
    saved = null;
  }
  async function pickPicture(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = "";
    if (!file) return;
    error = "";
    try {
      const picture = await readPicture(file);
      if (mode === "pdf-image-watermark") markPicture = picture;
      else await addPicture("image", picture, false);
    } catch (problem) {
      error = (problem as Error).message;
    }
  }
  function duplicate(mark: Mark) {
    settle();
    const copy = { ...$state.snapshot(mark), key: next++, rect: clampRect({ ...mark.rect, x: mark.rect.x + 0.03, y: mark.rect.y + 0.03 }) };
    marks.push(copy);
    selected = copy.key;
    saved = null;
    status = "Duplicated.";
  }
  function remove(key: number) {
    settle();
    marks = marks.filter((m) => m.key !== key);
    areas = areas.filter((a) => a.key !== key);
    selected = null;
    saved = null;
    status = "Removed.";
  }
  async function keepSignature(mark: Mark) {
    error = "";
    try {
      const picture = await cleaned(mark.picture, mark.removeWhite, mark.recolour ? mark.color : null);
      signatures = await invoke<Signature[]>("signature_save", { kind: mark.kind, data: picture.slice(picture.indexOf(",") + 1) });
      status = `Saved on this computer. It stays until you delete it.`;
    } catch (e) {
      error = explain(e);
    }
  }
  async function forget(entry: Signature) {
    if (!(await ask({ title: `Delete this saved ${entry.kind}?`, body: "It is removed from this computer. Files you already saved keep it.", action: "Delete", danger: true }))) return;
    try {
      signatures = await invoke<Signature[]>("signature_delete", { id: entry.id });
    } catch (e) {
      error = explain(e);
    }
  }
  // What the engine will draw, so removing white shows before saving.
  $effect(() => {
    for (const mark of marks) {
      if (!picturedKinds.includes(mark.kind)) continue;
      const { key, picture, removeWhite, recolour, color } = mark;
      void cleaned(picture, removeWhite, recolour ? color : null).then((url) => (previews[key] = url)).catch(() => {});
    }
  });

  // Redact ------------------------------------------------------------------------
  let areas = $state<Area[]>([]);
  type Found = { page: number; rects: Rect[]; text: string };
  let findKind = $state<"words" | "email" | "phone" | "card">("words");
  let query = $state("");
  let matchCase = $state(false);
  let wholeWords = $state(false);
  let finding = $state(false);
  let found = $state.raw<{ matches: Found[]; truncated: boolean; pages_without_text: number[] } | null>(null);
  const isMarked = (m: Found) => m.rects.every((r) => areas.some((a) => a.page === m.page && a.rect.x === clampRect(r).x && a.rect.y === clampRect(r).y));
  const unmarked = $derived(found?.matches.filter((m) => !isMarked(m)) ?? []);
  async function findText() {
    if (finding || (findKind === "words" && !query.trim())) return;
    finding = true;
    error = "";
    try {
      found = await invoke("pdf_edit_text", { id: doc.id, page: null, find: { kind: findKind, query, match_case: matchCase, whole_words: wholeWords } });
      const total = found?.matches.length ?? 0;
      status = total ? `${total} match${total === 1 ? "" : "es"} found.` : "Nothing found.";
      if (total) go(found!.matches[0].page);
    } catch (e) {
      error = explain(e);
    } finally {
      finding = false;
    }
  }
  function markFound(list: Found[]) {
    settle();
    for (const match of list) for (const rect of match.rects) areas.push({ key: next++, page: match.page, scope: "page", range: "", rect: clampRect(rect) });
    if (list.length === 1) go(list[0].page);
    selected = null;
    saved = null;
    status = `${list.length} match${list.length === 1 ? "" : "es"} marked.`;
  }
  let everyPage = $state(false);
  let dpi = $state(200);
  let fillColour = $state("#000000");
  const area = $derived(areas.find((a) => a.key === selected));
  function addArea(rect: Rect) {
    const wanted = rect.width < 0.01 || rect.height < 0.005 ? { x: rect.x, y: rect.y, width: 0.3, height: 0.04 } : rect;
    const key = next++;
    areas.push({ key, page, scope: "page", range: "", rect: clampRect(wanted) });
    selected = key;
    saved = null;
    status = `Area marked on page ${page}.`;
  }

  // Fill form ---------------------------------------------------------------------
  let values = $state<Record<string, any>>({});
  let flatten = $state(false);
  let focused = $state("");
  const changes = $derived(info ? changedValues(info.fields, values) : {});
  function show(field: Field) {
    focused = field.name;
    const first = field.widgets[0];
    if (first && first.page !== page) go(first.page);
  }
  function toggleMany(name: string, option: string, on: boolean) {
    const list: string[] = values[name] ?? [];
    values[name] = on ? [...list, option] : list.filter((o) => o !== option);
  }

  // Image watermark and resize ----------------------------------------------------
  let markPicture = $state("");
  let markShown = $state("");
  let markShape = $state(1);
  let scale = $state(50);
  let opacity = $state(25);
  let position = $state("center");
  let removeWhite = $state(false);
  let pageScope = $state<"all" | "range">("all");
  let rangeText = $state("1");
  let paper = $state("a4");
  let customWidth = $state(210);
  let customHeight = $state(297);
  let orientation = $state<"auto" | "portrait" | "landscape">("auto");
  let fit = $state<"fit" | "fill">("fit");
  $effect(() => {
    const [url, white] = [markPicture, removeWhite];
    if (!url) return;
    void cleaned(url, white, null).then((u) => (markShown = u));
    void pictureSize(url).then((s) => (markShape = s.width / s.height));
  });
  const ranges = $derived(engineRanges(pageScope === "all", rangeText, count));
  /** Where the engine will put the watermark on this page. */
  const watermarkRect = $derived.by((): Rect => {
    let w = (size.width * scale) / 100;
    let h = w / markShape;
    if (h > size.height) [w, h] = [size.height * markShape, size.height];
    const margin = Math.min(36, Math.min(size.width, size.height) * 0.04);
    const x = position.endsWith("left") ? margin : position.endsWith("right") ? size.width - margin - w : (size.width - w) / 2;
    const y = position.startsWith("top") ? margin : position.startsWith("bottom") ? size.height - margin - h : (size.height - h) / 2;
    return { x: x / size.width, y: y / size.height, width: w / size.width, height: h / size.height };
  });
  const papers: Record<string, [number, number]> = { a3: [841.89, 1190.55], a4: [595.28, 841.89], a5: [419.53, 595.28], letter: [612, 792], legal: [612, 1008], tabloid: [792, 1224] };
  const millimetres = (v: number) => (v * 72) / 25.4;
  const target = $derived.by(() => {
    const [a, b] = paper === "custom" ? [millimetres(customWidth), millimetres(customHeight)] : papers[paper];
    if (paper === "custom") return [a, b];
    const wide = orientation === "auto" ? size.width > size.height : orientation === "landscape";
    return wide ? [b, a] : [a, b];
  });

  // Boxes on the shown page -------------------------------------------------------
  const boxes = $derived.by((): StageBox[] => {
    if (mode === "pdf-sign")
      return marks.filter((m) => onPage(m, page, count)).map((m) => ({ key: m.key, rect: m.rect, tone: m.kind, angle: m.angle, keep: picturedKinds.includes(m.kind), turns: picturedKinds.includes(m.kind) || m.kind === "text" || m.kind === "date", label: `${kindName(m.kind)} on page ${page}. Arrow keys move, Shift and arrows resize, Delete removes.` }));
    if (mode === "pdf-redact")
      return areas.filter((a) => onPage(a, page, count)).map((a, i) => ({ key: a.key, rect: a.rect, tone: "redact", label: `Area ${i + 1} on page ${page}. Arrow keys move, Shift and arrows resize, Delete removes.` }));
    if (mode === "pdf-fill")
      return (info?.fields ?? []).flatMap((f, i) => f.widgets.filter((w) => w.page === page).map((w, n) => ({ key: i * 1000 + n, rect: w.rect, tone: f.name === focused ? "focus" : "field", label: f.name })));
    if (mode === "pdf-image-watermark" && markPicture && typeof ranges !== "string" && (!ranges.length || ranges.some(([a, b]) => page >= a && page <= b)))
      return [{ key: -1, rect: watermarkRect, tone: "watermark", label: "Watermark" }];
    return [];
  });
  function change(key: number, rect: Rect) {
    const item = mode === "pdf-redact" ? areas.find((a) => a.key === key) : marks.find((m) => m.key === key);
    if (item) item.rect = rect;
    saved = null;
  }
  function turn(key: number, angle: number) {
    const mark = marks.find((m) => m.key === key);
    if (mark) mark.angle = angle;
    saved = null;
  }

  // Typed text as the engine sets it: fitted to its box unless a size is given.
  const pen = document.createElement("canvas").getContext("2d")!;
  function textSize(mark: Mark): number {
    if (mark.size) return mark.size;
    const lines = mark.text.trim().split("\n");
    pen.font = `${mark.italic ? "italic " : ""}${mark.bold ? "bold " : ""}100px Helvetica, Arial, sans-serif`;
    const em = Math.max(...lines.map((l) => pen.measureText(l).width)) / 100;
    const [w, h] = [mark.rect.width * size.width, mark.rect.height * size.height];
    return Math.max(1, Math.min(lines.length > 1 ? h / (lines.length * 1.25) : h * 0.75, em ? w / em : h));
  }

  /** Text of a set size keeps a box that holds it. */
  function hold(mark: Mark) {
    if (!mark.size) return;
    const lines = mark.text.split("\n");
    pen.font = `${mark.italic ? "italic " : ""}${mark.bold ? "bold " : ""}100px Helvetica, Arial, sans-serif`;
    const em = Math.max(...lines.map((l) => pen.measureText(l || " ").width)) / 100;
    const width = Math.max(mark.rect.width, (em * mark.size * 1.03) / size.width);
    const height = ((lines.length > 1 ? lines.length * 1.25 : 1.34) * mark.size) / size.height;
    mark.rect = clampRect({ ...mark.rect, width, height });
  }

  // Fields on the page
  const fieldAt = (key: number) => {
    const field = info!.fields[Math.floor(key / 1000)];
    return { field, widget: field.widgets.filter((w) => w.page === page)[key % 1000] };
  };

  // Saving ------------------------------------------------------------------------
  let name = $state("");
  let destination = $state<"originals" | "folder">(startDestination());
  let directory = $state<{ id: string; name: string } | null>(outputDefault.folder);
  let protect = $state(false);
  let password = $state("");
  let confirmPassword = $state("");
  let saved = $state<PdfSaved | null>(null);
  let warnings = $state<string[]>([]);
  let savedCard = $state<HTMLElement>();
  let stage = $state("");
  let completed = $state(0);
  let total = $state(0);

  async function folder() {
    try {
      directory = (await invoke<typeof directory>("choose_output_directory")) ?? directory;
    } catch (e) {
      error = explain(e);
    }
  }
  const request = $derived.by((): { action: object; pictures: string[] } | string => {
    if (mode === "pdf-sign") return placeAction(marks, count);
    if (mode === "pdf-redact") {
      const list = redactAreas(areas, count);
      return typeof list === "string" ? list : { action: { kind: "redact", areas: list, dpi, color: rgb(fillColour), every_page: everyPage }, pictures: [] };
    }
    if (mode === "pdf-fill") {
      if (!info?.fields.some(fillable)) return "This PDF has no form fields to fill.";
      const missing = info.fields.find((f) => f.required && fillable(f) && (f.kind === "checkbox" ? !values[f.name] : !values[f.name]?.length));
      if (flatten && missing) return `Fill the required field “${missing.name}” before flattening.`;
      if (!Object.keys(changes).length && !flatten) return "Change a field, or turn on flattening.";
      return { action: { kind: "fill_form", values: changes, flatten }, pictures: [] };
    }
    if (typeof ranges === "string") return ranges;
    if (mode === "pdf-image-watermark") {
      if (!markPicture) return "Choose the watermark picture.";
      return { action: { kind: "image_watermark", source: { path: "0" }, scale: scale / 100, opacity: opacity / 100, position, remove_white: removeWhite, pages: ranges }, pictures: [markPicture.slice(markPicture.indexOf(",") + 1)] };
    }
    if (paper === "custom" && ![customWidth, customHeight].every((v) => typeof v === "number" && v >= 26 && v <= 5080)) return "Page sides are 26 to 5080 mm.";
    const wanted = paper === "custom" ? { custom: { width: millimetres(customWidth), height: millimetres(customHeight) } } : paper;
    return { action: { kind: "resize", size: wanted, orientation: paper === "custom" ? "auto" : orientation, fit, pages: ranges }, pictures: [] };
  });
  const problem = $derived.by(() => {
    if (!info) return error ? "This PDF can't be edited." : "Reading the PDF…";
    if (info.xfa === "only") return "XFA forms can't be edited.";
    if (typeof request === "string") return request;
    if (protect && !password) return "Enter a password, or turn protection off.";
    if (protect && new TextEncoder().encode(password).length > 127) return "Use a shorter password.";
    if (protect && password !== confirmPassword) return "The passwords don't match.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (name.trim() && /[\\/:*?"<>|]/.test(name)) return "Use a file name without slashes or reserved characters.";
    return "";
  });
  const runLabel = $derived(
    mode === "pdf-sign" ? "Save copy with additions" : mode === "pdf-fill" ? "Save filled copy" : mode === "pdf-redact" ? "Redact and save copy"
    : mode === "pdf-image-watermark" ? "Save watermarked copy" : "Save resized copy",
  );
  async function save() {
    if (problem || busy || typeof request === "string") return;
    if (mode === "pdf-redact" && !(await ask({
      title: "Redact this PDF?",
      body: "Marked pages become pictures. Bookmarks, links, forms, notes, attachments, document details and accessibility tags are removed from the copy. Check the saved copy before you share it. Your original is not changed.",
      action: "Redact and save", danger: true,
    }))) return;
    const wanted = $state.snapshot(request) as { action: object; pictures: string[] };
    busy = true;
    error = "";
    saved = null;
    stage = "reading";
    status = "Saving…";
    const progress = new Channel<{ stage: string; completed?: number; total?: number }>();
    progress.onmessage = (p) => {
      stage = p.stage;
      completed = p.completed ?? 0;
      total = p.total ?? 0;
      status = stage === "rendering" ? "Redrawing pages…" : stage === "validating" ? "Checking the copy…" : "Saving…";
    };
    try {
      const done = await invoke<{ saved: PdfSaved; warnings: string[] }>("save_pdf_edit", {
        request: {
          document: doc.id, action: wanted.action, pictures: wanted.pictures, name: name.trim() || null,
          output_directory_id: destination === "folder" ? directory?.id : null,
          protect: protect ? { password, owner_password: null, print: true, copy: true, edit: false } : null,
        },
        progress,
      });
      saved = done.saved;
      warnings = done.warnings;
      password = confirmPassword = "";
      status = `${done.saved.name} saved. Your original is unchanged.`;
      onsaved(done.saved);
      await tick();
      savedCard?.closest(".pdf-settings")?.scrollTo(0, 0);
    } catch (e) {
      [error, status] = ended(e, "Nothing was saved. Your original is unchanged.");
    } finally {
      busy = false;
      stage = "";
    }
  }
  async function cancel() {
    status = "Stopping at a safe point…";
    await invoke("cancel_job");
  }
  async function access(action: "open_result" | "reveal_result") {
    try {
      await invoke(action, { id: saved!.id });
    } catch (e) {
      error = explain(e);
    }
  }
  const drawHint = (kind: MarkKind) =>
    kind === "ink" ? "Draw on the page. Strokes join into one drawing until you choose another tool."
    : kind === "line" || kind === "arrow" ? `Drag to draw the ${kind}. Hold Shift for straight angles.`
    : following ? `Drag over the words to ${kind === "strikeout" ? "strike out" : kind}.`
    : `Drag across the page to add a ${kindName(kind).toLowerCase()}.`;
  const scopes = [{ value: "page", label: "This page" }, { value: "all", label: "All pages" }, { value: "range", label: "Range" }];
  function rescope(item: Mark | Area, scope: Scope) {
    item.scope = scope;
    item.page = page;
    if (scope === "range" && !item.range) item.range = String(page);
  }
  // Leaving for another tool or document and coming back finds the work as it was. Reset starts over.
  const place = untrack(() => `${doc.id}:${mode}`);
  let startOver = false;
  function leave() {
    settle();
    return $state.snapshot({
      page, marks, areas, next, past, future, ink, dateStyle, nextColour, nextStroke, snap, findKind, query, matchCase, wholeWords, found, everyPage,
      dpi, fillColour, values, flatten, markPicture, scale, opacity, position, removeWhite, pageScope, rangeText, paper, customWidth, customHeight,
      orientation, fit, name, destination, directory, protect, selected, zoom,
    });
  }
  const left = untrack(() => memory.get(place));
  function comeBack(left: EditorLeft) {
    ({
      page, marks, areas, next, past, future, ink, dateStyle, nextColour, nextStroke, snap, findKind, query, matchCase, wholeWords, found, everyPage,
      dpi, fillColour, values, flatten, markPicture, scale, opacity, position, removeWhite, pageScope, rangeText, paper, customWidth, customHeight,
      orientation, fit, name, destination, directory, protect, selected, zoom,
    } = left as any);
    settled = moment();
  }
  if (left) comeBack(left);
  onDestroy(() => {
    clearTimeout(timer);
    if (!startOver) memory.set(place, leave());
  });
  function reset() {
    startOver = true;
    // Now, not when this editor closes: the new one opens before that and would find it.
    memory.delete(place);
    onreset();
  }
  const rangeProblem = (text: string) => typeof parseRanges(text, count) === "string";
</script>

<svelte:window onkeydown={shortcuts} />

<section class="pdf-board pdf-editor-board" class:has-rail={count > 1} aria-label="Page" bind:this={board}>
  <div class="stage-bar" role="toolbar" aria-label="Page tools">
    <div class="stage-nav">
      <button onclick={() => go(page - 1)} disabled={page <= 1} aria-label="Previous page" title="Previous page">‹</button>
      <label><span>Page</span><input type="number" min="1" max={count} value={page}
        onchange={(e) => { const n = Math.round(e.currentTarget.valueAsNumber); if (Number.isFinite(n)) go(Math.max(1, Math.min(count, n))); e.currentTarget.value = String(page); }} /></label>
      <span>of {count}</span>
      <button onclick={() => go(page + 1)} disabled={page >= count} aria-label="Next page" title="Next page">›</button>
    </div>
    {#if editable}
      <div class="stage-nav">
        <button onclick={() => travel(true)} disabled={busy || !past.length} aria-label="Undo" title="Undo"><MarkIcon kind="undo" /></button>
        <button onclick={() => travel(false)} disabled={busy || !future.length} aria-label="Redo" title="Redo"><MarkIcon kind="redo" /></button>
      </div>
    {/if}
    {#if mode !== "pdf-resize"}
      <div class="stage-nav" role="group" aria-label="Zoom">
        <button onclick={() => zoomBy(0.8)} disabled={percent <= 25} aria-label="Zoom out" title="Zoom out">−</button>
        <button class="stage-percent" onclick={() => (zoom = 1)} aria-label={`Zoom ${percent}%. Show actual size`} title="Actual size">{percent}%</button>
        <button onclick={() => zoomBy(1.25)} disabled={percent >= 400} aria-label="Zoom in" title="Zoom in">+</button>
        <button aria-pressed={zoom === "width"} onclick={() => (zoom = "width")}>Fit width</button>
        <button aria-pressed={zoom === "page"} onclick={() => (zoom = "page")}>Fit page</button>
      </div>
    {/if}
  </div>
  {#if count > 1}
    <nav class="page-rail" aria-label="Pages">
      {#each { length: count } as _, i (i)}
        {@const n = i + 1}
        {@const shape = info?.pages[i]}
        {@const used = mode === "pdf-sign" ? marks.some((m) => onPage(m, n, count)) : mode === "pdf-redact" && areas.some((a) => onPage(a, n, count))}
        <button type="button" data-page={n} aria-current={n === page ? "page" : undefined} aria-label={`Page ${n}${used ? ", marked" : ""}`} onclick={() => go(n)} use:thumbnail={n}>
          <span class="rail-paper" style:aspect-ratio={shape ? shape.width / shape.height : 0.707}>{#if thumbs[n]}<img src={thumbs[n]} alt="" draggable="false" />{/if}{#if used}<i></i>{/if}</span>
          <small>{n}</small>
        </button>
      {/each}
    </nav>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex: a zoomed page scrolls, so it needs a keyboard stop -->
  <div class="stage-canvas" bind:this={canvas} tabindex="0" role="group" aria-label={`Page ${page}`}>
  {#if mode === "pdf-resize"}
    <div class="stage resize-preview" style:--ratio={target[0] / target[1]}>
      <div class="stage-paper">
        {#if pictures[page]}<img src={pictures[page]} alt={`Page ${page} on the new paper`} style:object-fit={fit === "fit" ? "contain" : "cover"} />{:else}<span class="stage-wait">Drawing the page…</span>{/if}
      </div>
    </div>
  {:else}
    <PageStage
      picture={pictures[page]}
      width={size.width}
      height={size.height}
      {shownWidth}
      label={`Page ${page} of ${doc.name}`}
      {boxes}
      {selected}
      disabled={busy}
      onselect={(key) => { settle(); selected = key; }}
      onchange={editable ? change : undefined}
      onturn={turn}
      shape={mode !== "pdf-sign" ? "box" : armed === "ink" ? "pen" : armed === "line" || armed === "arrow" ? "line" : "box"}
      stroke={{ color: (armed && nextColour[armed]) ?? "#d02020", width: nextStroke }}
      hint={following ? (from, to) => wordsBetween(words[page], from, to) : undefined}
      ondraw={mode === "pdf-redact" ? addArea : mode === "pdf-sign" && armed && annotationKinds.includes(armed) ? drawMark : undefined}
      ondelete={remove}
    >
      {#snippet content(box: StageBox)}
        {#if mode === "pdf-sign"}
          {@const mark = marks.find((m) => m.key === box.key)}
          {#if mark}
            {#if picturedKinds.includes(mark.kind)}<img class="mark-picture" src={previews[mark.key] ?? mark.picture} alt="" draggable="false" style:opacity={mark.opacity} />
            {:else if mark.kind === "text" || mark.kind === "date"}
              {@const many = mark.text.trim().includes("\n")}
              <span class="mark-text" class:many style:color={mark.color} style:opacity={mark.opacity} style:text-align={mark.align} style:justify-content={mark.align === "center" ? "center" : mark.align === "right" ? "flex-end" : undefined} style:font-weight={mark.bold ? 700 : 400} style:font-style={mark.italic ? "italic" : undefined} style:font-size={`${(textSize(mark) / size.width) * 100}cqw`}>{mark.text}</span>
            {:else if strokedKinds.includes(mark.kind)}
              {@const w = mark.rect.width * size.width}
              {@const h = mark.rect.height * size.height}
              {@const t = mark.stroke ?? defaultStroke}
              <svg class="mark-shape" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true" fill="none" stroke={mark.color} stroke-width={t} stroke-linecap="round" stroke-linejoin="round">
                {#if mark.kind === "rectangle"}<rect x={t / 2} y={t / 2} width={Math.max(0, w - t)} height={Math.max(0, h - t)} />
                {:else if mark.kind === "ellipse"}<ellipse cx={w / 2} cy={h / 2} rx={Math.max(0, (w - t) / 2)} ry={Math.max(0, (h - t) / 2)} />
                {:else}
                  {#each mark.strokes ?? [] as stroke, i (i)}
                    {@const points = stroke.map(([x, y]) => [x * w, y * h])}
                    {#if mark.kind === "arrow"}
                      {@const [[x0, y0], [x1, y1]] = points}
                      {@const length = Math.hypot(x1 - x0, y1 - y0) || 1}
                      {@const head = Math.min(length, Math.max(8, Math.min(40, t * 5)))}
                      {@const [ux, uy] = [(x1 - x0) / length, (y1 - y0) / length]}
                      <path stroke-linecap="butt" d={`M${x0} ${y0}L${x1 - ux * head * 0.6} ${y1 - uy * head * 0.6}`} />
                      <path stroke="none" fill={mark.color} d={`M${x1} ${y1}L${x1 - ux * head - uy * head * 0.42} ${y1 - uy * head + ux * head * 0.42}L${x1 - ux * head + uy * head * 0.42} ${y1 - uy * head - ux * head * 0.42}Z`} />
                    {:else}<polyline points={(points.length > 1 ? points : [...points, ...points]).map((p) => p.join(",")).join(" ")} />{/if}
                  {/each}
                {/if}
              </svg>
            {:else if mark.kind === "note"}<span class="mark-note" style:background={mark.color}>✎</span>
            {:else}{#each mark.parts ?? [{ x: 0, y: 0, width: 1, height: 1 }] as part, i (i)}<span class="mark-annotation" data-kind={mark.kind} style:--mark={mark.color} style:left={`${part.x * 100}%`} style:top={`${part.y * 100}%`} style:width={`${part.width * 100}%`} style:height={`${part.height * 100}%`}></span>{/each}{/if}
          {/if}
        {:else if mode === "pdf-fill" && info}
          {@const { field, widget } = fieldAt(box.key)}
          {@const text = `${Math.min(widget.rect.height * size.height * (field.multiline ? 0.25 : 0.62), 14) / size.width * 100}cqw`}
          {#if !fillable(field) || busy}<span class="stage-field"></span>
          {:else if field.kind === "checkbox"}
            <button type="button" class="stage-field tick" role="checkbox" aria-checked={!!values[field.name]} aria-label={`${field.name}, on the page`} onfocus={() => (focused = field.name)} onclick={() => (values[field.name] = !values[field.name])}>{values[field.name] ? "✓" : ""}</button>
          {:else if field.kind === "radio"}
            <button type="button" class="stage-field tick" aria-pressed={values[field.name] === widget.option} aria-label={`${field.name}: ${widget.option}, on the page`} onfocus={() => (focused = field.name)} onclick={() => (values[field.name] = widget.option ?? "")}>{values[field.name] && values[field.name] === widget.option ? "●" : ""}</button>
          {:else if field.multi_select}<span class="stage-field"></span>
          {:else if (field.kind === "combo" && !field.editable) || field.kind === "list"}
            <select class="stage-field" style:font-size={text} aria-label={`${field.name}, on the page`} onfocus={() => (focused = field.name)} bind:value={values[field.name]}><option value=""></option>{#each field.options as option}<option value={option}>{option}</option>{/each}</select>
          {:else if field.multiline}<textarea class="stage-field" style:font-size={text} aria-label={`${field.name}, on the page`} maxlength={field.max_length ?? 10000} onfocus={() => (focused = field.name)} bind:value={values[field.name]}></textarea>
          {:else}<input class="stage-field" style:font-size={text} aria-label={`${field.name}, on the page`} maxlength={field.max_length ?? 10000} onfocus={() => (focused = field.name)} bind:value={values[field.name]} />{/if}
        {:else if mode === "pdf-image-watermark"}
          <img class="mark-picture" src={markShown || markPicture} alt="" style:opacity={opacity / 100} />
        {/if}
      {/snippet}
    </PageStage>
  {/if}
  </div>
  <p class="help stage-hintline">
    {#if mode === "pdf-resize"}Preview of page {page}: {Math.round((target[0] * 25.4) / 72)} × {Math.round((target[1] * 25.4) / 72)} mm.
    {:else if mode === "pdf-redact"}Drag over what to remove. Drag a box to move it, its edges to resize.
    {:else if mode === "pdf-sign"}{armed && annotationKinds.includes(armed) ? drawHint(armed) : marks.length ? "Drag to move, use the handles to resize or turn. Arrow keys work too." : "Choose what to add, then place it on the page."}
    {:else if mode === "pdf-fill"}Type in the fields on the page, or in the list beside it.
    {:else}The preview shows where the watermark goes.{/if}
  </p>
</section>

<!-- svelte-ignore a11y_no_noninteractive_tabindex: the settings pane scrolls, so it needs a keyboard stop -->
<section class="pdf-settings" tabindex="0" aria-label="PDF settings">
  <div class="settings-head">
    <h2 class="inspector-title">{saved ? "Result" : "Settings"}</h2>
    <ResetButton onreset={reset} {busy} />
  </div>
  {#if info?.digitally_signed}<div class="edit-warning" role="alert">This PDF has a digital signature. Saving a changed copy means that signature will no longer verify.</div>{/if}
  {#if info?.xfa === "only"}<div class="edit-warning" role="alert">This is an XFA form, which only some Adobe software can show or fill. Filewirl can't edit it.</div>{/if}
  {#if info?.xfa === "hybrid" && mode === "pdf-fill"}<div class="edit-warning">This form also carries an XFA copy. Filling removes that copy and keeps the ordinary fields.</div>{/if}
  <fieldset hidden={!!saved} disabled={busy || !info || info.xfa === "only"}>
    {#if mode === "pdf-sign"}
      <p class="help">A visual signature: a picture or typed mark on the page. It is not a certificate (digital) signature and proves nothing about who added it.</p>
      {#each addGroups as group (group.label)}
        <div class="mark-tools" role="group" aria-label={group.label}>
          <span aria-hidden="true">{group.label}</span>
          {#each group.kinds as kind (kind)}
            <button type="button" title={kindName(kind)} aria-pressed={armed === kind} onclick={() => choose(kind)}><MarkIcon {kind} /><small>{kindName(kind)}</small></button>
          {/each}
        </div>
      {/each}
      {#if armed === "signature" || armed === "initials"}
        <ColorField label="Ink colour" bind:value={ink} defaultValue="#14213d" />
        {@const kept = signatures.filter((s) => s.kind === armed)}
        {#if kept.length}
          <ul class="kept-signatures" aria-label={`Saved ${armed === "signature" ? "signatures" : "initials"}`}>
            {#each kept as entry, i (entry.id)}
              <li>
                <button type="button" class="kept-use" aria-label={`Use saved ${entry.kind} ${i + 1}`} onclick={() => addPicture(entry.kind, `data:image/png;base64,${entry.data}`, false)}><img src={`data:image/png;base64,${entry.data}`} alt="" /></button>
                <button type="button" class="text-link" aria-label={`Delete saved ${entry.kind} ${i + 1}`} onclick={() => forget(entry)}>Delete</button>
              </li>
            {/each}
          </ul>
        {/if}
        <SignaturePad kind={armed} {ink} onmake={(picture, uploaded, keep) => addPicture(armed === "initials" ? "initials" : "signature", picture, uploaded, keep)} />
      {:else if armed === "image"}
        <PictureField label="PNG, JPEG or WebP picture" onpick={pickPicture} />
      {:else if armed && annotationKinds.includes(armed)}
        <ColorField label="Colour" bind:value={() => nextColour[armed!] ?? "#000000", (v) => (nextColour[armed!] = v)} defaultValue={defaultColour[armed]} />
        {#if strokedKinds.includes(armed)}<Stepper label="Thickness" bind:value={nextStroke} min={0.5} max={20} step={0.5} unit="pt" defaultValue={2} />{/if}
        {#if wordKinds.includes(armed)}<Toggle label="Follow the text" bind:checked={snap} help={words[page]?.length === 0 ? "No text was found on this page, so drag a box instead." : "Marks whole words as you drag over them."} />{/if}
        {#if armed !== "ink"}<button type="button" class="choose secondary" onclick={() => add(armed!, freeSpot(defaultRect[armed!], marks.filter((m) => m.page === page).map((m) => m.rect), 1, 1))}>Add in the middle of the page</button>{/if}
      {/if}
      {#if current}
        <fieldset class="edit-group">
          <legend>Selected {kindName(current.kind).toLowerCase()}</legend>
          {#if current.kind === "date"}
            <Segmented label="Date style" bind:value={dateStyle} onchange={(v) => (current!.text = dateText(v))} options={[{ value: "long", label: "Long" }, { value: "short", label: "Short" }, { value: "iso", label: "2026-01-31" }]} />
          {/if}
          {#if current.kind === "text" || current.kind === "date"}
            <label class="form-label">Text<textarea rows={current.kind === "date" ? 1 : 3} bind:value={current.text} oninput={() => hold(current!)} maxlength="2000"></textarea></label>
            <Stepper label="Text size" bind:value={() => current!.size, (v) => { current!.size = v; hold(current!); }} min={4} max={300} emptyValue={0} placeholder="Fit" unit="pt" />
            <Segmented label="Alignment" bind:value={() => current!.align ?? "left", (v) => (current!.align = v)} options={[{ value: "left", label: "Left" }, { value: "center", label: "Centre" }, { value: "right", label: "Right" }]} />
            <Toggle label="Bold" bind:checked={() => !!current!.bold, (v) => (current!.bold = v)} />
            <Toggle label="Italic" bind:checked={() => !!current!.italic, (v) => (current!.italic = v)} />
          {/if}
          {#if current.kind === "note"}<TextField label="Note" bind:value={current.text} maxlength={2000} placeholder="Write the note" />{/if}
          {#if picturedKinds.includes(current.kind)}
            <Toggle label="Remove white background" bind:checked={current.removeWhite} help="For a photographed or scanned signature." />
            <Toggle label="Recolour with one ink" bind:checked={current.recolour} />
            {#if current.recolour}<ColorField label="Ink" bind:value={current.color} defaultValue="#14213d" />{/if}
          {:else}
            <ColorField label="Colour" bind:value={current.color} defaultValue={defaultColour[current.kind]} />
          {/if}
          {#if strokedKinds.includes(current.kind)}<Stepper label="Thickness" bind:value={() => current!.stroke ?? defaultStroke, (v) => (current!.stroke = v)} min={0.5} max={20} step={0.5} unit="pt" defaultValue={2} />{/if}
          {#if picturedKinds.includes(current.kind) || current.kind === "text" || current.kind === "date"}
            <Stepper label="Turn" bind:value={() => current!.angle ?? 0, (v) => (current!.angle = v ?? 0)} min={-180} max={180} unit="°" defaultValue={0} />
            <SliderField label="Opacity" min={5} max={100} bind:value={() => Math.round(current!.opacity * 100), (v) => (current!.opacity = v / 100)} defaultValue={100} unit="%" />
          {/if}
          <Segmented label="Apply to" bind:value={() => current!.scope, (v) => rescope(current!, v)} options={scopes} />
          {#if current.scope === "range"}<TextField label="Pages" bind:value={current.range} placeholder="1-3, 8" invalid={rangeProblem(current.range)} describedby="edit-problem" />{/if}
          <div class="edit-actions">
            <button type="button" onclick={() => duplicate(current!)}>Duplicate</button>
            <button type="button" onclick={() => remove(current!.key)}>Delete</button>
            {#if current.kind === "signature" || current.kind === "initials"}
              <button type="button" onclick={() => keepSignature(current!)}>Save this {current.kind} on this computer</button>
            {/if}
          </div>
        </fieldset>
      {/if}
      {#if marks.length}<p class="help">{marks.length} added. They are written into the copy when you save.</p>{/if}
    {:else if mode === "pdf-redact"}
      <div class="edit-warning">
        Marked pages are redrawn as pictures, so nothing under a mark can be recovered. Only marked areas are removed: check the saved copy before you share it.
        <details><summary>What else the copy loses</summary>Text on marked pages can no longer be selected or searched. Bookmarks, links, forms, notes, attachments, scripts, document details and tags are removed from every page.</details>
      </div>
      <div class="find-panel" role="search" aria-label="Find text to remove">
        <Segmented label="Find" bind:value={findKind} onchange={() => (found = null)} options={[{ value: "words", label: "Words" }, { value: "email", label: "Emails" }, { value: "phone", label: "Phones" }, { value: "card", label: "Cards" }]} />
        {#if findKind === "words"}
          <input class="find-box" type="text" aria-label="Words to find" placeholder="Name, account number…" maxlength="200" spellcheck="false" bind:value={query} oninput={() => (found = null)} onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); void findText(); } }} />
          <Toggle label="Match case" bind:checked={matchCase} onchange={() => (found = null)} />
          <Toggle label="Whole words only" bind:checked={wholeWords} onchange={() => (found = null)} />
        {/if}
        <button type="button" class="choose secondary" onclick={findText} disabled={finding || (findKind === "words" && !query.trim())}>{finding ? "Searching…" : "Find in this PDF"}</button>
        {#if found}
          {#if found.matches.length}
            <div class="find-summary"><strong>{found.truncated ? "First " : ""}{found.matches.length} match{found.matches.length === 1 ? "" : "es"}</strong><button type="button" class="text-link" onclick={() => markFound(unmarked)} disabled={!unmarked.length}>{unmarked.length ? "Mark all" : "All marked"}</button></div>
            <ul class="area-list find-list" aria-label="Matches">
              {#each found.matches.slice(0, 200) as match, i (i)}
                {@const done = isMarked(match)}
                <li><button type="button" title={match.text} onclick={() => go(match.page)}>{match.text}<small>page {match.page}</small></button><button type="button" aria-label={done ? `Match ${i + 1} is marked` : `Mark match ${i + 1}`} disabled={done} onclick={() => markFound([match])}>{done ? "✓" : "Mark"}</button></li>
              {/each}
            </ul>
            {#if found.matches.length > 200}<p class="help">Showing 200 here. Mark all includes every match found.</p>{/if}
          {:else}<p class="help">Nothing found.</p>{/if}
          <p class="help">{found.pages_without_text.length ? `${found.pages_without_text.length} page${found.pages_without_text.length === 1 ? " has" : "s have"} no text to search, such as a scan. Mark those by hand. ` : ""}Search can't see words inside pictures or slanted text, so look through the pages too.</p>
        {/if}
      </div>
      <button type="button" class="choose secondary" onclick={() => addArea(freeSpot({ x: 0.35, y: 0.48, width: 0.3, height: 0.04 }, areas.filter((a) => a.page === page).map((a) => a.rect), 1, 1))}>Add an area to this page</button>
      {#if areas.length}
        <ul class="area-list" aria-label="Marked areas">
          {#each areas.slice(0, 100) as a, i (a.key)}
            <li><button type="button" aria-pressed={a.key === selected} onclick={() => { if (a.scope === "page") go(a.page); selected = a.key; }}>Area {i + 1}: {a.scope === "all" ? "all pages" : a.scope === "range" ? `pages ${a.range}` : `page ${a.page}`}</button><button type="button" aria-label={`Remove area ${i + 1}`} onclick={() => remove(a.key)}>×</button></li>
          {/each}
        </ul>
        {#if areas.length > 100}<p class="help">And {areas.length - 100} more, shown on their pages.</p>{/if}
        <button type="button" class="text-link" onclick={() => { areas = []; selected = null; saved = null; }}>Clear all {areas.length} area{areas.length === 1 ? "" : "s"}</button>
      {/if}
      {#if area}
        <Segmented label="Repeat area on" bind:value={() => area!.scope, (v) => rescope(area!, v)} options={scopes} />
        {#if area.scope === "range"}<TextField label="Pages" bind:value={area.range} placeholder="1-3, 8" invalid={rangeProblem(area.range)} describedby="edit-problem" />{/if}
      {/if}
      <Segmented label="Redrawn page quality" bind:value={dpi} options={[{ value: 150, label: "150 ppi" }, { value: 200, label: "200 ppi" }, { value: 300, label: "300 ppi" }]} />
      <ColorField label="Box colour" bind:value={fillColour} defaultValue="#000000" />
      <Toggle label="Turn every page into a picture" bind:checked={everyPage} help="Also removes hidden copies that unmarked pages may still draw." />
    {:else if mode === "pdf-fill"}
      {#if info && !info.fields.length && info.xfa !== "only"}<p class="help">This PDF has no form fields. Use Sign and add to PDF to write on it instead.</p>{/if}
      {#each info?.fields ?? [] as field (field.name)}
        <div class="form-field" onfocusin={() => show(field)}>
          {#if field.kind === "button" || field.kind === "signature"}
            <p class="help">{field.name}: {field.kind === "signature" ? "a signature field, which is not filled here" : "a button"}.</p>
          {:else if field.kind === "checkbox"}
            <Toggle label={field.name} bind:checked={values[field.name]} disabledReason={field.read_only ? "Read only." : ""} />
          {:else if field.kind === "list" && field.multi_select}
            <fieldset class="edit-group" disabled={field.read_only}><legend>{field.name}{field.required ? " (required)" : ""}</legend>
              {#each field.options as option}<label class="check"><input type="checkbox" checked={values[field.name]?.includes(option)} onchange={(e) => toggleMany(field.name, option, e.currentTarget.checked)} />{option}</label>{/each}
            </fieldset>
          {:else}
            <label class="form-label">{field.name}{field.required ? " (required)" : ""}{field.read_only ? " (read only)" : ""}
              {#if field.kind === "radio" || field.kind === "list" || (field.kind === "combo" && !field.editable)}
                <select bind:value={values[field.name]} disabled={field.read_only}>
                  <option value="">Not chosen</option>
                  {#each field.options as option}<option value={option}>{option}</option>{/each}
                </select>
              {:else if field.multiline}
                <textarea rows="3" bind:value={values[field.name]} readonly={field.read_only} maxlength={field.max_length ?? 10000}></textarea>
              {:else}
                <input type="text" bind:value={values[field.name]} readonly={field.read_only} maxlength={field.max_length ?? 10000} list={field.kind === "combo" ? `options-${field.name}` : undefined} />
                {#if field.kind === "combo"}<datalist id={`options-${field.name}`}>{#each field.options as option}<option value={option}></option>{/each}</datalist>{/if}
              {/if}
            </label>
          {/if}
        </div>
      {/each}
      {#if info?.fields.length}<Toggle label="Flatten the form" bind:checked={flatten} help="Turns every field into ordinary page content, so it can't be edited again." />{/if}
    {:else if mode === "pdf-image-watermark"}
      <PictureField label="PNG, JPEG or WebP picture" button={markPicture ? "Change picture…" : "Choose picture…"} onpick={pickPicture} />
      <SliderField label="Width" min={5} max={100} bind:value={scale} defaultValue={50} unit="%" />
      <SliderField label="Opacity" min={5} max={100} bind:value={opacity} defaultValue={25} unit="%" />
      <AnchorPicker label="Position" bind:value={position} ids={["top_left", "top_center", "top_right", "middle_left", "center", "middle_right", "bottom_left", "bottom_center", "bottom_right"]} />
      <Toggle label="Remove white background" bind:checked={removeWhite} />
    {:else}
      <div class="input-row"><span aria-hidden="true">Paper</span><ChoiceSelect label="Paper" bind:value={paper} options={[{ value: "a4", label: "A4" }, { value: "letter", label: "US Letter" }, { value: "a3", label: "A3" }, { value: "a5", label: "A5" }, { value: "legal", label: "US Legal" }, { value: "tabloid", label: "Tabloid" }, { value: "custom", label: "Custom size…" }]} /></div>
      {#if paper === "custom"}
        <Stepper label="Width" bind:value={customWidth} min={26} max={5080} unit="mm" defaultValue={210} />
        <Stepper label="Height" bind:value={customHeight} min={26} max={5080} unit="mm" defaultValue={297} />
      {:else}
        <Segmented label="Orientation" bind:value={orientation} options={[{ value: "auto", label: "As each page" }, { value: "portrait", label: "Portrait" }, { value: "landscape", label: "Landscape" }]} />
      {/if}
      <Segmented label="Content" bind:value={fit} options={[{ value: "fit", label: "Fit whole page" }, { value: "fill", label: "Fill paper" }]} help={fit === "fill" ? "Edges may be cut from view. They stay in the file, so this is not redaction." : "The whole page stays visible, with blank bars if shapes differ."} />
    {/if}
    {#if mode === "pdf-image-watermark" || mode === "pdf-resize"}
      <Segmented label="Pages" bind:value={pageScope} options={[{ value: "all", label: "All pages" }, { value: "range", label: "Choose pages" }]} />
      {#if pageScope === "range"}<TextField label="Range" bind:value={rangeText} placeholder="1-3, 8" invalid={typeof ranges === "string"} describedby="edit-problem" />{/if}
    {/if}
    <Segmented label="Save to" bind:value={destination} options={[{ value: "originals", label: "Beside the original" }, { value: "folder", label: "A folder you choose" }]} />
    {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
    <Advanced>
      <TextField label="File name" bind:value={name} placeholder="Automatic" maxlength={200} />
      <Toggle label="Protect the copy with a password" bind:checked={protect} />
      {#if protect}
        <TextField label="Password" type="password" autocomplete="new-password" bind:value={password} />
        <TextField label="Confirm" type="password" autocomplete="new-password" bind:value={confirmPassword} invalid={!!confirmPassword && password !== confirmPassword} describedby="edit-problem" />
      {/if}
    </Advanced>
  </fieldset>
  {#if problem && !saved}<p class="help pdf-problem" id="edit-problem">{problem}</p>{/if}
  {#if saved}
    <div bind:this={savedCard}>
      <ResultView outputs={[saved]} openLabel="Open PDF" size={`${saved.pages} page${saved.pages === 1 ? "" : "s"} · ${formatBytes(saved.bytes)}${saved.protected ? " · Password protected" : ""}`} notices={warnings} onopen={() => access("open_result")} onreveal={() => access("reveal_result")} onagain={() => (saved = null)} />
    </div>
  {/if}
</section>
<div class="pdf-action-area">
  <ToolActionBar tool={mode} failure={error} primaryLabel={runLabel} primaryDisabled={!!problem || !info || info.xfa === "only"} {busy} count={1} outputSummary={saved?.name ?? ""} {status} {problem} progress={completed} progressMax={busy && total > 1 ? total : 0} progressLabel="Pages processed" onprimary={save} oncancel={cancel} />
</div>
