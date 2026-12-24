<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import registry from "./toolRegistry.json";
  import OperationIcon from "./OperationIcon.svelte";
  import { shelfOf as shelfFor } from "./shelves";
  import { searchTools, type SearchParams } from "./search";
  import { toolPrefs, toggleFavourite, noteUse } from "./toolPrefs.svelte";
  export type CatalogTool = (typeof registry)[number];
  let {
    onselect,
    disabled = false,
    allowed,
    query = $bindable(""),
    group = $bindable("All"),
    filter = $bindable("All tools"),
    layout = "category",
    category,
    onopen,
    formats = [],
  } = $props<{
    /** Formats of the chosen files; tools that read them are listed first. */
    formats?: string[];
    /** A category page lists the tools whose registry `categories` include it. */
    category?: string;
    /** Opens a tool, with settings understood from the search when there are any. */
    onselect: (id: string, params?: SearchParams) => void;
    /** All tools shows one section per file family; a category page shows its subgroups. */
    layout?: "all" | "category";
    /** Opens a family's own page from its section. */
    onopen?: (family: Family) => void;
    disabled?: boolean;
    allowed?: string[];
    query?: string;
    group?: string;
    filter?: string;
  }>();
  const uid = $props.id();
  const favourites = $derived(toolPrefs.favourites), recent = $derived(toolPrefs.recent);
  type Family = "images" | "pdf" | "documents" | "presentations" | "spreadsheets" | "data" | "archives" | "audio" | "video" | "utilities";
  const families: Record<Family, { name: string; icon: string }> = {
    images: { name: "Images", icon: "image" },
    pdf: { name: "PDF", icon: "pdf" },
    documents: { name: "Documents", icon: "document" },
    presentations: { name: "Presentations", icon: "slides" },
    spreadsheets: { name: "Spreadsheets", icon: "sheet" },
    data: { name: "Data and text", icon: "data" },
    archives: { name: "Archives", icon: "archive" },
    audio: { name: "Audio", icon: "audio" },
    video: { name: "Video", icon: "video" },
    utilities: { name: "File utilities", icon: "utilities" },
  };
  const familyOf = (t: CatalogTool): Family => shelfFor(t) as Family;
  /** PDF tools share one registry group; subgroups follow what each tool does. */
  const pdfSub: Record<string, string> = {
    "pdf-organize": "Arrange",
    "pdf-merge": "Arrange",
    "pdf-split": "Arrange",
    "pdf-extract": "Arrange",
    "pdf-images": "Convert",
    "pdf-rotate": "Arrange",
    "pdf-resize": "Arrange",
    "pdf-crop": "Arrange",
    "pdf-sheets": "Arrange",
    "pdf-compress": "Optimise",
    "pdf-target-size": "Optimise",
    "pdf-repair": "Optimise",
    "pdf-sign": "Fill and sign",
    "pdf-fill": "Fill and sign",
    "pdf-redact": "Security",
    "pdf-protect": "Security",
    "pdf-unlock": "Security",
    "pdf-text": "Convert",
    "ocr": "Convert",
    "pdf-properties": "Details",
    "pdf-number": "Edit",
    "pdf-watermark": "Edit",
    "pdf-image-watermark": "Edit",
    "pdf-header-footer": "Edit",
  };
  /** Cross-format tools sit with conversions on the other category's page. */
  const subOf = (t: CatalogTool) =>
    category === "pdf" && pdfSub[t.id] ? pdfSub[t.id] : category && familyOf(t) !== category ? (t.id === "office-media" ? "Extract" : "Convert") : (pdfSub[t.id] ?? t.group);
  const subOrder = ["Arrange", "Convert", "Optimise", "Fill and sign", "Edit", "Create", "Privacy", "Security", "Details", "Documents", "Presentations", "Spreadsheets", "Data", "Archives", "Audio", "Video", "Extract", "Utilities"];
  /** Shelves group subgroups so no section is a lone card. */
  const shelves: Record<Family, { name: string; subs: string[] }[]> = {
    images: [
      { name: "Convert and compress", subs: ["Convert", "Optimise"] },
      { name: "Edit", subs: ["Edit"] },
      { name: "Create", subs: ["Create"] },
      { name: "Privacy", subs: ["Privacy"] },
    ],
    pdf: [
      { name: "Arrange pages", subs: ["Arrange"] },
      { name: "Fill and sign", subs: ["Fill and sign"] },
      { name: "Convert and optimise", subs: ["Convert", "Optimise"] },
      { name: "Stamp pages", subs: ["Edit"] },
      { name: "Protect and describe", subs: ["Security", "Details"] },
    ],
    documents: [{ name: "Documents and e-books", subs: ["Documents", "Convert", "Extract"] }],
    presentations: [{ name: "Presentations", subs: ["Presentations", "Convert", "Extract"] }],
    spreadsheets: [{ name: "Spreadsheets and CSV", subs: ["Spreadsheets", "Convert", "Extract"] }],
    data: [{ name: "Data and text", subs: ["Data", "Convert"] }],
    archives: [{ name: "Archives", subs: ["Archives", "Convert"] }],
    audio: [{ name: "Audio", subs: ["Audio", "Convert"] }],
    video: [{ name: "Video", subs: ["Video", "Convert"] }],
    utilities: [{ name: "File utilities", subs: ["Utilities", "Convert"] }],
  };
  const usable = $derived(
    registry.filter((t) => (!category || t.categories.includes(category)) && (!allowed || allowed.includes(t.id))),
  );
  const familyList = $derived(
    (Object.keys(families) as Family[]).filter((f) => usable.some((t) => familyOf(t) === f)),
  );
  /** Home filters by file family; a category page filters by subgroup. */
  const groups = $derived(
    layout === "all"
      ? ["All", ...familyList.map((f) => families[f].name)]
      : ["All", ...subOrder.filter((g) => usable.some((t) => subOf(t) === g))],
  );
  const active = $derived(groups.includes(group) ? group : "All");
  const inGroup = (t: CatalogTool) =>
    active === "All" ||
    (layout === "all" ? families[familyOf(t)].name === active : subOf(t) === active);
  const words = $derived(query.trim() ? [query.trim()] : []);
  const pool = $derived(
    usable.filter(
      (t) =>
        inGroup(t) &&
        (filter !== "Favourites" || favourites.includes(t.id)) &&
        (filter !== "Recent" || recent.includes(t.id)),
    ),
  );
  /** Offline search: synonyms, typos, format pairs and understood settings. */
  const outcome = $derived(searchTools(query, pool, recent));
  const hints = $derived(new Map(outcome.results.filter((r) => r.summary).map((r) => [r.tool.id, r])));
  /** These follow a page's main tools: they read only some of its files. */
  const sideTools = ["ocr", "pdf-text", "pdf-crop", "office-media"];
  /** 0 when the tool is made for a chosen format, 1 when it takes any file. */
  const fit = (t: CatalogTool) =>
    !formats.length || t.input_formats.some((f) => formats.includes(f)) ? 0 : t.input_formats.includes("any_regular_file") ? 1 : 4;
  const rank = (t: CatalogTool) => fit(t) + (category && category !== "pdf" && sideTools.includes(t.id) ? 2 : 0);
  const visible = $derived(
    words.length
      ? outcome.results.map((r) => r.tool)
      : [...pool].sort((a, b) => (filter === "Recent" ? recent.indexOf(a.id) - recent.indexOf(b.id) : rank(a) - rank(b))),
  );
  type Section = { key: string; name: string; family?: Family; tools: CatalogTool[] };
  const browsing = $derived(!words.length && filter === "All tools");
  const sections = $derived.by((): Section[] => {
    if (!browsing) return [{ key: "results", name: "", tools: visible }];
    // Home, unfiltered: one section per file family.
    if (layout === "all" && active === "All")
      return familyList
        .map((f) => ({ key: f, name: families[f].name, family: f, tools: visible.filter((t) => familyOf(t) === f) }))
        .filter((s) => s.tools.length);
    if (active !== "All" && layout === "category")
      return [{ key: "results", name: "", tools: visible }];
    // One family: its subgroup shelves. On a category page every tool,
    // cross-listed ones included, sits on that category's shelves.
    const present = category ? [category as Family] : [...new Set(visible.map(familyOf))];
    const owner = (t: CatalogTool) => (category ? (category as Family) : familyOf(t));
    // A tool with no shelf of its own goes on the last one, so none is ever hidden.
    const shelfOf = (f: Family, t: CatalogTool) => {
      const at = shelves[f].findIndex((s) => s.subs.includes(subOf(t)));
      return at < 0 ? shelves[f].length - 1 : at;
    };
    return present
      .flatMap((f) => shelves[f].map((s, i) => ({ key: `${f}-${s.name}`, name: s.name, tools: visible.filter((t) => owner(t) === f && shelfOf(f, t) === i) })))
      .filter((s) => s.tools.length);
  });
  /** Grid or list; the choice is remembered on this computer. */
  let view = $state<"grid" | "list">((() => { try { return localStorage.getItem("filewirl-catalog-view") === "list" ? "list" : "grid"; } catch { return "grid"; } })());
  function setView(next: "grid" | "list") {
    view = next;
    try { localStorage.setItem("filewirl-catalog-view", next); } catch {}
  }
  function select(id: string, params?: SearchParams) {
    if (disabled) return;
    noteUse(id);
    onselect(id, params);
  }
