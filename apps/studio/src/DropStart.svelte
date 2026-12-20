<script lang="ts">
  // The one upload screen every tool shows before anything is chosen.
  import type { Snippet } from "svelte";
  import OperationIcon, { operationHue } from "./OperationIcon.svelte";
  let { icon, title, label, hovering = false, text = "or choose from your computer.", note, actions }: {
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
    <p class="empty-local" title="Files are opened, converted and saved on this computer. Nothing is uploaded, and your originals are never changed.">
      <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.2" y="7" width="9.6" height="6.4" rx="1.6" /><path d="M5.4 7V5.4a2.6 2.6 0 0 1 5.2 0V7" /></svg>
      Processed on this device
    </p>
  </div>
</section>
