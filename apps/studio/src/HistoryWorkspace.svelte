<script lang="ts" module>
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
  export type HistoryView = { enabled: boolean; retention_days: number; available: boolean; entries: HistoryEntry[] };
</script>

<script lang="ts">
  import { noSaving } from "./savings";
  import { explain } from "./errors";
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import OperationIcon from "./OperationIcon.svelte";
  import { shelfOfId } from "./shelves";
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import toolRegistry from "./toolRegistry.json";
  let {
    version = 0,
    onrepeat,
    disabled = false,
  } = $props<{ version?: number; onrepeat: (entry: HistoryEntry) => void; disabled?: boolean }>();

  let view = $state<HistoryView | null>(null);
  let error = $state("");
  let query = $state("");
  let operation = $state("all");
  let confirmClear = $state(false);
  let category = $state("all");
  let period = $state("all");
  let status = $state("all");
  let selectedId = $state<string | null>(null);
  const uid = $props.id();

  async function load() {
    try {
      view = await invoke<HistoryView>("history_list");
      error = "";
    } catch (e) {
      error = "History is not available in this window.";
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
    const parts = [entry.files > done && done > 0 ? `${plural(entry.files)} → ${plural(done)}` : plural(done || entry.files)];
    if (entry.failed) parts.push(`${entry.failed} failed`);
    if (entry.cancelled) parts.push("stopped early");
    return parts.join(" · ");
  }
  /** Said once for the whole list, and only for tools that are meant to make files smaller. */
  const spared = $derived(visible.reduce((n, e) => n + (saving(e) ? e.input_bytes - e.output_bytes : 0), 0));
  function saving(entry: HistoryEntry) {
    if (noSaving.has(entry.operation)) return "";
    if (!entry.input_bytes || !entry.output_bytes || entry.outputs.length !== entry.files) return "";
    const change = 1 - entry.output_bytes / entry.input_bytes;
    return change > 0.005 ? `${Math.round(change * 100)}% smaller` : "";
  }
</script>

<section class="history" aria-label="History">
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
        {#if filtered}<button class="text-link" onclick={resetFilters}>Reset</button>{/if}
      </div>
      <details class="history-prefs">
        <summary>History settings</summary>
        <div class="history-prefs-panel">
          <label class="history-toggle">
            <input type="checkbox" checked={view.enabled} onchange={(e) => configure(e.currentTarget.checked, view!.retention_days)} />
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
          <p class="history-note">Stays on this computer. Lists tools, dates, sizes and file names. Removing an entry never deletes a file.</p>
        </div>
      </details>
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if view && !view.entries.length}
    <div class="history-empty">
      <h2>{view.enabled ? "Nothing here yet" : "History is off"}</h2>
      <p>{view.enabled ? "Files you create will be listed here, so you can open them again or repeat the same settings." : "Keep history lists your recent work here so you can open it again or repeat the same settings. It stays on this computer."}</p>
      {#if !view.enabled}<button class="primary history-enable" onclick={() => configure(true, view!.retention_days)}>Turn on history</button>{/if}
      <p class="history-note">It keeps the tool, date, sizes and file names, never the files themselves.</p>
    </div>
  {:else if view && !visible.length}
    <p class="history-empty-filter" role="status">No history matches these filters. <button class="text-link" onclick={resetFilters}>Show everything</button></p>
  {:else if view}
    <p class="history-count" role="status">{visible.length} {visible.length === 1 ? "entry" : "entries"}{filtered ? ` of ${view.entries.length}` : ""}{#if spared > 0}, {size(spared)} smaller in total{/if}</p>
    <div class="history-layout" class:has-detail={!!selected}>
      <div class="history-lists">
        {#each groups as group (group.label)}
          <h2 class="history-day">{group.label}</h2>
          <ul class="history-list">
            {#each group.entries as entry (entry.id)}
              {@const first = entry.outputs[0]}
              <li class="history-entry" class:selected={selectedId === entry.id}>
                <button class="history-row" aria-expanded={selectedId === entry.id} aria-controls={`${uid}-detail`} onclick={() => toggle(entry.id)}>
                  <OperationIcon kind={iconFor(entry.operation)} family={shelfOfId(entry.operation)} size={28} />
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
                  <button {disabled} onclick={() => onrepeat(entry)} aria-label={`Use ${entry.title} again with the same settings`}>Use again</button>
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
            <OperationIcon kind={iconFor(selected.operation)} family={shelfOfId(selected.operation)} size={32} />
            <div>
              <h2>{selected.title}</h2>
              <p>{full.format(selected.at_ms)}</p>
            </div>
            <button class="icon-button" aria-label="Close details" onclick={() => (selectedId = null)}>
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8" /></svg>
            </button>
          </div>
          <dl class="history-facts">
            <div><dt>Result</dt><dd>{selected.cancelled ? "Stopped early" : selected.failed ? `${selected.failed} of ${selected.files} failed` : "Completed"}</dd></div>
            <div><dt>Input</dt><dd>{selected.files} {selected.files === 1 ? "file" : "files"}{#if selected.input_formats.length}{" · "}{selected.input_formats.join(", ").toUpperCase()}{/if}{#if selected.input_bytes}{" · "}{size(selected.input_bytes)}{/if}</dd></div>
            <div><dt>Output</dt><dd>{#if selected.outputs.length}{selected.outputs.length} {selected.outputs.length === 1 ? "file" : "files"}{" · "}{/if}{#if selected.output_formats.length}{selected.output_formats.join(", ").toUpperCase()}{" · "}{/if}{size(selected.output_bytes)}{#if saving(selected)} · <em>{saving(selected)}</em>{/if}</dd></div>
            {#if selected.folder}<div><dt>Saved in</dt><dd>{selected.folder}</dd></div>{/if}
          </dl>
          {#if selected.outputs.length}
            <h3>Results</h3>
            <ul class="history-outputs">
              {#each selected.outputs.slice(0, 100) as output, index}
                <li class:missing={!output.available}>
                  <span class="history-output-name">{output.name}<small>{size(output.bytes)}{#if output.width && output.height}{" · "}{output.width} × {output.height}{/if}{#if !output.available} · moved or deleted{/if}</small></span>
                  {#if output.available}<button onclick={() => act("history_open", { id: selected.id, index })} aria-label={`Open ${output.name}`}>Open</button>{/if}
                  <button onclick={() => act("history_reveal", { id: selected.id, index })} aria-label={`Show ${output.name} in folder`}>Show</button>
                </li>
              {/each}
            </ul>
            {#if selected.outputs.length > 100}<p class="history-note">And {selected.outputs.length - 100} more.</p>{/if}
          {/if}
          {#if rows.length}
            <h3>Settings used</h3>
            <dl class="history-facts compact">{#each rows as [label, value]}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
          {/if}
          <div class="history-detail-actions">
            <button class="primary" {disabled} onclick={() => onrepeat(selected)}>Use again with these settings</button>
            <button class="secondary" onclick={() => remove(selected)}>Remove from history</button>
          </div>
        </aside>
      {/if}
    </div>
  {/if}
</section>
