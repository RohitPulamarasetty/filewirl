<script lang="ts">
  /* Buy Me a Coffee's own yellow button and a GitHub Sponsors button, side by side
     wherever support is offered. Both open in the person's browser. */
  import coffee from "../../../website/assets/support/buy-me-a-coffee.svg?inline";
  let { onsupport, compact = false }: { onsupport: (place: "coffee" | "sponsors") => void; compact?: boolean } = $props();
</script>

<div class="support-choices" class:compact>
  <button type="button" class="coffee-button" onclick={() => onsupport("coffee")} title="Opens buymeacoffee.com in your browser"><img src={coffee} alt="Buy me a coffee" width="212" height="48" /></button>
  <button type="button" class="sponsor-button" onclick={() => onsupport("sponsors")} title="Opens github.com in your browser">
    <svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true"><path d="M8 14.2 6.900 13.200C3.300 10 1 7.900 1 5.300 1 3.200 2.600 1.600 4.700 1.600c1.300 0 2.500.6 3.300 1.600.8-1 2-1.600 3.300-1.600 2.100 0 3.700 1.600 3.700 3.700 0 2.600-2.300 4.700-5.900 7.900z" /></svg>
    GitHub Sponsors
  </button>
</div>

<style>
  .support-choices { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-3); --h: 44px; }
  .support-choices.compact { --h: 38px; gap: var(--s-2); }
  button { flex: none; height: var(--h); min-height: 0; border-radius: 999px; cursor: pointer; }
  .coffee-button { padding: 0; border: 0; background: none; }
  .coffee-button img { display: block; height: var(--h); width: auto; }
  .sponsor-button { display: inline-flex; align-items: center; gap: 8px; padding: 0 18px; border: 1px solid var(--field-line); background: var(--field); color: var(--fw-ink); font: inherit; font-size: var(--t-sm); font-weight: 620; }
  .sponsor-button svg { color: #bf3989; }
  :global(:root:not([data-theme="light"])) .sponsor-button svg { color: #f778ba; }
  .coffee-button:hover { filter: brightness(1.04); }
  .sponsor-button:hover { border-color: #db61a2; }
</style>
