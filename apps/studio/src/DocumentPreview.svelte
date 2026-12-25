<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { watchSize } from "./watchSize";
  import { invoke } from "@tauri-apps/api/core";
  import { explain } from "./errors";
  import type { Deck, Slide } from "./slides";
  import { validateOfficePackage } from "./officePackage";
  import type { PreviewPage } from "./pageCrop";

  /**
   * What a document looks like, drawn on this computer: PDF pages as they are,
   * Word and PowerPoint laid out here, other documents as the PDF they become.
   */
  let { id, name, format, password = "", overlay, onpages }: {
    id: string; name: string; format: string; password?: string;
    /** Drawn over each page. */
    overlay?: Snippet<[PreviewPage]>;
    /** The pages drawn so far. */
    onpages?: (pages: PreviewPage[]) => void;
  } = $props();

  type Page = PreviewPage;
  const kind = $derived(
    format === "docx" || format === "docm" ? "word" : format === "pptx" || format === "pptm" ? "slides" : "pages",
  );

  let pages = $state<Page[]>([]);
  let total = $state(0);
  let deck = $state<Deck | null>(null);
  let loading = $state(true);
  let problem = $state("");
  let word = $state<HTMLDivElement | null>(null);
  let region = $state<HTMLDivElement | null>(null);
  /** The slide on show, or the page nearest the top, from 0. */
  let at = $state(0);
  let zoom = $state(1);
  const count = $derived(kind === "slides" ? (deck?.slides.length ?? 0) : kind === "pages" ? total : 0);
  let ticket = 0;

  const message = (e: unknown) => (e instanceof Error ? e.message : explain(e));

  async function morePages(mine: number, from: number, secret: string) {
    loading = true;
    try {
      const r = await invoke<{ pages: Omit<Page, "points">[]; total: number; points?: [number, number][] }>("document_pages", { id, from, maxEdge: 900, password: secret || null });
      if (mine !== ticket) return;
      total = r.total;
      const read = r.pages.map((p, i) => ({ ...p, points: r.points?.[i] ?? ([p.width, p.height] as [number, number]) }));
      pages = from === 1 ? read : [...pages, ...read];
      onpages?.(pages);
      problem = "";
    } catch (e) {
      if (mine !== ticket) return;
      // Only two files are drawn at once; wait for a turn.
      if (String(e).includes("still drawing")) {
        setTimeout(() => mine === ticket && void morePages(mine, from, secret), 400);
        return;
      }
      problem = message(e);
    }
    loading = false;
  }

  async function layOut(mine: number, target: HTMLDivElement | null) {
    try {
      const bytes = await invoke<ArrayBuffer>("preview_bytes", { id });
      if (mine !== ticket) return;
      await validateOfficePackage(bytes, format);
      if (target) {
        const { renderAsync } = await import("docx-preview");
        const sheet = document.createElement("div");
        // Embedded HTML chunks would render as frames; they stay out.
        await renderAsync(bytes, sheet, undefined, { inWrapper: true, breakPages: true, useBase64URL: true, renderAltChunks: false });
        if (mine !== ticket) return;
        for (const link of sheet.querySelectorAll("a[href]")) link.removeAttribute("href");
        // Word's bullets are glyphs of its Symbol fonts, which show as boxes here.
        for (const style of sheet.querySelectorAll("style"))
          style.textContent = (style.textContent ?? "").replace(/[\uf000-\uf0ff]|\\f0[0-9a-f]{2} ?/gi, "•");
        target.replaceChildren(...sheet.childNodes);
        fit(target);
      } else {
        const { readSlides } = await import("./slides");
        const read = await readSlides(bytes);
        if (mine === ticket) deck = read;
      }
    } catch (e) {
      if (mine === ticket) problem = e instanceof Error && e.message.startsWith("This ") ? e.message : `The preview of ${name} could not be drawn. ${message(e)}`;
    } finally {
      if (mine === ticket) loading = false;
    }
  }

  let seeking = false;
  /** Shows a slide, or scrolls to a page, reading the ones before it first. */
  async function show(n: number) {
    const target = Math.max(0, Math.min(count - 1, n));
    at = target;
    if (kind === "slides") {
      await tick();
      region?.querySelector(`[data-thumb="${target}"]`)?.scrollIntoView({ block: "nearest" });
      return;
    }
    const mine = ticket;
    seeking = true;
    while (mine === ticket && pages.length <= target && !problem) {
      const had = pages.length;
      if (!loading) await morePages(mine, had + 1, password);
      else await new Promise((r) => setTimeout(r, 100));
    }
    await tick();
    const sheet = region?.querySelector<HTMLElement>(`[data-page="${target + 1}"]`);
    if (sheet && region) region.scrollTop += sheet.getBoundingClientRect().top - region.getBoundingClientRect().top - 12;
    at = target;
    const rest = region?.scrollTop;
    // Our own scroll isn't the person's; anything they did meanwhile is.
    setTimeout(() => { seeking = false; if (mine === ticket && region?.scrollTop !== rest) scrolled(); }, 120);
  }
  function scrolled() {
    if (kind !== "pages" || seeking || !region) return;
    const top = region.getBoundingClientRect().top + 60;
    const sheets = [...region.querySelectorAll<HTMLElement>("[data-page]")];
    const nearest = sheets.findIndex((s) => s.getBoundingClientRect().bottom > top);
    if (nearest >= 0) at = nearest;
  }
  /** The next pages are read as the end comes near. */
  function nearEnd(node: HTMLElement) {
    const watch = new IntersectionObserver((seen) => { if (seen.some((s) => s.isIntersecting) && !loading) void morePages(ticket, pages.length + 1, password); }, { root: region, rootMargin: "600px" });
    watch.observe(node);
    return { destroy: () => watch.disconnect() };
  }
  function keys(e: KeyboardEvent) {
    if (kind !== "slides" || (e.target as HTMLElement).tagName === "INPUT") return;
    const by = { ArrowRight: 1, ArrowDown: 1, PageDown: 1, " ": 1, ArrowLeft: -1, ArrowUp: -1, PageUp: -1 }[e.key];
    if (!by && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    void show(e.key === "Home" ? 0 : e.key === "End" ? count - 1 : at + by!);
  }

  /** Shrinks Word's fixed-width pages to the space there is. */
  function fit(target: HTMLDivElement) {
    const sheet = target.querySelector<HTMLElement>("section.docx");
    const wrapper = target.querySelector<HTMLElement>(".docx-wrapper");
    if (!sheet || !wrapper || !target.clientWidth) return;
    wrapper.style.zoom = "1";
    wrapper.style.zoom = String(Math.min(1, (target.clientWidth - 24) / sheet.offsetWidth));
  }

  $effect(() => {
    const wanted = [id, kind, password] as const;
    const target = kind === "word" ? word : null;
    if (wanted[1] === "word" && !target) return;
    const mine = ++ticket;
    pages = [];
    total = 0;
    deck = null;
    problem = "";
    loading = true;
    at = 0;
    target?.replaceChildren();
    // A password is typed a letter at a time.
    const timer = setTimeout(() => {
      if (wanted[1] === "pages") void morePages(mine, 1, wanted[2]);
      else void layOut(mine, target);
    }, wanted[2] ? 400 : 0);
    const stop = target && watchSize(target, () => fit(target));
    return () => {
      clearTimeout(timer);
      stop?.();
    };
  });
</script>

{#snippet art(slide: Slide)}
  {#if slide.picture}<img class="backdrop" src={slide.picture} alt="" />{/if}
  {#each slide.items as item}
    <div class="item {item.kind}" style:left="{item.x * 100}%" style:top="{item.y * 100}%" style:width="{item.w * 100}%" style:height="{item.h * 100}%"
      style:background={item.kind === "text" ? item.fill : undefined} style:justify-content={item.kind === "text" ? item.anchor : undefined}>
      {#if item.kind === "picture"}
        <img src={item.src} alt="" />
      {:else if item.kind === "placeholder"}
        <span>{item.label}</span>
      {:else if item.kind === "table"}
        <table style:font-size="{item.size * 100}cqw" style:color={item.color}>
          <tbody>{#each item.rows as row}<tr>{#each row as cell}<td>{cell}</td>{/each}</tr>{/each}</tbody>
        </table>
      {:else}
        {#each item.paragraphs as p}
          <p style:text-align={p.align} style:padding-left="{p.level * 2.5}cqw" style:font-size="{(p.runs[0]?.size ?? 0.012) * 100}cqw">{#if p.bullet && p.runs.some((r) => r.text.trim())}<span style:color={p.runs[0].color}>{"• "}</span>{/if}{#each p.runs as run}<span style:font-size="{run.size * 100}cqw" style:font-weight={run.bold ? 700 : 400} style:font-style={run.italic ? "italic" : "normal"} style:color={run.color}>{run.text}</span>{/each}{#if !p.runs.length}&nbsp;{/if}</p>
        {/each}
      {/if}
    </div>
  {/each}
{/snippet}

{#if count > 1}
  <div class="pager-row">
  <div class="pager" role="group" aria-label={kind === "slides" ? "Slides" : "Pages"}>
    <button type="button" onclick={() => show(at - 1)} disabled={at <= 0} aria-label={kind === "slides" ? "Previous slide" : "Previous page"}>‹</button>
    <label><span class="page-word">{kind === "slides" ? "Slide" : "Page"}</span><input type="number" min="1" max={count} value={at + 1} onchange={(e) => { const n = Math.round(e.currentTarget.valueAsNumber); void show(Number.isFinite(n) ? n - 1 : at).then(() => (e.target as HTMLInputElement).value = String(at + 1)); }} /></label>
    <span>of {kind === "slides" ? deck?.total : total}</span>
    <button type="button" onclick={() => show(at + 1)} disabled={at >= count - 1} aria-label={kind === "slides" ? "Next slide" : "Next page"}>›</button>
    {#if kind === "pages" && !overlay}
      <span class="gap"></span>
      <button type="button" onclick={() => (zoom = Math.max(0.5, zoom - 0.25))} disabled={zoom <= 0.5} aria-label="Zoom out">−</button>
      <button type="button" class="wide" onclick={() => (zoom = 1)} aria-label="Fit the page to the width">{Math.round(zoom * 100)}%</button>
      <button type="button" onclick={() => (zoom = Math.min(3, zoom + 0.25))} disabled={zoom >= 3} aria-label="Zoom in">+</button>
    {/if}
  </div>
  </div>
{/if}
<!-- A scrollable preview must be reachable by keyboard. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="document-preview" class:deck={kind === "slides" && !!deck} role="region" aria-label={`Preview of ${name}`} tabindex="0" bind:this={region} onscroll={scrolled} onkeydown={keys}>
  {#if kind === "word"}
    <div class="word" bind:this={word}></div>
  {:else if kind === "slides" && deck}
    <ol class="thumbs">
      {#each deck.slides as slide, i}
        <li><button type="button" data-thumb={i} aria-label={`Show slide ${i + 1}`} aria-current={i === at ? "true" : undefined} onclick={() => show(i)}>
          <span class="slide" style:aspect-ratio={deck.ratio} style:background={slide.background} aria-hidden="true">{@render art(slide)}</span>{i + 1}{slide.hidden ? " · hidden" : ""}
        </button></li>
      {/each}
    </ol>
    {@const slide = deck.slides[at]}
    <div class="show">
      {#if slide}
        <div class="slide" style:aspect-ratio={deck.ratio} style:background={slide.background} role="group" aria-label={`Slide ${at + 1}`}>{@render art(slide)}</div>
        {#if slide.notes}<div class="notes"><strong>Speaker notes</strong><p>{slide.notes}</p></div>{/if}
      {/if}
    </div>
  {:else}
    {#each pages as p (p.page)}
      <div class="sheet" class:framed={!!overlay} class:zoomed={zoom !== 1} data-page={p.page} style:--zoom={zoom}><img class="page" draggable="false" src={p.picture} width={p.width} height={p.height} alt={`Page ${p.page}`} />{@render overlay?.(p)}</div>
      <span class="number">Page {p.page} of {total}</span>
    {/each}
    {#if !loading && pages.length && pages[pages.length - 1].page < total}
      <span class="more" use:nearEnd></span>
    {/if}
  {/if}
  {#if loading}<p class="help" role="status">Drawing the preview…</p>{/if}
  {#if problem}<div class="doc-problem" role="status"><svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 3h7l5 5v13H7z"/><path d="M14 3v5h5M10 14h6M10 17h4"/></svg><p>{problem}</p><small>The file is still processed normally.</small></div>{/if}
</div>
{#if !problem && (kind !== "pages" || format !== "pdf")}
  <p class="help">An approximate preview. Fonts and some effects can differ from the original app.</p>
{/if}

<style>
  .document-preview { max-height: min(70vh, 760px); overflow: auto; margin: 8px 0; padding: 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .sheet { position: relative; flex: none; max-width: 100%; line-height: 0; }
  /* A page being cropped fits whole, so every edge can be reached. */
  .framed { user-select: none; }
  .framed .page { width: auto; max-height: min(58vh, 620px); }
  .zoomed { max-width: none; width: calc(100% * var(--zoom)); }
  .zoomed .page { width: 100%; max-width: none; }
  .document-preview:has(.zoomed) { align-items: flex-start; }
  .more { height: 1px; }
  .page { max-width: 100%; height: auto; background: #fff; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); }
  .number { font-size: 11px; color: var(--muted); margin-bottom: 8px; }
  .word { width: 100%; color: #000; text-align: left; }
  .word :global(.docx-wrapper) { background: transparent; padding: 0; }
  .word :global(.docx-wrapper > section.docx) { margin-bottom: 16px; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); }
  .slide { position: relative; width: 100%; max-width: 720px; flex: none; overflow: hidden; container-type: inline-size; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); text-align: left; }
  .pager { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; font-size: var(--t-sm, 13px); color: var(--fw-muted); font-variant-numeric: tabular-nums; }
  .pager .gap { width: 12px; }
  .pager button { min-width: 32px; height: 32px; padding: 0 6px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font: inherit; font-size: 17px; cursor: pointer; }
  .pager button.wide { min-width: 52px; font-size: var(--t-xs, 12px); font-weight: 600; }
  .pager button:hover:not(:disabled) { background: var(--hover); }
  .pager button:disabled { opacity: .4; cursor: default; }
  .pager label { display: inline-flex; align-items: center; gap: 6px; }
  .pager label .page-word { color: inherit; font: inherit; }
  .pager input { width: 54px; height: 30px; padding: 0 6px; box-sizing: border-box; border: 1px solid var(--card-border, var(--hairline)); border-radius: var(--r-sm, 8px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; text-align: center; }
  /* A narrow panel keeps the page and zoom controls on one line. */
  .pager-row { container-type: inline-size; }
  @container (max-width: 350px) {
    .pager { gap: 1px; }
    .pager .page-word { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    .pager .gap { flex: 1; width: auto; }
    .pager button { min-width: 28px; }
    .pager button.wide { min-width: 44px; }
    .pager input { width: 42px; }
    .pager label { margin-right: 4px; }
  }
  .deck { display: grid; grid-template-columns: 132px minmax(0, 1fr); align-items: start; gap: 14px; overflow: hidden; }
  .thumbs { display: grid; gap: 10px; align-content: start; height: 100%; max-height: 100%; min-height: 0; overflow-y: auto; padding: 3px 6px 3px 3px; margin: 0; list-style: none; box-sizing: border-box; }
  .thumbs button { display: grid; gap: 4px; width: 100%; padding: 0; border: 0; background: none; color: var(--fw-muted); font: inherit; font-size: var(--t-xs, 12px); text-align: center; cursor: pointer; }
  .thumbs .slide { border-radius: 4px; box-shadow: 0 0 0 1px var(--hairline); pointer-events: none; }
  .thumbs button:hover .slide { box-shadow: 0 0 0 2px color-mix(in srgb, var(--fw-accent) 45%, transparent); }
  .thumbs button[aria-current] { color: var(--fw-accent); font-weight: 650; }
  .thumbs button[aria-current] .slide { box-shadow: 0 0 0 2px var(--fw-accent); }
  .show { display: grid; justify-items: center; align-content: start; gap: 10px; height: 100%; min-height: 0; overflow-y: auto; padding: 3px; box-sizing: border-box; }
  .show > .slide { max-width: 960px; }
  .notes { width: 100%; max-width: 960px; box-sizing: border-box; padding: 10px 14px; border-radius: var(--r-md, 10px); background: var(--fw-panel); box-shadow: inset 0 0 0 1px var(--hairline); font-size: var(--t-sm, 13px); text-align: left; }
  .notes strong { display: block; margin-bottom: 4px; font-size: var(--t-xs, 12px); color: var(--fw-muted); }
  .notes p { margin: 0; white-space: pre-wrap; }
  @container (max-width: 520px) { .deck { grid-template-columns: 1fr; } }
  @media (max-width: 700px) { .deck { grid-template-columns: minmax(0, 1fr); } .thumbs { display: flex; height: auto; overflow: auto hidden; } .thumbs li { flex: 0 0 110px; } }
  .backdrop { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .item { position: absolute; display: flex; flex-direction: column; overflow: hidden; }
  .item.text { padding: 0.5cqw 1cqw; }
  .item p { margin: 0; line-height: 1.15; white-space: pre-wrap; overflow-wrap: break-word; }
  .item img { width: 100%; height: 100%; object-fit: contain; }
  .item.placeholder { align-items: center; justify-content: center; border: 1px dashed #999; color: #666; font-size: 1.6cqw; }
  .item table { width: 100%; border-collapse: collapse; }
  .item td { border: 1px solid #999; padding: 0.3cqw 0.6cqw; white-space: pre-wrap; }
</style>
