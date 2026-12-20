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
  const lines = $derived(shown ? shown.text.split("\n") : []);
  const drawn = $derived(lines.slice(0, LINES));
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
    try { await navigator.clipboard.writeText(shown.text); copied = true; setTimeout(() => (copied = false), 1400); } catch { /* clipboard unavailable */ }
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
    <!-- A scrollable preview must be reachable by keyboard. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="body" role="region" aria-label={`Contents of ${name}`} tabindex="0">
      {#if prose}
        <pre class="plain">{shown.text}</pre>
      {:else}
        <ol>{#each drawn as line}<li>{#if isJson}{#each pieces(line) as p}<span class={p.c}>{p.t}</span>{/each}{:else}{line}{/if}</li>{/each}</ol>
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
  .body { max-height: min(46vh, 380px); overflow: auto; color: var(--fw-ink, var(--ink)); font: 12px/1.6 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
  ol { margin: 0; padding: 8px 0; list-style: none; counter-reset: ln; min-width: max-content; }
  li { counter-increment: ln; display: block; padding: 0 14px 0 0; white-space: pre; }
  li::before { content: counter(ln); display: inline-block; width: 3.4em; margin-right: 12px; padding-right: 10px; text-align: right; color: var(--fw-muted, var(--muted)); opacity: .65; border-right: 1px solid var(--card-border, var(--line)); user-select: none; font-variant-numeric: tabular-nums; }
  .plain { margin: 0; padding: 12px; white-space: pre-wrap; overflow-wrap: anywhere; font-family: inherit; }
  .key { color: #4f46c8; } .str { color: #0f7a5a; } .num { color: #b3531a; } .lit { color: #9a3fb0; } .pun { color: var(--fw-muted, var(--muted)); }
  :global(:root[data-theme="dark"]) .key { color: #a9a4ff; } :global(:root[data-theme="dark"]) .str { color: #7fdcb8; } :global(:root[data-theme="dark"]) .num { color: #f2a56a; } :global(:root[data-theme="dark"]) .lit { color: #d9a0ec; }
</style>
