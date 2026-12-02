<script lang="ts">
  import PdfWorkspace from "./PdfWorkspace.svelte";
  import ChecksumWorkspace from "./ChecksumWorkspace.svelte";
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import logo from "../../../assets/brand/filewirl-192.png";
  type Format = "webp" | "png" | "jpeg";
  type FileItem = {
    id: string;
    name: string;
    info: {
      format: Format;
      width: number;
      height: number;
      bytes: number;
      alpha: boolean;
      icc: boolean;
    };
  };
  type ResultItem = {
    id: string;
    name: string;
    input_name: string;
    input_id: string;
    bytes: number;
    width: number;
    height: number;
  };
  type Receipt = {
    results: ResultItem[];
    failures: { name: string; message: string }[];
    cancelled: boolean;
  };
  let files = $state<FileItem[]>([]);
  let selectedId = $state("");
  let results = $state<ResultItem[]>([]);
  let failures = $state<Receipt["failures"]>([]);
  let format = $state<Format>("webp");
  let width = $state(1200);
  let resize = $state(false);
  let quality = $state(85);
  let targetEnabled = $state(false);
  let targetKB = $state(100);
  let allowDownscale = $state(false);
  let rotate = $state(0);
  let flipH = $state(false);
  let flipV = $state(false);
  let busy = $state(false);
  let choosing = $state(false);
  let status = $state("Choose a few images to begin.");
  let error = $state("");
  let inputPreview = $state<string | null>(null);
  let outputPreview = $state<string | null>(null);
  let previewLoading = $state(false);
  let after = $state(false);
  let activity = $state(false);
  let utilities = $state(false);
  let pdfSmoke = $state<{
    mode: "merge" | "select" | "rotate";
    range: string;
    degrees: number;
  } | null>(null);
  let pdf = $state(false),
    pdfOpened = $state(false),
    pdfBusy = $state(false),
    pdfAvailable = $state(false);
  $effect(() => {
    if (pdf) pdfOpened = true;
  });
  let utilityBusy = $state(false);
  let utilityOpened = $state(false);
  $effect(() => {
    if (utilities) utilityOpened = true;
  });
  let checksumSmoke = $state(false);
  let appearance = $state<AppearancePreference>(
    window.StudioAppearance.preference(),
  );
  let dark = $state(window.StudioAppearance.theme() === "dark");
  let aboutDialog = $state<HTMLDialogElement>();
  let licenses = $state("");
  let licenseTitle = $state("Apache License 2.0");
  let runButton = $state<HTMLButtonElement>();
  let previewTicket = 0;
  let previewQueue = Promise.resolve();
  const selected = $derived(files.find((f) => f.id === selectedId));
  const output = $derived(results.find((r) => r.input_id === selectedId));
  const profiled = $derived(files.some((f) => f.info.icc));
  const flattenBlocked = $derived(
    format === "jpeg" && files.some((f) => f.info.icc && f.info.alpha),
  );
  const optionsValid = $derived(
    (!resize || (Number.isInteger(width) && width > 0 && width <= 16384)) &&
      (!targetEnabled ||
        format !== "jpeg" ||
        (Number.isInteger(targetKB) && targetKB > 0 && targetKB <= 131072)),
  );
  const sizes = (n: number) =>
    new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(
      n / (n >= 1e6 ? 1e6 : 1e3),
    ) + (n >= 1e6 ? " MB" : " KB");
  const stages: Record<string, string> = {
    waiting: "Waiting for another job…",
    reading: "Reading your image…",
    decoding: "Opening your image…",
    encoding: "Creating a new image…",
    validating: "Checking the result…",
    committing: "Saving a separate copy…",
  };
  function message(e: unknown) {
    return typeof e === "string" ? e : "The operation could not be completed.";
  }
  function loadPreview() {
    const ticket = ++previewTicket;
    inputPreview = null;
    outputPreview = null;
    if (!selected) {
      previewLoading = false;
      return;
    }
    previewLoading = true;
    const inputId = selected.id,
      outputId = output?.id;
    previewQueue = previewQueue.then(async () => {
      if (ticket !== previewTicket) return;
      try {
        const before = await invoke<string | null>("preview_image", {
          id: inputId,
        });
        if (ticket !== previewTicket) return;
        inputPreview = before;
        const afterPreview = outputId
          ? await invoke<string | null>("preview_image", { id: outputId })
          : null;
        if (ticket !== previewTicket) return;
        outputPreview = afterPreview;
      } catch {
        /* A preview is optional; processing remains available. */
      } finally {
        if (ticket === previewTicket) previewLoading = false;
      }
    });
  }
  $effect(() => {
    selectedId;
    output?.id;
    void loadPreview();
  });
  $effect(() => {
    if (profiled) resize = false;
  });
  async function choose() {
    choosing = true;
    error = "";
    try {
      const picked = await invoke<FileItem[]>("choose_images");
      if (picked.map((f) => f.id).join() === files.map((f) => f.id).join())
        return;
      files = picked;
      selectedId = files[0]?.id ?? "";
      results = [];
      failures = [];
      after = false;
      activity = false;
      status = files.length
        ? `${files.length} image${files.length === 1 ? "" : "s"} selected. Originals stay untouched.`
        : "Choose a few images to begin.";
    } catch (e) {
      error = message(e);
    } finally {
      choosing = false;
    }
  }
  async function clear() {
    try {
      await invoke("clear_selection");
      files = [];
      selectedId = "";
      results = [];
      failures = [];
      status = "Choose a few images to begin.";
      error = "";
      after = false;
    } catch (e) {
      error = message(e);
    }
  }
  async function run() {
    if (busy || !files.length || flattenBlocked || !optionsValid) return;
    busy = true;
    error = "";
    results = [];
    failures = [];
    after = false;
    status = "Preparing your new files…";
    const progress = new Channel<{ input_id: string; stage: string }>();
    progress.onmessage = (event) => {
      if (busy)
        status = `${stages[event.stage] ?? "Processing…"} ${files.find((f) => f.id === event.input_id)?.name ?? ""}`;
    };
    try {
      const receipt = await invoke<Receipt>("run_job", {
        ids: files.map((f) => f.id),
        format,
        options: {
          quality: format === "jpeg" ? quality : null,
          width: resize && !profiled ? width : null,
          rotate,
          flip_horizontal: flipH,
          flip_vertical: flipV,
          target_bytes:
            format === "jpeg" && targetEnabled ? targetKB * 1000 : null,
          min_quality: Math.min(40, quality),
          allow_downscale: allowDownscale,
        },
        progress,
      });
      results = receipt.results;
      failures = receipt.failures;
      status = receipt.cancelled
        ? `Stopped. ${results.length} completed file${results.length === 1 ? "" : "s"} kept.`
        : `${results.length} new file${results.length === 1 ? " is" : "s are"} ready${failures.length ? `; ${failures.length} could not be processed` : ""}.`;
      after = !!results.length;
    } catch (e) {
      error = message(e);
      status = "Your original files are unchanged.";
    } finally {
      busy = false;
    }
  }
  async function cancel() {
    status = "Stopping after the current safe checkpoint…";
    try {
      await invoke("cancel_job");
    } catch (e) {
      error = message(e);
    }
  }
  async function reveal(id: string) {
    try {
      await invoke("reveal_result", { id });
    } catch (e) {
      error = message(e);
    }
  }
  async function showLicenses(thirdParty = false) {
    try {
      licenseTitle = thirdParty ? "Third-party notices" : "Apache License 2.0";
      licenses = await invoke<string>("license_text", { thirdParty });
    } catch (e) {
      error = message(e);
    }
  }
  async function syncAppearance() {
    appearance = window.StudioAppearance.preference();
    dark = window.StudioAppearance.theme() === "dark";
    await getCurrentWindow()
      .setTheme(appearance === "system" ? null : appearance)
      .catch(() => {
        error = "The window appearance could not be updated.";
      });
  }
  onMount(() => {
    addEventListener("studio-appearance", syncAppearance);
    void (async () => {
      try {
        await syncAppearance();
        void invoke<{ installed: boolean }>("pdf_status")
          .then((status) => (pdfAvailable = status.installed))
          .catch(() => {});
        const initial = await invoke<{
          files: FileItem[];
          smoke: boolean;
          checksum: boolean;
          pdf: boolean;
          pdf_smoke: typeof pdfSmoke;
        }>("selection");
        files = initial.files;
        selectedId = files[0]?.id ?? "";
        pdfSmoke = initial.pdf_smoke ?? null;
        pdf = initial.pdf ?? false;
        checksumSmoke = initial.checksum;
        utilities = initial.checksum;
        if (initial.smoke && !initial.checksum && !initial.pdf && !error) {
          await tick();
          runButton?.click();
        }
      } catch {
        error =
          "Open Studio from the built desktop app to use local file tools.";
      }
    })();
    return () => removeEventListener("studio-appearance", syncAppearance);
  });
