<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  type Smoke = {
    mode: "merge" | "select" | "rotate";
    range: string;
    degrees: number;
  };
  let { busy = $bindable(false), smoke = null } = $props<{
    busy?: boolean;
    smoke?: Smoke | null;
  }>();
  let runButton = $state<HTMLButtonElement>();
  type Pdf = { id: string; name: string; bytes: number; pages: number };
  type Output = { id: string; name: string; bytes: number; pages: number };
  let files = $state<Pdf[]>([]),
    result = $state<Output | null>(null);
  let mode = $state<"merge" | "select" | "rotate">("select");
  let range = $state(""),
    degrees = $state(90),
    choosing = $state(false);
  let status = $state("Choose PDFs to begin."),
    error = $state(""),
    stopping = $state(false);
  const size = (n: number) =>
    n < 1000
      ? `${n} B`
      : new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(
          n / (n >= 1e6 ? 1e6 : 1000),
        ) + (n >= 1e6 ? " MB" : " KB");
  const stages: Record<string, string> = {
    waiting: "Waiting for another job…",
    reading: "Reading and checking your PDFs…",
    processing: "Preparing your new PDF…",
    validating: "Checking pages and metadata…",
    committing: "Saving a separate copy…",
  };
  function pages(): number[] | null | undefined {
    if (!range.trim()) return null;
    const selected: number[] = [];
    for (const part of range.split(",")) {
      const match = part.trim().match(/^(\d+)(?:\s*-\s*(\d+))?$/);
      if (!match) return undefined;
      const first = Number(match[1]),
        last = Number(match[2] ?? match[1]);
      if (
        first < 1 ||
        first > last ||
        last > (files[0]?.pages ?? 0) ||
        selected.length + last - first + 1 > 1000
      )
        return undefined;
      for (let n = first; n <= last; n++) selected.push(n);
    }
    return selected;
  }
  const selection = $derived(pages());
  const valid = $derived(
    files.length > 0 &&
      (mode === "merge"
        ? files.length >= 2
        : files.length === 1 &&
          selection !== undefined &&
          (mode !== "rotate" ||
            !selection ||
            new Set(selection).size === selection.length)),
  );
  const ordered = $derived(
    mode === "select"
      ? (selection ??
          Array.from({ length: files[0]?.pages ?? 0 }, (_, i) => i + 1))
      : [],
  );
  async function choose() {
    busy = true;
    choosing = true;
    error = "";
    stopping = false;
    status = "Checking selected PDFs…";
    try {
      const picked = await invoke<Pdf[]>("choose_pdfs");
      if (picked.map((f) => f.id).join() !== files.map((f) => f.id).join()) {
        files = picked;
        result = null;
        range = "";
        mode = files.length > 1 ? "merge" : "select";
      }
      status = files.length
        ? `${files.length} PDF${files.length === 1 ? "" : "s"} selected.`
        : "Choose PDFs to begin.";
    } catch (e) {
      error = stopping
        ? ""
        : typeof e === "string"
          ? e
          : "The PDFs could not be opened.";
      status = stopping
        ? "Stopped. Original PDFs unchanged."
        : "Selection was not changed.";
    } finally {
      busy = false;
      choosing = false;
    }
  }
  function move(index: number, direction: number) {
    const next = index + direction;
    if (next < 0 || next >= files.length) return;
    const copy = [...files];
    [copy[index], copy[next]] = [copy[next], copy[index]];
    files = copy;
    result = null;
    status = `Moved ${files[next].name} to position ${next + 1}.`;
  }
  async function clear() {
    try {
      await invoke("clear_pdfs");
      files = [];
      result = null;
      range = "";
      error = "";
      status = "Choose PDFs to begin.";
    } catch {
      error = "The selection could not be cleared.";
    }
  }
  async function run() {
    if (busy || !valid) return;
    busy = true;
    result = null;
    stopping = false;
    error = "";
    status = "Preparing the PDF job…";
    const progress = new Channel<{ stage: string }>();
    progress.onmessage = (event) => {
      if (!stopping) status = stages[event.stage] ?? "Processing PDF…";
    };
    const edit =
      mode === "merge"
        ? { kind: mode }
        : mode === "rotate"
          ? { kind: mode, pages: selection, degrees }
          : { kind: mode, pages: ordered };
    try {
      result = await invoke<Output>("edit_pdf", {
        ids: files.map((f) => f.id),
        edit,
        progress,
      });
      status = "New PDF saved. Originals unchanged.";
    } catch (e) {
      error = stopping
        ? ""
        : typeof e === "string"
          ? e
          : "The PDF could not be created.";
      status = stopping
        ? "Stopped. Original PDFs unchanged."
        : "No PDF was saved.";
    } finally {
      busy = false;
    }
  }
  async function cancel() {
    stopping = true;
    status = "Stopping safely…";
    try {
      await invoke("cancel_job");
    } catch {
      error = "The cancellation request could not be sent.";
    }
  }
  async function reveal() {
    try {
      if (result) await invoke("reveal_result", { id: result.id });
    } catch {
      error = "This result is no longer available in the current session.";
    }
  }
  onMount(() => {
    void invoke<Pdf[]>("pdf_selection")
      .then(async (selected) => {
        files = selected;
        mode = files.length > 1 ? "merge" : "select";
        if (smoke) {
          mode = smoke.mode;
          range = smoke.range;
          degrees = smoke.degrees;
          await tick();
          runButton?.click();
        }
      })
      .catch(() => {
        error = "The PDF workspace could not load.";
      });
  });
