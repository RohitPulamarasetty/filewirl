<script lang="ts">
  let {
    primaryLabel,
    primaryDisabled = false,
    busy = false,
    count = 0,
    outputSummary = "",
    status = "",
    problem = "",
    problemRole = "status",
    progress = 0,
    progressMax = 0,
    progressLabel = "",
    secondaryLabel = "",
    secondaryDisabled = false,
    tertiaryLabel = "",
    tertiaryDisabled = false,
    secondaryAriaLabel = "",
    cancelAriaLabel = "Cancel",
    onprimary,
    onsecondary,
    ontertiary,
    oncancel,
  }: {
    primaryLabel: string;
    primaryDisabled?: boolean;
    busy?: boolean;
    count?: number;
    outputSummary?: string;
    status?: string;
    problem?: string;
    problemRole?: "status" | "alert";
    progress?: number;
    progressMax?: number;
    progressLabel?: string;
    secondaryLabel?: string;
    secondaryDisabled?: boolean;
    tertiaryLabel?: string;
    tertiaryDisabled?: boolean;
    secondaryAriaLabel?: string;
    cancelAriaLabel?: string;
    onprimary: () => void;
    onsecondary?: () => void;
    ontertiary?: () => void;
    oncancel?: () => void;
  } = $props();
</script>

<div class="tool-action-bar" role="group" aria-label="Tool actions">
  <div class="action-context" aria-live="polite">
    <strong>{count === 1 ? "1 file" : `${count} files`}</strong>
    {#if outputSummary}<span class="output-summary">{outputSummary}</span>{/if}
    {#if problem}<span class="action-problem" role={problemRole} id="files-problem">{problem}</span>{/if}
    {#if status}<span class="action-status" role="status">{status}</span>{/if}
    {#if busy && progressMax > 0}
      <progress value={progress} max={progressMax} aria-label={progressLabel || "Processing progress"}></progress>
      {#if progressLabel}<span>{progressLabel}</span>{/if}
    {/if}
  </div>
  <div class="action-buttons">
    {#if !busy && secondaryLabel && onsecondary}<button type="button" class="secondary" aria-label={secondaryAriaLabel || secondaryLabel} disabled={secondaryDisabled} onclick={onsecondary}>{secondaryLabel}</button>{/if}
    {#if !busy && tertiaryLabel && ontertiary}<button type="button" class="secondary" disabled={tertiaryDisabled} onclick={ontertiary}>{tertiaryLabel}</button>{/if}
    {#if busy && oncancel}<button type="button" class="secondary" aria-label={cancelAriaLabel} onclick={() => { oncancel?.(); }}>Cancel</button>{/if}
    <button type="button" class="primary" disabled={primaryDisabled || busy} onclick={onprimary}>{busy ? "Working…" : primaryLabel}</button>
  </div>
</div>

<style>
  .tool-action-bar { position: sticky; bottom: 0; z-index: 8; display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px 16px; min-width: 0; padding: 12px 16px; border-top: 1px solid var(--line); background: var(--surface); box-shadow: 0 -8px 24px rgb(0 0 0 / .06); }
  .action-context { flex: 1 1 240px; display: flex; align-items: center; flex-wrap: wrap; gap: 5px 12px; min-width: 0; color: var(--muted); font-size: var(--t-sm, 13px); }
  .action-context strong { color: var(--ink); font-weight: 650; white-space: nowrap; }
  .output-summary { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .action-problem { color: var(--danger, #ad3030); }
  progress { width: min(140px, 35vw); height: 5px; accent-color: var(--accent); }
  .action-buttons { display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 8px; flex: 0 1 auto; max-width: 100%; }
  button { min-height: 38px; padding: 0 16px; border-radius: 8px; font: inherit; font-weight: 650; cursor: pointer; }
  button.primary { min-width: 128px; border: 1px solid var(--accent); background: var(--accent); color: white; }
  .tool-action-bar .action-buttons button.secondary { border: 1px solid var(--line); background: var(--surface); color: var(--ink); overflow: hidden; overflow-wrap: anywhere; white-space: normal; line-height: 1.25; padding-block: 6px; }
  button:hover:not(:disabled) { filter: brightness(.96); }
  button:active:not(:disabled) { transform: translateY(1px); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  button:disabled { cursor: not-allowed; opacity: .55; }
  @media (max-width: 620px) { .tool-action-bar { align-items: stretch; flex-direction: column; gap: 8px; } .action-buttons { width: 100%; flex-wrap: wrap; } .tool-action-bar .action-buttons button { flex: 1 1 0; min-width: 0; padding-inline: 8px; white-space: normal; } .tool-action-bar .action-buttons button.primary { flex-basis: 100%; } }
  @media (prefers-reduced-motion: reduce) { button:active:not(:disabled) { transform: none; } }
</style>
