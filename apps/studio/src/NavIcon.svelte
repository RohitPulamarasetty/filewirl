<script lang="ts">
  /** Navigation glyphs: one 20px grid, 1.6 stroke, rounded joins. Operation tiles live in OperationIcon. */
  let { kind } = $props<{
    kind: "image" | "history" | "checksum" | "info" | "home" | "settings" | "session" | "pdf" | "grid" | "document" | "sheet" | "data" | "archive" | "audio" | "video";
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
    <path d="M5.4 2.8h6l3.4 3.4v9.6a1.4 1.4 0 0 1-1.4 1.4H5.4A1.4 1.4 0 0 1 4 15.8V4.2a1.4 1.4 0 0 1 1.4-1.4Z" />
    <path d="M11.2 2.9v3.5h3.5M7 10h6M7 13h4.4" />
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
    <circle cx="10" cy="10" r="2.5" />
    <path d="M10 2.6v1.8M10 15.6v1.8M17.4 10h-1.8M4.4 10H2.6M15.2 4.8 14 6M6 14l-1.2 1.2M15.2 15.2 14 14M6 6 4.8 4.8" />
    <circle cx="10" cy="10" r="5.6" stroke-opacity=".55" />
  {:else if kind === "history"}
    <path d="M3.4 10a6.6 6.6 0 1 0 1.9-4.7" />
    <path d="M3.2 3.6v3.2h3.2M10 6.6V10l2.4 1.6" />
  {:else if kind === "session"}
    <rect x="3" y="3" width="14" height="14" rx="3.2" />
    <path d="m6.8 10.2 2.2 2.2 4.4-4.6" />
  {:else if kind === "pdf"}
    <path d="M5.4 2.8h6.2l3.8 3.8v9.6a1 1 0 0 1-1 1H5.4a1 1 0 0 1-1-1V3.8a1 1 0 0 1 1-1Z" />
    <path d="M11.4 3v3.8h3.8M7.4 11h5.2M7.4 13.8h3.2" />
  {:else if kind === "checksum"}
    <path d="M10 2.8 16 5v4.6c0 3.6-2.6 6.2-6 7.4-3.4-1.2-6-3.8-6-7.4V5Z" />
    <path d="m7.4 9.9 1.8 1.8 3.4-3.6" />
  {:else}
    <circle cx="10" cy="10" r="7.2" />
    <path d="M10 9v4.6" />
    <circle cx="10" cy="6.4" r=".9" fill="currentColor" stroke="none" />
  {/if}
</svg>
