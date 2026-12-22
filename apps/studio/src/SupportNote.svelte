<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { fly } from "svelte/transition";
  import { claimSupportNote, postponeSupportNote, silenceSupportNote, startSupportWait } from "./support";
  import SupportButtons from "./SupportButtons.svelte";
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
  <aside class="support-note" aria-label="Support Filewirl" transition:fly={{ y: 24, duration: calm ? 0 : 260 }}>
    <p><strong>Enjoying Filewirl? <span aria-hidden="true">☕</span></strong> A coffee helps keep it free and improving.</p>
    <SupportButtons compact onsupport={support} />
    <div class="support-later">
      <button type="button" class="text-link" onclick={dismiss}>Not now</button>
      <button type="button" class="text-link" onclick={never}>Don’t show again</button>
    </div>
  </aside>
{/if}

<style>
  /* A bar along the bottom of the page area, like a status bar: the page ends above it, so
     nothing is ever hidden behind it for good. */
  .support-note { position: sticky; bottom: 0; z-index: 4; display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: var(--s-2) var(--s-6); box-sizing: border-box; width: 100%; padding: 10px var(--s-6); background: var(--fw-overlay); box-shadow: 0 -1px 0 var(--hairline-strong), 0 -14px 30px -22px rgb(0 0 0 / 0.5); color: var(--fw-ink); }
  .support-note p { flex: 0 1 auto; margin: 0; font-size: var(--t-sm); line-height: 1.5; color: var(--fw-muted); }
  .support-note strong { color: var(--fw-ink); font-weight: 640; margin-right: 4px; }
  .support-later { display: flex; align-items: center; gap: var(--s-4); }
</style>
