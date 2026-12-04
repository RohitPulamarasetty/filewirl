<script lang="ts">let {kind}=$props<{kind:string}>();</script>
<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
{#if kind==="compress"}<path d="m3 3 6 6M3 9h6V3m12 18-6-6m6 0h-6v6"/>
{:else if kind==="resize"}<path d="M4 9V4h5m11 11v5h-5M4 4l6 6m10 10-6-6"/><rect x="8" y="8" width="8" height="8" rx="1"/>
{:else if kind==="crop"}<path d="M6 2v16h16M2 6h16v16M10 2v4M2 10h4"/>
{:else if kind==="rotate"}<path d="M4 8a8 8 0 1 1-1 7M4 3v5h5"/>
{:else if kind==="adjust"}<path d="M3 6h18M3 12h18M3 18h18"/><circle cx="8" cy="6" r="2" fill="var(--paper)"/><circle cx="16" cy="12" r="2" fill="var(--paper)"/><circle cx="10" cy="18" r="2" fill="var(--paper)"/>
{:else if kind==="watermark"}<path d="M4 20h16M7 16h10l-1-4h-2V5a2 2 0 0 0-4 0v7H8Z"/>
{:else if kind==="canvas"}<rect x="3" y="3" width="18" height="18" rx="2"/><rect x="7" y="7" width="10" height="10" rx="1"/>
{:else if kind==="metadata"}<path d="m12 3 8 3v6c0 5-8 9-8 9s-8-4-8-9V6Z"/><path d="m8 12 3 3 5-6"/>
{:else if kind==="palette"}<path d="M12 3a9 9 0 1 0 0 18h1a2 2 0 0 0 1-4c-1-1 0-3 2-3h3c4-4-2-11-7-11Z"/><circle cx="8" cy="8" r=".8"/><circle cx="13" cy="7" r=".8"/><circle cx="17" cy="10" r=".8"/><circle cx="6" cy="13" r=".8"/>
{:else if kind==="pdf"}<path d="M6 2h8l5 5v15H6ZM14 2v6h5"/><path d="M9 17h7m-7-4h4"/>
{:else if kind==="icons"}<rect x="3" y="3" width="12" height="12" rx="3"/><rect x="12" y="12" width="9" height="9" rx="2"/>
{:else if kind==="frames"}<rect x="3" y="6" width="14" height="15" rx="2"/><path d="M7 3h14v14M8 10l5 4-5 4Z"/>
{:else if kind==="checksum"}<path d="m9 3-3 18M18 3l-3 18M3 8h18M2 16h18"/>
{:else}<path d="M4 8h14l-3-3m5 11H6l3 3"/><path d="M3 3v18M21 3v18"/>{/if}
</svg>
