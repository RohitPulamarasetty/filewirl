<script lang="ts">
  import { intoView } from "./intoView";
  import { track } from "./controls/track";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ShowResult from "./workspace/ShowResult.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import FileTray from "./workspace/FileTray.svelte";
  import DropStart from "./DropStart.svelte";
  import { takeDrops } from "./pageDrop";
  import { ended, explain } from "./errors";
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import OperationIcon from "./OperationIcon.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";
  let {
    active = true,
    busy = $bindable(false),
    smoke = false,
    allFramesSmoke = false,
  } = $props<{
    active?: boolean;
    busy?: boolean;
    smoke?: boolean;
    allFramesSmoke?: boolean;
  }>();
  type Frame = {
    index: number;
    delay_ms: number;
    disposal: number;
    left: number;
    top: number;
    width: number;
    height: number;
    transparent: boolean;
    interlaced: boolean;
  };
  type Selection = {
    id: string;
    name: string;
    bytes: number;
    info: {
      width: number;
      height: number;
      duration_ms: number;
      loop_count: number | null;
      frames: Frame[];
    };
  };
  type Saved = {
    id: string;
    name: string;
    index?: number;
    frames?: number;
    width: number;
    height: number;
    bytes: number;
    delay_ms?: number;
  };
  let selected = $state<Selection | null>(null);
  let frame = $state(1);
  let preview = $state("");
  let previewIndex = $state(-1);
  let saved = $state<Saved[]>([]);
  let error = $state("");
  let status = $state("");
  const valid = $derived(
    !!selected &&
      Number.isInteger(frame) &&
      frame >= 1 &&
      frame <= selected.info.frames.length,
  );
  const details = $derived(
    valid ? selected?.info.frames[frame - 1] : undefined,
  );
  const size = (n: number) =>
    n >= 1_000_000
      ? `${(n / 1_000_000).toFixed(1)} MB`
      : `${(n / 1000).toFixed(1)} KB`;
  function open(value: Selection | null) {
    selected = value;
    frame = 1;
    preview = "";
    previewIndex = failedIndex = -1;
    saved = [];
  }
  function forget() {
    if (busy) return;
    open(null);
    error = status = "";
  }
  let hovering = $state(false);
  $effect(() => takeDrops("animation", active, (update) => {
    hovering = update.state === "hover";
    // Dragging over the page during a save says nothing about the save.
    if (update.state === "hover" || update.state === "leave") return;
    busy = update.state === "loading";
    if (update.state === "loading") error = "";
    else if (update.state === "animation") {
      open(update.animation as Selection);
      status = `${selected!.info.frames.length} frames. Original stays untouched.`;
    } else if (update.state === "failed") error = update.message;
  }));
  async function choose() {
    if (busy) return;
    busy = true;
    error = "";
    await drawing;
    try {
      const value = await invoke<Selection | null>("choose_animation");
      if (value?.id !== selected?.id) open(value);
      status = selected
        ? `${selected.info.frames.length} frames. Original stays untouched.`
        : "No animation selected.";
    } catch (e) {
      error = explain(e);
    } finally {
      busy = false;
    }
  }
  // The chosen frame draws itself. One picture is made at a time; when the choice has
  // moved on meanwhile, the newest one is drawn next and those in between are skipped.
  let failedIndex = $state(-1);
  let drawError = $state("");
  let drawing: Promise<void> | null = null;
  async function draw() {
    while (selected && valid && !busy && frame - 1 !== previewIndex && frame - 1 !== failedIndex) {
      const { id } = selected;
      const index = frame - 1;
      try {
        const picture = await invoke<string>("preview_animation", { id, index });
        if (selected?.id !== id) continue;
        preview = picture;
        previewIndex = index;
        failedIndex = -1;
      } catch (e) {
        if (selected?.id !== id) continue;
        failedIndex = index;
        drawError = explain(e);
      }
    }
  }
  $effect(() => {
    void [selected, frame, busy, failedIndex];
    untrack(() => {
      if (!drawing) drawing = draw().finally(() => (drawing = null));
    });
  });
  onDestroy(() => {
    if (drawing) void invoke("cancel_job").catch(() => {});
  });
  async function save() {
    if (busy || !selected || !valid) return;
    busy = true;
    error = "";
    await drawing;
    status = "Extracting and validating a new PNG…";
    const progress = new Channel<{ stage: string }>();
    progress.onmessage = ({ stage }) => {
      status =
        stage === "waiting"
          ? "Waiting for another job…"
          : "Compositing the selected frame…";
    };
    try {
      const result = await invoke<Saved>("save_animation_frame", {
        id: selected.id,
        index: frame - 1,
        progress,
      });
      saved = [result, ...saved].slice(0, 100);
      status = `Saved ${result.name} beside the original.`;
    } catch (e) {
      [error, status] = ended(e, "Nothing was saved. Your original is unchanged.");
    } finally {
      busy = false;
    }
  }
  async function saveAll() {
    if (busy || !selected) return;
    busy = true;
    error = "";
    await drawing;
    status = "Extracting and validating all frames…";
    const progress = new Channel<{
      stage: string;
      completed_frames?: number | null;
      total_frames?: number | null;
    }>();
    let listening = true;
    progress.onmessage = (event) => {
      if (!listening) return;
      status =
        typeof event.completed_frames === "number" && event.total_frames
          ? `Validated ${event.completed_frames} of ${event.total_frames} frames…`
          : event.stage === "waiting"
            ? "Waiting for another job…"
            : "Compositing animation frames…";
    };
    try {
      const result = await invoke<Saved>("save_animation_frames", {
        id: selected.id,
        progress,
      });
      saved = [result, ...saved].slice(0, 100);
      status = `Saved ${result.frames} frames and timing manifest in ${result.name}.`;
    } catch (e) {
      [error, status] = ended(e, "Nothing was saved. Your original is unchanged.");
    } finally {
      listening = false;
      busy = false;
    }
  }
  async function cancel() {
    status = "Stopping…";
    try {
      await invoke("cancel_job");
    } catch (e) {
      error = explain(e);
    }
  }
  async function reveal(id: string) {
    try {
      await invoke("reveal_result", { id });
    } catch (e) {
      error = explain(e);
    }
  }
  onMount(() => {
    void (async () => {
      try {
        selected = await invoke<Selection | null>("animation_selection");
        if (smoke && selected) {
          frame = selected.info.frames.length;
          await tick();
          if (allFramesSmoke) {
            void saveAll();
          } else {
            await drawing;
            await tick();
            void save();
          }
        }
      } catch (e) {
        error = explain(e);
      }
    })();
  });
