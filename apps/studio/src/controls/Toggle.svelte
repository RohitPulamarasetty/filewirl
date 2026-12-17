<!-- An on/off setting. A native checkbox announced and drawn as a switch. -->
<script lang="ts">
  let {
    label,
    checked = $bindable(false),
    help = "",
    disabled = false,
    disabledReason = "",
    onchange,
  }: {
    label: string;
    checked?: boolean;
    help?: string;
    disabled?: boolean;
    /** Says why it cannot be used; any text here also disables it. */
    disabledReason?: string;
    onchange?: (event: Event & { currentTarget: HTMLInputElement }) => void;
  } = $props();
  const id = $props.id();
  const off = $derived(disabled || !!disabledReason);
</script>

<div class="field toggle-field" class:disabled={off}>
  <label class="toggle-row">
    <span class="field-label">{label}</span>
    <input type="checkbox" role="switch" bind:checked disabled={off} aria-describedby={disabledReason || help ? `${id}-note` : undefined} {onchange} />
  </label>
  {#if disabledReason || help}<p class="field-help" id={`${id}-note`}>{disabledReason || help}</p>{/if}
</div>
