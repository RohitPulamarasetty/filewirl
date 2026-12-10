<script lang="ts">
  import { imageInputs } from "./files";
  import { isMac } from "./interfaceScale";
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { untrack, tick } from "svelte";
  import ImageThumbnail from "./ImageThumbnail.svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import { requestPreview } from "./previewClient";
  import { arrangeLabel, labelInk, moveIds, parseHex, zoomAround, type Layout } from "./combine";

  type FileItem = { id: string; name: string; info: { width: number; height: number; editable: boolean; format: string; bytes?: number } };
  type Cell = { x: number; y: number; width: number; height: number; scaled_width: number; scaled_height: number; offset_x: number; offset_y: number };
  type Sheet = { width: number; height: number; cells: Cell[]; label_height: number; font_px: number; size: number; reduced: boolean; columns: number; rows: number };
  type Saved = { id: string; name: string; width: number; height: number; images: number; bytes: number };
  let { files, onchoose, onclear, onsaved, active = true, busy = $bindable(false), request, hovering = false } = $props<{
    hovering?: boolean;
    files: FileItem[];
    /** Empties the selection; files on disk are untouched. */
    onclear?: () => void;
    /** An arrangement understood from search (“combine photos vertically”); shown for review. */
    request?: { layout?: string; columns?: number };
    onchoose: (append?: boolean) => void;
    onsaved?: (saved: Saved, options: Record<string, unknown>) => void;
    active?: boolean;
    busy?: boolean;
  }>();

  // Settings ------------------------------------------------------------------
  const storageKey = "filewirl-combine-settings";
  const defaults = {
    layout: "row" as Layout, labels: false, columns: 0, rows: 0, sizeMode: "auto", size: 800, sizing: "match",
    fit: "contain", align: "center", gap: 16, padding: 16, background: "#ffffff", transparent: false,
    format: "png", quality: 90, labelSize: 0, labelColour: "", name: "",
  };
  function remembered() {
    try {
      const value = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
      return { ...defaults, ...(value && typeof value === "object" ? value : {}), name: "" };
    } catch {
      return { ...defaults };
    }
  }
  const start = remembered();
  let layout = $state<Layout>(start.layout), labels = $state(start.labels), columns = $state(start.columns), rows = $state(start.rows);
  let sizeMode = $state(start.sizeMode), size = $state(start.size), fit = $state(start.fit), align = $state(start.align);
  let gap = $state(start.gap), padding = $state(start.padding), background = $state(start.background), transparent = $state(start.transparent);
  let format = $state(start.format), quality = $state(start.quality), labelSize = $state(start.labelSize), labelColour = $state(start.labelColour);
  let name = $state(""), advanced = $state(false);
  let directory = $state<{ id: string; name: string } | null>(null), saveTo = $state("originals");
  $effect(() => {
    const value = { layout, labels, columns, rows, sizeMode, size, sizing: sizeMode === "original" ? "original" : "match", fit, align, gap, padding, background, transparent, format, quality, labelSize, labelColour };
    try { localStorage.setItem(storageKey, JSON.stringify(value)); } catch { /* Remembering settings is optional. */ }
  });
  const preset = $derived(layout === "grid" && labels ? "sheet" : layout);
  $effect(() => {
    if (!request?.layout) return;
    const { layout: wanted, columns: c } = request;
    untrack(() => {
      choosePreset(wanted);
      if (c && (wanted === "grid" || wanted === "sheet")) columns = c;
    });
  });
  function choosePreset(value: string) {
    if (busy) return;
    if (value === "sheet") { layout = "grid"; labels = true; }
    else { layout = value as Layout; if (value === "grid") labels = false; }
  }
  const lossy = $derived(format !== "png");
  const clear = $derived(transparent && format !== "jpeg");
  const options = $derived({
    layout, columns: layout === "grid" ? columns || 0 : 0, rows: layout === "grid" && !columns ? rows || 0 : 0,
    size: sizeMode === "custom" ? Math.round(size) : 0, sizing: sizeMode === "original" ? "original" : "match",
    align, gap: Math.round(gap), padding: Math.round(padding),
    background: [...parseHex(background), clear ? 0 : 255], fit, labels,
    label_size: labels ? Math.round(labelSize) || 0 : 0,
    label_colour: labels && labelColour ? [...parseHex(labelColour), 255] : null,
    format, quality: Math.round(quality), name: name.trim() || null,
  });
  const formValid = $derived(
    [gap, padding].every((v) => Number.isFinite(v) && v >= 0 && v <= 2000) &&
    (sizeMode !== "custom" || (Number.isFinite(size) && size >= 1 && size <= 16384)) &&
    [columns, rows].every((v) => Number.isInteger(v) && v >= 0 && v <= 1000) &&
    (!lossy || (quality >= 1 && quality <= 100)) && labelSize >= 0 && labelSize <= 400 &&
    !/[\\/:*?"<>|\u0000-\u001f]/.test(name),
  );

  // Order ---------------------------------------------------------------------
  let order = $state<string[]>([]), removed = $state<string[]>([]);
  $effect(() => {
    const ids = files.map((f: FileItem) => f.id);
    untrack(() => {
      order = [...order.filter((id) => ids.includes(id)), ...ids.filter((id: string) => !order.includes(id))];
      removed = removed.filter((id) => ids.includes(id));
    });
  });
  const ordered: FileItem[] = $derived(order.filter((id) => !removed.includes(id)).map((id) => files.find((f: FileItem) => f.id === id)).filter((f): f is FileItem => !!f));
  const unusable = $derived(ordered.filter((f) => !f.info.editable));
  let status = $state(""), error = $state("");
  function move(id: string, offset: number) {
    if (busy) return;
    const visible = ordered.map((f) => f.id), neighbour = visible[visible.indexOf(id) + offset];
    if (!neighbour) return;
    order = moveIds(order, [id], order.indexOf(neighbour) + (offset > 0 ? 1 : 0));
    status = `${files.find((f: FileItem) => f.id === id)?.name} is now image ${ordered.findIndex((f) => f.id === id) + 1}.`;
    void tick().then(() => document.querySelector<HTMLElement>(`[data-combine-id="${id}"]`)?.focus());
  }
  function remove(id: string) {
    if (busy) return;
    const index = ordered.findIndex((f) => f.id === id);
    removed = [...removed, id];
    status = `${files.find((f: FileItem) => f.id === id)?.name} removed from this sheet. The file is unchanged.`;
    void tick().then(() => document.querySelector<HTMLElement>(`[data-combine-id="${ordered[Math.min(index, ordered.length - 1)]?.id}"]`)?.focus());
  }
  function sortByName(reverse = false) {
    if (busy) return;
    const names = new Map<string, string>(files.map((f: FileItem) => [f.id, f.name] as [string, string]));
    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
    order = [...order].sort((a, b) => collator.compare(names.get(a) ?? "", names.get(b) ?? "") * (reverse ? -1 : 1));
    status = reverse ? "Sorted by name, Z to A." : "Sorted by name, A to Z.";
  }
  function itemKey(event: KeyboardEvent, id: string) {
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowLeft")) { event.preventDefault(); move(id, -1); }
    else if (event.altKey && (event.key === "ArrowDown" || event.key === "ArrowRight")) { event.preventDefault(); move(id, 1); }
    else if (event.key === "Delete" || event.key === "Backspace") { event.preventDefault(); remove(id); }
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      const index = ordered.findIndex((f) => f.id === id) + (event.key === "ArrowUp" ? -1 : 1);
      document.querySelector<HTMLElement>(`[data-combine-id="${ordered[index]?.id}"]`)?.focus();
    }
  }
  // Pointer reordering works the same in every system webview.
  let list = $state<HTMLElement>();
  let drag = $state<{ id: string; x: number; y: number; moving: boolean; at: number } | null>(null);
  function pointerDown(event: PointerEvent, id: string) {
    if (event.button !== 0 || busy || (event.target as Element).closest("button")) return;
    drag = { id, x: event.clientX, y: event.clientY, moving: false, at: -1 };
    addEventListener("pointermove", pointerMove);
    addEventListener("pointerup", pointerUp, { once: true });
    addEventListener("pointercancel", pointerUp, { once: true });
  }
  function pointerMove(event: PointerEvent) {
    if (!drag || !list) return;
    if (!drag.moving && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5) return;
    drag.moving = true;
    let at = ordered.length;
    for (const row of list.querySelectorAll<HTMLElement>("[data-index]")) {
      const r = row.getBoundingClientRect();
      if (event.clientY < r.top + r.height / 2) { at = Number(row.dataset.index); break; }
    }
    drag.at = at;
  }
  function pointerUp() {
    removeEventListener("pointermove", pointerMove);
    removeEventListener("pointercancel", pointerUp);
    if (drag?.moving && drag.at >= 0) {
      const id = drag.id, target = ordered[drag.at]?.id;
      if (target !== id) order = moveIds(order, [id], target ? order.indexOf(target) : order.length);
      status = `${files.find((f: FileItem) => f.id === id)?.name} moved to position ${ordered.findIndex((f) => f.id === id) + 1}.`;
    }
    drag = null;
  }

  // Layout --------------------------------------------------------------------
  let sheet = $state<Sheet | null>(null), planning = $state(false), layoutError = $state(""), planned = $state("");
  const ids = $derived(ordered.map((f) => f.id));
  const signature = $derived(JSON.stringify({ ids, options }));
  let ticket = 0;
  $effect(() => {
    const input = ids, settings = options, sig = signature, enough = input.length >= 2 && unusable.length === 0;
    const run = ++ticket;
    layoutError = "";
    if (!enough || !formValid) { sheet = null; planning = false; planned = sig; return; }
    planning = true;
    const timer = setTimeout(() => {
      invoke<Sheet>("combine_layout", { ids: input, options: settings })
        .then((result) => { if (run === ticket) { sheet = result; planned = sig; } })
        .catch((e) => { if (run === ticket) { layoutError = explain(e); sheet = null; } })
        .finally(() => { if (run === ticket) planning = false; });
    }, 120);
    return () => clearTimeout(timer);
  });
  const ready = $derived(!!sheet && !planning && planned === signature && formValid && !layoutError && (saveTo !== "folder" || !!directory));

  // Preview canvas --------------------------------------------------------------
  let viewport = $state<HTMLDivElement>();
  let viewWidth = $state(600), viewHeight = $state(420);
  let zoomMode = $state<"fit" | number>("fit");
  const fitZoom = $derived(sheet ? Math.min(1, (viewWidth - 48) / sheet.width, (viewHeight - 48) / sheet.height) : 1);
  const zoom = $derived(zoomMode === "fit" ? fitZoom : zoomMode);
  const zoomPercent = $derived(Math.round(zoom * 100));
  function setZoom(value: number, anchor?: { x: number; y: number }) {
    if (!sheet || !viewport) return;
    const next = Math.min(8, Math.max(0.02, value));
    const scroll = zoomAround(zoom, next, anchor ?? { x: viewWidth / 2, y: viewHeight / 2 }, { left: viewport.scrollLeft, top: viewport.scrollTop }, frame());
    zoomMode = next;
    void tick().then(() => { if (viewport) { viewport.scrollLeft = scroll.left; viewport.scrollTop = scroll.top; } });
  }
  /** The sheet's top-left inside the scrolled content, which centres smaller sheets. */
  function frame() {
    return { width: viewWidth, height: viewHeight, sheetWidth: (sheet?.width ?? 0), sheetHeight: (sheet?.height ?? 0) };
  }
  function wheel(event: WheelEvent) {
    if (!(event.ctrlKey || event.metaKey) || !viewport) return;
    event.preventDefault();
    const box = viewport.getBoundingClientRect();
    setZoom(zoom * Math.exp(-event.deltaY * 0.0022), { x: event.clientX - box.left, y: event.clientY - box.top });
  }
  let pan: { x: number; y: number; left: number; top: number } | null = null;
  function panStart(event: PointerEvent) {
    if (event.button !== 0 && event.button !== 1) return;
    if (!viewport || (viewport.scrollWidth <= viewport.clientWidth && viewport.scrollHeight <= viewport.clientHeight)) return;
    pan = { x: event.clientX, y: event.clientY, left: viewport.scrollLeft, top: viewport.scrollTop };
    viewport.setPointerCapture(event.pointerId);
  }
  function panMove(event: PointerEvent) {
    if (!pan || !viewport) return;
    viewport.scrollLeft = pan.left - (event.clientX - pan.x);
    viewport.scrollTop = pan.top - (event.clientY - pan.y);
  }
  function viewKey(event: KeyboardEvent) {
    if (event.key === "+" || event.key === "=") { event.preventDefault(); setZoom(zoom * 1.25); }
    else if (event.key === "-") { event.preventDefault(); setZoom(zoom / 1.25); }
    else if (event.key === "0") { event.preventDefault(); zoomMode = "fit"; }
    else if (event.key === "1") { event.preventDefault(); setZoom(1); }
  }
  $effect(() => {
    if (!viewport) return;
    const observer = new ResizeObserver(([entry]) => { viewWidth = entry.contentRect.width; viewHeight = entry.contentRect.height; });
    observer.observe(viewport);
    return () => observer.disconnect();
  });
  // Proxies are sized for what is on screen and share one pixel budget.
  /** What each cell shows: the best proxy loaded so far for its image. */
  let previews = $state<Record<string, string>>({});
  const proxyEdge = $derived.by(() => {
    if (!sheet) return 0;
    const largest = Math.max(...sheet.cells.map((c) => Math.max(c.scaled_width, c.scaled_height)));
    const wanted = largest * Math.min(zoom, 1.5) * (globalThis.devicePixelRatio || 1);
    const budget = Math.sqrt(48_000_000 / Math.max(1, sheet.cells.length));
    const edge = Math.min(wanted, budget, 2048);
    return [64, 128, 256, 384, 512, 768, 1024, 1536, 2048].find((b) => b >= edge) ?? 2048;
  });
  /** Edge of the proxy each image currently shows; never reactive. */
  const shown = new Map<string, number>();
  $effect(() => {
    const edge = proxyEdge, wanted = ordered.map((f) => f.id), visible = active;
    if (!edge || !visible) return;
    const controller = new AbortController();
    for (const id of [...shown.keys()]) if (!wanted.includes(id)) shown.delete(id);
    void (async () => {
      for (const id of wanted) {
        if (controller.signal.aborted) break;
        if ((shown.get(id) ?? 0) >= edge) continue;
        try {
          const src = await requestPreview(id, edge, controller.signal);
          if (src && !controller.signal.aborted) {
            shown.set(id, edge);
            previews = { ...untrack(() => previews), [id]: src };
          }
        } catch { /* The cell keeps its placeholder. */ }
      }
    })();
    return () => controller.abort();
  });
  const pictureOf = (id: string) => previews[id];
  const ink = $derived(labelColour || labelInk(parseHex(background), clear));
  const backgroundCss = $derived(clear ? "transparent" : background);

  // Export ----------------------------------------------------------------------
  let saved = $state<Saved | null>(null), savedSignature = $state(""), stage = $state(""), completed = $state(0), total = $state(0);
  async function folder() {
    try { directory = await invoke("choose_output_directory"); if (directory) saveTo = "folder"; } catch (e) { error = explain(e); }
  }
  async function combine() {
    if (!ready || busy) return;
    const exporting = signature, settings = options;
    busy = true; error = ""; stage = "waiting"; completed = 0; total = ordered.length;
    status = "Preparing your combined image…";
    const progress = new Channel<{ stage: string; completed?: number; total?: number }>();
    progress.onmessage = (p) => {
      stage = p.stage; completed = p.completed ?? completed; total = p.total ?? total;
      status = stage === "waiting" ? "Waiting for another job to finish…" : stage === "writing" ? "Saving the finished image…" : `Placing images · ${completed} of ${total}`;
    };
    try {
      saved = await invoke<Saved>("combine_images", { ids, options: settings, outputDirectoryId: saveTo === "folder" ? directory?.id : null, progress });
      savedSignature = exporting;
      onsaved?.(saved, settings);
      status = `${saved.name} is ready. Your originals are unchanged.`;
    } catch (e) {
      error = explain(e);
      status = "No new image was saved. Your originals are unchanged.";
    } finally {
      busy = false; stage = "";
    }
  }
  async function cancel() { status = "Stopping at a safe checkpoint…"; try { await invoke("cancel_job"); } catch (e) { error = explain(e); } }
  async function access(action: string) { if (saved) try { await invoke(action, { id: saved.id }); } catch (e) { error = explain(e); } }
  const sizeLabel = $derived(layout === "row" ? "Height" : layout === "column" ? "Width" : "Cell size");
  const alignOptions = $derived(arrangeLabel(layout).map(([value, label]) => ({ value, label })));
  const bytes = (n: number) => n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`;
  const presets: [string, string][] = [["row", "Row"], ["column", "Column"], ["grid", "Grid"], ["sheet", "Contact sheet"]];
  const swatches = ["#ffffff", "#f2f2f4", "#16181d", "#000000"];
</script>

<section class="heading combine-heading">
  <div>
    <span class="heading-icon"><OperationIcon kind="combine" size={36} /></span>
    <h1 tabindex="-1">Combine images</h1>
    <p>Join photos side by side, stacked, in a grid or as a labelled contact sheet.</p>
  </div>
  {#if files.length}<div class="selection-bar"><span class="selection-count">{files.length} {files.length===1?"image":"images"} selected</span>{#if onclear}<button class="text-link" onclick={onclear} disabled={busy}>Clear</button>{/if}<button class="secondary" onclick={() => onchoose(true)} disabled={busy}>+ Add images</button></div>{/if}
</section>

{#if !files.length}
  <DropStart icon="combine" title="Drop two or more images" label="Choose images" {hovering} note={imageInputs(isMac).join(" · ")}>
    {#snippet actions()}<button class="choose" onclick={() => onchoose(false)}>Choose images</button>{/snippet}
  </DropStart>
{:else}
  <div class="combine-workspace">
    <section class="combine-images" aria-labelledby="combine-images-title">
      <header>
        <h2 id="combine-images-title">Images <span>{ordered.length}</span></h2>
        <ChoiceSelect label="Arrange images" value="" quiet disabled={busy || ordered.length < 2}
          options={[{ value: "", label: "Sort" }, { value: "az", label: "Name A–Z" }, { value: "za", label: "Name Z–A" }, { value: "reverse", label: "Reverse order" }]}
          onchange={(v) => { if (v === "az") sortByName(); else if (v === "za") sortByName(true); else if (v === "reverse") { order = [...order].reverse(); status = "Order reversed."; } }} />
      </header>
      <ol class="combine-list" bind:this={list} aria-describedby="combine-order-help">
        {#each ordered as file, i (file.id)}
          <li data-index={i} class:dragging={drag?.moving && drag.id === file.id} class:drop-before={drag?.moving && drag.at === i && drag.id !== file.id}
            class:drop-after={drag?.moving && drag.at === ordered.length && i === ordered.length - 1}>
            <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
            <div class="combine-item" role="group" aria-roledescription="sortable image" tabindex="0" data-combine-id={file.id}
              aria-label={`Image ${i + 1} of ${ordered.length}: ${file.name}, ${file.info.width} by ${file.info.height}`}
              onpointerdown={(e) => pointerDown(e, file.id)} onkeydown={(e) => itemKey(e, file.id)}>
              <span class="combine-grip" aria-hidden="true"><svg viewBox="0 0 8 14" width="8" height="14"><circle cx="2" cy="3" r="1.1"/><circle cx="6" cy="3" r="1.1"/><circle cx="2" cy="7" r="1.1"/><circle cx="6" cy="7" r="1.1"/><circle cx="2" cy="11" r="1.1"/><circle cx="6" cy="11" r="1.1"/></svg></span>
              <ImageThumbnail id={file.id} available={file.info.editable} />
              <span class="combine-name">{file.name}<small>{file.info.editable ? `${file.info.width} × ${file.info.height}` : "Colour profile not supported"}</small></span>
              <span class="combine-actions">
                <button title="Move earlier" aria-label={`Move ${file.name} earlier`} disabled={busy || i === 0} onclick={() => move(file.id, -1)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m4 10 4-4 4 4"/></svg></button>
                <button title="Move later" aria-label={`Move ${file.name} later`} disabled={busy || i === ordered.length - 1} onclick={() => move(file.id, 1)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m4 6 4 4 4-4"/></svg></button>
                <button title="Remove from sheet" aria-label={`Remove ${file.name} from the sheet`} disabled={busy} onclick={() => remove(file.id)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="m4.5 4.5 7 7m0-7-7 7"/></svg></button>
              </span>
            </div>
          </li>
        {/each}
      </ol>
      <p id="combine-order-help" class="help">Drag to reorder. With the keyboard, Option or Alt plus an arrow key moves the focused image.</p>
      {#if removed.length}<button class="text-button" onclick={() => { removed = []; status = "Removed images restored."; }} disabled={busy}>Restore {removed.length} removed</button>{/if}
    </section>

    <section class="combine-preview" aria-label="Combined image preview">
      <div class="combine-toolbar">
        <span class="combine-dimensions">{#if sheet}{sheet.width.toLocaleString()} × {sheet.height.toLocaleString()} px{:else}Preview{/if}</span>
        <div class="combine-zoom" role="group" aria-label="Preview zoom">
          <button aria-label="Zoom out" title="Zoom out" disabled={!sheet} onclick={() => setZoom(zoom / 1.25)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9"/></svg></button>
          <input type="range" min="2" max="800" step="1" value={zoomPercent} disabled={!sheet} aria-label="Zoom" aria-valuetext={`${zoomPercent}%`} oninput={(e) => setZoom(Number(e.currentTarget.value) / 100)} />
          <button aria-label="Zoom in" title="Zoom in" disabled={!sheet} onclick={() => setZoom(zoom * 1.25)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9M8 3.5v9"/></svg></button>
          <output>{zoomPercent}%</output>
          <button class="combine-zoom-text" aria-pressed={zoomMode === "fit"} disabled={!sheet} onclick={() => (zoomMode = "fit")}>Fit</button>
          <button class="combine-zoom-text" aria-pressed={zoomMode === 1} disabled={!sheet} onclick={() => setZoom(1)}>100%</button>
        </div>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div class="combine-viewport" class:checker={clear} bind:this={viewport} tabindex="0" role="region"
        aria-label="Combined image preview. Plus and minus zoom; 0 fits; 1 shows actual size."
        onwheel={wheel} onpointerdown={panStart} onpointermove={panMove} onpointerup={() => (pan = null)} onkeydown={viewKey}>
        {#if sheet}
          <div class="combine-stage" style:width={`${Math.max(sheet.width * zoom + 48, viewWidth)}px`} style:height={`${Math.max(sheet.height * zoom + 48, viewHeight)}px`}>
            <div class="combine-sheet" style:width={`${sheet.width * zoom}px`} style:height={`${sheet.height * zoom}px`}>
              <div class="combine-paper" style:width={`${sheet.width}px`} style:height={`${sheet.height}px`} style:transform={`scale(${zoom})`} style:background={backgroundCss}>
                {#each sheet.cells as cell, i (ordered[i]?.id ?? i)}
                  {@const file = ordered[i]}
                  {@const src = file ? pictureOf(file.id) : undefined}
                  <div class="combine-cell" style:left={`${cell.x}px`} style:top={`${cell.y}px`} style:width={`${cell.width}px`} style:height={`${cell.height}px`}>
                    {#if src}<img {src} alt="" draggable="false" style:left={`${cell.offset_x}px`} style:top={`${cell.offset_y}px`} style:width={`${cell.scaled_width}px`} style:height={`${cell.scaled_height}px`} />
                    {:else}<span class="combine-pending" style:left={`${Math.max(0, cell.offset_x)}px`} style:top={`${Math.max(0, cell.offset_y)}px`} style:width={`${Math.min(cell.width, cell.scaled_width)}px`} style:height={`${Math.min(cell.height, cell.scaled_height)}px`}></span>{/if}
                  </div>
                  {#if sheet.label_height && file}
                    <span class="combine-label" style:left={`${cell.x + 2}px`} style:top={`${cell.y + cell.height}px`} style:width={`${Math.max(0, cell.width - 4)}px`} style:height={`${sheet.label_height}px`} style:line-height={`${sheet.label_height}px`} style:font-size={`${sheet.font_px}px`} style:color={ink}>{file.name.replace(/\.[^.]+$/, "")}</span>
                  {/if}
                {/each}
              </div>
            </div>
          </div>
        {:else}
          <div class="combine-placeholder">
            {#if ordered.length < 2}<p>Add at least one more image to combine.</p><button class="secondary" onclick={() => onchoose(true)} disabled={busy}>Add images</button>
            {:else if unusable.length}<p>{unusable[0].name} uses a colour profile that can't be combined safely. Remove it to continue.</p>
            {:else if layoutError}<p role="alert">{layoutError}</p>
            {:else if !formValid}<p>Check the highlighted settings.</p>
            {:else}<p>Arranging images…</p>{/if}
          </div>
        {/if}
      </div>
      <p class="combine-note">
        {#if sheet?.reduced}Images were scaled to {sheet.size} px so the result stays under 150 megapixels.{:else if sheet}{ordered.length} images · {layout === "grid" ? `${sheet.columns} × ${sheet.rows} grid · ` : ""}{sizeMode === "original" ? "original sizes" : `${sizeLabel.toLowerCase()} ${sheet.size} px`}{/if}
      </p>
    </section>

    <section class="combine-settings" aria-label="Combine settings">
      <fieldset disabled={busy}>
        <legend class="sr-only">Arrangement</legend>
        <div class="combine-presets" role="radiogroup" aria-label="Arrangement">
          {#each presets as [value, label]}
            <label class:selected={preset === value}>
              <input type="radio" name="combine-preset" {value} checked={preset === value} onchange={() => choosePreset(value)} />
              <svg viewBox="0 0 32 24" width="32" height="24" aria-hidden="true">
                {#if value === "row"}<rect x="2" y="6" width="8" height="12" rx="1.5"/><rect x="12" y="6" width="8" height="12" rx="1.5"/><rect x="22" y="6" width="8" height="12" rx="1.5"/>
                {:else if value === "column"}<rect x="9" y="1.5" width="14" height="6" rx="1.5"/><rect x="9" y="9" width="14" height="6" rx="1.5"/><rect x="9" y="16.5" width="14" height="6" rx="1.5"/>
                {:else if value === "grid"}<rect x="6" y="2" width="9" height="9" rx="1.5"/><rect x="17" y="2" width="9" height="9" rx="1.5"/><rect x="6" y="13" width="9" height="9" rx="1.5"/><rect x="17" y="13" width="9" height="9" rx="1.5"/>
                {:else}<rect x="6" y="1.5" width="9" height="7" rx="1.2"/><rect x="17" y="1.5" width="9" height="7" rx="1.2"/><path d="M7 10.6h7M18 10.6h7"/><rect x="6" y="13" width="9" height="7" rx="1.2"/><rect x="17" y="13" width="9" height="7" rx="1.2"/><path d="M7 22h7M18 22h7"/>{/if}
              </svg>
              <span>{label}</span>
            </label>
          {/each}
        </div>

        {#if layout === "grid"}
          <div class="combine-pair">
            <label>Columns<input type="number" min="0" max="1000" placeholder="Auto" value={columns || ""} oninput={(e) => (columns = Number(e.currentTarget.value) || 0)} /></label>
            <label>Rows<input type="number" min="0" max="1000" placeholder="Auto" value={columns ? "" : rows || ""} disabled={!!columns} title={columns ? "Rows follow the column count" : undefined} oninput={(e) => (rows = Number(e.currentTarget.value) || 0)} /></label>
          </div>
        {/if}

        <div class="combine-field">
          <span id="combine-size-label">Image size</span>
          <ChoiceSelect label="Image size" bind:value={sizeMode} options={[{ value: "auto", label: "Automatic" }, { value: "custom", label: `Custom ${sizeLabel.toLowerCase()}` }, { value: "original", label: "Keep original sizes" }]} />
        </div>
        {#if sizeMode === "custom"}<label class="combine-field">{sizeLabel} (px)<input type="number" min="1" max="16384" bind:value={size} /></label>{/if}

        <label class="combine-field combine-slider">
          <span>Spacing <output>{gap} px</output></span>
          <input type="range" aria-label="Spacing" min="0" max="200" bind:value={gap} aria-valuetext={`${gap} pixels`} />
        </label>

        <div class="combine-field">
          <span>Background</span>
          <div class="combine-swatches" role="group" aria-label="Background colour">
            {#each swatches as colour}<button class="swatch" style:background={colour} aria-label={`Background ${colour}`} aria-pressed={!clear && background === colour} onclick={() => { background = colour; transparent = false; }}></button>{/each}
            <button class="swatch checker" aria-label="Transparent background" aria-pressed={clear} disabled={format === "jpeg"} title={format === "jpeg" ? "JPEG has no transparency" : "Transparent"} onclick={() => (transparent = true)}></button>
            <label class="swatch custom" title="Choose a colour"><input type="color" aria-label="Custom background colour" value={background} oninput={(e) => { background = e.currentTarget.value; transparent = false; }} /></label>
          </div>
        </div>

        <div class="combine-field">
          <span>Save as</span>
          <div class="segmented compact" role="radiogroup" aria-label="Output format">
            {#each [["png", "PNG"], ["jpeg", "JPEG"], ["webp", "WebP"]] as [value, label]}<label><input type="radio" name="combine-format" {value} checked={format === value} onchange={() => (format = value)} />{label}</label>{/each}
          </div>
        </div>
        {#if lossy}<label class="combine-field combine-slider"><span>Quality <output>{quality}</output></span><input type="range" aria-label="Quality" min="1" max="100" bind:value={quality} aria-valuetext={`${quality} percent`} /></label>{/if}
        {#if format === "jpeg" && transparent}<p class="help">JPEG has no transparency, so clear areas use the background colour.</p>{/if}

        <details class="combine-advanced" bind:open={advanced}>
          <summary>Advanced settings</summary>
          {#if layout === "grid" && sizeMode !== "original"}
            <div class="combine-field"><span>Image fit</span><ChoiceSelect label="Image fit" bind:value={fit} options={[{ value: "contain", label: "Show whole image" }, { value: "cover", label: "Fill cell and trim" }]} /></div>
          {/if}
          {#if layout === "grid" || sizeMode === "original" || layout === "column"}
            <div class="combine-field"><span>Alignment</span><ChoiceSelect label="Alignment" bind:value={align} options={alignOptions} /></div>
          {/if}
          <label class="combine-field combine-slider"><span>Outer padding <output>{padding} px</output></span><input type="range" aria-label="Outer padding" min="0" max="200" bind:value={padding} aria-valuetext={`${padding} pixels`} /></label>
          <label class="check"><input type="checkbox" bind:checked={labels} /> Show file names</label>
          {#if labels}
            <label class="combine-field">Label size (px)<input type="number" min="0" max="400" placeholder="Auto" value={labelSize || ""} oninput={(e) => (labelSize = Number(e.currentTarget.value) || 0)} /></label>
            <div class="combine-field"><span>Label colour</span>
              <div class="combine-swatches">
                <button class="text-button" aria-pressed={!labelColour} onclick={() => (labelColour = "")}>Automatic</button>
                <label class="swatch custom" title="Choose a label colour"><input type="color" aria-label="Label colour" value={labelColour || ink} oninput={(e) => (labelColour = e.currentTarget.value)} /></label>
              </div>
            </div>
          {/if}
          <label class="combine-field">File name<input placeholder={`${ordered[0]?.name.replace(/\.[^.]+$/, "") ?? "image"}-combined`} maxlength="200" bind:value={name} /></label>
          <div class="combine-field"><span>Save to</span>
            <ChoiceSelect label="Save to" value={saveTo} options={[{ value: "originals", label: "Beside the first image" }, { value: "folder", label: directory ? directory.name : "Choose a folder…" }]} onchange={(v) => { if (v === "folder" && !directory) void folder(); else saveTo = v; }} />
          </div>
          {#if saveTo === "folder" && directory}<button class="text-button" onclick={folder}>Change folder</button>{/if}
          <button class="text-button" onclick={() => { const keep = { layout, labels }; ({ columns, rows, sizeMode, size, fit, align, gap, padding, background, transparent, format, quality, labelSize, labelColour } = { ...defaults }); layout = keep.layout; labels = keep.labels; status = "Settings reset."; }}>Reset settings</button>
        </details>
      </fieldset>

      {#if !formValid}<p class="error" role="alert">Check the size, spacing and file name values.</p>{/if}
      <button class="run" disabled={!ready || busy} onclick={combine}>{busy ? "Combining…" : `Combine ${ordered.length} images`}</button>
      {#if busy}
        <button class="cancel" onclick={cancel}>Cancel</button>
        {#if total}<progress value={completed} max={total} aria-label="Images placed"></progress>{/if}
      {/if}
      {#if saved}
        <div class="combine-saved" role="group" aria-label="Saved image">
          <strong>{saved.name}</strong>
          <p>{saved.width.toLocaleString()} × {saved.height.toLocaleString()} px · {bytes(saved.bytes)} · {saved.images} images</p>
          {#if savedSignature !== signature}<p>Saved with earlier settings. Combine again to apply your changes.</p>{/if}
          <div><button onclick={() => access("open_result")}>Open</button><button onclick={() => access("reveal_result")}>Show in folder</button></div>
        </div>
      {/if}
      <p class="help">Originals are never changed and existing files are never replaced. Metadata such as GPS location is not copied.</p>
    </section>
  </div>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}
<p class="sr-only" role="status" aria-live="polite">{status}</p>
