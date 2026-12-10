<script lang="ts">
  // The one upload screen every tool shows before anything is chosen.
  import type { Snippet } from "svelte";
  import OperationIcon, { operationHue } from "./OperationIcon.svelte";
  let { icon, title, label, hovering = false, text = "or choose from your computer. Everything happens offline, and originals are never changed.", note, actions }: {
    icon: string;
    /** What the screen says when nothing is being dragged over it. */
    title: string;
    label: string;
    hovering?: boolean;
    text?: string;
    /** Formats and limits. */
    note?: string;
    actions: Snippet;
  } = $props();
</script>

<section class="tool-empty" aria-label={label} style={`--op:${operationHue[icon] ?? operationHue.convert}`}>
  <div class="empty-drop" class:ready={hovering}>
    <OperationIcon kind={icon} size={64} />
    <h2>{hovering ? "Drop to add" : title}</h2>
    <p>{text}</p>
    <div class="empty-actions">{@render actions()}</div>
    {#if note}<p class="empty-formats">{note}</p>{/if}
  </div>
</section>
