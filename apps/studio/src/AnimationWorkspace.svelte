<script lang="ts">
  import { intoView } from "./intoView";
  import Stepper from "./controls/Stepper.svelte";
  import ToolWorkspace from "./workspace/ToolWorkspace.svelte";
  import ToolHeader from "./workspace/ToolHeader.svelte";
  import DropStart from "./DropStart.svelte";
  import { explain } from "./errors";
  import { onMount, tick } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import OperationIcon from "./OperationIcon.svelte";
  import ToolActionBar from "./ToolActionBar.svelte";
  let {
    busy = $bindable(false),
    smoke = false,
    allFramesSmoke = false,
  } = $props<{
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
  let previewRun: Promise<void> | null = null;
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
      : `${(n / 1000).toFixed(1)} kB`;
  async function choose() {
    if (busy) return;
    busy = true;
    error = "";
    try {
      const value = await invoke<Selection | null>("choose_animation");
      if (value?.id !== selected?.id) {
        selected = value;
        frame = 1;
        preview = "";
        previewIndex = -1;
        saved = [];
      }
      status = selected
        ? `${selected.info.frames.length} frames. Original stays untouched.`
        : "No animation selected.";
    } catch (e) {
      error = explain(e);
    } finally {
      busy = false;
    }
  }
  async function showFrame() {
    if (busy || !selected || !valid) return;
    busy = true;
    error = "";
    status = "Compositing the selected frame…";
    const index = frame - 1;
    try {
      preview = await invoke<string>("preview_animation", {
        id: selected.id,
        index,
      });
      previewIndex = index;
      status = `Frame ${index + 1} preview ready. Nothing saved.`;
    } catch (e) {
      error = explain(e);
      status = "Frame preview stopped.";
    } finally {
      busy = false;
    }
  }
  async function save() {
    if (busy || !selected || !valid) return;
    busy = true;
    error = "";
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
      error = explain(e);
      status = "Frame extraction stopped.";
    } finally {
      busy = false;
    }
  }
  async function saveAll() {
    if (busy || !selected) return;
    busy = true;
    error = "";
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
      error = explain(e);
      status = "Frame folder extraction stopped.";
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
            previewRun = showFrame();
            await previewRun;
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
  {#if selected}
    <section class="animation-summary" aria-label="Animation information">
      <h2>{selected.name}</h2>
      <p>
        {selected.info.width} × {selected.info.height} · {size(selected.bytes)} ·
        {selected.info.frames.length} frames
      </p>
      <p>
        {+(selected.info.duration_ms / 1000).toFixed(2)} s per loop · {selected.info
          .loop_count === null
          ? "Play once"
          : selected.info.loop_count === 0
            ? "Repeat forever"
            : `${selected.info.loop_count} repeats`}
      </p>
      <p class="help">
        Delays are stored GIF timings. Players may lengthen short delays. Frame
        numbers start at 1.
      </p>
    </section>
    <div class="animation-grid">
      <section class="animation-preview" aria-label="Selected frame preview">
        {#if preview}<img
            src={preview}
            alt={`Composited frame ${previewIndex + 1} of ${selected.name}`}
          />{:else}<p>
            Preview a selected frame to inspect its appearance.
          </p>{/if}
        {#if preview && previewIndex !== frame - 1}<p class="help">
            Showing frame {previewIndex + 1}. Preview the selected frame to
            update.
          </p>{/if}
        <p class="help">
          Preview limited to 2048 px. Saved PNGs use the full canvas size.
        </p>
      </section>
      <section
        class="animation-controls"
        aria-label="Frame extraction settings"
      >
        <Stepper label="Frame number" min={1} max={selected.info.frames.length} defaultValue={1} bind:value={frame} disabled={busy} />
        {#if details}<p>
            {details.delay_ms} ms · {details.width} × {details.height} at {details.left},
            {details.top}
          </p>
          <p class="help">
            After this frame: {details.disposal === 2
              ? "its area is cleared"
              : details.disposal === 3
                ? "the previous picture returns"
                : "the picture stays"}{details.interlaced ? " · interlaced" : ""}
          </p>{/if}
        <p class="help">
          Saves a new file beside the GIF, with a numbered suffix on conflicts.
          Frame extraction omits animation, comments and source metadata.
          Playback uses a transparent canvas; background disposal clears to
          transparency. All-frame export creates one folder with PNGs and a
          frames.json timing manifest, up to 512 MiB.
        </p>
      </section>
    </div>
  {/if}
  {#if error && !selected}<p class="error" role="alert" use:intoView>{error}</p>{/if}
  {#if !selected}<p role="status" aria-live="polite">{status}</p>{/if}
  {#if saved.length}<section aria-label="Extracted frames">
      <h2>Saved frames</h2>
      {#each saved as result}<div class="animation-result">
          <span>
            {result.name}<small>
              {result.frames ? `${result.frames} frames · ` : ""}{result.width} ×
              {result.height} · {size(result.bytes)}
            </small>
          </span><button onclick={() => reveal(result.id)}>
            Reveal {result.name}
          </button>
        </div>{/each}
    </section>{/if}
</div>
{/snippet}
{#snippet headerActions()}<button class="secondary" onclick={choose} disabled={busy}>Choose another GIF</button>{/snippet}

{#if !selected}
<section class="heading"><div><span class="heading-icon"><OperationIcon kind="frames" size={36} /></span><h1 tabindex="-1">Extract GIF frames</h1><p>Choose a frame. Keep its composited appearance in a new PNG.</p></div></section>
{#if !selected}<DropStart icon="frames" title="Choose a GIF" label="Choose a GIF" text="Inspect its frames and timing. New PNGs are saved; the original stays as it is." note="GIF only · up to 200 frames, 12 million canvas pixels and 100 million composited pixels. Unsupported visual extensions and colour profiles are rejected.">
    {#snippet actions()}<button class="choose" onclick={choose} disabled={busy}>Choose GIF</button>{/snippet}
  </DropStart>{/if}
{@render animationBody()}
{:else}
  <ToolWorkspace hasStage={true} settingsTitle="Frame">
    {#snippet wsHeader()}<ToolHeader icon="frames" title="Extract GIF frames" description="Choose a frame. Keep its composited appearance in a new PNG." actions={headerActions} />{/snippet}
    {#snippet wsBody()}
      {@render animationBody()}
      <div class="pdf-action-area">
  <ToolActionBar primaryLabel="Save selected frame as PNG" primaryDisabled={!valid} {busy} count={1} outputSummary={`Frame ${frame} of ${selected!.info.frames.length} · PNG`} {status} problem={error} problemRole="alert" secondaryLabel="Preview selected frame" secondaryDisabled={!valid} onsecondary={() => { previewRun = showFrame(); }} tertiaryLabel="Save all frames as PNG" ontertiary={() => { void saveAll(); }} onprimary={() => { void save(); }} oncancel={() => { void cancel(); }} cancelAriaLabel="Cancel operation" />
      </div>
    {/snippet}
  </ToolWorkspace>
{/if}


<style>
  button:not(.choose) {
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 9px 12px;
  }
  .animation-workspace {
    padding: 24px 30px;
    max-width: 1100px;
    margin: 0 auto;
    width: 100%;
    box-sizing: border-box;
    flex: 1;
  }
  .animation-summary h2 {
    overflow-wrap: anywhere;
    font-size: 18px;
  }
  .animation-summary p {
    margin: 8px 0;
  }
  .animation-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 260px;
    gap: 24px;
    margin-top: 24px;
  }
  .animation-preview {
    min-height: 240px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 16px;
    background: var(--surface);
  }
  .animation-preview img {
    width: 100%;
    max-height: 420px;
    object-fit: contain;
  }
  .animation-controls {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .animation-result {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }
  .animation-result span {
    overflow-wrap: anywhere;
    min-width: 0;
  }
  small {
    display: block;
    margin-top: 5px;
  }
  @media (max-width: 640px) {
    .animation-workspace {
      padding: 16px;
    }
    .animation-result {
      flex-wrap: wrap;
    }
    .animation-result button {
      width: 100%;
    }
    button {
      min-height: 44px;
    }
  }
  @media (max-width: 850px) {
    .animation-grid {
      grid-template-columns: minmax(0, 1fr);
    }
    .animation-workspace {
      padding: 20px;
    }
    .animation-preview {
      min-height: 180px;
    }
    .animation-controls {
      max-width: 420px;
    }
  }
</style>
