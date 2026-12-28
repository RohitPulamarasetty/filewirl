<!--
  The one timeline of a recording: pictures from the video, the sound's wave, or
  a plain track. It moves the playhead and, when trimming, sets the kept range.
  The pointer works on the whole surface. Each handle holds a native range input,
  so the keyboard and screen readers have the same control in the same place.

  When the window can play the video, its own decoder draws the pictures (the
  bundled media engine has no H.264 decoder, which macOS provides itself);
  otherwise the engine makes one still per picture.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { clockTime, exactTime } from "./files";

  let { id, src = "", seconds, position, start = 0, end = 0, trim = false, pictures = false, peaks = [], tall = false, fine = false, marks = [], disabled = false, label = "Seek", at = position, step, onseek, onstart, onend }: {
    id: string; src?: string; seconds: number; position: number; start?: number; end?: number; trim?: boolean;
    /** Draw pictures from the video. */
    pictures?: boolean;
    /** The sound's loudness, 0 to 255. */
    peaks?: number[];
    /** The wave is all there is to see, so it gets more height. */
    tall?: boolean;
    /** Arrow keys move the playhead by the smallest step, not by a second. */
    fine?: boolean;
    marks?: number[]; disabled?: boolean;
    /** What the playhead sets, for screen readers. */
    label?: string;
    /** What the playhead has set, when that is not just where it is: the chosen picture's own time. */
    at?: number;
    /** The next stop, one smallest step before (-1) or after (1) a time. */
    step: (from: number, by: number) => number;
    onseek: (t: number) => void; onstart?: (t: number) => void; onend?: (t: number) => void;
  } = $props();

  type Handle = "start" | "end" | "head";
  const TILES = 10;
  let frames = $state.raw<(string | HTMLCanvasElement | null)[]>([]);
  let strip: HTMLDivElement | undefined = $state();
  let drag = $state<Handle | null>(null);
  /** From the handle to the pointer, so a grabbed handle does not jump. */
  let grip = 0;
  let hover = $state<number | null>(null);
  /** No frames can be made here (no media engine): a plain track, not black tiles. */
  let bare = $state(false);

  const timeOf = (i: number, length: number) => Math.min(((i + 0.5) / TILES) * length, Math.max(0, length - 0.1));

  const put = (i: number, frame: string | HTMLCanvasElement) => { frames = frames.map((f, n) => (n === i ? frame : f)); };

  /** Waits for one media event; false if the video reports an error or never answers. */
  function once(target: HTMLVideoElement, name: string) {
    return new Promise<boolean>((done) => {
      const end = (ok: boolean) => { clearTimeout(timer); target.removeEventListener(name, good); target.removeEventListener("error", bad); done(ok); };
      const good = () => end(true), bad = () => end(false);
      const timer = setTimeout(bad, 4000);
      target.addEventListener(name, good);
      target.addEventListener("error", bad);
    });
  }

  /** Tiles from the window's own decoder. False when it cannot play this file. */
  async function drawn(url: string, length: number, live: () => boolean) {
    const video = document.createElement("video");
    video.muted = true;
    video.playsInline = true;
    video.preload = "auto";
    video.src = url;
    try {
      if (!(await once(video, "loadeddata")) || !video.videoWidth) return false;
      for (let i = 0; i < TILES && live(); i++) {
        const seeked = once(video, "seeked");
        video.currentTime = timeOf(i, length);
        if (!(await seeked)) return i > 0;
        const canvas = document.createElement("canvas");
        canvas.height = 124;
        canvas.width = Math.round((124 * video.videoWidth) / video.videoHeight);
        canvas.getContext("2d")!.drawImage(video, 0, 0, canvas.width, canvas.height);
        if (live()) put(i, canvas);
      }
      return true;
    } finally {
      video.removeAttribute("src");
      video.load();
    }
  }

  async function stills(file: string, length: number, live: () => boolean) {
    for (let i = 0; i < TILES && live(); i++) {
      const reply = await invoke<{ frame: string | null }>("media_preview", { id: file, at: timeOf(i, length), waveform: false }).catch(() => null);
      if (!live()) return;
      if (i === 0 && !reply?.frame) { bare = true; return; }
      put(i, reply?.frame ?? "");
    }
  }

  $effect(() => {
    const file = id;
    const url = src;
    const length = seconds;
    frames = Array(TILES).fill(null);
    bare = !pictures;
    if (!(length > 0) || !pictures) return;
    let live = true;
    void (async () => {
      const current = () => live;
      if (url && (await drawn(url, length, current))) return;
      if (live) await stills(file, length, current);
    })();
    return () => (live = false);
  });

  /** Places a drawn canvas in its tile. */
  const place = (node: HTMLElement, canvas: HTMLCanvasElement) => { node.replaceChildren(canvas); };

  const percent = (t: number) => (seconds ? Math.max(0, Math.min(100, (t / seconds) * 100)) : 0);
  const wave = $derived(peaks.map((p, i) => `M${i} ${50 - (p / 255) * 48}V${50 + (p / 255) * 48 + 0.5}`).join(""));
  const plain = $derived(bare && !peaks.length);
  const held = $derived(drag === "start" ? start : drag === "end" ? end : drag === "head" ? position : hover);

  const timeAt = (x: number) => {
    const box = strip!.getBoundingClientRect();
    return ((x - box.left) / box.width) * seconds;
  };
  const valueOf = (which: Handle) => (which === "start" ? start : which === "end" ? end : at);
  function set(which: Handle, t: number) {
    const to = Math.max(0, Math.min(seconds, t));
    if (which === "start") onstart?.(to);
    else if (which === "end") onend?.(to);
    else onseek(to);
  }
  function down(e: PointerEvent) {
    if (disabled || !seconds || e.button !== 0) return;
    const grabbed = (e.target as HTMLElement).dataset.handle as Handle | undefined;
    drag = grabbed ?? "head";
    grip = grabbed ? (grabbed === "head" ? position : valueOf(grabbed)) - timeAt(e.clientX) : 0;
    strip!.setPointerCapture(e.pointerId);
    e.preventDefault();
    strip!.querySelector<HTMLInputElement>(`[data-handle="${drag}"] input`)?.focus({ preventScroll: true });
    if (!grabbed) set("head", timeAt(e.clientX));
  }
  function over(e: PointerEvent) {
    hover = seconds ? Math.max(0, Math.min(seconds, timeAt(e.clientX))) : null;
    if (drag) set(drag, timeAt(e.clientX) + grip);
  }
  /** Arrows take the smallest step, with Shift a second; Page Up and Page Down five. */
  function key(e: KeyboardEvent, which: Handle) {
    const from = valueOf(which);
    const way = ["ArrowRight", "ArrowUp"].includes(e.key) ? 1 : ["ArrowLeft", "ArrowDown"].includes(e.key) ? -1 : 0;
    const to = way ? (e.shiftKey || (which === "head" && !fine) ? from + way : step(from, way))
      : e.key === "PageUp" ? from + 5 : e.key === "PageDown" ? from - 5 : e.key === "Home" ? 0 : e.key === "End" ? seconds : null;
    if (to === null || e.metaKey || e.ctrlKey || e.altKey) return;
    e.preventDefault();
    set(which, to);
  }
  /** From a screen reader, which moves by the input's own step. That can be less
      than one picture, so any move goes at least to the next one. */
  function typed(e: Event & { currentTarget: HTMLInputElement }, which: Handle) {
    const input = e.currentTarget, from = valueOf(which), to = input.valueAsNumber;
    const near = step(from, to > from ? 1 : -1);
    set(which, Math.abs(to - from) < Math.abs(near - from) ? near : to);
    // A value the page did not accept must not stay in the input.
    void tick().then(() => (input.value = String(valueOf(which))));
  }
