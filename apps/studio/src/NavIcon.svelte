<script lang="ts">
  let { kind } = $props<{
    kind: "image" | "history" | "checksum" | "info" | "home" | "settings";
  }>();
</script>

<svg
  width="18"
  height="18"
  viewBox="0 0 20 20"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#if kind === "image"}
    <rect x="2.5" y="2.5" width="15" height="15" rx="3" />
    <circle cx="7" cy="7" r="1.5" />
    <path d="m3 14 4-4 3.5 3 3-5 4 6" />
  {:else if kind === "home"}
    <path d="m2 9 8-7 8 7M4 8v9h4v-5h4v5h4V8" />
  {:else if kind === "settings"}
    <path d="M3 5h14M3 10h14M3 15h14" /><circle cx="7" cy="5" r="2" fill="var(--surface)" /><circle cx="13" cy="10" r="2" fill="var(--surface)" /><circle cx="8" cy="15" r="2" fill="var(--surface)" />
  {:else if kind === "history"}
    <path d="M3 8a7 7 0 1 1 .5 5M3 3v5h5M10 6v4l3 2" />
  {:else if kind === "checksum"}
    <path d="M7 3 5 17M14 3l-2 14M3 7h14M2 13h14" />
  {:else}
    <circle cx="10" cy="10" r="7.5" />
    <path d="M10 9v5M10 6v.1" />
  {/if}
</svg>
