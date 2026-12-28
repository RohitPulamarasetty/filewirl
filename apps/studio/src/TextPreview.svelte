<script lang="ts">
  import { explain } from "./errors";
  import PreviewProblem from "./PreviewProblem.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes } from "./pdfPages";
  import { languageOf, pieces, type Piece } from "./syntax";

  /** The start of a text file, read locally and never changed. */
  let { id, name, prose = false }: { id: string; name: string; prose?: boolean } = $props();

  type Check = { valid: boolean; problem: { message: string; line: number; column: number } | null };
  type Read = { text: string; truncated: boolean; check?: Check };
  let shown = $state<Read | null>(null);
  let problem = $state("");
  let copied = $state(false);
  let attempt = $state(0);
  $effect(() => {
    void attempt;
    let live = true;
    shown = null;
    problem = "";
    void invoke<Read>("preview_text", { id })
      .then((r) => { if (live) shown = r; })
      .catch((e) => { if (live) problem = explain(e); });
    return () => (live = false);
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
    const parts = pieces(line, prose ? "" : languageOf(kind));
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
  const kinds: Record<string, string> = { json: "JSON", jsonl: "JSON Lines", ndjson: "JSON Lines", yaml: "YAML", yml: "YAML", toml: "TOML", xml: "XML" };
  /** The engine reads the whole file, so this holds even when only the start is shown. */
  const verdict = $derived.by(() => {
    if (!shown || !kinds[kind] || prose) return null;
    if (shown.check) return { ok: shown.check.valid as boolean | null, text: shown.check.valid ? `Valid ${kinds[kind]}` : `Not valid ${kinds[kind]}` };
    return shown.truncated ? { ok: null as boolean | null, text: "Partial preview" } : null;
  });
  const fault = $derived(tidy ? null : (shown?.check?.problem ?? null));
  const faultShown = $derived(!!fault?.line && fault.line <= Math.min(lines.length, LINES));
  function toFault() {
    const row = body?.querySelector("li.fault");
    if (row && body) body.scrollTop += row.getBoundingClientRect().top - body.getBoundingClientRect().top - body.clientHeight / 2;
    body?.focus({ preventScroll: true });
  }
  async function copy() {
    if (!shown) return;
    try { await navigator.clipboard.writeText(text); copied = true; setTimeout(() => (copied = false), 1400); } catch { /* clipboard unavailable */ }
  }
</script>

{#if problem}
  <PreviewProblem text={problem} onretry={() => attempt++} />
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
    {#if fault}
      <div class="fault-bar" role="alert">
        <span>{fault.line ? `Line ${fault.line}${fault.column ? `, column ${fault.column}` : ""}: ` : ""}{fault.message}</span>
        {#if faultShown}<button type="button" onclick={toFault}>Go to line {fault.line}</button>{/if}
      </div>
    {/if}
    <!-- A scrollable preview must be reachable by keyboard. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="body" bind:this={body} role="region" aria-label={`Contents of ${name}`} tabindex="0">
      {#if prose}
        <pre class="plain">{shown.text}</pre>
      {:else}
        <ol class:wrap>{#each drawn as line, n}<li class:fault={fault?.line === n + 1}>{#each marked(line, n) as p}{#if p.hit >= 0}<mark class={p.c} class:now={p.hit === active}>{p.t}</mark>{:else}<span class={p.c}>{p.t}</span>{/if}{/each}</li>{/each}</ol>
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
  .verdict.bad { color: #9c1c1c; background: color-mix(in srgb, #d64545 14%, transparent); }
  :global(:root[data-theme="dark"]) .verdict.ok { color: #6fdca0; }
  :global(:root[data-theme="dark"]) .verdict.bad { color: #ffb4ab; }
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
  .fault-bar { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-bottom: 1px solid var(--card-border, var(--line)); background: color-mix(in srgb, #d64545 10%, transparent); color: var(--fw-ink); font-size: var(--t-sm, 13px); }
  .fault-bar span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .fault-bar button { flex: none; min-height: 28px; padding: 0 10px; border: 0; border-radius: var(--r-xs, 6px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-weight: 600; cursor: pointer; }
  li.fault { background: color-mix(in srgb, #d64545 16%, transparent); box-shadow: inset 3px 0 0 #d64545; }
  .com { color: var(--fw-muted, var(--muted)); font-style: italic; }
  .key { color: #4f46c8; } .str { color: #0f7a5a; } .num { color: #b3531a; } .lit { color: #9a3fb0; } .pun { color: var(--fw-muted, var(--muted)); }
  :global(:root[data-theme="dark"]) .key { color: #a9a4ff; } :global(:root[data-theme="dark"]) .str { color: #7fdcb8; } :global(:root[data-theme="dark"]) .num { color: #f2a56a; } :global(:root[data-theme="dark"]) .lit { color: #d9a0ec; }
</style>
