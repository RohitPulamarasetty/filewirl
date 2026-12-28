<script lang="ts">
  import Segmented from "./controls/Segmented.svelte";
  import Toggle from "./controls/Toggle.svelte";
  import type { MetadataPolicy, MetadataReport } from "./metadata";
  let {
    open = $bindable(false),
    source = $bindable("original"),
    policy = $bindable({
      authorship: false,
      camera: false,
      capture_time: false,
      location: false,
    }),
    inspectButton = $bindable(),
    result,
    disabled,
    loading,
    savedAvailable,
    oninspect,
  } = $props<{
    open?: boolean;
    source?: string;
    policy?: MetadataPolicy;
    inspectButton?: HTMLButtonElement;
    result: MetadataReport | null;
    disabled: boolean;
    loading: boolean;
    savedAvailable: boolean;
    oninspect: () => void;
  }>();
  const fieldText = $derived(
    result?.fields
      .map(
        (field: MetadataReport["fields"][number]) =>
          `${field.name}${field.ifd ? ` (IFD ${field.ifd})` : ""}: ${field.value}${field.value_truncated ? " (truncated)" : ""}`,
      )
      .join("\n") ?? "",
  );
</script>

<details bind:open class="metadata-panel">
  <summary>Image metadata</summary>
  {#if savedAvailable}
    <Segmented label="Inspect version" bind:value={source} {disabled} options={[{ value: "original", label: "Original" }, ...(savedAvailable ? [{ value: "saved", label: "Saved copy" }] : [])]} />
  {/if}
  <button
    class="watermark-picker secondary"
    bind:this={inspectButton}
    onclick={oninspect}
    {disabled}
  >
    {loading ? "Reading metadata…" : "Inspect metadata"}
  </button>
  {#if result}
    <p class="help" role="status">
      {result.has_gps ? "GPS metadata is present." : "No GPS metadata found."} Colour
      profile: {result.has_icc_profile ? "present" : "none"}.
    </p>
    {#if result.fields.length}<textarea
        class="metadata-fields"
        readonly
        rows="8"
        aria-label="Image metadata fields"
        value={fieldText}></textarea>{:else}<p class="help">
        No EXIF fields found.
      </p>{/if}
    {#if result.truncated}<p class="help">
        Showing {result.fields.length} of {result.total_fields} fields.
      </p>{/if}
  {/if}
  <p class="help">
    EXIF and XMP are removed by default. Choose details from each original to
    keep in new copies:
  </p>
  <Toggle label="Keep artist, copyright and description" bind:checked={policy.authorship} {disabled} />
  <Toggle label="Keep camera, lens and exposure" bind:checked={policy.camera} {disabled} />
  <Toggle label="Keep capture dates and offsets" bind:checked={policy.capture_time} {disabled} />
  <Toggle label="Keep GPS data and its timestamps" bind:checked={policy.location} {disabled} />
  <p class="help">
    Keeps supported fields from the primary image. Orientation is normalized;
    stale dimensions, thumbnails and camera notes are omitted. Colour profiles
    follow the colour setting.
  </p>
</details>

<style>
  .metadata-panel {
    margin-block: 16px;
  }
  .metadata-panel[open] {
    display: grid;
    gap: 12px;
  }
  summary {
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
  }
  .metadata-panel[open] > :global(*) {
    margin-block: 0;
  }
  .metadata-fields {
    width: 100%;
    min-width: 0;
    min-height: 180px;
    max-height: 420px;
    resize: vertical;
    padding: 8px;
    font: inherit;
    font-size: 11px;
    line-height: 1.6;
    color: var(--ink);
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 5px;
  }
</style>
