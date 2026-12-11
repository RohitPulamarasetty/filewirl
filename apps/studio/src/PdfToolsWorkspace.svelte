<script lang="ts">
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import PresetChoice from "./PresetChoice.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import PdfStampPreview from "./PdfStampPreview.svelte";
  import {
    MAX_FORMAT,
    MAX_START,
    MAX_WATERMARK,
    NUMBER_COLOUR,
    WATERMARK_COLOUR,
    pageNumberText,
    placeMark,
    textWidth,
    watermarkMark,
  } from "./pdfStamp";
  import registry from "./toolRegistry.json";
  import { modKey } from "./interfaceScale";
  import {
    type CompressionLevel,
    type PdfDocument,
    type PdfPage,
    type PdfRun,
    compressionLevels,
    formatBytes,
    moveKeys,
    pagesIn,
    pagesOf,
    paperName,
    parseRanges,
    rangeKeys,
    shown,
    splitParts,
    toRuns,
  } from "./pdfPages";

  export type PdfSaved = {
    id: string;
    name: string;
    pages: number;
    files: number;
    bytes: number;
    source_bytes: number;
    images: number;
    directory: boolean;
    protected: boolean;
  };
  export type PdfSaveRecord = {
    mode: string;
    title: string;
    documents: PdfDocument[];
    saved: PdfSaved;
  };
  type Rejected = { name: string; message: string; locked: string | null };
  type Choice = { documents: PdfDocument[]; rejected: Rejected[] };
  type Picture = { page: number; width: number; height: number; picture: string };
  type DropUpdate =
    | { state: "hover"; count: number }
    | { state: "leave" | "loading" }
    | { state: "accepted"; choice: Choice }
    | { state: "failed"; message: string };

  let {
    mode,
    active: shown_ = true,
    busy = $bindable(false),
    onsaved,
    pages,
    format,
  }: {
    mode: string;
    /** Image format understood from search (“pdf to jpg”), for PDF to images. */
    format?: string;
    /** Pages understood from search (“delete pages 2 to 5”). Selected for review; nothing is removed. */
    pages?: string;
    active?: boolean;
    busy?: boolean;
    onsaved?: (record: PdfSaveRecord) => void;
  } = $props();

  const tool = $derived(registry.find((t) => t.id === mode));
  /** Tools that work on one document at a time. */
  const single = $derived(!["pdf-organize", "pdf-merge"].includes(mode));
  const boardMode = $derived(["pdf-organize", "pdf-extract", "pdf-rotate"].includes(mode));

  let documents = $state<PdfDocument[]>([]);
  let board = $state<PdfPage[]>([]);
  let activeId = $state("");
  let docPages = $state<PdfPage[]>([]);
  let selected = $state<string[]>([]);
  let anchor = $state("");
  let mergeOrder = $state<string[]>([]);
  let locked = $state<{ id: string; name: string; password: string; error: string; opening: boolean }[]>([]);

  let splitMode = $state<"every" | "chunks" | "ranges">("every");
  let splitSize = $state(2);
  let rangeText = $state("");
  // PDF to images
  let imageFormat = $state<"png" | "jpeg">("png");
  let dpi = $state(150);
  let imageQuality = $state(90);
  let imagePages = $state<"all" | "ranges">("all");
  const resolutions = [
    { value: 72, label: "Low", note: "72 ppi · small files for screens" },
    { value: 150, label: "Standard", note: "150 ppi · clear for everyday use" },
    { value: 300, label: "High", note: "300 ppi · sharp enough to print" },
  ];
  let pickText = $state("");
  let metadata = $state<"keep" | "remove" | "set">("keep");
  let details = $state({ title: "", author: "", subject: "", keywords: "" });
  let compress = $state(true);
  let level = $state<CompressionLevel>("balanced");
  let password = $state("");
  let confirm = $state("");
  let allowPrint = $state(true);
  let allowCopy = $state(true);
  // Page numbers and watermarks
  const stampPositions = [
    ["top_left", "Top left"], ["top_center", "Top centre"], ["top_right", "Top right"],
    ["middle_left", "Middle left"], ["center", "Centre"], ["middle_right", "Middle right"],
    ["bottom_left", "Bottom left"], ["bottom_center", "Bottom centre"], ["bottom_right", "Bottom right"],
  ] as const;
  let numberStyle = $state("{n}");
  let numberCustom = $state("Page {n}");
  let numberPosition = $state("bottom_center");
  let numberSize = $state(11);
  let numberStart = $state(1);
  let skipFirst = $state(false);
  let markText = $state("CONFIDENTIAL");
  let markSize = $state(60);
  let markOpacity = $state(25);
  let markDiagonal = $state(true);
  let markPosition = $state("center");
  let markPages = $state<"all" | "ranges">("all");
  let name = $state("");
  let destination = $state<"originals" | "folder">("originals");
  let directory = $state<{ id: string; name: string } | null>(null);

  let choosing = $state(false);
  let dropHover = $state(0);
  let error = $state("");
  let notices = $state<string[]>([]);
  let status = $state("");
  let stage = $state("");
  let completed = $state(0);
  let total = $state(0);
  let saved = $state<PdfSaved | null>(null);
  let savedCard = $state<HTMLElement | null>(null);

  const hues = ["#d92d20", "#2563eb", "#0f9f6e", "#c026d3", "#e0820a", "#0891b2", "#7c4ff0", "#4d7c0f"];
  const hue = (id: string) => hues[Math.max(0, documents.findIndex((d) => d.id === id)) % hues.length];
  const current = $derived(documents.find((d) => d.id === activeId) ?? documents[0]);
  const docName = (id: string) => documents.find((d) => d.id === id)?.name ?? "PDF";
  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

  // Page pictures ---------------------------------------------------------------
  /** Drawn pages by `document:page`; an empty string marks a page that failed. */
  let pictures = $state<Record<string, string>>({});
  const wanted = new Set<string>();
  let drawing = false;
  const pictureKey = (doc: string, page: number) => `${doc}:${page}`;

  async function draw() {
    if (drawing) return;
    drawing = true;
    try {
      while (wanted.size) {
        const first = wanted.values().next().value!;
        const doc = first.slice(0, first.lastIndexOf(":"));
        if (!documents.some((d) => d.id === doc)) {
          for (const key of [...wanted]) if (key.startsWith(`${doc}:`)) wanted.delete(key);
          continue;
        }
        const pages = [...wanted]
          .filter((k) => k.startsWith(`${doc}:`))
          .slice(0, 8)
          .map((k) => Number(k.slice(doc.length + 1)));
        try {
          const drawn = await invoke<Picture[]>("pdf_pages", { id: doc, pages, maxEdge: 240 });
          const next = { ...pictures };
          for (const p of drawn) {
            next[pictureKey(doc, p.page)] = p.picture;
            wanted.delete(pictureKey(doc, p.page));
          }
          if (!drawn.length) for (const p of pages) wanted.delete(pictureKey(doc, p));
          pictures = next;
        } catch (e) {
          if (String(e).includes("still drawing")) {
            await new Promise((r) => setTimeout(r, 150));
            continue;
          }
          const next = { ...pictures };
          for (const p of pages) {
            next[pictureKey(doc, p)] = "";
            wanted.delete(pictureKey(doc, p));
          }
          pictures = next;
        }
      }
    } finally {
      drawing = false;
    }
  }
  /** Asks for a page picture once its card scrolls into view. */
  function picture(node: HTMLElement, key: string) {
    let current = key;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting) && !(current in pictures)) {
          wanted.add(current);
          void draw();
        }
      },
      { rootMargin: "300px" },
    );
    observer.observe(node);
    return {
      update(next: string) {
        current = next;
        observer.unobserve(node);
        observer.observe(node);
      },
      destroy() {
        observer.disconnect();
        wanted.delete(current);
      },
    };
  }

  // Documents -------------------------------------------------------------------
  function sync(next: PdfDocument[]) {
    const ids = next.map((d) => d.id);
    const known = new Set(board.map((p) => p.doc));
    board = [
      ...board.filter((p) => ids.includes(p.doc)),
      ...next.filter((d) => !known.has(d.id)).flatMap(pagesOf),
    ];
    mergeOrder = [...mergeOrder.filter((id) => ids.includes(id)), ...ids.filter((id) => !mergeOrder.includes(id))];
    selected = selected.filter((key) => board.some((p) => p.key === key) || docPages.some((p) => p.key === key));
    documents = next;
    if (!ids.includes(activeId)) activeId = ids[ids.length - 1] ?? "";
    past = [];
    future = [];
  }
  function accept(choice: Choice) {
    const before = new Set(documents.map((d) => d.id));
    sync(choice.documents);
    const added = choice.documents.filter((d) => !before.has(d.id));
    if (single && added.length) activeId = added[added.length - 1].id;
    notices = choice.rejected.filter((r) => !r.locked).map((r) => `${r.name}: ${r.message}`);
    locked = [
      ...locked,
      ...choice.rejected
        .filter((r) => r.locked)
        .map((r) => ({ id: r.locked!, name: r.name, password: "", error: "", opening: false })),
    ];
    status = added.length ? `${plural(added.length, "PDF")} added.` : "";
    saved = null;
  }

  const currentId = $derived(current?.id);
  $effect(() => {
    currentId;
    untrack(() => resetDocument(current));
  });
  /** Every setting back to how a tool opens; files, page edits and the output folder stay. */
  function resetSettings() {
    splitMode = "every";
    splitSize = 2;
    imageFormat = format === "jpeg" ? "jpeg" : "png";
    dpi = 150;
    imageQuality = 90;
    imagePages = "all";
    metadata = mode === "pdf-properties" ? "set" : "keep";
    const info = current?.info;
    details = { title: info?.title ?? "", author: info?.author ?? "", subject: info?.subject ?? "", keywords: info?.keywords ?? "" };
    compress = true;
    level = "balanced";
    password = "";
    confirm = "";
    allowPrint = true;
    allowCopy = true;
    numberStyle = "{n}";
    numberCustom = "Page {n}";
    numberPosition = "bottom_center";
    numberSize = 11;
    numberStart = 1;
    skipFirst = false;
    markText = "CONFIDENTIAL";
    markSize = 60;
    markOpacity = 25;
    markDiagonal = true;
    markPosition = "center";
    markPages = "all";
    name = "";
    saved = null;
  }
  // Settings do not follow the user into another PDF tool.
  $effect(() => {
    void mode;
    untrack(resetSettings);
  });
  // A search naming PNG or JPEG chooses the image format.
  $effect(() => {
    if (format === "png" || format === "jpeg") imageFormat = format;
  });
  // A later search with pages selects them in the document already open.
  $effect(() => {
    const wanted = pages;
    untrack(() => {
      if (!wanted || !current) return;
      pickText = wanted;
      if (mode === "pdf-split" || mode === "pdf-images") rangeText = wanted;
      if (mode === "pdf-images") imagePages = "ranges";
      void tick().then(() => { if (boardMode) selectPages(); });
    });
  });
  function resetDocument(doc: PdfDocument | undefined) {
    docPages = doc ? pagesOf(doc) : [];
    selected = [];
    pickText = "";
    rangeText = doc ? `1-${Math.min(doc.info.pages, 3)}` : "";
    if (doc && pages) {
      pickText = pages;
      if (mode === "pdf-split" || mode === "pdf-images") rangeText = pages;
      if (mode === "pdf-images") imagePages = "ranges";
      // Select once the page board shows this document.
      void tick().then(() => { if (boardMode) selectPages(); });
    }
    past = [];
    future = [];
    if (doc) {
      details = {
        title: doc.info.title ?? "",
        author: doc.info.author ?? "",
        subject: doc.info.subject ?? "",
        keywords: doc.info.keywords ?? "",
      };
    }
  }
  $effect(() => {
    metadata = mode === "pdf-properties" ? "set" : "keep";
    compress = true;
    saved = null;
    error = "";
    notices = [];
    status = "";
    preview = null;
  });

  let drops: Channel<DropUpdate> | null = null;
  onMount(() => {
    // A handed or dropped PDF can arrive first; this older list must not wipe it.
    void invoke<PdfDocument[]>("pdf_selection").then((list) => { if (!documents.length) sync(list); }).catch(() => {});
    drops = new Channel<DropUpdate>();
    drops.onmessage = (update) => {
      if (update.state === "hover") dropHover = Math.max(1, update.count);
      else if (update.state === "leave") dropHover = 0;
      else if (update.state === "loading") {
        dropHover = 0;
        choosing = true;
        status = "Reading the dropped PDFs…";
      } else if (update.state === "accepted") {
        choosing = false;
        accept(update.choice);
      } else if (update.state === "failed") {
        choosing = false;
        error = update.message;
        status = "";
      }
    };
    void invoke("subscribe_pdf_drop", { updates: drops }).catch(() => {});
    window.addEventListener("keydown", shortcut);
    return () => {
      window.removeEventListener("keydown", shortcut);
      void invoke("enable_pdf_drop", { enabled: false }).catch(() => {});
    };
  });
  $effect(() => {
    const enabled = shown_ && !busy && !choosing;
    if (!drops) return;
    void invoke("enable_pdf_drop", { enabled }).catch(() => {});
    if (!enabled) dropHover = 0;
  });

  async function choose(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading your PDFs…";
    try {
      accept(await invoke<Choice>("choose_pdfs", { append }));
    } catch (e) {
      error = explain(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  async function unlock(entry: (typeof locked)[number]) {
    if (!entry.password || entry.opening) return;
    entry.opening = true;
    entry.error = "";
    try {
      const next = await invoke<PdfDocument[]>("unlock_pdf", { id: entry.id, password: entry.password });
      const before = new Set(documents.map((d) => d.id));
      sync(next);
      const added = next.find((d) => !before.has(d.id));
      if (added && single) activeId = added.id;
      locked = locked.filter((l) => l.id !== entry.id);
      status = `${entry.name} is open.`;
    } catch (e) {
      entry.error = explain(e);
      entry.password = "";
    } finally {
      entry.opening = false;
    }
  }
  /** Empties the PDF selection; files on disk, outputs and History are untouched.
   * Unsaved page edits ask for a second click before they're discarded. */
  let confirmClear = $state(false);
  async function clearAll() {
    if (busy || choosing) return;
    if (past.length && !saved && !confirmClear) {
      confirmClear = true;
      status = "Your page changes aren't saved yet. Choose Discard and clear to drop them.";
      return;
    }
    confirmClear = false;
    try {
      await invoke("clear_pdfs");
      sync([]);
      saved = null;
      locked = [];
      notices = [];
      error = "";
      status = "Selection cleared. Your files are unchanged.";
    } catch (e) {
      error = explain(e);
    }
  }
  async function remove(id: string) {
    try {
      sync(await invoke<PdfDocument[]>("remove_pdf", { id }));
      saved = null;
    } catch (e) {
      error = explain(e);
    }
  }
  async function folder() {
    try {
      directory = await invoke("choose_output_directory");
    } catch (e) {
      error = explain(e);
    }
  }

  // Page board editing, with undo ------------------------------------------------
  type Snapshot = { board: PdfPage[]; docPages: PdfPage[] };
  let past = $state<Snapshot[]>([]);
  let future = $state<Snapshot[]>([]);
  const view = $derived(mode === "pdf-organize" ? board : docPages);
  function setView(next: PdfPage[], message: string) {
    past = [...past.slice(-99), { board, docPages }];
    future = [];
    if (mode === "pdf-organize") board = next;
    else docPages = next;
    saved = null;
    status = message;
  }
  function undo() {
    const last = past.at(-1);
    if (!last) return;
    future = [...future, { board, docPages }];
    past = past.slice(0, -1);
    ({ board, docPages } = last);
    status = "Undone.";
  }
  function redo() {
    const next = future.at(-1);
    if (!next) return;
    past = [...past, { board, docPages }];
    future = future.slice(0, -1);
    ({ board, docPages } = next);
    status = "Redone.";
  }
  const targets = (key?: string) =>
    key && !selected.includes(key) ? [key] : view.filter((p) => selected.includes(p.key)).map((p) => p.key);
  function turn(keys: string[], degrees: number) {
    if (!keys.length) return;
    setView(
      view.map((p) => (keys.includes(p.key) ? { ...p, rotate: (p.rotate + degrees + 360) % 360 } : p)),
      `${plural(keys.length, "page")} rotated ${degrees > 0 ? "right" : "left"}.`,
    );
  }
  function discard(keys: string[]) {
    if (!keys.length || keys.length >= view.length) return;
    setView(view.filter((p) => !keys.includes(p.key)), `${plural(keys.length, "page")} removed. Your original is unchanged.`);
    selected = selected.filter((k) => !keys.includes(k));
  }
  function duplicate(keys: string[]) {
    const list: PdfPage[] = [];
    let n = 0;
    for (const p of view) {
      list.push(p);
      if (keys.includes(p.key)) list.push({ ...p, key: `${p.key}+${Date.now()}-${n++}` });
    }
    setView(list, `${plural(keys.length, "page")} duplicated.`);
  }
  function moveBy(keys: string[], offset: number) {
    const first = view.findIndex((p) => keys.includes(p.key));
    const rest = view.filter((p) => !keys.includes(p.key)).length;
    const to = Math.max(0, Math.min(rest, first + offset));
    if (to === first) return;
    setView(moveKeys(view, keys, to), `Moved to position ${to + 1}.`);
  }
  function click(event: MouseEvent, key: string) {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    if (event.shiftKey && anchor) selected = [...new Set([...selected, ...rangeKeys(view, anchor, key)])];
    else if (event.metaKey || event.ctrlKey || mode === "pdf-extract")
      selected = selected.includes(key) ? selected.filter((k) => k !== key) : [...selected, key];
    else selected = selected.length === 1 && selected[0] === key ? [] : [key];
    anchor = key;
    saved = null;
  }
  function selectPages() {
    if (!current) return;
    // Organise shows one combined board labelled “Page 1, Page 2…”, so numbers
    // are positions there; single-document tools use the document's own pages.
    const positions = mode === "pdf-organize";
    const ranges = parseRanges(pickText, positions ? view.length : current.info.pages);
    if (typeof ranges === "string") {
      error = ranges;
      return;
    }
    const numbers = pagesIn(ranges);
    selected = positions
      ? view.filter((_, i) => numbers.includes(i + 1)).map((p) => p.key)
      : view.filter((p) => p.doc === current.id && numbers.includes(p.page)).map((p) => p.key);
    error = "";
  }
  function resetBoard() {
    setView(mode === "pdf-organize" ? documents.flatMap(pagesOf) : current ? pagesOf(current) : [], "Pages reset to the original order.");
    selected = [];
  }
  function moveDocument(id: string, offset: number) {
    const list = [...mergeOrder];
    const from = list.indexOf(id);
    const to = from + offset;
    if (to < 0 || to >= list.length) return;
    [list[from], list[to]] = [list[to], list[from]];
    mergeOrder = list;
    saved = null;
    status = `${docName(id)} is now file ${to + 1}.`;
  }

  // Pointer reordering: works the same in every system webview -------------------
  let list = $state<HTMLElement | null>(null);
  let drag = $state<{ keys: string[]; x: number; y: number; moving: boolean; at: number; key: string } | null>(null);
  let suppressClick = false;
  function pointerDown(event: PointerEvent, key: string) {
    if (event.button !== 0 || busy || !boardMode || (event.target as Element).closest(".pdf-page-actions")) return;
    drag = { keys: targets(key), x: event.clientX, y: event.clientY, moving: false, at: -1, key };
    window.addEventListener("pointermove", pointerMove);
    window.addEventListener("pointerup", pointerUp, { once: true });
  }
  function pointerMove(event: PointerEvent) {
    if (!drag || !list) return;
    if (!drag.moving && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 6) return;
    if (!drag.moving) drag.keys = targets(drag.key);
    drag.moving = true;
    let best = { index: view.length, distance: Infinity };
    list.querySelectorAll<HTMLElement>("[data-index]").forEach((card) => {
      const r = card.getBoundingClientRect();
      const d = Math.hypot(event.clientX - (r.left + r.width / 2), event.clientY - (r.top + r.height / 2));
      if (d < best.distance) {
        const index = Number(card.dataset.index);
        best = { index: event.clientX > r.left + r.width / 2 ? index + 1 : index, distance: d };
      }
    });
    drag.at = best.index;
  }
  function pointerUp() {
    window.removeEventListener("pointermove", pointerMove);
    if (drag?.moving && drag.at >= 0) {
      const keys = drag.keys;
      const before = view.slice(0, drag.at).filter((p) => !keys.includes(p.key)).length;
      suppressClick = true;
      setTimeout(() => (suppressClick = false), 0);
      if (mode === "pdf-organize") setView(moveKeys(view, keys, before), `${plural(keys.length, "page")} moved to position ${before + 1}.`);
    }
    drag = null;
  }

  // Large page preview -------------------------------------------------------------
  let preview = $state<{ index: number; picture: string; loading: boolean } | null>(null);
  async function open(index: number) {
    const page = view[index];
    if (!page) return;
    preview = { index, picture: "", loading: true };
    const edge = Math.min(2048, Math.round(Math.min(window.innerHeight - 160, 1200) * (window.devicePixelRatio || 1)));
    try {
      const [drawn] = await invoke<Picture[]>("pdf_pages", { id: page.doc, pages: [page.page], maxEdge: Math.max(320, edge) });
      if (preview?.index === index) preview = { index, picture: drawn?.picture ?? "", loading: false };
    } catch {
      if (preview?.index === index) preview = { index, picture: pictures[pictureKey(page.doc, page.page)] ?? "", loading: false };
    }
    await tick();
    document.querySelector<HTMLElement>(".pdf-lightbox-close")?.focus();
  }
  const previewPage = $derived(preview ? view[preview.index] : undefined);

  function shortcut(event: KeyboardEvent) {
    if (!shown_ || busy) return;
    const field = (event.target as Element)?.closest?.("input, textarea, select, [contenteditable]");
    const command = event.metaKey || event.ctrlKey;
    if (preview) {
      if (event.key === "Escape") preview = null;
      else if (event.key === "ArrowRight" && preview.index < view.length - 1) void open(preview.index + 1);
      else if (event.key === "ArrowLeft" && preview.index > 0) void open(preview.index - 1);
      else return;
      event.preventDefault();
      return;
    }
    if (field || !boardMode) return;
    const key = event.key.toLowerCase();
    if (command && key === "z") {
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    } else if (command && key === "y") {
      event.preventDefault();
      redo();
    } else if (command && key === "a") {
      event.preventDefault();
      selected = view.map((p) => p.key);
    } else if ((event.key === "Delete" || event.key === "Backspace") && mode === "pdf-organize" && selected.length) {
      event.preventDefault();
      discard(selected);
    } else if (event.key === "Escape" && selected.length) {
      selected = [];
    }
  }

  // Request ---------------------------------------------------------------------
  const ranges = $derived(current ? parseRanges(rangeText, current.info.pages) : "Choose a PDF.");
  const parts = $derived(
    current && !(splitMode === "ranges" && typeof ranges === "string")
      ? splitParts(splitMode, current.info.pages, Math.max(1, Math.floor(splitSize) || 1), typeof ranges === "string" ? [] : ranges)
      : [],
  );
  const whole = (doc: PdfDocument | undefined): PdfRun[] =>
    doc ? [{ document: doc.id, first: 1, last: doc.info.pages, rotate: 0 }] : [];
  const runs = $derived.by((): PdfRun[] => {
    if (!documents.length) return [];
    switch (mode) {
      case "pdf-organize":
        return toRuns(board);
      case "pdf-merge":
        return mergeOrder.flatMap((id) => whole(documents.find((d) => d.id === id)));
      case "pdf-extract":
        return toRuns(docPages.filter((p) => selected.includes(p.key)));
      case "pdf-rotate":
        return toRuns(docPages);
      default:
        return whole(current);
    }
  });
  /** Pages saved as images, in page order without repeats. */
  const imagePageList = $derived.by((): number[] => {
    if (!current) return [];
    if (imagePages === "all") return Array.from({ length: current.info.pages }, (_, i) => i + 1);
    if (typeof ranges === "string") return [];
    const set = new Set<number>();
    for (const [a, b] of ranges) for (let p = a; p <= b; p++) set.add(p);
    return [...set].sort((a, b) => a - b);
  });
  /** The largest picture these settings make, in pixels. */
  const largestImage = $derived.by(() => {
    if (!current) return null;
    let best: { w: number; h: number } | null = null;
    for (const page of imagePageList) {
      const [w, h, r] = current.info.sizes[page - 1] ?? [595, 842, 0];
      const [pw, ph] = (r / 90) % 2 ? [h, w] : [w, h];
      const size = { w: Math.ceil((pw * dpi) / 72), h: Math.ceil((ph * dpi) / 72) };
      if (!best || size.w * size.h > best.w * best.h) best = size;
    }
    return best;
  });
  const outputPages = $derived(
    mode === "pdf-images"
      ? imagePageList.length
      : mode === "pdf-split" ? parts.reduce((n, [a, b]) => n + b - a + 1, 0) : runs.reduce((n, r) => n + r.last - r.first + 1, 0),
  );
  const problem = $derived.by(() => {
    if (!documents.length) return locked.length ? "Enter the password to open the PDF." : "Choose a PDF to begin.";
    if (mode === "pdf-merge" && documents.length < 2) return "Add at least two PDFs to merge.";
    if (mode === "pdf-extract" && !selected.length) return "Select the pages to keep.";
    if (mode === "pdf-rotate" && !docPages.some((p) => p.rotate)) return "Rotate at least one page.";
    if (mode === "pdf-split" && splitMode === "ranges" && typeof ranges === "string") return ranges;
    if (mode === "pdf-split" && splitMode === "chunks" && !(splitSize >= 1)) return "Use at least one page per file.";
    if (mode === "pdf-images") {
      if (imagePages === "ranges" && typeof ranges === "string") return ranges;
      if (!(dpi >= 36 && dpi <= 600)) return "Choose a resolution from 36 to 600 ppi.";
      if (imagePageList.length > 1000) return "Save up to 1000 pages at a time.";
      if (largestImage && (Math.max(largestImage.w, largestImage.h) > 12000 || largestImage.w * largestImage.h > 100_000_000))
        return "A page would be too large at this resolution. Choose a lower one.";
    }
    if (mode === "pdf-unlock" && current && !current.info.protected) return "This PDF has no password to remove.";
    if (mode === "pdf-protect") {
      if (!password) return "Enter a password.";
      if (new TextEncoder().encode(password).length > 127) return "Use a shorter password.";
      if (password !== confirm) return "The passwords don't match.";
    }
    if (mode === "pdf-number") {
      if (!numberFormat.includes("{n}")) return "Include {n} where the page number goes.";
      if ([...numberFormat].length > MAX_FORMAT) return `Use a page number format of at most ${MAX_FORMAT} characters.`;
      if (!startValid) return "Start numbering at a number from 0 to 1,000,000.";
    }
    if (mode === "pdf-watermark") {
      if (!markText.trim()) return "Enter the watermark text.";
      if ([...markText.trim()].length > MAX_WATERMARK) return `Use watermark text of at most ${MAX_WATERMARK} characters.`;
      if (markPages === "ranges" && typeof ranges === "string") return ranges;
    }
    if (mode !== "pdf-split" && mode !== "pdf-images" && !runs.length) return "Keep at least one page.";
    if (outputPages > 50000) return "A PDF can have up to 50,000 pages.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (name.trim() && /[\\/:*?"<>|]/.test(name)) return "Use a file name without slashes or reserved characters.";
    return "";
  });
  const numberFormat = $derived(numberStyle === "custom" ? numberCustom : numberStyle);
  /** An emptied number field is not zero. */
  const startValid = $derived(typeof numberStart === "number" && numberStart >= 0 && numberStart <= MAX_START);
  /** The engine only turns a watermark that sits in the centre. */
  const canTurn = $derived(markPosition === "center");
  const stampsPage = $derived.by(() => {
    if (mode === "pdf-number") {
      const skip = skipFirst;
      return (page: number) => !(skip && page === 1);
    }
    const chosen = markPages === "all" || typeof ranges === "string" ? null : ranges;
    return (page: number) => !chosen || chosen.some(([a, b]) => page >= a && page <= b);
  });
  const previewMark = $derived.by(() => {
    if (mode === "pdf-number") {
      const [format, position, size, start, skip] = [numberFormat, numberPosition, numberSize, Math.floor(numberStart), skipFirst];
      const count = current?.info.pages ?? 0;
      const valid = startValid && format.includes("{n}") && [...format].length <= MAX_FORMAT;
      return (page: number, w: number, h: number) => {
        const text = valid ? pageNumberText(format, start, skip, page, count) : null;
        return text === null ? null : placeMark(text, position, w, h, textWidth(text, size), size);
      };
    }
    const [text, position, size, diagonal] = [markText.trim(), markPosition, markSize, markDiagonal];
    return (_: number, w: number, h: number) =>
      text && [...text].length <= MAX_WATERMARK
        ? watermarkMark(text, position, diagonal, w, h, textWidth(text, size), size)
        : null;
  });
  const stamp = $derived(
    mode === "pdf-number"
      ? {
          page_numbers: {
            position: numberPosition,
            format: numberFormat,
            size: numberSize,
            start: Math.floor(numberStart),
            skip_first: skipFirst,
          },
        }
      : mode === "pdf-watermark"
        ? {
            watermark: {
              text: markText.trim(),
              size: markSize,
              opacity: markOpacity / 100,
              diagonal: markDiagonal,
              position: markPosition,
              pages: markPages === "all" || typeof ranges === "string" ? [] : ranges,
            },
          }
        : null,
  );
  const metadataEdit = $derived(metadata === "set" ? { kind: "set", ...details } : { kind: metadata });
  const defaultName = $derived(
    current && !name.trim()
      ? mode === "pdf-compress"
        ? `${current.name.replace(/\.pdf$/i, "")}-compressed`
        : mode === "pdf-protect"
          ? `${current.name.replace(/\.pdf$/i, "")}-protected`
          : mode === "pdf-unlock"
            ? `${current.name.replace(/\.pdf$/i, "")}-unlocked`
            : mode === "pdf-number"
              ? `${current.name.replace(/\.pdf$/i, "")}-numbered`
              : mode === "pdf-watermark"
                ? `${current.name.replace(/\.pdf$/i, "")}-watermarked`
                : null
      : null,
  );

  async function save() {
    if (problem || busy || !current) return;
    busy = true;
    error = "";
    saved = null;
    stage = "waiting";
    completed = 0;
    total = 0;
    status = "Preparing your PDF…";
    const progress = new Channel<{ stage: string; completed?: number; total?: number }>();
    progress.onmessage = (p) => {
      stage = p.stage;
      completed = p.completed ?? completed;
      total = p.total ?? total;
      status =
        stage === "waiting" ? "Waiting for another job…"
        : stage === "reading" ? "Reading pages…"
        : stage === "compressing" ? "Compressing…"
        : stage === "validating" ? "Checking every page…"
        : stage === "writing" ? `Writing file ${completed + 1} of ${total}…`
        : stage === "saving" ? "Saving the verified result…"
        : "Arranging pages…";
    };
    const used = mode === "pdf-split" || mode === "pdf-images" ? [current] : documents.filter((d) => runs.some((r) => r.document === d.id));
    const images = mode === "pdf-compress" ? compressionLevels.find((l) => l.id === level)?.images ?? null : null;
    const toImages = mode === "pdf-images";
    const request = {
      mode: toImages ? "images" : mode === "pdf-split" ? "split" : "organize",
      pages: mode === "pdf-split" || toImages ? [] : runs,
      document: mode === "pdf-split" || toImages ? current.id : null,
      export: toImages
        ? {
            format: imageFormat,
            dpi: Math.round(dpi),
            quality: Math.round(imageQuality),
            pages: imagePages === "all" || typeof ranges === "string" ? [] : ranges,
          }
        : null,
      split:
        mode === "pdf-split"
          ? splitMode === "every"
            ? { kind: "every_page" }
            : splitMode === "chunks"
              ? { kind: "every", pages: Math.floor(splitSize) }
              : { kind: "ranges", ranges }
          : null,
      options: {
        metadata: metadataEdit,
        compress: mode === "pdf-compress" || compress,
        images,
        protect:
          mode === "pdf-protect" ? { password, owner_password: null, print: allowPrint, copy: allowCopy } : null,
        stamp,
        name: name.trim() || defaultName,
      },
      output_directory_id: destination === "folder" ? directory?.id : null,
    };
    try {
      saved = await invoke<PdfSaved>("save_pdf", { request, progress });
      onsaved?.({ mode, title: tool?.title ?? "PDF", documents: used, saved });
      const kind = mode === "pdf-images" ? "images" : "PDFs";
      status = `${saved.files > 1 ? `${saved.files} ${kind}` : saved.name} ready. Originals unchanged.`;
      if (mode === "pdf-protect") password = confirm = "";
      // The result sits under the settings; bring it into view once it exists.
      await tick();
      savedCard?.scrollIntoView({ block: "nearest" });
    } catch (e) {
      error = explain(e);
      status = "Nothing was saved. Your originals are unchanged.";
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
    if (!saved) return;
    try {
      await invoke(action, { id: saved.id });
    } catch (e) {
      error = explain(e);
    }
  }
  const change = $derived(saved && saved.source_bytes ? 1 - saved.bytes / saved.source_bytes : null);
  const runLabel = $derived(
    {
      "pdf-merge": "Merge PDFs",
      "pdf-split": "Split PDF",
      "pdf-images": outputPages > 1 ? `Save ${outputPages} images` : "Save as image",
      "pdf-extract": selected.length ? `Extract ${plural(selected.length, "page")}` : "Extract pages",
      "pdf-compress": "Compress PDF",
      "pdf-rotate": "Save rotated PDF",
      "pdf-protect": "Protect PDF",
      "pdf-unlock": "Save unlocked copy",
      "pdf-number": "Add page numbers",
      "pdf-watermark": "Add watermark",
    }[mode] ?? "Save PDF",
  );
</script>

{#snippet sheet(doc: string, page: number, width: number, height: number, rotate: number, box: number)}
  {@const fit = Math.min(box / width, (box * 1.2) / height)}
  {@const base = (rotate / 90) % 2 ? { w: height, h: width } : { w: width, h: height }}
  {@const src = pictures[pictureKey(doc, page)]}
  <span class="pdf-paper" style:width={`${Math.max(24, width * fit)}px`} style:height={`${Math.max(24, height * fit)}px`} use:picture={pictureKey(doc, page)}>
    {#if src}
      <img
        src={src}
        alt=""
        draggable="false"
        style:width={`${Math.max(24, base.w * fit)}px`}
        style:height={`${Math.max(24, base.h * fit)}px`}
        style:transform={`translate(-50%, -50%) rotate(${rotate}deg)`}
      />
    {:else}
      <span class="pdf-paper-lines" class:loading={src === undefined} aria-hidden="true"><i></i><i></i><i></i><i></i></span>
    {/if}
  </span>
{/snippet}

<section class="heading">
  <div>
    <span class="heading-icon"><OperationIcon kind={tool?.icon ?? "pdf"} size={36} /></span>
    <h1 tabindex="-1">{tool?.title ?? "PDF tools"}</h1>
    <p>{tool?.description}</p>
  </div>
  {#if documents.length}<div class="selection-bar">
    <span class="selection-count">{documents.length} {documents.length === 1 ? "PDF" : "PDFs"} selected</span>
    <button class="text-link" onclick={clearAll} onblur={() => (confirmClear = false)} disabled={busy || choosing}>{confirmClear ? "Discard and clear" : "Clear"}</button>
    <button class="choose" onclick={() => choose(true)} disabled={busy || choosing}>
      {single ? "Add another PDF" : "+ Add PDFs"}
    </button>
  </div>{/if}
</section>
{#if error}<div class="error" role="alert">{error}</div>{/if}
{#each notices as notice}<div class="error" role="alert">{notice}</div>{/each}
{#each locked as entry (entry.id)}
  <form class="pdf-locked" onsubmit={(e) => { e.preventDefault(); void unlock(entry); }}>
    <OperationIcon kind="lock" size={32} />
    <div>
      <strong>{entry.name} is protected</strong>
      <p>Enter its password to open it. The password stays on this computer and isn't saved.</p>
      {#if entry.error}<p class="pdf-locked-error" role="alert">{entry.error}</p>{/if}
    </div>
    <label class="input-row">Password<input type="password" autocomplete="off" aria-label={`Password for ${entry.name}`} bind:value={entry.password} disabled={entry.opening} /></label>
    <button type="submit" class="choose" disabled={!entry.password || entry.opening}>{entry.opening ? "Opening…" : "Open"}</button>
    <button type="button" class="pdf-locked-dismiss" aria-label={`Dismiss ${entry.name}`} onclick={() => (locked = locked.filter((l) => l.id !== entry.id))}>×</button>
  </form>
{/each}

{#if !documents.length}
  <DropStart icon={tool?.icon ?? "pdf"} title={single ? "Drop a PDF here" : "Drop PDFs here"} label="Choose PDFs" hovering={!!dropHover} note="Up to 1 GB and 50,000 pages per PDF · Protected PDFs open with their password">
    {#snippet actions()}<button class="choose" onclick={() => choose(false)} disabled={choosing}>{choosing ? "Reading…" : single ? "Choose PDF" : "Choose PDFs"}</button>{/snippet}
  </DropStart>
{:else}
  <div class="pdf-tools" class:single class:hovering={dropHover}>
    {#if dropHover}<div class="pdf-drop-veil" aria-hidden="true"><span>Drop to add {dropHover > 1 ? `${dropHover} files` : "the file"}</span></div>{/if}
    <section class="pdf-documents" aria-label="Chosen PDFs">
      <div class="section-title">{single ? "PDF" : `PDFs · ${documents.length}`}</div>
      {#if mode === "pdf-merge"}<p class="help">Combined from top to bottom.</p>{/if}
      <ul>
        {#each mode === "pdf-merge" ? mergeOrder.map((id) => documents.find((d) => d.id === id)).filter((d) => !!d) : documents as doc, i (doc.id)}
          <li class="pdf-document" class:current={single && doc.id === current?.id} style:--doc={hue(doc.id)}>
            {#if single && documents.length > 1}
              <button class="pdf-document-pick" aria-pressed={doc.id === current?.id} onclick={() => (activeId = doc.id)} disabled={busy}>
                <span class="pdf-document-name">{doc.name}</span>
              </button>
            {:else}<span class="pdf-document-name">{doc.name}</span>{/if}
            <small>
              {plural(doc.info.pages, "page")} · {formatBytes(doc.info.bytes)}{#if doc.info.protected} · <span class="pdf-badge">Unlocked</span>{/if}
            </small>
            <div class="pdf-document-actions">
              {#if mode === "pdf-merge"}
                <button aria-label={`Move ${doc.name} earlier`} title="Move earlier" disabled={busy || i === 0} onclick={() => moveDocument(doc.id, -1)}>↑</button>
                <button aria-label={`Move ${doc.name} later`} title="Move later" disabled={busy || i === mergeOrder.length - 1} onclick={() => moveDocument(doc.id, 1)}>↓</button>
              {/if}
              <button aria-label={`Remove ${doc.name}`} title="Remove from this task" disabled={busy} onclick={() => remove(doc.id)}>×</button>
            </div>
          </li>
        {/each}
      </ul>
      {#if current && single}
        <dl class="pdf-facts">
          <div><dt>Page size</dt><dd>{paperName(current.info.sizes[0][0], current.info.sizes[0][1])}</dd></div>
          <div><dt>Version</dt><dd>PDF {current.info.version}</dd></div>
          {#if current.info.outlines}<div><dt>Bookmarks</dt><dd>Yes</dd></div>{/if}
          {#if current.info.links}<div><dt>Links or notes</dt><dd>Yes</dd></div>{/if}
          {#if current.info.forms}<div><dt>Form fields</dt><dd>Yes</dd></div>{/if}
          {#if current.info.tagged}<div><dt>Accessibility tags</dt><dd>Yes</dd></div>{/if}
        </dl>
      {/if}
    </section>

    <section class="pdf-board" aria-label={mode === "pdf-split" ? "Split preview" : "Pages"}>
      {#if mode === "pdf-merge"}
        <ol class="pdf-merge-preview" aria-label="Merge order">
          {#each mergeOrder as id, i (id)}
            {@const doc = documents.find((d) => d.id === id)}
            {#if doc}
              {@const [w, h, r] = doc.info.sizes[0]}
              <li class="pdf-stack" style:--doc={hue(id)}>
                <span class="pdf-stack-cover">{@render sheet(id, 1, r % 180 ? h : w, r % 180 ? w : h, 0, 96)}</span>
                <strong><b>{i + 1}</b> {doc.name}</strong>
                <small>{plural(doc.info.pages, "page")}</small>
              </li>
            {/if}
          {/each}
        </ol>
        <p class="help">The merged PDF has {outputPages} pages. To arrange single pages, use Organise PDF pages.</p>
        {#if documents.some((d) => d.info.outlines || d.info.forms || d.info.tagged)}<p class="help">Bookmarks, form fields and accessibility tags aren’t carried into a merged PDF.</p>{/if}
      {:else if mode === "pdf-split"}
        <ol class="pdf-parts" aria-label="Files that will be created">
          {#each parts.slice(0, 60) as [first, last], i}
            {@const [w, h, r] = current?.info.sizes[first - 1] ?? [595, 842, 0]}
            <li style:--doc={hue(current?.id ?? "")}>
              {#if current}{@render sheet(current.id, first, r % 180 ? h : w, r % 180 ? w : h, 0, 52)}{/if}
              <span>File {i + 1}<small>{first === last ? `Page ${first}` : `Pages ${first}–${last}`}</small></span>
            </li>
          {/each}
        </ol>
        {#if parts.length > 60}<p class="help">…and {parts.length - 60} more files.</p>{/if}
      {:else if mode === "pdf-number" || mode === "pdf-watermark"}
        {#if current}
          <PdfStampPreview
            id={current.id}
            sizes={current.info.sizes}
            marked={stampsPage}
            mark={previewMark}
            colour={mode === "pdf-number" ? NUMBER_COLOUR : WATERMARK_COLOUR}
            opacity={mode === "pdf-number" ? 1 : markOpacity / 100}
            unmarked={mode === "pdf-number" ? "The cover isn't numbered." : "This page isn't watermarked."}
          />
          <p class="help">
            {#if mode === "pdf-number"}
              Numbers are drawn on every page of a copy{skipFirst ? ", leaving the cover unnumbered" : ""}. Text stays selectable and the original stays as it is.
            {:else}
              “{markText.trim() || "Your text"}” is stamped {markDiagonal && canTurn ? "diagonally " : ""}on top of {markPages === "all" ? "every page" : "the pages you choose"} of a copy. Fonts installed on this computer cover other languages.
            {/if}
          </p>
        {/if}
      {:else if !boardMode}
        {#if current}
          {@const [w, h, r] = current.info.sizes[0]}
          <div class="pdf-summary">
            {@render sheet(current.id, 1, r % 180 ? h : w, r % 180 ? w : h, 0, 150)}
            <div>
              <strong>{current.name}</strong>
              <p>{plural(current.info.pages, "page")} · {formatBytes(current.info.bytes)} · PDF {current.info.version}</p>
              {#if mode === "pdf-compress"}
                <p class="help">Pictures are re-saved at the level you choose, and the file's structure is packed. Text and drawings stay sharp.</p>
              {:else if mode === "pdf-protect"}
                <p class="help">The copy will need a password to open, using AES-256 encryption. Keep the password safe: it can't be recovered.</p>
              {:else if mode === "pdf-images"}
                <p class="help">
                  Each page is drawn on your computer and saved as a {imageFormat === "png" ? "PNG" : "JPEG"} picture{outputPages > 1 ? "; several pages go into a new folder" : ""}. The PDF stays as it is.
                </p>
                {#if largestImage}<p class="pdf-estimate"><strong>{largestImage.w.toLocaleString()} × {largestImage.h.toLocaleString()} px</strong> {outputPages > 1 ? "largest page" : "picture"} at {dpi} ppi</p>{/if}
              {:else if mode === "pdf-unlock"}
                <p class="help">{current.info.protected ? "The copy opens without a password. Your protected original stays as it is." : "This PDF isn't protected."}</p>
              {:else}
                <dl class="pdf-facts">
                  {#each [["Title", current.info.title], ["Author", current.info.author], ["Subject", current.info.subject], ["Keywords", current.info.keywords], ["Created with", current.info.creator], ["Produced by", current.info.producer]] as [label, value]}
                    <div><dt>{label}</dt><dd>{value || "—"}</dd></div>
                  {/each}
                  <div><dt>XMP metadata</dt><dd>{current.info.xmp ? "Present" : "None"}</dd></div>
                </dl>
              {/if}
            </div>
          </div>
        {/if}
      {:else}
        <div class="pdf-board-toolbar" role="toolbar" aria-label="Page tools">
          <span>{plural(view.length, "page")}{selected.length ? ` · ${selected.length} selected` : ""}</span>
          <button onclick={undo} disabled={busy || !past.length} title={`Undo (${modKey} Z)`} aria-label="Undo">↶</button>
          <button onclick={redo} disabled={busy || !future.length} title={`Redo (Shift ${modKey} Z)`} aria-label="Redo">↷</button>
          {#if selected.length}
            {#if mode !== "pdf-extract"}
              <button onclick={() => turn(targets(), -90)} disabled={busy}>Rotate left</button>
              <button onclick={() => turn(targets(), 90)} disabled={busy}>Rotate right</button>
            {/if}
            {#if mode === "pdf-organize"}
              <button onclick={() => duplicate(targets())} disabled={busy}>Duplicate</button>
              <button onclick={() => discard(targets())} disabled={busy || selected.length >= view.length}>Remove</button>
            {/if}
            <button onclick={() => (selected = [])} disabled={busy}>Clear selection</button>
          {:else}
            {#if mode === "pdf-rotate"}
              <button onclick={() => turn(view.map((p) => p.key), -90)} disabled={busy}>Rotate all left</button>
              <button onclick={() => turn(view.map((p) => p.key), 90)} disabled={busy}>Rotate all right</button>
            {/if}
            <button onclick={() => (selected = view.map((p) => p.key))} disabled={busy}>Select all</button>
          {/if}
          <form class="pdf-pick" onsubmit={(e) => { e.preventDefault(); selectPages(); }}>
            <label>Select<input bind:value={pickText} placeholder="1-3, 8" disabled={busy} aria-label="Select pages by number" /></label>
          </form>
          {#if mode !== "pdf-extract"}<button onclick={resetBoard} disabled={busy || !past.length}>Reset</button>{/if}
        </div>
        <ul class="pdf-pages" class:dragging={drag?.moving} bind:this={list} aria-label="Pages in output order">
          {#each view as page, i (page.key)}
            {@const size = shown(page)}
            {@const picked = selected.includes(page.key)}
            <li
              class="pdf-page-card"
              class:picked
              class:dimmed={mode === "pdf-extract" && selected.length > 0 && !picked}
              class:lifted={drag?.moving && drag.keys.includes(page.key)}
              class:insert-before={drag?.moving && drag.at === i}
              class:insert-after={drag?.moving && drag.at === view.length && i === view.length - 1}
              style:--doc={hue(page.doc)}
              data-index={i}
              onpointerdown={(e) => pointerDown(e, page.key)}
            >
              <button
                class="pdf-sheet"
                aria-pressed={picked}
                aria-label={`Page ${i + 1}: page ${page.page} of ${docName(page.doc)}, ${paperName(page.width, page.height)}${size.turn ? `, turned ${size.turn}°` : ""}`}
                onclick={(e) => click(e, page.key)}
                ondblclick={() => open(i)}
                onkeydown={(e) => { if (e.key === " " && !e.repeat) { e.preventDefault(); void open(i); } }}
                disabled={busy}
              >
                {@render sheet(page.doc, page.page, size.width, size.height, page.rotate, 100)}
                {#if page.rotate}<em class="pdf-turned" aria-hidden="true">↻ {page.rotate}°</em>{/if}
              </button>
              <span class="pdf-page-label">
                <b>{i + 1}</b>
                {#if documents.length > 1 || page.page !== i + 1}<small>{#if documents.length > 1}<i aria-hidden="true"></i>{/if}p.{page.page}</small>{/if}
              </span>
              {#if mode !== "pdf-extract"}
                <div class="pdf-page-actions">
                  <button aria-label={`Rotate page ${i + 1} left`} title="Rotate left" onclick={() => turn(targets(page.key), -90)} disabled={busy}>↺</button>
                  <button aria-label={`Rotate page ${i + 1} right`} title="Rotate right" onclick={() => turn(targets(page.key), 90)} disabled={busy}>↻</button>
                  {#if mode === "pdf-organize"}
                    <button aria-label={`Move page ${i + 1} earlier`} title="Move earlier" onclick={() => moveBy(targets(page.key), -1)} disabled={busy || i === 0}>←</button>
                    <button aria-label={`Move page ${i + 1} later`} title="Move later" onclick={() => moveBy(targets(page.key), 1)} disabled={busy || i === view.length - 1}>→</button>
                    <button aria-label={`Remove page ${i + 1}`} title="Remove" onclick={() => discard(targets(page.key))} disabled={busy || view.length === 1}>×</button>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        <p class="help">
          {mode === "pdf-extract"
            ? "Click pages to keep them. Shift-click selects a range."
            : "Click to select, ⌘ or Ctrl-click to add, Shift-click for a range."}
          {mode === "pdf-organize" ? " Drag to reorder." : ""} Double-click a page to look closer.
        </p>
      {/if}
    </section>

    <section class="pdf-settings" aria-label="PDF settings">
      <div class="settings-head">
        <h2 class="inspector-title">Settings</h2>
        <button class="text-link" onclick={resetSettings} disabled={busy}>Reset</button>
      </div>
      <fieldset disabled={busy}>
        {#if mode === "pdf-split"}
          <div class="segmented" role="radiogroup" aria-label="Split into">
            {#each [["every", "Every page"], ["chunks", "Groups"], ["ranges", "Ranges"]] as [value, label]}
              <label><input type="radio" name="split-mode" {value} bind:group={splitMode} />{label}</label>
            {/each}
          </div>
          {#if splitMode === "chunks"}
            <label class="input-row">Pages per file<input type="number" min="1" max="5000" bind:value={splitSize} /></label>
          {:else if splitMode === "ranges"}
            <label class="input-row">Ranges<input bind:value={rangeText} placeholder="1-3, 4-6, 9" /></label>
            <p class="help">Each range becomes its own PDF.</p>
          {/if}
          <p class="help">{plural(parts.length, "file")}{parts.length > 1 ? ", saved together in a new folder" : ""}.</p>
        {/if}
        {#if mode === "pdf-images"}
          <div class="segmented" role="radiogroup" aria-label="Image format">
            {#each [["png", "PNG"], ["jpeg", "JPEG"]] as [value, label]}
              <label><input type="radio" name="image-format" {value} bind:group={imageFormat} />{label}</label>
            {/each}
          </div>
          <p class="help">{imageFormat === "png" ? "Lossless: sharpest text and line art." : "Smaller files: best for scans and photos."}</p>
          <PresetChoice label="Resolution" bind:value={dpi} presets={resolutions} min={36} max={600} unit="ppi" />
          <div class="segmented" role="radiogroup" aria-label="Pages to save">
            {#each [["all", "All pages"], ["ranges", "Choose pages"]] as [value, label]}
              <label><input type="radio" name="image-pages" {value} bind:group={imagePages} />{label}</label>
            {/each}
          </div>
          {#if imagePages === "ranges"}
            <label class="input-row">Pages<input bind:value={rangeText} placeholder="1-3, 8" /></label>
          {/if}
          <p class="help">{plural(outputPages, "image")}{outputPages > 1 ? ", saved together in a new folder" : ""}.</p>
        {/if}
        {#if mode === "pdf-compress"}
          <div class="pdf-levels" role="radiogroup" aria-label="Compression">
            {#each compressionLevels as option}
              <label class="pdf-level">
                <input type="radio" name="pdf-level" value={option.id} bind:group={level} />
                <span><strong>{option.label}</strong><small>{option.note}</small></span>
              </label>
            {/each}
          </div>
        {/if}
        {#if mode === "pdf-protect"}
          <label class="input-row">Password<input type="password" autocomplete="new-password" bind:value={password} /></label>
          <label class="input-row">Confirm<input type="password" autocomplete="new-password" bind:value={confirm} /></label>
        {/if}
        {#if mode === "pdf-number"}
          <div class="input-row"><span aria-hidden="true">Style</span><ChoiceSelect label="Style" bind:value={numberStyle} options={[{ value: "{n}", label: "3" }, { value: "Page {n}", label: "Page 3" }, { value: "{n} / {total}", label: "3 / 12" }, { value: "Page {n} of {total}", label: "Page 3 of 12" }, { value: "- {n} -", label: "- 3 -" }, { value: "custom", label: "Custom…" }]} /></div>
          {#if numberStyle === "custom"}
            <label class="input-row">Format<input bind:value={numberCustom} maxlength={MAX_FORMAT} placeholder={"Page {n} of {total}"} /></label>
            <p class="help">{"{n}"} is the page number and {"{total}"} the last number.</p>
          {/if}
          <div class="input-row"><span aria-hidden="true">Position</span><ChoiceSelect label="Position" bind:value={numberPosition} options={[...(stampPositions).map(([value, label]) => ({ value: value, label: label }))]} /></div>
          <label class="pdf-quality">Size<input type="range" min="6" max="48" bind:value={numberSize} /><output>{numberSize} pt</output></label>
          <label class="input-row">Start at<input type="number" min="0" max={MAX_START} bind:value={numberStart} /></label>
          <label class="check"><input type="checkbox" bind:checked={skipFirst} /> Don’t number the first page</label>
        {/if}
        {#if mode === "pdf-watermark"}
          <label class="input-row">Text<input bind:value={markText} maxlength={MAX_WATERMARK} placeholder="DRAFT" /></label>
          <label class="pdf-quality">Size<input type="range" min="12" max="200" bind:value={markSize} /><output>{markSize} pt</output></label>
          <label class="pdf-quality">Opacity<input type="range" min="5" max="100" bind:value={markOpacity} /><output>{markOpacity}%</output></label>
          <div class="input-row"><span aria-hidden="true">Position</span><ChoiceSelect label="Position" bind:value={markPosition} options={[...(stampPositions).map(([value, label]) => ({ value: value, label: label }))]} /></div>
          <label class="check"><input type="checkbox" checked={markDiagonal && canTurn} disabled={!canTurn} onchange={(e) => (markDiagonal = e.currentTarget.checked)} /> Diagonal</label>
          {#if !canTurn}<p class="help">Diagonal applies to the centre position only.</p>{/if}
          <div class="segmented" role="radiogroup" aria-label="Pages to watermark">
            {#each [["all", "All pages"], ["ranges", "Choose pages"]] as [value, label]}
              <label><input type="radio" name="mark-pages" {value} bind:group={markPages} />{label}</label>
            {/each}
          </div>
          {#if markPages === "ranges"}
            <label class="input-row">Pages<input bind:value={rangeText} placeholder="1-3, 8" /></label>
          {/if}
        {/if}
        {#if mode === "pdf-properties"}
          <div class="segmented" role="radiogroup" aria-label="Document details">
            {#each [["set", "Edit"], ["remove", "Remove all"], ["keep", "Keep"]] as [value, label]}
              <label><input type="radio" name="pdf-metadata" {value} bind:group={metadata} />{label}</label>
            {/each}
          </div>
          {#if metadata === "set"}
            <label class="input-row">Title<input maxlength="1000" bind:value={details.title} /></label>
            <label class="input-row">Author<input maxlength="1000" bind:value={details.author} /></label>
            <label class="input-row">Subject<input maxlength="1000" bind:value={details.subject} /></label>
            <label class="input-row">Keywords<input maxlength="1000" bind:value={details.keywords} /></label>
            <p class="help">Empty fields are left out. Embedded XMP metadata is removed so it can't contradict these details.</p>
          {:else if metadata === "remove"}
            <p class="help">Removes the title, author, dates, software names and XMP metadata.</p>
          {/if}
        {/if}
        <div class="input-row"><span aria-hidden="true">Save to</span><ChoiceSelect label="Save to" bind:value={destination} options={[{ value: "originals", label: "Beside the original" }, { value: "folder", label: "A folder you choose" }]} /></div>
        {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
        <details class="edit-disclosure">
          <summary>Advanced</summary>
          <label class="input-row">File name<input bind:value={name} placeholder={defaultName ?? (mode === "pdf-split" || mode === "pdf-images" ? "Same as the original" : "Automatic")} maxlength="200" /></label>
          {#if mode === "pdf-images" && imageFormat === "jpeg"}
            <label class="pdf-quality">JPEG quality<input type="range" min="30" max="100" bind:value={imageQuality} /><output>{imageQuality}</output></label>
          {/if}
          {#if mode === "pdf-protect"}
            <label class="check"><input type="checkbox" bind:checked={allowPrint} /> Allow printing</label>
            <label class="check"><input type="checkbox" bind:checked={allowCopy} /> Allow copying text and pictures</label>
            <p class="help">Screen readers can always read the text. Some apps ignore these permissions.</p>
          {/if}
          {#if mode !== "pdf-compress" && mode !== "pdf-images"}
            <label class="check"><input type="checkbox" bind:checked={compress} /> Compress losslessly</label>
          {/if}
          {#if mode !== "pdf-properties" && mode !== "pdf-images"}
            <div class="input-row"><span aria-hidden="true">Document details</span><ChoiceSelect label="Document details" bind:value={metadata} options={[{ value: "keep", label: "Keep" }, { value: "remove", label: "Remove" }]} /></div>
          {/if}
          {#if mode === "pdf-organize" || mode === "pdf-merge" || mode === "pdf-extract" || mode === "pdf-split"}
            <p class="help">Links between kept pages stay. Bookmarks, form fields and accessibility tags are kept when every page of one PDF stays in order.</p>
          {/if}
        </details>
      </fieldset>
      <div class="run-bar">
        {#if problem && documents.length}<p class="help pdf-problem">{problem}</p>{/if}
        <button class="run" disabled={!!problem || busy} onclick={save}>{busy ? "Working…" : runLabel}</button>
        {#if busy}<button class="cancel" onclick={cancel}>Cancel</button>{/if}
        {#if busy && stage === "writing" && total > 1}<progress value={completed} max={total} aria-label="Files written"></progress>{/if}
      </div>
      {#if saved}
        <div class="pdf-saved" bind:this={savedCard}>
          <strong>{saved.name}</strong>
          <p>
            {saved.files > 1 ? `${saved.files} files · ` : ""}{plural(saved.pages, "page")}{saved.protected ? " · Password protected" : ""}
          </p>
          {#if mode === "pdf-compress" && change !== null}
            <div class="pdf-compare" aria-label="Size before and after">
              <span>Before<b>{formatBytes(saved.source_bytes)}</b></span>
              <span class="pdf-compare-bar" style:--after={`${Math.min(100, (saved.bytes / saved.source_bytes) * 100)}%`}><i></i></span>
              <span>After<b>{formatBytes(saved.bytes)}</b></span>
            </div>
            <p class="pdf-saving">
              {change > 0.005 ? `${Math.round(change * 100)}% smaller` : change < -0.005 ? "No smaller: this PDF was already compact" : "About the same size"}
              {saved.images ? ` · ${plural(saved.images, "picture")} re-saved` : ""}
            </p>
          {:else}
            <p>{formatBytes(saved.bytes)}</p>
          {/if}
          <button onclick={() => access("open_result")}>{saved.directory ? "Open folder" : "Open PDF"}</button>
          <button onclick={() => access("reveal_result")}>Show in folder</button>
        </div>
      {/if}
    </section>
  </div>
{/if}
{#if preview && previewPage}
  {@const size = shown(previewPage)}
  <div class="pdf-lightbox" role="dialog" aria-modal="true" aria-label={`Page ${preview.index + 1} preview`}>
    <button class="pdf-lightbox-backdrop" aria-label="Close preview" tabindex="-1" onclick={() => (preview = null)}></button>
    <figure>
      <div class="pdf-lightbox-page" style:aspect-ratio={`${size.width} / ${size.height}`}>
        {#if preview.picture}
          <img
            src={preview.picture}
            alt={`Page ${preview.index + 1}`}
            style:width={previewPage.rotate % 180 ? `${(size.height / size.width) * 100}%` : "100%"}
            style:height={previewPage.rotate % 180 ? `${(size.width / size.height) * 100}%` : "100%"}
            style:transform={`translate(-50%, -50%) rotate(${previewPage.rotate}deg)`}
          />
        {:else}<span class="pdf-lightbox-wait">{preview.loading ? "Drawing the page…" : "This page couldn't be drawn."}</span>{/if}
      </div>
      <figcaption>
        <button aria-label="Previous page" disabled={preview.index === 0} onclick={() => open(preview!.index - 1)}>‹</button>
        <span>Page {preview.index + 1} of {view.length}<small>{docName(previewPage.doc)} · p.{previewPage.page}</small></span>
        <button aria-label="Next page" disabled={preview.index >= view.length - 1} onclick={() => open(preview!.index + 1)}>›</button>
        <button class="pdf-lightbox-close" onclick={() => (preview = null)}>Close</button>
      </figcaption>
    </figure>
  </div>
{/if}
<p class="pdf-status" role="status" aria-live="polite">{status}</p>
