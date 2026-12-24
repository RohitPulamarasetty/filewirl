<script lang="ts">
  let {
    value = $bindable("bottom_right"),
    label = "Placement",
    ids,
    disabled = false,
    onchange,
  }: {
    value?: string;
    label?: string;
    /** Nine values in reading order, when the engine names positions differently. */
    ids?: string[];
    disabled?: boolean;
    onchange?: () => void;
  } = $props();
  const imageAnchors = [
    "top_left",
    "top",
    "top_right",
    "left",
    "center",
    "right",
    "bottom_left",
    "bottom",
    "bottom_right",
  ];
  const names = [
    "Top left",
    "Top center",
    "Top right",
    "Middle left",
    "Center",
    "Middle right",
    "Bottom left",
    "Bottom center",
    "Bottom right",
  ];
  const anchors = $derived(ids ?? imageAnchors);
  const chosen = $derived(names[anchors.indexOf(value)] ?? "");
  function choose(index: number) {
    value = anchors[index];
    onchange?.();
  }
  let group: HTMLDivElement;
  function key(e: KeyboardEvent, index: number) {
    const offsets: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -3,
      ArrowDown: 3,
    };
    if (!(e.key in offsets) && !["Home", "End"].includes(e.key)) return;
    e.preventDefault();
    const next =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? 8
          : (index + offsets[e.key] + 9) % 9;
    choose(next);
    group.querySelectorAll("button")[next]?.focus();
  }
</script>

<div class="anchor-field">
  <span class="anchor-label"><span class="field-label">{label}</span><small aria-hidden="true">{chosen}</small></span>
  <div
    bind:this={group}
    class="anchor-picker"
    role="radiogroup"
    aria-label={label}
    data-value={value}
  >
    {#each anchors as anchor, index}<button
        type="button"
        role="radio"
        aria-label={names[index]}
        aria-checked={value === anchor}
        data-value={anchor}
        title={names[index]}
        {disabled}
        tabindex={value === anchor ? 0 : -1}
        onclick={() => choose(index)}
        onkeydown={(e) => key(e, index)}
      >
        <span
          aria-hidden="true"
          style={`justify-self:${index % 3 === 0 ? "start" : index % 3 === 1 ? "center" : "end"};align-self:${index < 3 ? "start" : index < 6 ? "center" : "end"}`}
        ></span>
      </button>{/each}
  </div>
</div>

<style>
  .anchor-field {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    margin: 16px 0;
    font-size: var(--t-xs);
  }
  .anchor-label {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .anchor-label small {
    color: var(--muted);
  }
  .anchor-picker {
    flex: none;
    display: grid;
    grid-template-columns: repeat(3, 30px);
    gap: 5px;
  }
  .anchor-picker button {
    display: grid;
    width: 30px;
    height: 30px;
    padding: 6px;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--paper);
    color: var(--muted);
  }
  .anchor-picker button[aria-checked="true"] {
    background: var(--lilac);
    border-color: var(--accent);
    color: var(--accent);
  }
  .anchor-picker span {
    width: 5px;
    height: 5px;
    border-radius: 2px;
    background: currentColor;
  }
</style>
