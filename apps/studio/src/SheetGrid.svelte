<!--
  A table of any length. Only the rows on screen exist in the page; the others
  are read from the file in chunks as they are scrolled to. Cells can be
  selected, copied and added up, searched through the whole sheet and, where
  the tool allows it, changed.
-->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { CHUNK, MOST_COLUMNS, type TablePreview, type TableView, asTsv, columnLetter, figure, numberIn, widthsFor } from "./sheetGrid";

  let {
    first,
    load,
    header,
    editable = false,
    edits = $bindable({}),
    onedit,
    busy = false,
  }: {
    /** The sheet's first rows, already read. */
    first: TablePreview;
    load: (view: TableView) => Promise<TablePreview>;
    /** The first row names the columns. */
    header: boolean;
    editable?: boolean;
    /** Changed cells, keyed "row:column", both from 1. */
    edits?: Record<string, string>;
    onedit?: () => void;
    busy?: boolean;
  } = $props();

  const ROW = 32;
  /** Browsers stop laying out boxes somewhere past this height. */
  const MOST_ROWS = 900_000;
  let chunks = $state.raw<Record<number, string[][]>>({});
  let scroller = $state<HTMLDivElement>();
  let top = $state(0);
  let tall = $state(400);
  let problem = $state("");
  let active = $state<[number, number]>([0, 0]);
  let anchor = $state<[number, number]>([0, 0]);
  let editing = $state(false);
  let draft = $state("");
  let chosenColumn = $state(-1);
  let facts = $state<TablePreview["column"]>(null);
  let find = $state("");
  let found = $state.raw<{ text: string; cells: [number, number][]; count: number } | null>(null);
  let at = $state(-1);
  let searching = $state(false);
  let copied = $state("");

  const total = $derived(Math.min(first.total_rows, MOST_ROWS));
  const columns = $derived(Math.min(first.total_columns, MOST_COLUMNS));
  const widths = $derived(widthsFor(first.rows, columns));
  const fixed = $derived(header && total > 0 ? 1 : 0);
  // The heading row stays in place, so scrolling covers only the rows below it.
  const from = $derived(Math.max(fixed, fixed + Math.floor(top / ROW) - 6));
  const to = $derived(Math.min(total, fixed + Math.ceil((top + tall) / ROW) + 6));
  const visible = $derived(Array.from({ length: Math.max(0, to - from) }, (_, i) => from + i));

  // Another file, sheet or way of reading starts over.
  $effect(() => {
    void first;
    untrack(() => {
      chunks = { 0: first.rows };
      facts = null;
      found = null;
      at = -1;
      problem = "";
      chosenColumn = -1;
      editing = false;
      if (active[0] >= first.total_rows || active[1] >= columns) { active = [0, 0]; anchor = [0, 0]; }
      if (find.trim()) void search();
    });
  });

  const waiting = new Set<number>();
  async function fetchChunk(n: number) {
    if (waiting.has(n)) return;
    waiting.add(n);
    const owner = first;
    try {
      const reply = await load({ first_row: n * CHUNK, max_rows: CHUNK, max_columns: MOST_COLUMNS });
      if (owner !== first) return;
      // Far-off rows are let go so a long table never fills the memory.
      const near = Object.entries(chunks).filter(([k]) => Number(k) === 0 || Math.abs(Number(k) - n) < 12);
      chunks = { ...Object.fromEntries(near), [n]: reply.rows };
      problem = "";
    } catch (e) {
      if (owner === first) problem = String(e);
    } finally {
      waiting.delete(n);
    }
  }
  /** The first chunk may hold fewer rows than a full one. */
  const has = (r: number) => {
    const rows = chunks[Math.floor(r / CHUNK)];
    return !!rows && r % CHUNK < rows.length;
  };
  $effect(() => {
    const missing = [...new Set([from, to - 1].filter((r) => r >= 0 && r < total && !has(r)).map((r) => Math.floor(r / CHUNK)))];
    if (!missing.length) return;
    const timer = setTimeout(() => missing.forEach((n) => void fetchChunk(n)), 60);
    return () => clearTimeout(timer);
  });

  const original = (r: number, c: number) => chunks[Math.floor(r / CHUNK)]?.[r % CHUNK]?.[c] ?? "";
  const key = (r: number, c: number) => `${r + 1}:${c + 1}`;
  const value = (r: number, c: number) => (editable && key(r, c) in edits ? edits[key(r, c)] : original(r, c));

  const box = $derived({
    top: Math.min(active[0], anchor[0]), bottom: Math.max(active[0], anchor[0]),
    left: Math.min(active[1], anchor[1]), right: Math.max(active[1], anchor[1]),
  });
  const inBox = (r: number, c: number) => r >= box.top && r <= box.bottom && c >= box.left && c <= box.right;
  const several = $derived(box.top !== box.bottom || box.left !== box.right);

  /** Figures for the cells selected, or for the whole column. */
  const summary = $derived.by(() => {
    if (chosenColumn >= 0) {
      if (!facts) return "Adding up the column…";
      const parts = [`${figure(facts.filled)} filled`, ...(facts.empty ? [`${figure(facts.empty)} empty`] : []), `${figure(facts.distinct)} different`];
      if (facts.numbers) parts.push(`Sum ${figure(facts.sum)}`, `Average ${figure(facts.sum / facts.numbers)}`, `Lowest ${figure(facts.least ?? 0)}`, `Highest ${figure(facts.greatest ?? 0)}`);
      return `Column ${columnLetter(chosenColumn)} · ${parts.join(" · ")}`;
    }
    if (!several) return "";
    const cells = (box.bottom - box.top + 1) * (box.right - box.left + 1);
    let sum = 0, numbers = 0, filled = 0, known = true;
    if (cells <= 100_000)
      for (let r = box.top; r <= box.bottom; r++) {
        if (!has(r)) { known = false; break; }
        for (let c = box.left; c <= box.right; c++) {
          const text = value(r, c), n = numberIn(text);
          if (text.trim()) filled++;
          if (n !== null) { sum += n; numbers++; }
        }
      }
    if (cells > 100_000 || !known) return `${figure(cells)} cells`;
    return [`${figure(cells)} cells`, `${figure(filled)} filled`, ...(numbers ? [`Sum ${figure(sum)}`, `Average ${figure(sum / numbers)}`] : [])].join(" · ");
  });

  function reveal(r: number, c: number) {
    if (!scroller) return;
    if (r >= fixed) {
      const y = (r - fixed) * ROW, room = scroller.clientHeight - headHeight();
      if (y < scroller.scrollTop) scroller.scrollTop = y;
      else if (y + ROW > scroller.scrollTop + room) scroller.scrollTop = y + ROW - room;
    }
    const x = widths.slice(0, c).reduce((a, b) => a + b, 0), wide = scroller.clientWidth - 52;
    if (x < scroller.scrollLeft) scroller.scrollLeft = x;
    else if (x + widths[c] > scroller.scrollLeft + wide) scroller.scrollLeft = x + widths[c] - wide;
    top = scroller.scrollTop;
  }
  const headHeight = () => scroller?.querySelector("thead")?.clientHeight ?? ROW;
  async function go(r: number, c: number, extend = false, focus = true) {
    active = [Math.max(0, Math.min(total - 1, r)), Math.max(0, Math.min(columns - 1, c))];
    if (!extend) anchor = active;
    chosenColumn = -1;
    copied = "";
    reveal(...active);
    if (!focus) return;
    await tick();
    scroller?.querySelector<HTMLElement>(`[data-cell="${active[0]}:${active[1]}"]`)?.focus({ preventScroll: true });
  }
  async function chooseColumn(c: number) {
    active = [0, c];
    anchor = [0, c];
    chosenColumn = c;
    facts = null;
    const owner = first;
    try {
      const reply = await load({ first_row: 0, max_rows: 1, max_columns: 1, column: c, header });
      if (owner === first && chosenColumn === c) facts = reply.column ?? null;
    } catch (e) {
      if (owner === first) { problem = String(e); chosenColumn = -1; }
    }
  }

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  function typed() {
    clearTimeout(searchTimer);
    if (!find.trim()) { found = null; at = -1; return; }
    searchTimer = setTimeout(() => void search(true), 250);
  }
  async function search(jump = false) {
    const text = find.trim(), owner = first;
    if (!text) return;
    searching = true;
    try {
      const reply = await load({ first_row: 0, max_rows: 1, max_columns: 1, find: text });
      if (owner !== first || text !== find.trim()) return;
      found = { text: text.toLowerCase(), cells: (reply.matches ?? []).filter(([r, c]) => r < total && c < columns), count: reply.match_count ?? 0 };
      at = -1;
      if (jump) step(1);
    } catch (e) {
      if (owner === first) problem = String(e);
    } finally {
      searching = false;
    }
  }
  function step(by: number) {
    if (!found?.cells.length) return;
    at = at < 0 ? (by > 0 ? 0 : found.cells.length - 1) : (at + by + found.cells.length) % found.cells.length;
    void go(...found.cells[at], false, false);
  }

  function begin(text?: string) {
    if (!editable || busy || !has(active[0])) return;
    draft = text ?? value(...active);
    anchor = active;
    editing = true;
  }
  function commit(move = 0) {
    if (!editing) return;
    editing = false;
    const [r, c] = active;
    if (draft === original(r, c)) { const { [key(r, c)]: _, ...rest } = edits; edits = rest; }
    else { edits = { ...edits, [key(r, c)]: draft }; onedit?.(); }
    void go(r + move, c);
  }
  async function copy() {
    const rows: string[][] = [];
    if (chosenColumn >= 0 || (box.bottom - box.top + 1) * (box.right - box.left + 1) > 100_000) { copied = "Select up to 100,000 cells to copy."; return; }
    for (let r = box.top; r <= box.bottom; r++) {
      if (!has(r)) { copied = "Scroll through the rows first, so they are loaded."; return; }
      rows.push(Array.from({ length: box.right - box.left + 1 }, (_, i) => value(r, box.left + i)));
    }
    try {
      await navigator.clipboard.writeText(several ? asTsv(rows) : rows[0][0]);
      copied = several ? "Cells copied." : "Cell copied.";
    } catch { copied = "The cells couldn't be copied."; }
  }
  function keys(e: KeyboardEvent) {
    if (editing) return;
    const [r, c] = active, page = Math.max(1, Math.floor(tall / ROW) - 2), mod = e.metaKey || e.ctrlKey;
    const moves: Record<string, [number, number]> = {
      ArrowUp: [mod ? 0 : r - 1, c], ArrowDown: [mod ? total - 1 : r + 1, c], ArrowLeft: [r, mod ? 0 : c - 1], ArrowRight: [r, mod ? columns - 1 : c + 1],
      PageUp: [r - page, c], PageDown: [r + page, c], Home: [mod ? 0 : r, 0], End: [mod ? total - 1 : r, columns - 1],
    };
    if (e.key in moves && !e.altKey) { e.preventDefault(); void go(...moves[e.key], e.shiftKey); }
    else if (mod && e.key.toLowerCase() === "c") { e.preventDefault(); void copy(); }
    else if (e.key === "Enter" || e.key === "F2") { if (editable) { e.preventDefault(); begin(); } }
    else if (editable && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); begin(""); commit(); }
    else if (editable && e.key.length === 1 && !mod && !e.altKey) { e.preventDefault(); begin(e.key); }
  }
  let dragging = false;
  function press(e: PointerEvent, r: number, c: number) {
    if (e.button !== 0 || editing) return;
    dragging = true;
    void go(r, c, e.shiftKey);
  }
  function enter(r: number, c: number) { if (dragging && !editing) { active = [r, c]; } }
  const caret = (node: HTMLInputElement) => { node.focus(); node.setSelectionRange(node.value.length, node.value.length); };
  const hit = (text: string) => !!found?.text && text.toLowerCase().includes(found.text);
