<script lang="ts" module>
  export type Crumb = {
    label: string;
    title?: string;
    /** A crumb you can go back to. */
    onclick?: () => void;
    disabled?: boolean;
    /** The current page as a switcher between sibling tools. */
    switcher?: { label: string; value: string; options: { value: string; label: string }[]; searchable?: boolean; disabled?: boolean; onchange: (id: string) => void };
  };
</script>

<script lang="ts">
  /*
   * Contextual top bar: sidebar toggle, history, and a breadcrumb described as data.
   * Pages and tools supply `crumbs`; the last one is the current page.
   */
  import ChoiceSelect from "../ChoiceSelect.svelte";
  import type { Snippet } from "svelte";
  let {
    crumbs,
    collapsed,
    modKey,
    canBack,
    canForward,
    onToggle,
    onBack,
    onForward,
    toggleButton = $bindable<HTMLButtonElement | undefined>(),
    status,
  }: {
    crumbs: Crumb[];
    collapsed: boolean;
    modKey: string;
    canBack: boolean;
    canForward: boolean;
    onToggle: () => void;
    onBack: () => void;
    onForward: () => void;
    toggleButton?: HTMLButtonElement | undefined;
    status?: Snippet;
  } = $props();
</script>

<header class="topbar">
  <button bind:this={toggleButton} class="sidebar-toggle" aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"} title={`Toggle sidebar (${modKey} \\)`} aria-controls="studio-navigation" aria-expanded={!collapsed} onclick={onToggle}>
    <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><rect x="2" y="3" width="16" height="14" rx="3" /><path d="M7 3v14" /></svg>
  </button>
  <div class="history-actions">
    <button aria-label="Go back" title={`Go back (${modKey} [)`} onclick={onBack} disabled={!canBack}><svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" /></svg></button>
    <button aria-label="Go forward" title={`Go forward (${modKey} ])`} onclick={onForward} disabled={!canForward}><svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg></button>
  </div>
  <nav class="breadcrumb" aria-label="Location">
    {#each crumbs as crumb, i (i)}
      {#if i > 0}<svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m6 4 4 4-4 4" /></svg>{/if}
      {#if crumb.switcher}
        <span class="crumb-switch" aria-current="page"><ChoiceSelect label={crumb.switcher.label} value={crumb.switcher.value} searchable={crumb.switcher.searchable} quiet disabled={crumb.switcher.disabled} options={crumb.switcher.options} onchange={crumb.switcher.onchange} /></span>
      {:else if crumb.onclick && i < crumbs.length - 1}
        <button class="crumb" title={crumb.title} onclick={crumb.onclick} disabled={crumb.disabled}>{crumb.label}</button>
      {:else}
        <span aria-current="page">{crumb.label}</span>
      {/if}
    {/each}
  </nav>
  {@render status?.()}
</header>
