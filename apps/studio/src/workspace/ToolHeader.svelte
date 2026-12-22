<script lang="ts">
  /* Identity of the open tool, with room for tool-level actions on the right. */
  import type { Snippet } from "svelte";
  import OperationIcon from "../OperationIcon.svelte";
  let { icon, title, description, actions }: { icon: string; title: string; description: string; actions?: Snippet } = $props();
</script>

<header class="tw-header" title={description}>
  <span class="tw-header-icon"><OperationIcon kind={icon} size={40} /></span>
  <div class="tw-header-text">
    <h1 tabindex="-1">{title}</h1>
    <p>{description}</p>
  </div>
  {#if actions}<div class="tw-header-actions">{@render actions()}</div>{/if}
</header>
