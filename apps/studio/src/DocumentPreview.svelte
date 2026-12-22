<script lang="ts">
  import type { Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { explain } from "./errors";
  import type { Deck } from "./slides";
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
    target?.replaceChildren();
    // A password is typed a letter at a time.
    const timer = setTimeout(() => {
      if (wanted[1] === "pages") void morePages(mine, 1, wanted[2]);
      else void layOut(mine, target);
    }, wanted[2] ? 400 : 0);
    const resize = target ? new ResizeObserver(() => fit(target)) : null;
    if (target) resize!.observe(target);
    return () => {
      clearTimeout(timer);
      resize?.disconnect();
    };
  });
</script>

<!-- A scrollable preview must be reachable by keyboard. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="document-preview" role="region" aria-label={`Preview of ${name}`} tabindex="0">
  {#if kind === "word"}
    <div class="word" bind:this={word}></div>
  {:else if kind === "slides" && deck}
    {#each deck.slides as slide, i}
      <div class="slide" style:aspect-ratio={deck.ratio} style:background={slide.background} role="group" aria-label={`Slide ${i + 1}`}>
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
      </div>
      <span class="number">Slide {i + 1} of {deck.total}</span>
    {/each}
  {:else}
    {#each pages as p (p.page)}
      <div class="sheet" class:framed={!!overlay}><img class="page" src={p.picture} width={p.width} height={p.height} alt={`Page ${p.page}`} />{@render overlay?.(p)}</div>
      <span class="number">Page {p.page} of {total}</span>
    {/each}
    {#if !loading && pages.length && pages[pages.length - 1].page < total}
      <button class="secondary" onclick={() => morePages(ticket, pages[pages.length - 1].page + 1, password)}>Show more pages</button>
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
  .framed .page { width: auto; max-height: min(58vh, 620px); }
  .page { max-width: 100%; height: auto; background: #fff; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); }
  .number { font-size: 11px; color: var(--muted); margin-bottom: 8px; }
  .word { width: 100%; color: #000; text-align: left; }
  .word :global(.docx-wrapper) { background: transparent; padding: 0; }
  .word :global(.docx-wrapper > section.docx) { margin-bottom: 16px; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); }
  .slide { position: relative; width: 100%; max-width: 720px; flex: none; overflow: hidden; container-type: inline-size; box-shadow: 0 1px 8px rgb(0 0 0 / 0.25); text-align: left; }
  .backdrop { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .item { position: absolute; display: flex; flex-direction: column; overflow: hidden; }
  .item.text { padding: 0.5cqw 1cqw; }
  .item p { margin: 0; line-height: 1.15; white-space: pre-wrap; overflow-wrap: break-word; }
  .item img { width: 100%; height: 100%; object-fit: contain; }
  .item.placeholder { align-items: center; justify-content: center; border: 1px dashed #999; color: #666; font-size: 1.6cqw; }
  .item table { width: 100%; border-collapse: collapse; }
  .item td { border: 1px solid #999; padding: 0.3cqw 0.6cqw; white-space: pre-wrap; }
</style>
