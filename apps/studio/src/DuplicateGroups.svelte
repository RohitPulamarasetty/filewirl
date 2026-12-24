<script lang="ts">
  import { formatBytes } from "./pdfPages";
  import Segmented from "./controls/Segmented.svelte";

  type Item = { id: string; name: string; bytes: number; kind: string; thumb?: string };
  type Group = { identical: boolean; files: number[]; folders?: string[] };
  /** Files that belong together. Only shows them; nothing here removes a file. */
  let { groups, items, onreveal }: { groups: Group[]; items: (Item | undefined)[]; onreveal: (id: string) => void } = $props();

  let only = $state<"all" | "identical" | "similar">("all");
  const mixed = $derived(groups.some((g) => g.identical) && groups.some((g) => !g.identical));
  const shown = $derived(groups.filter((g) => only === "all" || g.identical === (only === "identical")));
  const spare = $derived(groups.filter((g) => g.identical).reduce((s, g) => s + (items[g.files[0]]?.bytes ?? 0) * (g.files.length - 1), 0));
  const same = $derived(groups.filter((g) => g.identical).length);
</script>

{#if !groups.length}
  <div class="none" role="status"><strong>No duplicates</strong><p>Every file here is different.</p></div>
{:else}
  <p class="lead" role="status">{same ? `${same} ${same === 1 ? "group" : "groups"} of identical files. The extra copies take up ${formatBytes(spare)}.` : "No identical files, but some pictures look alike."}</p>
  {#if mixed}
    <div class="filter"><Segmented label="Show" hideLabel bind:value={only} options={[{ value: "all", label: "All" }, { value: "identical", label: "Identical" }, { value: "similar", label: "Look alike" }]} /></div>
  {/if}
  <ul class="groups">
    {#each shown.slice(0, 200) as group, g}
      <li>
        <h3><span class="tag" class:alike={!group.identical}>{group.identical ? "Identical" : "Look alike"}</span>{group.files.length} files{group.identical ? `, ${formatBytes(items[group.files[0]]?.bytes ?? 0)} each` : ""}</h3>
        <ul>
          {#each group.files as index, n (index)}
            {@const item = items[index]}
            {#if item}
              <li class="file">
                <span class="tile">{#if item.thumb}<img src={item.thumb} alt="" />{:else}{item.kind.slice(0, 4)}{/if}</span>
                <span class="text"><strong title={item.name}>{item.name}</strong><small>{[group.folders?.[n] && `in ${group.folders[n]}`, !group.identical && formatBytes(item.bytes)].filter(Boolean).join(" · ")}</small></span>
                <button type="button" onclick={() => onreveal(item.id)} aria-label={`Show ${item.name} in its folder, group ${g + 1}`}>Show</button>
              </li>
            {/if}
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
  {#if shown.length > 200}<p class="help">The first 200 groups are shown. The saved list has all of them.</p>{/if}
{/if}

<style>
  .lead { margin: 0; font-size: var(--t-lg); font-weight: 560; color: var(--fw-ink); }
  .none { display: grid; place-items: center; align-content: center; gap: 4px; min-height: 220px; color: var(--fw-ink); }
  .none strong { font-size: var(--t-lg); }
  .none p { margin: 0; color: var(--fw-muted); }
  .filter { max-width: 340px; }
  ul { list-style: none; margin: 0; padding: 0; }
  .groups { display: grid; gap: 14px; }
  .groups > li { padding: 14px; border-radius: var(--r-lg); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); }
  h3 { display: flex; align-items: center; gap: 10px; margin: 0 0 8px; font-size: var(--t-sm); font-weight: 600; color: var(--fw-muted); }
  .tag { padding: 2px 10px; border-radius: var(--r-xs); background: color-mix(in srgb, var(--fw-accent) 14%, transparent); color: var(--fw-ink); font-size: var(--t-xs); font-weight: 650; }
  .tag.alike { background: color-mix(in srgb, #d9822b 18%, transparent); }
  .file { display: flex; align-items: center; gap: 12px; padding: 8px 0; }
  .file + .file { border-top: 1px solid var(--hairline); }
  .tile { flex: none; display: grid; place-items: center; width: 44px; height: 44px; border-radius: 10px; overflow: hidden; background: var(--accent-wash); font-size: var(--t-2xs); font-weight: 700; color: var(--fw-ink); }
  .tile img { width: 100%; height: 100%; object-fit: cover; }
  .text { flex: 1; min-width: 0; display: grid; }
  .text strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-md); font-weight: 600; color: var(--fw-ink); }
  .text small { color: var(--fw-muted); font-size: var(--t-sm); }
  .file button { min-height: 32px; padding: 0 12px; border: 0; border-radius: var(--r-sm, 8px); background: var(--fw-sunken); color: var(--fw-ink); font: inherit; font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .file button:hover { background: var(--hover); }
</style>
