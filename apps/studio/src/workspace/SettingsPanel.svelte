<script lang="ts">
  /* Settings column: title, reset, scrolling body. Sections inside use .tw-section. */
  import type { Snippet } from "svelte";
  let { title = "Settings", onreset, busy = false, children }: { title?: string; onreset?: () => void; busy?: boolean; children: Snippet } = $props();
</script>

<div class="tw-panel">
  <header class="tw-panel-head">
    <h2>{title}</h2>
    {#if onreset}<button type="button" class="tw-link" onclick={onreset} disabled={busy}>Reset</button>{/if}
  </header>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex: the scrolling settings need a keyboard scroll target -->
  <div class="tw-panel-body" tabindex="0">{@render children()}
    <p class="tw-assure"><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5.500a2.500 2.500 0 0 1 5 0V7"/></svg>Processed on this device. Your originals are never changed.</p>
  </div>
</div>
