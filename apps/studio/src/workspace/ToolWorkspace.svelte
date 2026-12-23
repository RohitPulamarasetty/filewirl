<script lang="ts">
  /*
   * The one tool-workspace layout. Every tool family composes it:
   *
   *   top      tool identity on the left, the file tray beside it (one row when it fits)
   *   notices  errors and set-aside files (optional)
   *   stage    preview / editor surface (optional; tools without one centre the settings)
   *   settings contextual settings, or the result after a run
   *   footer   persistent output summary and primary action
   *
   * Wide windows: stage and settings side by side, settings collapsible so the
   * preview can take the full width. Narrow windows: settings become a drawer.
   */
  import type { Snippet } from "svelte";
  let {
    wsHeader: header,
    wsNotices: notices,
    wsTray: tray,
    wsStage: stage,
    wsSettings: settings,
    wsFooter: footer,
    wsBody: body,
    hasStage = true,
    hovering = false,
    hoverCount = 0,
    settingsTitle = "Settings",
  }: {
    wsHeader: Snippet;
    wsNotices?: Snippet;
    wsTray?: Snippet;
    wsStage?: Snippet;
    wsSettings?: Snippet;
    wsFooter?: Snippet;
    wsBody?: Snippet;
    hasStage?: boolean;
    hovering?: boolean;
    hoverCount?: number;
    settingsTitle?: string;
  } = $props();
  let hidden = $state(false);
  let drawer = $state(false);
  const showStage = $derived(hasStage && !!stage);
  function closeOnEscape(e: KeyboardEvent) { if (e.key === "Escape" && drawer) { drawer = false; } }
</script>

<svelte:window onkeydown={closeOnEscape} />

{#snippet openButton()}
  <button class="tw-settings-open" onclick={() => (drawer = true)} aria-haspopup="dialog">
    <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M3 6h8M15 6h2M3 14h2M9 14h8" /><circle cx="13" cy="6" r="2" /><circle cx="7" cy="14" r="2" /></svg>{settingsTitle}
  </button>
{/snippet}
{#snippet scrim()}
  {#if drawer}<button class="tw-scrim" aria-label={`Close ${settingsTitle.toLowerCase()}`} tabindex="-1" onclick={() => (drawer = false)}></button>{/if}
{/snippet}

<div class="tw" class:solo={!showStage && !body} class:custom={!!body} class:drawer-open={drawer} class:settings-hidden={hidden && showStage} class:hovering>
  <div class="tw-top" class:with-files={!!tray}>
    {@render header()}
    {#if tray}{@render tray()}{/if}
  </div>
  {#if notices}<div class="tw-notices">{@render notices()}</div>{/if}
  <div class="tw-body" class:custom={!!body}>
    {#if body}
      {@render body()}
      {@render openButton()}
      {@render scrim()}
    {:else}
      {#if showStage}
        <div class="tw-stage">
          {@render stage!()}
          {@render openButton()}
        </div>
      {/if}
      {@render scrim()}
      <aside class="tw-settings" class:open={drawer} aria-label={settingsTitle}>
        {#if showStage}
          <button class="tw-edge" onclick={() => (hidden = !hidden)} aria-expanded={!hidden} aria-label={hidden ? "Show settings" : "Hide settings"} title={hidden ? "Show settings" : "Hide settings"}>
            <svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={hidden ? "M7.5 2.5 4 6l3.5 3.5" : "M4.5 2.5 8 6l-3.5 3.5"} /></svg>
          </button>
          <button class="tw-drawer-close" onclick={() => (drawer = false)} aria-label="Close settings">×</button>
        {/if}
        {@render settings!()}
      </aside>
    {/if}
  </div>
  {#if footer}{@render footer()}{/if}
  {#if hovering}<div class="tw-veil" aria-hidden="true"><span>{hoverCount > 1 ? `Drop to add ${hoverCount} items` : "Drop to add"}</span></div>{/if}
</div>
