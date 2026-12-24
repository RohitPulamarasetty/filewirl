<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import { explain } from "./errors";
  import { readChanges, sideBySide, type Change, type Row } from "./diff";
  import Segmented from "./controls/Segmented.svelte";

  /** What changed between two files, read from the saved report. */
  let { id, before, after, notices }: { id: string; before: string; after: string; notices: string[] } = $props();

  let report = $state<{ text: string; truncated: boolean } | null>(null);
  let problem = $state("");
  let layout = $state<"split" | "one">("split");
  let at = $state(-1);
  let area = $state<HTMLDivElement>();
  $effect(() => {
    const wanted = id;
    report = null;
    problem = "";
    at = -1;
    void invoke<{ text: string; truncated: boolean }>("preview_text", { id: wanted })
      .then((r) => { if (wanted === id) report = r; })
      .catch((e) => { if (wanted === id) problem = explain(e); });
  });
  const MOST = 3000;
  const rows = $derived(report ? readChanges(report.text) : []);
  const shown = $derived(rows.slice(0, MOST));
  const pairs = $derived(sideBySide(shown));
  /** Where each run of changed lines starts. */
  const starts = $derived.by(() => {
    const list = layout === "split" ? pairs.map((p) => !("gap" in p) && p.left !== p.right) : shown.map((r) => r.kind === "del" || r.kind === "add");
    return list.flatMap((changed, i) => (changed && !list[i - 1] ? [i] : []));
  });
  const identical = $derived(/identical/.test(notices[0] ?? ""));
  async function go(by: number) {
    at = Math.max(0, Math.min(starts.length - 1, at + by));
    await tick();
    const row = area?.querySelector(`[data-row="${starts[at]}"]`);
    // Only the list moves; the verdict above it stays in view.
    if (row && area) area.scrollTop += row.getBoundingClientRect().top - area.getBoundingClientRect().top - area.clientHeight / 2;
  }
</script>

