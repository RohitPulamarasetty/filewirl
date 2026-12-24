<script lang="ts">
  /*
   * The open tool's name is in the top bar, where it also switches tools. The
   * heading here carries it for screen readers and takes focus when a tool
   * opens; only the tool's own actions are drawn.
   */
  import type { Snippet } from "svelte";
  let { title, description, actions }: { title: string; description: string; actions?: Snippet } = $props();
</script>

<header class="tw-header">
  <h1 class="sr-only" tabindex="-1">{title}</h1>
  <p class="sr-only">{description}</p>
  {#if actions}<div class="tw-header-actions">{@render actions()}</div>{/if}
</header>
