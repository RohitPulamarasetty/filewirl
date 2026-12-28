<script lang="ts">
  /* The one Reset of a tool's settings. In every tool it puts all of them, "Save to" included,
     back to how the tool opens, keeps the chosen files and leaves the settings on screen,
     so a finished result makes way for them. It says when it is done, because settings
     that were already at their defaults do not move. */
  import { resetNote, sayReset } from "./resetNote.svelte";
  let { onreset, busy = false }: { onreset: () => void; busy?: boolean } = $props();
  function press() {
    onreset();
    sayReset();
  }
</script>

<span class="tw-reset">
  <span class="tw-reset-note" role="status">{resetNote.shown ? "Back to defaults" : ""}</span>
  <button type="button" class="tw-link" onclick={press} disabled={busy}>Reset</button>
</span>
