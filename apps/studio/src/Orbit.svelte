<script lang="ts">
  /*
   * The file and its orbit, from the Filewirl logo. It marks the place files go
   * in, and it moves only when something is happening: the ring closes in while
   * files are held over the window and turns while they are read.
   */
  let { state = "idle", width = 176 }: { state?: "idle" | "hover" | "loading"; width?: number } = $props();
</script>

<svg class="orbit {state}" viewBox="0 0 176 128" {width} height={(width * 128) / 176} fill="none" aria-hidden="true" focusable="false">
  <g transform="rotate(-16 88 66)">
    <path class="ring far" d="M12 66a76 25 0 0 1 152 0" />
    <path class="ring inner far" d="M28 70a60 17 0 0 1 120 0" />
  </g>
  <g class="sheet">
    <path class="page" d="M64 18h34l18 18v68a6 6 0 0 1-6 6H64a6 6 0 0 1-6-6V24a6 6 0 0 1 6-6Z" />
    <path class="fold" d="M98 18v12a6 6 0 0 0 6 6h12" />
    <path class="line" d="M70 50h26M70 60h34" />
  </g>
  <g transform="rotate(-16 88 66)">
    <path class="ring inner near" d="M28 70a60 17 0 0 0 120 0" />
    <path class="ring near" d="M12 66a76 25 0 0 0 152 0" />
  </g>
</svg>

<style>
  .orbit { display: block; flex: none; overflow: visible; }
  .page { fill: var(--fw-page); stroke: var(--fw-ink); stroke-width: 2.4; stroke-linejoin: round; }
  .fold { stroke: var(--fw-ink); stroke-width: 2.4; stroke-linejoin: round; }
  .line { stroke: var(--hairline-strong); stroke-width: 3; stroke-linecap: round; }
  .ring { stroke: var(--fill); stroke-width: 4; stroke-linecap: round; }
  .ring.inner { stroke: var(--violet); stroke-width: 2; }
  .ring.far { opacity: 0.38; }
  .sheet, .ring { transform-origin: 88px 66px; transition: transform var(--dur-tray) var(--ease); }
  .hover .sheet { transform: translateY(-5px); }
  .hover .ring { transform: scale(0.88); }
  .loading .ring { stroke-dasharray: 26 14; animation: orbit 900ms linear infinite; }
  .loading .ring.far { animation-direction: reverse; }
  @keyframes orbit { to { stroke-dashoffset: -40; } }
  @media (prefers-reduced-motion: reduce) { .loading .ring { animation: none; } }
</style>
