<script lang="ts" module>
  export type Destination = "home" | "all" | "images" | "pdf" | "documents" | "presentations" | "spreadsheets" | "data" | "archives" | "audio" | "video" | "utilities" | "history" | "settings";
</script>

<script lang="ts">
  /**
   * The one search field: Home's prominent search and the ⌘K palette share
   * it. An ARIA 1.2 combobox: arrows move, Enter opens, Escape closes or clears.
   * Results come from the offline search in search.ts; understood settings
   * appear on the result and open for review, never run.
   */
  import registry from "./toolRegistry.json";
  import OperationIcon, { operationHue } from "./OperationIcon.svelte";
  import NavIcon from "./NavIcon.svelte";
  import { modKey } from "./interfaceScale";
  import { searchTools, highlight, highlightTerms, type SearchParams, type Family } from "./search";
  import { toolPrefs, noteUse, POPULAR } from "./toolPrefs.svelte";
  type Tool = (typeof registry)[number];

  let {
    variant = "home",
    query = $bindable(""),
    input = $bindable<HTMLInputElement | undefined>(),
    disabled = false,
    selected = [],
    onselect,
    onnavigate,
    onclose,
  } = $props<{
    variant?: "home" | "palette";
    query?: string;
    input?: HTMLInputElement;
    disabled?: boolean;
    /** Formats of the files already selected; tools that open them rank first. */
    selected?: string[];
    onselect: (id: string, params?: SearchParams) => void;
    onnavigate: (to: Destination, query?: string) => void;
    /** The palette closes on Escape and after a choice. */
    onclose?: () => void;
  }>();
  const uid = $props.id();
  const palette = $derived(variant === "palette");
  let focused = $state(false);
  let active = $state(0);

  const pages: { to: Destination; title: string; icon: "home" | "image" | "pdf" | "utilities" | "history" | "settings" | "grid" | "document" | "slides" | "sheet" | "data" | "archive" | "audio" | "video"; words: string }[] = [
    { to: "home", title: "Home", icon: "home", words: "home start" },
    { to: "all", title: "All tools", icon: "grid", words: "all tools catalogue catalog browse everything list" },
    { to: "images", title: "Images", icon: "image", words: "images photos pictures category" },
    { to: "pdf", title: "PDF", icon: "pdf", words: "pdf documents category" },
    { to: "documents", title: "Documents", icon: "document", words: "documents word docx odt markdown ebook epub category" },
    { to: "presentations", title: "Presentations", icon: "slides", words: "presentations slides powerpoint pptx odp deck keynote category" },
    { to: "spreadsheets", title: "Spreadsheets", icon: "sheet", words: "spreadsheets excel xlsx csv sheets workbooks category" },
    { to: "data", title: "Data and text", icon: "data", words: "data json yaml xml toml text encoding base64 category" },
    { to: "archives", title: "Archives", icon: "archive", words: "archives zip tar unzip category" },
    { to: "audio", title: "Audio", icon: "audio", words: "audio music sound songs category" },
    { to: "video", title: "Video", icon: "video", words: "video movies clips category" },
    { to: "utilities", title: "File utilities", icon: "utilities", words: "utilities files checksum rename duplicates" },
    { to: "history", title: "History", icon: "history", words: "history recent activity previous results" },
    { to: "settings", title: "Settings", icon: "settings", words: "settings preferences theme appearance interface size wirl" },
  ];
  const familyPage: Record<Family, Destination> = { images: "images", pdf: "pdf", documents: "documents", presentations: "presentations", spreadsheets: "spreadsheets", data: "data", archives: "archives", audio: "audio", video: "video", utilities: "utilities" };
  const familyTitle: Record<Family, string> = { images: "Browse image tools", pdf: "Browse PDF tools", documents: "Browse document tools", presentations: "Browse presentation tools", spreadsheets: "Browse spreadsheet tools", data: "Browse data tools", archives: "Browse archive tools", audio: "Browse audio tools", video: "Browse video tools", utilities: "Browse file utilities" };
  const familyIcon: Record<Family, string> = { images: "image", pdf: "pdf", documents: "document", presentations: "slides", spreadsheets: "sheet", data: "data", archives: "archive", audio: "audio", video: "video", utilities: "utilities" };

  type Option =
    | { key: string; kind: "tool"; tool: Tool; params?: SearchParams; summary?: string; compatible?: boolean; section: string }
    | { key: string; kind: "page"; to: Destination; title: string; icon: (typeof pages)[number]["icon"]; section: string }
    | { key: string; kind: "all"; count: number; section: string };

  const text: string = $derived(query.trim());
  const outcome = $derived(text ? searchTools(text, registry, toolPrefs.recent, toolPrefs.favourites, selected) : undefined);
  const terms = $derived(highlightTerms(text));
  const limit = $derived(palette ? 7 : 6);
  const options = $derived.by((): Option[] => {
    const byId = (id: string) => registry.find((t) => t.id === id);
    if (!text) {
      if (!palette) return [];
      const seen = new Set<string>();
      const take = (ids: string[], section: string, n: number) =>
        ids
          .filter((id) => !seen.has(id) && byId(id))
          .slice(0, n)
          .map((id) => (seen.add(id), { key: `${section}-${id}`, kind: "tool" as const, tool: byId(id)!, section }));
      const list = [...take(toolPrefs.recent, "Recent", 4), ...take(toolPrefs.favourites, "Favourites", 4)];
      list.push(...take(POPULAR, "Popular", Math.max(0, 6 - list.length)));
      return [...list, ...pages.slice(1).map((p) => ({ key: `page-${p.to}`, kind: "page" as const, to: p.to, title: p.title, icon: p.icon, section: "Go to" }))];
    }
    const found = outcome!.results;
    const best = outcome!.confidence === "high" ? "Best match" : "Tools";
    const list: Option[] = found.slice(0, limit).map((r, i) => ({
      key: `tool-${r.tool.id}`, kind: "tool", tool: r.tool, params: r.params, summary: r.summary, compatible: r.compatible,
      section: i === 0 && found.length > 1 && best === "Best match" ? best : "Tools",
    }));
    if (found.length > limit) list.push({ key: "all", kind: "all", count: found.length, section: "Tools" });
    const words: string[] = text.toLowerCase().split(/\s+/);
    // Pages are destinations too (“settings”, “history”), on Home as in the palette.
    const destinations: Option[] = pages
      .filter((p) => words.every((w) => p.words.split(" ").some((k) => k.startsWith(w)) || p.title.toLowerCase().startsWith(w)))
      .map((p) => ({ key: `page-${p.to}`, kind: "page", to: p.to, title: p.title, icon: p.icon, section: "Go to" }));
    // A page named exactly (“PDF”, “History”) or matched when no tool is clearly
    // meant (“all tools”, “settings”) leads; otherwise pages follow the tools.
    const exact = destinations.some((d) => d.kind === "page" && d.title.toLowerCase() === text.toLowerCase());
    if (outcome!.confidence === "high" && !exact) list.push(...destinations);
    else list.unshift(...destinations);
    for (const f of outcome!.suggestions ?? [])
      if (!list.some((o) => o.kind === "page" && o.to === familyPage[f]))
        list.push({ key: `family-${f}`, kind: "page", to: familyPage[f], title: familyTitle[f], icon: familyIcon[f] as (typeof pages)[number]["icon"], section: "Browse instead" });
    return list;
  });
  const open = $derived(palette || (focused && !!text));
  $effect(() => {
    // A new request starts at the top of its results.
    options;
    active = 0;
  });
  const activeOption = $derived(options[Math.min(active, options.length - 1)]);

  function choose(option: Option | undefined) {
    if (!option || disabled) return;
    if (option.kind === "tool") {
      noteUse(option.tool.id);
      onselect(option.tool.id, option.params);
    } else if (option.kind === "page") onnavigate(option.to);
    else onnavigate("all", text);
    query = "";
    onclose?.();
  }
  function keydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    const n = options.length;
    if (event.key === "ArrowDown" && n) {
      event.preventDefault();
      active = (active + 1) % n;
    } else if (event.key === "ArrowUp" && n) {
      event.preventDefault();
      active = (active - 1 + n) % n;
    } else if (event.key === "Home" && n && palette) {
      event.preventDefault();
      active = 0;
    } else if (event.key === "End" && n && palette) {
      event.preventDefault();
      active = n - 1;
    } else if (event.key === "Enter") {
      if (open && n) {
        event.preventDefault();
        choose(activeOption);
      }
    } else if (event.key === "Escape") {
      if (palette) {
        event.preventDefault();
        onclose?.();
      } else if (query) {
        event.preventDefault();
        query = "";
      }
    }
  }
  $effect(() => {
    // Keep the highlighted option visible while moving with the keyboard.
    const id = activeOption?.key;
    if (!id || !open) return;
    document.getElementById(`${uid}-${id}`)?.scrollIntoView({ block: "nearest" });
  });
  const categoryLabel: Record<string, string> = { images: "Images", pdf: "PDF", documents: "Documents", presentations: "Presentations", spreadsheets: "Spreadsheets", data: "Data", archives: "Archives", audio: "Audio", video: "Video", utilities: "Files" };
  const familyLabel = (tool: Tool) => categoryLabel[(tool as { category?: string }).category ?? ""] ?? "Images";
