<!--
  The pages of one or more documents as one long scroll. Every page has its place
  from the start; only those near the view are in the document, and their
  pictures are drawn when the scrolling settles on them.
-->
<script module lang="ts">
  import type { Size } from "./pageLayout";
  export type ViewPage = Size & {
    /** The document the picture comes from; empty for a blank page. */
    id: string;
    page: number;
    /** Quarter turns added on top of the page's own, in degrees clockwise. */
    turn?: number;
    /** Replaces "Page 3 of 9" under the page. */
    label?: string;
    /** The same page before the change. */
    before?: { id: string; page: number };
  };
</script>

<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { PageView, edgeFor, pageStore } from "./pagePictures";
  import { clampZoom, pageAt, pixels, placePages, stepZoom, tallest, zoomRange, type Fit } from "./pageLayout";
  import { watchSize } from "./watchSize";

  let {
    pages,
    name,
    password = "",
    overlay,
    whole = false,
    at = $bindable(0),
    focus,
    bar,
  }: {
    pages: ViewPage[];
    name: string;
    password?: string;
    /** Drawn over a page, inside its edges. */
    overlay?: Snippet<[ViewPage, number]>;
    /** Starts with a whole page in view, for overlays that reach every edge. */
    whole?: boolean;
    /** The page nearest the top, from 0. */
    at?: number;
    /** A new object brings its page, from 0, into view. */
    focus?: { index: number };
    /** More controls for the bar. */
    bar?: Snippet;
  } = $props();

  const gap = 34, rowHeight = 132;
  let region = $state<HTMLDivElement>();
  let room = $state({ width: 0, height: 0 });
  let top = $state(0);
  let fit = $state<Fit>(untrack(() => (whole ? "page" : "width")));
  let view = $state<"after" | "before" | "side" | "split">("side");
  let divider = $state(50);
  let rail = $state(false);
  let railNode = $state<HTMLDivElement>();
  let railTop = $state(0), railHeight = $state(0);
  /** Bumped when a picture arrives; the store itself isn't reactive. */
  let arrived = $state(0);

  const compares = $derived(pages.some((p) => p.before));
  const beside = $derived(compares && view === "side");
  /** Page sizes as shown, after any turn. */
  const sizes = $derived(pages.map((p) => ((p.turn ?? 0) % 180 ? { width: p.height, height: p.width } : { width: p.width, height: p.height })));
  const inner = $derived({ width: room.width - (beside ? 12 : 0), height: room.height });
  const placed = $derived(placePages(sizes, fit, inner, gap, beside ? 2 : 1));
  // Past the tallest box a browser lays out, scrolling covers more pages per step.
  const box = $derived(Math.min(placed.height, tallest));
  const ratio = $derived(placed.height > box && room.height ? (placed.height - room.height) / (box - room.height) : 1);
  /** The scroll position among all pages. */
  const y = $derived(top * ratio);
  const first = $derived(pageAt(placed.tops, y - room.height * 0.75));
  const last = $derived(pageAt(placed.tops, y + room.height * 1.75));
  const mounted = $derived(pages.length && room.width ? Array.from({ length: last - first + 1 }, (_, i) => first + i) : []);
  const zoom = $derived(pages.length && placed.scales.length ? placed.scales[Math.min(at, pages.length - 1)] / pixels : 1);

  const mine = new PageView(pageStore, () => arrived++, () => password);
  const picture = (id: string, page: number) => {
    void arrived;
    return mine.picture(id, page);
  };

  let settle: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const shown = mounted, scales = placed.scales, list = pages, from = y, height = room.height, tops = placed.tops;
    void password;
    const mode = view, thumbs = rail ? railRows : [];
    clearTimeout(settle);
    // Pages flown past are never asked for.
    settle = setTimeout(() => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const middle = from + height / 2;
      const near = (i: number) => (tops[i + 1] < from || tops[i] > from + height ? 1e9 : 0) + Math.abs((tops[i] + tops[i + 1]) / 2 - middle);
      const ordered = [...shown].sort((a, b) => near(a) - near(b));
      const needs = ordered.flatMap((i) => {
        const p = list[i];
        if (!p?.id) return [];
        const edge = edgeFor(Math.max(p.width, p.height) * scales[i] * dpr);
        const after = { id: p.id, page: p.page, edge }, before = p.before && { ...p.before, edge };
        return !before || mode === "after" ? [after] : mode === "before" ? [before] : [after, before];
      });
      const small = thumbs.flatMap((i) => (list[i]?.id ? [{ id: list[i].id, page: list[i].page, edge: 240 }] : []));
      mine.want([...needs, ...small], [...needs, ...small]);
    }, 70);
  });
  $effect(() => () => { clearTimeout(settle); mine.close(); });

  $effect(() => {
    if (!region) return;
    return watchSize(region, (width, height) => keepPlace(() => (room = { width: Math.floor(width), height: Math.floor(height) })));
  });

  /** Runs a change of size and keeps the same spot of the same page in view. */
  function keepPlace(change: () => void, spot = 0) {
    const from = y + spot, index = pageAt(placed.tops, from);
    const within = pages.length ? (from - placed.tops[index]) / Math.max(1, placed.tops[index + 1] - placed.tops[index]) : 0;
    const ready = room.width > 0;
    const across = region ? (region.scrollLeft + region.clientWidth / 2) / Math.max(1, region.scrollWidth) : 0.5;
    change();
    if (!ready || !pages.length) return;
    void tick().then(() => {
      scrollTo(placed.tops[index] + within * (placed.tops[index + 1] - placed.tops[index]) - spot);
      if (region) region.scrollLeft = across * region.scrollWidth - region.clientWidth / 2;
    });
  }
  function scrollTo(position: number) {
    if (!region) return;
    region.scrollTop = Math.max(0, position) / ratio;
    top = region.scrollTop;
  }
  function scrolled() {
    if (!region) return;
    top = region.scrollTop;
    // The end of the document belongs to its last page, however short that is.
    at = top > 0 && top + region.clientHeight >= region.scrollHeight - 2 ? pages.length - 1 : pageAt(placed.tops, y + Math.min(60, room.height / 4));
  }
  export function go(index: number) {
    const target = Math.max(0, Math.min(pages.length - 1, Math.round(index)));
    scrollTo(placed.tops[target]);
    void tick().then(() => (at = target));
  }
  $effect(() => {
    const target = focus, ready = room.width > 0;
    if (target && ready) untrack(() => go(target.index));
  });
  const setFit = (next: Fit) => keepPlace(() => (fit = next), next === "page" ? 0 : room.height / 3);
  const step = (by: 1 | -1) => setFit(clampZoom(stepZoom(zoom, by)));
  function wheel(node: HTMLElement) {
    const turned = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      const spot = e.clientY - node.getBoundingClientRect().top;
      keepPlace(() => (fit = clampZoom(zoom * Math.exp(-Math.max(-60, Math.min(60, e.deltaY)) / 150))), spot);
    };
    node.addEventListener("wheel", turned, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", turned) };
  }
  function keys(e: KeyboardEvent) {
    if (e.target !== region || e.ctrlKey || e.metaKey || e.altKey) return;
    const to = e.key === "ArrowRight" ? at + 1 : e.key === "ArrowLeft" ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? pages.length - 1 : null;
    if (e.key === "+" || e.key === "=") step(1);
    else if (e.key === "-") step(-1);
    else if (e.key === "0") setFit("width");
    // A wide page is moved sideways with the arrows first.
    else if (to !== null && !(e.key.startsWith("Arrow") && region!.scrollWidth > region!.clientWidth + 1)) go(to);
    else return;
    e.preventDefault();
  }

  // Thumbnails ------------------------------------------------------------------
  const railRows = $derived.by(() => {
    if (!rail || !railHeight) return [];
    const from = Math.max(0, Math.floor(railTop / rowHeight) - 2), to = Math.min(pages.length, Math.ceil((railTop + railHeight) / rowHeight) + 2);
    return Array.from({ length: Math.max(0, to - from) }, (_, i) => from + i);
  });
  $effect(() => {
    if (!railNode) return;
    return watchSize(railNode, (_, height) => (railHeight = height));
  });
  // The thumbnail of the page in view stays in view.
  $effect(() => {
    const index = at;
    if (!railNode || !railHeight) return;
    const start = index * rowHeight;
    if (start < railNode.scrollTop) railNode.scrollTop = start;
    else if (start + rowHeight > railNode.scrollTop + railHeight) railNode.scrollTop = start + rowHeight - railHeight;
  });

  function slide(e: PointerEvent) {
    if (!(e.buttons & 1) && e.type !== "pointerdown") return;
    const node = e.currentTarget as HTMLElement, rect = node.getBoundingClientRect();
    if (e.type === "pointerdown") node.setPointerCapture(e.pointerId);
    divider = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
  }
  const labelOf = (i: number) => pages[i]?.label ?? `Page ${i + 1} of ${pages.length}`;