</script>

<svelte:window onpointerup={() => (dragging = false)} />

{#snippet cell(r: number, c: number)}
  {@const text = value(r, c)}
  {@const on = active[0] === r && active[1] === c}
  <svelte:element this={r === 0 && header ? "th" : "td"} scope={r === 0 && header ? "col" : undefined} role={r === 0 && header ? "columnheader" : "gridcell"}
    data-cell={`${r}:${c}`} tabindex={on ? 0 : -1} aria-selected={chosenColumn === c || inBox(r, c)} aria-colindex={c + 1} title={text.length > 30 ? text : undefined}
    class:num={!(r === 0 && header) && /^-?[\d.,]+%?$/.test(text.trim())} class:sel={chosenColumn === c || (several && inBox(r, c))} class:on class:changed={editable && key(r, c) in edits} class:hit={hit(text)}
    onpointerdown={(e: PointerEvent) => press(e, r, c)} onpointerenter={() => enter(r, c)} ondblclick={() => begin()}>
    {#if on && editing}
      <input class="cell-input" aria-label={`Row ${r + 1}, column ${columnLetter(c)}`} bind:value={draft} use:caret onblur={() => commit()}
        onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") commit(1); else if (e.key === "Escape") { editing = false; void go(r, c); } }} />
    {:else}{text}{/if}
  </svelte:element>
{/snippet}

<div class="sheet">
  <div class="tools">
    <div class="address" aria-hidden="true">{chosenColumn >= 0 ? columnLetter(chosenColumn) : `${columnLetter(active[1])}${active[0] + 1}`}</div>
    <output class="full" aria-label="Value of the selected cell">{chosenColumn >= 0 ? "" : value(...active)}</output>
    <div class="search" role="search">
      <input type="search" bind:value={find} oninput={typed} placeholder="Search the sheet" aria-label="Search the sheet" onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); if (found) step(e.shiftKey ? -1 : 1); else void search(true); } }} />
      {#if find.trim()}
        <span class="count" role="status">{searching ? "Searching…" : found ? (found.count ? `${figure(Math.max(0, at) + 1)} of ${figure(found.count)}` : "No matches") : ""}</span>
        <button type="button" onclick={() => step(-1)} disabled={!found?.cells.length} aria-label="Previous match">‹</button>
        <button type="button" onclick={() => step(1)} disabled={!found?.cells.length} aria-label="Next match">›</button>
      {/if}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions: the cells inside take the focus -->
  <div class="table-scroll" bind:this={scroller} bind:clientHeight={tall} onscroll={() => (top = scroller!.scrollTop)} onkeydown={keys}>
    <table class="grid" class:editable role="grid" aria-label="Table" aria-rowcount={first.total_rows} aria-colcount={first.total_columns} aria-multiselectable="true" style:width={`${52 + widths.reduce((a, b) => a + b, 0)}px`}>
      <colgroup><col style:width="52px" />{#each widths as w}<col style:width={`${w}px`} />{/each}</colgroup>
      <thead>
        <tr><td class="corner"></td>{#each widths as _, c}<th class="letter" class:lit={chosenColumn === c || (c >= box.left && c <= box.right)}><button type="button" tabindex="-1" onclick={() => chooseColumn(c)} aria-label={`Add up column ${columnLetter(c)}`} title="Select the column and add it up">{columnLetter(c)}</button></th>{/each}</tr>
        {#if fixed}<tr aria-rowindex={1}><td class="rowno">1</td>{#each widths as _, c}{@render cell(0, c)}{/each}</tr>{/if}
      </thead>
      <tbody>
        {#if from > fixed}<tr aria-hidden="true" class="gap"><td colspan={columns + 1} style:height={`${(from - fixed) * ROW}px`}></td></tr>{/if}
        {#each visible as r (r)}
          <tr aria-rowindex={r + 1} class:alt={r % 2 === 0} class:pending={!has(r)}><td class="rowno">{r + 1}</td>{#each widths as _, c}{@render cell(r, c)}{/each}</tr>
        {/each}
        {#if to < total}<tr aria-hidden="true" class="gap"><td colspan={columns + 1} style:height={`${(total - to) * ROW}px`}></td></tr>{/if}
      </tbody>
    </table>
  </div>
  <p class="foot" role="status">{problem || copied || summary || (editable ? "Double-click a cell, or press Enter, to change it." : "Click a column letter to add the column up.")}
    {#if first.total_columns > MOST_COLUMNS}<span>Showing the first {MOST_COLUMNS} columns.</span>{/if}
    {#if first.total_rows > MOST_ROWS}<span>Showing the first {figure(MOST_ROWS)} rows.</span>{/if}
  </p>
</div>

<style>
  .sheet { display: flex; flex-direction: column; gap: 8px; min-height: 0; min-width: 0; flex: 1 1 auto; }
  .tools { display: flex; align-items: center; gap: 8px; min-width: 0; flex-wrap: wrap; }
  .address { flex: none; min-width: 52px; padding: 7px 8px; border-radius: var(--r-md, 10px); background: var(--hover); font-size: var(--t-xs, 12px); font-weight: 650; text-align: center; font-variant-numeric: tabular-nums; }
  .full { flex: 1 1 120px; min-width: 0; min-height: 32px; padding: 7px 10px; box-sizing: border-box; border-radius: var(--r-md, 10px); box-shadow: inset 0 0 0 1px var(--hairline); background: var(--fw-panel); font-size: var(--t-sm, 13px); line-height: 18px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }
  .search { display: flex; align-items: center; gap: 4px; flex: 0 1 auto; }
  .search input { width: 170px; min-height: 32px; padding: 0 10px; box-sizing: border-box; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); }
  .search button { width: 28px; height: 28px; padding: 0; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font-size: var(--t-lg); cursor: pointer; }
  .search button:hover:not(:disabled) { background: var(--hover); }
  .search button:disabled { opacity: .4; cursor: default; }
  .count { padding: 0 4px; font-size: var(--t-xs, 12px); color: var(--fw-muted); font-variant-numeric: tabular-nums; white-space: nowrap; }
  /* Rows come and go above the view; the browser must not "correct" the scroll for that. */
  .table-scroll { overscroll-behavior: contain; overflow-anchor: none; }
  table.grid { table-layout: fixed; min-width: 0; }
  /* Scrolling is worked out from this exact height. */
  :global(.studio .tw-pane-body .table-scroll) table.grid tr :is(td, th) { height: 32px; min-height: 0; max-height: 32px; box-sizing: border-box; padding: 0 10px; overflow: hidden; text-overflow: ellipsis; white-space: pre; line-height: 31px; }
  :global(.studio .tw-pane-body .table-scroll) table.grid tbody tr.gap td { height: auto; max-height: none; padding: 0; border: 0; background: none; }
  :global(.studio .tw-pane-body .table-scroll) table.grid thead tr:first-child :is(td, th) { height: 26px; padding: 0; line-height: 25px; }
  table.grid thead { position: sticky; top: 0; z-index: 3; }
  table.grid thead th { position: static; }
  :global(.studio .tw-pane-body .table-scroll) table.grid thead th[data-cell] { text-align: left; }
  table.grid thead th[data-cell] { background: color-mix(in srgb, var(--fw-accent) 9%, var(--fw-panel)); color: var(--fw-ink); font-size: var(--t-sm, 13px); font-weight: 650; }
  table.grid .letter { padding: 0; }
  table.grid .letter button { width: 100%; height: 100%; border: 0; background: transparent; color: inherit; font: inherit; cursor: pointer; }
  :global(.studio .table-scroll) table.grid thead :is(.letter, .corner, .rowno) { background: var(--fw-raised, var(--fw-panel)); }
  :global(.studio .table-scroll) table.grid thead .letter:is(.lit, :hover) { color: var(--fw-accent); background: color-mix(in srgb, var(--fw-accent) 14%, var(--fw-raised, var(--fw-panel))); }
  table.grid .rowno, table.grid .corner { position: sticky; left: 0; z-index: 2; background: var(--fw-raised, var(--fw-panel)); text-align: center; font-variant-numeric: tabular-nums; padding: 0 4px; }
  table.grid [data-cell] { cursor: cell; user-select: none; outline: none; }
  :global(.studio .table-scroll) table.grid tr [data-cell].sel:not(.rowno) { background: color-mix(in srgb, var(--fw-accent) 15%, var(--fw-panel)); }
  :global(.studio .table-scroll) table.grid tr [data-cell].hit:not(.rowno) { background: color-mix(in srgb, #f5b301 26%, var(--fw-panel)); }
  table.grid .on { box-shadow: inset 0 0 0 2px var(--fw-accent); }
  table.grid .pending [data-cell] { background: linear-gradient(90deg, var(--hover) 60%, transparent 60%) 10px 50% / 80% 8px no-repeat; }
  :global(.studio .tw-pane-body .table-scroll) table.grid tr .on:has(.cell-input) { padding: 0; }
  .cell-input { width: 100%; height: 100%; min-height: 0; }
  .foot { margin: 0; min-height: 18px; font-size: var(--t-xs, 12px); color: var(--fw-muted); font-variant-numeric: tabular-nums; }
</style>
