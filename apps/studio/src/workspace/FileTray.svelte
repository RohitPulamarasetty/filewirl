<script lang="ts">
  /*
   * The file tray. Collapsed it is one slim strip: stacked thumbnails, the file
   * that matters, count and total size, Add and an expand control. Expanded it
   * opens the full file manager (select, reorder, replace, bulk actions). The
   * panel grows by animating grid rows, so the header stays still and the stage
   * below simply gives up height - nothing jumps.
   */
  import type { Snippet } from "svelte";
  import FileManager, { type ManagerItem } from "../FileManager.svelte";
  import { flip } from "svelte/animate";
  import { scale } from "svelte/transition";

  let {
    items,
    activeId = "",
    expanded = $bindable(false),
    total = "",
    ordered = false,
    busy = false,
    choosing = false,
    selectable = false,
    canReplace = true,
    takesFolders = false,
    note = "",
    confirming = false,
    extra,
    onactivate,
    onmove,
    onremove,
    onreplace,
    onadd,
    onaddfolder,
    onclear,
  }: {
    items: ManagerItem[];
    activeId?: string;
    expanded?: boolean;
    total?: string;
    ordered?: boolean;
    busy?: boolean;
    choosing?: boolean;
    selectable?: boolean;
    canReplace?: boolean;
    takesFolders?: boolean;
    note?: string;
    confirming?: boolean;
    extra?: Snippet;
    onactivate?: (id: string) => void;
    onmove: (id: string, to: number) => void;
    onremove: (ids: string[]) => void;
    onreplace?: (id: string) => void;
    onadd: () => void;
    onaddfolder?: () => void;
    onclear: () => void;
  } = $props();

  let everOpened = $state(false);
  $effect(() => { if (expanded) everOpened = true; });
  const active = $derived(items.find((i) => i.id === activeId) ?? items[0]);
  const named = $derived(!(selectable && items.length > 1));
  const label = $derived(items.length === 1 ? active?.name : named ? `${active?.name} and ${items.length - 1} more` : `${items.length} files`);
</script>

<section class="tw-tray" class:open={expanded} aria-label="Chosen files">
  <div class="tw-tray-bar">
    <button type="button" class="tw-tray-toggle" onclick={() => (expanded = !expanded)} aria-expanded={expanded} aria-controls="files-management" aria-label={`${expanded ? "Hide files" : `Manage files (${items.length})`}: ${label}`}>
      <span class="tw-stack" aria-hidden="true">
        {#each items.slice(0, 3) as item, i (item.id)}
          <b class="tw-tile" style={`--i:${i}`} data-kind={item.kind}>{#if item.thumb}<img src={item.thumb} alt="" />{:else}{item.kind.slice(0, 4)}{/if}</b>
        {/each}
      </span>
      <span class="tw-tray-text"><strong title={label}>{label}</strong><small>{items.length === 1 ? active?.meta : named ? `${items.length} files${total ? ` · ${total}` : ""}` : total || ""}</small></span>
      <svg class="tw-chev" viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 4.5l3 3 3-3" /></svg>
    </button>

    {#if !expanded && selectable && items.length > 1}
      <div class="tw-pick" role="group" aria-label="Choose the file to preview">
        {#each items.slice(0, 6) as item (item.id)}
          <button type="button" class="tw-pick-chip" class:active={item.id === activeId} aria-pressed={item.id === activeId} title={`Preview ${item.name}`} onclick={() => onactivate?.(item.id)} animate:flip={{ duration: 180 }} in:scale={{ duration: 160, start: 0.9 }}>
            {item.name}
          </button>
        {/each}
        {#if items.length > 6}<span class="tw-more">+{items.length - 6}</span>{/if}
      </div>
    {/if}

    <div class="tw-tray-actions">
      <button type="button" class="tw-btn" onclick={onadd} disabled={busy || choosing}>
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M8 3v10M3 8h10" /></svg><span class="tw-add-label">{choosing ? "Opening chooser…" : "Add files"}</span>
      </button>
      {#if takesFolders && onaddfolder}<button type="button" class="tw-icon-btn" onclick={onaddfolder} disabled={busy || choosing} aria-label="Add folder" title="Add folder">
        <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" aria-hidden="true"><path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h2.6l1.4 1.5h5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z" /></svg></button>{/if}
      <button type="button" class="tw-icon-btn" class:confirm={confirming} onclick={onclear} onblur={() => {}} disabled={busy || choosing} aria-label={confirming ? "Discard and clear" : "Clear all files"} title={confirming ? "Discard and clear" : "Clear all"}>
        <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M3.5 4.5h9M6.5 4.5V3h3v1.5M5 4.5l.5 8h5l.5-8" /></svg></button>
    </div>
  </div>
  <div class="tw-tray-panel" inert={!expanded}>
    <div class="tw-tray-inner" id="files-management">
      {#if everOpened}
        <FileManager {items} {activeId} {ordered} {busy} {canReplace} {note} {onactivate} {onmove} {onremove} {onreplace} />
        {#if extra}{@render extra()}{/if}
      {/if}
    </div>
  </div>
</section>
