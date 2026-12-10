<script lang="ts">
  import { imageInputs } from "./files";
  import { isMac } from "./interfaceScale";
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import { requestPreview } from "./previewClient";
  import { tileSpan } from "./split";

  type FileItem = { id: string; name: string; info: { width: number; height: number; editable: boolean; format: string; bytes?: number } };
  type Tile = { row: number; column: number; x: number; y: number; width: number; height: number };
  type Plan = { width: number; height: number; columns: number; rows: number; tiles: Tile[] };
  type Saved = { id: string; name: string; tiles: number; columns: number; rows: number; bytes: number };
  let { files, onchoose, onclear, onsaved, active = true, busy = $bindable(false), preset, hovering = false } = $props<{
    hovering?: boolean;
    files: FileItem[];
    /** Empties the selection; files on disk are untouched. */
    onclear?: () => void;
    /** A grid understood from search, such as “3x3 instagram grid”; shown for review. */
    preset?: { columns: number; rows: number };
    onchoose: (append?: boolean) => void;
    onsaved?: (saved: Saved, file: FileItem) => void;
    active?: boolean;
    busy?: boolean;
  }>();

  // Settings ------------------------------------------------------------------
  const storageKey = "filewirl-split-settings";
  const defaults = { mode: "grid", columns: 2, rows: 2, tileWidth: 512, tileHeight: 512, format: "png", quality: 90, background: "#ffffff" };
  function remembered() {
    try {
      const value = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
      return { ...defaults, ...(value && typeof value === "object" ? value : {}) };
    } catch {
      return { ...defaults };
    }
  }
  const start = remembered();
  let mode = $state(start.mode), columns = $state(start.columns), rows = $state(start.rows);
  let tileWidth = $state(start.tileWidth), tileHeight = $state(start.tileHeight);
  let format = $state(start.format), quality = $state(start.quality), background = $state(start.background);
  let name = $state(""), advanced = $state(false);
  $effect(() => {
    if (!preset) return;
    const { columns: c, rows: r } = preset;
    untrack(() => { mode = "grid"; columns = c; rows = r; });
  });
  let directory = $state<{ id: string; name: string } | null>(null), saveTo = $state("originals");
  $effect(() => {
    const value = { mode, columns, rows, tileWidth, tileHeight, format, quality, background };
    try { localStorage.setItem(storageKey, JSON.stringify(value)); } catch { /* Remembering settings is optional. */ }
  });

  // Which image ---------------------------------------------------------------
  let chosen = $state("");
  $effect(() => {
    const ids = files.map((f: FileItem) => f.id);
    untrack(() => { if (!ids.includes(chosen)) chosen = ids[0] ?? ""; });
  });
  const file: FileItem | undefined = $derived(files.find((f: FileItem) => f.id === chosen));
  const parseHex = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) || 0);
  const options = $derived({
    mode, columns: Math.round(columns), rows: Math.round(rows),
    tile_width: Math.round(tileWidth), tile_height: Math.round(tileHeight),
    format, quality: Math.round(quality), background: parseHex(background), name: name.trim() || null,
  });
  const formValid = $derived(
    (mode === "grid"
      ? [columns, rows].every((v) => Number.isInteger(v) && v >= 1 && v <= 1000)
      : [tileWidth, tileHeight].every((v) => Number.isInteger(v) && v >= 1 && v <= 16384)) &&
    quality >= 1 && quality <= 100 && !/[\\/:*?"<>|\u0000-\u001f]/.test(name),
  );

  // Plan ------------------------------------------------------------------------
  let plan = $state<Plan | null>(null), planning = $state(false), planError = $state(""), planned = $state("");
  const signature = $derived(JSON.stringify({ chosen, options }));
  let ticket = 0;
  $effect(() => {
    const id = chosen, settings = options, sig = signature, usable = !!file?.info.editable;
    const run = ++ticket;
    planError = "";
    if (!id || !usable || !formValid) { plan = null; planning = false; planned = sig; return; }
    planning = true;
    const timer = setTimeout(() => {
      invoke<Plan>("split_layout", { id, options: settings })
        .then((result) => { if (run === ticket) { plan = result; planned = sig; } })
        .catch((e) => { if (run === ticket) { planError = explain(e); plan = null; } })
        .finally(() => { if (run === ticket) planning = false; });
    }, 100);
    return () => clearTimeout(timer);
  });
  const ready = $derived(!!plan && !planning && planned === signature && formValid && !planError && (saveTo !== "folder" || !!directory));

  // Preview -----------------------------------------------------------------------
  let viewport = $state<HTMLDivElement>();
  let viewWidth = $state(600), viewHeight = $state(420);
  $effect(() => {
    if (!viewport) return;
    const observer = new ResizeObserver(([entry]) => { viewWidth = entry.contentRect.width; viewHeight = entry.contentRect.height; });
    observer.observe(viewport);
    return () => observer.disconnect();
  });
  const zoom = $derived(plan ? Math.min(1, (viewWidth - 48) / plan.width, (viewHeight - 48) / plan.height) : 1);
  let picture = $state(""), pictureId = "", pictureEdge = 0;
  $effect(() => {
    const id = chosen, edge = plan ? [256, 512, 768, 1024, 1536, 2048].find((b) => b >= Math.max(plan!.width, plan!.height) * zoom * (globalThis.devicePixelRatio || 1)) ?? 2048 : 0;
    if (!id || !edge || !active) return;
    if (id === pictureId && edge <= pictureEdge) return;
    const controller = new AbortController();
    if (id !== pictureId) picture = "";
    requestPreview(id, edge, controller.signal)
      .then((src) => { if (src && !controller.signal.aborted) { picture = src; pictureId = id; pictureEdge = edge; } })
      .catch(() => { /* The tile outlines still show. */ });
    return () => controller.abort();
  });
  const showNames = $derived(!!plan && plan.tiles.length <= 144);
  const spanText = $derived(plan ? `${tileSpan(plan.tiles.map((t) => t.width))} × ${tileSpan(plan.tiles.map((t) => t.height))} px` : "");

  // Export ------------------------------------------------------------------------
  let saved = $state<Saved | null>(null), savedSignature = $state(""), completed = $state(0), total = $state(0);
  let status = $state(""), error = $state("");
  async function folder() {
    try { directory = await invoke("choose_output_directory"); if (directory) saveTo = "folder"; } catch (e) { error = explain(e); }
  }
  async function split() {
    if (!ready || busy || !file) return;
    const exporting = signature, source = file;
    busy = true; error = ""; completed = 0; total = plan?.tiles.length ?? 0;
    status = "Preparing tiles…";
    const progress = new Channel<{ stage: string; completed?: number; total?: number }>();
    progress.onmessage = (p) => {
      completed = p.completed ?? completed; total = p.total || total;
      status = p.stage === "waiting" ? "Waiting for another job to finish…" : p.stage === "reading" ? "Reading the image…" : p.stage === "saving" ? "Saving the folder…" : `Saving tiles · ${completed} of ${total}`;
    };
    try {
      saved = await invoke<Saved>("split_image", { id: source.id, options, outputDirectoryId: saveTo === "folder" ? directory?.id : null, progress });
      savedSignature = exporting;
      onsaved?.(saved, source);
      status = `${saved.tiles} tiles saved in ${saved.name}. Your original is unchanged.`;
    } catch (e) {
      error = explain(e);
      status = "No tiles were saved. Your original is unchanged.";
    } finally {
      busy = false;
    }
  }
  async function cancel() { status = "Stopping at a safe checkpoint…"; try { await invoke("cancel_job"); } catch (e) { error = explain(e); } }
  async function access(action: string) { if (saved) try { await invoke(action, { id: saved.id }); } catch (e) { error = explain(e); } }
  const bytes = (n: number) => n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`;
  const presets: [number, number, string][] = [[2, 2, "2 × 2"], [3, 3, "3 × 3"], [3, 1, "3 across"], [1, 3, "3 down"]];
  const stem = $derived(file?.name.replace(/\.[^.]+$/, "") ?? "image");
</script>

<section class="heading combine-heading">
  <div>
    <span class="heading-icon"><OperationIcon kind="split" size={36} /></span>
    <h1 tabindex="-1">Split image</h1>
    <p>Cut one image into a grid or fixed-size tiles, saved together in a new folder.</p>
  </div>
  {#if files.length}<div class="selection-bar">{#if onclear}<button class="text-link" onclick={onclear} disabled={busy}>Clear</button>{/if}<button class="secondary" onclick={() => onchoose(false)} disabled={busy}>Choose another image</button></div>{/if}
</section>

{#if !file}
  <DropStart icon="split" title="Drop an image to split" label="Choose an image" {hovering} note={imageInputs(isMac).join(" · ")}>
    {#snippet actions()}<button class="choose" onclick={() => onchoose(false)}>Choose image</button>{/snippet}
  </DropStart>
{:else}
  <div class="combine-workspace split-workspace">
    <section class="combine-preview" aria-label="Tile preview">
      <div class="combine-toolbar">
        <span class="combine-dimensions">{file.name} · {file.info.width.toLocaleString()} × {file.info.height.toLocaleString()} px</span>
        {#if files.length > 1}
          <ChoiceSelect label="Image to split" quiet value={chosen} disabled={busy} options={files.map((f: FileItem) => ({ value: f.id, label: f.name }))} onchange={(v) => (chosen = v)} />
        {/if}
      </div>
      <div class="combine-viewport split-viewport" bind:this={viewport} role="img"
        aria-label={plan ? `${file.name} divided into ${plan.columns} columns and ${plan.rows} rows` : `${file.name} preview`}>
        {#if plan}
          <div class="split-stage" style:width={`${plan.width * zoom}px`} style:height={`${plan.height * zoom}px`}>
            {#if picture}<img src={picture} alt="" draggable="false" />{:else}<span class="combine-pending split-pending"></span>{/if}
            {#each plan.tiles as tile (tile.row * 100000 + tile.column)}
              <span class="split-tile" style:left={`${tile.x * zoom}px`} style:top={`${tile.y * zoom}px`} style:width={`${tile.width * zoom}px`} style:height={`${tile.height * zoom}px`}>
                {#if showNames && tile.width * zoom > 44 && tile.height * zoom > 22}<small>{tile.row + 1}·{tile.column + 1}</small>{/if}
              </span>
            {/each}
          </div>
        {:else}
          <div class="combine-placeholder">
            {#if !file.info.editable}<p>{file.name} uses a colour profile that can't be split safely.</p>
            {:else if planError}<p role="alert">{planError}</p>
            {:else if !formValid}<p>Check the highlighted settings.</p>
            {:else}<p>Measuring tiles…</p>{/if}
          </div>
        {/if}
      </div>
      <p class="combine-note">{#if plan}{plan.tiles.length} tiles · {plan.columns} × {plan.rows} · each {spanText}{/if}</p>
    </section>

    <section class="combine-settings" aria-label="Split settings">
      <fieldset disabled={busy}>
        <legend class="sr-only">Split settings</legend>
        <div class="combine-field">
          <span>Split by</span>
          <div class="segmented compact" role="radiogroup" aria-label="Split by">
            {#each [["grid", "Grid"], ["size", "Tile size"]] as [value, label]}<label><input type="radio" name="split-mode" {value} checked={mode === value} onchange={() => (mode = value)} />{label}</label>{/each}
          </div>
        </div>

        {#if mode === "grid"}
          <div class="split-presets" role="group" aria-label="Common grids">
            {#each presets as [c, r, label]}<button class="text-button" aria-pressed={columns === c && rows === r} onclick={() => { columns = c; rows = r; }}>{label}</button>{/each}
          </div>
          <div class="combine-pair">
            <label>Columns<input type="number" min="1" max="1000" bind:value={columns} /></label>
            <label>Rows<input type="number" min="1" max="1000" bind:value={rows} /></label>
          </div>
        {:else}
          <div class="combine-pair">
            <label>Tile width (px)<input type="number" min="1" max="16384" bind:value={tileWidth} /></label>
            <label>Tile height (px)<input type="number" min="1" max="16384" bind:value={tileHeight} /></label>
          </div>
          <p class="help">Tiles at the right and bottom edges keep whatever is left over.</p>
        {/if}

        <div class="combine-field">
          <span>Save as</span>
          <div class="segmented compact" role="radiogroup" aria-label="Tile format">
            {#each [["png", "PNG"], ["jpeg", "JPEG"], ["webp", "WebP"]] as [value, label]}<label><input type="radio" name="split-format" {value} checked={format === value} onchange={() => (format = value)} />{label}</label>{/each}
          </div>
        </div>
        {#if format !== "png"}<label class="combine-field combine-slider"><span>Quality <output>{quality}</output></span><input type="range" aria-label="Quality" min="1" max="100" bind:value={quality} aria-valuetext={`${quality} percent`} /></label>{/if}
        {#if format === "jpeg"}
          <div class="combine-field"><span>Behind transparency</span>
            <label class="swatch custom" title="Colour behind transparent areas" style:background={background}><input type="color" aria-label="Colour behind transparent areas" bind:value={background} /></label>
          </div>
        {/if}

        <details class="combine-advanced" bind:open={advanced}>
          <summary>Advanced settings</summary>
          <label class="combine-field">Folder name<input placeholder={`${stem}-tiles`} maxlength="200" bind:value={name} /></label>
          <p class="help">Tiles are named like {stem}-r01-c01, so they sort in reading order.</p>
          <div class="combine-field"><span>Save to</span>
            <ChoiceSelect label="Save to" value={saveTo} options={[{ value: "originals", label: "Beside the image" }, { value: "folder", label: directory ? directory.name : "Choose a folder…" }]} onchange={(v) => { if (v === "folder" && !directory) void folder(); else saveTo = v; }} />
          </div>
          {#if saveTo === "folder" && directory}<button class="text-button" onclick={folder}>Change folder</button>{/if}
          <button class="text-button" onclick={() => { ({ mode, columns, rows, tileWidth, tileHeight, format, quality, background } = { ...defaults }); status = "Settings reset."; }}>Reset settings</button>
        </details>
      </fieldset>

      {#if !formValid}<p class="error" role="alert">Check the column, row, tile size and folder name values.</p>{/if}
      <button class="run" disabled={!ready || busy} onclick={split}>{busy ? "Splitting…" : plan ? `Split into ${plan.tiles.length} tiles` : "Split image"}</button>
      {#if busy}
        <button class="cancel" onclick={cancel}>Cancel</button>
        {#if total}<progress value={completed} max={total} aria-label="Tiles saved"></progress>{/if}
      {/if}
      {#if saved}
        <div class="combine-saved" role="group" aria-label="Saved tiles">
          <strong>{saved.name}</strong>
          <p>{saved.tiles} tiles · {saved.columns} × {saved.rows} · {bytes(saved.bytes)}</p>
          {#if savedSignature !== signature}<p>Saved with earlier settings. Split again to apply your changes.</p>{/if}
          <div><button onclick={() => access("open_result")}>Open folder</button><button onclick={() => access("reveal_result")}>Show in folder</button></div>
        </div>
      {/if}
      <p class="help">The original is never changed and existing files are never replaced. Metadata such as GPS location is not copied.</p>
    </section>
  </div>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}
<p class="sr-only" role="status" aria-live="polite">{status}</p>
