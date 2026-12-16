<!--
  The shared frame of one setting: label, control, then help, the reason it is
  unavailable, or what is wrong with its value. Controls put `ids.help` in
  aria-describedby.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  let {
    label,
    for: target,
    help = "",
    reason = "",
    error = "",
    noteId,
    inline = false,
    hideLabel = false,
    disabled = false,
    children,
  }: {
    label: string;
    /** Id of the native control, when the label should focus it. */
    for?: string;
    help?: string;
    /** Why the control is unavailable; replaces the help while it is. */
    reason?: string;
    error?: string;
    noteId: string;
    /** Label and control share a row when both fit. */
    inline?: boolean;
    hideLabel?: boolean;
    disabled?: boolean;
    children: Snippet;
  } = $props();
</script>

<div class="field" class:inline class:disabled>
  {#if !hideLabel}
    {#if target}<label class="field-label" for={target}>{label}</label>
    {:else}<span class="field-label" aria-hidden="true">{label}</span>{/if}
  {/if}
  <div class="field-control">{@render children()}</div>
  {#if error}<p class="field-error" id={noteId} role="status">{error}</p>
  {:else if reason || help}<p class="field-help" id={noteId}>{reason || help}</p>{/if}
</div>
