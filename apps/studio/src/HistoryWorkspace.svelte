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
  import { invoke } from "@tauri-apps/api/core";
  import OperationIcon from "./OperationIcon.svelte";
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
    bytes < 1024 ? `${bytes} B` : bytes < 1048576 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1048576).toFixed(1)} MB`;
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
  const visible = $derived(
    (view?.entries ?? []).filter((e) => {
      if (operation !== "all" && e.operation !== operation) return false;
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
      error = String(e);
    }
  }
  async function remove(entry: HistoryEntry) {
    await act("history_remove", { id: entry.id });
    await load();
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
  /** Creating or cutting new files is not a size saving. */
  const unsized = new Set(["combine", "split", "images-pdf", "animation", "icons", "palette"]);
  function saving(entry: HistoryEntry) {
    if (unsized.has(entry.operation)) return "";
    if (!entry.input_bytes || !entry.output_bytes || entry.outputs.length !== entry.files) return "";
    const change = 1 - entry.output_bytes / entry.input_bytes;
    return change > 0.005 ? `${Math.round(change * 100)}% smaller` : "";
  }
</script>

<section class="history" aria-label="History">
  {#if view && view.available}
    <div class="history-controls">
      <div class="history-search">
        <label class="sr-only" for={`${uid}-q`}>Search history</label>
        <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
        <input id={`${uid}-q`} type="search" placeholder="Search by tool, format or file name" bind:value={query} />
      </div>
      {#if operations.length > 1}<ChoiceSelect label="Filter by tool" bind:value={operation} options={[{ value: "all", label: "All tools" }, ...operations]} />{/if}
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
    </div>
    <p class="history-note">History stays on this computer and lists tools, dates, sizes and file names. Removing an entry never deletes a file.</p>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if view && !view.entries.length}
    <div class="history-empty">
      <svg viewBox="0 0 20 20" width="40" height="40" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.4 10a6.6 6.6 0 1 0 1.9-4.7" /><path d="M3.2 3.6v3.2h3.2M10 6.6V10l2.4 1.6" /></svg>
      <h2>{view.enabled ? "Nothing here yet" : "History is off"}</h2>
      <p>{view.enabled ? "Files you create will be listed here, so you can open them again or repeat the same settings." : "Turn on Keep history to list future work here."}</p>
    </div>
  {:else if view && !visible.length}
    <p class="history-empty-filter" role="status">No history matches your search.</p>
  {/if}
  {#each groups as group (group.label)}
    <h2 class="history-day">{group.label}</h2>
    <ul class="history-list">
      {#each group.entries as entry (entry.id)}
        {@const first = entry.outputs[0]}
        <li class="history-entry">
          <OperationIcon kind={iconFor(entry.operation)} size={34} />
          <div class="history-main">
            <strong>{entry.title}</strong>
            <span class="history-meta">
              {summary(entry)}{#if entry.input_formats.length} · {entry.input_formats.join(", ").toUpperCase()} → {entry.output_formats.join(", ").toUpperCase()}{/if}
              · {size(entry.output_bytes)}{#if saving(entry)}{" · "}<em>{saving(entry)}</em>{/if}
            </span>
            {#if first}<span class="history-file" class:missing={!first.available}>
                {first.name}{#if entry.outputs.length > 1} and {entry.outputs.length - 1} more{/if}{#if entry.folder} · in {entry.folder}{/if}{#if !first.available} · moved or deleted{/if}
              </span>{/if}
          </div>
          <time datetime={new Date(entry.at_ms).toISOString()}>{time.format(entry.at_ms)}</time>
          <div class="history-actions-row">
            {#if first?.available}<button onclick={() => act("history_open", { id: entry.id, index: 0 })} aria-label={`Open ${first.name}`}>Open</button>{/if}
            {#if first}<button onclick={() => act("history_reveal", { id: entry.id, index: 0 })} aria-label={`Show ${first.name} in folder`}>Show in folder</button>{/if}
            <button {disabled} onclick={() => onrepeat(entry)} aria-label={`Use ${entry.title} again with the same settings`}>Use again</button>
            <button class="history-remove" onclick={() => remove(entry)} aria-label={`Remove ${entry.title} from history`}>
              <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8m0-8-8 8" /></svg>
            </button>
          </div>
        </li>
      {/each}
    </ul>
  {/each}
</section>

<style>
  .history {
    padding: 0 var(--s-8) var(--s-10);
    max-width: 1040px;
  }
  .history-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .history-search {
    position: relative;
    flex: 1 1 240px;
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
  .history-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: var(--t-sm);
    padding-inline: 6px;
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
    margin: var(--s-3) 2px 0;
    font-size: var(--t-xs);
    color: var(--muted);
  }
  .history-day {
    margin: var(--s-6) 2px var(--s-2);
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
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-template-areas: "icon main time" "icon actions actions";
    gap: 4px 14px;
    align-items: center;
    padding: 14px 16px;
  }
  .history-entry + .history-entry {
    border-top: 1px solid var(--hairline);
  }
  .history-entry > :global(.op-icon) {
    grid-area: icon;
    align-self: start;
  }
  .history-main {
    grid-area: main;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .history-main strong {
    font-weight: 620;
  }
  .history-meta,
  .history-file {
    font-size: var(--t-xs);
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .history-meta em {
    font-style: normal;
    color: var(--fw-success);
    font-weight: 600;
  }
  .history-file.missing {
    text-decoration: line-through;
    text-decoration-color: color-mix(in srgb, var(--fw-ink) 30%, transparent);
  }
  time {
    grid-area: time;
    align-self: start;
    font-size: var(--t-xs);
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .history-actions-row {
    grid-area: actions;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 6px;
  }
  .history-actions-row button {
    border: 0;
    border-radius: var(--r-xs);
    background: var(--hover);
    color: var(--ink);
    font-size: var(--t-xs);
    font-weight: 560;
    min-height: 28px;
    padding: 0 10px;
  }
  .history-actions-row button:hover:not(:disabled) {
    background: var(--press);
  }
  .history-actions-row .history-remove {
    margin-left: auto;
    display: grid;
    place-items: center;
    width: 28px;
    padding: 0;
    background: transparent;
    color: var(--muted);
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
  @media (max-width: 640px) {
    .history {
      padding-inline: 18px;
    }
  }
</style>
