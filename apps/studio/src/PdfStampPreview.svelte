<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { type Mark, STAMP_FONT } from "./pdfStamp";

  let {
    id,
    sizes,
    marked,
    mark,
    colour,
    opacity = 1,
    under = false,
    unmarked,
  }: {
    id: string;
    /** `[width, height, rotate]` per page, before rotation. */
    sizes: [number, number, number][];
    /** Whether a 1-based page is stamped. */
    marked: (page: number) => boolean;
    /** The stamps on a page of this visible size; empty while they can't be drawn. */
    mark: (page: number, width: number, height: number) => Mark[];
    colour: string;
    opacity?: number;
    /** Drawn below the page's own content, so its ink covers the mark. */
    under?: boolean;
    /** Why a page has no mark. */
    unmarked: string;
  } = $props();

  /** The page the user stepped to; otherwise the first stamped page is shown. */
  let chosen = $state<{ id: string; page: number } | null>(null);
  const page = $derived.by(() => {
    if (chosen?.id === id) return Math.min(chosen.page, sizes.length);
    for (let n = 1; n <= sizes.length; n++) if (marked(n)) return n;
    return 1;
  });
  const size = $derived.by(() => {
    const [w, h, r] = sizes[page - 1] ?? [595, 842, 0];
    return r % 180 ? { w: h, h: w } : { w, h };
  });
  const drawn = $derived(marked(page) ? mark(page, size.w, size.h) : []);

  let picture = $state<{ key: string; src: string } | null>(null);
  const key = $derived(`${id}:${page}`);
  $effect(() => {
    const wanted = key;
    const doc = wanted.slice(0, wanted.lastIndexOf(":"));
    const number = Number(wanted.slice(doc.length + 1));
    let stale = false;
    void (async () => {
      // Thumbnails share the drawing slots, so a busy answer is retried.
      for (let attempt = 0; attempt < 40 && !stale; attempt++) {
        try {
          const [result] = await invoke<{ picture: string }[]>("pdf_pages", { id: doc, pages: [number], maxEdge: 900 });
          if (!stale) picture = { key: wanted, src: result?.picture ?? "" };
          return;
        } catch (e) {
          if (!String(e).includes("still drawing")) break;
          await new Promise((r) => setTimeout(r, 150));
        }
      }
      if (!stale) picture = { key: wanted, src: "" };
    })();
    return () => {
      stale = true;
    };
  });
  const src = $derived(picture?.key === key ? picture.src : null);
  const go = (to: number) => (chosen = { id, page: to });
</script>

<figure class="pdf-stamp-preview" aria-label="Stamp preview">
  <div class="pdf-stamp-page" style:aspect-ratio={`${size.w} / ${size.h}`} style:max-width={`calc(62vh * ${size.w / size.h})`}>
    {#if src}<img {src} alt="" />{/if}
    <svg viewBox={`0 0 ${size.w} ${size.h}`} role="img" class:under aria-label={drawn.length ? `“${drawn[0].text}” ${drawn.length > 1 ? "repeated " : ""}on page ${page}` : `No mark on page ${page}`}>
      {#each drawn as one}
        <text
          transform={`translate(${one.x} ${one.y}) rotate(${one.angle})`}
          font-family={STAMP_FONT}
          font-size={one.size}
          textLength={one.width}
          lengthAdjust="spacingAndGlyphs"
          fill={colour}
          fill-opacity={opacity}>{one.text}</text>
      {/each}
    </svg>
  </div>
  <figcaption>
    <button aria-label="Preview previous page" disabled={page <= 1} onclick={() => go(page - 1)}>‹</button>
    <span aria-live="polite">Page {page} of {sizes.length}</span>
    <button aria-label="Preview next page" disabled={page >= sizes.length} onclick={() => go(page + 1)}>›</button>
    {#if !marked(page)}<small>{unmarked}</small>{:else if src === ""}<small>This page couldn't be drawn; the mark is shown on blank paper.</small>{/if}
  </figcaption>
</figure>

<style>
  /* The page's white paper lets the mark through; its ink stays on top. */
  svg.under { mix-blend-mode: multiply; }
</style>
