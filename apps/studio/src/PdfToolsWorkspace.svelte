<script module lang="ts">
  import type { SelectedItem } from "./SelectionBar.svelte";
  /** The chosen files as a section page shows them, with what went wrong while adding. */
  export type CatalogSelection = { items: SelectedItem[]; problems: string[]; status: string; choosing: boolean; confirming: boolean };
  export const nothingChosen = (): CatalogSelection => ({ items: [], problems: [], status: "", choosing: false, confirming: false });
</script>

<script lang="ts">
  import MarkIcon from "./MarkIcon.svelte";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import PanelHead from "./PanelHead.svelte";
  import ResetButton from "./workspace/ResetButton.svelte";
  import type { ManagerItem } from "./FileManager.svelte";
  import { intoView } from "./intoView";
  import { outputDefault, startDestination } from "./outputDefault.svelte";
  import SliderField from "./SliderField.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import PresetCards from "./controls/PresetCards.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import TextField from "./controls/TextField.svelte";
  import ColorField from "./controls/ColorField.svelte";
  import Advanced from "./controls/Advanced.svelte";
  import AnchorPicker from "./AnchorPicker.svelte";
  import { parseHex } from "./combine";
  import DropStart from "./DropStart.svelte";
  import { ended, explain } from "./errors";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import ResultView from "./workspace/ResultView.svelte";
  import PresetChoice from "./PresetChoice.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";
  import DocumentPreview from "./DocumentPreview.svelte";
  import { watchSize } from "./watchSize";
  import PageViewer, { type ViewPage } from "./PageViewer.svelte";
  import PdfMarks from "./PdfMarks.svelte";
  import PdfEditor, { type EditorLeft } from "./PdfEditor.svelte";
  import { ToolMemory } from "./toolMemory";
  import {
    MAX_FORMAT,
    MAX_START,
    MAX_WATERMARK,
    pageNumberText,
    placeMark,
    textWidth,
    watermarkMarks,
  } from "./pdfStamp";
  import { percentSmaller } from "./files";
  import registry from "./toolRegistry.json";
  import { modKey } from "./interfaceScale";
  import {
    type CompressionLevel,
    type PdfDocument,
    type PdfPage,
    type PdfRun,
    compressionLevels,
    blankPage,
    copyPage,
    formatBytes,
    moveKeys,
    pagesIn,
    pagesOf,
    paperName,
    parseRanges,
    positionsOf,
    rangeKeys,
    shown,
    splitParts,
    toBlanks,
    type SplitMode,
    syncBoard,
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
    /** What a merge, split or extract renamed or could not carry over. */
    notes?: string[];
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
    browsing = false,
    catalogSelection = $bindable(nothingChosen()),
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
    browsing?: boolean;
    catalogSelection?: CatalogSelection;
    busy?: boolean;
    onsaved?: (record: PdfSaveRecord) => void;
  } = $props();

  const tool = $derived(registry.find((t) => t.id === mode));
  /** Tools that work on one document at a time. */
  const single = $derived(!["pdf-organize", "pdf-merge"].includes(mode));
  const boardMode = $derived(["pdf-organize", "pdf-extract", "pdf-rotate"].includes(mode));

  const editModes = ["pdf-sign", "pdf-fill", "pdf-redact", "pdf-image-watermark", "pdf-resize"];
  const editing = $derived(editModes.includes(mode));
  let editorReset = $state(0);
  function recordEdit(done: PdfSaved) {
    if (current && tool) onsaved?.({ mode, title: tool.title, documents: [current], saved: done });
  }

  let documents = $state<PdfDocument[]>([]);
  let board = $state<PdfPage[]>([]);
  let activeId = $state("");
  let docPages = $state<PdfPage[]>([]);
  let selected = $state<string[]>([]);
  const selectedKeys = $derived(new Set(selected));
  let anchor = $state("");
  let mergeOrder = $state<string[]>([]);
  let locked = $state<{ id: string; name: string; password: string; error: string; opening: boolean }[]>([]);

  let splitMode = $state<SplitMode>("every");
  let splitMb = $state(10);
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
  let pickError = $state("");
  let filesOpen = $state(false);
  let settingsOpen = $state(true);
  let editorError = $state("");
  const thumbnailSizes = [96, 128, 168] as const;
  let thumbnailSize = $state(1);
  let viewportWidth = $state(window.innerWidth);
  const thumbnailBox = $derived(Math.round(thumbnailSizes[thumbnailSize] * Math.max(1, Math.min(1.75, viewportWidth / 1440))));
  let metadata = $state<"keep" | "remove" | "set">("keep");
  let details = $state({ title: "", author: "", subject: "", keywords: "" });
  let compress = $state(true);
  let level = $state<CompressionLevel>("balanced");
  let password = $state("");
  let confirm = $state("");
  let allowPrint = $state(true);
  let allowCopy = $state(true);
  let allowEdit = $state(false);
  let ownerPassword = $state("");
  let bookmarks = $state(true);
  let bookmarkPerFile = $state(false);
  // Headers and footers
  const margins = [["header", "Header"], ["footer", "Footer"]] as const;
  const sides = [["left", "left"], ["center", "centre"], ["right", "right"]] as const;
  const noText = () => ({ header: { left: "", center: "", right: "" }, footer: { left: "", center: "", right: "" } });
  let running = $state(noText());
  let runningSize = $state(10);
  let runningMargin = $state(28);
  let runningColour = $state("#000000");
  let runningDate = $state("");
  const today = () => {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
  };
  const runningText = (text: string, page: number) =>
    text
      .replaceAll("{n}", String(page))
      .replaceAll("{total}", String(current?.info.pages ?? 1))
      .replaceAll("{file}", current?.name.replace(/\.pdf$/i, "") ?? "")
      .replaceAll("{date}", runningDate || today());
  const bookmarkModes = ["pdf-organize", "pdf-merge", "pdf-extract", "pdf-split"];
  let numberColour = $state("#000000");
  let markColour = $state("#808080");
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
  let markTurn = $state<"straight" | "diagonal" | "angle">("diagonal");
  let markAngle = $state(45);
  let markTile = $state(false);
  let markGap = $state(80);
  let markUnder = $state(false);
  // Bates numbering
  let batesPrefix = $state("");
  let batesSuffix = $state("");
  let batesDigits = $state(6);
  let markPosition = $state("center");
  let markPages = $state<"all" | "ranges">("all");
  let name = $state("");
  let destination = $state<"originals" | "folder">(startDestination());
  let directory = $state<{ id: string; name: string } | null>(outputDefault.folder);

  let choosing = $state(false);
  let dropHover = $state(0);
  let error = $state("");
  let notices = $state<string[]>([]);
  let status = $state("");
  $effect(() => {
    if (!browsing) return;
    catalogSelection = {
      items: [
        ...documents.map(managerItem),
        ...locked.map((doc) => ({ id: doc.id, name: doc.name, kind: "PDF", meta: "Needs its password" })),
      ],
      problems: [...(error ? [error] : []), ...notices],
      status: choosing || confirmClear ? status : "",
      choosing,
      confirming: confirmClear,
    };
  });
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
        if (preview?.loading) {
          await new Promise((resolve) => setTimeout(resolve, 150));
          continue;
        }
        const pages = [...wanted]
          .filter((k) => k.startsWith(`${doc}:`))
          .slice(0, 8)
          .map((k) => Number(k.slice(doc.length + 1)));
        try {
          const drawn = await invoke<Picture[]>("pdf_pages", { id: doc, pages, maxEdge: 240 });
          const returned = new Map(drawn.map((p) => [p.page, p.picture]));
          for (const page of pages) {
            if (!returned.has(page) && returned.size) continue;
            const key = pictureKey(doc, page);
            if (documents.some((d) => d.id === doc)) pictures[key] = returned.get(page) ?? "";
            wanted.delete(key);
          }
        } catch (e) {
          if (String(e).includes("still drawing")) {
            await new Promise((r) => setTimeout(r, 150));
            continue;
          }
          for (const p of pages) {
            if (documents.some((d) => d.id === doc)) pictures[pictureKey(doc, p)] = "";
            wanted.delete(pictureKey(doc, p));
          }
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
    const ids = new Set(next.map((d) => d.id));
    const before = new Set(documents.map((d) => d.id));
    const changed = ids.size !== before.size || [...ids].some((id) => !before.has(id));
    if (changed) {
      const nextBoard = syncBoard(board, documents, next);
      if (mode === "pdf-organize") updateSelection(selected, anchor, nextBoard);
      board = nextBoard;
      for (const key of Object.keys(pictures)) {
        if (!ids.has(key.slice(0, key.lastIndexOf(":")))) delete pictures[key];
      }
      past = [];
      future = [];
    }
    mergeOrder = [...mergeOrder.filter((id) => ids.has(id)), ...[...ids].filter((id) => !before.has(id))];
    documents = next;
    if (!ids.has(activeId)) activeId = next.at(-1)?.id ?? "";
    for (const key of editors.keys()) if (!ids.has(key.slice(0, key.lastIndexOf(":")))) editors.delete(key);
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
  /** The pages a range box opens with. */
  const usualRange = (doc: PdfDocument | undefined) => (doc ? `1-${Math.min(doc.info.pages, 3)}` : "");
  /** Every setting back to how a tool opens; files, page edits and the output folder stay. */
  /** Counts resets, so a control with a state of its own, such as an open Custom, starts over too. */
  let resets = $state(0);
  function resetSettings() {
    resets++;
    splitMode = "every";
    splitSize = 2;
    splitMb = 10;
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
    allowEdit = false;
    ownerPassword = "";
    bookmarks = true;
    bookmarkPerFile = false;
    running = noText();
    runningSize = 10;
    runningMargin = 28;
    runningColour = "#000000";
    runningDate = "";
    numberColour = "#000000";
    markColour = "#808080";
    numberStyle = "{n}";
    numberCustom = "Page {n}";
    numberPosition = "bottom_center";
    numberSize = 11;
    numberStart = 1;
    skipFirst = false;
    markText = "CONFIDENTIAL";
    markSize = 60;
    markOpacity = 25;
    markTurn = "diagonal";
    markAngle = 45;
    markTile = false;
    markGap = 80;
    markUnder = false;
    batesPrefix = "";
    batesSuffix = "";
    batesDigits = 6;
    markPosition = "center";
    markPages = "all";
    name = "";
    saved = null;
  }
  /** The Reset button: page edits and the files stay. */
  function resetTool() {
    resetSettings();
    rangeText = usualRange(current);
    destination = startDestination();
    directory = outputDefault.folder ?? directory;
    error = "";
  }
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
    if (mode !== "pdf-organize") updateSelection([], "");
    rangeText = usualRange(doc);
    if (doc && pages) {
      pickText = pages;
      if (mode === "pdf-split" || mode === "pdf-images") rangeText = pages;
      if (mode === "pdf-images") imagePages = "ranges";
      // Select once the page board shows this document.
      void tick().then(() => { if (boardMode) selectPages(); });
    }
    if (mode !== "pdf-organize") {
      past = [];
      future = [];
    }
    if (doc) {
      details = {
        title: doc.info.title ?? "",
        author: doc.info.author ?? "",
        subject: doc.info.subject ?? "",
        keywords: doc.info.keywords ?? "",
      };
    }
  }
  let drops: Channel<DropUpdate> | undefined;
  let listening = $state(false);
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
    // Commands can overtake each other, and PDFs sent before this one arrives have no listener.
    void invoke("subscribe_pdf_drop", { updates: drops }).then(() => (listening = true)).catch(() => {});
    const updateWidth = () => (viewportWidth = window.innerWidth);
    window.addEventListener("resize", updateWidth);
    window.addEventListener("keydown", shortcut);
    return () => {
      window.removeEventListener("resize", updateWidth);
      window.removeEventListener("keydown", shortcut);
      cancelDrag();
      void invoke("enable_pdf_drop", { enabled: false }).catch(() => {});
    };
  });
  $effect(() => {
    const enabled = (shown_ || browsing) && !busy && !choosing;
    if (!listening) return;
    void invoke("enable_pdf_drop", { enabled, landing: browsing }).catch(() => {});
    if (!enabled) dropHover = 0;
  });

  export async function choose(append: boolean) {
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
  export async function clearAll() {
    if (busy || choosing) return;
    if (boardMode && edited && !saved && !confirmClear) {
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
    if (busy || choosing) return;
    choosing = true;
    try {
      sync(await invoke<PdfDocument[]>("remove_pdf", { id }));
      saved = null;
    } catch (e) {
      error = explain(e);
    } finally {
      choosing = false;
    }
  }
  async function folder() {
    try {
      directory = (await invoke<typeof directory>("choose_output_directory")) ?? directory;
    } catch (e) {
      error = explain(e);
    }
  }

  // Page board editing, with undo ------------------------------------------------
  type Snapshot = { pages: PdfPage[]; selected: string[]; anchor: string };
  let past = $state<Snapshot[]>([]);
  let future = $state<Snapshot[]>([]);
  const view = $derived(mode === "pdf-organize" ? board : docPages);
  const edited = $derived.by(() => {
    if (mode !== "pdf-organize") return view.some((page) => page.rotate !== 0);
    if (view.length !== documents.reduce((total, doc) => total + doc.info.pages, 0)) return true;
    let index = 0;
    for (const doc of documents) {
      for (let page = 1; page <= doc.info.pages; page++, index++) {
        const item = view[index];
        if (item.doc !== doc.id || item.page !== page || item.rotate !== 0) return true;
      }
    }
    return false;
  });
  const snapshot = (): Snapshot => ({ pages: view, selected, anchor });
  function updateSelection(keys: string[], nextAnchor: string, pages = view) {
    const available = new Set(pages.map((p) => p.key));
    selected = keys.filter((key) => available.has(key));
    anchor = available.has(nextAnchor) ? nextAnchor : "";
    pickText = positionsOf(pages, new Set(selected));
    pickError = "";
    if (mode === "pdf-extract") saved = null;
  }
  function applyView(next: PdfPage[], keys: string[], nextAnchor: string, message: string) {
    if (mode === "pdf-organize") board = next;
    else docPages = next;
    updateSelection(keys, nextAnchor, next);
    saved = null;
    status = message;
  }
  function setView(next: PdfPage[], message: string, keys = selected, nextAnchor = anchor) {
    if (view.length === next.length && view.every((page, index) => page === next[index])) return;
    past = [...past.slice(-99), snapshot()];
    future = [];
    applyView(next, keys, nextAnchor, message);
  }
  function undo() {
    const last = past.at(-1);
    if (!last) return;
    future = [...future, snapshot()];
    past = past.slice(0, -1);
    applyView(last.pages, last.selected, last.anchor, "Undone.");
  }
  function redo() {
    const next = future.at(-1);
    if (!next) return;
    past = [...past, snapshot()];
    future = future.slice(0, -1);
    applyView(next.pages, next.selected, next.anchor, "Redone.");
  }
  const targets = (key?: string) =>
    key && !selectedKeys.has(key) ? [key] : selected;
  function turn(keys: string[], degrees: number) {
    if (!keys.length) return;
    const turning = new Set(keys);
    setView(
      view.map((p) => (turning.has(p.key) ? { ...p, rotate: (p.rotate + degrees + 360) % 360 } : p)),
      `${plural(keys.length, "page")} rotated ${degrees > 0 ? "right" : "left"}.`,
    );
  }
  function discard(keys: string[]) {
    if (!keys.length || keys.length >= view.length) return;
    const removed = new Set(keys);
    setView(view.filter((p) => !removed.has(p.key)), `${plural(keys.length, "page")} removed.`);
  }
  function duplicate(keys: string[]) {
    if (!keys.length || view.length + keys.length > 50000) return;
    const copies = new Set(keys);
    const list: PdfPage[] = [];
    for (const p of view) {
      list.push(p);
      if (copies.has(p.key)) list.push(copyPage(p));
    }
    setView(list, `${plural(keys.length, "page")} duplicated.`);
  }
  /** Adds an empty page after the last selected page, or at the end. */
  function insertBlank() {
    if (view.length >= 50000) return;
    let at = view.length;
    if (selected.length) at = view.reduce((last, p, i) => (selectedKeys.has(p.key) ? i + 1 : last), at);
    const added = blankPage(view[Math.max(0, at - 1)]);
    setView([...view.slice(0, at), added, ...view.slice(at)], `Blank page added at position ${at + 1}.`, [added.key], added.key);
  }
  function moveBy(keys: string[], offset: number) {
    const moving = new Set(keys);
    const first = view.findIndex((p) => moving.has(p.key));
    const rest = view.length - moving.size;
    const to = Math.max(0, Math.min(rest, first + offset));
    if (to === first) return;
    setView(moveKeys(view, keys, to), `Moved to position ${to + 1}.`);
  }
  function click(event: MouseEvent, key: string) {
    if (event.detail > 1) return;
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    const add = event.metaKey || event.ctrlKey;
    if (event.shiftKey && anchor) {
      const range = rangeKeys(view, anchor, key);
      updateSelection(add ? [...new Set([...selected, ...range])] : range, anchor);
    } else if (add || mode === "pdf-extract") {
      updateSelection(selectedKeys.has(key) ? selected.filter((k) => k !== key) : [...selected, key], key);
    } else {
      updateSelection(selected.length === 1 && selected[0] === key ? [] : [key], key);
    }
  }
  function selectPages() {
    if (!current) return;
    if (!pickText.trim()) {
      updateSelection([], "");
      return;
    }
    const ranges = parseRanges(pickText, view.length);
    if (typeof ranges === "string") {
      pickError = ranges;
      return;
    }
    const keys = pagesIn(ranges).map((position) => view[position - 1].key);
    updateSelection(keys, keys[0]);
  }
  function resetBoard() {
    setView(mode === "pdf-organize" ? documents.flatMap(pagesOf) : current ? pagesOf(current) : [], "Pages reset to the original order.", [], "");
  }
  const managerItems = $derived<ManagerItem[]>((mode === "pdf-merge" ? mergeOrder.map((id) => documents.find((d) => d.id === id)).filter((d) => !!d) : documents).map(managerItem));
  function managerItem(doc: PdfDocument): ManagerItem {
    return { id: doc.id, name: doc.name, kind: "PDF", meta: `${plural(doc.info.pages, "page")} · ${formatBytes(doc.info.bytes)}${doc.info.protected ? " · Unlocked" : ""}` };
  }
  /** Takes one file off the list on the PDF page, opened or still locked. */
  export function removeOne(id: string) {
    if (locked.some((l) => l.id === id)) locked = locked.filter((l) => l.id !== id);
    else void remove(id);
  }
  async function removeMany(ids: string[]) { for (const id of ids) await remove(id); }
  function moveDocumentTo(id: string, to: number) {
    const list = [...mergeOrder];
    const from = list.indexOf(id);
    if (from < 0 || to < 0 || to >= list.length || from === to) return;
    list.splice(to, 0, ...list.splice(from, 1));
    mergeOrder = list;
    saved = null;
    status = `${docName(id)} is now file ${to + 1}.`;
  }

  // Pointer reordering: works the same in every system webview -------------------
  let list = $state<HTMLElement | null>(null);
  // A long document keeps only the cards near the view in the window. A short one
  // keeps them all, so every page can be reached with Tab and find in page.
  const keepAll = 150;
  /** What scrolls the pages: the board around them, or the window when it is small. */
  function scroller(): HTMLElement {
    for (let e = list; e; e = e.parentElement) if (/auto|scroll/.test(getComputedStyle(e).overflowY)) return e;
    return document.documentElement;
  }
  let grid = $state({ columns: 5, row: 200, top: 0, height: 800 });
  const windowed = $derived(boardMode && view.length > keepAll);
  const cards = $derived.by(() => {
    if (!windowed) return { from: 0, to: view.length, above: 0, below: 0 };
    const { columns, row, top, height } = grid, rows = Math.ceil(view.length / columns);
    const first = Math.max(0, Math.min(rows - 1, Math.floor(top / row) - 2)), last = Math.min(rows, Math.ceil((top + height) / row) + 2);
    return { from: first * columns, to: Math.min(view.length, last * columns), above: first * row, below: Math.max(0, rows - last) * row };
  });
  function visiblePart() {
    const box = list!.getBoundingClientRect(), around = scroller().getBoundingClientRect();
    const from = Math.max(0, around.top), to = Math.min(window.innerHeight, around.bottom);
    return { top: Math.max(0, from - box.top), height: Math.max(0, to - Math.max(from, box.top)) };
  }
  function measureGrid() {
    if (!list || !windowed) return;
    const style = getComputedStyle(list), card = list.querySelector<HTMLElement>(".pdf-page-card");
    if (!card) return;
    const next = { columns: style.gridTemplateColumns.split(" ").length, row: card.getBoundingClientRect().height + (parseFloat(style.rowGap) || 0), ...visiblePart() };
    if ((Object.keys(next) as (keyof typeof next)[]).some((k) => Math.abs(next[k] - grid[k]) > 0.01)) grid = next;
  }
  $effect(() => {
    void [thumbnailBox, view.length];
    if (!list || !windowed) return;
    const node = scroller(), stop = watchSize(node, () => measureGrid());
    // Scrolling doesn't bubble; capturing it here also covers the window itself.
    window.addEventListener("scroll", measureGrid, { capture: true, passive: true });
    return () => { stop(); window.removeEventListener("scroll", measureGrid, { capture: true }); };
  });
  /** Puts the card of a position in the window and returns it. */
  async function cardAt(index: number) {
    if (windowed && list && (index < cards.from || index >= cards.to)) {
      const node = scroller();
      node.scrollTop += list.getBoundingClientRect().top + Math.floor(index / grid.columns) * grid.row - Math.max(0, node.getBoundingClientRect().top) - 12;
      measureGrid();
      await tick();
    }
    return list?.querySelector<HTMLElement>(`.pdf-page-card[data-index="${index}"]`) ?? null;
  }
  let drag = $state<{ keys: string[]; x: number; y: number; moving: boolean; at: number; pointer: number; clientX: number; clientY: number } | null>(null);
  let dragFrame: number | null = null;
  let suppressClick = false;
  function pointerDown(event: PointerEvent, key: string) {
    if (event.button !== 0 || !event.isPrimary || drag || busy || mode !== "pdf-organize" || !(event.target as Element).closest(".pdf-sheet")) return;
    drag = { keys: targets(key), x: event.clientX, y: event.clientY, moving: false, at: -1, pointer: event.pointerId, clientX: event.clientX, clientY: event.clientY };
    window.addEventListener("pointermove", pointerMove);
    window.addEventListener("pointerup", pointerUp);
    window.addEventListener("pointercancel", pointerCancel);
    window.addEventListener("blur", cancelDrag);
  }
  function pointerMove(event: PointerEvent) {
    if (!drag || !list || drag.pointer !== event.pointerId) return;
    if (!drag.moving && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 6) return;
    drag.clientX = event.clientX;
    drag.clientY = event.clientY;
    drag.moving = true;
    updateDrop();
    if (dragFrame === null) {
      scrolledAt = performance.now();
      dragFrame = requestAnimationFrame(scrollWhileDragging);
    }
  }
  function updateDrop() {
    if (!drag || !list) return;
    const { clientX, clientY } = drag;
    const area = list.getBoundingClientRect();
    if (clientX < area.left || clientX > area.right || clientY < area.top || clientY > area.bottom) {
      drag.at = -1;
      return;
    }
    // Read card geometry rather than the element under the pointer: during a
    // drag the lifted card and its controls can obscure the intended target.
    const cards = [...list.querySelectorAll<HTMLElement>(".pdf-page-card[data-index]")];
    const direct = cards.find((card) => {
      const box = card.getBoundingClientRect();
      return clientX >= box.left && clientX <= box.right && clientY >= box.top && clientY <= box.bottom;
    });
    const nearest = direct ?? cards.reduce<HTMLElement | null>((best, card) => {
      const box = card.getBoundingClientRect();
      const distance = Math.hypot(Math.max(box.left - clientX, 0, clientX - box.right), Math.max(box.top - clientY, 0, clientY - box.bottom));
      if (!best) return card;
      const old = best.getBoundingClientRect();
      const oldDistance = Math.hypot(Math.max(old.left - clientX, 0, clientX - old.right), Math.max(old.top - clientY, 0, clientY - old.bottom));
      return distance < oldDistance ? card : best;
    }, null);
    if (!nearest) { drag.at = -1; return; }
    const box = nearest.getBoundingClientRect();
    drag.at = Number(nearest.dataset.index) + Number(clientX >= box.left + box.width / 2);
  }
  let scrolledAt = 0;
  function scrollWhileDragging(now = performance.now()) {
    // By time, not by frame: the same speed on a slow computer and on a 120 Hz screen.
    const frames = Math.min(15, (now - scrolledAt) / (1000 / 60));
    scrolledAt = now;
    dragFrame = null;
    if (!drag?.moving || !list) return;
    const node = scroller(), area = node.getBoundingClientRect();
    const { left, right } = area, top = Math.max(0, area.top), bottom = Math.min(window.innerHeight, area.bottom);
    const { clientX, clientY } = drag;
    if (clientX >= left && clientX <= right && clientY >= top && clientY <= bottom) {
      const edge = 28;
      const speed = clientY < top + edge ? clientY - top - edge : clientY > bottom - edge ? clientY - bottom + edge : 0;
      if (speed) {
        node.scrollTop += speed * frames;
        updateDrop();
      }
    }
    dragFrame = requestAnimationFrame(scrollWhileDragging);
  }
  function pointerUp(event: PointerEvent) {
    if (drag?.pointer !== event.pointerId) return;
    if (drag?.moving && drag.at >= 0) {
      const keys = drag.keys;
      const moving = new Set(keys);
      const before = view.slice(0, drag.at).filter((p) => !moving.has(p.key)).length;
      suppressClick = true;
      setTimeout(() => (suppressClick = false), 0);
      if (mode === "pdf-organize") setView(moveKeys(view, keys, before), `${plural(keys.length, "page")} moved to position ${before + 1}.`);
    }
    cancelDrag();
  }
  function pointerCancel(event: PointerEvent) {
    if (drag?.pointer === event.pointerId) cancelDrag();
  }
  function cancelDrag() {
    drag = null;
    if (dragFrame !== null) cancelAnimationFrame(dragFrame);
    dragFrame = null;
    window.removeEventListener("pointermove", pointerMove);
    window.removeEventListener("pointerup", pointerUp);
    window.removeEventListener("pointercancel", pointerCancel);
    window.removeEventListener("blur", cancelDrag);
  }

  // Large page preview -------------------------------------------------------------
  let preview = $state<{ key: string; picture: string; loading: boolean } | null>(null);
  let previewRequest = 0;
  let previewTrigger: HTMLElement | null = null;
  const previewIndex = $derived(preview ? view.findIndex((page) => page.key === preview?.key) : -1);
  const previewPage = $derived(view[previewIndex]);
  function closePreview() {
    previewRequest++;
    preview = null;
    const trigger = previewTrigger;
    previewTrigger = null;
    if (trigger) void tick().then(() => {
      if (!preview && shown_ && trigger.isConnected) trigger.focus({ preventScroll: true });
    });
  }
  function modal(node: HTMLDialogElement) {
    node.showModal();
    node.querySelector<HTMLButtonElement>(".pdf-lightbox-close")?.focus();
    return { destroy: () => node.close() };
  }
  $effect(() => {
    if (preview && (!previewPage || !shown_)) untrack(closePreview);
  });
  async function open(index: number) {
    const page = view[index];
    if (!page) return;
    // The page opened with a click may not hold the focus (WebKit), so go back to its own button.
    if (!preview) {
      const card = await cardAt(index);
      const focused = document.activeElement;
      previewTrigger = card?.contains(focused) ? (focused as HTMLElement) : (card?.querySelector<HTMLElement>("button.pdf-sheet, .pdf-sheet button, button") ?? null);
    }
    const request = ++previewRequest;
    if (page.blank) {
      preview = { key: page.key, picture: "", loading: false };
      return;
    }
    const fallback = pictures[pictureKey(page.doc, page.page)] ?? "";
    preview = { key: page.key, picture: fallback, loading: true };
    const edge = Math.min(2048, Math.round(Math.min(window.innerHeight - 160, 1200) * (window.devicePixelRatio || 1)));
    while (previewRequest === request) {
      try {
        const [drawn] = await invoke<Picture[]>("pdf_pages", { id: page.doc, pages: [page.page], maxEdge: Math.max(320, edge) });
        if (previewRequest === request) preview = { key: page.key, picture: drawn?.picture ?? fallback, loading: false };
        return;
      } catch (e) {
        if (String(e).includes("still drawing")) {
          await new Promise((resolve) => setTimeout(resolve, 150));
          continue;
        }
        if (previewRequest === request) preview = { key: page.key, picture: fallback, loading: false };
        return;
      }
    }
  }
  function previewKeys(event: KeyboardEvent) {
    if (event.key === "ArrowRight" && previewIndex < view.length - 1) void open(previewIndex + 1);
    else if (event.key === "ArrowLeft" && previewIndex > 0) void open(previewIndex - 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function shortcut(event: KeyboardEvent) {
    // The board itself counts: WebKit does not focus a clicked button, so after a
    // click on Undo or Rotate the keys arrive at the board around it.
    const inside = event.target instanceof Element && !!list && event.target.closest(".pdf-board")?.contains(list);
    if (!shown_ || busy || event.defaultPrevented || preview || !inside) return;
    const field = (event.target as Element)?.closest?.("input, textarea, select, [contenteditable]");
    const command = event.metaKey || event.ctrlKey;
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
      updateSelection(view.map((p) => p.key), anchor);
    } else if ((event.key === "Delete" || event.key === "Backspace") && mode === "pdf-organize" && selected.length) {
      event.preventDefault();
      discard(selected);
    } else if (event.key === "Escape" && selected.length) {
      updateSelection([], "");
    }
  }

  // Request ---------------------------------------------------------------------
  const ranges = $derived(current ? parseRanges(rangeText, current.info.pages) : "Choose a PDF.");
  const parts = $derived(
    current && !(splitMode === "ranges" && typeof ranges === "string")
      ? splitParts(splitMode, current.info.pages, Math.max(1, Math.floor(splitSize) || 1), typeof ranges === "string" ? [] : ranges, current.info.chapters)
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
        return toRuns(docPages.filter((p) => selectedKeys.has(p.key)));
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
  // The pages on show -----------------------------------------------------------
  const pagesToView = (doc: PdfDocument): ViewPage[] =>
    doc.info.sizes.map(([w, h, r], i) => ({ id: doc.id, page: i + 1, width: r % 180 ? h : w, height: r % 180 ? w : h }));
  /** Merge and split show either the files or the pages they are made of. */
  let readThrough = $state(false);
  let partsShown = $state(60);
  let viewFocus = $state.raw<{ index: number } | undefined>();
  const viewPages = $derived.by((): ViewPage[] => {
    if (mode === "pdf-merge") {
      const all = mergeOrder.flatMap((id) => documents.filter((d) => d.id === id).flatMap((d) => pagesToView(d).map((p) => ({ ...p, name: d.name }))));
      return all.map(({ name, ...p }, i) => ({ ...p, label: `Page ${i + 1} of ${all.length} · ${name}, page ${p.page}` }));
    }
    if (!current) return [];
    const all = pagesToView(current);
    if (mode === "pdf-split" && splitMode !== "size")
      return parts.flatMap(([first, last], i) => all.slice(first - 1, last).map((p) => ({ ...p, label: `File ${i + 1} of ${parts.length} · page ${p.page}` })));
    if (mode === "pdf-images" && imagePages === "ranges") return imagePageList.map((n) => ({ ...all[n - 1], label: `Page ${n}` }));
    return all;
  });
  function readFrom(index: number) {
    readThrough = true;
    viewFocus = { index };
  }
  const runningOn = $derived.by(() => {
    const [size, margin] = [runningSize, runningMargin], texts = $state.snapshot(running);
    return (page: number) =>
      skipFirst && page === 1 ? [] : margins.flatMap(([edge]) => sides.flatMap(([side]) => (texts[edge][side].trim() ? [{ edge, side, size, margin, text: runningText(texts[edge][side], page) }] : [])));
  });
  // Choosing pages brings the first of them into view.
  $effect(() => {
    if (mode !== "pdf-watermark" && mode !== "pdf-number") return;
    const marked = stampsPage, count = current?.info.pages ?? 0;
    untrack(() => {
      if (!count || marked(viewAt + 1)) return;
      for (let n = 1; n <= count; n++) if (marked(n)) return void (viewFocus = { index: n - 1 });
    });
  });
  let viewAt = $state(0);
  /** A saved PDF whose pages can be shown in place of the source's. */
  const savedPages = $derived(saved && saved.files === 1 && !saved.protected && !boardMode && mode !== "pdf-images" && mode !== "pdf-split" ? saved : null);
  /** Merged pages come from several files, so there is nothing to compare them with. */
  const savedBefore = $derived(savedPages && mode !== "pdf-merge" && current ? pagesToView(current).map(({ id, page }) => ({ id, page })) : undefined);

  const outputPages = $derived(
    mode === "pdf-images"
      ? imagePageList.length
      : mode === "pdf-split" ? parts.reduce((n, [a, b]) => n + b - a + 1, 0) : runs.reduce((n, r) => n + r.last - r.first + 1, mode === "pdf-organize" ? toBlanks(board).length : 0),
  );
  const problem = $derived.by(() => {
    if (!documents.length) return locked.length ? "Enter the password to open the PDF." : "Choose a PDF to begin.";
    if (mode === "pdf-merge" && documents.length < 2) return "Add at least two PDFs to merge.";
    if (mode === "pdf-extract" && !selected.length) return "Select the pages to keep.";
    if (mode === "pdf-rotate" && !docPages.some((p) => p.rotate)) return "Rotate at least one page.";
    if (mode === "pdf-split" && splitMode === "ranges" && typeof ranges === "string") return ranges;
    if (mode === "pdf-split" && splitMode === "bookmarks" && !current?.info.chapters?.length) return "This PDF has no bookmarks to split at.";
    if (mode === "pdf-split" && splitMode === "size" && !(splitMb >= 0.05)) return "Use at least 0.05 MB per file.";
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
      if (!startValid) return "Start numbering at a number from 0 to 999,999,999.";
    }
    if (mode === "pdf-header-footer") {
      const texts = margins.flatMap(([m]) => sides.map(([s]) => running[m][s]));
      if (!texts.some((t) => t.trim())) return "Enter header or footer text.";
      if (texts.some((t) => [...t].length > 200)) return "Each text is up to 200 characters.";
      if (markPages === "ranges" && typeof ranges === "string") return ranges;
    }
    if (mode === "pdf-protect" && new TextEncoder().encode(ownerPassword).length > 127) return "Use a shorter owner password.";
    if (mode === "pdf-watermark") {
      if (!markText.trim()) return "Enter the watermark text.";
      if ([...markText.trim()].length > MAX_WATERMARK) return `Use watermark text of at most ${MAX_WATERMARK} characters.`;
      if (markPages === "ranges" && typeof ranges === "string") return ranges;
    }
    if (mode !== "pdf-split" && mode !== "pdf-images" && !runs.length) return mode === "pdf-organize" ? "Keep at least one page from a PDF." : "Keep at least one page.";
    if (outputPages > 50000) return "A PDF can have up to 50,000 pages.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (name.trim() && /[\\/:*?"<>|]/.test(name)) return "Use a file name without slashes or reserved characters.";
    return "";
  });
  const bates = $derived(numberStyle === "bates");
  const numberFormat = $derived(bates ? `${batesPrefix}{n}${batesSuffix}` : numberStyle === "custom" ? numberCustom : numberStyle);
  const numberDigits = $derived(bates ? Math.max(1, Math.min(12, Math.floor(batesDigits) || 1)) : 0);
  /** An emptied number field is not zero. */
  const startValid = $derived(typeof numberStart === "number" && numberStart >= 0 && numberStart <= MAX_START);
  /** Corner to corner makes sense only in the centre, or repeated over the page. */
  const canDiagonal = $derived(markTile || markPosition === "center");
  const turned = $derived(markTurn === "diagonal" && !canDiagonal ? "straight" : markTurn);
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
      const digits = numberDigits;
      const count = current?.info.pages ?? 0;
      const valid = startValid && format.includes("{n}") && [...format].length <= MAX_FORMAT;
      return (page: number, w: number, h: number) => {
        const text = valid ? pageNumberText(format, start, skip, page, count, digits) : null;
        return text === null ? [] : [placeMark(text, position, w, h, textWidth(text, size), size)];
      };
    }
    const mark = {
      text: markText.trim(),
      position: markPosition,
      size: markSize,
      diagonal: turned === "diagonal",
      angle: turned === "angle" ? markAngle : null,
      tile: markTile,
      gap: markGap,
    };
    const drawable = !!mark.text && [...mark.text].length <= MAX_WATERMARK;
    return (_: number, w: number, h: number) =>
      drawable ? watermarkMarks(mark, w, h, textWidth(mark.text, mark.size)) : [];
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
            color: parseHex(numberColour),
            ...(bates ? { digits: numberDigits } : {}),
          },
        }
      : mode === "pdf-header-footer"
        ? {
            header_footer: {
              header: $state.snapshot(running.header),
              footer: $state.snapshot(running.footer),
              size: runningSize,
              margin: runningMargin,
              color: parseHex(runningColour),
              skip_first: skipFirst,
              pages: markPages === "ranges" && typeof ranges !== "string" ? ranges : [],
              date: runningDate.trim() || null,
            },
          }
      : mode === "pdf-watermark"
        ? {
            watermark: {
              text: markText.trim(),
              size: markSize,
              opacity: markOpacity / 100,
              diagonal: turned === "diagonal",
              angle: turned === "angle" ? markAngle : null,
              tile: markTile,
              gap: markGap,
              behind: markUnder,
              position: markPosition,
              color: parseHex(markColour),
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
                : mode === "pdf-header-footer"
                  ? `${current.name.replace(/\.pdf$/i, "")}-with-header`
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
        : stage === "fitting" ? `Fitting pages into files: ${completed} of ${total} pages…`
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
      blanks: mode === "pdf-organize" ? toBlanks(board) : [],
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
              : splitMode === "bookmarks"
                ? { kind: "bookmarks" }
              : splitMode === "size"
                ? { kind: "max_size", bytes: Math.floor(splitMb * 1_000_000) }
              : { kind: "ranges", ranges }
          : null,
      options: {
        metadata: metadataEdit,
        compress: mode === "pdf-compress" || compress,
        // Asked for something else as well, the file is worth saving at any size.
        ...(mode === "pdf-compress" ? { repack: true, smaller_only: !stamp && metadataEdit.kind === "keep" } : {}),
        images,
        protect:
          mode === "pdf-protect" ? { password, owner_password: ownerPassword || null, print: allowPrint, copy: allowCopy, edit: allowEdit } : null,
        stamp,
        bookmarks,
        bookmark_per_file: mode === "pdf-merge" && bookmarks && bookmarkPerFile,
        name: name.trim() || defaultName,
      },
      output_directory_id: destination === "folder" ? directory?.id : null,
    };
    try {
      saved = await invoke<PdfSaved>("save_pdf", { request, progress });
      onsaved?.({ mode, title: tool?.title ?? "PDF", documents: used, saved });
      const kind = mode === "pdf-images" ? "images" : "PDFs";
      status = `${saved.files > 1 ? `${saved.files} ${kind}` : saved.name} ready. Originals unchanged.`;
      if (mode === "pdf-protect") password = confirm = ownerPassword = "";
      // The result takes the settings' place, so make sure that pane is showing its top.
      settingsOpen = true;
      await tick();
      savedCard?.closest(".pdf-settings")?.scrollTo({ top: 0 });
    } catch (e) {
      [error, status] = ended(e, "Nothing was saved. Your originals are unchanged.");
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
      "pdf-header-footer": "Add header and footer",
    }[mode] ?? "Save PDF",
  );

  /** Settings, page edits and the selection of one tool, without passwords: those are for one visit. */
  function leave() {
    return $state.snapshot({
      splitMode, splitSize, splitMb, imageFormat, dpi, imageQuality, imagePages, metadata, details, compress, level, allowPrint,
      allowCopy, allowEdit, bookmarks, bookmarkPerFile, running, runningSize, runningMargin, runningColour, runningDate,
      numberColour, markColour, numberStyle, numberCustom, numberPosition, numberSize, numberStart, skipFirst, markText, markSize,
      markOpacity, markTurn, markAngle, markTile, markGap, markUnder, batesPrefix, batesSuffix, batesDigits, markPosition,
      markPages, name, rangeText, pickText, docPages, selected, anchor, past, future,
    });
  }
  const memory = new ToolMemory<ReturnType<typeof leave>>();
  /** What the page editor of each tool was left with, by document. */
  const editors = new Map<string, EditorLeft>();
  let openMode: string | undefined;
  const openedKey = $derived(`${documents.map((d) => d.id).join()}|${current?.id ?? ""}`);
  // Settings do not follow the user into another PDF tool; they wait in their own for the way back.
  $effect.pre(() => {
    const next = mode;
    untrack(() => {
      if (openMode) memory.keep(openMode, openedKey, leave());
      openMode = next;
      const left = memory.recall(next, openedKey);
      resetSettings();
      past = [];
      future = [];
      docPages = current ? pagesOf(current) : [];
      updateSelection([], "");
      if (left) ({
      splitMode, splitSize, splitMb, imageFormat, dpi, imageQuality, imagePages, metadata, details, compress, level, allowPrint,
      allowCopy, allowEdit, bookmarks, bookmarkPerFile, running, runningSize, runningMargin, runningColour, runningDate,
      numberColour, markColour, numberStyle, numberCustom, numberPosition, numberSize, numberStart, skipFirst, markText, markSize,
      markOpacity, markTurn, markAngle, markTile, markGap, markUnder, batesPrefix, batesSuffix, batesDigits, markPosition,
      markPages, name, rangeText, pickText, docPages, selected, anchor, past, future,
      } = left as any);
      saved = null;
      error = "";
      notices = [];
      status = "";
      closePreview();
    });
  });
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

