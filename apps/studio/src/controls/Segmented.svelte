<!--
  One choice from a short set. Native radios, so arrow keys move the choice and
  Tab leaves the group. The group carries the value for scripts and tests.
-->
<script lang="ts">
  import Field from "./Field.svelte";
  type Value = string | number | boolean;
  let {
    label,
    value = $bindable(),
    options,
    help = "",
    disabled = false,
    disabledReason = "",
    hideLabel = false,
    onchange,
  }: {
    label: string;
    value?: any;
    options: { value: Value; label: string; disabled?: boolean; title?: string }[];
    help?: string;
    disabled?: boolean;
    disabledReason?: string;
    hideLabel?: boolean;
    onchange?: (value: any) => void;
  } = $props();
  const id = $props.id();
  // Many long choices take two even rows of three, rather than leaving one alone below.
  const thirds = $derived(options.length > 4 && options.reduce((n, o) => n + o.label.length, 0) > 24);
  const off = $derived(disabled || !!disabledReason);
  function choose(next: Value) {
    value = next;
    onchange?.(next);
  }
</script>

<Field {label} {help} reason={disabledReason} {hideLabel} disabled={off} noteId={`${id}-note`}>
  <div class="segmented" class:thirds role="radiogroup" aria-label={label} aria-describedby={help || disabledReason ? `${id}-note` : undefined} data-value={value}>
    {#each options as option (option.value)}
      <label data-value={option.value} title={option.title}>
        <input type="radio" name={id} checked={value === option.value} disabled={off || option.disabled} onchange={() => choose(option.value)} />{option.label}
      </label>
    {/each}
  </div>
</Field>
