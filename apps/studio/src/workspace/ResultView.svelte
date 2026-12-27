<script lang="ts">
  /*
   * What a finished run shows: what was saved, how big, where, and what to do
   * next. Replaces the settings until the person chooses to change them.
   */
  import type { Snippet } from "svelte";
  type Output = { id: string; name: string; bytes: number; directory?: boolean };
  let {
    outputs,
    size,
    change = "",
    notices = [],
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
    preview?: Snippet;
    openLabel?: string;
    onopen: (id: string) => void;
    onreveal: (id: string) => void;
    onagain: () => void;
  } = $props();
  /** Rows shown; a long list is opened in steps. */
  let limit = $state(50);
  const one = $derived(outputs.length === 1);
  const sizeOf = (n: number) => (n >= 1048576 ? `${(n / 1048576).toFixed(1)} MB` : n >= 1024 ? `${Math.round(n / 1024)} KB` : `${n} B`);
  const ext = (name: string) => (name.includes(".") ? name.split(".").pop()!.slice(0, 4).toUpperCase() : "");
</script>

<div class="tw-result" role="status">
  <div class="tw-result-head">
    <span class="tw-check" aria-hidden="true"><svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><circle class="ring" cx="12" cy="12" r="10" /><path class="tick" d="M7 12.5l3.2 3.2L17 8.8" /></svg></span>
    <div>
      <h2>{one ? "Saved" : `${outputs.length} files saved`}</h2>
      <p>{size}{change ? ` · ${change}` : ""}</p>
    </div>
  </div>
  {#if preview}<div class="tw-result-preview">{@render preview()}</div>{/if}
  {#each notices as notice}<p class="tw-note">{notice}</p>{/each}
  <ul class="tw-outputs">
    {#each outputs.slice(0, limit) as output (output.id)}
      <li>
        <span class="tw-out-tile" aria-hidden="true">{output.directory ? "DIR" : ext(output.name)}</span>
        <span class="tw-out-text"><strong class="tw-out-name" title={output.name}>{output.name}</strong><small>{output.directory ? "Folder" : sizeOf(output.bytes)}</small></span>
        <span class="tw-out-actions">
          <button class="tw-btn" onclick={() => onopen(output.id)}>{output.directory ? "Open folder" : openLabel}</button>
          <button class="tw-btn" onclick={() => onreveal(output.id)} aria-label={`Show ${output.name} in its folder`} title="Show in folder">Show</button>
        </span>
      </li>
    {/each}
  </ul>
  {#if outputs.length > limit}<button class="tw-btn tw-more-results" onclick={() => (limit += 100)}>Show {Math.min(100, outputs.length - limit)} more of {outputs.length}</button>{/if}
  <button class="tw-btn tw-again" onclick={onagain}>Change settings and run again</button>
</div>
