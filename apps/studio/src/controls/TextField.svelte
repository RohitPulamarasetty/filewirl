<!-- One line of text (or a password), checked as it is typed. -->
<script lang="ts">
  import Field from "./Field.svelte";
  let {
    label,
    value = $bindable(""),
    type = "text",
    placeholder = "",
    help = "",
    error = "",
    maxlength,
    inputmode,
    autocomplete,
    disabled = false,
  }: {
    label: string;
    value?: string;
    type?: "text" | "password";
    placeholder?: string;
    help?: string;
    error?: string;
    maxlength?: number;
    inputmode?: "text" | "decimal" | "numeric";
    autocomplete?: "off" | "new-password";
    disabled?: boolean;
  } = $props();
  const id = $props.id();
</script>

<Field {label} for={id} {help} {error} inline {disabled} noteId={`${id}-note`}>
  <input {id} {type} {placeholder} {maxlength} {inputmode} {autocomplete} {disabled} bind:value spellcheck="false" aria-invalid={!!error} aria-describedby={error || help ? `${id}-note` : undefined} />
</Field>
