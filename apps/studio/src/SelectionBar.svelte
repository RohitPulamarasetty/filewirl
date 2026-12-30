<script module lang="ts">
  /** A chosen file, as a section page shows it. */
  export type SelectedItem = { id: string; name: string; kind: string; meta: string; thumb?: string };
</script>

<script lang="ts">
  /*
   * What is chosen, at the top of every section page: Images, PDF, Documents and the rest.
   * It says how many files are chosen, opens the list, and adds or clears. With nothing
   * chosen only Add is there. The list itself is SelectionList, below the heading.
   */
  import type { Snippet } from "svelte";
  let { items, one, many, open = $bindable(false), busy = false, choosing = false, confirming = false, picture, onadd, onaddfolder, onclear }: {
    items: SelectedItem[];
    /** "image" and "images". */
    one: string;
    many: string;
    open?: boolean;
    busy?: boolean;
    choosing?: boolean;
    /** Clearing would drop unsaved work, so it is asked once more. */
    confirming?: boolean;
    picture?: Snippet<[string]>;
    onadd: () => void;
    onaddfolder?: () => void;
    onclear: () => void;
  } = $props();
  const count = $derived(`${items.length} ${items.length === 1 ? one : many} selected`);
</script>

<div class="selection-bar">
  {#if items.length}
    <button class="selection-summary" aria-expanded={open} aria-controls="selection-details" aria-label={items.length === 1 ? `${count}: ${items[0].name}` : count} title={items.slice(0, 20).map((f) => f.name).join("\n")} onclick={() => (open = !open)}>
      <span class="selection-stack" aria-hidden="true">{#each items.slice(0, 3) as item (item.id)}{#if picture}{@render picture(item.id)}{:else if item.thumb}<img src={item.thumb} alt="" />{:else}<b class="selection-kind">{item.kind.slice(0, 4)}</b>{/if}{/each}</span>
      <span class="selection-label">{items.length === 1 ? items[0].name : count}</span><span class="chevron" aria-hidden="true">{open ? "▴" : "▾"}</span>
    </button>
    <button class="text-link" onclick={onclear} disabled={busy || choosing}>{confirming ? "Discard and clear" : "Clear"}</button>
  {/if}
  {#if onaddfolder}<button class="secondary" onclick={onaddfolder} disabled={busy || choosing}>+ Add folder</button>{/if}
  <button class="choose" onclick={onadd} disabled={busy || choosing}>{choosing ? "Opening chooser…" : `+ Add ${many}`}</button>
</div>
