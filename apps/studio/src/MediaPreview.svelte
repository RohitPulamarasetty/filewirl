<!--
  Playback of one chosen file or saved result, with an optional trim bar and
  frame picker. The page names files only by id; the native side streams them
  over the local filewirl-media scheme. What the window can't play is shown as
  still frames made by the media engine.
-->
<script lang="ts">
  import Filmstrip from "./Filmstrip.svelte";
  import type { Snippet } from "svelte";
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { clockTime, exactTime, parseTime } from "./files";
  import RangeField from "./controls/RangeField.svelte";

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

  const source = $derived.by(() => {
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
  /** One picture of the video, or a hundredth of a second when the rate is unknown. */
  const frame = $derived.by(() => {
    const rate = Number(/([\d.]+)/.exec(facts?.details.find(([label]) => label === "Frame rate")?.[1] ?? "")?.[1]);
    return rate > 0 ? 1 / rate : 1 / 25;
  });
  // A different file starts over.
  $effect(() => {
    const file = id;
    void attempt;
    unplayable = false;
    facts = null;
    still = null;
    stillTried = false;
    playerSeconds = 0;
    playerSize = null;
    position = 0;
    if (picture) return;
    void invoke<Facts>("media_preview", { id: file, at: null, waveform: mode !== "result" })
      .then((r) => { if (file === id && r) facts = r; })
      .catch(() => {});
  });
  // Stills stand in for playback, a moment after the position settles.
  $effect(() => {
    if (!unplayable || !video) return;
    const file = id;
    const at = Math.min(position, Math.max(0, seconds - 0.1));
    const timer = setTimeout(() => {
      stillBusy = true;
      void invoke<Facts>("media_preview", { id: file, at, waveform: false })
        .then((r) => { if (file === id) still = r?.frame ?? null; })
        .catch(() => { if (file === id) still = null; })
        .finally(() => { stillBusy = false; if (file === id) stillTried = true; });
    }, 200);
    return () => clearTimeout(timer);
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
  function seek(t: number) {
    position = t;
    if (player && !unplayable) player.currentTime = t;
  }
  function setStart(t: number) {
    const value = exact(Math.max(0, Math.min(t, endAt - 0.1)));
    start = value > 0 ? exactTime(value) : "";
    seek(value);
  }
  function setEnd(t: number) {
    const value = exact(Math.min(seconds, Math.max(t, startAt + 0.1)));
    end = value < seconds - 0.005 ? exactTime(value) : "";
    seek(value);
  }
  /** A single frame's time may be zero, which is shown as empty. */
  function pickFrame(t: number) {
    const value = exact(Math.max(0, Math.min(t, seconds || t)));
    start = value > 0 ? exactTime(value) : "";
  }
  /** Five-second jumps on Page Up and Page Down, the same in every browser. */
  function jump(event: KeyboardEvent, from: number, set: (t: number) => void) {
    const by = event.key === "PageUp" ? 5 : event.key === "PageDown" ? -5 : 0;
    if (!by) return;
    event.preventDefault();
    set(from + by);
  }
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
  function skip(by: number) { seek(Math.max(0, Math.min(seconds, position + by))); }
  /** One picture back or forward, with the video held still. */
  function step(by: number) { player?.pause(); skip(by * frame); }
  function fullscreen() { if (document.fullscreenElement) void document.exitFullscreen(); else void stage?.requestFullscreen?.(); }
  function waveSeek(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    if (seconds) seek(Math.max(0, Math.min(1, (e.clientX - box.left) / box.width)) * seconds);
  }
  $effect(() => { if (player) { player.volume = volume; player.muted = muted; } });
  const percent = (t: number) => (seconds ? Math.max(0, Math.min(100, (t / seconds) * 100)) : 0);
  const wave = $derived(facts?.peaks.map((p, i) => `M${i} ${50 - (p / 255) * 48}V${50 + (p / 255) * 48 + 0.5}`).join("") ?? "");
</script>

{#snippet over()}
  {#if overlay && size}<div class="over" style:--ratio={size[0] / size[1]}><div>{@render overlay(size[0], size[1])}</div></div>{/if}
{/snippet}

<div class="media-preview" role="group" aria-label={`Preview of ${name}`}>
  {#if !video && !picture}
    <div class="audio-hero">
      <span class="audio-tile" aria-hidden="true"><svg viewBox="0 0 24 24" width="30" height="30" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/></svg></span>
      <div class="audio-meta"><strong title={name}>{name}</strong><small>{seconds > 0 ? `${clockTime(round(seconds))} long` : "Reading the recording…"}{mode === "trim" && seconds > 0 ? ` · keeping ${clockTime(round(endAt - startAt))}` : ""}</small></div>
    </div>
  {/if}
  {#if picture}
    <img src={source} alt={name} />
  {:else if !unplayable}
    <div class="stage" class:video class:audio={!video} bind:this={stage}>
      {#if video}
        <!-- A person's own file has no caption track to offer. -->
        <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <video bind:this={player} src={source} preload="metadata" playsinline aria-label={name} onclick={toggle} onloadedmetadata={loaded} ontimeupdate={tick} onplay={() => (playing = true)} onpause={() => (playing = false)} onended={() => (playing = false)} onerror={() => (unplayable = true)}></video>
        {#if !playing}<button type="button" class="big-play" onclick={toggle} aria-label="Play"><svg viewBox="0 0 24 24" width="28" height="28" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg></button>{/if}
        {@render over()}
      {:else}
        <audio bind:this={player} src={source} preload="metadata" aria-label={name} onloadedmetadata={loaded} ontimeupdate={tick} onplay={() => (playing = true)} onpause={() => (playing = false)} onended={() => (playing = false)} onerror={() => (unplayable = true)}></audio>
      {/if}
    </div>
  {:else}
    {#if still}<div class="stage video"><img draggable="false" src={`data:image/jpeg;base64,${still}`} alt={`Frame of ${name} at ${clockTime(round(position))}`} />{@render over()}</div>{/if}
    <p class="help" role="status">
      {#if !video}This window can’t play this audio format. You can still process it.
      {:else if still}This window can’t play this format, so you’re seeing still frames made by Filewirl’s media engine.
      {:else if stillBusy || !stillTried}Making a still frame…
      {:else}No preview: this window can’t play this format, and no still frame could be made. You can still process it.{/if}
      {#if !stillBusy && !still && (!video || stillTried)}<button type="button" class="again" onclick={() => attempt++}>Try again</button>{/if}
    </p>
  {/if}

  <div class="dock" class:bare={!wave && !(seconds > 0)}>
  {#if video && !picture && seconds > 0}
    <Filmstrip {id} src={unplayable ? "" : source} {seconds} {position} start={startAt} end={endAt} trim={mode === "trim"} {marks} {disabled} onseek={seek} onstart={setStart} onend={setEnd} />
  {/if}
  {#if wave}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: the seek bar below is the keyboard route -->
    <div class="wave-card" class:tall={!video} onclick={waveSeek}>
    {#if seconds && mode === "trim"}<span class="band" style={`left:${percent(startAt)}%;width:${percent(endAt) - percent(startAt)}%`}></span>{/if}
    {#if seconds}<span class="playhead" style={`left:${percent(position)}%`}></span>{/if}
    {#if seconds}{#each marks as mark}<span class="mark" style={`left:${percent(mark)}%`}></span>{/each}{/if}
    <svg class="waveform" viewBox={`0 0 ${facts!.peaks.length} 100`} preserveAspectRatio="none" aria-hidden="true">
      <path d={wave} />
      {#if mode === "trim" && seconds}
        <rect class="cut" x="0" y="0" width={(startAt / seconds) * facts!.peaks.length} height="100" />
        <rect class="cut" x={(endAt / seconds) * facts!.peaks.length} y="0" width={(1 - endAt / seconds) * facts!.peaks.length} height="100" />
      {/if}
    </svg>
    </div>
  {/if}

  {#if seconds > 0 && !unplayable && !picture}
    <div class="transport" role="group" aria-label="Playback">
      <button type="button" class="play" onclick={toggle} aria-label={playing ? "Pause" : "Play"} aria-pressed={playing}>
        {#if playing}<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>{:else}<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true"><path d="M8 5.5v13l11-6.5z"/></svg>{/if}
      </button>
      {#if !video}<button type="button" class="skip" onclick={() => skip(-10)} aria-label="Back 10 seconds" title="Back 10 seconds">−10</button>
      {:else if mode !== "result"}<button type="button" class="skip" onclick={() => step(-1)} aria-label="Previous frame" title="Previous frame"><svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true"><path d="M16 6v12l-8-6zM6 6h2v12H6z"/></svg></button><button type="button" class="skip" onclick={() => step(1)} aria-label="Next frame" title="Next frame"><svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true"><path d="M8 6v12l8-6zM16 6h2v12h-2z"/></svg></button>{/if}
      <span class="clock" aria-hidden="true">{clockTime(round(position))} / {clockTime(round(seconds))}</span>
      <input class="seek" type="range" min="0" max={seconds} step="0.1" value={position} aria-label="Seek" aria-valuetext={`${clockTime(round(position))} of ${clockTime(round(seconds))}`} oninput={(e) => seek(e.currentTarget.valueAsNumber)}
        style={`--from:${mode === "trim" ? percent(startAt) : 0}%;--to:${mode === "trim" ? percent(endAt) : 100}%;--at:${percent(position)}%`} />
      {#if !video}<button type="button" class="skip" onclick={() => skip(10)} aria-label="Forward 10 seconds" title="Forward 10 seconds">+10</button>{/if}
      <button type="button" class="mute" onclick={() => (muted = !muted)} aria-label={muted ? "Unmute" : "Mute"} aria-pressed={muted}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/>{#if muted}<path d="M16 9.5l5 5M21 9.5l-5 5"/>{:else}<path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>{/if}</svg>
      </button>
      <input class="vol" type="range" min="0" max="1" step="0.05" bind:value={volume} aria-label="Volume" style={`--at:${volume * 100}%`} />
      {#if video}<button type="button" class="mute" onclick={fullscreen} aria-label="Full screen" title="Full screen"><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/></svg></button>{/if}
    </div>
  {/if}

  {#if seconds > 0 && unplayable && video && (mode === "play" || mode === "result")}
    <label class="trim-row">Look at<input type="range" min="0" max={seconds} step="0.1" value={position} aria-valuetext={clockTime(round(position))} oninput={(e) => (position = e.currentTarget.valueAsNumber)} /><span class="value">{clockTime(round(position))}</span></label>
  {/if}
  {#if seconds > 0 && onmark}
    <div class="trim-actions"><button type="button" onclick={() => onmark?.(exact(position))} {disabled}>Split here</button><span class="help">{marks.length ? `${marks.length + 1} parts` : "Move the playhead, then split."}</span></div>
  {/if}
  {#if seconds > 0 && mode === "trim"}
    <fieldset class="trim" {disabled}>
      <legend>Trim · {exactTime(endAt - startAt)} of {clockTime(round(seconds))}</legend>
      <RangeField min={0} max={seconds} step={0.1} start={startAt} end={endAt} startLabel="Trim start" endLabel="Trim end" format={exactTime} onstart={setStart} onend={setEnd} onkey={jump} {disabled} />
      {#if !unplayable}
        <div class="trim-actions">
          <button type="button" onclick={() => setStart(player?.currentTime ?? 0)}>Start at playhead</button>
          <button type="button" onclick={() => setEnd(player?.currentTime ?? seconds)}>End at playhead</button>
        </div>
      {/if}
    </fieldset>
  {:else if mode === "frame" && video}
    <fieldset class="trim" {disabled}>
      <legend>Frame</legend>
      {#if seconds > 0}
        <label class="trim-row">At<input type="range" min="0" max={seconds} step="0.1" value={startAt} aria-label="Frame time" aria-valuetext={exactTime(startAt)} oninput={(e) => { pickFrame(e.currentTarget.valueAsNumber); seek(e.currentTarget.valueAsNumber); }} /><span class="value">{exactTime(startAt)}</span></label>
      {/if}
      {#if !unplayable}<div class="trim-actions"><button type="button" onclick={() => pickFrame(player?.currentTime ?? 0)}>Use the frame on screen</button></div>{/if}
    </fieldset>
  {/if}

  </div>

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
  .dock.bare, .dock:not(:has(*)) { display: none; }
  .dock .transport { border: 0; background: transparent; padding: 0; }
  .dock .wave-card { border: 0; }
  .big-play { position: absolute; inset: 0; margin: auto; width: 64px; height: 64px; display: grid; place-items: center; border: 0; border-radius: 50%; background: rgb(11 14 23 / .6); color: #fff; backdrop-filter: blur(6px); cursor: pointer; transition: transform var(--t-quick, 120ms), background var(--t-quick, 120ms); }
  .big-play:hover { background: rgb(11 14 23 / .8); transform: scale(1.05); }
  .wave-card { position: relative; height: 56px; padding: 4px 0; border-radius: var(--r-md, 10px); background: color-mix(in srgb, var(--fw-accent) 6%, var(--fw-panel)); border: 1px solid var(--card-border, var(--hairline)); overflow: hidden; cursor: pointer; color: var(--fw-accent); }
  .wave-card.tall { height: 150px; padding: 10px 0; }
  .stage.audio { display: none; }
  .audio-hero { display: flex; align-items: center; gap: 16px; padding: 4px 2px; min-width: 0; }
  .audio-tile { flex: none; display: grid; place-items: center; width: 64px; height: 64px; border-radius: 18px; color: #fff; background: linear-gradient(145deg, #5b6cf0, #8b5cf6); box-shadow: 0 10px 22px -10px color-mix(in srgb, var(--fw-accent) 70%, transparent); }
  .audio-meta { display: grid; gap: 2px; min-width: 0; }
  .audio-meta strong { font-size: var(--t-lg, 17px); font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .audio-meta small { color: var(--fw-muted); font-size: var(--t-sm, 13px); font-variant-numeric: tabular-nums; }
  .media-preview:has(.audio-hero) { justify-content: center; max-width: 760px; margin-inline: auto; width: 100%; }
  .media-preview:has(.audio-hero) > .help { margin: 0; align-self: flex-start; padding: 6px 12px; border-radius: 999px; background: var(--hover); font-size: var(--t-xs, 12px); color: var(--fw-muted); }
  .band { position: absolute; top: 0; bottom: 0; background: color-mix(in srgb, var(--fw-accent) 14%, transparent); border-inline: 2px solid var(--fw-accent); pointer-events: none; }
  .playhead { position: absolute; top: 0; bottom: 0; width: 2px; margin-left: -1px; background: var(--fw-ink); pointer-events: none; transition: left 80ms linear; }
  .mark { position: absolute; z-index: 1; top: 0; bottom: 0; width: 2px; margin-left: -1px; background: var(--fw-ink); opacity: .55; pointer-events: none; }
  .waveform { position: relative; width: 100%; height: 100%; }
  .waveform path { stroke: currentColor; stroke-width: 1.4; vector-effect: non-scaling-stroke; opacity: 0.7; }
  .waveform .cut { fill: var(--fw-panel); opacity: 0.7; }
  .transport { display: flex; align-items: center; gap: 8px; padding: 6px 10px 6px 6px; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); }
  .transport button { display: inline-grid; place-items: center; min-width: 34px; height: 34px; padding: 0 6px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font-size: var(--t-xs, 12px); font-weight: 600; cursor: pointer; transition: background var(--t-quick, 120ms); }
  .transport button:hover { background: var(--hover); }
  .transport .play { background: var(--fill); color: var(--on-fill); border-radius: 50%; width: 36px; height: 36px; }
  .transport .play:hover { background: var(--fill); filter: brightness(1.08); }
  .clock { flex: none; font-variant-numeric: tabular-nums; font-size: var(--t-xs, 12px); color: var(--fw-muted); }
  .seek, .vol { appearance: none; height: 6px; border-radius: 999px; outline-offset: 4px; cursor: pointer; }
  .seek { flex: 1 1 120px; min-width: 60px; background: linear-gradient(to right, var(--hover) 0 var(--from), color-mix(in srgb, var(--fw-accent) 30%, var(--hover)) var(--from) var(--to), var(--hover) var(--to) 100%); }
  .vol { flex: 0 0 72px; background: linear-gradient(to right, var(--fw-accent) var(--at), var(--hover) var(--at)); }
  .seek::-webkit-slider-thumb, .vol::-webkit-slider-thumb { appearance: none; width: 14px; height: 14px; border-radius: 50%; border: 2px solid var(--fw-panel); background: var(--fill); box-shadow: var(--elev-1); }
  .seek::-moz-range-thumb, .vol::-moz-range-thumb { width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--fw-panel); background: var(--fill); }
  .trim { border: 0; margin: 0; padding: 0; min-width: 0; }
  .trim legend { padding: 0; margin-bottom: 6px; font-weight: 600; font-size: var(--t-sm, 13px); }
  .trim-row { display: flex; align-items: center; gap: 8px; }
  .trim-row input { flex: 1; min-width: 0; }
  .trim-row .value { min-width: 4.5em; text-align: right; font-variant-numeric: tabular-nums; }
  .trim-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 6px; }
  .trim-actions .help { margin: 0; }
  .trim-actions button { min-height: 32px; padding: 0 12px; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-md, 10px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); font-weight: 600; cursor: pointer; transition: background var(--t-quick, 120ms); }
  .trim-actions button:hover:not(:disabled) { background: var(--hover); }
  @media (prefers-reduced-motion: reduce) { .playhead, .big-play { transition: none; } }
  /* In the settings panel the seek bar gets a line of its own, above the buttons. */
  @container (max-width: 420px) {
    .vol { display: none; }
    .transport { flex-wrap: wrap; }
    .seek { order: -1; flex: 1 0 calc(100% - 12px); margin: 6px; }
    .mute { margin-left: auto; }
  }
</style>
