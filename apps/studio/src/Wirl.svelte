<script lang="ts">
  // The radial menu for Windows and Linux. The native side picks the six
  // positions and runs them; this page only names a position.
  import { Channel, invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";

  type Slot = { id: string; title: string; detail: string; operation: { kind: string } | null };
  type Done = { names: string[]; made: number; failures: { name: string; message: string }[]; cancelled: boolean };

  const more: Slot = { id: "more", title: "More tools", detail: "Open these files in Studio", operation: { kind: "more_tools" } };
  const blank: Slot = { id: "", title: "", detail: "", operation: null };

  let slots = $state<Slot[]>([blank, blank, blank, blank, blank, more]);
  let selection = $state("Reading files…");
  let view = $state<"loading" | "ready" | "running" | "done">("loading");
  let focused = $state(5);
  let hovered = $state<number | null>(null);
  let progress = $state<{ completed: number; total: number } | null>(null);
  let outcome = $state<Done | null>(null);
  let problem = $state("");
  let running = $state("");
  let buttons: HTMLButtonElement[] = [];
  let panel = $state<HTMLDivElement>();

  const enabled = (i: number) => !!slots[i].operation;
  const described = $derived(slots[hovered ?? focused]);
  const message = (e: unknown) => (typeof e === "string" && e ? e : "Something went wrong.");

  async function focus(i: number) {
    focused = i;
    await tick();
    buttons[i]?.focus();
  }
  /** The next available position, going round the wheel. */
  function step(from: number, by: number) {
    for (let n = 1; n <= 6; n++) {
      const i = (((from + by * n) % 6) + 6) % 6;
      if (enabled(i)) return i;
    }
    return from;
  }
  async function choose(i: number) {
    if (!enabled(i) || view === "running" || view === "done") return;
    const slot = slots[i];
    problem = "";
    try {
      if (slot.operation!.kind === "studio" || slot.operation!.kind === "more_tools") {
        await invoke("wirl_open_studio", { slot: i });
        return;
      }
      view = "running";
      running = slot.title;
      progress = null;
      const updates = new Channel<{ completed: number; total: number }>();
      updates.onmessage = (p) => (progress = p);
      void tick().then(() => panel?.querySelector("button")?.focus());
      outcome = await invoke<Done>("wirl_run", { slot: i, progress: updates });
      view = "done";
      void tick().then(() => panel?.querySelector("button")?.focus());
    } catch (e) {
      problem = message(e);
      view = "ready";
      void focus(i);
    }
  }
  const close = () => void invoke("wirl_close");

  function keys(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (view !== "ready" && view !== "loading") return;
    if (["ArrowRight", "ArrowDown"].includes(event.key)) {
      event.preventDefault();
      void focus(step(focused, 1));
    } else if (["ArrowLeft", "ArrowUp"].includes(event.key)) {
      event.preventDefault();
      void focus(step(focused, -1));
    } else if (/^[1-6]$/.test(event.key)) {
      event.preventDefault();
      void choose(Number(event.key) - 1);
    }
  }

  onMount(async () => {
    void focus(5);
    try {
      const wheel = await invoke<{ names: string[]; count: number; slots: Slot[]; working: boolean }>("wirl_load");
      slots = wheel.slots;
      selection = wheel.count === 1 ? wheel.names[0] : `${wheel.count} files`;
      view = "ready";
      if (wheel.working) problem = "The last action is still running.";
      void focus(step(5, 1));
    } catch (e) {
      selection = "Files not read";
      problem = message(e);
      view = "ready";
    }
  });
</script>

<svelte:window onkeydown={keys} />

<main>
  <h1 class="sr">Filewirl quick actions</h1>
  <div class="disc">
    {#if view === "loading" || view === "ready"}
      <div role="menu" aria-label="Quick actions" aria-busy={view === "loading"}>
        {#each slots as slot, i}
          <button
            bind:this={buttons[i]}
            role="menuitem"
            class="slot"
            class:empty={!slot.operation}
            style={`--angle:${i * 60}deg`}
            tabindex={focused === i ? 0 : -1}
            aria-disabled={!slot.operation}
            aria-label={slot.operation ? slot.title : `Position ${i + 1}, no action`}
            aria-describedby={focused === i ? "wirl-detail" : undefined}
            onclick={() => choose(i)}
            onfocus={() => (focused = i)}
            onpointerenter={() => (hovered = slot.operation ? i : null)}
            onpointerleave={() => (hovered = null)}
          >
            {#if slot.operation}<span>{slot.title}</span><kbd aria-hidden="true">{i + 1}</kbd>{/if}
          </button>
        {/each}
      </div>
    {/if}
    <div class="hub" bind:this={panel}>
      {#if view === "running"}
        <p role="status">{running}{progress && progress.total > 1 ? ` · ${progress.completed + 1} of ${progress.total}` : "…"}</p>
        <button class="small" onclick={() => invoke("wirl_cancel")}>Cancel</button>
        <button class="quiet" onclick={close}>Hide</button>
      {:else if view === "done" && outcome}
        <p role="status">
          {#if outcome.cancelled}Stopped.{outcome.made ? ` ${outcome.made} ready.` : ""}
          {:else if outcome.failures.length}{outcome.made} ready, {outcome.failures.length} failed
          {:else}{outcome.made === 1 ? outcome.names[0] : `${outcome.made} files are ready`}{/if}
        </p>
        {#if outcome.failures.length}<p class="problem">{outcome.failures[0].message}</p>{/if}
        {#if outcome.made}<button class="small" onclick={() => invoke("wirl_reveal").catch((e) => (problem = message(e)))}>Show in folder</button>{/if}
        {#if outcome.failures.length}<button class="small" onclick={() => invoke("wirl_open_studio", { slot: 5 })}>Open in Studio</button>{/if}
        <button class="quiet" onclick={close}>Close</button>
      {:else}
        <p class="name" title={selection}>{selection}</p>
        {#if problem}
          <p class="problem" role="alert">{problem}</p>
        {:else}
          <p class="detail" id="wirl-detail">{described.detail}</p>
        {/if}
        <button class="quiet" onclick={close}>Close <kbd>Esc</kbd></button>
      {/if}
    </div>
  </div>
</main>

<style>
  :global(html), :global(body) { margin: 0; overflow: hidden; background: transparent !important; }
  :global(html) { --bg: #f6f7fa; --raised: #fff; --ink: #202838; --muted: #536078; --accent: #355885; --on: #fff; --line: #c9cfdb; }
  :global(html[data-theme="dark"]) { --bg: #10141b; --raised: #202938; --ink: #edf1f7; --muted: #a8b5c9; --accent: #b9cdf4; --on: #182030; --line: #3a465a; }
  /* One unit is 1/420 of the window, whatever the monitor allows it to be. */
  main { --u: calc(100vmin / 420); width: 100vmin; height: 100vmin; color: var(--ink); font: 13px/1.35 system-ui, "Segoe UI", sans-serif; user-select: none; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .disc { position: relative; width: 100%; height: 100%; border-radius: 50%; background: var(--bg); box-shadow: inset 0 0 0 1px var(--line); animation: appear 0.14s ease-out; }
  @keyframes appear { from { opacity: 0; transform: scale(0.96); } }
  button { font: inherit; color: inherit; cursor: pointer; }
  button:focus-visible { outline: 3px solid var(--accent); outline-offset: 2px; }
  .slot {
    position: absolute; left: calc(50% - 54 * var(--u)); top: calc(50% - 54 * var(--u));
    width: calc(108 * var(--u)); height: calc(108 * var(--u)); border-radius: 50%;
    transform: rotate(var(--angle)) translateY(calc(-148 * var(--u))) rotate(calc(-1 * var(--angle)));
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; padding: 6px;
    border: 1px solid var(--line); background: var(--raised); font-weight: 600; text-align: center;
    transition: background-color 0.12s, color 0.12s;
  }
  .slot:not(.empty):hover, .slot:not(.empty):focus-visible { background: var(--accent); color: var(--on); }
  .slot:not(.empty):hover kbd, .slot:not(.empty):focus-visible kbd { color: var(--on); }
  .slot.empty { background: transparent; border-style: dashed; cursor: default; }
  kbd { font: 11px ui-monospace, monospace; color: var(--muted); }
  .hub { position: absolute; inset: calc(126 * var(--u)); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; text-align: center; overflow: hidden; }
  p { margin: 0; max-width: 100%; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .name { font-weight: 600; -webkit-line-clamp: 2; line-clamp: 2; }
  .detail, .problem { color: var(--muted); font-size: 12px; }
  .problem { color: var(--ink); }
  .small { padding: 4px 10px; border-radius: 8px; border: 1px solid var(--line); background: var(--raised); }
  .quiet { border: 0; background: none; color: var(--muted); padding: 2px 8px; border-radius: 6px; font-size: 12px; }
  @media (prefers-reduced-motion: reduce) {
    .disc { animation: none; }
    .slot { transition: none; }
  }
  @media (forced-colors: active) {
    .slot:not(.empty):focus-visible, .slot:not(.empty):hover { outline: 3px solid Highlight; }
  }
</style>
