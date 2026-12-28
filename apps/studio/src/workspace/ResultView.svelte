<script lang="ts">
  /*
   * What a finished run shows: what was saved, how big, where, and what to do
   * next. Replaces the settings until the person chooses to change them.
   */
  import type { Snippet } from "svelte";
  import ShowResult from "./ShowResult.svelte";
  type Output = { id: string; name: string; bytes: number; directory?: boolean };
  let {
    outputs,
    size,
    change = "",
    notices = [],
    failures = [],
    preview,
    openLabel = "Open",
    onopen,
    onreveal,
    onagain,
  }: {
    outputs: Output[];
    size: string;
    change?: string;
    notices?: string[];
    /** Files of the batch that could not be processed, and why. */
    failures?: { name: string; message: string }[];
    preview?: Snippet;
    openLabel?: string;
    onopen: (id: string) => void;
    onreveal: (id: string) => void;
    onagain: () => void;
  } = $props();
  /** Rows shown; a long list is opened in steps. */
  let limit = $state(50);
  const one = $derived(outputs.length === 1);
  const sizeOf = (n: number) => (n >= 999_500 ? `${(n / 1_000_000).toFixed(1)} MB` : n >= 1000 ? `${Math.round(n / 1000)} KB` : `${n} B`);
  const ext = (name: string) => (name.includes(".") ? name.split(".").pop()!.slice(0, 4).toUpperCase() : "");
</script>

<ShowResult />
<div class="tw-result" role="status">
  <div class="tw-result-head" class:is-partial={!!failures.length}>
    <span class="tw-check" aria-hidden="true"><svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle class="ring" cx="12" cy="12" r="10" />{#if failures.length}<path d="M12 7v6M12 16.6v.1" />{:else}<path class="tick" d="M7 12.5l3.2 3.2L17 8.8" />{/if}</svg></span>
    <div>
      <h2>{failures.length ? `${outputs.length} saved, ${failures.length} failed` : one ? "Saved" : `${outputs.length} files saved`}</h2>
      <p>{size}{change ? ` · ${change}` : ""}</p>
    </div>
  </div>
  {#if failures.length}
    <div class="tw-failures" role="alert">
      <strong>{failures.length === 1 ? "1 file could not be processed" : `${failures.length} files could not be processed`}</strong>
      <ul>{#each failures.slice(0, limit) as failure}<li><b title={failure.name}>{failure.name}</b><span>{failure.message}</span></li>{/each}</ul>
      {#if failures.length > limit}<p>And {failures.length - limit} more.</p>{/if}
    </div>
  {/if}
  {#if preview && !failures.length}<div class="tw-result-preview">{@render preview()}</div>{/if}
  {#each notices as notice}<p class="tw-note">{notice}</p>{/each}
  <ul class="tw-outputs">
    {#each outputs.slice(0, limit) as output (output.id)}
      <li>
        <span class="tw-out-tile" aria-hidden="true">{output.directory ? "DIR" : ext(output.name)}</span>
        <span class="tw-out-text"><strong class="tw-out-name" title={output.name}>{output.name}</strong><small>{output.directory ? "Folder" : sizeOf(output.bytes)}</small></span>
        <span class="tw-out-actions">
          <button class="tw-btn" onclick={() => onopen(output.id)} aria-label={`${output.directory ? "Open folder" : openLabel}: ${output.name}`}>{output.directory ? "Open folder" : openLabel}</button>
          <button class="tw-btn" onclick={() => onreveal(output.id)} aria-label={`Show ${output.name} in its folder`} title="Show in folder">Show</button>
        </span>
      </li>
    {/each}
  </ul>
  {#if outputs.length > limit}<button class="tw-btn tw-more-results" onclick={() => (limit += 100)}>Show {Math.min(100, outputs.length - limit)} more of {outputs.length}</button>{/if}
  <!-- After a partial run, what did and did not work comes before a look at it. -->
  {#if preview && failures.length}<div class="tw-result-preview">{@render preview()}</div>{/if}
  <button class="tw-btn tw-again" onclick={onagain}>Change settings and run again</button>
</div>
