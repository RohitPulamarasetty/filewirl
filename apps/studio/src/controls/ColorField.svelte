<!-- A colour: the system picker, the same value as HEX, and a reset. -->
<script lang="ts">
  import { untrack } from "svelte";
  import MarkIcon from "../MarkIcon.svelte";
  import Field from "./Field.svelte";
  import { parseHexColour } from "./number";
  let {
    label,
    value = $bindable("#000000"),
    defaultValue,
    help = "",
    disabled = false,
    disabledReason = "",
    onchange,
  }: {
    label: string;
    value?: string;
    defaultValue?: string;
    help?: string;
    disabled?: boolean;
    disabledReason?: string;
    onchange?: (value: string) => void;
  } = $props();
  const id = $props.id();
  const off = $derived(disabled || !!disabledReason);
  /** What is being typed; null shows the value. */
  let draft = $state<string | null>(null);
  const error = $derived(draft !== null && !parseHexColour(draft) ? `Use a HEX colour such as #1a2b3c. Until then ${value} is used.` : "");
  const note = $derived(error || disabledReason || help ? `${id}-note` : undefined);
  function set(next: string) {
    value = next;
    onchange?.(next);
  }
  function typed(text: string) {
    draft = text;
    const colour = parseHexColour(text);
    // Three digits may be the start of six, so they wait for the box to be left.
    if (colour && text.trim().replace(/^#/, "").length === 6) set(colour);
  }
  // A colour set from elsewhere, such as by Reset, replaces what was being typed.
  $effect(() => {
    const now = value;
    untrack(() => { if (draft !== null && parseHexColour(draft) !== now) draft = null; });
  });
  function settle() {
    const colour = draft === null ? null : parseHexColour(draft);
    // A colour that can't be read stays, with its message, until it is corrected.
    if (!colour) return;
    set(colour);
    draft = null;
  }
</script>

<Field {label} for={id} {help} reason={disabledReason} {error} inline disabled={off} noteId={`${id}-note`}>
  <span class="colour-field">
    {#if defaultValue !== undefined && value !== defaultValue && !off}
      <button type="button" class="field-reset" aria-label={`Reset ${label}`} title="Reset to default" onclick={() => { draft = null; set(defaultValue); }}><MarkIcon kind="turn-left" size={15} /></button>
    {/if}
    <input {id} type="color" aria-describedby={note} {value} disabled={off} oninput={(e) => { draft = null; set(e.currentTarget.value); }} />
    <input type="text" class="hex" aria-label={`${label}, HEX`} aria-invalid={!!error} aria-describedby={note} maxlength="7" spellcheck="false" autocapitalize="off" disabled={off} value={draft ?? value} oninput={(e) => typed(e.currentTarget.value)} onblur={settle} onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); settle(); } }} />
  </span>
</Field>
