<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { slide } from "svelte/transition";
  import { claimSupportNote, postponeSupportNote, silenceSupportNote, startSupportWait } from "./support";
  import { notify } from "./toast.svelte";

  /** `ready` is true only on an idle Home after something was saved successfully. */
  let { ready }: { ready: boolean } = $props();
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let shown = $state(false);
  let asked = false;

  onMount(() => startSupportWait());
  $effect(() => {
    if (!ready || asked) return;
    asked = true;
    shown = claimSupportNote();
  });

  async function support(place: "coffee" | "sponsors") {
    try {
      await invoke("open_support_page", { place });
      postponeSupportNote("supported");
      shown = false;
    } catch (e) {
      notify("warning", "Your browser didn’t open", String(e), "support");
    }
  }
  function dismiss() {
    postponeSupportNote("dismissed");
    shown = false;
  }
  function never() {
    silenceSupportNote();
    shown = false;
  }
</script>

{#if shown && ready}
  <aside class="support-note" aria-label="Support Filewirl" transition:slide={{ duration: calm ? 0 : 220 }}>
    <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 9h11v5.5A4.5 4.5 0 0 1 11.500 19h-2A4.500 4.500 0 0 1 5 14.500zM16 10.500h1.500a2.500 2.500 0 0 1 0 5H16M8 3.500c-.8 1 .8 1.800 0 2.800m4-2.800c-.8 1 .8 1.800 0 2.800" /></svg>
    <p><strong>Is Filewirl saving you time?</strong> It is free and open source. If you like, you can help keep it that way.</p>
    <div class="support-actions">
      <button type="button" class="secondary" onclick={() => support("coffee")}>Buy me a coffee</button>
      <button type="button" class="secondary" onclick={() => support("sponsors")}>GitHub Sponsors</button>
      <button type="button" class="text-link" onclick={dismiss}>Not now</button>
      <button type="button" class="text-link" onclick={never}>Don’t show again</button>
    </div>
  </aside>
{/if}

<style>
  .support-note { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-3) var(--s-4); padding: var(--s-4) var(--s-5); border-radius: var(--r-lg); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline), var(--elev-1); color: var(--fw-ink); }
  .support-note svg { flex: none; color: var(--fw-accent); }
  .support-note p { flex: 1 1 260px; margin: 0; font-size: var(--t-sm); line-height: 1.5; color: var(--fw-muted); }
  .support-note strong { color: var(--fw-ink); font-weight: 620; margin-right: 4px; }
  .support-actions { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-2) var(--s-4); }
</style>
