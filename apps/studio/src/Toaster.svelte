<script lang="ts">
  import { toasts, dismiss, lifetime, type Toast } from "./toast.svelte";
  import { fly, fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  const calm = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  const ms = (n: number) => (calm ? 0 : n);

  // The stack starts just under the application's own top bar, so it is never hidden by the title
  // bar or header, in the browser or in the desktop window.
  let top = $state(64);
  // Whether the pointer or the focus is on a message. Neither trusts a "leave" event or :hover alone:
  // when the message under the pointer goes away, WebKit sends no event and keeps the old :hover.
  let over = $state(false);
  let focused = $state(false);
  const hovered = $derived(over || focused);
  let point = { x: -1, y: -1 };
  let stack = $state<HTMLElement>();
  // Each timer belongs to one message. A "Working" that reuses the slot of an earlier "Done"
  // must not be closed by the timer that message left behind.
  const timers = new Map<number, { toast: Toast; timer: ReturnType<typeof setTimeout> }>();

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
    const live = new Map(toasts.items.map((t) => [t.id, t]));
    for (const [id, { toast, timer }] of timers) if (live.get(id) !== toast || hovered) { clearTimeout(timer); timers.delete(id); }
    if (hovered) return;
    for (const t of toasts.items) {
      const ms = lifetime(t);
      if (ms && !timers.has(t.id)) timers.set(t.id, { toast: t, timer: setTimeout(() => { timers.delete(t.id); dismiss(t.id); }, ms) });
    }
  });

  function pointer(event: MouseEvent) {
    point = { x: event.clientX, y: event.clientY };
    over = !!stack?.contains(event.target as Node);
  }
  /** Looks again once a card is gone, so the rest are not paused for good. */
  function gone() {
    focused = !!stack?.contains(document.activeElement);
    over = over && !!stack?.contains(document.elementFromPoint(point.x, point.y));
  }

  function onkeydown(event: KeyboardEvent, t: Toast) {
    if (event.key === "Escape") { event.stopPropagation(); dismiss(t.id); }
  }
  const icons: Record<string, string> = {
    success: "M6 10.4l2.6 2.6L14 7.4",
    info: "M10 9.2v4.4M10 6.4v.1",
    warning: "M10 6v4.8M10 13.6v.1",
    error: "M7 7l6 6M13 7l-6 6",
    partial: "M6 10.4l2.4 2.4 4.2-5M10 3.5v1",
    processing: "",
  };
  const live = (t: Toast) => (t.kind === "error" ? "alert" : "status");
</script>

<svelte:window onpointermove={pointer} />
<div
  bind:this={stack}
  class="toaster"
  style:--top="{top}px"
  role="region"
  aria-label="Notifications"
  onmouseenter={pointer}
  onmouseleave={() => (over = false)}
  onfocusin={() => (focused = true)}
  onfocusout={() => (focused = false)}
>
  {#each toasts.items as t (t.id)}
    <div class="toast {t.kind}" role={live(t)} tabindex="-1" onkeydown={(e) => onkeydown(e, t)} in:fly={{ x: 28, duration: ms(260), opacity: 0 }} out:fade={{ duration: ms(150) }} onoutroend={() => requestAnimationFrame(gone)} animate:flip={{ duration: ms(240) }}>
      <span class="toast-icon" aria-hidden="true">
        {#if t.kind === "processing"}<i class="toast-spin"></i>
        {:else}<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d={icons[t.kind]} /></svg>{/if}
      </span>
      <div class="toast-text">
        <strong>{t.title}</strong>
        {#if t.body}<span>{t.body}</span>{/if}
        {#if t.progress && t.progress.max > 0}
          <span class="toast-progress"><progress value={t.progress.value} max={t.progress.max} aria-label={t.title}></progress><em>{t.progress.value} of {t.progress.max}</em></span>
        {:else if t.kind === "processing"}<span class="toast-progress indeterminate" aria-hidden="true"><i></i></span>{/if}
        {#if t.actions?.length}
          <span class="toast-actions">{#each t.actions as action}<button type="button" onclick={() => { dismiss(t.id); action.run(); }}>{action.label}</button>{/each}</span>
        {/if}
      </div>
      <button type="button" class="toast-close" aria-label={`Dismiss: ${t.title}`} onclick={() => dismiss(t.id)}>
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" /></svg>
      </button>
    </div>
  {/each}
</div>
