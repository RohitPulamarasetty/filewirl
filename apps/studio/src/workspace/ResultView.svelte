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
    onopen,
    onreveal,
    onagain,
  }: {
    outputs: Output[];
    size: string;
    change?: string;
    notices?: string[];
    preview?: Snippet;
    onopen: (id: string) => void;
    onreveal: (id: string) => void;
    onagain: () => void;
  } = $props();
  const one = $derived(outputs.length === 1);
</script>

<div class="tw-result" role="status">
  <div class="tw-result-head">
    <span class="tw-check" aria-hidden="true"><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path class="tick" d="M4.5 10.5l3.5 3.5 7.5-8.5" /></svg></span>
    <div>
      <h2>{one ? "Saved" : `${outputs.length} files saved`}</h2>
      <p>{size}{change ? ` · ${change}` : ""}</p>
    </div>
  </div>
  {#if preview}<div class="tw-result-preview">{@render preview()}</div>{/if}
  {#each notices as notice}<p class="tw-note">{notice}</p>{/each}
  <ul class="tw-outputs">
    {#each outputs.slice(0, 50) as output (output.id)}
      <li>
        <span class="tw-out-name" title={output.name}>{output.name}</span>
        <button class="tw-btn" onclick={() => onopen(output.id)}>{output.directory ? "Open folder" : "Open"}</button>
        <button class="tw-btn" onclick={() => onreveal(output.id)}>Show</button>
      </li>
    {/each}
  </ul>
  {#if outputs.length > 50}<p class="tw-note">And {outputs.length - 50} more, saved in the same place.</p>{/if}
  <button class="tw-btn tw-again" onclick={onagain}>Change settings and run again</button>
</div>
