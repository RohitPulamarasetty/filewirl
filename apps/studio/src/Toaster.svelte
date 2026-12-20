<script lang="ts">
  import { toasts, dismiss, lifetime, type Toast } from "./toast.svelte";

  // The stack starts just under the application's own top bar, so it is never hidden by the title
  // bar or header, in the browser or in the desktop window.
  let top = $state(64);
  let hovered = $state(false);
  const timers = new Map<number, ReturnType<typeof setTimeout>>();

  function measure() {
    const bar = document.querySelector<HTMLElement>("main .topbar");
    top = Math.max(0, Math.round(bar ? bar.getBoundingClientRect().bottom : 0)) + 12;
  }

  $effect(() => {
    measure();
    const bar = document.querySelector("main .topbar");
    const observer = bar ? new ResizeObserver(measure) : null;
    if (bar) observer?.observe(bar);
    addEventListener("resize", measure);
    return () => {
      observer?.disconnect();
      removeEventListener("resize", measure);
    };
  });

  // Self-closing toasts wait while the pointer or focus is on the stack, so nobody loses one mid-read.
  $effect(() => {
    const live = new Set(toasts.items.map((t) => t.id));
    for (const [id, timer] of timers) if (!live.has(id) || hovered) { clearTimeout(timer); timers.delete(id); }
    if (hovered) return;
    for (const t of toasts.items) {
      const ms = lifetime(t);
      if (ms && !timers.has(t.id)) timers.set(t.id, setTimeout(() => { timers.delete(t.id); dismiss(t.id); }, ms));
    }
  });

  function onkeydown(event: KeyboardEvent, t: Toast) {
    if (event.key === "Escape") { event.stopPropagation(); dismiss(t.id); }
  }
  const icons: Record<string, string> = {
    success: "M5 10.5l3.2 3.2L15 6.8",
    info: "M10 9v5M10 6.2v.1",
    warning: "M10 5.5v5.2M10 13.8v.1",
    error: "M6.5 6.5l7 7M13.5 6.5l-7 7",
  };
</script>

<div
  class="toaster"
  style:top="{top}px"
  role="region"
  aria-label="Notifications"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
  onfocusin={() => (hovered = true)}
  onfocusout={() => (hovered = false)}
>
  {#each toasts.items as t (t.id)}
    <div class="toast {t.kind}" role={t.kind === "error" ? "alert" : "status"} tabindex="-1" onkeydown={(e) => onkeydown(e, t)}>
      <svg class="toast-icon" viewBox="0 0 20 20" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="10" cy="10" r="8" />
        <path d={icons[t.kind]} />
      </svg>
      <div class="toast-text">
        <strong>{t.title}</strong>
        {#if t.body}<span>{t.body}</span>{/if}
      </div>
      <button type="button" class="toast-close" aria-label={`Dismiss: ${t.title}`} onclick={() => dismiss(t.id)}>
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" /></svg>
      </button>
    </div>
  {/each}
</div>

<style>
  .toaster {
    position: fixed;
    right: max(16px, env(safe-area-inset-right));
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: min(380px, calc(100vw - 32px));
    max-height: calc(100dvh - 90px);
    overflow: hidden auto;
    pointer-events: none;
  }
  .toast {
    --tone: var(--accent);
    pointer-events: auto;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: start;
    gap: 10px;
    padding: 12px 10px 12px 14px;
    border: 1px solid var(--hairline, var(--line));
    border-left: 3px solid var(--tone);
    border-radius: 10px;
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 10px 30px -12px rgb(0 0 0 / .35), 0 1px 2px rgb(0 0 0 / .12);
    animation: toast-in .16s ease-out;
  }
  .toast.success { --tone: var(--success, #0f9f6e); }
  .toast.warning { --tone: var(--warning, #b7791f); }
  .toast.error { --tone: var(--danger, #c0392b); }
  .toast-icon { color: var(--tone); margin-top: 1px; }
  .toast-text { display: grid; gap: 2px; min-width: 0; font-size: 13px; line-height: 1.4; }
  .toast-text strong { font-weight: 650; }
  .toast-text span { color: var(--muted); overflow-wrap: anywhere; }
  .toast-close { display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: 6px; background: none; color: var(--muted); cursor: pointer; }
  .toast-close:hover { background: var(--hover, rgb(0 0 0 / .06)); color: var(--ink); }
  .toast-close:focus-visible, .toast:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  @keyframes toast-in { from { opacity: 0; transform: translateY(-6px); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .toast { animation: none; } }
  @media (max-width: 480px) { .toaster { left: 16px; width: auto; } }
</style>
