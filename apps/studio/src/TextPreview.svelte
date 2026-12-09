<script lang="ts">
  import { explain } from "./errors";
  import { invoke } from "@tauri-apps/api/core";

  /** The start of a text file, read locally and never changed. */
  let { id, name, prose = false }: { id: string; name: string; prose?: boolean } = $props();

  let shown = $state<{ text: string; truncated: boolean } | null>(null);
  let problem = $state("");
  $effect(() => {
    const wanted = id;
    shown = null;
    problem = "";
    void invoke<{ text: string; truncated: boolean }>("preview_text", { id: wanted })
      .then((r) => { if (wanted === id) shown = r; })
      .catch((e) => { if (wanted === id) problem = explain(e); });
  });
</script>

{#if problem}
  <p class="help" role="status">{problem}</p>
{:else if shown}
  <!-- A scrollable preview must be reachable by keyboard. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <pre class="text-preview" class:prose role="region" aria-label={`Contents of ${name}`} tabindex="0">{shown.text}</pre>
  {#if shown.truncated}<p class="help">Only the first 64 KB are shown. The whole file is processed.</p>{/if}
{/if}

<style>
  .text-preview { max-height: 260px; overflow: auto; margin: 8px 0; padding: 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: 12px/1.5 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; white-space: pre; text-align: left; }
  .text-preview.prose { white-space: pre-wrap; overflow-wrap: anywhere; font-family: inherit; }
</style>
