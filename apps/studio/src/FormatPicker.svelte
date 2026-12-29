<script lang="ts" module>
  export type FormatChoice = {
    value: string;
    label: string;
    description: string;
    group: string;
    /** Extensions and other names people search with. */
    keywords?: string;
    /** Offered as a one-click choice when there are no recent formats. */
    recommended?: boolean;
  };
</script>

<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
  let {
    value = $bindable(),
    formats,
    label = "Output format",
    storageKey = "filewirl-recent-formats",
    disabled = false,
    describe = true,
  }: {
    value: string;
    formats: FormatChoice[];
    label?: string;
    storageKey?: string;
    disabled?: boolean;
    /** Show the chosen format's one-line description. */
    describe?: boolean;
  } = $props();
  const read = (): string[] => {
    try {
      const saved = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
      return Array.isArray(saved) ? saved.filter((v) => typeof v === "string") : [];
    } catch {
      return [];
    }
  };
  let recent = $state<string[]>(read());
  /** Up to four one-click formats: recent ones, then recommended ones, and always the current one. */
  const quick = $derived.by(() => {
    const row = [...new Set([...recent, ...formats.filter((f) => f.recommended).map((f) => f.value)])]
      .filter((v) => formats.some((f) => f.value === v))
      .slice(0, 4);
    // Reset, or settings from History, can choose one that is in neither list.
    if (!row.includes(value) && formats.some((f) => f.value === value)) row.splice(3, 1, value);
    return row.map((v) => formats.find((f) => f.value === v)!);
  });
  const current = $derived(formats.find((f) => f.value === value));
  function choose(next: string) {
    value = next;
    recent = [next, ...recent.filter((v) => v !== next)].slice(0, 4);
    try {
      localStorage.setItem(storageKey, JSON.stringify(recent));
    } catch {
      // Private browsing or full storage: recents simply aren't kept.
    }
  }
</script>

<div class="format-picker">
  <div class="format-quick" role="group" aria-label={`Suggested ${label.toLowerCase()}s`}>
    {#each quick as format (format.value)}<button
        type="button"
        class:active={value === format.value}
        aria-pressed={value === format.value}
        {disabled}
        onclick={() => choose(format.value)}>{format.label}</button
      >{/each}
  </div>
  <ChoiceSelect
    {label}
    {disabled}
    searchable
    value={value}
    shown={quick.some((f) => f.value === value) ? "More formats" : undefined}
    options={formats.map((f) => ({
      value: f.value,
      label: f.label,
      description: f.description,
      group: f.group,
      keywords: f.keywords,
    }))}
    onchange={choose}
  />
  {#if describe && current}<p class="help">{current.description}</p>{/if}
</div>

<style>
  .format-picker {
    display: grid;
    gap: 8px;
  }
  .format-picker :global(.choice-select) {
    width: 100%;
  }
  .format-quick {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }
  .format-quick button {
    border: 1px solid var(--line);
    border-radius: 8px;
    min-height: 34px;
    padding: 6px 4px;
    font-size: 13px;
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .format-quick button:hover:not(:disabled) {
    background: var(--hover);
  }
  .format-quick button.active {
    border-color: var(--accent);
    background: var(--lilac);
  }
  .help {
    margin: 0;
  }
</style>
