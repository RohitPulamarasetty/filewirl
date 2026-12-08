<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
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
  <div class="input-row"><span aria-hidden="true">Inspect version</span><ChoiceSelect label="Inspect version" bind:value={source} disabled={disabled} options={[{ value: "original", label: "Original" }, ...(savedAvailable ? [{ value: "saved", label: "Saved copy" }] : [])]} /></div>
  <button
    class="choose watermark-picker"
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
  <label class="check">
    <input type="checkbox" bind:checked={policy.authorship} {disabled} /> Keep artist,
    copyright and description
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={policy.camera} {disabled} /> Keep camera,
    lens and exposure
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={policy.capture_time} {disabled} /> Keep capture
    dates and offsets
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={policy.location} {disabled} /> Keep GPS data
    and its timestamps
  </label>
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
  summary {
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
    margin-bottom: 12px;
  }
  .metadata-fields {
    width: 100%;
    min-width: 0;
    min-height: 180px;
    max-height: 420px;
    resize: vertical;
    margin-block: 14px;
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
