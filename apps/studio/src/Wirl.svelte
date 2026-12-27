<script lang="ts">
  // The radial menu for Windows and Linux. The native side picks the six
  // positions and runs them; this page only names a position. It is made ahead
  // of time and rests, showing nothing, until files are chosen or dragged.
  import { Channel, invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import logo from "../../../assets/brand/filewirl-192.png";

  type Slot = { id: string; title: string; detail: string; operation: { kind: string } | null };
  type Done = { names: string[]; made: number; failures: { name: string; message: string }[]; notices?: string[]; cancelled: boolean };

  const more: Slot = { id: "more", title: "More tools", detail: "Open these files in Studio", operation: { kind: "more_tools" } };
  const blank: Slot = { id: "", title: "", detail: "", operation: null };

  let slots = $state<Slot[]>([blank, blank, blank, blank, blank, more]);
  let selection = $state("Reading files…");
  let view = $state<"rest" | "loading" | "ready" | "running" | "done">("rest");
  let focused = $state(5);
  let hovered = $state<number | null>(null);
  /** Files are being dragged over the wheel, so the pointer sends no events. */
  let held = $state(false);
  /** Opened by a drag, until it closes: no entrance animations. */
  let swift = $state(false);
  let progress = $state<{ completed: number; total: number } | null>(null);
  let outcome = $state<Done | null>(null);
  let problem = $state("");
  let running = $state("");
  let waiting = $state(false);
  let buttons: SVGGElement[] = [];
  let panel = $state<HTMLDivElement>();
  /** The wheel opens with the pointer on the name, where a tip would cover it.
      So a name has one only if it is cut off, and once the pointer moves on it. */
  let cut = $state(false);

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
    [/subtitle|srt|vtt|shift/i, "text", 225],
    [/qr|barcode/i, "image", 205],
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
    const [, glyph] = looks.find(([re]) => re.test(text)) ?? [0, "file"];
    return { glyph: glyphs[glyph as string] };
  };

  // The wheel shows only real actions (at most six), clockwise from the top, and
  // divides the whole ring between them, so two actions get half a ring each.
  // `slot` stays the position the worker knows the action by. Angles are
  // degrees from twelve o'clock.
  const C = 210, OUTER = 192, INNER = 90, LABEL = 143;
  const polar = (r: number, deg: number) => {
    const a = (deg * Math.PI) / 180;
    return [C + r * Math.sin(a), C - r * Math.cos(a)];
  };
  const items = $derived(
    view === "loading" || view === "rest" ? [] : slots.map((slot, slotIndex) => ({ slot, slotIndex })).filter((item) => item.slot.operation),
  );
  const wedge = (j: number, n: number) => {
    if (n === 1) {
      const ring = (r: number) => `M${C} ${C - r}A${r} ${r} 0 1 1 ${C} ${C + r}A${r} ${r} 0 1 1 ${C} ${C - r}Z`;
      return ring(OUTER) + ring(INNER);
    }
    const span = 360 / n;
    const a0 = j * span - span / 2, a1 = j * span + span / 2;
    const [x0, y0] = polar(INNER, a0), [x1, y1] = polar(OUTER, a0), [x2, y2] = polar(OUTER, a1), [x3, y3] = polar(INNER, a1);
    return `M${x0} ${y0}L${x1} ${y1}A${OUTER} ${OUTER} 0 0 1 ${x2} ${y2}L${x3} ${y3}A${INNER} ${INNER} 0 0 0 ${x0} ${y0}Z`;
  };
  // A lone action fills the whole ring, so its label sits at the top of the
  // band, outside the hub. (At the centre it was hidden behind the hub.)
  const anchor = (j: number, n: number) => polar(LABEL, n === 1 ? 0 : (j * 360) / n);
  const ticks = Array.from({ length: 72 }, (_, n) => {
    const major = n % 6 === 0;
    const [x0, y0] = polar(major ? 199 : 201, n * 5), [x1, y1] = polar(206, n * 5);
    return { x0, y0, x1, y1, major };
  });
  function activate(event: KeyboardEvent, i: number) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      event.stopPropagation();
      void choose(i);
    }
  }
  const described = $derived(slots[hovered ?? focused]);
  /** A total of zero marks a percentage; otherwise it counts files. */
  const progressText = (p: { completed: number; total: number } | null) =>
    p && p.total === 0 ? ` · ${p.completed}%` : p && p.total > 1 ? ` · ${Math.min(p.completed + 1, p.total)} of ${p.total}` : "…";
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
    const slot = slots[i], mine = turn;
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
      const done = await invoke<Done>("wirl_run", { slot: i, progress: updates });
      // Files that waited have already replaced this selection.
      if (mine !== turn) return;
      outcome = done;
      view = "done";
      void tick().then(() => panel?.querySelector("button")?.focus());
    } catch (e) {
      if (mine !== turn) return;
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
      const item = items[Number(event.key) - 1];
      if (item) void choose(item.slotIndex);
    }
  }

  type Point = { x: number; y: number };
  type PageEvent = { event: "open"; held: boolean } | ({ event: "over" | "drop" } & Point) | { event: "leave" | "rest" };

  /** The position under a point given as fractions of the window, if any. */
  function under({ x, y }: Point) {
    const dx = x * 2 * C - C, dy = y * 2 * C - C, n = items.length;
    const away = Math.hypot(dx, dy);
    if (view !== "ready" || !n || away < INNER - 12 || away > 206) return null;
    const turn = ((Math.atan2(dx, -dy) * 180) / Math.PI + 360 + 180 / n) % 360;
    return items[Math.floor(turn / (360 / n)) % n].slotIndex;
  }
  let point: Point | null = null;
  function native(message: PageEvent) {
    if (message.event === "open") void open(message.held);
    else if (message.event === "rest") rest();
    else if (message.event === "leave") { point = null; hovered = null; }
    else if (message.event === "over") { held = true; point = message; hovered = under(message); }
    else if (message.event === "drop") {
      held = false;
      // Dropped before the actions appeared: they stay up to be clicked.
      if (view === "loading") return;
      const chosen = under(message);
      hovered = null;
      if (chosen === null) close();
      else void choose(chosen);
    }
  }
  function rest() {
    turn += 1;
    slots = [blank, blank, blank, blank, blank, more];
    view = "rest";
    held = waiting = false;
    hovered = point = progress = outcome = null;
    problem = "";
  }

  /** Counts selections, so a slow answer never replaces a newer one. */
  let turn = 0;
  async function open(dragged: boolean) {
    rest();
    const mine = turn;
    held = swift = dragged;
    cut = false;
    selection = "Reading files…";
    view = "loading";
    if (!held) void focus(5);
    try {
      const wheel = await invoke<{ names: string[]; count: number; slots: Slot[]; working: boolean }>("wirl_load");
      if (mine !== turn) return;
      if (!wheel.count) return rest();
      slots = wheel.slots;
      selection = wheel.count === 1 ? wheel.names[0] : `${wheel.count} files`;
      view = "ready";
      if (wheel.working) {
        // The native side opens the new files here when it ends.
        view = "running";
        running = "Finishing the last action";
        waiting = true;
        void tick().then(() => panel?.querySelector("button")?.focus());
      } else if (held) {
        await tick();
        if (point) hovered = under(point);
      } else void focus(step(5, 1));
    } catch (e) {
      if (mine !== turn) return;
      selection = "Files not read";
      problem = message(e);
      view = "ready";
    }
  }
  onMount(async () => {
    const updates = new Channel<PageEvent>();
    updates.onmessage = native;
    await invoke("wirl_subscribe", { updates });
    // Files may have been chosen before this page was listening.
    if (view === "rest") void open(false);
  });
