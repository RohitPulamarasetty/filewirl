<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { watchSize } from "./watchSize";
  import { invoke } from "@tauri-apps/api/core";
  import { explain } from "./errors";
  import type { Deck, Slide } from "./slides";
  import { validateOfficePackage } from "./officePackage";
  import PageViewer, { type ViewPage } from "./PageViewer.svelte";
  import { pageStore } from "./pagePictures";

  /**
   * What a document looks like, drawn on this computer: PDF pages as they are,
   * Word and PowerPoint laid out here, other documents as the PDF they become.
   */
  let { id, name, format, password = "", overlay, onlayout, before }: {
    id: string; name: string; format: string; password?: string;
    /** Drawn over each page. */
    overlay?: Snippet<[[number, number]]>;
    /** Width and height in points of every page. */
    onlayout?: (sizes: [number, number][]) => void;
    /** The same pages before the change, compared when there are as many. */
    before?: { id: string; page: number }[];
  } = $props();

  const kind = $derived(
    format === "docx" || format === "docm" ? "word" : format === "pptx" || format === "pptm" ? "slides" : "pages",
  );

  let pages = $state.raw<ViewPage[]>([]);
  let deck = $state<Deck | null>(null);
  let loading = $state(true);
  let problem = $state("");
  let word = $state<HTMLDivElement | null>(null);
  let region = $state<HTMLDivElement | null>(null);
  /** The slide on show, from 0. */
  let at = $state(0);
  let attempt = $state(0);
  const count = $derived(kind === "slides" ? (deck?.slides.length ?? 0) : 0);
  let ticket = 0;

  const message = (e: unknown) => (e instanceof Error ? e.message : explain(e));

  /** Every page's size comes first, so the whole scroll is in place at once. */
  async function readLayout(mine: number, secret: string) {
    loading = true;
    onlayout?.([]);
    while (mine === ticket) {
      try {
        const sizes = await invoke<[number, number][]>("document_layout", { id, password: secret || null });
        if (mine !== ticket) return;
        pageStore.forget(id);
        pages = sizes.map(([width, height], i) => ({ id, page: i + 1, width, height, before: before?.length === sizes.length ? before[i] : undefined }));
        onlayout?.(sizes);
      } catch (e) {
        if (mine !== ticket) return;
        // Only two files are drawn at once; wait for a turn.
        if (String(e).includes("still drawing")) {
          await new Promise((r) => setTimeout(r, 200));
          continue;
        }
        problem = message(e);
      }
      loading = false;
      return;
    }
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

  /** Shows a slide. */
  async function show(n: number) {
    at = Math.max(0, Math.min(count - 1, n));
    await tick();
    region?.querySelector(`[data-thumb="${at}"]`)?.scrollIntoView({ block: "nearest" });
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
    const wanted = [id, kind, password, attempt] as const;
    const target = kind === "word" ? word : null;
    if (wanted[1] === "word" && !target) return;
    const mine = ++ticket;
    pages = [];
    deck = null;
    problem = "";
    loading = true;
    at = 0;
    target?.replaceChildren();
    // A password is typed a letter at a time.
    const timer = setTimeout(() => {
      if (wanted[1] === "pages") void readLayout(mine, wanted[2]);
      else void layOut(mine, target);
    }, wanted[2] ? 400 : 0);
    const stop = target && watchSize(target, () => fit(target));
    return () => {
      clearTimeout(timer);
      stop?.();
    };
  });
</script>

{#snippet over(page: ViewPage)}{@render overlay?.([page.width, page.height])}{/snippet}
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
  <div class="pager" role="group" aria-label="Slides">
    <button type="button" onclick={() => show(at - 1)} disabled={at <= 0} aria-label="Previous slide">‹</button>
    <label><span class="page-word">Slide</span><input type="number" min="1" max={count} value={at + 1} onchange={(e) => { const n = Math.round(e.currentTarget.valueAsNumber); void show(Number.isFinite(n) ? n - 1 : at).then(() => (e.target as HTMLInputElement).value = String(at + 1)); }} /></label>
    <span>of {deck?.total}</span>
    <button type="button" onclick={() => show(at + 1)} disabled={at >= count - 1} aria-label="Next slide">›</button>
  </div>
  </div>
{/if}
{#if kind === "pages" && pages.length}
  <PageViewer {pages} {name} {password} whole={!!overlay} overlay={overlay ? over : undefined} />
{:else}
<!-- A scrollable preview must be reachable by keyboard. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="document-preview" class:deck={kind === "slides" && !!deck} role="region" aria-label={`Preview of ${name}`} tabindex="0" bind:this={region} onkeydown={keys}>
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
  {/if}
  {#if loading}<p class="help" role="status">Drawing the preview…</p>{/if}
  {#if problem}<div class="doc-problem" role="status"><svg viewBox="0 0 24 24" width="28" height="28" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 3h7l5 5v13H7z"/><path d="M14 3v5h5M10 14h6M10 17h4"/></svg><p>{problem}</p><small>The file is still processed normally.</small><button type="button" class="again" onclick={() => attempt++}>Try again</button></div>{/if}
</div>
{/if}
{#if !problem && (kind !== "pages" || format !== "pdf")}
  <p class="help">An approximate preview. Fonts and some effects can differ from the original app.</p>
{/if}

<style>
  .document-preview { max-height: min(70vh, 760px); overflow: auto; margin: 8px 0; padding: 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .word { width: 100%; color: #000; text-align: left; }
  .word :global(.docx-wrapper) { background: transparent; padding: 0; }
  .word :global(.docx-wrapper > section.docx) { margin-bottom: 16px; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); }
  .slide { position: relative; width: 100%; max-width: 720px; flex: none; overflow: hidden; container-type: inline-size; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); text-align: left; }
  .pager { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; font-size: var(--t-sm, 13px); color: var(--fw-muted); font-variant-numeric: tabular-nums; }
  .pager button { min-width: 32px; height: 32px; padding: 0 6px; border: 0; border-radius: var(--r-sm, 8px); background: transparent; color: var(--fw-ink); font: inherit; font-size: 17px; cursor: pointer; }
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
      .pager button { min-width: 28px; }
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
  .again { justify-self: center; padding: 6px 14px; border: 1px solid var(--hairline); border-radius: var(--r-sm, 8px); background: var(--fw-panel); color: var(--fw-ink); font: inherit; font-size: var(--t-sm, 13px); cursor: pointer; }
  .backdrop { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .item { position: absolute; display: flex; flex-direction: column; overflow: hidden; }
  .item.text { padding: 0.5cqw 1cqw; }
  .item p { margin: 0; line-height: 1.15; white-space: pre-wrap; overflow-wrap: break-word; }
  .item img { width: 100%; height: 100%; object-fit: contain; }
  .item.placeholder { align-items: center; justify-content: center; border: 1px dashed #999; color: #666; font-size: 1.6cqw; }
  .item table { width: 100%; border-collapse: collapse; }
  .item td { border: 1px solid #999; padding: 0.3cqw 0.6cqw; white-space: pre-wrap; }
</style>
