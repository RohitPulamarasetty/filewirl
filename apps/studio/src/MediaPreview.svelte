<!--
  Playback of one chosen file or saved result, with an optional trim bar and
  frame picker. The page names files only by id; the native side streams them
  over the local filewirl-media scheme. WebKitGTK plays nothing from an app's own
  scheme, so on Linux the page holds the file itself instead. What the window can't play is shown as
  still frames made by the media engine.
-->
<script lang="ts">
  import Timeline from "./Timeline.svelte";
  import { track } from "./controls/track";
  import { type Snippet, untrack } from "svelte";
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { clockTime, exactTime, parseTime } from "./files";

  type Facts = { seconds: number | null; details: [string, string][]; frame: string | null; peaks: number[] };

  let {
    id,
    name,
    video,
    picture = false,
    mode = "play",
    start = $bindable(""),
    end = $bindable(""),
    active = true,
    disabled = false,
    marks = [],
    onmark,
    length = $bindable(0),
    overlay,
  }: {
    id: string;
    name: string;
    /** It has a picture track. */
    video: boolean;
    /** A still or animated picture, such as a GIF or a saved frame. */
    picture?: boolean;
    /** `trim` adds start and end markers, `frame` picks one moment, `result` shows facts. */
    mode?: "play" | "trim" | "frame" | "result";
    start?: string;
    end?: string;
    active?: boolean;
    disabled?: boolean;
    /** Times where the recording is divided, drawn on the timeline. */
    marks?: number[];
    /** Adds a division at a time; shows the "Split here" button. */
    onmark?: (t: number) => void;
    /** The length in seconds, once it is known. */
    length?: number;
    /** Drawn exactly over the picture; gets its size in pixels. */
    overlay?: Snippet<[number, number]>;
  } = $props();

  let player = $state<HTMLMediaElement | null>(null);
  let unplayable = $state(false);
  let facts = $state<Facts | null>(null);
  let still = $state<string | null>(null);
  let stillBusy = $state(false);
  /** A still was asked for and answered, so a missing picture is final. */
  let stillTried = $state(false);
  let attempt = $state(0);
  let playerSeconds = $state(0);
  let position = $state(0);
  let playing = $state(false);
  let volume = $state(1);
  let muted = $state(false);
  let stage = $state<HTMLElement | null>(null);

  /** WebKitGTK gives a player's address to GStreamer, which can't open an app's own scheme. */
  const holds = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
  /** The address of the file held by this page, once the scheme has failed. */
  let held = $state("");
  let holding = $state(false);
  let tooLarge = $state(false);
  let asked = 0;

  /** The player can't open the file. Where that may be the scheme's fault, the page fetches it once. */
  async function failed() {
    if (!holds || held || holding) { if (!holding) unplayable = true; return; }
    const file = id, turn = ++asked, parts: ArrayBuffer[] = [];
    holding = true;
    try {
      for (let from = 0; ;) {
        const part = await invoke<ArrayBuffer>("media_bytes", { id: file, from });
        if (turn !== asked) return;
        if (!part.byteLength) break;
        parts.push(part);
        from += part.byteLength;
      }
      if (!parts.length) throw new Error("empty");
      held = URL.createObjectURL(new Blob(parts));
    } catch (reason) {
      if (turn !== asked) return;
      tooLarge = String(reason).includes("too large");
      unplayable = true;
    } finally {
      if (turn === asked) holding = false;
    }
  }

  const source = $derived.by(() => {
    if (held) return held;
    try {
      return convertFileSrc(id, "filewirl-media");
    } catch {
      return "";
    }
  });
  let playerSize = $state<[number, number] | null>(null);
  /** From the player, or from the engine's facts when the window can't play it. */
  const size = $derived.by((): [number, number] | null => {
    if (playerSize) return playerSize;
    for (const [, value] of facts?.details ?? []) {
      const match = /(\d{2,5}) × (\d{2,5})/.exec(value);
      if (match) return [Number(match[1]), Number(match[2])];
    }
    return null;
  });
  const seconds = $derived(playerSeconds || facts?.seconds || 0);

  $effect(() => { length = seconds; });
  /** Pictures a second, or 0 when unknown. Rates such as 29.97 are thousandths of 1001. */
  const rate = $derived.by(() => {
    const read = video ? Number(/([\d.]+)/.exec(facts?.details.find(([label]) => label === "Frame rate")?.[1] ?? "")?.[1]) || 0 : 0;
    const ntsc = (Math.round(read) * 1000) / 1001;
    return read % 1 && Math.abs(read - ntsc) < 0.01 ? ntsc : read;
  });
  // A different file starts over.
  $effect(() => {
    const file = id;
    let live = true;
    void attempt;
    unplayable = false;
    tooLarge = false;
    holding = false;
    facts = null;
    still = null;
    stillTried = false;
    playerSeconds = 0;
    playerSize = null;
    position = 0;
    // Whatever was held belongs to the file before.
    const release = () => { asked++; if (held) URL.revokeObjectURL(held); held = ""; };
    if (picture) return;
    void invoke<Facts>("media_preview", { id: file, at: null, waveform: untrack(() => mode) !== "result" })
      .then((r) => { if (live && r) facts = r; })
      .catch(() => {});
    return () => { live = false; untrack(release); };
  });
  // Stills stand in for playback, a moment after the position settles.
  $effect(() => {
    if (!unplayable || !video) return;
    const file = id;
    let live = true;
    const at = Math.min(position, Math.max(0, seconds - 0.1));
    const timer = setTimeout(() => {
      stillBusy = true;
      void invoke<Facts>("media_preview", { id: file, at, waveform: false })
        .then((r) => { if (live) still = r?.frame ?? null; })
        .catch(() => { if (live) still = null; })
        .finally(() => { stillBusy = false; if (live) stillTried = true; });
    }, 200);
    return () => { live = false; clearTimeout(timer); };
  });
  $effect(() => {
    if (!active) player?.pause();
  });

  function loaded() {
    if (!player) return;
    playerSeconds = Number.isFinite(player.duration) ? player.duration : 0;
    // Some containers open with sound but no picture the window can decode.
    const { videoWidth, videoHeight } = player as HTMLVideoElement;
    if (video && videoWidth === 0) unplayable = true;
    else if (video) playerSize = [videoWidth, videoHeight];
    // The macOS window paints no picture until the player has moved.
    if (video && !unplayable && player.currentTime === 0) player.currentTime = 0.001;
  }

  const startAt = $derived.by(() => {
    const t = parseTime(start);
    return typeof t === "number" ? Math.min(t, seconds) : 0;
  });
  const endAt = $derived.by(() => {
    const t = parseTime(end);
    return typeof t === "number" ? Math.min(t, seconds) : seconds;
  });
  const round = (t: number) => Math.round(t * 10) / 10;
  const exact = (t: number) => Math.round(t * 100) / 100;
  // Times are kept in hundredths. A cut at a picture is written just before it,
  // so that picture is the first one kept (or, at the end, the first left out).
  const frameAt = (t: number) => Math.floor(t * rate + 1e-3);
  const frameOf = (cut: number) => Math.ceil(cut * rate - 1e-6);
  const cutAt = (t: number) => (rate ? Math.floor((frameAt(t) * 100) / rate + 1e-6) / 100 : exact(t));
  /** The middle of a picture, where the player surely shows it. */
  const middle = (picture: number) => Math.max(0, Math.min(seconds, (picture + 0.5) / rate));
  /** One picture on, or a tenth of a second when there are none to count. */
  const next = (from: number, by: number) =>
    rate ? (frameOf(from) + by) / rate : (by > 0 ? Math.floor(from * 10 + by + 1e-6) : Math.ceil(from * 10 + by - 1e-6)) / 10;
  /** The shortest piece that can be kept. */
  const least = $derived(Math.max(0.1, rate ? 1 / rate : 0));
  function go(t: number) {
    position = t;
    if (player && !unplayable) player.currentTime = t;
  }
  function seek(t: number) {
    if (mode === "frame") { pick(t); go(rate ? middle(frameAt(t)) : t); }
    else go(t);
  }
  function setStart(t: number) {
    const value = cutAt(Math.max(0, Math.min(t, endAt - least)));
    start = value > 0 ? exactTime(value) : "";
    go(rate ? middle(frameOf(value)) : value);
  }
  function setEnd(t: number) {
    const to = Math.min(seconds, Math.max(t, startAt + least)), whole = to >= seconds - 0.005;
    const value = whole ? seconds : cutAt(to);
    end = whole ? "" : exactTime(value);
    go(rate && !whole ? middle(frameOf(value) - 1) : value);
  }
  /** The picture to save. Zero is shown as empty. */
  function pick(t: number) {
    // The end of a video is not a picture: the last one starts a little before it.
    const last = rate ? (Math.ceil(seconds * rate - 1e-3) - 1) / rate : seconds - 0.01;
    const value = cutAt(Math.max(0, Math.min(t, last)));
    start = value > 0 ? exactTime(value) : "";
  }
  // A time typed in the settings moves the playhead to that picture.
  $effect(() => {
    if (mode !== "frame" || !seconds) return;
    const at = rate ? middle(frameOf(startAt)) : startAt;
    untrack(() => { if (!playing && Math.abs(at - position) > (rate ? 0.6 / rate : 0.05)) go(at); });
  });
  function toggle() {
    if (!player) return;
    if (player.paused) {
      // Playback stays inside the chosen range when trimming.
      if (mode === "trim" && (player.currentTime < startAt || player.currentTime >= endAt - 0.05)) player.currentTime = startAt;
      void player.play().catch(() => {});
    } else player.pause();
  }
  function tick() {
    position = player?.currentTime ?? 0;
    if (mode === "trim" && player && !player.paused && endAt < seconds && position >= endAt) { player.pause(); player.currentTime = endAt; }
  }
  function paused() {
    playing = false;
    if (mode === "frame" && player) pick(player.currentTime);
  }
  function skip(by: number) { seek(Math.max(0, Math.min(seconds, position + by))); }
  /** One picture back or forward, with the video held still. */
  function step(by: number) { player?.pause(); skip(by / (rate || 25)); }
  function fullscreen() { if (document.fullscreenElement) void document.exitFullscreen(); else void stage?.requestFullscreen?.(); }
  $effect(() => { if (player) { player.volume = volume; player.muted = muted; } });
