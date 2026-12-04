<script lang="ts">
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import registry from "./toolRegistry.json";
  import {
    type PdfDocument,
    type PdfPage,
    type PdfRun,
    formatBytes,
    pagesIn,
    pagesOf,
    paperName,
    parseRanges,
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
    directory: boolean;
  };
  export type PdfSaveRecord = {
    mode: string;
    title: string;
    documents: PdfDocument[];
    saved: PdfSaved;
  };
  type Choice = { documents: PdfDocument[]; rejected: { name: string; message: string }[] };

  let {
    mode,
    busy = $bindable(false),
    onsaved,
  }: { mode: string; busy?: boolean; onsaved?: (record: PdfSaveRecord) => void } = $props();

  const tool = $derived(registry.find((t) => t.id === mode));
  /** Tools that work on one document at a time. */
  const single = $derived(!["pdf-organize", "pdf-merge"].includes(mode));
  const selectable = $derived(["pdf-extract", "pdf-rotate", "pdf-organize"].includes(mode));

  let documents = $state<PdfDocument[]>([]);
  let board = $state<PdfPage[]>([]);
  let activeId = $state("");
  let docPages = $state<PdfPage[]>([]);
  let selected = $state<string[]>([]);
  let mergeOrder = $state<string[]>([]);
  let dragged = $state<string | null>(null);

  let splitMode = $state<"every" | "chunks" | "ranges">("every");
  let splitSize = $state(2);
  let rangeText = $state("");
  let pickText = $state("");
  let metadata = $state<"keep" | "remove" | "set">("keep");
  let details = $state({ title: "", author: "", subject: "", keywords: "" });
  let compress = $state(true);
  let name = $state("");
  let destination = $state<"originals" | "folder">("originals");
  let directory = $state<{ id: string; name: string } | null>(null);

  let choosing = $state(false);
  let error = $state("");
  let notices = $state<string[]>([]);
  let status = $state("");
  let stage = $state("");
  let completed = $state(0);
  let total = $state(0);
  let saved = $state<PdfSaved | null>(null);
  let savedFrom = $state(0);

  const hues = ["#d92d20", "#2563eb", "#0f9f6e", "#c026d3", "#e0820a", "#0891b2", "#7c4ff0", "#4d7c0f"];
  const hue = (id: string) => hues[Math.max(0, documents.findIndex((d) => d.id === id)) % hues.length];
  const active = $derived(documents.find((d) => d.id === activeId) ?? documents[0]);
  const docName = (id: string) => documents.find((d) => d.id === id)?.name ?? "PDF";

  /** Keeps every view in step with the chosen documents. */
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
  }

  $effect(() => {
    const doc = active;
    docPages = doc ? pagesOf(doc) : [];
    selected = [];
    pickText = "";
    rangeText = doc ? `1-${Math.min(doc.info.pages, 3)}` : "";
    if (doc) {
      details = {
        title: doc.info.title ?? "",
        author: doc.info.author ?? "",
        subject: doc.info.subject ?? "",
        keywords: doc.info.keywords ?? "",
      };
    }
  });
  $effect(() => {
    metadata = mode === "pdf-properties" ? "set" : "keep";
    compress = true;
    saved = null;
    error = "";
    notices = [];
    status = "";
  });

  onMount(async () => {
    try {
      sync(await invoke<PdfDocument[]>("pdf_selection"));
    } catch {}
  });

  async function choose(append: boolean) {
    if (busy || choosing) return;
    choosing = true;
    error = "";
    notices = [];
    status = "Reading your PDFs…";
    try {
      const choice = await invoke<Choice>("choose_pdfs", { append: append && !single });
      sync(choice.documents);
      notices = choice.rejected.map((r) => `${r.name}: ${r.message}`);
      if (single && choice.documents.length) activeId = choice.documents[choice.documents.length - 1].id;
      status = choice.documents.length
        ? `${choice.documents.length} PDF${choice.documents.length === 1 ? "" : "s"} ready.`
        : "";
      saved = null;
    } catch (e) {
      error = String(e);
      status = "";
    } finally {
      choosing = false;
    }
  }
  async function remove(id: string) {
    try {
      sync(await invoke<PdfDocument[]>("remove_pdf", { id }));
      saved = null;
    } catch (e) {
      error = String(e);
    }
  }
  async function folder() {
    try {
      directory = await invoke("choose_output_directory");
    } catch (e) {
      error = String(e);
    }
  }

  // Page board editing -------------------------------------------------------
  const view = $derived(mode === "pdf-organize" ? board : docPages);
  function setView(next: PdfPage[]) {
    if (mode === "pdf-organize") board = next;
    else docPages = next;
    saved = null;
  }
  function move(key: string, offset: number) {
    const list = [...view];
    const from = list.findIndex((p) => p.key === key);
    const to = from + offset;
    if (from < 0 || to < 0 || to >= list.length) return;
    [list[from], list[to]] = [list[to], list[from]];
    setView(list);
    status = `Page moved to position ${to + 1}.`;
  }
  function dropOn(key: string) {
    if (!dragged || dragged === key) return;
    const list = view.filter((p) => p.key !== dragged);
    const moving = view.find((p) => p.key === dragged);
    if (!moving) return;
    list.splice(list.findIndex((p) => p.key === key), 0, moving);
    setView(list);
    dragged = null;
    status = "Page order updated.";
  }
  function turn(keys: string[], degrees: number) {
    setView(view.map((p) => (keys.includes(p.key) ? { ...p, rotate: (p.rotate + degrees + 360) % 360 } : p)));
    status = `${keys.length} page${keys.length === 1 ? "" : "s"} rotated.`;
  }
  function discard(keys: string[]) {
    setView(view.filter((p) => !keys.includes(p.key)));
    selected = selected.filter((k) => !keys.includes(k));
    status = `${keys.length} page${keys.length === 1 ? "" : "s"} removed. Your original is unchanged.`;
  }
  function duplicate(key: string) {
    const index = view.findIndex((p) => p.key === key);
    const list = [...view];
    list.splice(index + 1, 0, { ...view[index], key: `${key}+${Date.now()}` });
    setView(list);
    status = "Page duplicated.";
  }
  function toggle(key: string) {
    selected = selected.includes(key) ? selected.filter((k) => k !== key) : [...selected, key];
    saved = null;
  }
  function selectPages() {
    if (!active) return;
    const ranges = parseRanges(pickText, active.info.pages);
    if (typeof ranges === "string") {
      error = ranges;
      return;
    }
    const numbers = pagesIn(ranges);
    selected = view.filter((p) => p.doc === active.id && numbers.includes(p.page)).map((p) => p.key);
    error = "";
  }
  function resetBoard() {
    if (mode === "pdf-organize") board = documents.flatMap(pagesOf);
    else docPages = active ? pagesOf(active) : [];
    selected = [];
    saved = null;
    status = "Pages reset to the original order.";
  }
  function moveDocument(id: string, offset: number) {
    const list = [...mergeOrder];
    const from = list.indexOf(id);
    const to = from + offset;
    if (to < 0 || to >= list.length) return;
    [list[from], list[to]] = [list[to], list[from]];
    mergeOrder = list;
    saved = null;
  }

  // Request ---------------------------------------------------------------------
  const ranges = $derived(active ? parseRanges(rangeText, active.info.pages) : "Choose a PDF.");
  const parts = $derived(
    active && !(splitMode === "ranges" && typeof ranges === "string")
      ? splitParts(splitMode, active.info.pages, Math.max(1, Math.floor(splitSize) || 1), typeof ranges === "string" ? [] : ranges)
      : [],
  );
  const runs = $derived.by((): PdfRun[] => {
    if (!documents.length) return [];
    switch (mode) {
      case "pdf-organize":
        return toRuns(board);
      case "pdf-merge":
        return mergeOrder.map((id) => ({
          document: id,
          first: 1,
          last: documents.find((d) => d.id === id)?.info.pages ?? 1,
          rotate: 0,
        }));
      case "pdf-extract":
        return toRuns(docPages.filter((p) => selected.includes(p.key)));
      default:
        return toRuns(docPages);
    }
  });
  const outputPages = $derived(
    mode === "pdf-split" ? parts.reduce((n, [a, b]) => n + b - a + 1, 0) : runs.reduce((n, r) => n + r.last - r.first + 1, 0),
  );
  const problem = $derived.by(() => {
    if (!documents.length) return "Choose a PDF to begin.";
    if (mode === "pdf-merge" && documents.length < 2) return "Add at least two PDFs to merge.";
    if (mode === "pdf-extract" && !selected.length) return "Select the pages to keep.";
    if (mode === "pdf-split" && splitMode === "ranges" && typeof ranges === "string") return ranges;
    if (mode === "pdf-split" && splitMode === "chunks" && !(splitSize >= 1)) return "Use at least one page per file.";
    if (mode !== "pdf-split" && !runs.length) return "Keep at least one page.";
    if (outputPages > 5000) return "A PDF can have up to 5000 pages.";
    if (destination === "folder" && !directory) return "Choose an output folder.";
    if (name.trim() && /[\\/:*?"<>|]/.test(name)) return "Use a file name without slashes or reserved characters.";
    return "";
  });
  const metadataEdit = $derived(
    metadata === "set"
      ? { kind: "set", ...details }
      : { kind: metadata },
  );

  async function save() {
    if (problem || busy || !active) return;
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
        : stage === "validating" ? "Checking every page…"
        : stage === "writing" ? `Writing file ${completed + 1} of ${total}…`
        : stage === "saving" ? "Saving the verified result…"
        : "Arranging pages…";
    };
    const used = mode === "pdf-split" ? [active] : documents.filter((d) => runs.some((r) => r.document === d.id));
    const request = {
      mode: mode === "pdf-split" ? "split" : "organize",
      pages: mode === "pdf-split" ? [] : runs,
      document: mode === "pdf-split" ? active.id : null,
      split:
        mode === "pdf-split"
          ? splitMode === "every"
            ? { kind: "every_page" }
            : splitMode === "chunks"
              ? { kind: "every", pages: Math.floor(splitSize) }
              : { kind: "ranges", ranges }
          : null,
      options: { metadata: metadataEdit, compress, name: name.trim() || null },
      output_directory_id: destination === "folder" ? directory?.id : null,
    };
    try {
      saved = await invoke<PdfSaved>("save_pdf", { request, progress });
      savedFrom = used.reduce((n, d) => n + d.info.bytes, 0);
      onsaved?.({ mode, title: tool?.title ?? "PDF", documents: used, saved });
      status = `${saved.files > 1 ? `${saved.files} PDFs` : saved.name} ready. Originals unchanged.`;
    } catch (e) {
      error = String(e);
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
      error = String(e);
    }
  }
  const change = $derived(saved && mode === "pdf-compress" && savedFrom ? 1 - saved.bytes / savedFrom : null);
</script>

<section class="heading">
  <div>
    <span class="heading-icon"><OperationIcon kind={tool?.icon ?? "pdf"} size={36} /></span>
    <h1 tabindex="-1">{tool?.title ?? "PDF tools"}</h1>
    <p>{tool?.description}</p>
  </div>
  {#if documents.length}
    <button class="choose" onclick={() => choose(true)} disabled={busy || choosing}>
      {single ? "Choose another PDF" : "+ Add PDFs"}
    </button>
  {/if}
</section>
{#if error}<div class="error" role="alert">{error}</div>{/if}
{#each notices as notice}<div class="error" role="alert">{notice}</div>{/each}

{#if !documents.length}
  <section class="tool-empty pdf-start" aria-label="Choose PDFs">
    <div class="empty-drop">
      <OperationIcon kind={tool?.icon ?? "pdf"} size={64} />
      <h2>{single ? "Choose a PDF" : "Choose PDFs"}</h2>
      <p>Everything happens on this computer. Your originals are never changed.</p>
      <button class="choose" onclick={() => choose(false)} disabled={choosing}>
        {choosing ? "Reading…" : single ? "Choose PDF" : "Choose PDFs"}
      </button>
      <small>PDF up to 256 MB and 5000 pages · Password-protected PDFs aren't supported</small>
    </div>
  </section>
{:else}
  <div class="pdf-tools" class:single>
    <section class="pdf-documents" aria-label="Chosen PDFs">
      <div class="section-title">{single ? "PDF" : `PDFs · ${documents.length}`}</div>
      {#if mode === "pdf-merge"}<p class="help">Files are combined from top to bottom.</p>{/if}
      <ul>
        {#each mode === "pdf-merge" ? mergeOrder.map((id) => documents.find((d) => d.id === id)).filter((d) => !!d) : documents as doc, i (doc.id)}
          <li class="pdf-document" class:current={single && doc.id === active?.id} style:--doc={hue(doc.id)}>
            {#if single && documents.length > 1}
              <button class="pdf-document-pick" aria-pressed={doc.id === active?.id} onclick={() => (activeId = doc.id)} disabled={busy}>
                <span class="pdf-document-name">{doc.name}</span>
              </button>
            {:else}<span class="pdf-document-name">{doc.name}</span>{/if}
            <small>{doc.info.pages} page{doc.info.pages === 1 ? "" : "s"} · {formatBytes(doc.info.bytes)}</small>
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
      {#if active && single}
        <dl class="pdf-facts">
          <div><dt>Page size</dt><dd>{paperName(active.info.sizes[0][0], active.info.sizes[0][1])}</dd></div>
          <div><dt>Version</dt><dd>PDF {active.info.version}</dd></div>
          {#if active.info.outlines}<div><dt>Bookmarks</dt><dd>Yes</dd></div>{/if}
          {#if active.info.forms}<div><dt>Form fields</dt><dd>Yes</dd></div>{/if}
          {#if active.info.tagged}<div><dt>Accessibility tags</dt><dd>Yes</dd></div>{/if}
        </dl>
      {/if}
    </section>

    <section class="pdf-board" aria-label={mode === "pdf-split" ? "Split preview" : "Pages"}>
      {#if mode === "pdf-merge"}
        <div class="pdf-merge-preview">
          {#each mergeOrder as id, i (id)}
            {@const doc = documents.find((d) => d.id === id)}
            {#if doc}
              <div class="pdf-stack" style:--doc={hue(id)}>
                <span class="pdf-stack-sheets" aria-hidden="true"><i></i><i></i><i></i></span>
                <strong>{i + 1}. {doc.name}</strong>
                <small>{doc.info.pages} page{doc.info.pages === 1 ? "" : "s"}</small>
              </div>
            {/if}
          {/each}
        </div>
        <p class="help">The merged PDF has {outputPages} pages. To reorder single pages, use Organise PDF pages.</p>
      {:else if mode === "pdf-split"}
        <ol class="pdf-parts" aria-label="Files that will be created">
          {#each parts.slice(0, 60) as [first, last], i}
            <li style:--doc={hue(active?.id ?? "")}>
              <span class="pdf-part-sheet" aria-hidden="true">{first === last ? first : `${first}–${last}`}</span>
              <span>File {i + 1}<small>{first === last ? `Page ${first}` : `Pages ${first}–${last}`}</small></span>
            </li>
          {/each}
        </ol>
        {#if parts.length > 60}<p class="help">…and {parts.length - 60} more files.</p>{/if}
      {:else if mode === "pdf-compress" || mode === "pdf-properties"}
        {#if active}
          <div class="pdf-summary">
            <OperationIcon kind={tool?.icon ?? "pdf"} size={48} />
            <div>
              <strong>{active.name}</strong>
              <p>{active.info.pages} page{active.info.pages === 1 ? "" : "s"} · {formatBytes(active.info.bytes)} · PDF {active.info.version}</p>
              {#if mode === "pdf-compress"}
                <p class="help">Filewirl compresses uncompressed parts of the file and packs its structure. Images and fonts keep their exact quality, so already-optimised PDFs may barely change.</p>
              {:else}
                <dl class="pdf-facts">
                  {#each [["Title", active.info.title], ["Author", active.info.author], ["Subject", active.info.subject], ["Keywords", active.info.keywords], ["Created with", active.info.creator], ["Produced by", active.info.producer]] as [label, value]}
                    <div><dt>{label}</dt><dd>{value || "—"}</dd></div>
                  {/each}
                  <div><dt>XMP metadata</dt><dd>{active.info.xmp ? "Present" : "None"}</dd></div>
                </dl>
              {/if}
            </div>
          </div>
        {/if}
      {:else}
        <div class="pdf-board-toolbar">
          <span>{view.length} page{view.length === 1 ? "" : "s"}{selected.length ? ` · ${selected.length} selected` : ""}</span>
          {#if selectable}
            <form class="pdf-pick" onsubmit={(e) => { e.preventDefault(); selectPages(); }}>
              <label>Select pages<input bind:value={pickText} placeholder="1-3, 8" disabled={busy} /></label>
              <button type="submit" disabled={busy || !pickText.trim()}>Select</button>
            </form>
            <button onclick={() => (selected = view.map((p) => p.key))} disabled={busy}>Select all</button>
            {#if selected.length}<button onclick={() => (selected = [])} disabled={busy}>Clear selection</button>{/if}
          {/if}
          {#if mode !== "pdf-extract"}
            {#if selected.length}
              <button onclick={() => turn(selected, -90)} disabled={busy}>Rotate left</button>
              <button onclick={() => turn(selected, 90)} disabled={busy}>Rotate right</button>
              {#if mode === "pdf-organize"}<button onclick={() => discard(selected)} disabled={busy || selected.length === view.length}>Remove selected</button>{/if}
            {:else if mode === "pdf-rotate"}
              <button onclick={() => turn(view.map((p) => p.key), 90)} disabled={busy}>Rotate all right</button>
            {/if}
            <button onclick={resetBoard} disabled={busy}>Reset</button>
          {/if}
        </div>
        <ul class="pdf-pages" aria-label="Pages in output order">
          {#each view as page, i (page.key)}
            {@const size = shown(page)}
            {@const picked = selected.includes(page.key)}
            {@const fit = Math.min(100 / size.width, 120 / size.height)}
            <li
              class="pdf-page-card"
              class:picked
              class:dimmed={mode === "pdf-extract" && selected.length > 0 && !picked}
              class:dragging={dragged === page.key}
              style:--doc={hue(page.doc)}
              draggable={!busy && mode === "pdf-organize"}
              ondragstart={(e) => { dragged = page.key; e.dataTransfer?.setData("text/plain", page.key); }}
              ondragend={() => (dragged = null)}
              ondragover={(e) => { if (dragged) e.preventDefault(); }}
              ondrop={(e) => { e.preventDefault(); dropOn(page.key); }}
            >
              <button
                class="pdf-sheet"
                aria-pressed={selectable ? picked : undefined}
                aria-label={`Page ${page.page} of ${docName(page.doc)}, ${paperName(page.width, page.height)}${size.turn ? `, rotated ${size.turn}°` : ""}`}
                onclick={() => selectable && toggle(page.key)}
                disabled={busy}
              >
                <span class="pdf-paper" style:width={`${Math.max(24, size.width * fit)}px`} style:height={`${Math.max(24, size.height * fit)}px`}>
                  <span class="pdf-paper-lines" style:transform={`rotate(${size.turn}deg)`} aria-hidden="true"><i></i><i></i><i></i><i></i></span>
                  <b>{page.page}</b>
                  {#if page.rotate}<em aria-hidden="true">↻ {page.rotate}°</em>{/if}
                </span>
              </button>
              <span class="pdf-page-label">{#if documents.length > 1}<i aria-hidden="true"></i>{/if}{i + 1}</span>
              {#if mode !== "pdf-extract"}
                <div class="pdf-page-actions">
                  <button aria-label={`Rotate page ${page.page} left`} title="Rotate left" onclick={() => turn([page.key], -90)} disabled={busy}>↺</button>
                  <button aria-label={`Rotate page ${page.page} right`} title="Rotate right" onclick={() => turn([page.key], 90)} disabled={busy}>↻</button>
                  {#if mode === "pdf-organize"}
                    <button aria-label={`Move page ${page.page} earlier`} title="Move earlier" onclick={() => move(page.key, -1)} disabled={busy || i === 0}>←</button>
                    <button aria-label={`Move page ${page.page} later`} title="Move later" onclick={() => move(page.key, 1)} disabled={busy || i === view.length - 1}>→</button>
                    <button aria-label={`Duplicate page ${page.page}`} title="Duplicate" onclick={() => duplicate(page.key)} disabled={busy}>⧉</button>
                    <button aria-label={`Remove page ${page.page}`} title="Remove" onclick={() => discard([page.key])} disabled={busy || view.length === 1}>×</button>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        <p class="help">Pages show their size and orientation. Content thumbnails aren't available yet.</p>
      {/if}
    </section>

    <section class="pdf-settings" aria-label="PDF settings">
      <h2 class="inspector-title">Settings</h2>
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
          <p class="help">{parts.length} file{parts.length === 1 ? "" : "s"}{parts.length > 1 ? ", saved together in a new folder" : ""}.</p>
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
        <label class="input-row">Save to<select bind:value={destination}><option value="originals">Beside the original</option><option value="folder">A folder you choose</option></select></label>
        {#if destination === "folder"}<button class="crop-reset" onclick={folder}>{directory ? `Change ${directory.name}` : "Choose output folder"}</button>{/if}
        <details class="edit-disclosure">
          <summary>Advanced</summary>
          <label class="input-row">File name<input bind:value={name} placeholder={mode === "pdf-split" ? "Same as the original" : "Automatic"} maxlength="200" /></label>
          {#if mode !== "pdf-compress"}
            <label class="check"><input type="checkbox" bind:checked={compress} /> Compress losslessly</label>
          {/if}
          {#if mode !== "pdf-properties"}
            <label class="input-row">Document details<select bind:value={metadata}><option value="keep">Keep</option><option value="remove">Remove</option></select></label>
          {/if}
          {#if mode === "pdf-organize" || mode === "pdf-merge" || mode === "pdf-extract" || mode === "pdf-split"}
            <p class="help">Bookmarks, form fields and accessibility tags are kept only when every page of one PDF stays in the result.</p>
          {/if}
        </details>
      </fieldset>
      {#if problem && documents.length}<p class="help pdf-problem">{problem}</p>{/if}
      <button class="run" disabled={!!problem || busy} onclick={save}>
        {busy ? "Working…" : mode === "pdf-merge" ? "Merge PDFs" : mode === "pdf-split" ? "Split PDF" : mode === "pdf-extract" ? "Extract pages" : mode === "pdf-compress" ? "Compress PDF" : "Save PDF"}
      </button>
      {#if busy}<button class="cancel" onclick={cancel}>Cancel</button>{/if}
      {#if busy && stage === "writing" && total > 1}<progress value={completed} max={total} aria-label="Files written"></progress>{/if}
      {#if saved}
        <div class="pdf-saved">
          <strong>{saved.name}</strong>
          <p>
            {saved.files > 1 ? `${saved.files} files · ` : ""}{saved.pages} page{saved.pages === 1 ? "" : "s"} · {formatBytes(saved.bytes)}
            {#if change !== null}<br />{change > 0.001 ? `${Math.round(change * 100)}% smaller than the original` : "The original was already compact"}{/if}
          </p>
          <button onclick={() => access("open_result")}>{saved.directory ? "Open folder" : "Open PDF"}</button>
          <button onclick={() => access("reveal_result")}>Show in folder</button>
        </div>
      {/if}
    </section>
  </div>
{/if}
<p class="pdf-status" role="status" aria-live="polite">{status}</p>
