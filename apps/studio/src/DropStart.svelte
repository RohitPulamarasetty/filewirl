<script lang="ts">
  // What every tool shows before a file is chosen: where to put files and what it
  // opens. The loaded workspace takes the same place once files arrive.
  import type { Snippet } from "svelte";
  import Orbit from "./Orbit.svelte";
  let { title, label, hovering = false, text = "or choose from your computer.", note, actions }: {
    /** What the screen says when nothing is being dragged over it. */
    title: string;
    label: string;
    hovering?: boolean;
    text?: string;
    /** Formats and limits. */
    note?: string;
    actions: Snippet;
  } = $props();

  /** "Opens MP4, MOV" or "JPEG · PNG" is a list of formats; anything longer stays a sentence. */
  const formats = $derived.by(() => {
    if (!note) return "";
    const parts = note.replace(/^Opens\s+/i, "").replace(/\.$/, "").split(/\s*[·,]\s*/).filter(Boolean);
    return parts.length >= 2 && parts.every((p) => p.length <= 12) ? parts.join(", ") : "";
  });
</script>

<section class="tool-empty" class:ready={hovering} aria-label={label}>
  <Orbit state={hovering ? "hover" : "idle"} width={184} />
  <h2>{hovering ? "Drop to add" : title}</h2>
  <p>{text}</p>
  <div class="empty-actions">{@render actions()}</div>
  {#if note}<p class="empty-note">{formats ? `Opens ${formats}` : note}</p>{/if}
</section>
