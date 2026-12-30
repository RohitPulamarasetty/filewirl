<script lang="ts" module>
  import { percentSmaller } from "./files";
  export type HistoryOutput = { name: string; bytes: number; width: number; height: number; available: boolean };
  export type HistoryEntry = {
    id: string;
    at_ms: number;
    operation: string;
    title: string;
    files: number;
    failed: number;
    cancelled: boolean;
    input_formats: string[];
    output_formats: string[];
    input_bytes: number;
    output_bytes: number;
    folder: string | null;
    outputs: HistoryOutput[];
    settings: Record<string, unknown> | null;
  };
  export type HistoryView = { enabled: boolean; retention_days: number; available: boolean; set_aside?: number; entries: HistoryEntry[] };
  /** What was searched, filtered and opened, kept while other pages are shown. Nothing is written to disk. */
  const kept = { query: "", operation: "all", category: "all", period: "all", status: "all", selectedId: null as string | null };
</script>

<script lang="ts">
  import { noSaving } from "./savings";
  import { explain } from "./errors";
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, tick } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import toolRegistry from "./toolRegistry.json";
  let {
    version = 0,
    onrepeat,
    disabled = false,
    session = [],
  } = $props<{
    version?: number;
    onrepeat: (entry: HistoryEntry) => void;
    disabled?: boolean;
    /** Copies made since Filewirl opened. Listed only while nothing is kept: kept work is under Today. */
    session?: { id: string; name: string; bytes: number; width: number; height: number }[];
  }>();

  let view = $state<HistoryView | null>(null);
  /** Why a change was refused stays until the next one; reading the list again does not clear it. */
  let error = $state(""), loadError = $state("");
  let query = $state(kept.query);
  let operation = $state(kept.operation);
  let confirmClear = $state(false);
  let category = $state(kept.category);
  let period = $state(kept.period);
  let status = $state(kept.status);
  let selectedId = $state<string | null>(kept.selectedId);
  onDestroy(() => Object.assign(kept, { query, operation, category, period, status, selectedId }));
  const uid = $props.id();

  async function load() {
    try {
      view = await invoke<HistoryView>("history_list");
      loadError = "";
    } catch (e) {
      loadError = "History is not available in this window.";
    }
  }
  $effect(() => {
    void version;
    void load();
  });

  const iconFor = (id: string) => toolRegistry.find((t) => t.id === id)?.icon ?? (id === "all" ? "adjust" : "convert");
  const size = (bytes: number) =>
    bytes < 1000 ? `${bytes} B` : bytes < 1_000_000 ? `${(bytes / 1000).toFixed(1)} KB` : `${(bytes / 1_000_000).toFixed(1)} MB`;
  const time = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  const day = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric" });
  function dayLabel(ms: number) {
    const start = new Date();
    start.setHours(0, 0, 0, 0);
    const diff = Math.floor((start.getTime() - ms) / 86_400_000) + 1;
    if (ms >= start.getTime()) return "Today";
    if (diff <= 1) return "Yesterday";
    return day.format(ms);
  }
  const operations = $derived(
    [...new Map((view?.entries ?? []).map((e) => [e.operation, e.title])).entries()].map(([value, label]) => ({ value, label })),
  );
  const categoryOf = (id: string) => (toolRegistry.find((t) => t.id === id) as { category?: string } | undefined)?.category ?? "images";
  const categoryNames: Record<string, string> = { images: "Images", pdf: "PDF", documents: "Documents", presentations: "Presentations", spreadsheets: "Spreadsheets", data: "Data and text", archives: "Archives", audio: "Audio", video: "Video", utilities: "File utilities" };
  const categories = $derived(
    [...new Set((view?.entries ?? []).map((e) => categoryOf(e.operation)))].map((value) => ({ value, label: categoryNames[value] ?? value })),
  );
  const periodStart = (p: string) => {
    const d = new Date();
    d.setHours(0, 0, 0, 0);
    return p === "today" ? d.getTime() : p === "week" ? d.getTime() - 6 * 86_400_000 : p === "month" ? d.getTime() - 29 * 86_400_000 : 0;
  };
  const statusOf = (e: HistoryEntry) => (e.cancelled ? "stopped" : e.failed ? "problems" : "done");
  const visible = $derived(
    (view?.entries ?? []).filter((e) => {
      if (operation !== "all" && e.operation !== operation) return false;
      if (category !== "all" && categoryOf(e.operation) !== category) return false;
      if (period !== "all" && e.at_ms < periodStart(period)) return false;
      if (status !== "all" && statusOf(e) !== status) return false;
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return `${e.title} ${e.input_formats.join(" ")} ${e.output_formats.join(" ")} ${e.outputs.map((o) => o.name).join(" ")} ${e.folder ?? ""}`
        .toLowerCase()
        .includes(q);
    }),
  );
  const groups = $derived.by(() => {
    const out: { label: string; entries: HistoryEntry[] }[] = [];
    for (const entry of visible) {
      const label = dayLabel(entry.at_ms);
      const last = out[out.length - 1];
      if (last?.label === label) last.entries.push(entry);
      else out.push({ label, entries: [entry] });
    }
    return out;
  });

  async function act(command: string, args: Record<string, unknown>) {
    try {
      await invoke(command, args);
      error = "";
    } catch (e) {
      error = explain(e);
    }
  }
  async function remove(entry: HistoryEntry) {
    const index = visible.findIndex((e) => e.id === entry.id);
    await act("history_remove", { id: entry.id });
    await load();
    // Keep the detail on a neighbour so removing several in a row is quick.
    if (selectedId === entry.id) selectedId = visible[Math.min(index, visible.length - 1)]?.id ?? null;
  }
  /** Rows of results shown for the open entry. */
  let outputLimit = $state(100);
  $effect(() => { void selectedId; outputLimit = 100; });
  function closeDetail() {
    const id = selectedId;
    selectedId = null;
    void tick().then(() => document.getElementById(`${uid}-row-${id}`)?.focus());
  }
  const selected = $derived(visible.find((e) => e.id === selectedId) ?? null);
  // Wide windows show the newest entry's details beside the list.
  let autoSelected = false;
  $effect(() => {
    if (autoSelected || selectedId || !visible.length || !matchMedia("(min-width: 1180px)").matches) return;
    autoSelected = true;
    selectedId = visible[0].id;
  });
  /** Show or hide an entry's details; in one column they sit above the list. */
  function toggle(id: string) {
    selectedId = selectedId === id ? null : id;
    if (selectedId && !matchMedia("(min-width: 1180px)").matches)
      void tick().then(() => document.getElementById(`${uid}-detail`)?.scrollIntoView({ block: "nearest" }));
  }
  const filtered = $derived(query.trim() !== "" || operation !== "all" || category !== "all" || period !== "all" || status !== "all");
  function resetFilters() {
    query = "";
    operation = "all";
    category = "all";
    period = "all";
    status = "all";
  }
  const full = new Intl.DateTimeFormat(undefined, { dateStyle: "full", timeStyle: "short" });
  /** Settings saved with an entry, as readable label and value pairs. */
  function settingRows(settings: Record<string, unknown> | null): [string, string][] {
    if (!settings) return [];
    const rows: [string, string][] = [];
    const visit = (prefix: string, value: unknown) => {
      if (rows.length >= 24 || value === null || value === undefined || value === "") return;
      if (typeof value === "object" && !Array.isArray(value)) {
        for (const [k, v] of Object.entries(value as Record<string, unknown>)) visit(prefix ? `${prefix} ${k}` : k, v);
        return;
      }
      if (value === false) return;
      const label = prefix.replace(/_/g, " ").replace(/\b\w/, (c) => c.toUpperCase());
      rows.push([label, value === true ? "On" : Array.isArray(value) ? value.join(", ") : String(value)]);
    };
    visit("", settings);
    return rows;
  }
  async function clearAll() {
    if (!confirmClear) {
      confirmClear = true;
      return;
    }
    confirmClear = false;
    await act("history_clear", {});
    await load();
  }
  async function configure(enabled: boolean, retentionDays: number) {
    await act("history_configure", { enabled, retentionDays });
    await load();
  }
  function summary(entry: HistoryEntry) {
    const done = entry.outputs.length;
    const plural = (n: number) => `${n} file${n === 1 ? "" : "s"}`;
    // Tools that make something new from several inputs say so, e.g. "3 files → 1 file".
    const parts = [entry.files > done && done > 0 ? `${plural(entry.files)} → ${plural(done)}` : plural(done)];
    if (entry.failed) parts.push(`${entry.failed} failed`);
    if (entry.cancelled) parts.push("stopped early");
    return parts.join(" · ");
  }
  function saving(entry: HistoryEntry) {
    if (noSaving.has(entry.operation)) return "";
    if (!entry.input_bytes || !entry.output_bytes || entry.outputs.length !== entry.files) return "";
    const change = 1 - entry.output_bytes / entry.input_bytes;
    return change > 0.005 ? `${percentSmaller(change)}% smaller` : "";
  }