</script>

<div class="tool-search-box" class:palette class:open>
  <div class="search-input">
    <svg viewBox="0 0 20 20" width="19" height="19" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
    <input
      bind:this={input}
      bind:value={query}
      id={`${uid}-input`}
      type="text"
      role="combobox"
      aria-label="Find the right tool"
      aria-autocomplete="list"
      aria-expanded={open && options.length > 0}
      aria-controls={`${uid}-list`}
      aria-activedescendant={open && activeOption ? `${uid}-${activeOption.key}` : undefined}
      placeholder={palette ? "Search tools, formats or tasks…" : "Find a tool or describe your task…"}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      onfocus={() => (focused = true)}
      onblur={() => (focused = false)}
      onkeydown={keydown}
    />
    {#if query}<button class="search-clear" aria-label="Clear search" tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={() => { query = ""; input?.focus(); }}>
        <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8" /></svg>
      </button>{:else if !palette}<kbd class="search-kbd" aria-hidden="true">{modKey} K</kbd>{/if}
  </div>
  {#if open}
    <!-- Arrow keys move through results from the input; the region itself is also focusable for scrolling. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="search-popover" class:inline={palette} tabindex="0" aria-label="Search results" role="region">
      {#if outcome?.notice}<p class="search-notice" role="status">
          <svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="10" cy="10" r="7.2" /><path d="M10 9v4.6" /><circle cx="10" cy="6.4" r=".9" fill="currentColor" stroke="none" /></svg>
          <span>{outcome.notice}</span>
        </p>{/if}
      {#if text && !outcome?.results.length && !outcome?.notice}<p class="search-empty" role="status">No tool matches “{text}”. Try a format such as “WebP” or a task such as “smaller”.</p>{/if}
      <ul id={`${uid}-list`} role="listbox" aria-label="Matching tools">
        {#each options as option, i (option.key)}
          {#if i === 0 || options[i - 1].section !== option.section}<li role="presentation" class="search-section">{option.section}</li>{/if}
          <!-- Options are chosen from the keyboard through the combobox input (aria-activedescendant). -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li
            id={`${uid}-${option.key}`}
            role="option"
            aria-selected={i === active}
            aria-disabled={disabled}
            class="search-option"
            class:active={i === active}
            class:best={option.section === "Best match"}
            style={option.kind === "tool" ? `--op:${operationHue[option.tool.icon] ?? "var(--accent)"}` : undefined}
            onmousedown={(e) => e.preventDefault()}
            onmousemove={() => (active = i)}
            onclick={() => choose(option)}
          >
            {#if option.kind === "tool"}
              <OperationIcon kind={option.tool.icon} size={option.section === "Best match" ? 36 : 30} />
              <span class="option-text">
                <strong>{#each highlight(option.tool.title, terms) as part}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</strong>
                <small>{option.tool.description}{#if option.compatible === false}<span class="option-note"> · Doesn’t open the selected files</span>{/if}</small>
              </span>
              {#if option.summary}<span class="option-chip">{option.summary}</span>{/if}
              <span class="option-family">{familyLabel(option.tool)}</span>
            {:else if option.kind === "page"}
              <span class="option-glyph"><NavIcon kind={option.icon} /></span>
              <span class="option-text"><strong>{option.title}</strong></span>
            {:else}
              <span class="option-glyph"><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><rect x="3" y="3" width="5.5" height="5.5" rx="1.4" /><rect x="11.5" y="3" width="5.5" height="5.5" rx="1.4" /><rect x="3" y="11.5" width="5.5" height="5.5" rx="1.4" /><rect x="11.5" y="11.5" width="5.5" height="5.5" rx="1.4" /></svg></span>
              <span class="option-text"><strong>Show all {option.count} matching tools</strong></span>
            {/if}
            {#if i === active}<kbd class="option-enter" aria-hidden="true">↵</kbd>{/if}
          </li>
        {/each}
      </ul>
      {#if palette}<footer class="search-footer" aria-hidden="true"><span><kbd>↑</kbd><kbd>↓</kbd> move</span><span><kbd>↵</kbd> open</span><span><kbd>esc</kbd> close</span></footer>{/if}
    </div>
  {/if}
</div>
