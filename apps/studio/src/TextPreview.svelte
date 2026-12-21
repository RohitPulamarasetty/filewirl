<script lang="ts">
  import { explain } from "./errors";
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes } from "./pdfPages";

  /** The start of a text file, read locally and never changed. */
  let { id, name, prose = false }: { id: string; name: string; prose?: boolean } = $props();

  let shown = $state<{ text: string; truncated: boolean } | null>(null);
  let problem = $state("");
  let copied = $state(false);
  $effect(() => {
    const wanted = id;
    shown = null;
    problem = "";
    void invoke<{ text: string; truncated: boolean }>("preview_text", { id: wanted })
      .then((r) => { if (wanted === id) shown = r; })
      .catch((e) => { if (wanted === id) problem = explain(e); });
  });

  const LINES = 1500;
  const kind = $derived((name.split(".").pop() ?? "").toLowerCase());
  const isJson = $derived(kind === "json" && !prose);
  /** A view only: the file on disk is never rewritten from here. */
  const formatted = $derived.by(() => {
    if (!shown || !isJson || shown.truncated) return null;
    try {
      const text = JSON.stringify(JSON.parse(shown.text), null, 2);
      return text !== shown.text.trim() ? text : null;
    } catch { return null; }
  });
  let tidy = $state(false);
  let wrap = $state(false);
  let query = $state("");
  let current = $state(0);
  let body: HTMLDivElement | undefined = $state();
  const text = $derived(tidy && formatted ? formatted : (shown?.text ?? ""));
  const lines = $derived(shown ? text.split("\n") : []);
  const drawn = $derived(lines.slice(0, LINES));
  /** Every match in the lines on screen, as [line, start]. */
  const matches = $derived.by(() => {
    const needle = query.toLowerCase();
    const found: [number, number][] = [];
    if (!needle) return found;
    for (let n = 0; n < drawn.length && found.length < 999; n++) {
      const hay = drawn[n].toLowerCase();
      for (let at = hay.indexOf(needle); at >= 0 && found.length < 999; at = hay.indexOf(needle, at + needle.length)) found.push([n, at]);
    }
    return found;
  });
  const active = $derived(matches.length ? ((current % matches.length) + matches.length) % matches.length : 0);
  $effect(() => { void [query, tidy, id]; current = 0; });
  $effect(() => {
    void [active, matches];
    body?.querySelector("mark.now")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
  function step(by: number) { current = active + by; }
  /** The line's coloured pieces, cut again wherever a search match starts or ends. */
  function marked(line: string, n: number): (Piece & { hit: number })[] {
    const parts = isJson ? pieces(line) : [{ t: line, c: "" }];
    const hits = matches.flatMap(([l, at], i) => (l === n ? [{ from: at, to: at + query.length, i }] : []));
    if (!hits.length) return parts.map((p) => ({ ...p, hit: -1 }));
    const out: (Piece & { hit: number })[] = [];
    let offset = 0;
    for (const p of parts) {
      const end = offset + p.t.length;
      let at = offset;
      for (const h of hits) {
        if (h.to <= at || h.from >= end) continue;
        const from = Math.max(h.from, at), to = Math.min(h.to, end);
        if (from > at) out.push({ t: line.slice(at, from), c: p.c, hit: -1 });
        out.push({ t: line.slice(from, to), c: p.c, hit: h.i });
        at = to;
      }
      if (at < end) out.push({ t: line.slice(at, end), c: p.c, hit: -1 });
      offset = end;
    }
    return out;
  }
  /** Only a whole file can be called valid; a partial preview says so instead. */
  const verdict = $derived.by(() => {
    if (!shown || !isJson) return null;
    if (shown.truncated) return { ok: null as boolean | null, text: "Partial preview" };
    try { JSON.parse(shown.text); return { ok: true as boolean | null, text: "Valid JSON" }; }
    catch (e) { return { ok: false as boolean | null, text: `Not valid JSON · ${String((e as Error).message).slice(0, 70)}` }; }
  });

  type Piece = { t: string; c: string };
  const TOKEN = /("(?:\\.|[^"\\])*")(\s*:)?|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|\b(true|false|null)\b|([{}\[\],:])/g;
  /** Colours JSON tokens; anything unrecognised stays plain. */
  function pieces(line: string): Piece[] {
    const out: Piece[] = [];
    let at = 0;
    for (const m of line.matchAll(TOKEN)) {
      if (m.index! > at) out.push({ t: line.slice(at, m.index), c: "" });
      if (m[1]) { out.push({ t: m[1], c: m[2] ? "key" : "str" }); if (m[2]) out.push({ t: m[2], c: "pun" }); }
      else if (m[3]) out.push({ t: m[3], c: "num" });
      else if (m[4]) out.push({ t: m[4], c: "lit" });
      else out.push({ t: m[5], c: "pun" });
      at = m.index! + m[0].length;
    }
    if (at < line.length) out.push({ t: line.slice(at), c: "" });
    return out;
  }
  async function copy() {
    if (!shown) return;
    try { await navigator.clipboard.writeText(text); copied = true; setTimeout(() => (copied = false), 1400); } catch { /* clipboard unavailable */ }
  }
</script>

{#if problem}
  <p class="help" role="status">{problem}</p>
{:else if shown}
  <div class="editor" class:prose>
    <div class="bar">
      <span class="kind">{kind ? kind.toUpperCase() : "TEXT"}</span>
      <span class="meta">{lines.length.toLocaleString()} {lines.length === 1 ? "line" : "lines"} · {formatBytes(new Blob([shown.text]).size)}{shown.truncated ? " shown" : ""}</span>
      {#if verdict}<span class="verdict" class:ok={verdict.ok === true} class:bad={verdict.ok === false} role="status">{verdict.text}</span>{/if}
      <button type="button" class="copy" onclick={copy} aria-label="Copy the text shown">{copied ? "Copied" : "Copy"}</button>
    </div>
    {#if !prose}
      <div class="tools">
        <input type="search" class="find" aria-label="Find in this preview" placeholder="Find in file" bind:value={query}
          onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); step(e.shiftKey ? -1 : 1); } else if (e.key === "Escape" && query) { e.stopPropagation(); query = ""; } }} />
        {#if query}
          <span class="count" role="status">{matches.length ? `${active + 1} of ${matches.length}${matches.length === 999 ? "+" : ""}` : "No matches"}</span>
          <button type="button" onclick={() => step(-1)} disabled={!matches.length} aria-label="Previous match">↑</button>
          <button type="button" onclick={() => step(1)} disabled={!matches.length} aria-label="Next match">↓</button>
        {/if}
        <span class="spacer"></span>
        <button type="button" aria-pressed={wrap} onclick={() => (wrap = !wrap)}>Wrap lines</button>
        {#if formatted}<button type="button" aria-pressed={tidy} title="Changes only this view, not the file" onclick={() => (tidy = !tidy)}>Formatted view</button>{/if}
      </div>
    {/if}
    <!-- A scrollable preview must be reachable by keyboard. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="body" bind:this={body} role="region" aria-label={`Contents of ${name}`} tabindex="0">
      {#if prose}
        <pre class="plain">{shown.text}</pre>
      {:else}
        <ol class:wrap>{#each drawn as line, n}<li>{#each marked(line, n) as p}{#if p.hit >= 0}<mark class={p.c} class:now={p.hit === active}>{p.t}</mark>{:else}<span class={p.c}>{p.t}</span>{/if}{/each}</li>{/each}</ol>
      {/if}
    </div>
    {#if lines.length > LINES}<p class="help">Showing the first {LINES.toLocaleString()} lines.</p>{/if}
  </div>
  {#if shown.truncated}<p class="help">Only the first 64 KB are shown. The whole file is processed.</p>{/if}
{/if}

<style>
  .editor { margin: 8px 0; border: 1px solid var(--card-border, var(--line)); border-radius: var(--r-md, 10px); background: var(--fw-panel, var(--surface)); overflow: hidden; }
  .bar { display: flex; align-items: center; gap: 10px; padding: 6px 8px 6px 12px; border-bottom: 1px solid var(--card-border, var(--line)); background: var(--hover); font-size: var(--t-xs, 12px); }
  .kind { padding: 1px 7px; border-radius: 999px; background: color-mix(in srgb, var(--fw-accent) 14%, transparent); color: var(--accent-ink, var(--fw-accent)); font-weight: 700; letter-spacing: .05em; font-size: 10px; }
  .meta { color: var(--fw-muted, var(--muted)); font-variant-numeric: tabular-nums; }
  .verdict { margin-inline-start: auto; padding: 1px 9px; border-radius: 999px; color: var(--fw-muted, var(--muted)); background: var(--hover); font-weight: 600; max-width: 55%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .verdict.ok { color: #1f7a4a; background: color-mix(in srgb, #2fa86a 16%, transparent); }
  .verdict.bad { color: var(--fw-danger, #b3261e); background: color-mix(in srgb, #d64545 14%, transparent); }
  :global(:root[data-theme="dark"]) .verdict.ok { color: #6fdca0; }
  .copy { margin-inline-start: auto; min-height: 26px; padding: 0 10px; border: 0; border-radius: var(--r-xs, 6px); background: transparent; color: var(--fw-ink, var(--ink)); font: inherit; font-weight: 600; cursor: pointer; transition: background var(--t-quick, 120ms); }
  .verdict + .copy { margin-inline-start: 0; }
  .copy:hover { background: var(--press, var(--hover)); }
  .body { max-height: max(260px, calc(100vh - 440px)); overflow: auto; color: var(--fw-ink, var(--ink)); font: 12px/1.6 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
  ol { margin: 0; padding: 8px 0; list-style: none; counter-reset: ln; min-width: max-content; }
  li { counter-increment: ln; display: block; padding: 0 14px 0 0; white-space: pre; }
  li::before { content: counter(ln); display: inline-block; width: 3.4em; margin-right: 12px; padding-right: 10px; text-align: right; color: var(--fw-muted, var(--muted)); opacity: .65; border-right: 1px solid var(--card-border, var(--line)); user-select: none; font-variant-numeric: tabular-nums; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 6px 8px; border-bottom: 1px solid var(--card-border, var(--line)); font-size: var(--t-xs, 12px); }
  .find { flex: 1 1 140px; max-width: 240px; min-height: 28px; padding: 0 10px; border: 1px solid var(--card-border, var(--line)); border-radius: var(--r-xs, 6px); background: var(--fw-page); color: var(--fw-ink); font: inherit; }
  .spacer { flex: 1; }
  .count { color: var(--fw-muted); font-variant-numeric: tabular-nums; }
  .tools button { min-height: 28px; min-width: 28px; padding: 0 10px; border: 1px solid transparent; border-radius: var(--r-xs, 6px); background: transparent; color: var(--fw-ink); font: inherit; font-weight: 600; cursor: pointer; }
  .tools button:hover:not(:disabled) { background: var(--hover); }
  .tools button:disabled { opacity: .45; cursor: default; }
  .tools button[aria-pressed="true"] { background: color-mix(in srgb, var(--fw-accent) 16%, transparent); border-color: color-mix(in srgb, var(--fw-accent) 45%, transparent); }
  mark { background: color-mix(in srgb, #f4b942 38%, transparent); color: inherit; border-radius: 2px; }
  mark.now { background: #f4b942; color: #1b1300; }
  ol.wrap { min-width: 0; }
  ol.wrap li { white-space: pre-wrap; overflow-wrap: anywhere; position: relative; padding-left: calc(3.4em + 22px); }
  ol.wrap li::before { position: absolute; left: 0; margin-right: 0; }
  .plain { margin: 0; padding: 12px; white-space: pre-wrap; overflow-wrap: anywhere; font-family: inherit; }
  .key { color: #4f46c8; } .str { color: #0f7a5a; } .num { color: #b3531a; } .lit { color: #9a3fb0; } .pun { color: var(--fw-muted, var(--muted)); }
  :global(:root[data-theme="dark"]) .key { color: #a9a4ff; } :global(:root[data-theme="dark"]) .str { color: #7fdcb8; } :global(:root[data-theme="dark"]) .num { color: #f2a56a; } :global(:root[data-theme="dark"]) .lit { color: #d9a0ec; }
</style>
