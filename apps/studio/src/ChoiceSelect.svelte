<script lang="ts">
  import { onMount, tick } from "svelte";
  type Value = string | number | boolean;
  type Option = {
    value: Value;
    label: string;
    disabled?: boolean;
    /** A short line under the label. */
    description?: string;
    /** Options with a group are listed under its heading, in first-seen order. */
    group?: string;
    /** Extra words search matches, such as file extensions. */
    keywords?: string;
  };
  let {
    value = $bindable<any>(""),
    options,
    label,
    disabled = false,
    searchable: search_,
    quiet = false,
    shown,
    onchange,
  }: {
    value?: any;
    options: Option[];
    label: string;
    disabled?: boolean;
    searchable?: boolean;
    /** Borderless trigger that sizes to its label, for inline places such as breadcrumbs. */
    quiet?: boolean;
    /** Closed-trigger text, when the choice is already shown nearby. */
    shown?: string;
    onchange?: (value: any) => void;
  } = $props();
  const id = $props.id();
  /** Long lists are searchable without having to say so. */
  const searchable = $derived(search_ ?? options.length > 8);
  let root: HTMLDivElement, trigger: HTMLButtonElement;
  let popup = $state<HTMLDivElement>();
  let anchor = { top: 0, left: 0, vw: 0, vh: 0 };
  /** Moves the list to the app root. A parent with backdrop-filter, transform or
   *  filter (the top bar has one) becomes the containing block of position: fixed
   *  in WebKit and Firefox, which would shift the list away from its control. */
  function portal(node: HTMLElement) {
    (document.querySelector(".studio") ?? document.body).appendChild(node);
    return { destroy: () => node.remove() };
  }
  const inside = (target: EventTarget | null) =>
    target instanceof Node && (root.contains(target) || !!popup?.contains(target));
  let search = $state<HTMLInputElement>();
  let open = $state(false),
    query = $state(""),
    active = $state(-1),
    left = $state(0),
    top = $state(0),
    width = $state(160),
    height = $state(300);
  const visible = $derived(
    options.filter((o) =>
      [o.label, o.value, o.description ?? "", o.keywords ?? ""]
        .join(" ")
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
    ),
  );
  /** Visible options in their groups, keeping each option's flat index. */
  const sections = $derived.by(() => {
    const out: { group?: string; items: { option: Option; index: number }[] }[] = [];
    visible.forEach((option, index) => {
      const last = out.at(-1);
      if (last && last.group === option.group) last.items.push({ option, index });
      else out.push({ group: option.group, items: [{ option, index }] });
    });
    return out;
  });
  const selected = $derived(options.find((o) => o.value === value));
  async function show() {
    if (disabled) return;
    query = "";
    const box = trigger.getBoundingClientRect();
    anchor = { top: box.top, left: box.left, vw: innerWidth, vh: innerHeight };
    width = Math.min(Math.max(box.width, 200), innerWidth - 24);
    left = Math.max(12, Math.min(box.left, innerWidth - width - 12));
    // Open on whichever side has room (below when it fits 250 px or beats the
    // space above), and never taller than that side, so the list stays inside the window.
    const below = innerHeight - box.bottom - 12 - 6;
    const above = box.top - 12 - 6;
    const placeBelow = below >= 250 || below >= above;
    height = Math.max(80, Math.min(320, placeBelow ? below : above));
    top = placeBelow ? box.bottom + 6 : Math.max(12, box.top - height - 6);
    const current = options.findIndex((option) => option.value === value && !option.disabled);
    active = current >= 0 ? current : options.findIndex((option) => !option.disabled);
    open = true;
    await tick();
    // WebKit on a Mac gives a clicked button no focus, and the open list would
    // then ignore the arrow keys, Return and Escape.
    (searchable ? search : trigger)?.focus({ preventScroll: true });
    scrollActive();
  }
  function close() {
    open = false;
    trigger?.focus({ preventScroll: true });
  }
  function choose(option: Option) {
    if (option.disabled) return;
    value = option.value;
    onchange?.(value);
    close();
  }
  function scrollActive() {
    void tick().then(() =>
      document
        .getElementById(`${id}-${active}`)
        ?.scrollIntoView({ block: "nearest" }),
    );
  }
  function move(step: number) {
    const start = active >= 0 && active < visible.length ? active : step > 0 ? -1 : 0;
    for (let i = 0; i < visible.length; i++) {
      const next = (start + step * (i + 1) + visible.length) % visible.length;
      if (!visible[next].disabled) {
        active = next;
        scrollActive();
        break;
      }
    }
  }
  let typed = "",
    timer: ReturnType<typeof setTimeout>;
  function keys(e: KeyboardEvent) {
    if (
      [
        "ArrowDown",
        "ArrowUp",
        "Home",
        "End",
        "Enter",
        " ",
        "Escape",
        "Tab",
      ].includes(e.key)
    ) {
      if (e.key === "Tab") {
        // The search field is portalled. Tab must continue from the trigger's
        // position in the form, even when the search field has focus.
        if (open) close();
        return;
      }
      if (e.key === "Escape" && !open) return;
      // In the search box these edit the text; with no text, Home and End
      // move through the list.
      if (e.target === search && (e.key === " " || (query && ["Home", "End"].includes(e.key)))) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        close();
        return;
      }
      if (!open) {
        void show();
        return;
      }
      if (e.key === "ArrowDown") move(1);
      else if (e.key === "ArrowUp") move(-1);
      else if (e.key === "Home") {
        active = visible.findIndex((option) => !option.disabled);
        scrollActive();
      } else if (e.key === "End") {
        active = -1;
        move(-1);
      } else if (visible[active]) choose(visible[active]);
    } else if (
      e.key.length === 1 &&
      !e.metaKey &&
      !e.ctrlKey &&
      e.target !== search
    ) {
      e.preventDefault();
      typed += e.key.toLowerCase();
      clearTimeout(timer);
      timer = setTimeout(() => (typed = ""), 600);
      const i = visible.findIndex(
        (o) => !o.disabled && o.label.toLowerCase().startsWith(typed),
      );
      if (i >= 0) {
        active = i;
        if (!open) choose(visible[i]);
        else scrollActive();
      }
    }
  }
  onMount(() => () => clearTimeout(timer));

  $effect(() => {
    if (!open) return;
    if (disabled) {
      open = false;
      return;
    }
    const outside = (e: PointerEvent) => {
      if (!inside(e.target)) open = false;
    };
    // WebKit also fires resize without the window changing size (for example when
    // a scrollbar appears); closing then would drop the list under the pointer.
    const resize = () => {
      if (innerWidth !== anchor.vw || innerHeight !== anchor.vh) open = false;
    };
    // The list is fixed to the window; if the page (or any panel) scrolls under
    // it, it would be left floating over the wrong place, so it closes, as a
    // native menu does. Scrolling the list itself is fine.
    const scrolled = (e: Event) => {
      if (inside(e.target)) return;
      // Only when the control itself has moved: a scroll that leaves it in place
      // (such as the browser revealing the highlighted option) changes nothing.
      const r = trigger.getBoundingClientRect();
      if (Math.abs(r.top - anchor.top) > 1 || Math.abs(r.left - anchor.left) > 1) open = false;
    };
    window.addEventListener("pointerdown", outside);
    window.addEventListener("resize", resize);
    window.addEventListener("scroll", scrolled, true);
    return () => {
      window.removeEventListener("pointerdown", outside);
      window.removeEventListener("resize", resize);
      window.removeEventListener("scroll", scrolled, true);
    };
  });
