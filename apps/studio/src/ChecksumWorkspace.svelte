<script lang="ts">
  import { intoView } from "./intoView";
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  let { busy = $bindable(false), smoke = false } = $props<{
    busy?: boolean;
    smoke?: boolean;
  }>();
  type FileItem = { id: string; name: string; bytes: number };
  type Hash = { input_id: string; name: string; sha256: string; bytes: number };
  type Receipt = {
    results: Hash[];
    failures: { name: string; message: string }[];
    cancelled: boolean;
  };
  let files = $state<FileItem[]>([]);
  let results = $state<Hash[]>([]);
  let failures = $state<Receipt["failures"]>([]);
  let choosing = $state(false);
  let error = $state("");
  let status = $state("Choose any file to calculate its SHA-256 checksum.");
  let percent = $state<number | undefined>();
  let expected = $state("");
  let comparison = $state("");
  let runButton = $state<HTMLButtonElement>();
  const sizes = (n: number) =>
    new Intl.NumberFormat(undefined, {
      style: "unit",
      unit: n >= 1e6 ? "megabyte" : "kilobyte",
      maximumFractionDigits: 1,
    }).format(n / (n >= 1e6 ? 1e6 : 1e3));
  async function choose() {
    choosing = true;
    error = "";
    try {
      const picked = await invoke<FileItem[]>("choose_files");
      if (picked.map((f) => f.id).join() === files.map((f) => f.id).join())
        return;
      files = picked;
      results = [];
      failures = [];
      expected = "";
      comparison = "";
      percent = undefined;
      status = `${files.length} file${files.length === 1 ? "" : "s"} selected. Nothing will be changed.`;
    } catch (e) {
      error = typeof e === "string" ? e : "The chooser could not open.";
    } finally {
      choosing = false;
    }
  }
  async function clear() {
    try {
      await invoke("clear_files");
      files = [];
      results = [];
      failures = [];
      expected = "";
      comparison = "";
      percent = undefined;
      status = "Choose any file to calculate its SHA-256 checksum.";
    } catch {
      error = "The selection could not be cleared.";
    }
  }
  async function run() {
    if (busy || !files.length) return;
    busy = true;
    results = [];
    failures = [];
    error = "";
    comparison = "";
    percent = undefined;
    status = "Preparing checksums…";
    const progress = new Channel<{
      input_id: string;
      stage: string;
      completed_bytes?: number;
      total_bytes?: number;
    }>();
    progress.onmessage = (event) => {
      if (!busy) return;
      const name = files.find((f) => f.id === event.input_id)?.name ?? "";
      status =
        event.stage === "waiting"
          ? "Waiting for another job…"
          : `Reading ${name}`;
      percent =
        event.stage === "hashing" && event.total_bytes
          ? Math.min(
              100,
              Math.round(
                (100 * (event.completed_bytes ?? 0)) / event.total_bytes,
              ),
            )
          : undefined;
    };
    try {
      const receipt = await invoke<Receipt>("hash_files", {
        ids: files.map((f) => f.id),
        progress,
      });
      results = receipt.results;
      failures = receipt.failures;
      status = receipt.cancelled
        ? `Stopped. ${results.length} checksum${results.length === 1 ? "" : "s"} completed.`
        : `${results.length} checksum${results.length === 1 ? "" : "s"} calculated. Files unchanged.`;
    } catch (e) {
      error =
        typeof e === "string" ? e : "The checksum could not be calculated.";
    } finally {
      busy = false;
      percent = undefined;
    }
  }
  async function cancel() {
    status = "Stopping at the next read boundary…";
    try {
      await invoke("cancel_job");
    } catch {
      error = "The cancellation request could not be sent.";
    }
  }
  function compare() {
    const value = expected.trim().toLowerCase();
    comparison = !/^[a-f0-9]{64}$/.test(value)
      ? "Enter a complete 64-character SHA-256 checksum."
      : value === results[0]?.sha256.toLowerCase()
        ? "Match. The file matches this checksum."
        : "No match. Check the file and the expected checksum.";
  }
  onMount(() => {
    void (async () => {
      try {
        files = await invoke<FileItem[]>("utility_selection");
        if (smoke) {
          await tick();
          runButton?.click();
        }
      } catch {
        error = "Open Studio from the desktop app to choose local files.";
      }
    })();
  });