</script>
{#snippet animationBody()}
<div class="animation-workspace">
  {#if error && !selected}<p class="error" role="alert" use:intoView>{error}</p>{/if}
  {#if !selected}<p role="status" aria-live="polite">{status}</p>{/if}
</div>
{/snippet}
{#snippet animationStage()}
  {#if selected}
  <!-- It scrolls, so the keyboard must be able to reach it. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <section class="pdf-board anim-board" aria-label="Selected frame preview" tabindex="0">
    <header class="panel-head"><h2 class="panel-title">Frame {frame} of {selected.info.frames.length}</h2><span class="panel-meta" title={selected.name}>{selected.name}</span></header>
    <div class="anim-facts" aria-label="Animation information">
      <span class="chip">{selected.info.width} × {selected.info.height}</span>
      <span class="chip">{size(selected.bytes)}</span>
      <span class="chip">{selected.info.frames.length} frames</span>
      <span class="chip">{+(selected.info.duration_ms / 1000).toFixed(2)} s per loop</span>
      <span class="chip">{selected.info.loop_count === null ? "Play once" : selected.info.loop_count === 0 ? "Repeat forever" : `${selected.info.loop_count} repeats`}</span>
    </div>
    <figure class="animation-preview anim-stage">
      {#if preview}<img src={preview} alt={`Composited frame ${previewIndex + 1} of ${selected.name}`} />
      {:else if failedIndex < 0}<p role="status">Drawing the frame…</p>{/if}
      <figcaption>
        {#if valid && failedIndex === frame - 1}<span class="anim-stale" role="alert">Frame {frame} couldn’t be drawn. {drawError}</span> <button type="button" onclick={() => (failedIndex = -1)}>Try again</button>{:else if preview && valid && previewIndex !== frame - 1}<span class="anim-stale">Drawing frame {frame}…</span>{/if} <span>Preview limited to 2048 px. Saved PNGs use the full canvas size.</span>
      </figcaption>
    </figure>
    <div class="anim-scrub"><span aria-hidden="true">Frame</span>
      <input type="range" min="1" max={selected.info.frames.length} step="1" bind:value={frame} style={track(frame, 1, selected.info.frames.length)} disabled={busy} aria-label="Choose a frame" />
      <span class="anim-number"><input type="number" min="1" max={selected.info.frames.length} step="1" bind:value={frame} disabled={busy} aria-label="Frame number" aria-invalid={!valid} /> of {selected.info.frames.length}</span>
    </div>
  </section>
  <!-- It scrolls, so the keyboard must be able to reach it. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <section class="pdf-settings anim-panel" tabindex="0" aria-label="Frame extraction settings">
    {#if saved.length}{#key saved.length}<ShowResult />{/key}<section class="anim-saved" aria-label="Extracted frames">
      <h3>Saved frames</h3>
      {#each saved as result}<div class="animation-result">
          <span>{result.name}<small>{result.frames ? `${result.frames} frames · ` : ""}{result.width} × {result.height} · {size(result.bytes)}</small></span>
          <button class="secondary" onclick={() => reveal(result.id)} aria-label={`Show ${result.name} in its folder`}>Show</button>
        </div>{/each}
    </section>{/if}
    <header class="panel-head"><h2 class="panel-title">About this frame</h2></header>
    {#if details}
      <dl class="anim-details">
        <div><dt>Delay</dt><dd>{details.delay_ms} ms</dd></div>
        <div><dt>Size</dt><dd>{details.width} × {details.height}</dd></div>
        <div><dt>Position</dt><dd>{details.left}, {details.top}</dd></div>
        <div><dt>Afterwards</dt><dd>{details.disposal === 2 ? "Its area is cleared" : details.disposal === 3 ? "The previous picture returns" : "The picture stays"}{details.interlaced ? " · interlaced" : ""}</dd></div>
      </dl>
    {/if}
    <p class="help">Delays are stored GIF timings. Players may lengthen short delays. Frame numbers start at 1.</p>
    <p class="help">Saves a new file beside the GIF, with a numbered suffix on conflicts. Frame extraction omits animation, comments and source metadata. Playback uses a transparent canvas; background disposal clears to transparency. All-frame export creates one folder with PNGs and a frames.json timing manifest, up to 512 MiB.</p>
    <p class="tw-assure">Processed on this device. Your original GIF is never changed.</p>
  </section>
  {/if}
{/snippet}
{#snippet headerActions()}{/snippet}

{#if !selected}
<section class="heading"><div><span class="heading-icon"><OperationIcon kind="frames" size={36} /></span><h1 tabindex="-1">Extract GIF frames</h1><p>Choose a frame. Keep its composited appearance in a new PNG.</p></div></section>
{#if !selected}<DropStart icon="frames" {hovering} title="Drop a GIF here" label="Choose a GIF" text="or choose from your computer. Inspect its frames and timing. New PNGs are saved; the original stays as it is." note="GIF only · up to 200 frames, 12 million canvas pixels and 100 million composited pixels. Unsupported visual extensions and colour profiles are rejected.">
    {#snippet actions()}<button class="choose" onclick={choose} disabled={busy}>Choose GIF</button>{/snippet}
  </DropStart>{/if}
{@render animationBody()}
{:else}
  <ToolWorkspace hasStage={true} settingsTitle="About this frame">
    {#snippet wsHeader()}<ToolHeader icon="frames" title="Extract GIF frames" description="Choose a frame. Keep its composited appearance in a new PNG." actions={headerActions} />{/snippet}
    {#snippet wsTray()}<FileTray items={[{ id: "gif", name: selected!.name, kind: "GIF", meta: `${selected!.info.width} × ${selected!.info.height} · ${selected!.info.frames.length} frames` }]} activeId="gif" total={size(selected!.bytes)} busy={busy} selectable={false} canReplace={false} onmove={() => {}} onremove={forget} onadd={choose} onclear={forget} />{/snippet}
    {#snippet wsBody()}
      {@render animationStage()}
    {/snippet}
    {#snippet wsFooter()}
  <ToolActionBar failure={error} primaryLabel="Save selected frame as PNG" primaryDisabled={!valid} {busy} count={1} outputSummary={`Frame ${frame} of ${selected!.info.frames.length} · PNG`} {status} problem={error} problemRole="alert" tertiaryLabel="Save all frames as PNG" ontertiary={() => { void saveAll(); }} onprimary={() => { void save(); }} oncancel={() => { void cancel(); }} cancelAriaLabel="Cancel operation" />
    {/snippet}
  </ToolWorkspace>
{/if}


<style>
  .animation-workspace { padding: var(--s-4); }
  .anim-facts { display: flex; flex-wrap: wrap; gap: var(--s-2); margin: var(--s-3) 0; }
  .anim-facts .chip { padding: 3px 10px; border-radius: var(--r-pill); background: var(--fw-selection); color: var(--fw-accent); font-size: var(--t-xs); font-weight: 600; }
  .anim-stage { margin: 0; min-height: 260px; display: grid; place-items: center; gap: var(--s-2); padding: var(--s-4); border-radius: var(--r-lg); background-color: var(--fw-sunken); background-image: conic-gradient(rgb(128 128 128 / .14) 25%, transparent 0 50%, rgb(128 128 128 / .14) 0 75%, transparent 0); background-size: 16px 16px; }
  .anim-stage img { max-width: 100%; max-height: 46vh; object-fit: contain; image-rendering: auto; }
  .anim-stage p { margin: 0; color: var(--fw-muted); }
  .anim-stage figcaption { color: var(--fw-muted); font-size: var(--t-xs); text-align: center; }
  .anim-scrub { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: var(--s-3); margin-top: var(--s-3); font-size: var(--t-xs); font-weight: 600; color: var(--fw-muted); }
  .anim-number { white-space: nowrap; font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  .anim-scrub > input { width: 100%; accent-color: var(--fw-accent); }
  .anim-number input { width: 58px; height: 30px; min-height: 30px; padding: 0 6px; box-sizing: border-box; border: 1px solid var(--field-line); border-radius: var(--r-sm); background: var(--fw-panel); color: var(--fw-ink); font: inherit; text-align: center; }
  .anim-number input[aria-invalid="true"] { border-color: var(--fw-danger, #c0392b); }
  .anim-details { display: grid; gap: 0; margin: var(--s-3) 0; }
  .anim-details > div { display: flex; justify-content: space-between; gap: var(--s-3); padding: 8px 0; border-bottom: 1px solid var(--hairline); font-size: var(--t-sm); }
  .anim-details dt { color: var(--fw-muted); }
  .anim-details dd { margin: 0; font-weight: 600; text-align: right; font-variant-numeric: tabular-nums; }
  .anim-saved h3 { margin: 0 0 var(--s-2); font-size: var(--t-sm); }
  .animation-result { display: flex; gap: 12px; align-items: center; justify-content: space-between; padding: 10px 0; border-bottom: 1px solid var(--hairline); }
  .animation-result span { overflow-wrap: anywhere; min-width: 0; }
  small { display: block; margin-top: 4px; color: var(--fw-muted); }
</style>
