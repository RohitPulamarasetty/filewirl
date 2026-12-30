<script lang="ts">
  /* The list the selection bar opens: name, details, and a button to take one file off it. */
  import type { Snippet } from "svelte";
  import type { SelectedItem } from "./SelectionBar.svelte";
  let { items, label, busy = false, picture, onremove }: { items: SelectedItem[]; label: string; busy?: boolean; picture?: Snippet<[string]>; onremove: (id: string) => void } = $props();
</script>

<ul id="selection-details" class="selection-details" aria-label={label}>
  {#each items as item (item.id)}<li>
    {#if picture}{@render picture(item.id)}{:else if item.thumb}<img src={item.thumb} alt="" />{:else}<b class="selection-kind" aria-hidden="true">{item.kind.slice(0, 4)}</b>{/if}
    <span class="selection-name" title={item.name}>{item.name}</span>
    <span class="selection-meta">{item.meta}</span>
    <button class="selection-remove" aria-label={`Remove ${item.name} from the selection`} title="Remove from selection (the file stays on your computer)" onclick={() => onremove(item.id)} disabled={busy}>×</button>
  </li>{/each}
</ul>
