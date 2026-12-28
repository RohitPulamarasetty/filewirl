<script lang="ts">
  let {
    tool = "",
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
    partialNote = "",
    failure = "",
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
    /** Which tool this bar runs, where one screen serves several: "Done" belongs to the tool that finished. */
    tool?: string;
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
    /** Set by a tool whose finished run had files that failed: shown as a partial result, not a success. */
    partialNote?: string;
    /** Why the last run failed, when the tool shows the message itself. The bar must not call that run done. */
    failure?: string;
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

  // After a run ends cleanly the button shows a short confirmation before it returns to its label.
  import { untrack } from "svelte";
  import { notify, dismissKey, showWork } from "./toast.svelte";
  let finished = $state(false);
  /** Something still to fill in, such as the password a finished run has just cleared, is no failure. */
  const failed = $derived(failure || (primaryDisabled ? "" : problem));
  const stopped = $derived([problem, failure, status].some((text) => /\b(stopped|stopping|cancell?ed)\b/i.test(text)));
  let wasBusy = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (busy) { wasBusy = true; finished = false; clearTimeout(timer); }
    else if (wasBusy) {
      wasBusy = false;
      if (!untrack(() => failed || stopped || partialNote)) { finished = true; timer = setTimeout(() => (finished = false), 1800); }
    }
    return () => clearTimeout(timer);
  });
  $effect(() => { void tool; finished = false; });
  // Away from the tool, one toast follows a run from start to end, in place. While the tool is on
  // screen this bar and the result already say both, so only a failure gets a toast there.
  const runKey = "tool-run";
  let toasted = false;
  // Tools opened earlier stay mounted and share one busy flag. A run belongs to the bar that
  // was on screen when it began, or whose own notice started it again; the others stay silent.
  let running = false;
  let mine = false;
  let again = false;
  const retry = () => { again = true; onprimary(); };
  let bar = $state<HTMLElement>();
  // Watched, not asked once: someone can leave or come back while the work says nothing new.
  let inView = $state(true);
  $effect(() => {
    if (!bar) return;
    const look = new ResizeObserver(() => (inView = !!bar?.getClientRects().length));
    look.observe(bar);
    return () => look.disconnect();
  });
  const result = { label: "Show result", run: () => showWork.run?.() };
  const onScreen = () => inView && !!bar?.getClientRects().length;
  $effect(() => {
    const what = `${headline}${parts[0] ? ` → ${parts[0]}` : ""}`;
    if (busy && !running) { running = true; mine = again || onScreen(); again = false; }
    if (!busy) running = false;
    if (busy) {
      if (!mine) return;
      toasted = true;
      if (onScreen()) dismissKey(runKey);
      else notify("processing", "Working on " + what, undefined, runKey, { actions: [{ label: "Show", run: () => showWork.run?.() }], ...(progressMax > 0 ? { progress: { value: progress, max: progressMax } } : {}) });
    } else if (toasted) {
      toasted = false;
      if (stopped) dismissKey(runKey); // a choice, not a failure: the dock says it
      else if (failure && !problem && onScreen()) dismissKey(runKey); // the tool's own message is in view
      else if (failed) notify("error", "That didn’t finish", failed, runKey, primaryDisabled ? {} : { actions: [{ label: "Try again", run: retry }] });
      else if (onScreen()) dismissKey(runKey); // the page lists what was saved and what failed
      else if (partialNote) notify("partial", "Finished with some problems", partialNote, runKey, { actions: [result, ...(primaryDisabled ? [] : [{ label: "Run again", run: retry }])] });
      else notify("success", "Finished " + what, undefined, runKey, { actions: [result] });
    }
  });
  $effect(() => () => dismissKey(runKey));
  const parts = $derived(outputSummary ? outputSummary.split(" · ") : []);
  // A disabled button with a reason is something still to do; a problem while the button works is a failure.
  const needs = $derived(!!problem && !busy && primaryDisabled);
  const headline = $derived(count > 0 ? (count === 1 ? "1 file" : `${count} files`) : "Output");
</script>

{#snippet glyph()}
  {#if busy}<span class="ab-spin" aria-hidden="true"></span>
  {:else if needs}<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="10" cy="10" r="7.5"/><path d="M10 9.4v4.2M10 6.5v.1"/></svg>
  {:else if problem}<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="10" cy="10" r="7.5"/><path d="M10 6v4.5M10 13.6v.1"/></svg>
  {:else if finished}<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle class="ring" cx="10" cy="10" r="7.5"/><path class="tick" d="M6.6 10.4l2.4 2.4 4.6-5.2"/></svg>
  {:else}<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 3.5v9m0 0-3.5-3.5M10 12.5l3.5-3.5M4.5 16.5h11"/></svg>{/if}
{/snippet}
<div class="tool-action-bar" bind:this={bar} class:is-busy={busy} class:is-needs={needs} class:is-problem={!!problem && !busy && !needs} class:is-done={finished} role="group" aria-label="Tool actions">
  <div class="ab-summary" role="status" aria-live="polite">
    <span class="ab-glyph">{@render glyph()}</span>
    <div class="ab-text">
      <strong>{headline}{#if parts[0]}<span class="ab-sep" aria-hidden="true">→</span><span class="ab-format">{parts[0]}</span>{/if}</strong>
      {#if problem}<span class="ab-detail action-problem" role={problemRole} id="files-problem">{problem}</span>
        {#if status && !busy && status !== problem}<span class="ab-detail quiet" role="status">{status}</span>{/if}
      {:else if busy && status}<span class="ab-detail" role="status">{status}</span>
      {:else if status}<span class="ab-detail action-status" class:quiet={!busy && !stopped} role="status">{status}</span>
      {:else if parts.length > 1}<span class="ab-detail">{parts.slice(1).join(" · ")}</span>{/if}
    </div>
    {#if busy && progressMax > 0}
      <div class="ab-progress"><progress value={progress} max={progressMax} aria-label={progressLabel || "Processing progress"}></progress><span>{progress} of {progressMax}</span></div>
    {:else if busy}<div class="ab-progress indeterminate" aria-hidden="true"><i></i></div>{/if}
  </div>
  <div class="ab-actions action-buttons">
    {#if !busy && secondaryLabel && onsecondary}<button type="button" class="secondary" aria-label={secondaryAriaLabel || secondaryLabel} disabled={secondaryDisabled} onclick={onsecondary}>{secondaryLabel}</button>{/if}
    {#if !busy && tertiaryLabel && ontertiary}<button type="button" class="secondary" disabled={tertiaryDisabled} onclick={ontertiary}>{tertiaryLabel}</button>{/if}
    {#if busy && oncancel}<button type="button" class="secondary" aria-label={cancelAriaLabel} onclick={() => { oncancel?.(); }}>Cancel</button>{/if}
    <button type="button" class="primary" aria-label={finished ? primaryLabel : undefined} class:is-busy={busy} class:is-done={finished} disabled={primaryDisabled || busy} onclick={onprimary}><span class="label">{#if busy}<span class="spin" aria-hidden="true"></span>Working…{:else if finished}<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path class="tick" d="M3.5 8.5l3 3 6-7"/></svg>Done{:else}{primaryLabel}{/if}</span></button>
  </div>
</div>

<style>
  .label { display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
</style>
