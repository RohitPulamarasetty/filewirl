<!--
  Sign and add, fill a form, redact, image watermark and resize. One PDF, one
  page shown at a time; the original is never changed.
-->
<script lang="ts">
  import { intoView } from "./intoView";
  import { outputDefault, startDestination } from "./outputDefault.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import PageStage, { type StageBox } from "./PageStage.svelte";
  import SignaturePad from "./SignaturePad.svelte";
  import AnchorPicker from "./AnchorPicker.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import SliderField from "./SliderField.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import Stepper from "./controls/Stepper.svelte";
  import TextField from "./controls/TextField.svelte";
  import ColorField from "./controls/ColorField.svelte";
  import Advanced from "./controls/Advanced.svelte";
  import { ask } from "./dialog.svelte";
  import { explain } from "./errors";
  import { formatBytes, parseRanges } from "./pdfPages";
  import { cleaned, pictureSize, readPicture } from "./picture";
  import {
    type Area, type Field, type Mark, type MarkKind, type Rect, type Scope,
    annotationKinds, changedValues, clampRect, engineRanges, fillable, onPage, pagesFor, picturedKinds, placeAction, redactAreas, rgb, startValue,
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
  }: { mode: string; doc: Doc; busy?: boolean; error?: string; onsaved: (saved: PdfSaved) => void; onreset: () => void } = $props();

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
        values = Object.fromEntries(found.fields.map((f) => [f.name, startValue(f)]));
      })
      .catch((e) => (error = explain(e)));
    if (mode === "pdf-sign") void invoke<Signature[]>("signature_list").then((list) => { if (Array.isArray(list)) signatures = list; }).catch(() => {});
  });

  // The shown page, drawn once. Another drawing may be running, so ask again.
  async function draw(number: number) {
    for (let attempt = 0; attempt < 40; attempt++) {
      try {
        const drawn = await invoke<{ page: number; picture: string }[]>("pdf_pages", { id: doc.id, pages: [number], maxEdge: 1400 });
        pictures[number] = drawn[0]?.picture ?? "";
        return;
      } catch (e) {
        if (!String(e).includes("still drawing")) break;
        await new Promise((r) => setTimeout(r, 150));
      }
    }
    pictures[number] = "";
  }
  $effect(() => {
    const number = page;
    if (!(number in pictures)) void draw(number);
  });
  function go(number: number) {
    page = Math.min(count, Math.max(1, Math.floor(number) || 1));
    selected = null;
  }

  // Sign and add ------------------------------------------------------------------
  const addKinds: { kind: MarkKind; label: string }[] = [
    { kind: "signature", label: "Signature" }, { kind: "initials", label: "Initials" }, { kind: "date", label: "Date" },
    { kind: "text", label: "Text" }, { kind: "image", label: "Picture" }, { kind: "highlight", label: "Highlight" },
    { kind: "underline", label: "Underline" }, { kind: "strikeout", label: "Strike out" }, { kind: "rectangle", label: "Rectangle" },
    { kind: "note", label: "Note" },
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
  const defaultColour: Partial<Record<MarkKind, string>> = { highlight: "#ffe200", underline: "#d02020", strikeout: "#d02020", rectangle: "#d02020", note: "#ffe200", text: "#000000", date: "#000000" };
  const defaultRect: Record<MarkKind, Rect> = {
    signature: { x: 0.56, y: 0.8, width: 0.3, height: 0.07 }, initials: { x: 0.8, y: 0.88, width: 0.12, height: 0.05 },
    date: { x: 0.1, y: 0.84, width: 0.26, height: 0.026 }, text: { x: 0.3, y: 0.45, width: 0.4, height: 0.03 },
    image: { x: 0.35, y: 0.4, width: 0.3, height: 0.2 }, highlight: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 },
    underline: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 }, strikeout: { x: 0.2, y: 0.3, width: 0.6, height: 0.022 },
    rectangle: { x: 0.25, y: 0.25, width: 0.5, height: 0.2 }, note: { x: 0.8, y: 0.1, width: 0.045, height: 0.032 },
  };
  function add(kind: MarkKind, rect: Rect, picture = "", uploaded = false) {
    const mark: Mark = {
      key: next++, kind, page, scope: "page", range: "", rect: clampRect(rect), picture,
      removeWhite: uploaded && kind !== "image", recolour: false,
      color: picturedKinds.includes(kind) ? ink : (defaultColour[kind] ?? "#000000"),
      text: kind === "date" ? dateText(dateStyle) : kind === "text" ? "Text" : "",
      size: 0, opacity: 1,
    };
    marks.push(mark);
    selected = mark.key;
    saved = null;
    status = `${kindName(kind)} added to page ${page}.`;
  }
  /** A box with the picture's own shape, at the usual width for its kind. */
  async function addPicture(kind: MarkKind, picture: string, uploaded: boolean) {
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
  }
  function choose(kind: MarkKind) {
    error = "";
    if (kind === "signature" || kind === "initials" || annotationKinds.includes(kind) && kind !== "note") {
      armed = armed === kind ? null : kind;
      selected = null;
    } else if (kind === "image") armed = "image";
    else {
      armed = null;
      add(kind, defaultRect[kind]);
    }
  }
  function drawMark(rect: Rect) {
    if (!armed || !annotationKinds.includes(armed)) return;
    const base = defaultRect[armed];
    add(armed, rect.width < 0.01 || rect.height < 0.005 ? { ...base, x: rect.x, y: rect.y } : rect);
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
    const copy = { ...$state.snapshot(mark), key: next++, rect: clampRect({ ...mark.rect, x: mark.rect.x + 0.03, y: mark.rect.y + 0.03 }) };
    marks.push(copy);
    selected = copy.key;
    saved = null;
    status = "Duplicated.";
  }
  function remove(key: number) {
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
      return marks.filter((m) => onPage(m, page, count)).map((m) => ({ key: m.key, rect: m.rect, tone: m.kind, label: `${kindName(m.kind)} on page ${page}. Arrow keys move, Shift and arrows resize, Delete removes.` }));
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
      savedCard?.scrollIntoView({ block: "nearest" });
    } catch (e) {
      error = explain(e);
      status = "Nothing was saved. Your original is unchanged.";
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
  const scopes = [{ value: "page", label: "This page" }, { value: "all", label: "All pages" }, { value: "range", label: "Range" }];
  function rescope(item: Mark | Area, scope: Scope) {
    item.scope = scope;
    item.page = page;
    if (scope === "range" && !item.range) item.range = String(page);
  }
  const rangeProblem = (text: string) => typeof parseRanges(text, count) === "string";
</script>

<section class="pdf-board pdf-editor-board" aria-label="Page">
  <div class="pdf-board-toolbar stage-nav" role="toolbar" aria-label="Pages">
    <button onclick={() => go(page - 1)} disabled={page <= 1} aria-label="Previous page" title="Previous page">‹</button>
    <Stepper label="Page" bind:value={() => page, go} min={1} max={count} />
    <span>of {count}</span>
    <button onclick={() => go(page + 1)} disabled={page >= count} aria-label="Next page" title="Next page">›</button>
  </div>
  {#if mode === "pdf-resize"}
    <div class="stage resize-preview" style:--ratio={target[0] / target[1]}>
      <div class="stage-paper">
        {#if pictures[page]}<img src={pictures[page]} alt={`Page ${page} on the new paper`} style:object-fit={fit === "fit" ? "contain" : "cover"} />{:else}<span class="stage-wait">Drawing the page…</span>{/if}
      </div>
    </div>
    <p class="help">Preview of page {page}: {Math.round((target[0] * 25.4) / 72)} × {Math.round((target[1] * 25.4) / 72)} mm.</p>
  {:else}
    <PageStage
      picture={pictures[page]}
      width={size.width}
      height={size.height}
      label={`Page ${page} of ${doc.name}`}
      {boxes}
      {selected}
      disabled={busy}
      onselect={(key) => (selected = key)}
      onchange={mode === "pdf-sign" || mode === "pdf-redact" ? change : undefined}
      ondraw={mode === "pdf-redact" ? addArea : mode === "pdf-sign" && armed && annotationKinds.includes(armed) ? drawMark : undefined}
      ondelete={remove}
    >
      {#snippet content(box: StageBox)}
        {#if mode === "pdf-sign"}
          {@const mark = marks.find((m) => m.key === box.key)}
          {#if mark}
            {#if picturedKinds.includes(mark.kind)}<img class="mark-picture" src={previews[mark.key] ?? mark.picture} alt="" draggable="false" style:opacity={mark.opacity} />
            {:else if mark.kind === "text" || mark.kind === "date"}<span class="mark-text" style:color={mark.color} style:opacity={mark.opacity} style:font-size={mark.size ? `${(mark.size / size.width) * 100}cqw` : `${(mark.rect.height * size.height * 0.75 / size.width) * 100}cqw`}>{mark.text}</span>
            {:else if mark.kind === "note"}<span class="mark-note" style:background={mark.color}>✎</span>
            {:else}<span class="mark-annotation" data-kind={mark.kind} style:--mark={mark.color}></span>{/if}
          {/if}
        {:else if mode === "pdf-image-watermark"}
          <img class="mark-picture" src={markShown || markPicture} alt="" style:opacity={opacity / 100} />
        {/if}
      {/snippet}
    </PageStage>
    <p class="help">
      {#if mode === "pdf-redact"}Drag over what to remove. Drag a box to move it, its corner to resize.
      {:else if mode === "pdf-sign"}{armed && annotationKinds.includes(armed) ? `Drag across the page to add a ${kindName(armed).toLowerCase()}.` : "Drag a box to move it, its corner to resize."}
      {:else if mode === "pdf-fill"}Outlines show where the fields are. Type the values beside the page.
      {:else}The preview shows where the watermark goes.{/if}
    </p>
  {/if}
</section>

<!-- svelte-ignore a11y_no_noninteractive_tabindex: the settings pane scrolls, so it needs a keyboard stop -->
<section class="pdf-settings" tabindex="0" aria-label="PDF settings">
  <div class="settings-head">
    <h2 class="inspector-title">Settings</h2>
    <button class="text-link" onclick={onreset} disabled={busy}>Reset</button>
  </div>
  {#if info?.digitally_signed}<div class="edit-warning" role="alert">This PDF has a digital signature. Saving a changed copy means that signature will no longer verify.</div>{/if}
  {#if info?.xfa === "only"}<div class="edit-warning" role="alert">This is an XFA form, which only some Adobe software can show or fill. Filewirl can't edit it.</div>{/if}
  {#if info?.xfa === "hybrid" && mode === "pdf-fill"}<div class="edit-warning">This form also carries an XFA copy. Filling removes that copy and keeps the ordinary fields.</div>{/if}
  <fieldset disabled={busy || !info || info.xfa === "only"}>
    {#if mode === "pdf-sign"}
      <p class="help">A visual signature: a picture or typed mark on the page. It is not a certificate (digital) signature and proves nothing about who added it.</p>
      <div class="add-tools" role="group" aria-label="Add to the page">
        {#each addKinds as entry (entry.kind)}
          <button type="button" aria-pressed={armed === entry.kind} onclick={() => choose(entry.kind)}>{entry.label}</button>
        {/each}
      </div>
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
        <SignaturePad kind={armed} {ink} onmake={(picture, uploaded) => addPicture(armed === "initials" ? "initials" : "signature", picture, uploaded)} />
      {:else if armed === "image"}
        <label class="file-pick">PNG or JPEG picture<input type="file" accept="image/png,image/jpeg" onchange={pickPicture} /></label>
      {:else if armed && annotationKinds.includes(armed)}
        <button type="button" class="choose secondary" onclick={() => add(armed!, defaultRect[armed!])}>Add in the middle of the page</button>
      {/if}
      {#if current}
        <fieldset class="edit-group">
          <legend>Selected {kindName(current.kind).toLowerCase()}</legend>
          {#if current.kind === "date"}
            <Segmented label="Date style" bind:value={dateStyle} onchange={(v) => (current!.text = dateText(v))} options={[{ value: "long", label: "Long" }, { value: "short", label: "Short" }, { value: "iso", label: "2026-01-31" }]} />
          {/if}
          {#if current.kind === "text" || current.kind === "date"}
            <TextField label="Text" bind:value={current.text} maxlength={2000} />
            <Stepper label="Text size" bind:value={current.size} min={4} max={300} emptyValue={0} placeholder="Fit" unit="pt" />
          {/if}
          {#if current.kind === "note"}<TextField label="Note" bind:value={current.text} maxlength={2000} placeholder="Write the note" />{/if}
          {#if picturedKinds.includes(current.kind)}
            <Toggle label="Remove white background" bind:checked={current.removeWhite} help="For a photographed or scanned signature." />
            <Toggle label="Recolour with one ink" bind:checked={current.recolour} />
            {#if current.recolour}<ColorField label="Ink" bind:value={current.color} defaultValue="#14213d" />{/if}
          {:else}
            <ColorField label="Colour" bind:value={current.color} defaultValue={defaultColour[current.kind]} />
          {/if}
          {#if picturedKinds.includes(current.kind) || current.kind === "text" || current.kind === "date"}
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
        Marked pages are redrawn as pictures, so their text can no longer be selected or searched. The copy also loses bookmarks, links, forms, notes, attachments, scripts, document details and tags on every page. Only marked areas are removed: check the saved copy, and mark every place the same words appear.
      </div>
      <button type="button" class="choose secondary" onclick={() => addArea({ x: 0.35, y: 0.48, width: 0.3, height: 0.04 })}>Add an area to this page</button>
      {#if areas.length}
        <ul class="area-list" aria-label="Marked areas">
          {#each areas as a, i (a.key)}
            <li><button type="button" aria-pressed={a.key === selected} onclick={() => { if (a.scope === "page") go(a.page); selected = a.key; }}>Area {i + 1}: {a.scope === "all" ? "all pages" : a.scope === "range" ? `pages ${a.range}` : `page ${a.page}`}</button><button type="button" aria-label={`Remove area ${i + 1}`} onclick={() => remove(a.key)}>×</button></li>
          {/each}
        </ul>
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
                <input bind:value={values[field.name]} readonly={field.read_only} maxlength={field.max_length ?? 10000} list={field.kind === "combo" ? `options-${field.name}` : undefined} />
                {#if field.kind === "combo"}<datalist id={`options-${field.name}`}>{#each field.options as option}<option value={option}></option>{/each}</datalist>{/if}
              {/if}
            </label>
          {/if}
        </div>
      {/each}
      {#if info?.fields.length}<Toggle label="Flatten the form" bind:checked={flatten} help="Turns every field into ordinary page content, so it can't be edited again." />{/if}
    {:else if mode === "pdf-image-watermark"}
      <label class="file-pick">{markPicture ? "Change the picture" : "PNG or JPEG picture"}<input type="file" accept="image/png,image/jpeg" onchange={pickPicture} /></label>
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
      <label class="input-row">File name<input bind:value={name} placeholder="Automatic" maxlength="200" /></label>
      <Toggle label="Protect the copy with a password" bind:checked={protect} />
      {#if protect}
        <TextField label="Password" type="password" autocomplete="new-password" bind:value={password} />
        <TextField label="Confirm" type="password" autocomplete="new-password" bind:value={confirmPassword} invalid={!!confirmPassword && password !== confirmPassword} describedby="edit-problem" />
      {/if}
    </Advanced>
  </fieldset>
  {#if problem}<p class="help pdf-problem" id="edit-problem">{problem}</p>{/if}
  {#if saved}
    <div class="pdf-saved" bind:this={savedCard}>
      <strong>{saved.name}</strong>
      <p>{saved.pages} page{saved.pages === 1 ? "" : "s"} · {formatBytes(saved.bytes)}{saved.protected ? " · Password protected" : ""}</p>
      {#each warnings as warning}<p class="help">{warning}</p>{/each}
      <button onclick={() => access("open_result")}>Open PDF</button>
      <button onclick={() => access("reveal_result")}>Show in folder</button>
    </div>
  {/if}
</section>
<div class="pdf-action-area">
  <ToolActionBar primaryLabel={runLabel} primaryDisabled={!!problem || !info || info.xfa === "only"} {busy} count={1} outputSummary={saved?.name ?? ""} {status} {problem} progress={completed} progressMax={busy && total > 1 ? total : 0} progressLabel="Pages processed" onprimary={save} oncancel={cancel} />
</div>
