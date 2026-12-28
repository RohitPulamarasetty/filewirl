<script lang="ts">
  /** A preview that couldn't be made: why, what it means for the file, and another try. */
  let { text, note = "The file can still be processed.", onretry }: { text: string; note?: string; onretry: () => void } = $props();
</script>

<div class="preview-problem" role="status">
  <svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 3h7l5 5v13H7z" /><path d="M14 3v5h5M10 14h6M10 17h4" /></svg>
  <p>{text}</p>
  {#if note}<small>{note}</small>{/if}
  <button type="button" onclick={onretry}>Try again</button>
</div>

<style>
  .preview-problem { display: grid; justify-items: center; gap: 8px; margin: auto; padding: 24px 16px; color: var(--fw-muted); text-align: center; }
  p { margin: 0; max-width: 46ch; color: var(--fw-ink); }
  small { font-size: var(--t-xs, 12px); }
  button { padding: 6px 14px; border: 1px solid var(--hairline); border-radius: var(--r-sm, 8px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); cursor: pointer; }
  button:hover { background: var(--hover); }
</style>
