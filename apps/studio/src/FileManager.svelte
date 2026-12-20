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

  const ROW = 60;
  const WINDOW_FROM = 60;
  let picked = $state<string[]>([]);
  let anchor = $state("");
  let scroller = $state<HTMLElement>();
  let top = $state(0);
  let height = $state(360);
  let dragId = $state("");
  let overIndex = $state(-1);
  let announce = $state("");

  const ids = $derived(new Set(items.map((i) => i.id)));
  const chosen = $derived(picked.filter((id) => ids.has(id)));
  const allChosen = $derived(items.length > 0 && chosen.length === items.length);
  const windowed = $derived(items.length > WINDOW_FROM);
  const first = $derived(windowed ? Math.max(0, Math.floor(top / ROW) - 6) : 0);
  const last = $derived(windowed ? Math.min(items.length, Math.ceil((top + height) / ROW) + 6) : items.length);
  const shown = $derived(items.slice(first, last));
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
    requestAnimationFrame(() => (scroller?.querySelector(`[data-id="${CSS.escape(id)}"]`) as HTMLElement | null)?.focus());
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
        <button type="button" class="fm-btn" onclick={() => (picked = [])}>Clear selection</button>
      </div>
    {:else if onadd}
      <button type="button" class="fm-btn" onclick={onadd} disabled={busy}>Add files</button>
    {/if}
  </div>
  {#if note}<p class="fm-note">{note}</p>{/if}
  <div class="fm-scroll" bind:this={scroller} bind:clientHeight={height} onscroll={(e) => (top = e.currentTarget.scrollTop)} role="group" aria-label="Chosen files">
    <ul class="fm-list" style:height={windowed ? `${items.length * ROW}px` : undefined} style:padding-top={windowed ? `${first * ROW}px` : undefined} style:box-sizing="border-box">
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
          style:height={windowed ? `${ROW}px` : undefined}
          aria-current={item.id === activeId ? "true" : undefined}
          tabindex={index === 0 ? 0 : -1}
          draggable={ordered && !busy}
          ondragstart={(e) => { dragId = item.id; e.dataTransfer?.setData("text/plain", item.id); if (e.dataTransfer) e.dataTransfer.effectAllowed = "move"; }}
          ondragover={(e) => { if (dragId) { e.preventDefault(); overIndex = index; } }}
          ondrop={(e) => { e.preventDefault(); drop(index); }}
          ondragend={() => { dragId = ""; overIndex = -1; }}
          onkeydown={(e) => key(e, item, index)}
          animate:flip={{ duration: windowed ? 0 : 200 }}
          in:fly={{ y: windowed ? 0 : 6, duration: windowed ? 0 : 160 }}
        >
          <input class="fm-check" type="checkbox" aria-label={`Select ${item.name}`} checked={chosen.includes(item.id)} onclick={(e) => toggle(item.id, (e as MouseEvent).shiftKey)} disabled={busy} />
          {#if ordered}<span class="fm-no" aria-hidden="true">{index + 1}</span>{/if}
          <button type="button" class="fm-main" onclick={() => onactivate?.(item.id)} title={item.name} aria-label={`Preview ${item.name}`}>
            <span class="fm-tile">{#if item.thumb}<img src={item.thumb} alt="" loading="lazy" />{:else}<b>{item.kind.slice(0, 4)}</b>{/if}</span>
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
  {#if ordered}<p class="fm-hint">Drag rows to reorder, or select one and press Alt + ↑ / ↓.</p>{/if}
</div>

<style>
  .fm { display: grid; gap: 8px; min-width: 0; }
  .fm-bar { display: flex; align-items: center; gap: 12px; min-height: 40px; padding: 4px 8px 4px 12px; border-radius: var(--r-md); background: var(--hover); transition: background var(--t-quick), box-shadow var(--t-quick); }
  .fm-bar.active { background: color-mix(in srgb, var(--fw-accent) 10%, var(--fw-panel)); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--fw-accent) 30%, transparent); }
  .fm-all { display: inline-flex; align-items: center; gap: 8px; font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .fm-warn-count { padding: 2px 10px; border-radius: var(--r-pill); background: color-mix(in srgb, #b45309 14%, transparent); color: #92400e; font-size: var(--t-xs); font-weight: 650; }
  :global([data-theme="dark"]) .fm-warn-count { color: #fbbf24; }
  .fm-spacer { flex: 1; }
  .fm-bulk { display: flex; flex-wrap: wrap; gap: 6px; justify-content: flex-end; }
  .fm-btn { min-height: 30px; padding: 0 12px; border: 1px solid var(--card-border); border-radius: var(--r-sm); background: var(--card); color: var(--fw-ink); font-size: var(--t-xs); font-weight: 600; cursor: pointer; }
  .fm-btn:hover:not(:disabled) { background: var(--press); }
  .fm-btn.danger { color: #b42318; }
  :global([data-theme="dark"]) .fm-btn.danger { color: #f97066; }
  .fm-note, .fm-hint { margin: 0; color: var(--fw-muted); font-size: var(--t-xs); }
  .fm-scroll { max-height: min(46vh, 440px); overflow: auto; border: 1px solid var(--card-border); border-radius: var(--r-md); background: var(--card); overscroll-behavior: contain; }
  .fm-list { margin: 0; padding: 0; list-style: none; }
  .fm-row { display: flex; align-items: center; gap: 10px; min-height: 56px; padding: 6px 10px; border-bottom: 1px solid color-mix(in srgb, var(--card-border) 70%, transparent); box-sizing: border-box; transition: background var(--t-quick), box-shadow var(--t-quick), opacity var(--t-quick); outline-offset: -2px; }
  .fm-row:last-child { border-bottom: 0; }
  .fm-row:hover { background: var(--hover); }
  .fm-row.chosen { background: color-mix(in srgb, var(--fw-accent) 9%, transparent); }
  .fm-row.current { box-shadow: inset 3px 0 0 var(--fw-accent); }
  .fm-row.dragging { opacity: .45; }
  .fm-row.over { box-shadow: inset 0 2px 0 var(--fw-accent); }
  .fm-row[draggable="true"] { cursor: grab; }
  .fm-no { flex: none; width: 22px; color: var(--fw-muted); font-size: var(--t-xs); font-variant-numeric: tabular-nums; text-align: center; }
  .fm-main { flex: 1 1 auto; display: flex; align-items: center; gap: 12px; min-width: 0; padding: 0; border: 0; background: none; color: inherit; text-align: left; cursor: pointer; }
  .fm-tile { display: grid; place-items: center; flex: none; width: 40px; height: 40px; overflow: hidden; border-radius: var(--r-sm); background: color-mix(in srgb, var(--fw-accent) 10%, var(--fw-panel)); box-shadow: inset 0 0 0 1px var(--card-border); color: var(--accent-ink); font-size: 10px; letter-spacing: .04em; }
  .fm-tile img { width: 100%; height: 100%; object-fit: cover; }
  .fm-text { display: grid; min-width: 0; }
  .fm-text strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-sm); font-weight: 600; }
  .fm-text small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fw-muted); font-size: var(--t-xs); }
  .fm-row.bad .fm-text small { color: #b45309; }
  :global([data-theme="dark"]) .fm-row.bad .fm-text small { color: #fbbf24; }
  .fm-status { flex: none; padding: 2px 10px; border-radius: var(--r-pill); background: var(--hover); font-size: var(--t-xs); font-weight: 650; }
  .fm-status[data-status="done"] { background: color-mix(in srgb, #15803d 16%, transparent); color: #166534; }
  .fm-status[data-status="failed"] { background: color-mix(in srgb, #b42318 14%, transparent); color: #b42318; }
  :global([data-theme="dark"]) .fm-status[data-status="done"] { color: #4ade80; }
  :global([data-theme="dark"]) .fm-status[data-status="failed"] { color: #f97066; }
  .fm-actions { display: flex; gap: 2px; flex: none; opacity: .0; transition: opacity var(--t-quick); }
  .fm-row:hover .fm-actions, .fm-row:focus-within .fm-actions, .fm-row.chosen .fm-actions { opacity: 1; }
  .fm-actions button { display: grid; place-items: center; width: 30px; height: 30px; border: 0; border-radius: var(--r-sm); background: none; color: var(--fw-muted); cursor: pointer; }
  .fm-actions button:hover:not(:disabled) { background: var(--press); color: var(--fw-ink); }
  .fm-actions button:disabled { opacity: .35; cursor: default; }
  @media (hover: none) { .fm-actions { opacity: 1; } }
  @media (max-width: 560px) { .fm-no { display: none; } .fm-bulk .fm-btn { flex: 1 1 auto; } }
</style>