</script>

<section class="history" aria-label="History">
  {#if view && view.available && view.entries.length}
    <ul class="history-stats" aria-label="Summary of kept history">
      <li><strong>{view.entries.length}</strong><span>{view.entries.length === 1 ? "task" : "tasks"} kept</span></li>
      <li><strong>{view.entries.reduce((n, e) => n + e.files, 0)}</strong><span>files processed</span></li>
      <li><strong>{new Set(view.entries.map((e) => e.operation)).size}</strong><span>different tools</span></li>
      <li><strong>{size(Math.max(0, view.entries.reduce((n, e) => n + (e.input_bytes > e.output_bytes ? e.input_bytes - e.output_bytes : 0), 0)))}</strong><span>space saved</span></li>
    </ul>
  {/if}
  {#if view && view.available}
    <div class="history-toolbar">
      <div class="history-search">
        <label class="sr-only" for={`${uid}-q`}>Search history</label>
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
        <input id={`${uid}-q`} type="search" placeholder="Search by tool, format or file name" bind:value={query} />
      </div>
      <div class="history-filters" role="group" aria-label="Filters">
        {#if categories.length > 1}<ChoiceSelect label="Category" bind:value={category} options={[{ value: "all", label: "All categories" }, ...categories]} />{/if}
        {#if operations.length > 1}<ChoiceSelect label="Filter by tool" bind:value={operation} options={[{ value: "all", label: "All tools" }, ...operations]} />{/if}
        <ChoiceSelect label="When" bind:value={period} options={[{ value: "all", label: "Any time" }, { value: "today", label: "Today" }, { value: "week", label: "Last 7 days" }, { value: "month", label: "Last 30 days" }]} />
        <ChoiceSelect label="Status" bind:value={status} options={[{ value: "all", label: "Any result" }, { value: "done", label: "Completed" }, { value: "problems", label: "With problems" }, { value: "stopped", label: "Stopped early" }]} />
        {#if filtered}<button class="history-reset" onclick={resetFilters}>Reset</button>{/if}
      </div>
      <details class="history-prefs">
        <summary>History settings</summary>
        <div class="history-prefs-panel">
          <label class="history-toggle">
            <input type="checkbox" checked={view.enabled} onchange={async (e) => { const box = e.currentTarget; await configure(box.checked, view!.retention_days); box.checked = !!view?.enabled; }} />
            Keep history
          </label>
          <ChoiceSelect
            label="Keep history for"
            value={String(view.retention_days)}
            disabled={!view.enabled}
            options={[
              { value: "7", label: "7 days" },
              { value: "30", label: "30 days" },
              { value: "90", label: "90 days" },
              { value: "365", label: "1 year" },
              { value: "0", label: "Until cleared" },
            ]}
            onchange={(v) => configure(view!.enabled, Number(v))}
          />
          {#if view.entries.length}<button class="history-clear" class:confirm={confirmClear} onclick={clearAll} onblur={() => (confirmClear = false)}>
              {confirmClear ? "Click again to clear all" : "Clear history"}
            </button>{/if}
          {#if view.set_aside}<p class="history-note">An older history file could not be read and was kept. <button class="text-link" onclick={clearAll}>{confirmClear ? "Click again to clear everything" : "Clear history"}</button> removes it too.</p>{/if}
          <p class="history-note">Stays on this computer. Lists tools, dates, sizes and file names. Removing an entry never deletes a file.</p>
        </div>
      </details>
    </div>
  {/if}
  {#if error || loadError}<p class="error" role="alert">{error || loadError}</p>{/if}
  {#if session.length && (loadError || (view && (!view.enabled || !view.available)))}
    <section class="history-session" aria-label="Completed files">
      <h2 class="history-day">This session</h2>
      <ul class="history-list">
        {#each session as result (result.id)}
          <li class="history-entry">
            <div class="history-row">
              <OperationIcon kind="convert" size={32} />
              <span class="history-main"><strong>{result.name}</strong><span class="history-meta">{result.width} × {result.height} · {size(result.bytes)} · separate copy</span></span>
            </div>
            <div class="history-quick"><button onclick={() => act("reveal_result", { id: result.id })} aria-label={`Show ${result.name} in folder`}>Show in folder</button></div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if view && !view.entries.length}
    <div class="history-empty">
      <svg viewBox="0 0 20 20" width="40" height="40" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.4 10a6.6 6.6 0 1 0 1.9-4.7" /><path d="M3.2 3.6v3.2h3.2M10 6.6V10l2.4 1.6" /></svg>
      <h2>{!view.available ? "History isn’t available" : view.enabled ? "Nothing here yet" : "History is off"}</h2>
      <p>{!view.available ? "Filewirl can’t reach the folder where it keeps history on this computer. Your files and tools are not affected." : view.enabled ? "Files you create will be listed here, so you can open them again or repeat the same settings." : "Keep history lists your recent work here so you can open it again or repeat the same settings. It stays on this computer."}</p>
      {#if view.available && !view.enabled}<button class="primary history-enable" onclick={() => configure(true, view!.retention_days)}>Turn on history</button>{/if}
      <ul class="history-keeps" aria-label="What history keeps"><li>Tool, date and file names</li><li>Sizes and results</li><li>Never the files themselves</li></ul>
    </div>
  {:else if view && !visible.length}
    <p class="history-empty-filter" role="status">No history matches these filters. <button class="text-link" onclick={resetFilters}>Show everything</button></p>
  {:else if view}
    <p class="history-count" role="status">{visible.length} {visible.length === 1 ? "entry" : "entries"}{filtered ? ` of ${view.entries.length}` : ""}</p>
    <div class="history-layout" class:has-detail={!!selected}>
      <div class="history-lists">
        {#each groups as group (group.label)}
          <h2 class="history-day">{group.label}</h2>
          <ul class="history-list">
            {#each group.entries as entry (entry.id)}
              {@const first = entry.outputs[0]}
              <li class="history-entry" class:selected={selectedId === entry.id}>
                <button class="history-row" id={`${uid}-row-${entry.id}`} aria-expanded={selectedId === entry.id} aria-controls={`${uid}-detail`} onclick={() => toggle(entry.id)}>
                  <OperationIcon kind={iconFor(entry.operation)} size={32} />
                  <span class="history-main">
                    <strong>{entry.title}{#if entry.failed || entry.cancelled}<span class="history-flag">{entry.cancelled ? "Stopped" : `${entry.failed} failed`}</span>{/if}</strong>
                    <span class="history-meta">
                      {summary(entry)}{#if entry.input_formats.length}{" · "}{entry.input_formats.join(", ").toUpperCase()}{#if entry.output_formats.length}{" → "}{entry.output_formats.join(", ").toUpperCase()}{/if}{/if}
                      · {size(entry.output_bytes)}{#if saving(entry)}{" · "}<em>{saving(entry)}</em>{/if}
                    </span>
                    {#if first}<span class="history-file" class:missing={!first.available}>
                        {first.name}{#if entry.outputs.length > 1}{" and "}{entry.outputs.length - 1} more{/if}{#if !first.available} · moved or deleted{/if}
                      </span>{/if}
                  </span>
                  <time datetime={new Date(entry.at_ms).toISOString()}>{time.format(entry.at_ms)}</time>
                </button>
                <div class="history-quick">
                  {#if first?.available}<button onclick={() => act("history_open", { id: entry.id, index: 0 })} aria-label={`Open ${first.name}`}>Open</button>{/if}
                  <button {disabled} onclick={() => onrepeat(entry)} aria-label={`Use again: ${entry.title}, with the same settings`}>Use again</button>
                </div>
              </li>
            {/each}
          </ul>
        {/each}
      </div>
      {#if selected}
        {@const rows = settingRows(selected.settings)}
        <aside class="history-detail" id={`${uid}-detail`} aria-label={`${selected.title} details`}>
          <div class="history-detail-head">
            <OperationIcon kind={iconFor(selected.operation)} size={40} />
            <div>
              <h2>{selected.title}</h2>
              <p>{full.format(selected.at_ms)}</p>
            </div>
            <button class="history-close" aria-label="Close details" onclick={closeDetail}>
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8" /></svg>
            </button>
          </div>
          <dl class="history-facts">
            <div><dt>Result</dt><dd>{selected.cancelled ? "Stopped early" : selected.failed ? `${selected.failed} of ${selected.files} failed` : "Completed"}</dd></div>
            <div><dt>Input</dt><dd>{selected.files} {selected.files === 1 ? "file" : "files"}{#if selected.input_formats.length}{" · "}{selected.input_formats.join(", ").toUpperCase()}{/if}{#if selected.input_bytes}{" · "}{size(selected.input_bytes)}{/if}</dd></div>
            <div><dt>Output</dt><dd>{selected.outputs.length} {selected.outputs.length === 1 ? "file" : "files"}{#if selected.output_formats.length}{" · "}{selected.output_formats.join(", ").toUpperCase()}{/if}{" · "}{size(selected.output_bytes)}{#if saving(selected)} · <em>{saving(selected)}</em>{/if}</dd></div>
            {#if selected.folder}<div><dt>Saved in</dt><dd>{selected.folder}</dd></div>{/if}
          </dl>
          {#if selected.outputs.length}
            <h3>Results</h3>
            <ul class="history-outputs">
              {#each selected.outputs.slice(0, outputLimit) as output, index}
                <li class:missing={!output.available}>
                  <span class="history-output-name">{output.name}<small>{size(output.bytes)}{#if output.width && output.height}{" · "}{output.width} × {output.height}{/if}{#if !output.available} · moved or deleted{/if}</small></span>
                  {#if output.available}<button onclick={() => act("history_open", { id: selected.id, index })} aria-label={`Open ${output.name}`}>Open</button>{/if}
                  <button onclick={() => act("history_reveal", { id: selected.id, index })} aria-label={`Show ${output.name} in folder`}>Show</button>
                </li>
              {/each}
            </ul>
            {#if selected.outputs.length > outputLimit}<button class="secondary" onclick={() => (outputLimit += 100)}>Show {Math.min(100, selected.outputs.length - outputLimit)} more of {selected.outputs.length}</button>{/if}
          {/if}
          {#if rows.length}
            <h3>Settings used</h3>
            <dl class="history-facts compact">{#each rows as [label, value]}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
          {/if}
          <div class="history-detail-actions">
            <button class="primary" {disabled} onclick={() => onrepeat(selected)}>Use again with these settings</button>
            <button class="danger" onclick={() => remove(selected)}>Remove from history</button>
          </div>
        </aside>
      {/if}
    </div>
  {/if}
</section>

<style>
  .history-stats { list-style: none; margin: 0 0 var(--s-5); padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: var(--s-3); }
  .history-stats li { display: grid; gap: 2px; padding: var(--s-4) var(--s-5); border-radius: var(--r-lg); background: linear-gradient(160deg, color-mix(in srgb, var(--fw-accent) 9%, var(--fw-panel)), var(--fw-panel)); box-shadow: inset 0 0 0 1px var(--hairline), var(--elev-1); }
  .history-stats strong { font-size: var(--t-2xl); font-weight: 680; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; }
  .history-stats span { font-size: var(--t-sm); color: var(--muted); }
  .history {
    padding: 0 var(--s-8) var(--s-10);
  }
  .history-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .history-search {
    position: relative;
    flex: 1 1 260px;
    max-width: 520px;
  }
  .history-search svg {
    position: absolute;
    left: 12px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--muted);
  }
  .history-search input {
    width: 100%;
    padding-left: 36px;
    min-height: 38px;
  }
  .history-filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    align-items: center;
  }
  .history-reset,
  .text-link {
    border: 0;
    background: none;
    color: var(--fw-accent);
    font-weight: 600;
    font-size: var(--t-sm);
    padding: 4px 6px;
  }
  .history-prefs {
    margin-left: auto;
    position: relative;
  }
  .history-prefs summary {
    cursor: pointer;
    list-style: none;
    border-radius: var(--r-sm);
    padding: 8px 12px;
    font-size: var(--t-sm);
    font-weight: 560;
    background: var(--hover);
  }
  .history-prefs summary::-webkit-details-marker {
    display: none;
  }
  .history-prefs-panel {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 20;
    display: grid;
    gap: var(--s-2);
    width: 280px;
    padding: var(--s-3);
    border-radius: var(--r-md);
    background: var(--fw-panel);
    box-shadow: var(--elev-2, 0 8px 24px rgb(0 0 0 / 0.18)), 0 0 0 1px var(--hairline);
  }
  .history-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: var(--t-sm);
  }
  .history-clear {
    border: 0;
    border-radius: var(--r-sm);
    background: var(--hover);
    color: var(--ink);
    min-height: 34px;
    padding: 0 12px;
    font-weight: 560;
  }
  .history-clear.confirm {
    background: color-mix(in srgb, var(--fw-danger) 18%, transparent);
  }
  .history-note {
    margin: 0;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .history-count {
    margin: var(--s-3) 2px 0;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .history-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--s-6);
    align-items: start;
  }
  @media (min-width: 1180px) {
    .history-layout.has-detail {
      grid-template-columns: minmax(0, 1fr) minmax(340px, 420px);
    }
  }
  .history-day {
    margin: var(--s-5) 2px var(--s-2);
    font-size: var(--t-xs);
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .history-list {
    list-style: none;
    margin: 0;
    padding: 0;
    border-radius: var(--r-lg);
    background: var(--fw-panel);
    box-shadow: var(--elev-1);
    overflow: hidden;
  }
  .history-entry {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--s-2);
    padding-right: 14px;
  }
  .history-entry + .history-entry {
    border-top: 1px solid var(--hairline);
  }
  .history-entry.selected {
    background: color-mix(in srgb, var(--fw-accent) 9%, transparent);
  }
  .history-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 4px 14px;
    align-items: start;
    padding: 12px 0 12px 16px;
    border: 0;
    background: none;
    color: inherit;
    text-align: left;
    font: inherit;
    min-width: 0;
    cursor: pointer;
  }
  .history-main {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .history-main strong {
    font-weight: 620;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .history-flag {
    font-size: 10.5px;
    font-weight: 650;
    padding: 1px 7px;
    border-radius: var(--r-pill);
    background: color-mix(in srgb, var(--fw-danger) 16%, transparent);
    color: var(--ink);
  }
  .history-meta,
  .history-file {
    font-size: var(--t-xs);
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .history-meta em,
  .history-facts em {
    font-style: normal;
    color: var(--fw-success);
    font-weight: 600;
  }
  .history-file.missing {
    text-decoration: line-through;
    text-decoration-color: color-mix(in srgb, var(--fw-ink) 30%, transparent);
  }
  time {
    font-size: var(--t-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .history-quick {
    display: flex;
    gap: 4px;
  }
  .history-quick button,
  .history-outputs button {
    border: 0;
    border-radius: var(--r-xs);
    background: var(--hover);
    color: var(--ink);
    font-size: var(--t-xs);
    font-weight: 560;
    min-height: 28px;
    padding: 0 10px;
  }
  .history-quick button:hover:not(:disabled),
  .history-outputs button:hover:not(:disabled) {
    background: var(--press);
  }
  .history-detail {
    position: sticky;
    top: var(--s-4);
    margin-top: var(--s-5);
    padding: var(--s-4);
    border-radius: var(--r-lg);
    background: var(--fw-panel);
    box-shadow: var(--elev-1);
    max-height: calc(100vh - 160px);
    overflow: auto;
  }
  .history-detail-head {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--s-3);
    align-items: center;
  }
  .history-detail-head h2 {
    margin: 0;
    font-size: var(--t-lg);
  }
  .history-detail-head p {
    margin: 2px 0 0;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .history-close {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--muted);
  }
  .history-close:hover {
    background: var(--hover);
  }
  .history-detail h3 {
    margin: var(--s-4) 0 var(--s-2);
    font-size: var(--t-xs);
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .history-facts {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 6px var(--s-3);
    margin: var(--s-4) 0 0;
    font-size: var(--t-sm);
  }
  .history-facts.compact {
    margin-top: 0;
    font-size: var(--t-xs);
  }
  .history-facts div {
    display: contents;
  }
  .history-facts dt {
    color: var(--muted);
  }
  .history-facts dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .history-outputs {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .history-outputs li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 6px;
    align-items: center;
    font-size: var(--t-sm);
  }
  .history-output-name {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .history-output-name small {
    color: var(--muted);
    font-size: var(--t-xs);
  }
  .history-outputs li.missing .history-output-name {
    color: var(--muted);
  }
  .history-detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    margin-top: var(--s-5);
  }
  .history-detail-actions button {
    border: 0;
    border-radius: var(--r-sm);
    min-height: 34px;
    padding: 0 14px;
    font-weight: 600;
    font-size: var(--t-sm);
  }
  .history-detail-actions .primary {
    background: var(--fill);
    color: var(--on-fill);
  }
  .history-detail-actions .danger {
    background: var(--hover);
    color: var(--ink);
  }
  .history-empty {
    display: grid;
    justify-items: center;
    text-align: center;
    gap: 6px;
    padding: 64px 20px;
    color: var(--muted);
  }
  .history-empty h2 {
    margin: 8px 0 0;
    color: var(--ink);
    font-size: var(--t-lg);
  }
  .history-empty p {
    margin: 0;
    max-width: 40ch;
    font-size: var(--t-sm);
  }
  .history-empty-filter {
    color: var(--muted);
    padding: var(--s-6) 2px;
  }
  @media (max-width: 1179px) {
    .history-detail {
      position: static;
      max-height: none;
      margin-top: 0;
      order: -1;
    }
  }
  @media (max-width: 640px) {
    .history {
      padding-inline: 18px;
    }
    .history-prefs {
      margin-left: 0;
    }
    .history-prefs-panel {
      left: 0;
      right: auto;
      width: min(280px, calc(100vw - 36px));
    }
    .history-entry {
      grid-template-columns: minmax(0, 1fr);
      padding: 0 0 10px;
    }
    .history-quick {
      padding-left: 62px;
    }
  }
</style>
