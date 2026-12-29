<!--
  The shared file manager. Every workspace that holds a list of files uses this one component:
  select (single, range, all), reorder (drag or keyboard), replace, remove, bulk actions,
  per-file status and warnings. Long lists are windowed so hundreds of files stay smooth.
-->
<script module lang="ts">
  export type ManagerItem = {
    id: string;
    name: string;
    kind: string;
    meta: string;
    thumb?: string;
    warning?: string;
    status?: "ready" | "working" | "done" | "failed";
  };
</script>

<script lang="ts">
  import { flip } from "svelte/animate";
  import { isMac } from "./interfaceScale";
  import { fly } from "svelte/transition";


  let {
    items,
    activeId = "",
    ordered = false,
    busy = false,
    canReplace = false,
    note = "",
    onactivate,
    onmove,
    onremove,
    onreplace,
    onadd,
  }: {
    items: ManagerItem[];
    activeId?: string;
    ordered?: boolean;
    busy?: boolean;
    canReplace?: boolean;
    note?: string;
    onactivate?: (id: string) => void;
    onmove: (id: string, to: number) => void;
    onremove: (ids: string[]) => void;
    onreplace?: (id: string) => void;
    onadd?: () => void;
  } = $props();

  /** A 60 px row and the 6 px gap under it. */
  const ROW = 66;
  const WINDOW_FROM = 60;
  let picked = $state<string[]>([]);
  let anchor = $state("");
  let scroller = $state<HTMLElement>();
  let top = $state(0);
  let height = $state(360);
  let dragId = $state("");
  let overIndex = $state(-1);
  let announce = $state("");
  let view = $state<"grid" | "list">("grid");
  const calm = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  const ids = $derived(new Set(items.map((i) => i.id)));
  const chosen = $derived(picked.filter((id) => ids.has(id)));
  const allChosen = $derived(items.length > 0 && chosen.length === items.length);
  const windowed = $derived(items.length > WINDOW_FROM);
  const mode = $derived(windowed ? "list" : view);
  const first = $derived(windowed ? Math.max(0, Math.floor(top / ROW) - 6) : 0);
  const last = $derived(windowed ? Math.min(items.length, Math.ceil((top + height) / ROW) + 6) : items.length);
  const shown = $derived(items.slice(first, last));
  /** The row Tab enters: the first, or the first in view once a long list has scrolled. */
  const tabRow = $derived(windowed ? Math.min(items.length - 1, Math.ceil(top / ROW)) : 0);
  const warnings = $derived(items.filter((i) => i.warning).length);

  function toggle(id: string, shift: boolean) {
    if (shift && anchor && ids.has(anchor)) {
      const a = items.findIndex((i) => i.id === anchor);
      const b = items.findIndex((i) => i.id === id);
      const [from, to] = a < b ? [a, b] : [b, a];
      picked = [...new Set([...chosen, ...items.slice(from, to + 1).map((i) => i.id)])];
    } else {
      picked = chosen.includes(id) ? chosen.filter((p) => p !== id) : [...chosen, id];
    }
    anchor = id;
  }
  function selectAll() { picked = allChosen ? [] : items.map((i) => i.id); }
  function removeChosen() {
    const gone = chosen;
    picked = [];
    onremove(gone);
    announce = `${gone.length} ${gone.length === 1 ? "file" : "files"} removed from this task. The originals are untouched.`;
  }
  function moveChosen(edge: "top" | "bottom") {
    // Bulk reorder: send the chosen files to the start or end, keeping their order.
    const set = new Set(chosen);
    const rest = items.filter((i) => !set.has(i.id));
    const mine = items.filter((i) => set.has(i.id));
    const next = edge === "top" ? [...mine, ...rest] : [...rest, ...mine];
    next.forEach((item, index) => { if (items[index]?.id !== item.id) onmove(item.id, index); });
  }
  function key(e: KeyboardEvent, item: ManagerItem, index: number) {
    if ((e.target as HTMLElement).closest("button, input, summary")) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const by = e.key === "ArrowDown" ? 1 : -1;
      if (e.altKey && ordered && !busy) {
        e.preventDefault();
        const to = index + by;
        if (to >= 0 && to < items.length) { onmove(item.id, to); announce = `${item.name} moved to position ${to + 1}.`; queueMicrotask(() => focusRow(item.id)); }
      } else {
        e.preventDefault();
        const next = items[index + by];
        if (next) focusRow(next.id);
      }
    } else if (e.key === " ") { e.preventDefault(); toggle(item.id, e.shiftKey); }
    else if (e.key === "Enter") { e.preventDefault(); onactivate?.(item.id); }
    else if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); if (!busy) onremove(chosen.includes(item.id) ? chosen : [item.id]); }
    else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a") { e.preventDefault(); picked = items.map((i) => i.id); }
  }
  function focusRow(id: string) {
    const index = items.findIndex((i) => i.id === id);
    if (windowed && scroller) {
      if (index * ROW < scroller.scrollTop) scroller.scrollTop = index * ROW;
      else if ((index + 1) * ROW > scroller.scrollTop + height) scroller.scrollTop = (index + 1) * ROW - height;
    }
    requestAnimationFrame(() => (scroller?.querySelector(`[data-id="${CSS.escape(id)}"]`) as HTMLElement | null)?.focus({ preventScroll: windowed }));
  }
  function drop(index: number) {
    if (dragId && index >= 0) onmove(dragId, index);
    dragId = "";
    overIndex = -1;
  }