</script>

{#snippet control(which: Handle, name: string)}
  <input type="range" min="0" max={seconds} step="0.01" value={valueOf(which)} aria-label={name} aria-valuetext={exactTime(valueOf(which))} {disabled}
    onkeydown={(e) => key(e, which)} oninput={(e) => typed(e, which)} />
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions: the inputs inside carry the keyboard -->
<div class="timeline" class:plain class:trimming={trim} class:holding={drag !== null} class:off={disabled} role="group" aria-label="Timeline" bind:this={strip} onpointerdown={down} onpointermove={over}
  onpointerup={() => (drag = null)} onpointercancel={() => (drag = null)} onlostpointercapture={() => (drag = null)} onpointerleave={() => (hover = null)}>
  <div class="lanes" aria-hidden="true">
    {#if !bare}
      <div class="tiles">
        {#each frames as frame}
          <span class="tile" class:loading={frame === null}>{#if typeof frame === "string"}{#if frame}<img src={`data:image/jpeg;base64,${frame}`} alt="" draggable="false" />{/if}{:else if frame}<span class="drawn" use:place={frame}></span>{/if}</span>
        {/each}
      </div>
    {/if}
    {#if wave}<svg class="wave" class:tall viewBox={`0 0 ${peaks.length} 100`} preserveAspectRatio="none"><path d={wave} /></svg>{/if}
    {#if plain}<span class="done" style={`width:${percent(position)}%`}></span>{/if}
  </div>
  {#if trim}
    <span class="shade" style={`left:0;width:${percent(start)}%`}></span>
    <span class="shade" style={`left:${percent(end)}%;width:${100 - percent(end)}%`}></span>
    <span class="kept" style={`left:${percent(start)}%;width:${percent(end) - percent(start)}%`}></span>
  {/if}
  {#each marks as mark}<span class="mark" style={`left:${percent(mark)}%`}></span>{/each}
  <!-- In the order they are read: start, playhead, end. -->
  {#if trim}<span class="handle" class:held={drag === "start"} data-handle="start" style={`left:${percent(start)}%`}>{@render control("start", "Trim start")}</span>{/if}
  <span class="head" class:held={drag === "head"} data-handle="head" style={`left:${percent(position)}%`}>{@render control("head", label)}</span>
  {#if trim}<span class="handle end" class:held={drag === "end"} data-handle="end" style={`left:${percent(end)}%`}>{@render control("end", "Trim end")}</span>{/if}
  {#if held !== null}<span class="tip" aria-hidden="true" style={`left:${percent(held)}%`}>{drag ? exactTime(held) : clockTime(Math.round(held * 10) / 10)}</span>{/if}
</div>

<style>
  .timeline { position: relative; margin: 8px 12px 0; touch-action: none; user-select: none; cursor: pointer; }
  .timeline.holding { cursor: ew-resize; }
  .timeline.off { cursor: default; opacity: .6; }
  .lanes { position: relative; overflow: hidden; border-radius: var(--r-md, 10px); background: color-mix(in srgb, var(--fw-accent) 6%, var(--fw-panel)); box-shadow: inset 0 0 0 1px var(--hairline); }
  .tiles { display: flex; height: 58px; background: #05070d; }
  .tile { flex: 1 1 0; min-width: 0; height: 100%; border-right: 1px solid rgb(255 255 255 / .08); }
  .tile img, .drawn, .drawn :global(canvas) { width: 100%; height: 100%; object-fit: cover; display: block; pointer-events: none; }
  .tile img, .drawn { animation: arrive 220ms var(--ease, ease); }
  .tile.loading { background: linear-gradient(100deg, transparent 30%, rgb(255 255 255 / .08) 50%, transparent 70%) 0 0 / 200% 100%; animation: shimmer 1.2s linear infinite; }
  .wave { display: block; width: 100%; height: 30px; color: var(--fw-accent); }
  .wave.tall { height: 132px; }
  .wave path { stroke: currentColor; stroke-width: 1.4; vector-effect: non-scaling-stroke; opacity: .7; }
  /* Nothing to draw: a plain track, taller when it has trim handles. */
  .plain .lanes { height: 8px; border-radius: 4px; background: var(--hover); }
  .plain.trimming .lanes { height: 34px; border-radius: var(--r-md, 10px); }
  .plain { padding-block: 8px; margin-top: 0; }
  .plain.trimming { padding: 0; margin-top: 8px; }
  .done { position: absolute; inset: 0 auto 0 0; background: var(--fw-accent); }
  .plain.trimming .done { display: none; }
  .shade { position: absolute; top: 0; bottom: 0; background: color-mix(in srgb, var(--fw-page) 74%, transparent); pointer-events: none; }
  .timeline:has(.tiles) .shade { background: rgb(5 7 13 / .68); }
  .kept { position: absolute; top: 0; bottom: 0; border-block: 3px solid var(--fw-accent); box-sizing: border-box; pointer-events: none; }
  .handle { position: absolute; z-index: 1; top: 0; bottom: 0; width: 14px; margin-left: -12px; border-radius: 8px 0 0 8px; background: var(--fill); cursor: ew-resize; transition: filter 120ms, box-shadow 120ms; }
  .handle.end { margin-left: -2px; border-radius: 0 8px 8px 0; }
  .handle::before { content: ""; position: absolute; inset: 0 -1px 0 -10px; }
  .handle.end::before { inset: 0 -10px 0 -1px; }
  .handle::after { content: ""; position: absolute; top: 50%; left: 6px; width: 2px; height: min(22px, 50%); translate: 0 -50%; border-radius: 2px; background: var(--on-fill); opacity: .85; }
  .handle:hover, .handle.held { filter: brightness(1.15); }
  .handle.held { box-shadow: 0 0 0 4px color-mix(in srgb, var(--fw-accent) 28%, transparent); }
  .head { position: absolute; z-index: 2; top: -3px; bottom: -3px; width: 2px; margin-left: -1px; border-radius: 2px; background: var(--fw-ink); box-shadow: 0 0 0 1px color-mix(in srgb, var(--fw-panel) 70%, transparent); pointer-events: none; }
  .head::before { content: ""; position: absolute; top: -7px; left: 50%; width: 12px; height: 12px; translate: -50% 0; border-radius: 50%; background: var(--fw-ink); box-shadow: 0 0 0 2px var(--fw-panel); pointer-events: auto; cursor: grab; }
  .head.held::before { cursor: grabbing; }
  .plain:not(.trimming) .head { top: 0; bottom: 0; background: none; box-shadow: none; }
  .plain:not(.trimming) .head::before { top: 50%; width: 16px; height: 16px; translate: -50% -50%; background: var(--fw-accent); }
  /* No wider than its handle, against the shared slider style: it must not make the page scroll sideways. */
  .timeline span > input[type="range"] { appearance: none; position: absolute; inset: 0; width: 100%; height: 100%; min-width: 0; min-height: 0; margin: 0; padding: 0; opacity: 0; pointer-events: none; }
  .handle:has(input:focus-visible) { outline: 2px solid var(--fw-accent); outline-offset: 2px; }
  .head:has(input:focus-visible)::before { outline: 2px solid var(--fw-accent); outline-offset: 3px; }
  .mark { position: absolute; top: 0; bottom: 0; width: 4px; margin-left: -2px; background: var(--fw-panel); box-shadow: 0 0 0 1px rgb(0 0 0 / .4); pointer-events: none; }
  .tip { position: absolute; z-index: 3; bottom: calc(100% + 14px); translate: -50% 0; padding: 2px 8px; border-radius: 6px; background: var(--fw-ink); color: var(--fw-page); font-size: var(--t-xs, 12px); font-variant-numeric: tabular-nums; pointer-events: none; }
  @keyframes shimmer { to { background-position: -200% 0; } }
  @keyframes arrive { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .tile img, .drawn, .tile.loading { animation: none; } .handle { transition: none; } }
</style>
