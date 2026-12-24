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
  <div class="tw-panel-body" tabindex="0">{@render children()}</div>
</div>