</script>

{#snippet over()}
  {#if overlay && size}<div class="over" style:--ratio={size[0] / size[1]}><div>{@render overlay(size[0], size[1])}</div></div>{/if}
{/snippet}

<div class="media-preview" role="group" aria-label={`Preview of ${name}`}>
  {#if !video && !picture}
    <div class="audio-hero">
      <span class="audio-tile" aria-hidden="true"><svg viewBox="0 0 24 24" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/></svg></span>
      <div class="audio-meta"><strong title={name}>{name}</strong><small>{seconds > 0 ? `${clockTime(round(seconds))} long` : "Reading the recording…"}</small></div>
    </div>
  {/if}
  {#if picture}
    <img src={source} alt={name} />
  {:else if !unplayable}
    <div class="stage" class:video class:audio={!video} bind:this={stage}>
      {#if video}
        <!-- A person's own file has no caption track to offer. -->
        <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <video bind:this={player} src={source} preload="metadata" playsinline aria-label={name} onclick={toggle} onloadedmetadata={loaded} ontimeupdate={tick} onplay={() => (playing = true)} onpause={paused} onended={() => (playing = false)} onerror={() => void failed()}></video>
        {@render over()}
      {:else}
        <audio bind:this={player} src={source} preload="metadata" aria-label={name} onloadedmetadata={loaded} ontimeupdate={tick} onplay={() => (playing = true)} onpause={paused} onended={() => (playing = false)} onerror={() => void failed()}></audio>
      {/if}
    </div>
  {:else}
    {#if still}<div class="stage video"><img draggable="false" src={`data:image/jpeg;base64,${still}`} alt={`Frame of ${name} at ${clockTime(round(position))}`} />{@render over()}</div>{/if}
    <p class="help" role="status">
      {#if !video}{tooLarge ? "This recording is too large to play here." : "This window can’t play this audio format."} You can still process it.
      {:else if still}{tooLarge ? "This video is too large to play here" : "This window can’t play this format"}, so you’re seeing still frames made by Filewirl’s media engine.
      {:else if stillBusy || !stillTried}Making a still frame…
      {:else}No preview: this window can’t play this format, and no still frame could be made. You can still process it.{/if}
      {#if !stillBusy && !still && (!video || stillTried)}<button type="button" class="again" onclick={() => attempt++}>Try again</button>{/if}
    </p>
  {/if}

  {#if seconds > 0 && !picture}
  <div class="dock">
  <Timeline {id} src={unplayable || holding ? "" : source} {seconds} {position} start={startAt} end={endAt} trim={mode === "trim"} pictures={video && mode !== "result"} peaks={facts?.peaks ?? []} tall={!video}
    fine={mode === "frame"} label={mode === "frame" ? "Frame time" : "Seek"} at={mode === "frame" ? startAt : position} {marks} {disabled} step={next} onseek={seek}
    onstart={(t) => { player?.pause(); setStart(t); }} onend={(t) => { player?.pause(); setEnd(t); }} />

  {#if !unplayable}
    <div class="transport" role="group" aria-label="Playback">
      <button type="button" class="play" onclick={toggle} aria-label={playing ? "Pause" : "Play"} aria-pressed={playing}>
        {#if playing}<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>{:else}<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg>{/if}
      </button>
      {#if !video}<button type="button" class="skip" onclick={() => skip(-10)} aria-label="Back 10 seconds" title="Back 10 seconds">−10</button><button type="button" class="skip" onclick={() => skip(10)} aria-label="Forward 10 seconds" title="Forward 10 seconds">+10</button>
      {:else if mode !== "result"}<button type="button" class="skip" onclick={() => step(-1)} aria-label="Previous frame" title="Previous frame"><svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true"><path d="M16 6v12l-8-6zM6 6h2v12H6z"/></svg></button><button type="button" class="skip" onclick={() => step(1)} aria-label="Next frame" title="Next frame"><svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true"><path d="M8 6v12l8-6zM16 6h2v12h-2z"/></svg></button>{/if}
      <span class="clock" aria-hidden="true">{clockTime(round(position))} / {clockTime(round(seconds))}</span>
      <button type="button" class="mute" onclick={() => (muted = !muted)} aria-label={muted ? "Unmute" : "Mute"} aria-pressed={muted}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/>{#if muted}<path d="M16 9.5l5 5M21 9.5l-5 5"/>{:else}<path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>{/if}</svg>
      </button>
      <input class="vol" type="range" min="0" max="1" step="0.05" bind:value={volume} aria-label="Playback volume" style={track(muted ? 0 : volume, 0, 1)} />
      {#if video}<button type="button" class="mute" onclick={fullscreen} aria-label="Full screen" title="Full screen"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/></svg></button>{/if}
    </div>
  {/if}

  {#if onmark}
    <div class="trim-actions"><button type="button" onclick={() => onmark?.(exact(position))} {disabled}>Split here</button><span class="help">{marks.length ? `${marks.length + 1} parts` : "Move the playhead, then split."}</span></div>
  {:else if mode === "trim"}
    <div class="trim-actions">
      <span class="kept-time">{startAt > 0 || endAt < seconds ? `${exactTime(startAt)} to ${exactTime(endAt)} · keeps ${exactTime(endAt - startAt)} of ${exactTime(seconds)}` : `Drag either end to trim · ${exactTime(seconds)}`}</span>
      <button type="button" onclick={() => setStart(position)} {disabled}>Start at playhead</button>
      <button type="button" onclick={() => setEnd(position)} {disabled}>End at playhead</button>
    </div>
  {:else if mode === "frame"}
    <div class="trim-actions"><span class="kept-time">Saves the picture at {exactTime(startAt)}</span></div>
  {/if}
  </div>
  {/if}

  {#if mode === "result" && facts?.details.length}
    <dl class="file-facts">
      {#each facts.details as [label, value]}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
    </dl>
  {/if}
</div>

<style>
  .again { margin-left: 6px; padding: 4px 12px; border: 1px solid var(--hairline); border-radius: var(--r-sm, 8px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; cursor: pointer; }
  .media-preview { display: flex; flex-direction: column; gap: 12px; min-width: 0; height: 100%; min-height: 0; }
  img { display: block; width: 100%; flex: 1 1 220px; min-height: 160px; max-height: none; object-fit: contain; background: #0b0e17; border-radius: var(--r-lg, 14px); }
  .stage.video { user-select: none; position: relative; flex: 1 1 260px; min-height: 200px; border-radius: var(--r-lg, 14px); overflow: hidden; background: #0b0e17; box-shadow: inset 0 0 0 1px rgb(255 255 255 / .06), var(--elev-2); }
  .stage video { position: absolute; inset: 0; display: block; width: 100%; height: 100%; object-fit: contain; cursor: pointer; }
  .stage.video > img { position: absolute; inset: 0; height: 100%; min-height: 0; border-radius: 0; }
  /* Covers exactly the letterboxed picture. */
  .over { position: absolute; inset: 0; display: grid; place-items: center; container-type: size; pointer-events: none; }
  .over > div { position: relative; width: min(100cqw, 100cqh * var(--ratio)); aspect-ratio: var(--ratio); }
  .stage:fullscreen .over { display: none; }
  .stage:fullscreen video { max-height: 100vh; height: 100%; }
  .dock { container-type: inline-size; display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; padding: 12px; border-radius: var(--r-lg, 14px); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline), var(--elev-1); flex: none; }
  .dock .transport { border: 0; background: transparent; padding: 0; }
  .stage.audio { display: none; }
  .audio-hero { display: flex; align-items: center; gap: 16px; padding: 4px 2px; min-width: 0; }
  .audio-tile { flex: none; display: grid; place-items: center; width: 64px; height: 64px; border-radius: 18px; color: #fff; background: linear-gradient(145deg, #5b6cf0, #8b5cf6); box-shadow: 0 10px 22px -10px color-mix(in srgb, var(--fw-accent) 70%, transparent); }
  .audio-meta { display: grid; gap: 2px; min-width: 0; }
  .audio-meta strong { font-size: var(--t-lg, 17px); font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .audio-meta small { color: var(--fw-muted); font-size: var(--t-sm, 13px); font-variant-numeric: tabular-nums; }
  .media-preview:has(.audio-hero) { justify-content: center; max-width: 760px; margin-inline: auto; width: 100%; }
  .media-preview:has(.audio-hero) > .help { margin: 0; align-self: flex-start; padding: 6px 12px; border-radius: 999px; background: var(--hover); font-size: var(--t-xs, 12px); color: var(--fw-muted); }
  .transport { display: flex; align-items: center; gap: 8px; padding: 6px 10px 6px 6px; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); }
  .transport button { display: inline-grid; place-items: center; min-width: 34px; height: 34px; padding: 0 6px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font-size: var(--t-xs, 12px); font-weight: 600; cursor: pointer; transition: background var(--t-quick, 120ms); }
  .transport button:hover { background: var(--hover); }
  .transport .play { background: var(--fill); color: var(--on-fill); border-radius: 50%; width: 36px; height: 36px; }
  .transport .play:hover { background: var(--fill); filter: brightness(1.08); }
  .clock { flex: none; font-variant-numeric: tabular-nums; font-size: var(--t-xs, 12px); color: var(--fw-muted); }
  .clock { margin-right: auto; }
  .vol { flex: 0 0 72px; }
  .trim-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .trim-actions .help { margin: 0; }
  .kept-time { flex: 1 1 auto; font-size: var(--t-sm, 13px); font-weight: 600; font-variant-numeric: tabular-nums; }
  .trim-actions button { min-height: 32px; padding: 0 12px; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); font-weight: 600; cursor: pointer; transition: background var(--t-quick, 120ms); }
  .trim-actions button:hover:not(:disabled) { background: var(--hover); }
  /* In the settings panel there is no room for the volume. */
  @container (max-width: 420px) {
    .vol { display: none; }
    .transport { flex-wrap: wrap; gap: 4px; }
  }
</style>
