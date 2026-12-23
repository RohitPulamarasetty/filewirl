<script lang="ts">
  // The head of every workspace surface (preview, contents, settings): an icon tile, a title,
  // what it is showing, and room for that surface's own actions. One look everywhere.
  import type { Snippet } from "svelte";
  let { title, kind = "preview", meta = "", children }: { title: string; kind?: "preview" | "settings" | "contents" | "output"; meta?: string; children?: Snippet } = $props();
</script>

<header class="panel-head">
  <span class="panel-icon" aria-hidden="true">
    <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      {#if kind === "settings"}<path d="M3 6h8M15 6h2M3 14h2M9 14h8"/><circle cx="13" cy="6" r="2"/><circle cx="7" cy="14" r="2"/>
      {:else if kind === "contents"}<path d="M3 5.5A1.5 1.5 0 0 1 4.5 4h3l1.5 1.8h6A1.5 1.5 0 0 1 16.5 7.3v7.2a1.5 1.5 0 0 1-1.5 1.5h-10.5A1.5 1.5 0 0 1 3 14.5z"/>
      {:else if kind === "output"}<path d="M10 3v9m0 0-3.5-3.5M10 12l3.5-3.5M4 16h12"/>
      {:else}<circle cx="10" cy="10" r="3"/><path d="M1.8 10S5 4.5 10 4.5 18.2 10 18.2 10 15 15.5 10 15.5 1.8 10 1.8 10z"/>{/if}
    </svg>
  </span>
  <h2 class="panel-title">{title}</h2>
  {#if meta}<span class="panel-meta" title={meta}>{meta}</span>{/if}
  {#if children}<div class="panel-actions">{@render children()}</div>{/if}
</header>