</script>

<section class="tool-catalog" aria-label="Available tools">
  <div class="catalog-bar">
    <label for={`${uid}-query`} class="sr-only">Find the right tool</label>
    <div class="search-field">
      <svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
      <input
        id={`${uid}-query`}
        type="search"
        bind:value={query}
        placeholder={({ pdf: "Try “merge pdfs” or “compress”", documents: "Try “word to pdf”", presentations: "Try “slides to pdf”", spreadsheets: "Try “excel to csv”", data: "Try “json to yaml”", archives: "Try “unzip”", audio: "Try “wav to m4a”", video: "Try “mov to mp4”", utilities: "Try “rename” or “duplicates”" } as Record<string, string>)[category ?? ""] ?? "Try “png to jpg” or “smaller”"}
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <ChoiceSelect label="Tool collection" bind:value={filter} options={["All tools", "Favourites", "Recent"].map((v) => ({ value: v, label: v }))} />
    <div class="view-toggle" role="group" aria-label="Layout">
      <button aria-label="Grid view" title="With descriptions" aria-pressed={view === "grid"} onclick={() => setView("grid")}>
        <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M2.5 3.500h11M2.5 6.500h7M2.5 10h11M2.5 13h7" /></svg>
      </button>
      <button aria-label="List view" title="Names only" aria-pressed={view === "list"} onclick={() => setView("list")}>
        <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M2.5 4h11M2.5 8h11M2.5 12h11" /></svg>
      </button>
    </div>
  </div>
  {#if groups.length > 2}
    <div class="catalog-groups" role="group" aria-label={layout === "all" ? "File types" : "Tool categories"}>
      {#each groups as value}<button aria-pressed={active === value} onclick={() => (group = value)}>{value}</button>{/each}
    </div>
  {/if}
  {#if words.length && outcome.notice}<p class="catalog-notice" role="status">{outcome.notice}</p>{/if}
  {#each sections as section (section.key)}
    <section class="catalog-shelf" aria-label={section.name || "Tools"}>
      {#if section.name}<header class="catalog-section">
          <h2>{section.name}</h2>
          {#if section.family && onopen}<button class="text-link" onclick={() => onopen(section.family!)} {disabled} aria-label={`Open ${section.name}`}>{section.tools.length} {section.tools.length === 1 ? "tool" : "tools"}</button>{/if}
        </header>{/if}
      <div class="catalog-grid" class:list={view === "list"}>
        {#each section.tools as tool (tool.id)}<article class="catalog-tool">
            <button
              class="catalog-open"
              {disabled}
              onclick={() => select(tool.id, hints.get(tool.id)?.params)}
              aria-label={hints.get(tool.id) ? `${tool.title}, ${hints.get(tool.id)?.summary}` : tool.title}
            >
              <OperationIcon kind={tool.icon} family={familyOf(tool)} size={28} /><span>
                <strong>{tool.title}{#if hints.get(tool.id)}<em class="catalog-hint">{hints.get(tool.id)?.summary}</em>{/if}</strong><small>{tool.description}</small>
              </span>
            </button><button
              class="catalog-favourite"
              aria-label={`${favourites.includes(tool.id) ? "Unfavourite" : "Favourite"} ${tool.title}`}
              title={favourites.includes(tool.id) ? "Remove from Home" : "Keep on Home"}
              aria-pressed={favourites.includes(tool.id)}
              onclick={() => toggleFavourite(tool.id)}
            >
              <svg viewBox="0 0 20 20" width="17" height="17" fill={favourites.includes(tool.id) ? "currentColor" : "none"} stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" aria-hidden="true"><path d="m10 2.6 2.3 4.7 5.2.8-3.8 3.6.9 5.2-4.6-2.4-4.6 2.4.9-5.2-3.8-3.6 5.2-.8Z" /></svg>
            </button>
          </article>{/each}
      </div>
    </section>
  {:else}<p class="catalog-empty" role="status">
      {filter === "Favourites"
        ? "Star a tool to keep it here."
        : filter === "Recent"
          ? "Tools you use will appear here."
          : outcome.notice ? "" : "No matching tool. Try a format such as “WebP” or a task such as “smaller”."}
    </p>
  {/each}
</section>
