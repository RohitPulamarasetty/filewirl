<script lang="ts" module>
  /*
   * Tool glyphs: one outline weight, one tint, one colour per file family. The
   * colour says what kind of file a tool works on, so 89 tools share ten
   * colours. Which tool it is comes from the drawing.
   */
  const families: Record<string, string> = {
    images: "convert compress resize crop rotate adjust enhance watermark canvas combine split metadata palette icons redact frames image background preview",
    pdf: "pdf pdf-pages pdf-sign pdf-number pdf-form pdf-merge pdf-split pdf-extract pdf-images lock unlock ocr",
    documents: "document text",
    presentations: "slides",
    spreadsheets: "sheet",
    data: "data",
    archives: "archive",
    audio: "audio transcribe",
    video: "video trim subtitles",
    utilities: "utilities checksum checklist qr qr-scan barcode barcode-scan file-info duplicates rename compare workflow batch folder keyboard menubar drop studio",
  };
  /** The family colour of a glyph, as a token that follows the theme. */
  export const operationHue: Record<string, string> = Object.fromEntries(
    Object.entries(families).flatMap(([family, kinds]) => kinds.split(" ").map((kind) => [kind, `var(--cat-${family})`])),
  );
</script>

<script lang="ts">
  /** `family` colours a drawing that several families share, such as Rotate. */
  let { kind, size = 24, family } = $props<{ kind: string; size?: number; family?: string }>();
  const colour = $derived(family ? `var(--cat-${family})` : (operationHue[kind] ?? operationHue.convert));
</script>