</script>

<section class="heading">
  <div>
    <p class="eyebrow">FILE UTILITIES / SHA-256</p>
    <h1 tabindex="-1">Verify a file</h1>
    <p>Calculate a checksum. Compare it with a trusted source.</p>
  </div>
  <button class="choose" onclick={choose} disabled={busy || choosing}>
    {choosing ? "Opening chooser…" : "+ Choose files"}
  </button>
</section>
{#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}
<section class="checksum-workspace" aria-label="SHA-256 workspace">
  <div class="checksum-intro">
    <span class="hash-mark" aria-hidden="true">#</span>
    <div>
      <h2>A fingerprint for any file.</h2>
      <p>
        Images, documents, videos, archives — the same file produces the same
        checksum. Calculation stays offline and leaves the file untouched.
      </p>
    </div>
  </div>
  {#if files.length}
    <div class="section-title">
      <span>SELECTED FILES · {files.length}</span><button
        onclick={clear}
        disabled={busy || choosing}
      >
        Clear
      </button>
    </div>
    <div class="checksum-files">
      {#each files as file}
        {@const result = results.find((r) => r.input_id === file.id)}
        <article>
          <div class="checksum-file-heading">
            <span class="file-glyph" aria-hidden="true">▤</span>
            <div>
              <strong>{file.name}</strong><small>
                {sizes(result?.bytes ?? file.bytes)}
              </small>
            </div>
            {#if result}<span class="hash-complete">Calculated ✓</span>{/if}
          </div>
          {#if result}<label class="checksum-label">
              SHA-256<input
                class="hash-value"
                aria-label={`SHA-256 for ${file.name}`}
                readonly
                value={result.sha256}
                onclick={(event) => event.currentTarget.select()}
                onfocus={(event) => event.currentTarget.select()}
                spellcheck="false"
              />
            </label>{/if}
        </article>
      {/each}
    </div>
  {:else}
    <div class="checksum-empty">
      <h2>Start with a file.</h2>
      <p>
        Choose one file or a batch of up to 100. No file-size limit imposed by
        the checksum tool.
      </p>
      <button class="choose" onclick={choose} disabled={choosing}>
        Choose files
      </button>
    </div>
  {/if}
  <div class="checksum-controls">
    <div>
      <p role="status">{status}</p>
      {#if busy}<progress
          aria-label="Checksum progress"
          max="100"
          value={percent}
        ></progress>{/if}
    </div>
    {#if busy}<button onclick={cancel}>Cancel</button>{:else}<button
        class="choose"
        bind:this={runButton}
        onclick={run}
        disabled={!files.length || choosing}
      >
        Calculate SHA-256
      </button>{/if}
  </div>
  {#each failures as failure}<p class="error" role="alert">
      {failure.name}: {failure.message}
    </p>{/each}
  {#if results.length === 1 && !busy}
    <form
      class="checksum-compare"
      onsubmit={(event) => {
        event.preventDefault();
        compare();
      }}
    >
      <label for="expected-hash">Compare with an expected checksum</label>
      <p>
        Use a checksum from a source you trust. A match alone does not prove a
        file is safe.
      </p>
      <div>
        <input
          id="expected-hash"
          bind:value={expected}
          oninput={() => (comparison = "")}
          placeholder="Paste the 64-character SHA-256"
          maxlength="128"
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
        /><button type="submit">Compare</button>
      </div>
      <p role="status">{comparison}</p>
    </form>
  {/if}
  {#if results.length}<p class="checksum-hint">
      Select a checksum to copy it with ⌘C or Ctrl+C.
    </p>{/if}
</section>
