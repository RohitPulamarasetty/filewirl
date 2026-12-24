<script lang="ts">
  // The head of every workspace surface (preview, contents, settings): a title,
  // what it is showing, and room for that surface's own actions. One look everywhere.
  import type { Snippet } from "svelte";
  let { title, meta = "", children }: { title: string; meta?: string; children?: Snippet } = $props();
</script>

<header class="panel-head">
  <h2 class="panel-title">{title}</h2>
  {#if meta}<span class="panel-meta" title={meta}>{meta}</span>{/if}
  {#if children}<div class="panel-actions">{@render children()}</div>{/if}
</header>
