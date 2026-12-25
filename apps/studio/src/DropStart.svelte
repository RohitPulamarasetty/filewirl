<script lang="ts">
  // The one upload screen every tool shows before anything is chosen. It is the loaded workspace with
  // nothing in it yet: a file bar, a drop area that fills the workspace, the settings column waiting
  // for files, and the action bar. When files arrive the real workspace takes the same places.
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

  /** "Opens MP4, MOV" or "JPEG · PNG" become format chips; anything longer stays a sentence. */
  const chips = $derived.by(() => {
    if (!note) return [];
    const parts = note.replace(/^Opens\s+/i, "").replace(/\.$/, "").split(/\s*[·,]\s*/).filter(Boolean);
    return parts.length >= 2 && parts.length <= 20 && parts.every((p) => p.length <= 12 && !/\s{2}/.test(p)) ? parts : [];
  });
</script>

<section class="tool-empty" aria-label={label} style={`--op:${operationHue[icon] ?? operationHue.convert}`}>
  <div class="empty-shell">
    <div class="empty-main">
      <div class="empty-filebar" aria-hidden="true">
        <span class="empty-filebar-icon"><OperationIcon kind={icon} size={28} /></span>
        <strong>Files</strong><span class="empty-count">0</span>
        <span class="empty-filebar-note">No files yet</span>
      </div>
      <div class="empty-drop" class:ready={hovering}>
        <OperationIcon kind={icon} size={64} />
        <h2>{hovering ? "Drop to add" : title}</h2>
        <p>{text}</p>
        <div class="empty-actions">{@render actions()}</div>
        {#if chips.length}
          <ul class="empty-chips" aria-label="Supported formats">{#each chips as c}<li>{c}</li>{/each}</ul>
        {:else if note}<p class="empty-formats">{note}</p>{/if}
        <p class="empty-local" title="Files are opened, converted and saved on this computer. Nothing is uploaded, and your originals are never changed.">
          <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.2" y="7" width="9.6" height="6.4" rx="1.6" /><path d="M5.4 7V5.4a2.6 2.6 0 0 1 5.2 0V7" /></svg>
          Processed on this device · originals are never changed
        </p>
      </div>
    </div>
    <aside class="empty-settings" aria-hidden="true">
      <div class="empty-settings-head">Settings</div>
      <div class="skeleton-group"><i style="width:38%"></i><b></b></div>
      <div class="skeleton-group"><i style="width:30%"></i><b class="tall"></b></div>
      <div class="skeleton-group"><i style="width:44%"></i><b></b></div>
      <div class="skeleton-group"><i style="width:34%"></i><b></b></div>
      <p>This tool’s settings appear here once you add files.</p>
    </aside>
    <div class="empty-footer" aria-hidden="true">
      <span>Add one or more files to start.</span>
      <button type="button" tabindex="-1" disabled>Start</button>
    </div>
  </div>
</section>
