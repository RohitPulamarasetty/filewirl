<script lang="ts" module>
  /** Operation hues. Each operation keeps one recognisable colour everywhere. */
  export const operationHue: Record<string, string> = {
    convert: "#5b5bf0",
    compress: "#0f9f6e",
    resize: "#0b8fd6",
    crop: "#e0820a",
    rotate: "#ef6327",
    adjust: "#d9468f",
    watermark: "#7c4ff0",
    canvas: "#0891b2",
    metadata: "#39486a",
    palette: "#e8763a",
    icons: "#c026d3",
    pdf: "#d92d20",
    "pdf-pages": "#e04f2c",
    "pdf-merge": "#c2410c",
    "pdf-split": "#be185d",
    "pdf-extract": "#b42318",
    lock: "#1d4ed8",
    unlock: "#0e7490",
    redact: "#b45309",
    frames: "#0f9a8c",
    checksum: "#4d7c0f",
  };
</script>

<script lang="ts">
  let { kind, size = 36 } = $props<{ kind: string; size?: number }>();
  const hue = $derived(operationHue[kind] ?? operationHue.convert);
  const uid = $props.id();
</script>

<svg
  class="op-icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  aria-hidden="true"
  focusable="false"
  style={`--op:${hue}`}
>
  <defs>
    <linearGradient id={`${uid}-sheen`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff" stop-opacity=".26" />
      <stop offset=".55" stop-color="#fff" stop-opacity="0" />
    </linearGradient>
    {#if kind === "palette"}<linearGradient id={`${uid}-spectrum`} x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#f6a531" />
        <stop offset=".5" stop-color="#e5487a" />
        <stop offset="1" stop-color="#6a5cf2" />
      </linearGradient>{/if}
  </defs>
  <rect width="24" height="24" rx="6.5" fill={kind === "palette" ? `url(#${uid}-spectrum)` : hue} />
  <rect width="24" height="24" rx="6.5" fill={`url(#${uid}-sheen)`} />
  <rect x=".5" y=".5" width="23" height="23" rx="6" fill="none" stroke="#fff" stroke-opacity=".16" />
  <g fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    {#if kind === "convert"}
      <rect x="5.5" y="6" width="6" height="7.5" rx="1.4" fill="#fff" fill-opacity=".35" stroke="none" />
      <rect x="12.5" y="10.5" width="6" height="7.5" rx="1.4" fill="#fff" stroke="none" />
      <path d="M13.5 6.2h2.2a1.8 1.8 0 0 1 1.8 1.8v.6m0 0-1.3-1.2m1.3 1.2 1.2-1.2" />
      <path d="M10.5 17.8H8.3a1.8 1.8 0 0 1-1.8-1.8v-.6m0 0 1.3 1.2m-1.3-1.2-1.2 1.2" />
    {:else if kind === "compress"}
      <rect x="9.4" y="9.4" width="5.2" height="5.2" rx="1.2" fill="#fff" stroke="none" />
      <path d="m5.5 5.5 2.6 2.6m0-2.4v2.4H5.7M18.5 5.5l-2.6 2.6m0-2.4v2.4h2.4M5.5 18.5l2.6-2.6m0 2.4v-2.4H5.7M18.5 18.5l-2.6-2.6m0 2.4v-2.4h2.4" />
    {:else if kind === "resize"}
      <rect x="5.5" y="10" width="8.5" height="8.5" rx="1.6" fill="#fff" stroke="none" />
      <path d="M5.5 7.3V6.5a1 1 0 0 1 1-1h.8M17.5 16.7v.8a1 1 0 0 1-1 1h-.8M10.5 5.5h2M18.5 10.5v3" stroke-opacity=".6" />
      <path d="m12 12 6-6m-3.6 0H18v3.6" />
    {:else if kind === "crop"}
      <rect x="9" y="9" width="6" height="6" fill="#fff" fill-opacity=".4" stroke="none" />
      <path d="M8.5 4.8v10.7h10.7M4.8 8.5h10.7v10.7" />
    {:else if kind === "rotate"}
      <rect x="8.8" y="10" width="6.4" height="6.4" rx="1.3" fill="#fff" stroke="none" transform="rotate(-12 12 13.2)" />
      <path d="M17.6 10.4a6 6 0 0 0-10.9-1.6" />
      <path d="M17.8 6.6v3.9h-3.9" />
    {:else if kind === "adjust"}
      <circle cx="12" cy="12" r="6" />
      <path d="M12 6a6 6 0 0 1 0 12Z" fill="#fff" stroke="none" />
      <path d="M12 3.6v.6M12 19.8v.6M3.6 12h.6M19.8 12h.6" stroke-opacity=".55" />
    {:else if kind === "watermark"}
      <path d="M12 5s4.8 4.9 4.8 8.1a4.8 4.8 0 0 1-9.6 0C7.2 9.9 12 5 12 5Z" fill="#fff" fill-opacity=".38" />
      <path d="M10.3 13.6a1.9 1.9 0 0 0 1.9 1.8" />
    {:else if kind === "canvas"}
      <rect x="5" y="5" width="14" height="14" rx="2.2" stroke-opacity=".6" stroke-dasharray="2 2.2" />
      <rect x="8.4" y="8.4" width="7.2" height="7.2" rx="1.3" fill="#fff" stroke="none" />
    {:else if kind === "metadata"}
      <path d="M12 18.8s-5-4.7-5-8.3a5 5 0 0 1 10 0c0 3.6-5 8.3-5 8.3Z" fill="#fff" fill-opacity=".3" />
      <circle cx="12" cy="10.5" r="1.7" fill="#fff" stroke="none" />
      <path d="m5.6 5.6 12.8 12.8" stroke="#ff7b7f" stroke-width="2" />
    {:else if kind === "palette"}
      <circle cx="9" cy="9.6" r="2.9" fill="#fff" stroke="none" />
      <circle cx="15" cy="9.6" r="2.9" fill="#fff" fill-opacity=".72" stroke="none" />
      <circle cx="12" cy="14.8" r="2.9" fill="#fff" fill-opacity=".48" stroke="none" />
    {:else if kind === "icons"}
      <rect x="5" y="5" width="7.6" height="7.6" rx="2" fill="#fff" stroke="none" />
      <rect x="14.2" y="5" width="4.8" height="4.8" rx="1.4" fill="#fff" fill-opacity=".7" stroke="none" />
      <rect x="14.2" y="14.2" width="4.8" height="4.8" rx="1.4" fill="#fff" fill-opacity=".45" stroke="none" />
      <rect x="5" y="14.2" width="4.8" height="4.8" rx="1.4" fill="#fff" fill-opacity=".7" stroke="none" />
    {:else if kind === "pdf"}
      <path d="M7.5 4.8h6.2l3.8 3.8v10.1a.9.9 0 0 1-.9.9H7.5a.9.9 0 0 1-.9-.9V5.7a.9.9 0 0 1 .9-.9Z" fill="#fff" stroke="none" />
      <path d="M13.5 4.9v3.9h3.9" stroke="var(--op)" stroke-width="1.2" />
      <path d="M9.2 12.6h5.6M9.2 15.6h3.6" stroke="var(--op)" stroke-width="1.5" />
    {:else if kind === "pdf-pages"}
      <rect x="5" y="5.2" width="6" height="7.6" rx="1.1" fill="#fff" stroke="none" />
      <rect x="13" y="5.2" width="6" height="7.6" rx="1.1" stroke-opacity=".6" />
      <rect x="9" y="13.6" width="6" height="5.4" rx="1.1" fill="#fff" stroke="none" />
      <path d="M11.8 9h1.6" stroke-opacity=".9" />
    {:else if kind === "pdf-merge"}
      <rect x="4.8" y="5" width="5.8" height="7.4" rx="1.1" stroke-opacity=".7" />
      <rect x="13.4" y="5" width="5.8" height="7.4" rx="1.1" stroke-opacity=".7" />
      <path d="M7.7 12.4v1.4a2 2 0 0 0 2 2H12m4.3-3.4v1.4a2 2 0 0 1-2 2H12m0 0v3.4m-1.6-1.6L12 19.4l1.6-1.6" />
    {:else if kind === "pdf-split"}
      <rect x="9" y="4.6" width="6" height="7.4" rx="1.1" fill="#fff" stroke="none" />
      <path d="M12 12v1.6m0 0-4.2 2.4m4.2-2.4 4.2 2.4" />
      <rect x="4.6" y="15.4" width="4.6" height="4" rx=".9" stroke-opacity=".75" />
      <rect x="14.8" y="15.4" width="4.6" height="4" rx=".9" stroke-opacity=".75" />
    {:else if kind === "pdf-extract"}
      <rect x="5" y="5.4" width="9" height="11.6" rx="1.3" stroke-opacity=".6" />
      <rect x="10.2" y="8.6" width="8.8" height="10.6" rx="1.3" fill="#fff" stroke="none" />
      <path d="M12.6 12.4h4M12.6 15h2.6" stroke="var(--op)" stroke-width="1.4" />
    {:else if kind === "lock"}
      <rect x="6.2" y="10.6" width="11.6" height="8.6" rx="2" fill="#fff" stroke="none" />
      <path d="M8.8 10.6V8.4a3.2 3.2 0 0 1 6.4 0v2.2" />
      <path d="M12 13.8v2.2" stroke="var(--op)" stroke-width="1.9" />
    {:else if kind === "unlock"}
      <rect x="6.2" y="10.6" width="11.6" height="8.6" rx="2" fill="#fff" stroke="none" />
      <path d="M8.8 10.6V8.4a3.2 3.2 0 0 1 6.2-1.1" />
      <path d="M12 13.8v2.2" stroke="var(--op)" stroke-width="1.9" />
    {:else if kind === "redact"}
      <rect x="4.8" y="5.4" width="14.4" height="13.2" rx="2" stroke-opacity=".55" />
      <rect x="8.4" y="8.8" width="3.6" height="3.2" fill="#fff" stroke="none" />
      <rect x="12" y="8.8" width="3.6" height="3.2" fill="#fff" fill-opacity=".55" stroke="none" />
      <rect x="8.4" y="12" width="3.6" height="3.2" fill="#fff" fill-opacity=".55" stroke="none" />
      <rect x="12" y="12" width="3.6" height="3.2" fill="#fff" stroke="none" />
    {:else if kind === "frames"}
      <rect x="4.8" y="7.6" width="10.6" height="9.2" rx="1.6" stroke-opacity=".55" />
      <rect x="8.6" y="5.2" width="10.6" height="9.2" rx="1.6" fill="#fff" stroke="none" />
      <path d="m12.8 7.8 3 2-3 2Z" fill="var(--op)" stroke="var(--op)" stroke-width="1" />
    {:else if kind === "checksum"}
      <path d="M12 4.8 18 7v4.6c0 3.6-2.6 6.3-6 7.4-3.4-1.1-6-3.8-6-7.4V7Z" fill="#fff" stroke="none" />
      <path d="m9.3 11.9 1.9 1.9 3.6-3.8" stroke="var(--op)" stroke-width="1.8" />
    {:else}
      <path d="M7 9.5h9l-2.5-2.5M17 14.5H8l2.5 2.5" />
    {/if}
  </g>
</svg>

<style>
  .op-icon {
    flex-shrink: 0;
    display: block;
    border-radius: 28%;
    box-shadow:
      0 1px 1px rgb(0 0 0 / 0.14),
      0 4px 10px -4px color-mix(in srgb, var(--op) 70%, transparent);
  }
</style>
