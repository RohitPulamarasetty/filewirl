<script lang="ts">
  import ResetButton from "./workspace/ResetButton.svelte";
  import { intoView } from "./intoView";
  import { ended } from "./errors";
  import ToolActionBar from "./ToolActionBar.svelte";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import DropStart from "./DropStart.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import { takeDrops } from "./pageDrop";
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  let { active = true, busy = $bindable(false), smoke = false } = $props<{
    active?: boolean;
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
  const sizes = (n: number) =>
    new Intl.NumberFormat(undefined, {
      style: "unit",
      unit: n >= 1e6 ? "megabyte" : "kilobyte",
      maximumFractionDigits: 1,
    }).format(n / (n >= 1e6 ? 1e6 : 1e3));
  async function choose(append = false) {
    choosing = true;
    error = "";
    try {
      take(await invoke<FileItem[]>("choose_files", { append }));
    } catch (e) {
      error = typeof e === "string" ? e : "The chooser could not open.";
    } finally {
      choosing = false;
    }
  }
  /** Shows the new list. Checksums already calculated stay with their files. */
  function take(next: FileItem[]) {
    if (next.map((f) => f.id).join() === files.map((f) => f.id).join()) return;
    const kept = new Set(next.map((f) => f.id));
    results = results.filter((r) => kept.has(r.input_id));
    failures = failures.filter((f) => next.some((file) => file.name === f.name));
    if (!results.length) expected = "";
    comparison = "";
    percent = undefined;
    files = next;
    status = files.length ? `${files.length} file${files.length === 1 ? "" : "s"} selected. Nothing will be changed.` : "Choose any file to calculate its SHA-256 checksum.";
  }
  async function remove(ids: string[]) {
    try {
      await invoke("clear_files", { ids });
      take(files.filter((f) => !ids.includes(f.id)));
    } catch (e) {
      error = typeof e === "string" ? e : "The file could not be taken off the list.";
    }
  }
  let hovering = $state(false), trayOpen = $state(false);
  $effect(() => takeDrops("checksum", active, (update) => {
    hovering = update.state === "hover";
    // Dragging over the page while a chooser is open says nothing about the chooser.
    if (update.state === "hover" || update.state === "leave") return;
    choosing = update.state === "loading";
    if (update.state === "loading") { error = ""; status = "Reading the dropped files…"; }
    else if (update.state === "files") take(update.files as FileItem[]);
    else if (update.state === "failed") error = update.message;
  }));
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
      [error, status] = ended(e, "No checksum was calculated. Files unchanged.", "Stopped.");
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
    const hit = results.find((r) => r.sha256.toLowerCase() === value);
    comparison = !/^[a-f0-9]{64}$/.test(value)
      ? "Enter a complete 64-character SHA-256 checksum."
      : hit
        ? results.length > 1 ? `Match. ${hit.name} matches this checksum.` : "Match. The file matches this checksum."
        : "No match. Check the file and the expected checksum.";
  }
  onMount(() => {
    void (async () => {
      try {
        files = await invoke<FileItem[]>("utility_selection");
        if (smoke) {
          await tick();
          void run();
        }
      } catch {
        error = "Open Studio from the desktop app to choose local files.";
      }
    })();
  });

  let copied = $state("");
  async function copy(id: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      copied = id;
      setTimeout(() => { if (copied === id) copied = ""; }, 1600);
    } catch {
      status = "It couldn’t be copied. Select the checksum and copy it from there.";
    }
  }
