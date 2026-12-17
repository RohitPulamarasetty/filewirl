<!--
  One page with boxes on it. Boxes move by dragging or arrow keys, resize from
  the corner or Shift+arrows, and leave with Delete. Dragging on empty paper
  draws a new one.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { clampRect, type Rect } from "./pdfEdit";
  export type StageBox = { key: number; rect: Rect; label: string; tone?: string };
  let {
    picture,
    width,
    height,
    label,
    boxes,
    selected = null,
    disabled = false,
    onselect,
    onchange,
    ondraw,
    ondelete,
    content,
  }: {
    picture: string | undefined;
    width: number;
    height: number;
    label: string;
    boxes: StageBox[];
    selected?: number | null;
    disabled?: boolean;
    onselect?: (key: number | null) => void;
    onchange?: (key: number, rect: Rect) => void;
    /** A drag or click on empty paper; a click has no size. */
    ondraw?: (rect: Rect) => void;
    ondelete?: (key: number) => void;
    content?: Snippet<[StageBox]>;
  } = $props();

  let paper = $state<HTMLDivElement>();
  let drawn = $state<Rect | null>(null);
  let drag: { key: number | null; resize: boolean; x: number; y: number; from: Rect } | null = null;

  const at = (e: PointerEvent) => {
    const box = paper!.getBoundingClientRect();
    const clamp = (v: number) => Math.min(1, Math.max(0, v));
    return { x: clamp((e.clientX - box.left) / box.width), y: clamp((e.clientY - box.top) / box.height) };
  };
  function down(e: PointerEvent) {
    if (disabled || e.button !== 0) return;
    const target = e.target as HTMLElement;
    const element = target.closest<HTMLElement>("[data-key]");
    const key = element ? Number(element.dataset.key) : null;
    const { x, y } = at(e);
    const from = boxes.find((b) => b.key === key)?.rect ?? { x, y, width: 0, height: 0 };
    drag = { key, resize: !!target.closest(".stage-handle"), x, y, from };
    if (key !== null) {
      onselect?.(key);
      element!.querySelector<HTMLElement>(".stage-hit")?.focus({ preventScroll: true });
    } else onselect?.(null);
    paper!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const { x, y } = at(e);
    const dx = x - drag.x, dy = y - drag.y;
    if (drag.key === null) {
      if (!ondraw) return;
      drawn = { x: Math.min(x, drag.x), y: Math.min(y, drag.y), width: Math.abs(dx), height: Math.abs(dy) };
    } else if (dx || dy) {
      const f = drag.from;
      onchange?.(
        drag.key,
        clampRect(
          drag.resize
            ? { ...f, width: Math.min(f.width + dx, 1 - f.x), height: Math.min(f.height + dy, 1 - f.y) }
            : { ...f, x: f.x + dx, y: f.y + dy },
        ),
      );
    }
  }
  function up() {
    if (drag && drag.key === null) ondraw?.(drawn ?? { x: drag.x, y: drag.y, width: 0, height: 0 });
    drag = null;
    drawn = null;
  }
  function keys(e: KeyboardEvent, box: StageBox) {
    if (disabled) return;
    const step = e.altKey ? 0.002 : 0.01;
    const delta = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (delta) {
      const [dx, dy] = delta;
      const r = box.rect;
      onchange?.(
        box.key,
        clampRect(e.shiftKey ? { ...r, width: Math.min(r.width + dx, 1 - r.x), height: Math.min(r.height + dy, 1 - r.y) } : { ...r, x: r.x + dx, y: r.y + dy }),
      );
    } else if ((e.key === "Delete" || e.key === "Backspace") && ondelete) ondelete(box.key);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
  const pct = (v: number) => `${v * 100}%`;
</script>

<div class="stage" style:--ratio={width / height}>
  <!-- Pointer drawing has keyboard equivalents: the Add buttons and arrow keys. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="stage-paper"
    class:drawing={!!ondraw && !disabled}
    bind:this={paper}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
  >
    {#if picture}<img src={picture} alt={label} draggable="false" />
    {:else}<span class="stage-wait">{picture === undefined ? "Drawing the page…" : "This page couldn't be drawn."}</span>{/if}
    {#each boxes as box (box.key)}
      <div
        class="stage-box"
        class:selected={box.key === selected}
        data-key={box.key}
        data-tone={box.tone}
        style:left={pct(box.rect.x)}
        style:top={pct(box.rect.y)}
        style:width={pct(box.rect.width)}
        style:height={pct(box.rect.height)}
      >
        {@render content?.(box)}
        {#if onchange}
          <button type="button" class="stage-hit" aria-label={box.label} aria-pressed={box.key === selected} {disabled} onfocus={() => onselect?.(box.key)} onkeydown={(e) => keys(e, box)}></button>
          {#if box.key === selected}<span class="stage-handle" aria-hidden="true"></span>{/if}
        {/if}
      </div>
    {/each}
    {#if drawn}<div class="stage-drawn" style:left={pct(drawn.x)} style:top={pct(drawn.y)} style:width={pct(drawn.width)} style:height={pct(drawn.height)}></div>{/if}
  </div>
</div>