</script>

<div class="fm" role="group" aria-label="File manager">
  <div class="fm-bar" class:active={chosen.length > 0}>
    <label class="fm-all"><input type="checkbox" checked={allChosen} indeterminate={chosen.length > 0 && !allChosen} onchange={selectAll} disabled={busy} /><span>{chosen.length ? `${chosen.length} selected` : "Select all"}</span></label>
    {#if warnings}<span class="fm-warn-count" title="Files that need attention">{warnings} need{warnings === 1 ? "s" : ""} attention</span>{/if}
    <span class="fm-spacer"></span>
    {#if chosen.length}
      <div class="fm-bulk" transition:fly={{ x: 8, duration: 140 }}>
        {#if ordered && chosen.length < items.length}
          <button type="button" class="fm-btn" onclick={() => moveChosen("top")} disabled={busy}>Move to start</button>
          <button type="button" class="fm-btn" onclick={() => moveChosen("bottom")} disabled={busy}>Move to end</button>
        {/if}
        <button type="button" class="fm-btn danger" onclick={removeChosen} disabled={busy}>Remove from task</button>
        <button type="button" class="fm-btn ghost" onclick={() => (picked = [])}>Clear selection</button>
      </div>
    {:else}
      {#if !windowed}
        <div class="fm-view" role="group" aria-label="Layout">
          <button type="button" aria-pressed={view === "grid"} aria-label="Grid" title="Grid" onclick={() => (view = "grid")}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="2" width="5" height="5" rx="1.2"/><rect x="9" y="2" width="5" height="5" rx="1.2"/><rect x="2" y="9" width="5" height="5" rx="1.2"/><rect x="9" y="9" width="5" height="5" rx="1.2"/></svg></button>
          <button type="button" aria-pressed={view === "list"} aria-label="List" title="List" onclick={() => (view = "list")}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M2.5 4h11M2.5 8h11M2.5 12h11"/></svg></button>
        </div>
      {/if}
      {#if onadd}<button type="button" class="fm-btn" onclick={onadd} disabled={busy}>+ Add files</button>{/if}
    {/if}
  </div>
  <div class="fm-scroll" bind:this={scroller} bind:clientHeight={height} onscroll={(e) => (top = e.currentTarget.scrollTop)} role="group" aria-label="Chosen files">
    <ul class="fm-list" class:grid={mode === "grid"} style:height={windowed ? `${items.length * ROW}px` : undefined} style:padding-top={windowed ? `${first * ROW}px` : undefined} style:box-sizing="border-box">
      {#each shown as item, k (item.id)}
        {@const index = first + k}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex: a row is a keyboard-navigable item: arrows move, space selects, alt+arrows reorder -->
        <li
          class="fm-row"
          class:chosen={chosen.includes(item.id)}
          class:current={item.id === activeId}
          class:dragging={dragId === item.id}
          class:over={overIndex === index && dragId !== item.id}
          class:bad={!!item.warning || item.status === "failed"}
          data-id={item.id}
          style:height={windowed ? `${ROW - 6}px` : undefined}
          aria-current={item.id === activeId ? "true" : undefined}
          tabindex={index === tabRow ? 0 : -1}
          draggable={ordered && !busy}
          ondragstart={(e) => { dragId = item.id; e.dataTransfer?.setData("text/plain", item.id); if (e.dataTransfer) e.dataTransfer.effectAllowed = "move"; }}
          ondragover={(e) => { if (dragId) { e.preventDefault(); overIndex = index; } }}
          ondrop={(e) => { e.preventDefault(); drop(index); }}
          ondragend={() => { dragId = ""; overIndex = -1; }}
          onkeydown={(e) => key(e, item, index)}
          animate:flip={{ duration: windowed || calm ? 0 : 200 }}
          in:fly={{ y: windowed || calm ? 0 : 6, duration: windowed || calm ? 0 : 160 }}
        >
          <input class="fm-check" type="checkbox" aria-label={`Select ${item.name}`} checked={chosen.includes(item.id)} onclick={(e) => toggle(item.id, (e as MouseEvent).shiftKey)} disabled={busy} />
          {#if ordered}<span class="fm-no" aria-hidden="true">{index + 1}</span>{/if}
          <button type="button" class="fm-main" onclick={() => onactivate?.(item.id)} title={item.name} aria-label={`Preview ${item.name}${item.warning ? `. ${item.warning}` : ""}`}>
            <span class="fm-tile" aria-hidden="true">{#if item.thumb}<img src={item.thumb} alt="" loading="lazy" />{:else}<b>{item.kind.slice(0, 4)}</b>{/if}</span>
            <span class="fm-text"><strong>{item.name}</strong><small>{item.warning ?? item.meta}</small></span>
          </button>
          {#if item.status && item.status !== "ready"}<span class="fm-status" data-status={item.status}>{item.status === "working" ? "Working…" : item.status === "done" ? "Done" : "Failed"}</span>{/if}
          <span class="fm-actions">
            {#if ordered}
              <button type="button" aria-label={`Move ${item.name} earlier`} title="Move earlier" disabled={busy || index === 0} onclick={() => onmove(item.id, index - 1)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 10l4-4 4 4"/></svg></button>
              <button type="button" aria-label={`Move ${item.name} later`} title="Move later" disabled={busy || index === items.length - 1} onclick={() => onmove(item.id, index + 1)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 6l4 4 4-4"/></svg></button>
            {/if}
            {#if canReplace && onreplace}<button type="button" aria-label={`Replace ${item.name}`} title="Replace with another file" disabled={busy} onclick={() => onreplace?.(item.id)}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h9l-2.5-2.5M13 10H4l2.5 2.5"/></svg></button>{/if}
            <button type="button" aria-label={`Remove ${item.name}`} title="Remove from this task" disabled={busy} onclick={() => onremove([item.id])}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>
          </span>
        </li>
      {/each}
    </ul>
  </div>
  <p class="sr-only" role="status" aria-live="polite">{announce}</p>
  {#if note || ordered}<div class="fm-foot">
    {#if note}<p class="fm-note">{note}</p>{/if}
    {#if ordered}<p class="fm-hint">Drag files to reorder, or select one and press {isMac ? "⌥" : "Alt"} + ↑ / ↓.</p>{/if}
  </div>{/if}
</div>

<style>
  .fm { display: grid; gap: var(--s-3); min-width: 0; }
  .fm-bar { display: flex; align-items: center; gap: var(--s-3); min-height: 44px; padding: 4px 6px 4px var(--s-3); border-radius: var(--r-md); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); transition: background var(--dur-toggle) var(--ease), box-shadow var(--dur-toggle) var(--ease); }
  .fm-bar.active { background: color-mix(in srgb, var(--fw-accent) 10%, var(--fw-panel)); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--fw-accent) 36%, transparent); }
  .fm-all { display: inline-flex; align-items: center; gap: var(--s-2); font-size: var(--t-sm); font-weight: 620; cursor: pointer; }
  .fm-warn-count { padding: 2px 10px; border-radius: var(--r-pill); background: color-mix(in srgb, var(--fw-warning) 16%, transparent); color: color-mix(in srgb, var(--fw-warning) 55%, var(--fw-ink)); font-size: var(--t-xs); font-weight: 650; }
  .fm-spacer { flex: 1; }
  .fm-bulk { display: flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; }
  .fm-btn { min-height: 32px; padding: 0 var(--s-3); border: 0; border-radius: var(--r-sm); background: transparent; box-shadow: inset 0 0 0 1px var(--hairline-strong); color: var(--fw-ink); font-size: var(--t-xs); font-weight: 620; cursor: pointer; transition: background var(--dur-hover) var(--ease); }
  .fm-btn:hover:not(:disabled) { background: var(--hover); }
  .fm-btn.danger { color: var(--fw-danger); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--fw-danger) 40%, transparent); }
  .fm-btn.ghost { box-shadow: none; color: var(--fw-muted); }
  .fm-view { display: inline-flex; padding: 2px; border-radius: var(--r-sm); background: var(--fw-sunken); }
  .fm-view button { display: grid; place-items: center; width: 30px; height: 28px; border: 0; border-radius: 6px; background: transparent; color: var(--fw-muted); cursor: pointer; transition: background var(--dur-hover) var(--ease), color var(--dur-hover) var(--ease); }
  .fm-view button[aria-pressed="true"] { background: var(--fw-panel); color: var(--fw-accent); box-shadow: 0 1px 2px rgb(0 0 0 / .16); }
  .fm-foot { display: flex; flex-wrap: wrap; gap: 2px var(--s-4); }
  .fm-note, .fm-hint { margin: 0; color: var(--fw-muted); font-size: var(--t-xs); }
  .fm-scroll { max-height: min(46vh, 440px); overflow: auto; overscroll-behavior: contain; margin: 0 calc(var(--s-1) * -1); padding: var(--s-1); }
  .fm-list { margin: 0; padding: 0; list-style: none; display: grid; gap: 6px; align-content: start; grid-auto-rows: max-content; }
  .fm-list.grid { grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: var(--s-3); }

  /* Row (list) */
  .fm-row { position: relative; display: flex; align-items: center; gap: var(--s-3); min-height: 60px; padding: 6px var(--s-3); border-radius: var(--r-md); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); box-sizing: border-box; transition: background var(--dur-hover) var(--ease), box-shadow var(--dur-hover) var(--ease), transform var(--dur-toggle) var(--ease), opacity var(--dur-toggle); }
  .fm-row:hover { box-shadow: inset 0 0 0 1px var(--hairline-strong); }
  .fm-row.chosen { background: color-mix(in srgb, var(--fw-accent) 8%, var(--fw-panel)); box-shadow: inset 0 0 0 1.5px var(--fw-accent); }
  .fm-row.current:not(.chosen) { box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--fw-accent) 55%, transparent); }
  .fm-row.dragging { opacity: .4; transform: scale(.98); }
  .fm-row.over { box-shadow: inset 0 3px 0 var(--fw-accent), inset 0 0 0 1px var(--hairline-strong); }
  .fm-row[draggable="true"] { cursor: grab; }
  .fm-no { flex: none; width: 22px; color: var(--fw-muted); font-size: var(--t-xs); font-weight: 650; font-variant-numeric: tabular-nums; text-align: center; }
  .fm-main { flex: 1 1 auto; display: flex; align-items: center; gap: var(--s-3); min-width: 0; padding: 0; border: 0; background: none; color: inherit; text-align: left; cursor: pointer; }
  .fm-tile { display: grid; place-items: center; flex: none; width: 44px; height: 44px; overflow: hidden; border-radius: var(--r-sm); background: color-mix(in srgb, var(--fw-accent) 10%, var(--fw-panel)); color: color-mix(in srgb, var(--fw-accent) 55%, var(--fw-ink)); font-size: 10px; box-shadow: inset 0 0 0 1px var(--hairline); }
  .fm-tile img { width: 100%; height: 100%; object-fit: cover; }
  .fm-text { display: grid; min-width: 0; gap: 1px; }
  .fm-text strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-sm); font-weight: 620; }
  .fm-text small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fw-muted); font-size: var(--t-xs); font-variant-numeric: tabular-nums; }
  .fm-row.bad .fm-text small { color: var(--fw-warning); }
  .fm-status { flex: none; padding: 2px 10px; border-radius: var(--r-pill); background: var(--hover); font-size: var(--t-xs); font-weight: 650; }
  .fm-status[data-status="done"] { background: color-mix(in srgb, var(--fw-success) 16%, transparent); color: color-mix(in srgb, var(--fw-success) 55%, var(--fw-ink)); }
  .fm-status[data-status="failed"] { background: color-mix(in srgb, var(--fw-danger) 14%, transparent); color: color-mix(in srgb, var(--fw-danger) 55%, var(--fw-ink)); }
  .fm-status[data-status="working"] { background: var(--accent-wash, var(--hover)); color: color-mix(in srgb, var(--fw-accent) 55%, var(--fw-ink)); }
  .fm-actions { display: flex; gap: 2px; flex: none; opacity: 0; transition: opacity var(--dur-hover); }
  .fm-row:hover .fm-actions, .fm-row:focus-within .fm-actions, .fm-row.chosen .fm-actions { opacity: 1; }
  .fm-actions button { display: grid; place-items: center; width: 30px; height: 30px; border: 0; border-radius: var(--r-sm); background: none; color: var(--fw-muted); cursor: pointer; }
  .fm-actions button:hover:not(:disabled) { background: var(--press); color: var(--fw-ink); }
  .fm-actions button:disabled { opacity: .35; cursor: default; }

  /* Card (grid) */
  .grid .fm-row { flex-direction: column; align-items: stretch; gap: 0; padding: 0; min-height: 0; overflow: hidden; }
  .grid .fm-row:hover { transform: translateY(-2px); box-shadow: inset 0 0 0 1px var(--hairline-strong), 0 10px 22px -14px rgb(0 0 0 / .45); }
  .grid .fm-main { flex-direction: column; align-items: stretch; gap: 0; }
  .grid .fm-tile { width: 100%; height: auto; aspect-ratio: 3 / 2; border-radius: 0; font-size: 14px; font-weight: 700; background-color: color-mix(in srgb, var(--fw-accent) 5%, var(--fw-raised)); }
  /* A file without a picture needs only room for its type, so its name stays in view. */
  .grid .fm-tile:not(:has(img)) { aspect-ratio: auto; height: 100%; min-height: 72px; flex: 1 1 72px; }
  .grid .fm-text { padding: var(--s-2) var(--s-3) var(--s-3); }
  .grid .fm-check { position: absolute; top: 8px; left: 8px; z-index: 2; width: 18px; height: 18px; opacity: 0; transition: opacity var(--dur-hover); }
  .grid .fm-row:hover .fm-check, .grid .fm-row:focus-within .fm-check, .grid .fm-row.chosen .fm-check { opacity: 1; }
  .grid .fm-no { position: absolute; top: 8px; right: 8px; z-index: 2; width: 24px; height: 24px; display: grid; place-items: center; border-radius: 50%; background: rgb(10 12 30 / .62); color: #fff; backdrop-filter: blur(6px); }
  .grid .fm-status { position: absolute; left: 8px; bottom: 58px; }
  .grid .fm-actions { position: absolute; right: 6px; bottom: 6px; padding: 2px; border-radius: var(--r-sm); background: var(--fw-panel); box-shadow: var(--elev-1); }
  .grid .fm-row:not(:hover):not(:focus-within) .fm-actions { opacity: 0; }
  @media (hover: none) { .fm-actions, .grid .fm-check { opacity: 1; } }
  @media (max-width: 560px) { .fm-no { display: none; } .fm-bulk .fm-btn { flex: 1 1 auto; } .fm-list.grid { grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); } }
  @media (prefers-reduced-motion: reduce) { .grid .fm-row:hover { transform: none; } }
</style>
