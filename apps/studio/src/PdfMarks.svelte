<!-- The watermark, page number, header and footer of one page, over its picture. -->
<script lang="ts">
  import { type Mark, STAMP_FONT } from "./pdfStamp";

  let { page, width, height, marks = [], colour, opacity = 1, under = false, running = [], note = "" }: {
    page: number;
    /** The page as shown, in points. */
    width: number;
    height: number;
    marks?: Mark[];
    colour: string;
    opacity?: number;
    /** Drawn below the page's own content, so its ink covers the mark. */
    under?: boolean;
    /** Header and footer texts: distance from the edge and size in points. */
    running?: { edge: "header" | "footer"; side: "left" | "center" | "right"; text: string; size: number; margin: number }[];
    /** Why this page has no mark. */
    note?: string;
  } = $props();
</script>

<svg class="pdf-marks" viewBox={`0 0 ${width} ${height}`} role="img" class:under
  aria-label={marks.length ? `“${marks[0].text}” ${marks.length > 1 ? "repeated " : ""}on page ${page}` : running.length ? `Header and footer on page ${page}` : `No mark on page ${page}`}>
  {#each marks as one}
    <text transform={`translate(${one.x} ${one.y}) rotate(${one.angle})`} font-family={STAMP_FONT} font-size={one.size} textLength={one.width}
      lengthAdjust="spacingAndGlyphs" fill={colour} fill-opacity={opacity}>{one.text}</text>
  {/each}
  {#each running as one}
    <text x={one.side === "left" ? one.margin : one.side === "right" ? width - one.margin : width / 2} y={one.edge === "header" ? one.margin + one.size * 0.75 : height - one.margin}
      text-anchor={one.side === "left" ? "start" : one.side === "right" ? "end" : "middle"} font-family={STAMP_FONT} font-size={one.size} fill={colour}>{one.text}</text>
  {/each}
</svg>
{#if note}<small class="pdf-marks-note">{note}</small>{/if}

<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  text { white-space: pre; }
  /* The page's white paper lets the mark through; its ink stays on top. */
  svg.under { mix-blend-mode: multiply; }
  small { position: absolute; left: 50%; bottom: 10px; translate: -50% 0; padding: 3px 10px; border-radius: 20px; background: rgb(0 0 0 / 0.72); color: #fff; font-size: 11px; line-height: 16px; white-space: nowrap; pointer-events: none; }
</style>