</script>

<div class:dark class="studio">
  <aside class="sidebar" aria-label="Studio navigation">
    <a class="brand" href="#workspace" aria-label="Filewirl Studio workspace">
      <img src={logo} alt="" width="36" height="36" /><span>
        filewirl<span class="edition">STUDIO</span>
      </span>
    </a>
    <p class="nav-caption">YOUR WORKSPACE</p>
    <button
      class:active={!activity && !utilities && !pdf}
      aria-pressed={!activity && !utilities && !pdf}
      disabled={busy || utilityBusy || pdfBusy}
      onclick={() => {
        activity = false;
        utilities = false;
        pdf = false;
      }}
    >
      <span aria-hidden="true">▧</span> Images
      <span class="count">{files.length}</span>
    </button>
    <button
      class:active={activity && !utilities && !pdf}
      aria-pressed={activity && !utilities && !pdf}
      disabled={busy || utilityBusy || pdfBusy}
      onclick={() => {
        activity = true;
        utilities = false;
        pdf = false;
      }}
    >
      <span aria-hidden="true">↗</span> This session
      <span class="count">{results.length}</span>
    </button>
    <button
      class:active={utilities && !pdf}
      aria-pressed={utilities && !pdf}
      disabled={busy || utilityBusy || pdfBusy}
      onclick={() => {
        utilities = true;
        pdf = false;
        activity = false;
      }}
    >
      <span aria-hidden="true">#</span> File utilities
    </button>
    {#if pdfAvailable}<button
        class:active={pdf}
        aria-pressed={pdf}
        disabled={busy || utilityBusy || pdfBusy}
        onclick={() => {
          pdf = true;
          utilities = false;
          activity = false;
        }}
      >
        <span aria-hidden="true">▤</span> PDFs
      </button>{/if}
    <div class="sidebar-note">
      <span class="privacy-dot"></span> Local by design.
      <p>No uploads. No accounts.<br />Your files stay with you.</p>
    </div>
    <div class="sidebar-bottom">
      <label class="appearance-control">
        <span aria-hidden="true">◐</span><select
          aria-label="Appearance"
          bind:value={appearance}
          onchange={() => window.StudioAppearance.set(appearance)}
        >
          <option value="system">System</option><option value="light">
            Light
          </option><option value="dark">Dark</option>
        </select>
      </label><button onclick={() => aboutDialog?.showModal()}>
        <span aria-hidden="true">ⓘ</span> About Filewirl
      </button><span class="development">Development build · 0.1.0</span>
    </div>
  </aside>
  <main id="workspace">
    <header class="topbar">
      <span>
        {pdf
          ? "PDF TOOLS"
          : utilities
            ? "FILE UTILITIES"
            : "OFFLINE IMAGE TOOLS"}
      </span><span class="offline">
        <span class="privacy-dot"></span> Files stay on this computer
      </span>
    </header>
    {#if utilities || utilityOpened}
      <div hidden={!utilities || pdf}>
        <ChecksumWorkspace bind:busy={utilityBusy} smoke={checksumSmoke} />
      </div>
    {/if}
    {#if pdf || pdfOpened}<div hidden={!pdf}>
        <PdfWorkspace bind:busy={pdfBusy} smoke={pdfSmoke} />
      </div>{/if}
    {#if !utilities && !pdf}
      <section class="heading">
        <div>
          <p class="eyebrow">{activity ? "THIS SESSION" : "IMAGE WORKSPACE"}</p>
          <h1>{activity ? "Recent results" : "Image tools"}</h1>
          <p>
            {activity
              ? "Completed files remain on disk. This list shows the latest operation and clears when Studio closes."
              : "Convert, resize and rotate. Keep the original."}
          </p>
        </div>
        <button class="choose" onclick={choose} disabled={busy || choosing}>
          {choosing ? "Opening chooser…" : "+ Choose images"}
        </button>
      </section>
      {#if error}<div role="alert" class="error">{error}</div>{/if}
      {#if activity}
        <section class="session" aria-label="Completed files">
          {#if !results.length}<div class="session-empty">
              <span aria-hidden="true">↗</span>
              <h2>No completed files yet.</h2>
              <p>Your completed files will appear here during this session.</p>
              <button onclick={() => (activity = false)}>Back to images</button>
            </div>{/if}
          {#each results as result}<article>
              <span class="file-glyph" aria-hidden="true">↗</span>
              <div>
                <h2>{result.name}</h2>
                <p>
                  {result.width} × {result.height} · {sizes(result.bytes)} · separate
                  copy
                </p>
              </div>
              <button
                onclick={() => reveal(result.id)}
                aria-label={`Reveal ${result.name} in Finder`}
              >
                Reveal ↗
              </button>
            </article>{/each}
        </section>
      {:else if !files.length}
        <section class="empty">
          <div class="empty-art" aria-hidden="true">
            <span class="paper back"></span><span class="paper front">
              ↗
            </span><span class="orbit"></span>
          </div>
          <p class="eyebrow">OFFLINE IMAGE TOOLS</p>
          <h2>Choose images.<br /><em>Keep the originals.</em></h2>
          <p>
            Static JPEG, PNG and WebP.<br />One image or a small batch. Always a
            separate copy.
          </p>
          <button class="choose" onclick={choose} disabled={choosing}>
            Choose images <span aria-hidden="true">↗</span>
          </button><span class="empty-foot">No file leaves your computer.</span>
        </section>
      {:else}
        <div class="workbench">
          <section class="file-list" aria-label="Selected images">
            <div class="section-title">
              <span>IMAGES · {files.length}</span><button
                onclick={clear}
                disabled={busy || choosing}
              >
                Clear
              </button>
            </div>
            {#each files as file}<button
                class="file-item"
                class:selected={file.id === selectedId}
                onclick={() => {
                  selectedId = file.id;
                  after = false;
                }}
                aria-pressed={file.id === selectedId}
              >
                <span class="file-glyph" aria-hidden="true">▧</span><span>
                  <strong>{file.name}</strong><small>
                    {file.info.format.toUpperCase()} · {sizes(file.info.bytes)}
                  </small>
                </span>{#if results.some((r) => r.input_id === file.id)}<span
                    class="done"
                    aria-label="Completed"
                  >
                    ✓
                  </span>{/if}
              </button>{/each}
            <p class="selection-note">
              Originals stay untouched.<br />New files save beside them.
            </p>
          </section>
          <section class="preview-area" aria-label="Image preview">
            <div class="preview-toolbar">
              <span>
                {after && output ? "NEW COPY" : "ORIGINAL"}
              </span>{#if output}<div
                  class="view-switch"
                  aria-label="Preview version"
                >
                  <button
                    class:active={!after}
                    onclick={() => (after = false)}
                    aria-pressed={!after}
                  >
                    Before
                  </button><button
                    class:active={after}
                    onclick={() => (after = true)}
                    aria-pressed={after}
                  >
                    After
                  </button>
                </div>{/if}
            </div>
            <div class="image-stage">
              {#if previewLoading}<p>
                  Preparing preview…
                </p>{:else if after && outputPreview}<img
                  src={outputPreview}
                  alt={`New copy of ${selected?.name}`}
                  draggable="false"
                />{:else if !after && inputPreview}<img
                  src={inputPreview}
                  alt={`Original ${selected?.name}`}
                  draggable="false"
                />{:else}<div class="no-preview">
                  <span aria-hidden="true">▧</span>
                  <p>
                    {selected?.info.icc
                      ? "Colour-managed preview is not available yet."
                      : "Preview is not available for this image."}
                  </p>
                  <small>Processing validates the actual file.</small>
                </div>{/if}
            </div>
            <div class="image-caption">
              <strong>
                {after && output ? output.name : selected?.name}
              </strong><span>
                {after && output
                  ? `${output.width} × ${output.height} · ${sizes(output.bytes)}`
                  : `${selected?.info.width} × ${selected?.info.height} · ${sizes(selected?.info.bytes ?? 0)}`}
              </span>
            </div>
            {#if output}<div class="result-note">
                <span>
                  ✓ New copy saved{output.bytes >= (selected?.info.bytes ?? 0)
                    ? " · larger than the original"
                    : ""}
                </span><button onclick={() => reveal(output.id)}>
                  Reveal ↗
                </button>
              </div>{/if}
          </section>
          <section class="inspector" aria-label="Image settings">
            <p class="section-title">MAKE IT YOURS</p>
            <fieldset disabled={busy}>
              <legend>File format</legend>
              <div class="formats">
                {#each ["webp", "png", "jpeg"] as value}<button
                    class:active={format === value}
                    onclick={() => (format = value as Format)}
                    aria-pressed={format === value}
                  >
                    {value === "jpeg"
                      ? "JPEG"
                      : value === "webp"
                        ? "WebP"
                        : "PNG"}
                  </button>{/each}
              </div>
              <p class="help">
                {format === "webp"
                  ? "Lossless pixels. A modern, compact format."
                  : format === "png"
                    ? "Lossless pixels with transparency."
                    : "Smaller photos with adjustable quality. Transparency uses white."}
              </p>
              {#if format === "jpeg"}<label for="quality">
                  JPEG quality <span>{quality}</span>
                </label><input
                  id="quality"
                  type="range"
                  min="1"
                  max="100"
                  bind:value={quality}
                /><label class="check">
                  <input type="checkbox" bind:checked={targetEnabled} /> Set a size
                  limit
                </label>{#if targetEnabled}<label class="input-row">
                    Maximum KB<input
                      type="number"
                      min="1"
                      max="131072"
                      step="1"
                      bind:value={targetKB}
                    />
                  </label><label class="check">
                    <input type="checkbox" bind:checked={allowDownscale} /> Allow
                    smaller dimensions
                  </label>
                  <p class="help">
                    1 KB = 1,000 bytes. If the limit is unreachable, no new file
                    is saved.
                  </p>{/if}{/if}
              <hr />
              <label class="check">
                <input
                  type="checkbox"
                  bind:checked={resize}
                  disabled={profiled}
                /> Resize to a maximum width
              </label>{#if resize}<label class="input-row">
                  Pixels<input
                    type="number"
                    min="1"
                    max="16384"
                    step="1"
                    bind:value={width}
                  />
                </label>{/if}
              <p class="help">
                {profiled
                  ? "Profiled images need a colour-managed resize engine."
                  : "Keep proportions. Never enlarge smaller images."}
              </p>
              <label class="input-row rotation">
                Rotation<select bind:value={rotate}>
                  <option value={0}>None</option><option value={90}>
                    90° clockwise
                  </option><option value={180}>180°</option><option value={270}>
                    90° counterclockwise
                  </option>
                </select>
              </label>
              <div class="flips">
                <label class="check">
                  <input type="checkbox" bind:checked={flipH} /> Flip ↔
                </label><label class="check">
                  <input type="checkbox" bind:checked={flipV} /> Flip ↕
                </label>
              </div>
              <div class="policy">
                EXIF/XMP removed. Supported RGB colour profiles retained. {format ===
                "jpeg"
                  ? "JPEG re-encodes your image."
                  : "Orientation is normalized."}
              </div>
            </fieldset>
            {#if flattenBlocked}<p class="error">
                Profiled transparency cannot be flattened safely yet. Choose PNG
                or WebP.
              </p>{/if}{#if !optionsValid}<p class="error">
                Enter whole numbers within the displayed limits.
              </p>{/if}<button
              bind:this={runButton}
              class="run"
              onclick={run}
              disabled={busy || choosing || flattenBlocked || !optionsValid}
            >
              {busy
                ? "Creating new files…"
                : `Create ${files.length === 1 ? "new copy" : `${files.length} new copies`}`}
              <span aria-hidden="true">↗</span>
            </button>{#if busy}<button class="cancel" onclick={cancel}>
                Cancel operation
              </button>{/if}
          </section>
        </div>
      {/if}
      {#each failures as failure}<div role="alert" class="error">
          <strong>{failure.name}</strong> — {failure.message}
        </div>{/each}
      <footer class="statusbar">
        <span role="status" aria-live="polite">{status}</span><span>
          Nothing uploaded. Nothing overwritten.
        </span>
      </footer>
    {/if}
  </main>
  <dialog
    bind:this={aboutDialog}
    onclose={() => (licenses = "")}
    aria-labelledby="about-title"
    class="about"
  >
    <button
      class="close"
      onclick={() => aboutDialog?.close()}
      aria-label="Close About"
    >
      ×
    </button><img src={logo} width="72" height="72" alt="Filewirl" />
    <p class="eyebrow">LOCAL FILE TOOLS</p>
    <h2 id="about-title">Filewirl Studio</h2>
    <p>Filewirl Studio · Development 0.1.0</p>
    <p>Created by Rohit Kumar Pulamarasetty.</p>
    <p class="legal">
      Copyright © 2026 Rohit Kumar Pulamarasetty.<br />Software: Apache-2.0.
      Branding has separate terms.<br />Third-party notices accompany the
      development bundle.
    </p>
    <button onclick={() => showLicenses(false)}>Software license</button><button
      onclick={() => showLicenses(true)}
    >
      Third-party notices
    </button>{#if licenses}<textarea
        class="licenses"
        aria-label={licenseTitle}
        readonly
        value={licenses}></textarea>{/if}
  </dialog>
</div>