</script>
{#snippet headerActions()}{/snippet}

{#if !files.length}
<section class="heading"><div><p class="eyebrow">FILE UTILITIES / SHA-256</p><h1 tabindex="-1">Verify a file</h1><p>Calculate a checksum. Compare it with a trusted source.</p></div></section>
{#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}
  <DropStart icon="checksum" {hovering} title="Drop files here" label="Choose files to verify" text="or choose from your computer. A checksum proves a file is exactly the one you expect." note="Any file type · up to 100 at a time">
    {#snippet actions()}<button class="choose" onclick={() => choose()} disabled={choosing}>{choosing ? "Opening chooser…" : "Choose files"}</button>{/snippet}
  </DropStart>
{:else}
  <ToolWorkspace hasStage={true} settingsTitle="Verify">
    {#snippet wsHeader()}<ToolHeader icon="checksum" title="Verify a file" description="Calculate a checksum. Compare it with a trusted source." actions={headerActions} />{/snippet}
    {#snippet wsTray()}<FileTray items={files.map((f) => ({ id: f.id, name: f.name, kind: (f.name.split(".").pop() ?? "").slice(0, 4).toUpperCase() || "FILE", meta: sizes(f.bytes) }))} bind:expanded={trayOpen} total={sizes(files.reduce((sum, f) => sum + f.bytes, 0))} {busy} {choosing} canReplace={false} onmove={() => {}} onremove={remove} onadd={() => choose(true)} onclear={clear} />{/snippet}
    {#snippet wsNotices()}{#if error}<div class="error" role="alert" use:intoView>{error}</div>{/if}{/snippet}
    {#snippet wsBody()}
<!-- It scrolls, so the keyboard must be able to reach it. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<section class="pdf-board ck-files" aria-label="Files to verify" tabindex="0">
  <header class="panel-head"><h2 class="panel-title">{files.length === 1 ? "1 file" : `${files.length} files`}</h2></header>
  <ul class="ck-list">
    {#each files as file (file.id)}
      {@const result = results.find((r) => r.input_id === file.id)}
      {@const failed = failures.find((f) => f.name === file.name)}
      <li class="ck-file" class:done={!!result} class:bad={!!failed}>
        <span class="ck-kind" aria-hidden="true">{(file.name.split(".").pop() ?? "").slice(0, 4).toUpperCase() || "FILE"}</span>
        <div class="ck-main">
          <strong title={file.name}>{file.name}</strong>
          <small>{sizes(result?.bytes ?? file.bytes)}</small>
          {#if result}
            <div class="ck-hash"><input class="hash-value" aria-label={`SHA-256 for ${file.name}`} readonly value={result.sha256} onclick={(event) => event.currentTarget.select()} onfocus={(event) => event.currentTarget.select()} spellcheck="false" />
              <button type="button" class="ck-copy" onclick={() => copy(file.id, result.sha256)} aria-label={copied === file.id ? `Copied SHA-256 for ${file.name}` : `Copy SHA-256 for ${file.name}`}>{copied === file.id ? "Copied" : "Copy"}</button></div>
          {/if}
        </div>
        <span class="ck-state">{#if result}Calculated{:else if failed}Failed{:else if busy}Working…{:else}Ready{/if}</span>
      </li>
    {/each}
  </ul>
  {#each failures as failure}<p class="error" role="alert">{failure.name}: {failure.message}</p>{/each}
</section>
<!-- It scrolls, so the keyboard must be able to reach it. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<section class="pdf-settings" tabindex="0" aria-label="Compare">
  <header class="panel-head"><h2 class="panel-title">Compare</h2><div class="panel-actions"><ResetButton onreset={() => { expected = ""; comparison = ""; }} {busy} /></div></header>
  <form class="ck-compare" onsubmit={(event) => { event.preventDefault(); compare(); }}>
    <label for="expected-hash">Expected checksum</label>
    <input id="expected-hash" bind:value={expected} oninput={() => (comparison = "")} placeholder="Paste the 64-character SHA-256" maxlength="128" spellcheck="false" autocapitalize="off" autocomplete="off" disabled={!results.length} />
    <p class="ck-help">Use a checksum from a source you trust. A match alone does not prove a file is safe.</p>
    <button type="submit" class="secondary" disabled={!results.length || !expected.trim()}>Compare</button>
    <p role="status" class="ck-result" class:ok={comparison.startsWith("Match")} class:no={comparison.startsWith("No match")}>{comparison || (results.length ? "" : "Calculate first, then paste the checksum you expect.")}</p>
  </form>
  <p class="tw-assure">Select a checksum to copy it, or use Copy. Nothing leaves this computer.</p>
</section>
    {/snippet}
    {#snippet wsFooter()}
  <ToolActionBar failure={error} primaryLabel="Calculate SHA-256" primaryDisabled={!files.length || choosing} {busy} count={files.length} outputSummary="SHA-256 · No file changes" {status} problem={error} progress={percent} progressMax={100} progressLabel="Checksum progress" onprimary={run} oncancel={cancel} />
    {/snippet}
  </ToolWorkspace>
{/if}

<style>
  .ck-list { list-style: none; margin: 0; padding: 0; display: grid; gap: var(--s-2); }
  .ck-file { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: var(--s-3); align-items: start; padding: var(--s-3) var(--s-4); border-radius: var(--r-lg); background: var(--fw-raised); box-shadow: inset 0 0 0 1px var(--hairline); transition: box-shadow var(--dur-toggle), background var(--dur-toggle); }
  .ck-file.done { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--fw-success) 40%, transparent); }
  .ck-file.bad { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--fw-danger) 45%, transparent); }
  .ck-kind { display: grid; place-items: center; width: 40px; height: 40px; border-radius: 10px; background: color-mix(in srgb, var(--cat-utilities) 16%, var(--fw-panel)); color: var(--cat-utilities); font: 700 10px/1 var(--font-mono); }
  .ck-main { display: grid; gap: 2px; min-width: 0; }
  .ck-main strong { font-size: var(--t-md); font-weight: 620; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ck-main small { color: var(--fw-muted); font-size: var(--t-xs); }
  .ck-hash { display: flex; gap: var(--s-2); margin-top: var(--s-2); }
  .ck-hash .hash-value { flex: 1; min-width: 0; font-family: var(--font-mono); font-size: var(--t-xs); padding: 6px 10px; border-radius: var(--r-sm); background: var(--fw-sunken); border: 0; color: var(--fw-ink); }
  .ck-copy { border: 0; border-radius: var(--r-sm); padding: 0 12px; background: var(--hover); color: var(--fw-ink); font-size: var(--t-xs); font-weight: 600; }
  .ck-copy:hover { background: var(--press); }
  .ck-state { font-size: var(--t-xs); font-weight: 600; color: var(--fw-muted); padding: 3px 10px; border-radius: var(--r-pill); background: var(--hover); }
  .ck-file.done .ck-state { color: var(--fw-success); background: color-mix(in srgb, var(--fw-success) 12%, transparent); }
  .ck-file.bad .ck-state { color: var(--fw-danger); background: color-mix(in srgb, var(--fw-danger) 12%, transparent); }
  :global(:root[data-theme="light"]) .ck-file.done .ck-state { color: color-mix(in srgb, var(--fw-success) 78%, #000); background: color-mix(in srgb, var(--fw-success) 9%, #fff); }
  :global(:root[data-theme="light"]) .ck-file.bad .ck-state { color: color-mix(in srgb, var(--fw-danger) 78%, #000); }
  .ck-compare { display: grid; gap: var(--s-3); }
  .ck-compare label { font-size: var(--t-sm); font-weight: 600; }
  .ck-compare input { width: 100%; box-sizing: border-box; min-height: 38px; padding: 0 12px; border: 1px solid var(--field-line); border-radius: var(--r-sm); background: var(--field); color: var(--fw-ink); font-family: var(--font-mono); font-size: var(--t-xs); }
  .ck-help { margin: 0; color: var(--fw-muted); font-size: var(--t-xs); line-height: 1.5; }
  .ck-compare button { justify-self: start; }
  .ck-result { margin: 0; min-height: 1.4em; font-size: var(--t-sm); font-weight: 560; color: var(--fw-muted); }
  .ck-result.ok { color: var(--fw-success); }
  .ck-result.no { color: var(--fw-danger); }
</style>