</script>

<svelte:window onkeydown={keys} />

<main>
  <h1 class="sr">Filewirl quick actions</h1>
  {#if view !== "rest"}
  <div class="disc" class:held class:swift class:wide={view === "running" || view === "done"}>
    <svg class="ring" viewBox="0 0 420 420" aria-hidden={view === "running" || view === "done" ? "true" : undefined}>
      <circle class="panel" cx="210" cy="210" r="205" />
      <circle class="rim" cx="210" cy="210" r="197" />
      {#each ticks as t}<line class:major={t.major} class="tk" x1={t.x0} y1={t.y0} x2={t.x1} y2={t.y1} />{/each}
      {#if view === "loading" || view === "ready"}
        <g role="menu" aria-label="Quick actions" aria-busy={view === "loading"}>
          {#each items as { slot, slotIndex: i }, j (i)}
            {@const [x, y] = anchor(j, items.length)}
            <g
              bind:this={buttons[i]}
              role="menuitem"
              class="seg"
              class:empty={!slot.operation}
              class:over={held && hovered === i}
              style={`--i:${i}`}
              tabindex={focused === i ? 0 : -1}
                            aria-label={slot.title}
              aria-describedby={focused === i ? "wirl-detail" : undefined}
              onclick={() => choose(i)}
              onkeydown={(e) => activate(e, i)}
              onfocus={() => (focused = i)}
              onpointerenter={() => { hovered = slot.operation ? i : null; if (slot.operation && view === "ready") void focus(i); }}
              onpointerleave={() => (hovered = null)}
            >
              <path class="shape" d={wedge(j, items.length)} />
              {#if slot.operation}
                <g class="glyph" transform={`translate(${x - 13} ${y - 36}) scale(1.0833)`} fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{@html look(slot).glyph}</g>
                <text class="label" x={x} y={y + 10} text-anchor="middle">{slot.title}</text>
                <text class="key" x={x} y={y + 28} text-anchor="middle" aria-hidden="true">{j + 1}</text>
              {/if}
            </g>
          {/each}
        </g>
      {/if}
    </svg>
    <div class="hub" bind:this={panel}>
      {#if view === "running"}
        <span class="spin" aria-hidden="true"></span>
        <p role="status">{running}{progressText(progress)}</p>
        {#if waiting}<p class="detail">Your new files open next.</p>{/if}
        <button class="small" onclick={() => invoke("wirl_cancel")}>Cancel</button>
        <button class="quiet" onclick={close}>Hide</button>
      {:else if view === "done" && outcome}
        {#if !outcome.cancelled && !outcome.failures.length && !outcome.notices?.length}
          <svg class="tick" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>
        {/if}
        <p role="status">
          {#if outcome.cancelled}Stopped.{outcome.made ? ` ${outcome.made} ready.` : ""}
          {:else if outcome.failures.length}{outcome.made} ready, {outcome.failures.length} failed
          {:else}{outcome.made === 1 ? outcome.names[0] : `${outcome.made} files are ready`}{/if}
        </p>
        {#if problem}<p class="problem" role="alert">{problem}</p>
        {:else if outcome.failures.length}<p class="problem">{outcome.failures[0].message}</p>
        {:else if outcome.notices?.length}<p class="problem" title={outcome.notices.join("\n")}>{outcome.notices[0]}{outcome.notices.length > 1 ? ` And ${outcome.notices.length - 1} more.` : ""}</p>{/if}
        {#if outcome.made}<button class="small" onclick={() => (problem = "", invoke("wirl_reveal")).catch((e) => (problem = message(e)))}>Show in folder</button>{/if}
        {#if outcome.failures.length}<button class="small" onclick={() => invoke("wirl_open_studio", { slot: 5 }).catch((e) => (problem = message(e)))}>Open in Studio</button>{/if}
        <button class="quiet" onclick={close}>Close</button>
      {:else}
        <img class="mark" src={logo} alt="" width="40" height="40" draggable="false" />
        <p class="name" onpointermove={({ currentTarget: line }) => (cut = line.scrollWidth > line.clientWidth)} title={cut ? selection : undefined}>{selection}</p>
        {#if problem}
          <p class="problem" role="alert">{problem}</p>
        {:else}
          <p class="detail" id="wirl-detail">{held && hovered === null ? "" : described.detail}</p>
        {/if}
        {#if held}<p class="detail">Drop on an action</p>{:else}<button class="quiet" onclick={close}>Close <kbd>Esc</kbd></button>{/if}
      {/if}
    </div>
  </div>
  {/if}
</main>

<style>
  :global(html), :global(body) { margin: 0; overflow: hidden; background: transparent !important; }
  :global(html) { --panel: #f3f5fa; --hubbg: #ffffff; --seg: #e9ecf5; --ink: #1c2434; --muted: #56627a; --accent: #4a5ae8; --on: #ffffff; --line: #c9d0e0; --ok: #1f8a5b; --tickc: #9aa5bd; }
  :global(html[data-theme="dark"]) { --panel: #131419; --hubbg: #15161b; --seg: #1b1d23; --ink: #d6dae4; --muted: #9ea7ba; --accent: #a8b4fb; --on: #11142a; --line: #34363f; --ok: #5fd3a0; --tickc: #565a66; }
  /* One unit is 1/420 of the window, whatever the monitor allows it to be. */
  main { --u: calc(100vmin / 420); width: 100vmin; height: 100vmin; color: var(--ink); font: 13px/1.35 system-ui, "Segoe UI", "Noto Sans", sans-serif; user-select: none; }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .disc { position: relative; width: 100%; height: 100%; animation: appear 0.22s cubic-bezier(0.2, 0.9, 0.3, 1.15); }
  @keyframes appear { from { opacity: 0; transform: scale(0.92); } }
  .ring { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
  .panel { fill: var(--panel); filter: drop-shadow(0 6px 18px rgb(0 0 0 / 0.28)); }
  .rim { fill: none; stroke: var(--line); stroke-width: 1.2; }
  .tk { stroke: var(--tickc); stroke-width: 0.8; opacity: 0.55; }
  .tk.major { stroke-width: 1.2; opacity: 0.9; }
  .seg { outline: none; cursor: pointer; transform-origin: 210px 210px; animation: seg-in 0.34s cubic-bezier(0.2, 0.9, 0.3, 1.2) both; animation-delay: calc(var(--i) * 30ms); }
  @keyframes seg-in { from { opacity: 0; transform: scale(0.82); } }
  .shape { fill-rule: evenodd; fill: var(--seg); stroke: var(--panel); stroke-width: 7; stroke-linejoin: round; transition: fill 0.14s; }
  .glyph { stroke: var(--ink); transition: stroke 0.14s; }
  .label { fill: var(--ink); font-size: 13.5px; font-weight: 500; transition: fill 0.14s; }
  .key { fill: var(--muted); font: 10.5px ui-monospace, "Cascadia Mono", monospace; transition: fill 0.14s; }
  /* During a drag the page only knows where the mouse was before it. */
  .held .seg { pointer-events: none; }
  .seg:not(.empty):hover .shape, .seg:not(.empty):focus-visible .shape, .seg.over .shape { fill: var(--accent); }
  .seg:not(.empty):hover .label, .seg:not(.empty):focus-visible .label, .seg.over .label, .seg:not(.empty):hover .key, .seg:not(.empty):focus-visible .key, .seg.over .key { fill: var(--on); }
  .seg:not(.empty):hover .glyph, .seg:not(.empty):focus-visible .glyph, .seg.over .glyph { stroke: var(--on); }
  .seg:focus-visible .shape { stroke: var(--panel); }
  .seg.empty { cursor: default; }
  .seg.empty .shape { fill: none; stroke: var(--line); stroke-width: 1; stroke-dasharray: 3 5; opacity: 0.6; }
  button { font: inherit; color: inherit; cursor: pointer; }
  button:focus-visible { outline: 3px solid var(--accent); outline-offset: 1px; }
  .hub {
    position: absolute; inset: calc(124 * var(--u)); border-radius: 50%; background: var(--hubbg); box-shadow: inset 0 0 0 1px var(--line), 0 0 0 calc(5 * var(--u)) var(--panel);
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; padding: calc(14 * var(--u)); text-align: center; overflow: hidden;
    transition: inset 0.2s ease;
  }
  /* Under a drag every moment counts, so nothing makes an entrance. */
  .disc.swift, .disc.swift .seg, .disc.swift .hub :global(*) { animation: none; }
  .disc.swift .shape, .disc.swift .glyph, .disc.swift .label, .disc.swift .key { transition-duration: 0.06s; }
  .disc.wide .hub { inset: calc(60 * var(--u)); padding: calc(30 * var(--u)); gap: 6px; }
  .hub :global(*) { animation: fade 0.18s ease-out both; }
  @keyframes fade { from { opacity: 0; } }
  .mark { width: calc(40 * var(--u)); height: calc(40 * var(--u)); object-fit: contain; filter: drop-shadow(0 2px 4px rgb(0 0 0 / 0.3)); }
  p { margin: 0; max-width: 100%; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .name { font-weight: 650; font-size: 12.5px; display: block; white-space: nowrap; text-overflow: ellipsis; }
  .detail, .problem { color: var(--muted); font-size: 11.5px; line-height: 1.3; -webkit-line-clamp: 2; line-clamp: 2; }
  .problem { color: var(--ink); }
  .small { padding: 5px 14px; border-radius: 999px; border: 1px solid var(--line); background: var(--seg); }
  .small:hover { border-color: var(--accent); }
  .quiet { border: 0; background: none; color: var(--muted); padding: 1px 8px; border-radius: 6px; font-size: 11.5px; }
  .quiet:hover { color: var(--ink); }
  kbd { font: 10.5px ui-monospace, "Cascadia Mono", monospace; color: var(--muted); }
  .spin { width: 24px; height: 24px; border-radius: 50%; border: 3px solid color-mix(in srgb, var(--accent) 25%, transparent); border-top-color: var(--accent); animation: turn 0.8s linear infinite !important; }
  @keyframes turn { to { rotate: 360deg; } }
  .hub :global(.tick) { width: 28px; height: 28px; color: var(--ok); }
  .hub :global(.tick path) { stroke-dasharray: 24; animation: draw 0.4s 0.05s ease-out both; }
  @keyframes draw { from { stroke-dashoffset: 24; } }
  @media (prefers-reduced-motion: reduce) {
    .disc, .seg, .hub :global(*), .hub :global(.tick path) { animation: none !important; }
    .shape, .glyph, .label, .key, .hub { transition: none; }
    .spin { animation-duration: 2.4s !important; }
  }
  @media (forced-colors: active) {
    .shape { stroke: CanvasText; fill: Canvas; }
    .seg:not(.empty):focus-visible .shape, .seg.over .shape, .seg:not(.empty):hover .shape { fill: Highlight; }
    .label, .glyph { fill: CanvasText; stroke: CanvasText; }
  }
</style>