</script>

<section class="heading">
  <div>
    <p class="eyebrow">PDF WORKSPACE</p>
    <h1>PDF tools</h1>
    <p>Merge, select and rotate. Keep the originals.</p>
  </div>
  <button class="choose" onclick={choose} disabled={busy}>
    {choosing ? "Checking PDFs…" : "+ Choose PDFs"}
  </button>
</section>
{#if error}<div class="error" role="alert">{error}</div>{/if}
<section class="pdf-workspace" aria-label="PDF tools">
  {#if !files.length}
    <div class="pdf-empty">
      <div class="pdf-paper" aria-hidden="true">
        <span>PDF</span><i></i><i></i><i></i>
      </div>
      <h2>A new order.<br />A separate copy.</h2>
      <p>
        Start with one PDF to select or rotate pages.<br />Choose several to
        merge them.
      </p>
      <button class="choose" onclick={choose} disabled={busy}>
        Choose PDFs ↗
      </button>
    </div>
  {:else}
    <div class="section-title">
      <span>DOCUMENTS · {files.length}</span><button
        onclick={clear}
        disabled={busy}
      >
        Clear
      </button>
    </div>
    <ol class="pdf-files">
      {#each files as file, index (file.id)}<li>
          <span class="pdf-position">
            {String(index + 1).padStart(2, "0")}
          </span><span class="pdf-small-paper" aria-hidden="true">PDF</span>
          <div>
            <strong>{file.name}</strong><small>
              {file.pages} page{file.pages === 1 ? "" : "s"} · {size(
                file.bytes,
              )}
            </small>
          </div>
          {#if files.length > 1}<div class="pdf-order">
              <button
                disabled={busy || index === 0}
                onclick={() => move(index, -1)}
                aria-label={`Move ${file.name} earlier`}
              >
                ↑
              </button><button
                disabled={busy || index === files.length - 1}
                onclick={() => move(index, 1)}
                aria-label={`Move ${file.name} later`}
              >
                ↓
              </button>
            </div>{/if}
        </li>{/each}
    </ol>
    <div class="pdf-options">
      <div class="pdf-modes" role="group" aria-label="PDF operation">
        {#each [["merge", "Merge PDFs"], ["select", "Select / reorder"], ["rotate", "Rotate pages"]] as [value, label]}<button
            class:chosen={mode === value}
            aria-pressed={mode === value}
            disabled={busy ||
              (value === "merge" ? files.length < 2 : files.length !== 1)}
            onclick={() => {
              mode = value as typeof mode;
              result = null;
              status = "Choose your options, then save a new PDF.";
            }}
          >
            {label}
          </button>{/each}
      </div>
      {#if mode === "merge"}<p class="help">
          Documents merge in the order above. Title and metadata come from the
          first document.
        </p>{:else}<div class="pdf-fields">
          <label for="pdf-pages">
            Pages<input
              id="pdf-pages"
              bind:value={range}
              disabled={busy}
              placeholder="All pages"
              maxlength="6000"
              aria-invalid={selection === undefined}
              aria-describedby="pdf-range-help"
            />
          </label>{#if mode === "rotate"}<label for="pdf-rotation">
              Clockwise<select
                id="pdf-rotation"
                bind:value={degrees}
                disabled={busy}
              >
                <option value={90}>90°</option><option value={180}>
                  180°
                </option><option value={270}>270°</option>
              </select>
            </label>{/if}
        </div>
        <p class="help" id="pdf-range-help">
          {selection === undefined
            ? "Choose existing page numbers or ascending ranges."
            : `Use 1-${files[0]?.pages ?? 0}. For example: 3,1-2. Leave blank for all pages.`}
        </p>
        {#if mode === "select" && selection !== undefined}<div
            class="pdf-page-order"
            aria-label="New page order"
          >
            <span> NEW ORDER </span>{#each ordered.slice(0, 24) as page}<span
                class="page-number"
              >
                {page}
              </span>{/each}{#if ordered.length > 24}<span>
                +{ordered.length - 24} more
              </span>{/if}
          </div>{/if}{/if}
    </div>
  {/if}
  <div class="pdf-progress">
    <div>
      <p role="status">{status}</p>
      {#if busy}<progress aria-label="PDF processing"></progress>{/if}
    </div>
    {#if busy}<button onclick={cancel} disabled={stopping}>
        Cancel
      </button>{:else if files.length}<button
        class="choose"
        bind:this={runButton}
        onclick={run}
        disabled={!valid}
      >
        Save new PDF ↗
      </button>{/if}
  </div>
  {#if result}<div class="pdf-result">
      <span class="pdf-small-paper" aria-hidden="true">PDF</span>
      <div>
        <strong>{result.name}</strong><small>
          {result.pages} pages · {size(result.bytes)} · separate copy
        </small>
      </div>
      <span class="hash-complete">Validated ✓</span><button onclick={reveal}>
        Reveal ↗
      </button>
    </div>{/if}
  <details class="pdf-support">
    <summary>Supported PDFs</summary>
    <p>
      Basic, unencrypted PDFs. Up to 1,000 output pages and 256 MiB per job,
      with at most 128 MiB per file. Forms, signatures, annotations, bookmarks,
      layers, color output intents and tagged document structures are not
      supported by these page tools yet.
    </p>
  </details>
</section>
