<script lang="ts">
  /** Performance preference for Settings: how much of the computer a batch may use. */
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Mode = "automatic" | "resource-saver" | "max-performance";
  interface View {
    mode: Mode;
    workers: number;
    preview_edge: number;
    cpus: number;
    total_memory: number | null;
    available_memory: number | null;
  }

  const modes: { id: Mode; label: string; hint: string }[] = [
    { id: "automatic", label: "Automatic (recommended)", hint: "Adapts to this computer’s processor and free memory." },
    { id: "resource-saver", label: "Resource saver", hint: "One file at a time and smaller previews. Best for older computers or when other apps need the room." },
    { id: "max-performance", label: "Maximum performance", hint: "Uses more of the available processor and memory to finish batches faster." },
  ];

  let view = $state<View | null>(null);
  let failed = $state("");

  onMount(async () => {
    try { view = await invoke<View>("performance_get"); } catch { failed = "Performance settings could not be read."; }
  });

  async function choose(mode: Mode) {
    failed = "";
    try { view = await invoke<View>("performance_set", { mode }); } catch (e) { failed = typeof e === "string" ? e : "The setting could not be saved."; }
  }

  const gigabytes = (bytes: number) => `${(bytes / 1024 ** 3).toFixed(bytes < 10 * 1024 ** 3 ? 1 : 0)} GB`;
  const summary = $derived(
    view
      ? `This computer: ${view.cpus} processor core${view.cpus === 1 ? "" : "s"}${view.total_memory ? `, ${gigabytes(view.total_memory)} memory` : ""}. With the current choice, a batch of photos is processed ${view.workers === 1 ? "one file at a time" : `up to ${view.workers} files at a time`}.`
      : "",
  );
</script>

<div class="pref-row">
  <fieldset class="perf-mode">
    <legend><strong>Performance</strong></legend>
    {#each modes as mode (mode.id)}
      <label>
        <input type="radio" name="performance-mode" value={mode.id} checked={view?.mode === mode.id} disabled={!view} onchange={() => choose(mode.id)} />
        <span><strong>{mode.label}</strong><small>{mode.hint}</small></span>
      </label>
    {/each}
    {#if summary}<p class="perf-sub" aria-live="polite">{summary}</p>{/if}
    <p class="perf-sub">Saved files come out identical in every mode; only speed and memory use change.</p>
    {#if failed}<p class="perf-sub" role="alert">{failed}</p>{/if}
  </fieldset>
</div>

<style>
  .perf-mode { border: 0; margin: 0; padding: 0; display: grid; gap: 10px; min-width: 0; }
  .perf-mode legend { padding: 0; margin-bottom: 6px; }
  .perf-mode label { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; cursor: pointer; }
  .perf-mode input { width: 16px; height: 16px; margin: 2px 0 0; accent-color: var(--fw-accent); }
  .perf-mode span { display: grid; gap: 2px; text-align: left; }
  .perf-mode small { font-size: 12px; line-height: 1.45; color: var(--muted); }
  .perf-mode input:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: 2px; }
  .perf-sub { margin: 4px 0 0; font-size: 12px; line-height: 1.5; color: var(--muted); }
</style>
