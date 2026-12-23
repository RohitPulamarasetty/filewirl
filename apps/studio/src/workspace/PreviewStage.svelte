<script lang="ts">
  /*
   * The preview surface: a slim toolbar (what is shown, plus its own controls)
   * above the content. Previews never sit inside another card.
   */
  import type { Snippet } from "svelte";
  let { title, meta = "", tools, children, flush = false }: { title: string; meta?: string; tools?: Snippet; children: Snippet; flush?: boolean } = $props();
</script>

<section class="tw-pane" aria-label={title}>
  <div class="tw-pane-bar">
    <h2>{title}</h2>
    {#if meta}<span class="tw-pane-meta" title={meta}>{meta}</span>{/if}
    {#if tools}<div class="tw-pane-tools">{@render tools()}</div>{/if}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex: the scrolling preview needs a keyboard scroll target -->
  <div class="tw-pane-body" class:flush tabindex="0">{@render children()}</div>
</section>