{#snippet words(text: Change)}{#each text as p}{#if p.changed}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}{/snippet}
{#snippet side(row: Row | undefined, which: "old" | "new")}
  {#if row && row.kind !== "gap"}
    <td class="no {row.kind}">{row[which]}</td><td class="text {row.kind}">{#if row.kind !== "same"}<span class="sr-only">{row.kind === "del" ? "Removed: " : "Added: "}</span>{/if}{@render words(row.text)}</td>
  {:else}<td class="no none"></td><td class="text none"></td>{/if}
{/snippet}

<div class="verdict" class:same={identical} role="status">
  <span class="sign" aria-hidden="true">{identical ? "=" : "≠"}</span>
  <div>{#each notices as n, i}{#if i === 0}<strong>{n}</strong>{:else}<p>{n}</p>{/if}{/each}</div>
</div>
{#if problem}<p class="help" role="status">{problem}</p>
{:else if rows.length}
  <div class="bar">
    <Segmented label="Layout" hideLabel bind:value={layout} onchange={() => (at = -1)} options={[{ value: "split", label: "Side by side" }, { value: "one", label: "One column" }]} />
    <span class="gap"></span>
    <span class="count">{at < 0 ? `${starts.length} ${starts.length === 1 ? "change" : "changes"}` : `Change ${at + 1} of ${starts.length}`}</span>
    <button type="button" onclick={() => go(-1)} disabled={at <= 0} aria-label="Previous change">↑</button>
    <button type="button" onclick={() => go(1)} disabled={at >= starts.length - 1} aria-label="Next change">↓</button>
  </div>
  <!-- A scrollable preview must be reachable by keyboard. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="changes" role="region" aria-label="Changed lines" tabindex="0" bind:this={area}>
    <table class={layout}>
      {#if layout === "split"}
        <colgroup><col class="no" /><col /><col class="no" /><col /></colgroup>
        <thead><tr><th colspan="2" scope="col" title={before}>{before}</th><th colspan="2" scope="col" title={after}>{after}</th></tr></thead>
        <tbody>
          {#each pairs as p, i}
            {#if "gap" in p}<tr class="skip"><td colspan="4">{p.gap} unchanged {p.gap === 1 ? "line" : "lines"}</td></tr>
            {:else}<tr data-row={i} class:now={at >= 0 && starts[at] === i}>{@render side(p.left, "old")}{@render side(p.right, "new")}</tr>{/if}
          {/each}
        </tbody>
      {:else}
        <colgroup><col class="no" /><col class="no" /><col /></colgroup>
        <thead><tr><th colspan="3" scope="col">{before} → {after}</th></tr></thead>
        <tbody>
          {#each shown as r, i}
            {#if r.kind === "gap"}<tr class="skip"><td colspan="3">{r.lines} unchanged {r.lines === 1 ? "line" : "lines"}</td></tr>
            {:else}<tr data-row={i} class:now={at >= 0 && starts[at] === i}><td class="no {r.kind}">{r.kind === "add" ? "" : r.old}</td><td class="no {r.kind}">{r.kind === "del" ? "" : r.new}</td><td class="text {r.kind}">{#if r.kind !== "same"}<span class="sr-only">{r.kind === "del" ? "Removed: " : "Added: "}</span>{/if}{@render words(r.text)}</td></tr>{/if}
          {/each}
        </tbody>
      {/if}
    </table>
  </div>
  {#if report?.truncated || rows.length > MOST}<p class="help">Only the first changes are shown. The saved report lists all of them.</p>{/if}
{/if}

<style>
  .verdict { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border-radius: var(--r-lg); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); color: var(--fw-ink); }
  .verdict strong { font-size: var(--t-md); font-weight: 640; }
  .verdict p { margin: 2px 0 0; color: var(--fw-muted); font-size: var(--t-sm); }
  .sign { flex: none; display: grid; place-items: center; width: 40px; height: 40px; border-radius: 12px; background: color-mix(in srgb, #d9822b 16%, transparent); font-size: var(--t-xl); font-weight: 700; }
  .same .sign { background: color-mix(in srgb, #2fa86a 18%, transparent); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .gap { flex: 1; }
  .count { color: var(--fw-muted); font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  .bar button { width: 32px; height: 32px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font: inherit; cursor: pointer; }
  .bar button:hover:not(:disabled) { background: var(--hover); }
  .bar button:disabled { opacity: .4; cursor: default; }
  .changes { flex: 1 1 auto; min-height: 200px; overflow: auto; border-radius: var(--r-lg); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); color: var(--fw-ink); }
  table { width: 100%; border-collapse: collapse; table-layout: fixed; font: 12px/1.6 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
  col.no { width: 48px; }
  th { position: sticky; top: 0; z-index: 1; padding: 8px 12px; background: var(--fw-panel); box-shadow: inset 0 -1px 0 var(--hairline); font-family: var(--font, inherit); font-size: var(--t-xs); font-weight: 640; text-align: left; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  td { padding: 0 8px; vertical-align: top; }
  td.no { color: var(--fw-muted); text-align: right; user-select: none; font-variant-numeric: tabular-nums; }
  td.text { white-space: pre-wrap; overflow-wrap: anywhere; }
  .del { background: color-mix(in srgb, #d64545 11%, transparent); }
  .add { background: color-mix(in srgb, #2fa86a 13%, transparent); }
  .none { background: color-mix(in srgb, var(--fw-ink) 3%, transparent); }
  mark { border-radius: 3px; color: inherit; }
  .del mark { background: color-mix(in srgb, #d64545 32%, transparent); }
  .add mark { background: color-mix(in srgb, #2fa86a 36%, transparent); }
  .skip td { padding: 6px 12px; color: var(--fw-muted); background: var(--fw-sunken); font-family: var(--font, inherit); font-size: var(--t-xs); text-align: center; }
  tr.now td { box-shadow: inset 0 1px 0 var(--fw-accent), inset 0 -1px 0 var(--fw-accent); }
</style>
