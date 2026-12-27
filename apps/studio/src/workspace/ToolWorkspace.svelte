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
  import { setContext, type Snippet } from "svelte";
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
  /** A finished run is in the panel (ShowResult.svelte). */
  let result = $state(false);
  const title = $derived(result ? "Result" : settingsTitle);
  setContext("show-result", () => {
    result = true;
    hidden = false;
    if (matchMedia("(max-width: 980px)").matches) drawer = true;
    if (body) panel()?.scrollTo({ top: 0 });
    return () => (result = false);
  });
  const showStage = $derived(hasStage && !!stage);
  let root = $state<HTMLElement>();
  /** The close button of a custom body's panel, which stands after the panel. */
  let closer = $state<HTMLElement>();
  /** The panel that slides in on a narrow window: the shared one, or a custom body's own. */
  const panel = () => root?.querySelector<HTMLElement>(":scope > .tw-body > .tw-settings, :scope > .tw-body.custom > .pdf-settings");
  const stops = (el: HTMLElement) =>
    [...el.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], summary, [tabindex="0"]')]
      .filter((x) => !x.matches(":disabled") && x.getClientRects().length && getComputedStyle(x).visibility !== "hidden");
  // While it covers the tool the panel is a dialog: focus goes in, stays in, and returns.
  $effect(() => {
    if (!drawer) return;
    const el = panel();
    if (!el) return;
    // WebKit does not focus a clicked button, so the opener is looked up.
    const opener = root?.querySelector<HTMLElement>(".tw-settings-open");
    const label = el.getAttribute("aria-label");
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-modal", "true");
    if (!label) el.setAttribute("aria-label", settingsTitle);
    // The panel becomes focusable once its opening style applies.
    requestAnimationFrame(() => { if (drawer) (stops(el)[0] ?? el).focus(); });
    const wide = matchMedia("(min-width: 981px)");
    const close = () => { if (wide.matches) drawer = false; };
    wide.addEventListener("change", close);
    return () => {
      wide.removeEventListener("change", close);
      el.removeAttribute("role");
      el.removeAttribute("aria-modal");
      opener?.focus();
    };
  });
  function keys(e: KeyboardEvent) {
    if (!drawer) return;
    if (e.key === "Escape") { drawer = false; return; }
    const el = panel();
    if (e.key !== "Tab" || !el || e.defaultPrevented) return;
    const list = [...stops(el), ...(closer ? [closer] : [])], first = list[0], last = list.at(-1);
    if (!first || !last) return;
    const at = document.activeElement;
    if ((!el.contains(at) && at !== closer) || (e.shiftKey ? at === first : at === last)) {
      e.preventDefault();
      (e.shiftKey ? last : first).focus();
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet openButton()}
  <button class="tw-settings-open" onclick={() => (drawer = true)} aria-haspopup="dialog">
    <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M3 6h8M15 6h2M3 14h2M9 14h8" /><circle cx="13" cy="6" r="2" /><circle cx="7" cy="14" r="2" /></svg>{title}
  </button>
{/snippet}
{#snippet scrim()}
  {#if drawer}<button class="tw-scrim" aria-hidden="true" tabindex="-1" onclick={() => (drawer = false)}></button>{/if}
{/snippet}

<div class="tw" bind:this={root} class:solo={!showStage && !body} class:custom={!!body} class:drawer-open={drawer} class:settings-hidden={hidden && showStage} class:hovering>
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
      {#if drawer}<button class="tw-drawer-close beside" bind:this={closer} onclick={() => (drawer = false)} aria-label={`Close ${title.toLowerCase()}`}>×</button>{/if}
    {:else}
      {#if showStage}
        <div class="tw-stage">
          {@render stage!()}
          {@render openButton()}
        </div>
      {/if}
      {@render scrim()}
      <aside class="tw-settings" class:open={drawer} aria-label={title}>
        {#if showStage}
          <button class="tw-edge" onclick={() => (hidden = !hidden)} aria-expanded={!hidden} aria-label={hidden ? "Show settings" : "Hide settings"} title={hidden ? "Show settings" : "Hide settings"}>
            <svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={hidden ? "M7.5 2.5 4 6l3.5 3.5" : "M4.5 2.5 8 6l-3.5 3.5"} /></svg>
          </button>
          <button class="tw-drawer-close" onclick={() => (drawer = false)} aria-label={`Close ${title.toLowerCase()}`}>×</button>
        {/if}
        {@render settings!()}
      </aside>
    {/if}
  </div>
  {#if footer}{@render footer()}{/if}
  {#if hovering}<div class="tw-veil" aria-hidden="true"><span>{hoverCount > 1 ? `Drop to add ${hoverCount} items` : "Drop to add"}</span></div>{/if}
</div>
