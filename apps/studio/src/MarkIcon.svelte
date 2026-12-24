<!-- Small line icons: what can be put on a page, and undo, redo and turn. -->
<script lang="ts">
  let { kind, size = 18 }: { kind: string; size?: number } = $props();
  const paths: Record<string, string> = {
    undo: "M8 5 4 9l4 4M4 9h10a5 5 0 0 1 0 10h-3",
    redo: "m16 5 4 4-4 4M20 9H10a5 5 0 0 0 0 10h3",
    "turn-left": "M4.500 4.500v5h5M4.800 9.500A8 8 0 1 1 4 13",
    "turn-right": "M19.500 4.500v5h-5M19.200 9.500A8 8 0 1 0 20 13",
    signature: "M3 17c3-1 4-9 6-9s-1 8 1 8 2-5 4-5 0 5 2 5 2-2 5-2M3 21h18",
    initials: "M4 18 8 6l4 12M5.5 14h5M15 6v12h5",
    date: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4",
    text: "M5 6V4h14v2M12 4v16M9 20h6",
    image: "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.5 9.5h.01",
    highlight: "m9 14 7-10 4 3-7 10-4 1zM4 21h16",
    underline: "M7 4v7a5 5 0 0 0 10 0V4M5 20h14",
    strikeout: "M4 12h16M16 7c-1-3-8-3-8 1 0 2 2 3 4 4 2 0 4 2 4 4 0 4-7 4-8 1",
    ink: "M4 20c4 0 3-6 7-6s2 4 5 4 4-3 4-3M14 4l4 4-6 6-4 1 1-5z",
    line: "M5 19 19 5",
    arrow: "M5 19 19 5M10 5h9v9",
    rectangle: "M4 6h16v12H4z",
    ellipse: "M12 6c5 0 9 2.700 9 6s-4 6-9 6-9-2.700-9-6 4-6 9-6z",
    note: "M5 4h14v11l-5 5H5zM14 20v-5h5M8.500 9h7M8.500 12.500h4",
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={paths[kind] ?? ""} /></svg>