{#snippet pageSwitch()}
  <div class="pdf-page-switch" role="group" aria-label="Show">
    <button type="button" aria-pressed={!readThrough} onclick={() => (readThrough = false)}>Files</button>
    <button type="button" aria-pressed={readThrough} onclick={() => readFrom(0)}>Pages</button>
  </div>
{/snippet}
{#snippet pageMarks(p: ViewPage)}
  {@const marked = stampsPage(p.page)}
  <PdfMarks page={p.page} width={p.width} height={p.height} marks={marked ? previewMark(p.page, p.width, p.height) : []}
    colour={mode === "pdf-number" ? numberColour : markColour} opacity={mode === "pdf-number" ? 1 : markOpacity / 100} under={mode === "pdf-watermark" && markUnder}
    note={marked ? "" : mode === "pdf-number" ? "The cover isn't numbered." : "This page isn't watermarked."} />
{/snippet}
{#snippet pageRunning(p: ViewPage)}
  <PdfMarks page={p.page} width={p.width} height={p.height} colour={runningColour} running={runningOn(p.page)} />
{/snippet}
{#snippet comparison()}
  {#if saved && change !== null}
    <div class="pdf-compare" aria-label="Size before and after">
      <span>Before<b>{formatBytes(saved.source_bytes)}</b></span>
      <span class="pdf-compare-bar" style:--after={`${Math.min(100, (saved.bytes / saved.source_bytes) * 100)}%`}><i></i></span>
      <span>After<b>{formatBytes(saved.bytes)}</b></span>
    </div>
    <p class="pdf-saving">
      {change > 0.005 ? `${percentSmaller(change)}% smaller` : change < -0.005 ? "No smaller: this PDF was already compact" : "About the same size"}
      {saved.images ? ` · ${plural(saved.images, "picture")} re-saved` : ""}
    </p>
  {/if}
{/snippet}

<div class="pdf-tool-view" data-board={shown_ && boardMode && !!documents.length}>
{#snippet attention()}
{#if editorError}<div class="error" role="alert" use:intoView>{editorError}</div>{/if}
{#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}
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

{/snippet}
{#if !documents.length}
<section class="heading tool-identity">
  <div>
    <span class="heading-icon"><OperationIcon kind={tool?.icon ?? "pdf"} size={36} /></span>
    <h1 tabindex="-1">{tool?.title ?? "PDF tools"}</h1>
    <p>{tool?.description}</p>
  </div>
</section>
{@render attention()}
  <DropStart icon={tool?.icon ?? "pdf"} title={single ? "Drop a PDF here" : "Drop PDFs here"} label="Choose PDFs" hovering={!!dropHover} note="Up to 1 GB and 50,000 pages per PDF · Protected PDFs open with their password">
    {#snippet actions()}<button class="choose" onclick={() => choose(false)} disabled={choosing}>{choosing ? "Reading…" : single ? "Choose PDF" : "Choose PDFs"}</button>{/snippet}
  </DropStart>
{:else}
  <ToolWorkspace hasStage={true} hovering={!!dropHover} hoverCount={dropHover} settingsTitle="Settings">
    {#snippet wsHeader()}
      <ToolHeader icon={tool?.icon ?? "pdf"} title={tool?.title ?? "PDF tools"} description={tool?.description ?? ""} />
    {/snippet}
    {#snippet wsNotices()}{@render attention()}{/snippet}
    {#snippet wsTray()}
      <FileTray
        items={managerItems}
        activeId={single ? current?.id : ""}
        bind:expanded={filesOpen}
        total={formatBytes(documents.reduce((sum, d) => sum + d.info.bytes, 0))}
        ordered={mode === "pdf-merge"}
        busy={busy || choosing}
        {choosing}
        selectable={single && documents.length > 1}
        canReplace={false}
        note={mode === "pdf-merge" ? "Combined from top to bottom." : ""}
        confirming={confirmClear}
        onactivate={(id) => { if (single) activeId = id; }}
        onmove={moveDocumentTo}
        onremove={removeMany}
        onadd={() => choose(true)}
        onclear={clearAll}
      >
        {#snippet extra()}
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
        {/snippet}
      </FileTray>
    {/snippet}
    {#snippet wsBody()}
    {#if editing}
      {#if current}
        {#key `${current.id}:${mode}:${editorReset}`}
          <PdfEditor {mode} doc={current} memory={editors} bind:busy bind:error={editorError} onsaved={recordEdit} onreset={() => editorReset++} />
        {/key}
      {/if}
    {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: the page board scrolls, so it needs a keyboard stop -->
    <section class="pdf-board" tabindex="0" aria-label={mode === "pdf-split" ? "Split preview" : "Pages"}>
      {#if !savedPages && (mode === "pdf-merge" || (mode === "pdf-split" && parts.length))}{@render pageSwitch()}{/if}
      {#if savedPages}
        <PanelHead title="Result" kind="output" meta={savedPages.name} />
        {#key savedPages.id}<DocumentPreview id={savedPages.id} name={savedPages.name} format="pdf" before={savedBefore} />{/key}
      {:else if mode === "pdf-merge" && readThrough}
        <PanelHead title="Merged document" kind="contents" meta={`${plural(outputPages, "page")} · ${plural(documents.length, "file")}`} />
        <PageViewer pages={viewPages} name="the merged document" focus={viewFocus} />
      {:else if mode === "pdf-merge"}
        <div class="merge-groups" aria-label="Merged document, in order">
          <PanelHead title="Merged document" kind="contents" meta={`${plural(outputPages, "page")} · ${plural(documents.length, "file")}`} />
          {#each mergeOrder as id, i (id)}
            {@const doc = documents.find((d) => d.id === id)}
            {#if doc}
              {@const start = mergeOrder.slice(0, i).reduce((n, other) => n + (documents.find((d) => d.id === other)?.info.pages ?? 0), 0)}
              <section class="merge-group" style:--doc={hue(id)}>
                <header><b class="merge-no">{i + 1}</b><strong title={doc.name}>{doc.name}</strong><span>{plural(doc.info.pages, "page")} · pages {start + 1}–{start + doc.info.pages} of the result</span></header>
                <ol class="merge-pages">
                  {#each Array.from({ length: Math.min(doc.info.pages, 18) }, (_, k) => k + 1) as pg (pg)}
                    {@const [w, h, r] = doc.info.sizes[pg - 1] ?? doc.info.sizes[0]}
                    <li><span class="merge-sheet">{@render sheet(id, pg, r % 180 ? h : w, r % 180 ? w : h, 0, 84)}</span><small>{start + pg}</small></li>
                  {/each}
                  {#if doc.info.pages > 18}<li class="merge-more"><button type="button" onclick={() => readFrom(start + 18)}>+{(doc.info.pages - 18).toLocaleString()}<small>more pages</small></button></li>{/if}
                </ol>
              </section>
            {/if}
          {/each}
        </div>
        <p class="help">To arrange single pages, use Organise PDF pages.</p>
        {#if documents.some((d) => d.info.outlines || d.info.forms || d.info.tagged)}<p class="help">Bookmarks, form fields and accessibility tags come with their pages. Anything that can’t be carried over is listed after saving.</p>{/if}
      {:else if mode === "pdf-split" && readThrough}
        <PanelHead title="Files that will be created" kind="contents" meta={splitMode === "size" ? "" : plural(parts.length, "file")} />
        <PageViewer pages={viewPages} name={current?.name ?? "the PDF"} focus={viewFocus} />
      {:else if mode === "pdf-split"}
        <PanelHead title="Files that will be created" kind="contents" meta={splitMode === "size" ? "" : plural(parts.length, "file")} />
        <ol class="pdf-parts" aria-label="Files that will be created">
          {#if splitMode === "size" && current}
            <li><span>Files up to {splitMb} MB<small>Whole pages go in until a file is full. How many files that takes is known after saving.</small></span></li>
          {/if}
          {#each parts.slice(0, partsShown) as [first, last], i}
            {@const [w, h, r] = current?.info.sizes[first - 1] ?? [595, 842, 0]}
            <li style:--doc={hue(current?.id ?? "")}>
              <button type="button" title="Show its pages" onclick={() => readFrom(parts.slice(0, i).reduce((n, [a, b]) => n + b - a + 1, 0))}>
                {#if current}{@render sheet(current.id, first, r % 180 ? h : w, r % 180 ? w : h, 0, 52)}{/if}
                <span>{(splitMode === "bookmarks" && current?.info.chapters?.find((c) => c[1] === first)?.[0]) || `File ${i + 1}`}<small>{first === last ? `Page ${first}` : `Pages ${first}–${last}`}</small></span>
              </button>
            </li>
          {/each}
        </ol>
        {#if parts.length > partsShown}<button type="button" class="text-link" onclick={() => (partsShown += 200)}>Show more of the {parts.length.toLocaleString()} files</button>{/if}
      {:else if mode === "pdf-header-footer"}
        {#if current}
          <PageViewer pages={viewPages} name={current.name} overlay={pageRunning} />
          <p class="help">{skipFirst ? "Page 1 is left bare. Text starts on page 2." : "Spacing may differ slightly in the saved PDF."}</p>
        {/if}
      {:else if mode === "pdf-number" || mode === "pdf-watermark"}
        {#if current}
          <PageViewer pages={viewPages} name={current.name} overlay={pageMarks} focus={viewFocus} bind:at={viewAt} />
          <p class="help">
            {#if mode === "pdf-number"}
              Numbers are drawn on every page of a copy{skipFirst ? ", leaving the cover unnumbered" : ""}. Text stays selectable and the original stays as it is.
            {:else}
              “{markText.trim() || "Your text"}” is {markTile ? "repeated" : "stamped"} {turned === "diagonal" ? "diagonally " : ""}on {markPages === "all" ? "every page" : "the pages you choose"} of a copy, {markUnder ? "beneath" : "on top of"} what is already there. Fonts installed on this computer cover other languages.
            {/if}
          </p>
        {/if}
      {:else if !boardMode}
        {#if current}
          <div class="pdf-summary">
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
          <PageViewer pages={viewPages} name={current.name} />
        {/if}
      {:else}
        <div class="pdf-board-toolbar" role="group" aria-label="Page tools">
          <div class="pdf-board-head">
            <h2>{plural(view.length, "page")}<small>{selected.length ? ` · ${selected.length} selected` : ""}</small></h2>
            <button aria-expanded={settingsOpen} aria-controls="pdf-settings-panel" onclick={() => (settingsOpen = !settingsOpen)}>Settings</button>
          </div>
          <div class="pdf-board-actions">
          <button onclick={undo} disabled={busy || !past.length} title={`Undo (${modKey} Z)`} aria-label="Undo"><MarkIcon kind="undo" size={15} /></button>
          <button onclick={redo} disabled={busy || !future.length} title={`Redo (Shift ${modKey} Z)`} aria-label="Redo"><MarkIcon kind="redo" size={15} /></button>
          {#if selected.length}
            {#if mode !== "pdf-extract"}
              <button onclick={() => turn(targets(), -90)} disabled={busy}>Rotate left</button>
              <button onclick={() => turn(targets(), 90)} disabled={busy}>Rotate right</button>
            {/if}
            {#if mode === "pdf-organize"}
              <button onclick={() => duplicate(targets())} disabled={busy || view.length + selected.length > 50000}>Duplicate</button>
              <button onclick={insertBlank} disabled={busy || view.length >= 50000} title="After the selected pages">Insert blank page</button>
              <button onclick={() => discard(targets())} disabled={busy || selected.length >= view.length}>Remove</button>
            {/if}
            <button onclick={() => updateSelection([], "")} disabled={busy}>Clear selection</button>
          {:else}
            {#if mode === "pdf-organize"}<button onclick={insertBlank} disabled={busy || view.length >= 50000} title="At the end">Insert blank page</button>{/if}
            {#if mode === "pdf-rotate"}
              <button onclick={() => turn(view.map((p) => p.key), -90)} disabled={busy}>Rotate all left</button>
              <button onclick={() => turn(view.map((p) => p.key), 90)} disabled={busy}>Rotate all right</button>
            {/if}
            <button onclick={() => updateSelection(view.map((p) => p.key), anchor)} disabled={busy}>Select all</button>
          {/if}
          <button onclick={() => open(Math.max(0, view.findIndex((p) => selectedKeys.has(p.key))))} disabled={busy || !view.length}>Preview page</button>
          {#if mode !== "pdf-extract"}<button onclick={resetBoard} disabled={busy || !edited}>Reset pages</button>{/if}
          <form class="pdf-pick" onsubmit={(e) => { e.preventDefault(); selectPages(); }}>
            <label>Positions<input bind:value={pickText} oninput={() => (pickError = "")} placeholder="1–3, 8" disabled={busy} aria-label="Select pages by number"
              aria-invalid={!!pickError} aria-describedby={pickError ? "pdf-pick-error" : undefined} /></label>
            <button type="submit" disabled={busy}>Select</button>
          </form>
          </div>
          {#if pickError}<p id="pdf-pick-error" role="alert">{pickError}</p>{/if}
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex: the scrolling page board needs a keyboard scroll target -->
        <ul class="pdf-pages" style:--box={`${thumbnailBox}px`} class:dragging={drag?.moving} bind:this={list} tabindex="0" aria-label="Pages in output order">
          {#if cards.above}<li class="pdf-pages-space" role="presentation" style:height={`${cards.above}px`}></li>{/if}
          {#each view.slice(cards.from, cards.to) as page, n (page.key)}
            {@const i = cards.from + n}
            {@const size = shown(page)}
            {@const picked = selectedKeys.has(page.key)}
            <li
              class="pdf-page-card"
              class:picked
              class:dimmed={mode === "pdf-extract" && selected.length > 0 && !picked}
              class:lifted={drag?.moving && drag.keys.includes(page.key)}
              class:insert-before={drag?.moving && drag.at === i}
              class:insert-after={drag?.moving && drag.at === view.length && i === view.length - 1}
              style:--doc={hue(page.doc)}
              data-index={i}
              aria-setsize={windowed ? view.length : undefined}
              aria-posinset={windowed ? i + 1 : undefined}
              onpointerdown={(e) => pointerDown(e, page.key)}
            >
              <button
                class="pdf-sheet"
                aria-pressed={picked}
                aria-label={page.blank ? `Page ${i + 1}: blank page, ${paperName(page.width, page.height)}` : `Page ${i + 1}: source page ${page.page} of ${docName(page.doc)}${page.label !== undefined ? `, PDF label ${page.label || "blank"}` : ""}, ${paperName(page.width, page.height)}${size.turn ? `, turned ${size.turn}°` : ""}`}
                onclick={(e) => click(e, page.key)}
                ondblclick={() => open(i)}
                disabled={busy}
              >
                {#if page.blank}
                  {@const fit = Math.min((thumbnailBox - 16) / size.width, ((thumbnailBox - 16) * 1.2) / size.height)}
                  <span class="pdf-paper pdf-blank" style:width={`${Math.max(24, size.width * fit)}px`} style:height={`${Math.max(24, size.height * fit)}px`}>Blank</span>
                {:else}
                  {@render sheet(page.doc, page.page, size.width, size.height, page.rotate, thumbnailBox - 16)}
                {/if}
                {#if page.rotate && !page.blank}<em class="pdf-turned" aria-hidden="true"><MarkIcon kind="turn-right" size={12} /> {page.rotate}°</em>{/if}
              </button>
              <span class="pdf-page-label">
                <b>{i + 1}</b>
                {#if page.blank}<small>Added</small>{:else}<small title={docName(page.doc)}><i aria-hidden="true"></i>Source {page.page}</small>{/if}
              </span>
              {#if page.label !== undefined}<small class="pdf-logical-label" title={page.label}>Label {page.label || "blank"}</small>{/if}
              {#if mode !== "pdf-extract"}
                <div class="pdf-page-actions">
                  <button aria-label={`Rotate page ${i + 1} left`} title="Rotate left" onclick={() => turn([page.key], -90)} disabled={busy}><MarkIcon kind="turn-left" size={15} /></button>
                  <button aria-label={`Rotate page ${i + 1} right`} title="Rotate right" onclick={() => turn([page.key], 90)} disabled={busy}><MarkIcon kind="turn-right" size={15} /></button>
                  {#if mode === "pdf-organize"}
                    <button aria-label={`Move page ${i + 1} earlier`} title="Move earlier" onclick={() => moveBy([page.key], -1)} disabled={busy || i === 0}>←</button>
                    <button aria-label={`Move page ${i + 1} later`} title="Move later" onclick={() => moveBy([page.key], 1)} disabled={busy || i === view.length - 1}>→</button>
                    <button aria-label={`Remove page ${i + 1}`} title="Remove" onclick={() => discard([page.key])} disabled={busy || view.length === 1}>×</button>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
          {#if cards.below}<li class="pdf-pages-space" role="presentation" style:height={`${cards.below}px`}></li>{/if}
        </ul>
        <div class="pdf-board-footer">
          <span>Double-click a page to preview.{mode === "pdf-organize" ? " Drag to reorder." : ""}</span>
          <div class="pdf-thumbnail-controls" role="group" aria-label="Page thumbnail size">
            <button aria-label="Smaller page thumbnails" disabled={thumbnailSize === 0} onclick={() => thumbnailSize--}>−</button>
            <span>{["Small", "Medium", "Large"][thumbnailSize]}</span>
            <button aria-label="Larger page thumbnails" disabled={thumbnailSize === thumbnailSizes.length - 1} onclick={() => thumbnailSize++}>+</button>
          </div>
        </div>
      {/if}
    </section>

    <!-- svelte-ignore a11y_no_noninteractive_tabindex: the settings pane scrolls, so it needs a keyboard stop -->
    <section id="pdf-settings-panel" class="pdf-settings" tabindex="0" aria-label="PDF settings" hidden={boardMode && !settingsOpen}>
      <PanelHead title={saved ? "Result" : "Settings"} kind={saved ? "output" : "settings"}><ResetButton onreset={resetTool} {busy} /></PanelHead>
      <fieldset disabled={busy} hidden={!!saved}>
        {#if mode === "pdf-split"}
          <Segmented label="Split into" bind:value={splitMode} options={[{ value: "every", label: "Every page" }, { value: "chunks", label: "Groups" }, { value: "ranges", label: "Ranges" }, { value: "bookmarks", label: "Bookmarks" }, { value: "size", label: "File size" }]} />
          {#if splitMode === "chunks"}
            <Stepper label="Pages per file" bind:value={splitSize} min={1} max={5000} defaultValue={2} />
          {:else if splitMode === "ranges"}
            <TextField label="Ranges" bind:value={rangeText} placeholder="1-3, 4-6, 9" help="Each range becomes its own PDF." invalid={typeof ranges === "string"} describedby="files-problem" />
          {:else if splitMode === "bookmarks"}
            <p class="help">{current?.info.chapters?.length ? "One PDF per main bookmark, named after it. Pages before the first bookmark get their own file." : "This PDF has no bookmarks. Choose another way to split it."}</p>
          {:else if splitMode === "size"}
            <Stepper label="Largest file" bind:value={splitMb} min={0.05} max={500} step={1} unit="MB" defaultValue={10} />
            <p class="help">A page that is larger than this by itself is still saved, and the result names it.</p>
          {/if}
          {#if splitMode !== "size" && parts.length}<p class="help">{plural(parts.length, "file")}{parts.length > 1 ? ", saved together in a new folder" : ""}.</p>{/if}
        {/if}
        {#if mode === "pdf-images"}
          <Segmented label="Image format" bind:value={imageFormat} options={[{ value: "png", label: "PNG" }, { value: "jpeg", label: "JPEG" }]} help={imageFormat === "png" ? "Lossless: sharpest text and line art." : "Smaller files: best for scans and photos."} />
          {#key resets}<PresetChoice label="Resolution" bind:value={dpi} presets={resolutions} min={36} max={600} unit="ppi" />{/key}
          <Segmented label="Pages to save" bind:value={imagePages} options={[{ value: "all", label: "All pages" }, { value: "ranges", label: "Choose pages" }]} />
          {#if imagePages === "ranges"}
            <TextField label="Pages" bind:value={rangeText} placeholder="1-3, 8" invalid={typeof ranges === "string"} describedby="files-problem" />
          {/if}
          <p class="help">{plural(outputPages, "image")}{outputPages > 1 ? ", saved together in a new folder" : ""}.</p>
        {/if}
        {#if mode === "pdf-compress"}
          <PresetCards label="Compression" bind:value={level} options={compressionLevels.map((l) => ({ value: l.id, label: l.label, note: l.note }))} />
        {/if}
        {#if mode === "pdf-header-footer"}
          {#each margins as [margin, title] (margin)}
            <fieldset class="edit-group"><legend>{title}</legend>
              {#each sides as [side, word] (side)}
                <TextField label={`${title} ${word}`} bind:value={running[margin][side]} maxlength={200} />
              {/each}
            </fieldset>
          {/each}
          <p class="help">{"{n}"} page number, {"{total}"} page count, {"{file}"} file name, {"{date}"} date.</p>
          <TextField label="Date" bind:value={runningDate} maxlength={40} placeholder="Today" help={"What {date} shows. Empty means today."} />
          <SliderField label="Size" min={6} max={72} bind:value={runningSize} defaultValue={10} unit="pt" />
          <SliderField label="Distance from edge" min={0} max={144} bind:value={runningMargin} defaultValue={28} unit="pt" />
          <ColorField label="Colour" bind:value={runningColour} defaultValue="#000000" />
          <Toggle label="Leave the first page bare" bind:checked={skipFirst} />
          <Segmented label="Pages with text" bind:value={markPages} options={[{ value: "all", label: "All pages" }, { value: "ranges", label: "Choose pages" }]} />
          {#if markPages === "ranges"}
            <TextField label="Pages" bind:value={rangeText} placeholder="1-3, 8" invalid={typeof ranges === "string"} describedby="files-problem" />
          {/if}
        {/if}
        {#if mode === "pdf-merge"}
          <Toggle label="Add a bookmark for each file" bind:checked={bookmarkPerFile} disabledReason={bookmarks ? "" : "Bookmarks are turned off."} />
        {/if}
        {#if bookmarkModes.includes(mode)}
          <Toggle label="Keep bookmarks" bind:checked={bookmarks} />
        {/if}
        {#if mode === "pdf-protect"}
          <TextField label="Password" type="password" autocomplete="new-password" bind:value={password} invalid={new TextEncoder().encode(password).length > 127} describedby="files-problem" />
          <TextField label="Confirm" type="password" autocomplete="new-password" bind:value={confirm} invalid={!!confirm && password !== confirm} describedby="files-problem" />
        {/if}
        {#if mode === "pdf-number"}
          <div class="input-row"><span aria-hidden="true">Style</span><ChoiceSelect label="Style" bind:value={numberStyle} options={[{ value: "{n}", label: "3" }, { value: "Page {n}", label: "Page 3" }, { value: "{n} / {total}", label: "3 / 12" }, { value: "Page {n} of {total}", label: "Page 3 of 12" }, { value: "- {n} -", label: "- 3 -" }, { value: "bates", label: "Bates: ABC000003" }, { value: "custom", label: "Custom…" }]} /></div>
          {#if numberStyle !== "custom" && !bates}<p class="help">Shown as page 3 of 12 would look.</p>{/if}
          {#if bates}
            <TextField label="Before the number" bind:value={batesPrefix} maxlength={30} placeholder="ABC" />
            <Stepper label="Digits" bind:value={batesDigits} min={1} max={12} defaultValue={6} />
            <TextField label="After the number" bind:value={batesSuffix} maxlength={30} />
          {/if}
          {#if numberStyle === "custom"}
            <TextField label="Format" bind:value={numberCustom} maxlength={MAX_FORMAT} placeholder={"Page {n} of {total}"} help={"{n} is the page number and {total} the last number."} invalid={!numberCustom.includes("{n}")} describedby="files-problem" />
          {/if}
          <AnchorPicker label="Position" ids={stampPositions.map(([value]) => value)} bind:value={numberPosition} />
          <SliderField label="Size" min={6} max={48} bind:value={numberSize} defaultValue={11} unit="pt" />
          <ColorField label="Colour" bind:value={numberColour} defaultValue="#000000" />
          <Stepper label="Start at" bind:value={numberStart} min={0} max={MAX_START} defaultValue={1} />
          <Toggle label="Don’t number the first page" bind:checked={skipFirst} />
        {/if}
        {#if mode === "pdf-watermark"}
          <TextField label="Text" bind:value={markText} maxlength={MAX_WATERMARK} placeholder="DRAFT" invalid={!markText.trim()} describedby="files-problem" />
          <SliderField label="Size" min={12} max={200} bind:value={markSize} defaultValue={60} unit="pt" />
          <SliderField label="Opacity" min={5} max={100} bind:value={markOpacity} defaultValue={25} unit="%" />
          <ColorField label="Colour" bind:value={markColour} defaultValue="#808080" />
          <Toggle label="Repeat over the page" bind:checked={markTile} />
          {#if markTile}
            <SliderField label="Spacing" min={10} max={400} bind:value={markGap} defaultValue={80} unit="pt" />
          {:else}
            <AnchorPicker label="Position" ids={stampPositions.map(([value]) => value)} bind:value={markPosition} />
          {/if}
          <Segmented label="Direction" bind:value={() => turned, (v) => (markTurn = v)} options={[{ value: "straight", label: "Straight" }, { value: "diagonal", label: "Diagonal", disabled: !canDiagonal, title: canDiagonal ? undefined : "For the centre, or when repeated" }, { value: "angle", label: "Angle" }]} />
          {#if turned === "angle"}<SliderField label="Angle" min={-90} max={90} bind:value={markAngle} defaultValue={45} unit="°" />{/if}
          <Segmented label="Layer" bind:value={() => (markUnder ? "under" : "over"), (v) => (markUnder = v === "under")} options={[{ value: "over", label: "Over the page" }, { value: "under", label: "Under the page" }]} help={markUnder ? "Scans and pages with a filled background hide a mark under them." : ""} />
          <Segmented label="Pages to watermark" bind:value={markPages} options={[{ value: "all", label: "All pages" }, { value: "ranges", label: "Choose pages" }]} />
          {#if markPages === "ranges"}
            <TextField label="Pages" bind:value={rangeText} placeholder="1-3, 8" invalid={typeof ranges === "string"} describedby="files-problem" />
          {/if}
        {/if}
        {#if mode === "pdf-properties"}
          <Segmented label="Document details" bind:value={metadata} options={[{ value: "set", label: "Edit" }, { value: "remove", label: "Remove all" }, { value: "keep", label: "Keep" }]} />
          {#if metadata === "set"}
            <TextField label="Title" maxlength={1000} bind:value={details.title} />
            <TextField label="Author" maxlength={1000} bind:value={details.author} />
            <TextField label="Subject" maxlength={1000} bind:value={details.subject} />
            <TextField label="Keywords" maxlength={1000} bind:value={details.keywords} />
            <p class="help">Empty fields are left out. Embedded XMP metadata is removed so it can't contradict these details.</p>
          {:else if metadata === "remove"}
            <p class="help">Removes the title, author, dates, software names and XMP metadata.</p>
          {/if}
        {/if}
        <Segmented label="Save to" bind:value={destination} options={[{ value: "originals", label: "Beside the original" }, { value: "folder", label: "A folder you choose" }]} />
        {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
        <Advanced>
          <TextField label="File name" bind:value={name} placeholder={defaultName ?? (mode === "pdf-split" || mode === "pdf-images" ? "Same as the original" : "Automatic")} maxlength={200} />
          {#if mode === "pdf-images" && imageFormat === "jpeg"}
            <SliderField label="JPEG quality" min={30} max={100} bind:value={imageQuality} defaultValue={90} />
          {/if}
          {#if mode === "pdf-protect"}
            <Toggle label="Allow printing" bind:checked={allowPrint} />
            <Toggle label="Allow copying text and pictures" bind:checked={allowCopy} />
            <TextField label="Owner password" type="password" autocomplete="new-password" bind:value={ownerPassword} help="Optional. Needed to change these permissions; the open password is used when empty." />
            <Toggle label="Allow editing" bind:checked={allowEdit} help="Changing contents, commenting, filling forms and rearranging pages." />
            <p class="help">Screen readers can always read the text. Some apps ignore these permissions.</p>
          {/if}
          {#if mode !== "pdf-compress" && mode !== "pdf-images"}
            <Toggle label="Compress losslessly" bind:checked={compress} />
          {/if}
          {#if mode !== "pdf-properties" && mode !== "pdf-images"}
            <Segmented label="Document details" bind:value={metadata} options={[{ value: "keep", label: "Keep" }, { value: "remove", label: "Remove" }]} />
          {/if}
          {#if mode === "pdf-organize" || mode === "pdf-merge" || mode === "pdf-extract" || mode === "pdf-split"}
            <p class="help">The saved PDF keeps the page labels of the source pages you use. The result lists anything that couldn’t be carried over.</p>
          {/if}
        </Advanced>
      </fieldset>
      {#if saved}
        <div bind:this={savedCard}>
          <ResultView
            outputs={[saved]}
            openLabel="Open PDF"
            size={`${saved.files > 1 ? `${saved.files} files · ` : ""}${plural(saved.pages, "page")}${mode === "pdf-compress" ? "" : ` · ${formatBytes(saved.bytes)}`}${saved.protected ? " · Password protected" : ""}`}
            notices={(saved.notes ?? []).filter((note) => mode !== "pdf-unlock" || !note.includes("without a password"))}
            preview={mode === "pdf-compress" && change !== null ? comparison : undefined}
            onopen={() => access("open_result")}
            onreveal={() => access("reveal_result")}
            onagain={() => (saved = null)}
          />
        </div>
      {/if}
    </section>
    {/if}
    {/snippet}
    {#snippet wsFooter()}
    {#if !editing}
        <ToolActionBar tool={mode} failure={error} primaryLabel={runLabel} primaryDisabled={!!problem} {busy} count={documents.length} outputSummary={saved?.name ?? (mode === "pdf-merge" ? `${plural(documents.reduce((total, doc) => total + doc.info.pages, 0), "page")} in the result` : "")} {status} problem={saved ? "" : problem} progress={stage === "writing" || stage === "fitting" ? completed : 0} progressMax={(stage === "writing" || stage === "fitting") && total > 1 ? total : 0} progressLabel={stage === "fitting" ? "Pages placed" : "Files written"} onprimary={save} oncancel={cancel} />
    {/if}
    {/snippet}
  </ToolWorkspace>
{/if}
{#if preview && previewPage}
  {@const size = shown(previewPage)}
  <dialog class="pdf-lightbox" use:modal aria-label={`Page ${previewIndex + 1} preview`} onkeydown={previewKeys}
    oncancel={(event) => { event.preventDefault(); closePreview(); }}>
    <figure>
      <div class="pdf-lightbox-page" style:--pdf-page-ratio={size.width / size.height}>
        {#if preview.picture}
          <img
            src={preview.picture}
            alt={`Page ${previewIndex + 1}`}
            style:width={previewPage.rotate % 180 ? `${(size.height / size.width) * 100}%` : "100%"}
            style:height={previewPage.rotate % 180 ? `${(size.width / size.height) * 100}%` : "100%"}
            style:transform={`translate(-50%, -50%) rotate(${previewPage.rotate}deg)`}
          />
        {:else if previewPage.blank}<span class="pdf-lightbox-wait">Blank page</span>
        {:else}<span class="pdf-lightbox-wait">{preview.loading ? "Drawing the page…" : "This page couldn't be drawn."}</span>{/if}
      </div>
      <figcaption>
        <button aria-label="Previous page" disabled={previewIndex === 0} onclick={() => open(previewIndex - 1)}>‹</button>
        <span>Page {previewIndex + 1} of {view.length}<small>{#if previewPage.blank}Blank page{:else}{docName(previewPage.doc)} · Source page {previewPage.page}{previewPage.label !== undefined ? ` · Label ${previewPage.label || "blank"}` : ""}{/if}</small></span>
        <button aria-label="Next page" disabled={previewIndex >= view.length - 1} onclick={() => open(previewIndex + 1)}>›</button>
        <button class="pdf-lightbox-close" onclick={closePreview}>Close</button>
      </figcaption>
    </figure>
  </dialog>
{/if}
{#if editing && (documents.length || status)}
  <p class="pdf-status sr-only" role="status">{status || (boardMode ? "Ready" : "")}</p>
{/if}
</div>

<style>
  .pdf-board-toolbar {
    display: grid;
    gap: var(--s-2);
    margin: 0;
    padding: var(--s-3) var(--s-4);
    border-bottom: 1px solid var(--hairline);
    background: var(--surface);
  }
  .pdf-board-head,
  .pdf-board-actions,
  .pdf-board-footer,
  .pdf-thumbnail-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .pdf-board-head h2 {
    flex: 1;
    margin: 0;
    font-size: var(--t-sm);
    white-space: nowrap;
  }
  .pdf-board-head small {
    color: var(--muted);
    font-size: inherit;
    font-weight: 500;
  }
  .pdf-board-head button[aria-expanded="true"] {
    background: var(--hover);
  }
  .pdf-board-actions {
    gap: var(--s-1);
  }
  .pdf-board-toolbar button {
    min-height: 32px;
  }
  :global(.studio) .pdf-board-toolbar button {
    min-height: 32px;
  }
  .pdf-board-toolbar form {
    margin-left: auto;
  }
  .pdf-board-toolbar p {
    margin: 0;
    color: var(--danger);
  }
  :global(.studio) .pdf-page-actions button {
    min-height: 24px;
  }
  .pdf-page-label {
    min-width: 0;
    flex-wrap: wrap;
    justify-content: center;
    font-size: var(--t-xs);
  }
  .pdf-logical-label {
    max-width: 100%;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--t-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pdf-board-footer {
    justify-content: space-between;
    padding: var(--s-2) var(--s-4);
    border-top: 1px solid var(--hairline);
    background: var(--surface);
    color: var(--muted);
    font-size: var(--t-xs);
  }
  .pdf-thumbnail-controls {
    flex-wrap: nowrap;
    margin-left: auto;
  }
  .pdf-thumbnail-controls span {
    min-width: 5ch;
    text-align: center;
  }
  .pdf-thumbnail-controls button {
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--hairline);
    border-radius: var(--r-sm);
    background: var(--surface);
    color: var(--ink);
  }
  .pdf-lightbox {
    inset: 0;
    width: fit-content;
    height: fit-content;
    max-width: 100%;
    max-height: 100%;
    margin: auto;
    border: 0;
    background: transparent;
    color: var(--ink);
  }
  .pdf-lightbox::backdrop {
    background: rgb(10 12 20 / 72%);
  }
  .pdf-lightbox-page {
    width: min(calc(min(76dvh, 1200px) * var(--pdf-page-ratio)), calc(100vw - 56px));
    height: auto;
    aspect-ratio: var(--pdf-page-ratio);
  }
  .pdf-lightbox figcaption {
    max-width: calc(100vw - 48px);
  }
  .pdf-lightbox figcaption span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  /* Short documents lists still seat the action bar at the window's bottom edge; long ones scroll and the bar sticks. */
  :global(main > div:has(> div > .pdf-tool-view)),
  :global(main > div > div:has(> .pdf-tool-view)),
  .pdf-tool-view {
    display: flex;
    flex: 1;
    flex-direction: column;
  }

  @media (max-width: 760px), (max-height: 609px) {
  }
</style>