<svg class="op-icon" width={size} height={size} viewBox="3 3 18 18" aria-hidden="true" focusable="false" style={`color:${colour}`}>
  <g fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round">
    {#if kind === "convert"}
      <rect x="5.5" y="6" width="6" height="7.5" rx="1.4" class="tint" />
      <rect x="12.5" y="10.5" width="6" height="7.5" rx="1.4" class="tint" />
      <path d="M13.5 6.2h2.2a1.8 1.8 0 0 1 1.8 1.8v.6m0 0-1.3-1.2m1.3 1.2 1.2-1.2" />
      <path d="M10.5 17.8H8.3a1.8 1.8 0 0 1-1.8-1.8v-.6m0 0 1.3 1.2m-1.3-1.2-1.2 1.2" />
    {:else if kind === "compress"}
      <rect x="9.4" y="9.4" width="5.2" height="5.2" rx="1.2" class="tint" />
      <path d="m5.5 5.5 2.6 2.6m0-2.4v2.4H5.7M18.5 5.5l-2.6 2.6m0-2.4v2.4h2.4M5.5 18.5l2.6-2.6m0 2.4v-2.4H5.7M18.5 18.5l-2.6-2.6m0 2.4v-2.4h2.4" />
    {:else if kind === "resize"}
      <rect x="5.5" y="10" width="8.5" height="8.5" rx="1.6" class="tint" />
      <path d="M5.5 7.3V6.5a1 1 0 0 1 1-1h.8M17.5 16.7v.8a1 1 0 0 1-1 1h-.8M10.5 5.5h2M18.5 10.5v3" stroke-opacity=".6" />
      <path d="m12 12 6-6m-3.6 0H18v3.6" />
    {:else if kind === "crop"}
      <rect x="9" y="9" width="6" height="6" class="tint" />
      <path d="M8.5 4.8v10.7h10.7M4.8 8.5h10.7v10.7" />
    {:else if kind === "rotate"}
      <rect x="8.8" y="10" width="6.4" height="6.4" rx="1.3" transform="rotate(-12 12 13.2)" class="tint" />
      <path d="M17.6 10.4a6 6 0 0 0-10.9-1.6" />
      <path d="M17.8 6.6v3.9h-3.9" />
    {:else if kind === "adjust"}
      <circle cx="12" cy="12" r="6" />
      <path d="M12 6a6 6 0 0 1 0 12Z" class="tint" />
      <path d="M12 3.6v.6M12 19.8v.6M3.6 12h.6M19.8 12h.6" stroke-opacity=".55" />
    {:else if kind === "enhance"}
      <path d="M10.5 5.2 12 9l3.8 1.5L12 12l-1.5 3.8L9 12l-3.8-1.5L9 9Z" class="tint" />
      <path d="M16.6 13.6 17.4 15.6l2 .8-2 .8-.8 2-.8-2-2-.8 2-.8Z" class="tint" />
      <path d="M16.8 5.2v2.6M15.5 6.5h2.6" stroke-opacity=".7" />
    {:else if kind === "watermark"}
      <path d="M12 5s4.8 4.9 4.8 8.1a4.8 4.8 0 0 1-9.6 0C7.2 9.9 12 5 12 5Z" class="tint" />
      <path d="M10.3 13.6a1.9 1.9 0 0 0 1.9 1.8" />
    {:else if kind === "combine"}
      <rect x="4.8" y="4.8" width="6.4" height="14.4" rx="1.6" class="tint" />
      <rect x="12.8" y="4.8" width="6.4" height="6.4" rx="1.6" class="tint" />
      <rect x="12.8" y="12.8" width="6.4" height="6.4" rx="1.6" class="tint" />
    {:else if kind === "split"}
      <rect x="4.8" y="4.8" width="6.4" height="6.4" rx="1.4" class="tint" />
      <rect x="12.8" y="4.8" width="6.4" height="6.4" rx="1.4" class="tint" />
      <rect x="4.8" y="12.8" width="6.4" height="6.4" rx="1.4" class="tint" />
      <rect x="12.8" y="12.8" width="6.4" height="6.4" rx="1.4" class="tint" />
    {:else if kind === "canvas"}
      <rect x="5" y="5" width="14" height="14" rx="2.2" stroke-opacity=".6" stroke-dasharray="2 2.2" />
      <rect x="8.4" y="8.4" width="7.2" height="7.2" rx="1.3" class="tint" />
    {:else if kind === "metadata"}
      <path d="M12 18.8s-5-4.7-5-8.3a5 5 0 0 1 10 0c0 3.6-5 8.3-5 8.3Z" class="tint" />
      <circle cx="12" cy="10.5" r="1.7" class="dot" />
      <path d="m5.6 5.6 12.8 12.8" stroke-width="1.56" />
    {:else if kind === "palette"}
      <circle cx="9" cy="9.6" r="2.9" class="tint" />
      <circle cx="15" cy="9.6" r="2.9" class="tint" />
      <circle cx="12" cy="14.8" r="2.9" class="tint" />
    {:else if kind === "icons"}
      <rect x="5" y="5" width="7.6" height="7.6" rx="2" class="tint" />
      <rect x="14.2" y="5" width="4.8" height="4.8" rx="1.4" class="tint" />
      <rect x="14.2" y="14.2" width="4.8" height="4.8" rx="1.4" class="tint" />
      <rect x="5" y="14.2" width="4.8" height="4.8" rx="1.4" class="tint" />
    {:else if kind === "pdf"}
      <path d="M8.5 4.8h5.2l3.8 3.8v10.1a.9.9 0 0 1-.9.9H8.5a.9.9 0 0 1-.9-.9V5.7a.9.9 0 0 1 .9-.9Z" class="tint" />
      <path d="M13.5 4.9v3.9h3.9" stroke-width="0.94" />
      <rect x="4.4" y="11.6" width="10.6" height="5.6" rx="1.4" stroke-width="0.94" class="dot" />
      <path d="M6.4 15.8v-2.8h1a.9.9 0 0 1 0 1.8h-1M9.6 15.8V13h.6a1.4 1.4 0 0 1 0 2.8ZM13.6 13h-1.4v2.8M12.2 14.4h1.1" stroke-width="0.78" />
    {:else if kind === "pdf-pages"}
      <rect x="5" y="5.2" width="6" height="7.6" rx="1.1" class="tint" />
      <rect x="13" y="5.2" width="6" height="7.6" rx="1.1" stroke-opacity=".6" />
      <rect x="9" y="13.6" width="6" height="5.4" rx="1.1" class="tint" />
      <path d="M11.8 9h1.6" stroke-opacity=".9" />
    {:else if kind === "pdf-sign"}
      <path d="m9 13.2 6.7-7.6a1.5 1.5 0 0 1 2.2 0l.4.4a1.5 1.5 0 0 1 0 2.2l-7.5 6.7-2.7.9Z" class="tint" />
      <path d="M5 18.6c1.6-2 2.7-2 3.1-.9.4 1 1.3 1 2.3 0s1.9-.8 2.3 0 1.8.9 6.3.2" stroke-width="1.17" />
    {:else if kind === "pdf-number"}
      <rect x="6" y="4.6" width="12" height="14.8" rx="1.8" class="tint" />
      <path d="M8.8 8h6.4M8.8 10.6h4" stroke-width="1.01" stroke-opacity=".45" />
      <path d="M11 14.4l1.3-.9v3.8" stroke-width="1.25" />
    {:else if kind === "pdf-form"}
      <rect x="4.8" y="5.2" width="5" height="5" rx="1.2" class="tint" />
      <path d="m6 7.7 1 1 1.7-2" stroke-width="1.01" />
      <path d="M12.6 7.7h6.4" />
      <rect x="5" y="13.4" width="14" height="5.2" rx="1.4" stroke-opacity=".75" />
      <path d="M7.8 15.1v1.8" />
    {:else if kind === "pdf-merge"}
      <rect x="4.8" y="5" width="5.8" height="7.4" rx="1.1" stroke-opacity=".7" />
      <rect x="13.4" y="5" width="5.8" height="7.4" rx="1.1" stroke-opacity=".7" />
      <path d="M7.7 12.4v1.4a2 2 0 0 0 2 2H12m4.3-3.4v1.4a2 2 0 0 1-2 2H12m0 0v3.4m-1.6-1.6L12 19.4l1.6-1.6" />
    {:else if kind === "pdf-split"}
      <rect x="9" y="4.6" width="6" height="7.4" rx="1.1" class="tint" />
      <path d="M12 12v1.6m0 0-4.2 2.4m4.2-2.4 4.2 2.4" />
      <rect x="4.6" y="15.4" width="4.6" height="4" rx=".9" stroke-opacity=".75" />
      <rect x="14.8" y="15.4" width="4.6" height="4" rx=".9" stroke-opacity=".75" />
    {:else if kind === "pdf-images"}
      <rect x="4.6" y="4.8" width="7.4" height="9.4" rx="1.1" class="tint" />
      <path d="M6.4 8h3.8M6.4 10.4h2.6" stroke-width="1.01" />
      <rect x="10.6" y="10.4" width="8.8" height="8.8" rx="1.6" stroke-opacity=".85" />
      <path d="m11.4 17.8 2.6-2.8 1.8 1.8 1.2-1.2 1.8 1.8" />
      <circle cx="16.8" cy="13" r=".9" class="dot" />
    {:else if kind === "pdf-extract"}
      <rect x="5" y="5.4" width="9" height="11.6" rx="1.3" stroke-opacity=".6" />
      <rect x="10.2" y="8.6" width="8.8" height="10.6" rx="1.3" class="tint" />
      <path d="M12.6 12.4h4M12.6 15h2.6" stroke-width="1.09" />
    {:else if kind === "lock"}
      <rect x="6.2" y="10.6" width="11.6" height="8.6" rx="2" class="tint" />
      <path d="M8.8 10.6V8.4a3.2 3.2 0 0 1 6.4 0v2.2" />
      <path d="M12 13.8v2.2" stroke-width="1.48" />
    {:else if kind === "unlock"}
      <rect x="6.2" y="10.6" width="11.6" height="8.6" rx="2" class="tint" />
      <path d="M8.8 10.6V8.4a3.2 3.2 0 0 1 6.2-1.1" />
      <path d="M12 13.8v2.2" stroke-width="1.48" />
    {:else if kind === "redact"}
      <rect x="4.8" y="5.4" width="14.4" height="13.2" rx="2" stroke-opacity=".55" />
      <rect x="8.4" y="8.8" width="3.6" height="3.2" class="tint" />
      <rect x="12" y="8.8" width="3.6" height="3.2" class="tint" />
      <rect x="8.4" y="12" width="3.6" height="3.2" class="tint" />
      <rect x="12" y="12" width="3.6" height="3.2" class="tint" />
    {:else if kind === "frames"}
      <rect x="4.8" y="7.6" width="10.6" height="9.2" rx="1.6" stroke-opacity=".55" />
      <rect x="8.6" y="5.2" width="10.6" height="9.2" rx="1.6" class="tint" />
      <path d="m12.8 7.8 3 2-3 2Z" stroke-width="0.78" class="dot" />
    {:else if kind === "checksum"}
      <path d="M12 4.8 18 7v4.6c0 3.6-2.6 6.3-6 7.4-3.4-1.1-6-3.8-6-7.4V7Z" class="tint" />
      <path d="m9.3 11.9 1.9 1.9 3.6-3.8" stroke-width="1.4" />
    {:else if kind === "checklist"}
      <rect x="5" y="4.8" width="14" height="14.4" rx="2" class="tint" />
      <path d="m7.8 9 1 1 1.7-1.9M7.8 14.6l1 1 1.7-1.9M12.8 9.2h3.6M12.8 14.8h3.6" stroke-width="1.2" />
    {:else if kind === "file-info"}
      <path d="M7.5 4.8h6.2l3.8 3.8v10.1a.9.9 0 0 1-.9.9H7.5a.9.9 0 0 1-.9-.9V5.7a.9.9 0 0 1 .9-.9Z" class="tint" />
      <path d="M13.5 4.9v3.9h3.9" stroke-width="0.94" />
      <path d="M12 12.6v3.6M12 10.4v.1" stroke-width="1.5" />
    {:else if kind === "qr-scan"}
      <path d="M4.8 8V6.3a1.5 1.5 0 0 1 1.5-1.5H8M16 4.8h1.7a1.5 1.5 0 0 1 1.5 1.5V8M19.2 16v1.7a1.5 1.5 0 0 1-1.5 1.5H16M8 19.2H6.3a1.5 1.5 0 0 1-1.5-1.5V16" />
      <path d="M8.2 8.2h3v3h-3zM12.8 8.2h3v3h-3zM8.2 12.8h3v3h-3z" stroke-width="1.1" class="tint" />
      <path d="M13.2 13.2h.1M15.6 15.6h.1M15.6 13.2h.1M13.2 15.6h.1" stroke-width="1.4" />
    {:else if kind === "barcode-scan"}
      <path d="M4.8 8V6.3a1.5 1.5 0 0 1 1.5-1.5H8M16 4.8h1.7a1.5 1.5 0 0 1 1.5 1.5V8M19.2 16v1.7a1.5 1.5 0 0 1-1.5 1.5H16M8 19.2H6.3a1.5 1.5 0 0 1-1.5-1.5V16" />
      <path d="M8.2 8.4v7.2M12.2 8.4v7.2M15.8 8.4v7.2" stroke-width="1" />
      <path d="M10.2 8.4v7.2M14 8.4v7.2" stroke-width="1.6" />
    {:else if kind === "image"}
      <rect x="4.8" y="5.6" width="14.4" height="12.8" rx="2.2" class="tint" />
      <path d="m5.4 16.6 4.2-4.4 3 3 2.2-2.2 3.8 3.8" />
      <circle cx="15.2" cy="9.4" r="1.6" class="dot" />
    {:else if kind === "video"}
      <rect x="4.6" y="6.4" width="11" height="11.2" rx="2" class="tint" />
      <path d="m15.6 10.6 3.8-2.2v7.2l-3.8-2.2" />
      <path d="m8.8 9.6 3.4 2.4-3.4 2.4Z" stroke-width="0.78" class="dot" />
    {:else if kind === "trim"}
      <rect x="4.6" y="9.2" width="14.8" height="5.6" rx="1.4" stroke-opacity=".55" />
      <rect x="8.2" y="9.2" width="7.6" height="5.6" class="tint" />
      <path d="M8.2 6.4v11.2M15.8 6.4v11.2" stroke-width="1.56" />
    {:else if kind === "audio"}
      <path d="M5.4 10.6v2.8M8.4 8.2v7.6M11.4 5.6v12.8M14.4 8.8v6.4M17.4 7.4v9.2M20 10.8v2.4" stroke-width="1.56" />
    {:else if kind === "transcribe"}
      <path d="M5.2 8.6v3.8M7.8 6.6v7.8M10.4 8.2v4.6" stroke-width="1.48" />
      <path d="M13.4 8h5.4M13.4 11.2h5.4M5.4 17.4h13.4" />
    {:else if kind === "document"}
      <path d="M7.5 4.8h6.2l3.8 3.8v10.1a.9.9 0 0 1-.9.9H7.5a.9.9 0 0 1-.9-.9V5.7a.9.9 0 0 1 .9-.9Z" class="tint" />
      <path d="M13.5 4.9v3.9h3.9" stroke-width="0.94" />
      <path d="M9.2 11.2h5.6M9.2 13.8h5.6M9.2 16.4h3.2" stroke-width="1.01" />
    {:else if kind === "slides"}
      <rect x="4.6" y="5.4" width="14.8" height="10" rx="1.6" class="tint" />
      <path d="M12 15.4v3.4M9.2 18.8h5.6" />
      <path d="M8.4 12.6v-1.8M11.2 12.6V8.4M14 12.6v-2.8" stroke-width="1.25" />
    {:else if kind === "utilities"}
      <path d="M14.8 5a3.9 3.9 0 0 0-3.7 5.2l-5.6 5.6a1.7 1.7 0 0 0 2.4 2.4l5.6-5.6a3.9 3.9 0 0 0 5.2-3.7l-2.4 2.4-2.3-.6-.6-2.3Z" class="tint" />
    {:else if kind === "sheet"}
      <rect x="5" y="5.4" width="14" height="13.2" rx="1.8" class="tint" />
      <path d="M5.4 10h13.2M5.4 14.2h13.2M10.2 5.8v12.4" stroke-width="1.01" />
    {:else if kind === "text"}
      <path d="M6 7.2V5.8h12v1.4M12 5.8v12.4M9.6 18.2h4.8" stroke-width="1.56" />
    {:else if kind === "data"}
      <path d="M9.2 5.6c-1.8 0-2.4.8-2.4 2.2v1.8c0 1.2-.7 2-1.8 2.4 1.1.4 1.8 1.2 1.8 2.4v1.8c0 1.4.6 2.2 2.4 2.2M14.8 5.6c1.8 0 2.4.8 2.4 2.2v1.8c0 1.2.7 2 1.8 2.4-1.1.4-1.8 1.2-1.8 2.4v1.8c0 1.4-.6 2.2-2.4 2.2" />
      <circle cx="12" cy="12" r="1.3" class="dot" />
    {:else if kind === "archive"}
      <rect x="5.2" y="5" width="13.6" height="14" rx="2" class="tint" />
      <path d="M12 5.4v2m0 1.4v2m0 1.4v2" stroke-width="1.72" />
      <rect x="10.4" y="14.4" width="3.2" height="3.6" rx=".8" class="tint" />
    {:else if kind === "barcode"}
      <path d="M5.6 6.5v11M10 6.5v11M15.4 6.5v11M18.4 6.5v11" stroke-width="1.01" />
      <path d="M7.8 6.5v11M12.8 6.5v11" stroke-width="1.72" />
    {:else if kind === "subtitles"}
      <rect x="4.6" y="6" width="14.8" height="12" rx="2.2" />
      <path d="M7.4 14.6h3.4M13 14.6h3.6M7.4 11.8h6.2" stroke-width="1.25" />
    {:else if kind === "qr"}
      <rect x="5" y="5" width="5.6" height="5.6" rx="1" stroke-width="1.25" />
      <rect x="13.4" y="5" width="5.6" height="5.6" rx="1" stroke-width="1.25" />
      <rect x="5" y="13.4" width="5.6" height="5.6" rx="1" stroke-width="1.25" />
      <path d="M13.6 13.6h2v2h-2zM17 17h2v2h-2zM17 13.6h2M13.6 17.2v1.8" stroke-width="1.09" class="tint" />
    {:else if kind === "duplicates"}
      <rect x="5" y="5" width="9" height="9" rx="1.8" stroke-opacity=".6" />
      <rect x="10" y="10" width="9" height="9" rx="1.8" class="tint" />
      <path d="M12.6 13.6h3.8M12.6 15.8h3.8" stroke-width="1.09" />
    {:else if kind === "compare"}
      <rect x="3.6" y="5" width="7.4" height="14" rx="1.8" stroke-opacity=".6" />
      <rect x="13" y="5" width="7.4" height="14" rx="1.8" />
      <path d="M5.8 9.4h3M5.8 12.2h3M15.2 9.4h3M15.2 12.2h3M15.2 15h1.6" />
    {:else if kind === "rename"}
      <rect x="4.8" y="8.4" width="14.4" height="7.2" rx="1.8" stroke-opacity=".6" />
      <path d="M7.6 12h4" stroke-width="1.56" />
      <path d="M15 6.2v11.6M13.6 6.2h2.8M13.6 17.8h2.8" />
    {:else if kind === "workflow"}
      <circle cx="7" cy="7.4" r="2.2" class="tint" />
      <circle cx="17" cy="12" r="2.2" class="tint" />
      <circle cx="7" cy="16.6" r="2.2" class="tint" />
      <path d="M9.2 7.4h1.6a2 2 0 0 1 2 2v.6a2 2 0 0 0 2 2M9.2 16.6h1.6a2 2 0 0 0 2-2V14a2 2 0 0 1 2-2" stroke-opacity=".8" />
    {:else if kind === "background"}
      <path d="M5 5h3.5v3.5H5zM12 5h3.5v3.5H12zM8.5 8.5H12V12H8.5zM15.5 8.5H19V12h-3.5zM5 12h3.5v3.5H5z" class="tint" />
      <circle cx="12" cy="10" r="2.6" class="tint" />
      <path d="M7.4 19a4.6 4.6 0 0 1 9.2 0Z" class="tint" />
    {:else if kind === "ocr"}
      <path d="M5 8.4V6.6A1.6 1.6 0 0 1 6.6 5h1.8M15.6 5h1.8A1.6 1.6 0 0 1 19 6.6v1.8M19 15.6v1.8a1.6 1.6 0 0 1-1.6 1.6h-1.8M8.4 19H6.6A1.6 1.6 0 0 1 5 17.4v-1.8" />
      <path d="M8.6 9.6h6.8M8.6 12h6.8M8.6 14.4h4.2" stroke-width="1.17" />
    {:else if kind === "preview"}
      <path d="M4.4 12s2.8-5.2 7.6-5.2 7.6 5.2 7.6 5.2-2.8 5.2-7.6 5.2S4.4 12 4.4 12Z" class="tint" />
      <circle cx="12" cy="12" r="2.6" class="tint" />
    {:else if kind === "batch"}
      <rect x="8" y="4.8" width="11" height="8.4" rx="1.6" stroke-opacity=".5" />
      <rect x="6.5" y="7.6" width="11" height="8.4" rx="1.6" stroke-opacity=".75" />
      <rect x="5" y="10.4" width="11" height="8.4" rx="1.6" class="tint" />
    {:else if kind === "folder"}
      <path d="M4.8 7.4a1.6 1.6 0 0 1 1.6-1.6h3.4l1.8 2h6a1.6 1.6 0 0 1 1.6 1.6v7.8a1.6 1.6 0 0 1-1.6 1.6H6.4a1.6 1.6 0 0 1-1.6-1.6Z" class="tint" />
      <path d="M9.4 13.2h5.2" stroke-width="1.17" />
    {:else if kind === "keyboard"}
      <rect x="4.4" y="7" width="15.2" height="10" rx="2" class="tint" />
      <path d="M7.4 10h.2M10.4 10h.2M13.4 10h.2M16.4 10h.2M7.4 12.6h.2M16.4 12.6h.2M10 14.4h4" stroke-width="1.4" />
    {:else if kind === "menubar"}
      <rect x="4.6" y="5.4" width="14.8" height="13.2" rx="2" stroke-opacity=".55" />
      <path d="M4.8 8.8h14.4" />
      <rect x="11.6" y="10.6" width="6.4" height="6" rx="1.2" class="tint" />
    {:else if kind === "drop"}
      <rect x="4.8" y="11" width="14.4" height="8" rx="2" stroke-opacity=".6" stroke-dasharray="2 2" />
      <path d="M12 4.6v8.6m-3.2-3.2 3.2 3.2 3.2-3.2" stroke-width="1.48" />
    {:else if kind === "studio"}
      <rect x="4.4" y="5.6" width="15.2" height="12.8" rx="2" class="tint" />
      <path d="M4.8 9h14.4M9 9.2v8.8" stroke-width="1.01" />
      <circle cx="6.6" cy="7.3" r=".6" class="dot" />
    {:else}
      <path d="M7 9.5h9l-2.5-2.5M17 14.5H8l2.5 2.5" />
    {/if}
  </g>
</svg>

<style>
  .op-icon { display: block; flex: none; }
  .tint { fill: color-mix(in srgb, currentColor 18%, transparent); }
  .dot { fill: currentColor; stroke: none; }
</style>
