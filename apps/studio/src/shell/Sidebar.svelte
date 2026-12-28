<script lang="ts">
  import type { ComponentProps } from "svelte";
  /*
   * Primary navigation. One component, two states:
   *  expanded - icon + label, captions, search field, theme row, version
   *  compact  - icon rail; labels become tooltips (hover and keyboard focus)
   * Width is animated by the parent grid variable; labels fade, never reflow.
   */
  import NavIcon from "../NavIcon.svelte";
  type Kind = ComponentProps<typeof NavIcon>["kind"];

  type Item = { index: number; title: string; icon: Kind; current: boolean; count?: number };
  type Props = {
    groups: { caption?: string; items: Item[] }[];
    collapsed: boolean;
    disabled: boolean;
    dark: boolean;
    settingsCurrent: boolean;
    aboutCurrent?: boolean;
    version: string;
    logo: string;
    modKey: string;
    navigationBusy?: boolean;
    onnavigate: (index: number) => void;
    onsearch: () => void;
    onabout: () => void;
    ontheme: (event: MouseEvent) => void;
    onclose: () => void;
  };
  let { groups, collapsed, disabled, dark, settingsCurrent, aboutCurrent = false, version, logo, modKey, navigationBusy = false, onnavigate, onsearch, onabout, ontheme, onclose }: Props = $props();
</script>

<aside id="studio-navigation" class="rail" class:compact={collapsed} aria-label="Studio navigation">
  <div class="rail-head">
    <a class="rail-brand" href="#workspace" aria-label="Filewirl Studio">
      <img src={logo} alt="" width="32" height="32" />
      <span class="rail-wordmark"><strong>filewirl</strong>{" "}<em>Studio</em></span>
    </a>
    <button class="rail-close" aria-label="Close navigation" onclick={onclose}>
      <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15" /></svg>
    </button>
  </div>

  <button class="rail-search" onclick={onsearch} aria-keyshortcuts={modKey === "⌘" ? "Meta+K" : "Control+K"} aria-label={collapsed ? "Search" : undefined} data-tip={collapsed ? `Search  ${modKey === "⌘" ? "⌘K" : "Ctrl K"}` : undefined}>
    <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
    <span class="rail-label">Search</span>
    <kbd class="rail-label" aria-hidden="true">{modKey === "⌘" ? "⌘K" : "Ctrl K"}</kbd>
  </button>

  <!-- While work runs only History and Settings open; the list must stay scrollable by keyboard. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <nav class="rail-nav" aria-label="File tools" tabindex={navigationBusy ? 0 : undefined}>
    {#each groups as group}
      <div class="rail-group">
        {#if group.caption}<p class="rail-caption rail-label">{group.caption}</p><hr class="rail-rule" aria-hidden="true" />{/if}
        {#each group.items as item (item.index)}
          <button
            class="rail-item"
            class:active={item.current}
            aria-label={item.title}
            aria-current={item.current ? "page" : undefined}
            data-cat={item.icon}
            data-tip={collapsed ? item.title : undefined}
            disabled={navigationBusy && item.index === 1 ? false : disabled}
            title={navigationBusy && item.index !== 1 ? "Opens when the current work finishes" : undefined}
            onclick={() => onnavigate(item.index)}
          >
            <span class="rail-icon"><NavIcon kind={item.icon} /></span>
            <span class="rail-label">{item.title}</span>
            {#if item.count}<span class="rail-count rail-label">{item.count}</span>{/if}
          </button>
        {/each}
      </div>
    {/each}
  </nav>

  <div class="rail-foot">
    <button class="rail-item theme-toggle" aria-label={`Switch to ${dark ? "light" : "dark"} theme`} data-tip={collapsed ? (dark ? "Light theme" : "Dark theme") : undefined} onclick={ontheme}>
      <span class="rail-icon">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          {#if dark}<g><circle cx="12" cy="12" r="4" /><path d="M12 2v2m0 16v2M2 12h2m16 0h2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></g>
          {:else}<path d="M20.5 13.1A8.6 8.6 0 0 1 10.9 3.5 8.6 8.6 0 1 0 20.5 13.1Z" />{/if}
        </svg>
      </span>
      <span class="rail-label">{dark ? "Light" : "Dark"} theme</span>
    </button>
    <button class="rail-item" class:active={settingsCurrent} aria-label="Settings" aria-current={settingsCurrent ? "page" : undefined} data-tip={collapsed ? "Settings" : undefined} disabled={disabled && !navigationBusy} onclick={() => onnavigate(5)}>
      <span class="rail-icon"><NavIcon kind="settings" /></span><span class="rail-label">Settings</span>
    </button>
    <button class="rail-item" class:active={aboutCurrent} aria-label="About Filewirl" aria-current={aboutCurrent ? "page" : undefined} data-tip={collapsed ? "About" : undefined} onclick={onabout}>
      <span class="rail-icon"><NavIcon kind="info" /></span><span class="rail-label">About Filewirl</span>
    </button>
    <p class="rail-version rail-label" class:rail-wait={navigationBusy}>{navigationBusy ? "Tools open when this finishes" : `Version ${version}`}</p>
  </div>
</aside>
