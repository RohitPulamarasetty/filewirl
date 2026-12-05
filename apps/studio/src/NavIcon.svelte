<script lang="ts">
  /** Navigation glyphs: one 20px grid, 1.6 stroke, rounded joins. Operation tiles live in OperationIcon. */
  let { kind } = $props<{
    kind: "image" | "history" | "checksum" | "info" | "home" | "settings" | "session" | "pdf" | "grid" | "document" | "slides" | "sheet" | "data" | "archive" | "audio" | "video" | "utilities";
  }>();
</script>

<svg
  class="nav-icon"
  width="18"
  height="18"
  viewBox="0 0 20 20"
  fill="none"
  stroke="currentColor"
  stroke-width="1.6"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#if kind === "image"}
    <rect x="2.6" y="3.4" width="14.8" height="13.2" rx="3" />
    <circle cx="7.4" cy="7.9" r="1.4" fill="currentColor" stroke="none" />
    <path d="m3.2 14.6 3.9-3.7a1.2 1.2 0 0 1 1.6 0l1.6 1.5 2.7-3a1.2 1.2 0 0 1 1.8 0l2.4 2.7" />
  {:else if kind === "home"}
    <path d="M3.2 8.6 9.2 3.5a1.2 1.2 0 0 1 1.6 0l6 5.1" />
    <path d="M4.8 7.4v8a1.2 1.2 0 0 0 1.2 1.2h2.6v-4.3h2.8v4.3H14a1.2 1.2 0 0 0 1.2-1.2v-8" />
  {:else if kind === "document"}
    <rect x="3.8" y="2.6" width="12.4" height="14.8" rx="2.2" />
    <path d="M7 6.6h6M7 9.4h6M7 12.2h3.6" />
  {:else if kind === "slides"}
    <rect x="2.4" y="3.2" width="15.2" height="10.2" rx="1.8" />
    <path d="M10 13.4v3.4M7 17.2h6" />
    <path d="M6 10.4V8.8M8.8 10.4V6.6M11.6 10.4V7.8" />
  {:else if kind === "sheet"}
    <rect x="3" y="3.4" width="14" height="13.2" rx="2.4" />
    <path d="M3 8h14M3 12.3h14M8.2 3.4v13.2" />
  {:else if kind === "data"}
    <path d="M7.4 3.6c-1.8 0-2.4.9-2.4 2.3v1.8c0 1.1-.6 1.9-1.8 2.3 1.2.4 1.8 1.2 1.8 2.3v1.8c0 1.4.6 2.3 2.4 2.3M12.6 3.6c1.8 0 2.4.9 2.4 2.3v1.8c0 1.1.6 1.9 1.8 2.3-1.2.4-1.8 1.2-1.8 2.3v1.8c0 1.4-.6 2.3-2.4 2.3" />
  {:else if kind === "archive"}
    <rect x="3" y="3.4" width="14" height="4" rx="1.4" />
    <path d="M4.2 7.4v8a1.4 1.4 0 0 0 1.4 1.4h8.8a1.4 1.4 0 0 0 1.4-1.4v-8M8.4 10.6h3.2" />
  {:else if kind === "audio"}
    <path d="M7.6 14.4V5l8-1.6v9.4" />
    <circle cx="5.6" cy="14.6" r="2" />
    <circle cx="13.6" cy="13" r="2" />
  {:else if kind === "video"}
    <rect x="2.8" y="5" width="10.4" height="10" rx="2.2" />
    <path d="m13.2 8.6 4-2.4v7.6l-4-2.4" />
  {:else if kind === "grid"}
    <rect x="3" y="3" width="5.8" height="5.8" rx="1.6" />
    <rect x="11.2" y="3" width="5.8" height="5.8" rx="1.6" />
    <rect x="3" y="11.2" width="5.8" height="5.8" rx="1.6" />
    <rect x="11.2" y="11.2" width="5.8" height="5.8" rx="1.6" />
  {:else if kind === "settings"}
    <path d="M15.45 8.32L17.29 8.75L17.29 11.25L15.45 11.68A5.7 5.7 0 0 1 15.04 12.66L16.04 14.27L14.27 16.04L12.66 15.04A5.7 5.7 0 0 1 11.68 15.45L11.25 17.29L8.75 17.29L8.32 15.45A5.7 5.7 0 0 1 7.34 15.04L5.73 16.04L3.96 14.27L4.96 12.66A5.7 5.7 0 0 1 4.55 11.68L2.71 11.25L2.71 8.75L4.55 8.32A5.7 5.7 0 0 1 4.96 7.34L3.96 5.73L5.73 3.96L7.34 4.96A5.7 5.7 0 0 1 8.32 4.55L8.75 2.71L11.25 2.71L11.68 4.55A5.7 5.7 0 0 1 12.66 4.96L14.27 3.96L16.04 5.73L15.04 7.34A5.7 5.7 0 0 1 15.45 8.32Z" stroke-width="1.4" />
    <circle cx="10" cy="10" r="2.3" />
  {:else if kind === "utilities"}
    <path d="M12.6 3.2a3.6 3.6 0 0 0-3.4 4.8L3.6 13.6a1.6 1.6 0 0 0 2.3 2.3l5.6-5.6a3.6 3.6 0 0 0 4.8-3.4l-2.2 2.2-2.1-.6-.6-2.1Z" />
  {:else if kind === "history"}
    <path d="M3.4 10a6.6 6.6 0 1 0 1.9-4.7" />
    <path d="M3.2 3.6v3.2h3.2M10 6.6V10l2.4 1.6" />
  {:else if kind === "session"}
    <rect x="3" y="3" width="14" height="14" rx="3.2" />
    <path d="m6.8 10.2 2.2 2.2 4.4-4.6" />
  {:else if kind === "pdf"}
    <path d="M6 2.8h5.6l3.8 3.8v9.2a1.4 1.4 0 0 1-1.4 1.4H6a1.4 1.4 0 0 1-1.4-1.4V4.2A1.4 1.4 0 0 1 6 2.8Z" />
    <path d="M11.4 3v3.6h3.8" />
    <rect x="2.6" y="10" width="9" height="4.6" rx="1.2" fill="currentColor" />
  {:else if kind === "checksum"}
    <path d="M10 2.8 16 5v4.6c0 3.6-2.6 6.2-6 7.4-3.4-1.2-6-3.8-6-7.4V5Z" />
    <path d="m7.4 9.9 1.8 1.8 3.4-3.6" />
  {:else}
    <circle cx="10" cy="10" r="7.2" />
    <path d="M10 9v4.6" />
    <circle cx="10" cy="6.4" r=".9" fill="currentColor" stroke="none" />
  {/if}
</svg>