</script>

{#snippet drawing(id: string, page: number, i: number, what: string, turn: number)}
  {@const src = id ? picture(id, page) : undefined}
  {@const scale = placed.scales[i]}
  {#if !id}<span class="pv-note">Blank page</span>
  {:else if src}
    <img class="page" draggable="false" {src} alt={`${what}${labelOf(i)}`}
      style:width={`${pages[i].width * scale}px`} style:height={`${pages[i].height * scale}px`} style:transform={turn ? `translate(-50%, -50%) rotate(${turn}deg)` : "translate(-50%, -50%)"} />
  {:else if src === ""}
    <span class="pv-note" role="status">This page couldn’t be drawn.<button type="button" onclick={() => { mine.retry(id, page); arrived++; }}>Try again</button></span>
  {:else}<span class="pv-wait" aria-hidden="true"><i></i><i></i><i></i><i></i></span>{/if}
{/snippet}

<div class="page-viewer">
  <div class="pager-row">
    <div class="pager" role="group" aria-label={`Pages of ${name}`}>
      {#if pages.length > 1}
        <button type="button" class="pv-rail-toggle" aria-pressed={rail} aria-label="Page thumbnails" title="Page thumbnails" onclick={() => (rail = !rail)}>
          <svg viewBox="0 0 20 20" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><rect x="2.5" y="3" width="15" height="14" rx="2.5" /><path d="M8 3v14" /></svg>
        </button>
        <button type="button" onclick={() => go(at - 1)} disabled={at <= 0} aria-label="Previous page">‹</button>
        <label><span class="page-word">Page</span><input type="number" min="1" max={pages.length} value={at + 1}
          onchange={(e) => { const n = Math.round(e.currentTarget.valueAsNumber); if (Number.isFinite(n)) go(n - 1); e.currentTarget.value = String(Number.isFinite(n) ? Math.max(1, Math.min(pages.length, n)) : at + 1); }} /></label>
        <span>of {pages.length.toLocaleString()}</span>
        <button type="button" onclick={() => go(at + 1)} disabled={at >= pages.length - 1} aria-label="Next page">›</button>
        <span class="gap"></span>
      {/if}
      <button type="button" onclick={() => step(-1)} disabled={zoom <= zoomRange[0] * 1.01} aria-label="Zoom out">−</button>
      <button type="button" class="wide" onclick={() => setFit(fit === "width" ? 1 : "width")} title={fit === "width" ? "Show at actual size" : "Fit the width"} aria-label={`Zoom ${Math.round(zoom * 100)}%. ${fit === "width" ? "Show at actual size" : "Fit the width"}`}>{Math.round(zoom * 100)}%</button>
      <button type="button" onclick={() => step(1)} disabled={zoom >= zoomRange[1] * 0.99} aria-label="Zoom in">+</button>
      <button type="button" class="text fit" aria-pressed={fit === "width"} onclick={() => setFit("width")}>Fit width</button>
      <button type="button" class="text fit" aria-pressed={fit === "page"} onclick={() => setFit("page")}>Fit page</button>
      {@render bar?.()}
    </div>
    {#if compares}
      <div class="pager pv-views" role="group" aria-label="Compare">
        {#each [["side", "Side by side"], ["split", "Slider"], ["before", "Original"], ["after", "Result"]] as const as [value, label] (value)}
          <button type="button" class="text" aria-pressed={view === value} onclick={() => keepPlace(() => (view = value))}>{label}</button>
        {/each}
      </div>
    {/if}
  </div>
  <div class="pv-body" class:with-rail={rail}>
    {#if rail}
      <div class="pv-rail" bind:this={railNode} onscroll={() => (railTop = railNode!.scrollTop)} role="group" aria-label="Page thumbnails">
        <div style:height={`${pages.length * rowHeight}px`}>
          {#each railRows as i (i)}
            {@const s = sizes[i]}
            {@const scale = Math.min(76 / s.width, 98 / s.height)}
            {@const src = pages[i].id ? picture(pages[i].id, pages[i].page) : undefined}
            <button type="button" style:top={`${i * rowHeight}px`} aria-label={`Go to page ${i + 1}`} aria-current={i === at ? "page" : undefined} onclick={() => go(i)}>
              <span class="pv-thumb" style:width={`${s.width * scale}px`} style:height={`${s.height * scale}px`}>{#if src}<img {src} alt="" draggable="false" style:width={`${pages[i].width * scale}px`} style:height={`${pages[i].height * scale}px`} style:transform={`translate(-50%, -50%) rotate(${pages[i].turn ?? 0}deg)`} />{/if}</span>
              {i + 1}
            </button>
          {/each}
        </div>
      </div>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex: a scrolling view must be reachable by keyboard -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="document-preview" role="region" aria-label={`Preview of ${name}`} tabindex="0" bind:this={region} onscroll={scrolled} onkeydown={keys} use:wheel>
      <div class="pv-pages" style:height={`${box}px`} style:min-width={`${Math.ceil(placed.width + (beside ? 12 : 0))}px`}>
        {#each mounted as i (i)}
          {@const p = pages[i]}
          {@const w = sizes[i].width * placed.scales[i]}
          {@const h = sizes[i].height * placed.scales[i]}
          {@const turn = p.turn ?? 0}
          <!-- A scaled scroll places pages from where the view is, not from the start. -->
          <div class="pv-row" data-page={i + 1} style:top={`${ratio === 1 ? placed.tops[i] : top + placed.tops[i] - y}px`}>
            <div class="pv-pair">
              {#if p.before && view !== "after"}
                {#if view === "split"}
                  <div class="sheet" style:width={`${w}px`} style:height={`${h}px`}>
                    {@render drawing(p.id, p.page, i, "Result, ", turn)}
                    <!-- svelte-ignore a11y_no_static_element_interactions: the slider in it takes the keyboard -->
                    <div class="pv-split" onpointerdown={slide} onpointermove={slide}>
                      <div class="pv-cut" style:clip-path={`inset(0 ${100 - divider}% 0 0)`}>{@render drawing(p.before.id, p.before.page, i, "Original, ", turn)}</div>
                      <span class="pv-tag left">Original</span><span class="pv-tag right">Result</span>
                      <input type="range" min="0" max="100" step="1" bind:value={divider} aria-label={`Divider on page ${i + 1}, percent of the original shown`} />
                      <span class="pv-line" style:left={`${divider}%`} aria-hidden="true"></span>
                    </div>
                  </div>
                {:else}
                  <figure><div class="sheet" style:width={`${w}px`} style:height={`${h}px`}>{@render drawing(p.before.id, p.before.page, i, "Original, ", turn)}</div></figure>
                {/if}
              {/if}
              {#if !p.before || view === "after" || view === "side"}
                <div class="sheet" style:width={`${w}px`} style:height={`${h}px`}>{@render drawing(p.id, p.page, i, p.before ? "Result, " : "", turn)}{@render overlay?.(p, i)}</div>
              {/if}
            </div>
            <span class="number">{labelOf(i)}{#if p.before}{view === "side" ? " · original, then result" : view === "before" ? " · original" : view === "after" ? " · result" : ""}{/if}</span>
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .page-viewer { display: grid; gap: 6px; min-width: 0; margin: 8px 0; }
  .pv-body { display: grid; grid-template-columns: minmax(0, 1fr); height: clamp(300px, calc(100vh - 330px), 1400px); border: 1px solid var(--line); border-radius: 10px; background: var(--surface); overflow: hidden; }
  .pv-body.with-rail { grid-template-columns: 112px minmax(0, 1fr); }
  .document-preview { height: 100%; margin: 0; border: 0; border-radius: 0; background: none; min-width: 0; overflow: auto; padding: 14px; box-sizing: border-box; overflow-anchor: none; }
  .document-preview:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: -2px; border-radius: 9px; }
  .pv-pages { position: relative; }
  .pv-row { position: absolute; left: 0; right: 0; display: grid; justify-items: center; gap: 6px; }
  .pv-pair { display: flex; gap: 12px; justify-content: center; }
  figure { margin: 0; }
  .sheet { position: relative; flex: none; overflow: hidden; background: #fff; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); user-select: none; line-height: 0; }
  .page { position: absolute; top: 50%; left: 50%; max-width: none; }
  .number { font-size: 11px; line-height: 16px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .pv-note { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 8px; color: #555; font-size: 13px; line-height: 1.4; text-align: center; }
  .pv-note button { padding: 5px 12px; border: 1px solid #bbb; border-radius: 7px; background: #fff; color: #222; font: inherit; cursor: pointer; }
  .pv-wait { position: absolute; inset: 9% 11%; display: grid; align-content: start; gap: 4%; }
  .pv-wait i { display: block; height: 7px; max-height: 2%; border-radius: 3px; background: #e6e6ea; }
  .pv-wait i:nth-child(2) { width: 86%; } .pv-wait i:nth-child(4) { width: 58%; }
  .pv-split { position: absolute; inset: 0; cursor: ew-resize; touch-action: pan-y; }
  .pv-cut { position: absolute; inset: 0; background: #fff; }
  .pv-line { position: absolute; top: 0; bottom: 0; width: 2px; margin-left: -1px; background: var(--fw-accent); pointer-events: none; }
  .pv-line::after { content: ""; position: absolute; top: 50%; left: 50%; width: 22px; height: 22px; translate: -50% -50%; border-radius: 50%; background: var(--fw-accent); box-shadow: 0 0 0 3px #fff, 0 1px 6px rgb(0 0 0 / 0.4); }
  .pv-split input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; pointer-events: none; }
  .pv-split:has(input:focus-visible) { outline: 3px solid var(--fw-accent); outline-offset: -3px; }
  .pv-tag { position: absolute; top: 8px; padding: 2px 8px; border-radius: 20px; background: rgb(0 0 0 / 0.72); color: #fff; font-size: 11px; line-height: 16px; pointer-events: none; }
  .pv-tag.left { left: 8px; } .pv-tag.right { right: 8px; }
  .pv-rail { height: 100%; overflow-y: auto; border-right: 1px solid var(--line); }
  .pv-rail > div { position: relative; }
  .pv-rail button { position: absolute; left: 0; right: 0; height: 132px; display: grid; justify-items: center; align-content: center; gap: 5px; padding: 0; border: 0; background: none; color: var(--fw-muted); font: inherit; font-size: 11px; cursor: pointer; }
  .pv-thumb { position: relative; overflow: hidden; background: #fff; box-shadow: 0 0 0 1px var(--hairline); border-radius: 2px; }
  .pv-thumb img { position: absolute; top: 50%; left: 50%; }
  .pv-rail button:hover .pv-thumb { box-shadow: 0 0 0 2px color-mix(in srgb, var(--fw-accent) 45%, transparent); }
  .pv-rail button[aria-current] { color: var(--fw-accent); font-weight: 650; }
  .pv-rail button[aria-current] .pv-thumb { box-shadow: 0 0 0 2px var(--fw-accent); }
  .pv-rail button:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: -3px; border-radius: 8px; }
  .pager-row { container-type: inline-size; display: flex; flex-wrap: wrap; align-items: center; gap: 4px 14px; }
  .pager { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; font-size: var(--t-sm, 13px); color: var(--fw-muted); font-variant-numeric: tabular-nums; }
  .pager .gap { width: 10px; }
  .pager button { display: inline-grid; place-items: center; min-width: 32px; height: 32px; padding: 0 6px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font: inherit; font-size: 17px; cursor: pointer; }
  .pager-row { width: 100%; }
  .pager button.wide { min-width: 52px; font-size: var(--t-xs, 12px); font-weight: 600; }
  .pager button.text { padding: 0 9px; font-size: var(--t-xs, 12px); }
  .pager button:hover:not(:disabled) { background: var(--hover); }
  .pager button[aria-pressed="true"] { background: color-mix(in srgb, var(--fw-accent) 14%, transparent); font-weight: 650; }
  .pager button:disabled { opacity: .4; cursor: default; }
  .pager label { display: inline-flex; align-items: center; gap: 6px; }
  .pager label .page-word { color: inherit; font: inherit; }
  .pager input { width: 58px; height: 30px; padding: 0 6px; box-sizing: border-box; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-sm, 8px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; text-align: center; }
  @container (max-width: 460px) {
    .pager { gap: 1px; }
    .pager .page-word { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    .pager .gap { width: 4px; }
    .pager button { min-width: 28px; }
    .pager button.wide { min-width: 42px; }
    .pager button.text { padding: 0 6px; }
    .pager input { width: 46px; }
    .pager label { margin-right: 4px; }
  }
  /* In a narrow panel the percentage switches between the width and actual size. */
  @container (max-width: 380px) { .pager .fit { display: none; } }
  @container (max-width: 290px) { .pager .pv-rail-toggle { display: none; } }
</style>
