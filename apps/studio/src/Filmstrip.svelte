<!--
  A video timeline drawn from real frames. When the window can play the video,
  its own decoder draws each tile (the bundled media engine has no H.264
  decoder, which macOS provides itself); otherwise the engine makes one still
  per tile. Dragging scrubs, and in trim mode the two handles set
  the kept range. Keyboard users have the same control in the range fields
  beneath it, so the pointer surface itself stays out of the tab order.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { clockTime } from "./files";

  let { id, src = "", seconds, position, start = 0, end = 0, trim = false, marks = [], disabled = false, onseek, onstart, onend } = $props<{
    id: string; src?: string; seconds: number; position: number; start?: number; end?: number; trim?: boolean; marks?: number[]; disabled?: boolean;
    onseek: (t: number) => void; onstart?: (t: number) => void; onend?: (t: number) => void;
  }>();

  const TILES = 10;
  let frames = $state.raw<(string | HTMLCanvasElement | null)[]>([]);
  let strip: HTMLDivElement | undefined = $state();
  let drag: "start" | "end" | "head" | null = null;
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
    bare = false;
    if (!(length > 0)) return;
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
  const timeAt = (x: number) => {
    const box = strip!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (x - box.left) / box.width)) * seconds;
  };
  function move(t: number) {
    if (drag === "start") onstart?.(t);
    else if (drag === "end") onend?.(t);
    else if (drag === "head") onseek(t);
  }
  function down(e: PointerEvent) {
    if (disabled || !seconds || e.button !== 0) return;
    const handle = (e.target as HTMLElement).dataset.handle;
    drag = handle === "start" || handle === "end" ? handle : "head";
    strip!.setPointerCapture(e.pointerId);
    e.preventDefault();
    move(timeAt(e.clientX));
  }
  function over(e: PointerEvent) {
    hover = seconds ? timeAt(e.clientX) : null;
    if (drag) move(timeAt(e.clientX));
  }
</script>

<div class="filmstrip" class:bare class:trimming={trim} aria-hidden="true" bind:this={strip} onpointerdown={down} onpointermove={over}
  onpointerup={() => (drag = null)} onpointercancel={() => (drag = null)} onpointerleave={() => (hover = null)}>
  <div class="tiles">
    {#each bare ? [] : frames as frame}
      <span class="tile" class:loading={frame === null}>{#if typeof frame === "string"}{#if frame}<img src={`data:image/jpeg;base64,${frame}`} alt="" draggable="false" />{/if}{:else if frame}<span class="drawn" use:place={frame}></span>{/if}</span>
    {/each}
  </div>
  {#if trim}
    <span class="shade" style={`left:0;width:${percent(start)}%`}></span>
    <span class="shade" style={`left:${percent(end)}%;width:${100 - percent(end)}%`}></span>
    <span class="kept" style={`left:${percent(start)}%;width:${percent(end) - percent(start)}%`}></span>
    <span class="handle" data-handle="start" style={`left:${percent(start)}%`}></span>
    <span class="handle end" data-handle="end" style={`left:${percent(end)}%`}></span>
  {/if}
  {#each marks as mark}<span class="mark" style={`left:${percent(mark)}%`}></span>{/each}
  <span class="head" style={`left:${percent(position)}%`}></span>
  {#if hover !== null}<span class="tip" style={`left:${percent(hover)}%`}>{clockTime(Math.round(hover * 10) / 10)}</span>{/if}
</div>

<style>
  .filmstrip { position: relative; height: 62px; margin-inline: 8px; touch-action: none; user-select: none; cursor: pointer; }
  .tiles { display: flex; height: 100%; overflow: hidden; border-radius: var(--r-md, 10px); background: #05070d; box-shadow: inset 0 0 0 1px var(--hairline); }
  .filmstrip.bare { height: 34px; }
  .filmstrip.bare .tiles { background: var(--hover); }
  .filmstrip.bare .handle::after { inset-block: 9px; }
  .tile { flex: 1 1 0; min-width: 0; height: 100%; border-right: 1px solid rgb(255 255 255 / .08); }
  .tile img, .drawn, .drawn :global(canvas) { width: 100%; height: 100%; object-fit: cover; display: block; pointer-events: none; }
  .tile img, .drawn { animation: arrive 220ms var(--ease, ease); }
  .tile.loading { background: linear-gradient(100deg, transparent 30%, rgb(255 255 255 / .08) 50%, transparent 70%) 0 0 / 200% 100%; animation: shimmer 1.2s linear infinite; }
  .shade { position: absolute; top: 0; bottom: 0; background: rgb(5 7 13 / .68); pointer-events: none; }
  .kept { position: absolute; top: 0; bottom: 0; border-block: 3px solid var(--fw-accent); box-sizing: border-box; pointer-events: none; }
  .handle { position: absolute; top: 0; bottom: 0; width: 14px; margin-left: -12px; border-radius: 8px 0 0 8px; background: var(--fw-accent); cursor: ew-resize; transition: filter 120ms; }
  .handle.end { margin-left: -2px; border-radius: 0 8px 8px 0; }
  .handle::after { content: ""; position: absolute; inset: 20px 6px; border-radius: 2px; background: var(--fw-on-accent, #fff); opacity: .85; pointer-events: none; }
  .handle:hover { filter: brightness(1.15); }
  .head { position: absolute; top: -4px; bottom: -4px; width: 2px; margin-left: -1px; border-radius: 2px; background: var(--fw-ink); box-shadow: 0 0 0 1px rgb(0 0 0 / .35); pointer-events: none; }
  .mark { position: absolute; top: 0; bottom: 0; width: 4px; margin-left: -2px; background: var(--fw-panel); box-shadow: 0 0 0 1px rgb(0 0 0 / .4); pointer-events: none; }
  .tip { position: absolute; bottom: calc(100% + 8px); translate: -50% 0; padding: 2px 8px; border-radius: 6px; background: var(--fw-ink); color: var(--fw-page); font-size: var(--t-xs, 12px); font-variant-numeric: tabular-nums; pointer-events: none; z-index: 2; }
  @keyframes shimmer { to { background-position: -200% 0; } }
  @keyframes arrive { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .tile img, .drawn, .tile.loading { animation: none; } }
</style>