</script>

<div class="choice-select" class:quiet bind:this={root}>
  <button
    bind:this={trigger}
    type="button"
    role="combobox"
    data-value={value}
    aria-label={label}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={`${id}-options`}
    aria-activedescendant={open && !searchable && visible[active]
      ? `${id}-${active}`
      : undefined}
    {disabled}
    onclick={() => (open ? close() : show())}
    onkeydown={keys}
  >
    <span>{shown ?? selected?.label ?? "Choose…"}</span><svg
      width="12"
      height="12"
      viewBox="0 0 12 12"
      fill="none"
      stroke="currentColor"
      aria-hidden="true"
    >
      <path d="m3 4 3 3 3-3" />
    </svg>
  </button>
  {#if open}<div
      class="choice-popup"
      bind:this={popup}
      use:portal
      style={`left:${left}px;top:${top}px;width:${width}px;max-height:${height}px`}
    >
      {#if searchable}<input
          bind:this={search}
          type="search"
          aria-label={`Search ${label.toLowerCase()}`}
          value={query}
          oninput={(event) => {
            query = event.currentTarget.value;
            active = visible.findIndex((option) => !option.disabled);
          }}
          onkeydown={keys}
          role="combobox"
          aria-expanded="true"
          aria-controls={`${id}-options`}
          aria-activedescendant={visible[active] ? `${id}-${active}` : undefined}
          placeholder="Find an option…"
        />{/if}
      <div id={`${id}-options`} role="listbox" aria-label={label}>
        {#each sections as section, s}
          {#snippet items()}
            {#each section.items as { option, index }}<div
                id={`${id}-${index}`}
                role="option"
                tabindex="-1"
                onkeydown={keys}
                onclick={() => choose(option)}
                onpointerdown={(e) => e.preventDefault()}
                data-value={option.value}
                aria-selected={value === option.value}
                aria-disabled={option.disabled ?? false}
                class:highlighted={index === active}
                onpointermove={() => { if (!option.disabled) active = index; }}
              >
                <span class="choice-text"
                  ><span>{option.label}</span>{#if option.description}<small
                      >{option.description}</small
                    >{/if}</span
                >{#if option.value === value}<span aria-hidden="true">✓</span>{/if}
              </div>{/each}
          {/snippet}
          {#if section.group}<div
              role="group"
              aria-labelledby={`${id}-group-${s}`}
            >
              <div
                id={`${id}-group-${s}`}
                class="choice-group"
                role="presentation"
              >
                {section.group}
              </div>
              {@render items()}
            </div>{:else}{@render items()}{/if}
        {:else}<p role="status">No matching options.</p>{/each}
      </div>
    </div>{/if}
</div>

<style>
  .choice-select {
    display: inline-block;
    position: relative;
    min-width: 120px;
    max-width: 100%;
  }
  .choice-select > button {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    width: 100%;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 9px 12px;
    background: var(--surface);
    color: var(--ink);
    font: inherit;
    min-height: 36px;
    text-align: left;
  }
  .quiet {
    /* Never squeezed below a usable pointer target in a crowded breadcrumb. */
    min-width: 48px;
  }
  .quiet > button {
    gap: 6px;
    min-width: 48px;
    min-height: 30px;
    padding: 4px 8px;
    border-color: transparent;
    background: transparent;
    font-weight: 620;
  }
  .quiet > button:hover:not(:disabled) {
    background: var(--hover);
  }
  .choice-select > button > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .choice-popup {
    position: fixed;
    z-index: 100;
    padding: 6px;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 11px;
    box-shadow: 0 12px 40px #0003;
    display: flex;
    flex-direction: column;
  }
  /* Only the options scroll. With the search field inside the scrolling box,
     WebKit scrolled back up to the field right after the list had opened at
     the chosen option. */
  .choice-popup > [role="listbox"] {
    min-height: 0;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .choice-popup > input {
    flex: none;
    width: 100%;
    margin-bottom: 6px;
  }
  .choice-popup [role="option"] {
    border-radius: 6px;
  }
  .choice-popup [role="option"].highlighted {
    background: var(--lilac);
  }
  .choice-popup [role="option"] {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 10px;
    border: 0;
    cursor: pointer;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .choice-text {
    display: grid;
    gap: 2px;
  }
  .choice-text small {
    color: var(--muted);
    font-size: 12px;
  }
  .choice-group {
    padding: 10px 10px 4px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .choice-popup p {
    padding: 10px;
    font-size: 12px;
    color: var(--muted);
  }
</style>
