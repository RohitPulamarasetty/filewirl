<!--
  Playback of one chosen file or saved result, with an optional trim bar and
  frame picker. The page names files only by id; the native side streams them
  over the local filewirl-media scheme. What the window can't play is shown as
  still frames made by the media engine.
-->
<script lang="ts">
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { clockTime, parseTime } from "./files";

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
  } = $props();

  let player = $state<HTMLMediaElement | null>(null);
  let unplayable = $state(false);
  let facts = $state<Facts | null>(null);
  let still = $state<string | null>(null);
  let stillBusy = $state(false);
  let playerSeconds = $state(0);
  let position = $state(0);

  const source = $derived.by(() => {
    try {
      return convertFileSrc(id, "filewirl-media");
    } catch {
      return "";
    }
  });
  const seconds = $derived(playerSeconds || facts?.seconds || 0);

  // A different file starts over.
  $effect(() => {
    const file = id;
    unplayable = false;
    facts = null;
    still = null;
    playerSeconds = 0;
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
        .finally(() => (stillBusy = false));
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
    if (video && (player as HTMLVideoElement).videoWidth === 0) unplayable = true;
    // The macOS window paints no picture until the player has moved.
    else if (video && player.currentTime === 0) player.currentTime = 0.001;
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
  function seek(t: number) {
    position = t;
    if (player && !unplayable) player.currentTime = t;
  }
  function setStart(t: number) {
    const value = round(Math.max(0, Math.min(t, endAt - 0.1)));
    start = value > 0 ? clockTime(value) : "";
    seek(value);
  }
  function setEnd(t: number) {
    const value = round(Math.min(seconds, Math.max(t, startAt + 0.1)));
    end = value < seconds - 0.05 ? clockTime(value) : "";
    seek(value);
  }
  /** A single frame's time may be zero, which is shown as empty. */
  function pickFrame(t: number) {
    const value = round(Math.max(0, Math.min(t, seconds || t)));
    start = value > 0 ? clockTime(value) : "";
  }
  /** Five-second jumps on Page Up and Page Down, the same in every browser. */
  function jump(event: KeyboardEvent, from: number, set: (t: number) => void) {
    const by = event.key === "PageUp" ? 5 : event.key === "PageDown" ? -5 : 0;
    if (!by) return;
    event.preventDefault();
    set(from + by);
  }
  const wave = $derived(facts?.peaks.map((p, i) => `M${i} ${50 - (p / 255) * 48}V${50 + (p / 255) * 48 + 0.5}`).join("") ?? "");
</script>

<div class="media-preview" role="group" aria-label={`Preview of ${name}`}>
  {#if picture}
    <img src={source} alt={name} />
  {:else if !unplayable}
    {#if video}
      <!-- A person's own file has no caption track to offer. -->
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={player} src={source} controls preload="metadata" playsinline aria-label={name} onloadedmetadata={loaded} ontimeupdate={() => (position = player?.currentTime ?? 0)} onerror={() => (unplayable = true)}></video>
    {:else}
      <audio bind:this={player} src={source} controls preload="metadata" aria-label={name} onloadedmetadata={loaded} ontimeupdate={() => (position = player?.currentTime ?? 0)} onerror={() => (unplayable = true)}></audio>
    {/if}
  {:else}
    {#if still}<img src={`data:image/jpeg;base64,${still}`} alt={`Frame of ${name} at ${clockTime(round(position))}`} />{/if}
    <p class="help" role="status">
      {#if !video}This window can’t play this audio format. You can still process it.
      {:else if still}This window can’t play this format, so you’re seeing still frames made by Filewirl’s media engine.
      {:else if stillBusy}Making a still frame…
      {:else}No preview: this window can’t play this format, and no still frame could be made. You can still process it.{/if}
    </p>
  {/if}

  {#if wave}
    <svg class="waveform" viewBox={`0 0 ${facts!.peaks.length} 100`} preserveAspectRatio="none" aria-hidden="true">
      <path d={wave} />
      {#if mode === "trim" && seconds}
        <rect class="cut" x="0" y="0" width={(startAt / seconds) * facts!.peaks.length} height="100" />
        <rect class="cut" x={(endAt / seconds) * facts!.peaks.length} y="0" width={(1 - endAt / seconds) * facts!.peaks.length} height="100" />
      {/if}
    </svg>
  {/if}

  {#if seconds > 0 && unplayable && video && (mode === "play" || mode === "result")}
    <label class="trim-row">Look at<input type="range" min="0" max={seconds} step="0.1" value={position} aria-valuetext={clockTime(round(position))} oninput={(e) => (position = e.currentTarget.valueAsNumber)} /><span class="value">{clockTime(round(position))}</span></label>
  {/if}
  {#if seconds > 0 && mode === "trim"}
    <fieldset class="trim" {disabled}>
      <legend>Trim · {clockTime(round(endAt - startAt))} of {clockTime(round(seconds))}</legend>
      <div class="trim-track" aria-hidden="true"><span style:left={`${(startAt / seconds) * 100}%`} style:right={`${100 - (endAt / seconds) * 100}%`}></span></div>
      <label class="trim-row">Start<input type="range" min="0" max={seconds} step="0.1" value={startAt} aria-label="Trim start" aria-valuetext={clockTime(round(startAt))} oninput={(e) => setStart(e.currentTarget.valueAsNumber)} onkeydown={(e) => jump(e, startAt, setStart)} /><span class="value">{clockTime(round(startAt))}</span></label>
      <label class="trim-row">End<input type="range" min="0" max={seconds} step="0.1" value={endAt} aria-label="Trim end" aria-valuetext={clockTime(round(endAt))} oninput={(e) => setEnd(e.currentTarget.valueAsNumber)} onkeydown={(e) => jump(e, endAt, setEnd)} /><span class="value">{clockTime(round(endAt))}</span></label>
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
        <label class="trim-row">At<input type="range" min="0" max={seconds} step="0.1" value={startAt} aria-label="Frame time" aria-valuetext={clockTime(round(startAt))} oninput={(e) => { pickFrame(e.currentTarget.valueAsNumber); seek(e.currentTarget.valueAsNumber); }} /><span class="value">{clockTime(round(startAt))}</span></label>
      {/if}
      {#if !unplayable}<div class="trim-actions"><button type="button" onclick={() => pickFrame(player?.currentTime ?? 0)}>Use the frame on screen</button></div>{/if}
    </fieldset>
  {/if}

  {#if mode === "result" && facts?.details.length}
    <dl class="file-facts">
      {#each facts.details as [label, value]}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}
    </dl>
  {/if}
</div>

<style>
  .media-preview { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  video, img { display: block; width: 100%; max-height: 320px; object-fit: contain; background: #000; border-radius: 8px; }
  audio { width: 100%; }
  .waveform { width: 100%; height: 48px; }
  .waveform path { stroke: currentColor; stroke-width: 1; vector-effect: non-scaling-stroke; opacity: 0.55; }
  .waveform .cut { fill: currentColor; opacity: 0.15; }
  .trim { border: 0; margin: 0; padding: 0; min-width: 0; }
  .trim legend { padding: 0; margin-bottom: 4px; font-weight: 600; }
  .trim-track { position: relative; height: 6px; border-radius: 3px; background: color-mix(in srgb, currentColor 15%, transparent); }
  .trim-track span { position: absolute; top: 0; bottom: 0; border-radius: 3px; background: currentColor; opacity: 0.6; }
  .trim-row { display: flex; align-items: center; gap: 8px; }
  .trim-row input { flex: 1; min-width: 0; }
  .trim-row .value { min-width: 4.5em; text-align: right; font-variant-numeric: tabular-nums; }
  .trim-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 4px; }
</style>
