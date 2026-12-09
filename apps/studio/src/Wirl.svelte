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

  // Stroke icons (24-unit grid) and a hue per kind of action. Static markup only.
  const glyphs: Record<string, string> = {
    convert: '<path d="M4 8h13m0 0-3-3m3 3-3 3M20 16H7m0 0 3-3m-3 3 3 3"/>',
    compress: '<path d="M4 14h6v6m10-10h-6V4M14 10l7-7M3 21l7-7"/>',
    resize: '<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>',
    crop: '<path d="M6 2v14a2 2 0 0 0 2 2h14M2 6h14a2 2 0 0 1 2 2v14"/>',
    rotate: '<path d="M21 12a9 9 0 1 1-3-6.7M21 4v5h-5"/>',
    pdf: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5M9 14h6M9 17h4"/>',
    merge: '<path d="M6 4v6a4 4 0 0 0 4 4h4a4 4 0 0 1 4 4v2M18 4v6a4 4 0 0 1-4 4M12 14v6"/>',
    split: '<path d="M12 3v18M5 8l-2 4 2 4M19 8l2 4-2 4"/>',
    zip: '<path d="M4 7h16v13H4zM4 7l2-3h12l2 3M10 11h4M12 11v5"/>',
    extract: '<path d="M4 7h16v13H4zM4 7l2-3h12l2 3M12 17v-6m0 0-2.5 2.5M12 11l2.5 2.5"/>',
    audio: '<path d="M9 18V6l10-2v12M9 18a3 3 0 1 1-3-3 3 3 0 0 1 3 3zm10-2a3 3 0 1 1-3-3 3 3 0 0 1 3 3z"/>',
    video: '<path d="M3 6h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H3zM17 10l4-2v8l-4-2"/>',
    trim: '<path d="M6 6a3 3 0 1 0 0 .01zm0 12a3 3 0 1 0 0 .01zM8 8l12 10M8 16 20 6"/>',
    text: '<path d="M5 6h14M5 11h14M5 16h9"/>',
    table: '<path d="M4 5h16v14H4zM4 10h16M4 15h16M10 5v14"/>',
    info: '<path d="M12 11v6M12 7.5v.01M3 12a9 9 0 1 0 18 0 9 9 0 0 0-18 0"/>',
    more: '<path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"/>',
    image: '<path d="M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M9 9.5v.01"/>',
    file: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5"/>',
  };
  const looks: [RegExp, string, number][] = [
    [/more/i, "more", 255],
    [/detail/i, "info", 215],
    [/zip|archive|7z|tar|repack/i, "zip", 38],
    [/extract|unzip/i, "extract", 38],
    [/trim|cut/i, "trim", 15],
    [/split/i, "split", 15],
    [/merge|join|combine/i, "merge", 285],
    [/compress|smaller|shrink/i, "compress", 160],
    [/resize|scale/i, "resize", 190],
    [/crop/i, "crop", 190],
    [/rotate|turn/i, "rotate", 190],
    [/pdf/i, "pdf", 8],
    [/m4a|mp3|wav|flac|opus|audio|sound/i, "audio", 172],
    [/mp4|webm|mkv|video|gif/i, "video", 300],
    [/csv|excel|xlsx|sheet/i, "table", 145],
    [/text|word|doc|json|yaml|xml|outline|toml/i, "text", 225],
    [/png|jpe?g|webp|heic|avif|image|photo|tiff|bmp/i, "image", 205],
    [/convert|format|other/i, "convert", 235],
  ];
  const look = (slot: Slot) => {
    const text = `${slot.id} ${slot.title}`;
    const [, glyph, hue] = looks.find(([re]) => re.test(text)) ?? [0, "file", 220];
    return { glyph: glyphs[glyph as string], hue };
  };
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
            style={`--angle:${i * 60}deg;--i:${i};--hue:${look(slot).hue}`}
            tabindex={focused === i ? 0 : -1}
            aria-disabled={!slot.operation}
            aria-label={slot.operation ? slot.title : `Position ${i + 1}, no action`}
            aria-describedby={focused === i ? "wirl-detail" : undefined}
            onclick={() => choose(i)}
            onfocus={() => (focused = i)}
            onpointerenter={() => (hovered = slot.operation ? i : null)}
            onpointerleave={() => (hovered = null)}
          >
            {#if slot.operation}
              <svg class="glyph" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{@html look(slot).glyph}</svg>
              <span>{slot.title}</span><kbd aria-hidden="true">{i + 1}</kbd>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
    <div class="hub" bind:this={panel}>
      {#if view === "running"}
        <span class="spin" aria-hidden="true"></span>
        <p role="status">{running}{progress && progress.total > 1 ? ` · ${progress.completed + 1} of ${progress.total}` : "…"}</p>
        <button class="small" onclick={() => invoke("wirl_cancel")}>Cancel</button>
        <button class="quiet" onclick={close}>Hide</button>
      {:else if view === "done" && outcome}
        {#if !outcome.cancelled && !outcome.failures.length}
          <svg class="tick" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>
        {/if}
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
  :global(html) { --bg: #f4f6fb; --bg2: #e6ebf6; --raised: #ffffff; --ink: #1c2434; --muted: #56627a; --accent: #3a5fa0; --on: #fff; --line: #d3d9e6; --ok: #1f8a5b; --shadow: 0 6px 18px rgb(28 36 52 / 0.14); --tint: 94%; --tile: 0.12; }
  :global(html[data-theme="dark"]) { --bg: #131923; --bg2: #0d1119; --raised: #1c2535; --ink: #eef2f9; --muted: #a9b6cc; --accent: #b9cdf4; --on: #141b29; --line: #33415a; --ok: #5fd3a0; --shadow: 0 8px 22px rgb(0 0 0 / 0.45); --tint: 28%; --tile: 0.22; }
  /* One unit is 1/420 of the window, whatever the monitor allows it to be. */
  main { --u: calc(100vmin / 420); width: 100vmin; height: 100vmin; color: var(--ink); font: 13px/1.35 system-ui, "Segoe UI", "Noto Sans", sans-serif; user-select: none; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .disc {
    position: relative; width: 100%; height: 100%; border-radius: 50%;
    background: radial-gradient(circle at 50% 38%, var(--bg), var(--bg2));
    box-shadow: inset 0 0 0 1px var(--line), inset 0 0 0 calc(10 * var(--u)) rgb(255 255 255 / 0.04);
    animation: appear 0.22s cubic-bezier(0.2, 0.9, 0.3, 1.2);
  }
  /* A faint ring behind the six positions. */
  .disc::before { content: ""; position: absolute; inset: calc(46 * var(--u)); border-radius: 50%; border: 1px dashed var(--line); opacity: 0.55; pointer-events: none; }
  @keyframes appear { from { opacity: 0; transform: scale(0.9); } }
  @keyframes pop { from { opacity: 0; transform: rotate(var(--angle)) translateY(calc(-60 * var(--u))) rotate(calc(-1 * var(--angle))) scale(0.6); } }
  button { font: inherit; color: inherit; cursor: pointer; }
  button:focus-visible { outline: 3px solid var(--accent); outline-offset: 1px; }
  .slot {
    --c: hsl(var(--hue) 62% 46%);
    position: absolute; left: calc(50% - 54 * var(--u)); top: calc(50% - 54 * var(--u));
    width: calc(108 * var(--u)); height: calc(108 * var(--u)); border-radius: 50%;
    transform: rotate(var(--angle)) translateY(calc(-146 * var(--u))) rotate(calc(-1 * var(--angle)));
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: calc(2 * var(--u)); padding: 6px;
    border: 1px solid var(--line); background: var(--raised); box-shadow: var(--shadow);
    font-weight: 600; font-size: 12.5px; text-align: center; line-height: 1.2;
    animation: pop 0.34s cubic-bezier(0.2, 0.9, 0.3, 1.25) both; animation-delay: calc(var(--i) * 28ms);
    transition: background-color 0.14s, color 0.14s, border-color 0.14s, box-shadow 0.14s, scale 0.14s;
  }
  :global(html[data-theme="dark"]) .slot { --c: hsl(var(--hue) 70% 72%); }
  .glyph { width: calc(30 * var(--u)); height: calc(30 * var(--u)); min-width: 20px; min-height: 20px; padding: calc(7 * var(--u)); border-radius: 50%; box-sizing: content-box; color: var(--c); background: color-mix(in srgb, var(--c) calc(var(--tile) * 100%), transparent); transition: background-color 0.14s, color 0.14s; }
  .slot:not(.empty):hover, .slot:not(.empty):focus-visible { scale: 1.04; border-color: var(--c); box-shadow: 0 0 0 2px color-mix(in srgb, var(--c) 45%, transparent), var(--shadow); background: color-mix(in srgb, var(--c) 10%, var(--raised)); }
  .slot:not(.empty):hover .glyph, .slot:not(.empty):focus-visible .glyph { background: var(--c); color: var(--on); }
  .slot:not(.empty):active { scale: 0.97; }
  .slot.empty { background: transparent; border: 1px dashed var(--line); box-shadow: none; opacity: 0.55; cursor: default; }
  kbd { font: 10.5px ui-monospace, "Cascadia Mono", monospace; color: var(--muted); }
  .hub { position: absolute; inset: calc(126 * var(--u)); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; text-align: center; overflow: hidden; }
  .hub :global(*) { animation: fade 0.18s ease-out both; }
  @keyframes fade { from { opacity: 0; } }
  p { margin: 0; max-width: 100%; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .name { font-weight: 650; -webkit-line-clamp: 2; line-clamp: 2; }
  .detail, .problem { color: var(--muted); font-size: 12px; }
  .problem { color: var(--ink); }
  .small { padding: 5px 12px; border-radius: 999px; border: 1px solid var(--line); background: var(--raised); box-shadow: var(--shadow); }
  .small:hover { border-color: var(--accent); }
  .quiet { border: 0; background: none; color: var(--muted); padding: 2px 8px; border-radius: 6px; font-size: 12px; }
  .quiet:hover { color: var(--ink); }
  .spin { width: 22px; height: 22px; border-radius: 50%; border: 3px solid color-mix(in srgb, var(--accent) 25%, transparent); border-top-color: var(--accent); animation: turn 0.8s linear infinite !important; }
  @keyframes turn { to { rotate: 360deg; } }
  .tick { width: 26px; height: 26px; color: var(--ok); }
  .tick path { stroke-dasharray: 24; animation: draw 0.4s 0.05s ease-out both; }
  @keyframes draw { from { stroke-dashoffset: 24; } }
  @media (prefers-reduced-motion: reduce) {
    .disc, .slot, .hub :global(*), .tick path { animation: none !important; }
    .slot { transition: none; }
    .spin { animation-duration: 2.4s !important; }
  }
  @media (forced-colors: active) {
    .slot:not(.empty):focus-visible, .slot:not(.empty):hover { outline: 3px solid Highlight; }
    .slot { border-color: CanvasText; }
  }
</style>
