<script lang="ts">
  /**
   * ⌘K / Ctrl+K from anywhere in Studio. A modal dialog keeps focus inside
   * while it is open and returns it to where the user was afterwards.
   */
  import { tick } from "svelte";
  import ToolSearch, { type Destination } from "./ToolSearch.svelte";
  import type { SearchParams } from "./search";
  let {
    open = $bindable(false),
    disabled = false,
    selected = [],
    onselect,
    onnavigate,
  } = $props<{
    open?: boolean;
    disabled?: boolean;
    selected?: string[];
    onselect: (id: string, params?: SearchParams) => void;
    onnavigate: (to: Destination, query?: string) => void;
  }>();
  let dialog: HTMLDialogElement;
  let input = $state<HTMLInputElement>();
  let query = $state("");
  let returnTo: Element | null = null;
  /** After a choice the new page takes focus; only a dismissal returns it. */
  let chose = false;
  $effect(() => {
    if (open && !dialog.open) {
      returnTo = document.activeElement;
      chose = false;
      dialog.showModal();
      void tick().then(() => input?.focus());
    } else if (!open && dialog.open) dialog.close();
  });
  function closed() {
    // A close event can arrive after the palette was reopened; only a real close counts.
    if (dialog.open) return;
    open = false;
    query = "";
    if (!chose && returnTo instanceof HTMLElement && returnTo.isConnected) returnTo.focus();
  }
</script>

<dialog
  bind:this={dialog}
  class="command-palette"
  aria-label="Search Filewirl"
  onclose={closed}
  oncancel={(e) => { e.preventDefault(); open = false; }}
  onclick={(e) => { if (e.target === dialog) open = false; }}
>
  {#if open}<ToolSearch
      variant="palette"
      bind:query
      bind:input
      {disabled}
      {selected}
      onselect={(id, params) => { chose = true; open = false; onselect(id, params); }}
      onnavigate={(to, q) => { chose = true; open = false; onnavigate(to, q); }}
      onclose={() => (open = false)}
    />{/if}
</dialog>
