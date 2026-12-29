<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import Segmented from "./controls/Segmented.svelte";
  import type { Palette } from "./palette";
  let {
    open = $bindable(false),
    source = $bindable("original"),
    colours = $bindable(5),
    extractButton = $bindable(),
    result,
    disabled,
    loading,
    supported,
    savedAvailable,
    showAction = true,
    onextract,
  } = $props<{
    open?: boolean;
    source?: string;
    colours?: number;
    extractButton?: HTMLButtonElement;
    result: Palette | null;
    disabled: boolean;
    loading: boolean;
    supported: boolean;
    savedAvailable: boolean;
    showAction?: boolean;
    onextract: () => void;
  }>();
</script>

<details bind:open class="edit-disclosure palette-panel">
  <summary>Colour palette</summary>
  {#if savedAvailable}
    <Segmented label="Palette source" bind:value={source} {disabled} options={[{ value: "original", label: "Original" }, ...(savedAvailable ? [{ value: "saved", label: "Saved copy" }] : [])]} />
  {/if}
  <div class="input-row"><span aria-hidden="true">Palette size</span><ChoiceSelect label="Palette size" bind:value={colours} disabled={disabled} options={[...([1, 3, 5, 8, 12, 16]).map((count) => ({ value: count, label: `${count} colours` }))]} /></div>
  {#if showAction}<button
    class="choose watermark-picker"
    bind:this={extractButton}
    onclick={onextract}
    disabled={disabled || !supported}
  >
    {loading ? "Extracting…" : "Extract palette"}
  </button>{/if}
  {#if result}
    {#if !result.colours.length}<p class="help" role="status">
        This image has no visible colours.
      </p>{:else}
      <ol class="palette-list" aria-label="Extracted colour palette">
        {#each result.colours as colour, index}<li>
            <span
              class="swatch"
              style:background-color={colour.hex}
              aria-hidden="true"
            ></span>
            <input
              readonly
              value={colour.hex}
              aria-label={`Colour ${index + 1} hex`}
              onclick={(event) => event.currentTarget.select()}
            />
            <span>{colour.weight_percent.toFixed(1)}%</span>
          </li>{/each}
      </ol>
    {/if}
  {/if}
  <p class="help">
    Approximate dominant sRGB colours, weighted by opacity. Fully transparent
    pixels are ignored. Click a hex value to select it for copying.
  </p>
  {#if !supported}<p class="help">
      This image's colour profile is unavailable for palette extraction.
    </p>{/if}
</details>

<style>
  .palette-panel {
    margin-block: 16px;
  }
  summary {
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
    margin-bottom: 12px;
  }
  .palette-list {
    list-style: none;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  .palette-list li {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) 40px;
    align-items: center;
    gap: 8px;
    font-size: 11px;
  }
  .swatch {
    width: 20px;
    height: 24px;
    border: 1px solid var(--muted);
    border-radius: 4px;
  }
  .palette-list input {
    width: 100%;
    min-width: 0;
    font: inherit;
    padding: 5px 4px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--paper);
    color: var(--ink);
  }
</style>
