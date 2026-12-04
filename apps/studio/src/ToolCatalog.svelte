<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import registry from "./toolRegistry.json";
  import OperationIcon, { operationHue } from "./OperationIcon.svelte";
  import { onMount } from "svelte";
  export type CatalogTool = (typeof registry)[number];
  let {
    onselect,
    disabled = false,
    allowed,
    query = $bindable(""),
    group = $bindable("All"),
    filter = $bindable("All tools"),
    layout = "category",
    onopen,
  } = $props<{
    onselect: (id: string) => void;
    /** Home shows one section per file family; a category page shows its subgroups. */
    layout?: "home" | "category";
    /** Opens a family's own page from its Home section. */
    onopen?: (family: Family) => void;
    disabled?: boolean;
    allowed?: string[];
    query?: string;
    group?: string;
    filter?: string;
  }>();
  const uid = $props.id();
  let favourites = $state<string[]>([]),
    recent = $state<string[]>([]);
  type Family = "images" | "pdf" | "files";
  const families: Record<Family, { name: string; note: string }> = {
    images: { name: "Images", note: "Convert, edit and protect photos and graphics" },
    pdf: { name: "PDF", note: "Arrange, compress and protect documents" },
    files: { name: "Files", note: "Check and verify any file" },
  };
  const familyOf = (t: CatalogTool): Family =>
    t.group === "PDF" ? "pdf" : t.group === "Utilities" ? "files" : "images";
  /** PDF tools share one registry group; subgroups follow what each tool does. */
  const pdfSub: Record<string, string> = {
    "pdf-organize": "Arrange",
    "pdf-merge": "Arrange",
    "pdf-split": "Arrange",
    "pdf-extract": "Arrange",
    "pdf-rotate": "Arrange",
    "pdf-compress": "Optimise",
    "pdf-protect": "Security",
    "pdf-unlock": "Security",
    "pdf-properties": "Details",
  };
  const subOf = (t: CatalogTool) => pdfSub[t.id] ?? t.group;
  const subOrder = ["Arrange", "Convert", "Optimise", "Edit", "Create", "Privacy", "Security", "Details", "Utilities"];
  /** Shelves group subgroups so no section is a lone card. */
  const shelves: Record<Family, { name: string; note: string; subs: string[] }[]> = {
    images: [
      { name: "Convert and compress", note: "Change formats or make files smaller", subs: ["Convert", "Optimise"] },
      { name: "Edit", note: "Size, shape and colour", subs: ["Edit"] },
      { name: "Create", note: "Make something new from your images", subs: ["Create"] },
      { name: "Privacy", note: "Hide what you don’t want to share", subs: ["Privacy"] },
    ],
    pdf: [
      { name: "Arrange pages", note: "Reorder, combine, split and turn pages", subs: ["Arrange"] },
      { name: "Optimise and protect", note: "Smaller files, passwords and document details", subs: ["Optimise", "Security", "Details"] },
    ],
    files: [{ name: "Check files", note: "Fingerprints that prove a file is unchanged", subs: ["Utilities"] }],
  };
  const usable = $derived(
    registry.filter((t) => !allowed || allowed.includes(t.id)),
  );
  const familyList = $derived(
    (Object.keys(families) as Family[]).filter((f) => usable.some((t) => familyOf(t) === f)),
  );
  /** Home filters by file family; a category page filters by subgroup. */
  const groups = $derived(
    layout === "home"
      ? ["All", ...familyList.map((f) => families[f].name)]
      : ["All", ...subOrder.filter((g) => usable.some((t) => subOf(t) === g))],
  );
  const active = $derived(groups.includes(group) ? group : "All");
  const inGroup = (t: CatalogTool) =>
    active === "All" ||
    (layout === "home" ? families[familyOf(t)].name === active : subOf(t) === active);
  /** Everyday words mapped onto registry vocabulary. */
  const aliases: Record<string, string> = {
    smaller: "compress",
    reduce: "compress",
    shrink: "compress",
    optimise: "compress",
    optimize: "compress",
    lighter: "compress",
    image: "images",
    photo: "images",
    photos: "images",
    picture: "images",
    pictures: "images",
    jpg: "jpeg",
    change: "convert",
    turn: "rotate",
    mirror: "flip",
    trim: "crop",
    cut: "crop",
    bigger: "resize",
    dimensions: "resize",
    location: "metadata",
    gps: "metadata",
    exif: "metadata",
    private: "metadata",
    information: "metadata",
    combine: "merge",
    join: "merge",
    document: "pdf",
    documents: "pdf",
    separate: "split",
    reorder: "organise",
    rearrange: "organise",
    organize: "organise",
    logo: "watermark",
    stamp: "watermark",
    copyright: "watermark",
    brightness: "adjust",
    contrast: "adjust",
    colors: "colours",
    color: "colours",
    favicon: "ico",
    border: "canvas",
    padding: "canvas",
    frames: "frame",
    gif: "gif",
    hash: "sha256",
    verify: "checksum",
  };
  const stop = new Set(["make", "a", "an", "the", "to", "into", "my", "file", "files", "size", "of", "for", "from", "with", "and", "i", "want", "please", "me", "how", "do", "can"]);
  const words = $derived(
    query
      .toLowerCase()
      .replace(/(\d+)\s*(kb|mb)\b/g, "$1$2 $2")
      .split(/[^a-z0-9.]+/)
      .filter((w: string) => w && !stop.has(w))
      .map((w: string) => aliases[w] ?? w),
  );
  const text = (t: CatalogTool) =>
    `${t.title} ${t.description} ${t.keywords} ${t.id} ${t.input_formats.join(" ")}`.toLowerCase();
  function score(t: CatalogTool) {
    const title = t.title.toLowerCase(), body = text(t);
    return words.reduce(
      (n: number, w: string) =>
        n + (title.includes(w) ? 3 : body.includes(w) ? 1 : 0),
      0,
    );
  }
  const pool = $derived(
    usable.filter(
      (t) =>
        inGroup(t) &&
        (filter !== "Favourites" || favourites.includes(t.id)) &&
        (filter !== "Recent" || recent.includes(t.id)),
    ),
  );
  /** Every word must match; otherwise fall back to the closest partial matches. */
  const visible = $derived.by(() => {
    if (!words.length)
      return [...pool].sort((a, b) =>
        filter === "Recent" ? recent.indexOf(a.id) - recent.indexOf(b.id) : 0,
      );
    const strict = pool.filter((t) =>
      words.every((w: string) => text(t).includes(w)),
    );
    if (strict.length) return strict.sort((a, b) => score(b) - score(a));
    return pool
      .map((t) => [t, score(t)] as const)
      .filter(([, s]) => s > 0)
      .sort((a, b) => b[1] - a[1])
      .map(([t]) => t);
  });
  type Section = { key: string; name: string; note: string; family?: Family; tools: CatalogTool[] };
  const browsing = $derived(!words.length && filter === "All tools");
  const sections = $derived.by((): Section[] => {
    if (!browsing) return [{ key: "results", name: "", note: "", tools: visible }];
    // Home, unfiltered: one section per file family.
    if (layout === "home" && active === "All")
      return familyList
        .map((f) => ({ key: f, name: families[f].name, note: families[f].note, family: f, tools: visible.filter((t) => familyOf(t) === f) }))
        .filter((s) => s.tools.length);
    if (active !== "All" && layout === "category")
      return [{ key: "results", name: "", note: "", tools: visible }];
    // One family: its subgroup shelves.
    const present = [...new Set(visible.map(familyOf))];
    return present
      .flatMap((f) => shelves[f].map((s) => ({ key: `${f}-${s.name}`, name: s.name, note: s.note, tools: visible.filter((t) => familyOf(t) === f && s.subs.includes(subOf(t))) })))
      .filter((s) => s.tools.length);
  });
  const recentTools = $derived(
    recent
      .map((id) => usable.find((t) => t.id === id))
      .filter((t): t is CatalogTool => !!t)
      .slice(0, 5),
  );
  onMount(() => {
    try {
      const valid = (v: unknown): v is string[] =>
        Array.isArray(v) &&
        v.every(
          (x) => typeof x === "string" && registry.some((t) => t.id === x),
        );
      const a = JSON.parse(
          localStorage.getItem("filewirl-favourite-tools") ?? "[]",
        ),
        b = JSON.parse(localStorage.getItem("filewirl-recent-tools") ?? "[]");
      if (valid(a)) favourites = a;
      if (valid(b)) recent = b;
    } catch {}
  });
  function toggle(id: string) {
    favourites = favourites.includes(id)
      ? favourites.filter((x) => x !== id)
      : [...favourites, id];
    try {
      localStorage.setItem(
        "filewirl-favourite-tools",
        JSON.stringify(favourites),
      );
    } catch {}
  }
  function select(id: string) {
    if (disabled) return;
    recent = [id, ...recent.filter((x) => x !== id)].slice(0, 20);
    try {
      localStorage.setItem("filewirl-recent-tools", JSON.stringify(recent));
    } catch {}
    onselect(id);
  }
</script>

<section class="tool-catalog" aria-label="Available tools">
  <div class="catalog-search">
    <label for={`${uid}-query`} class="sr-only">Find the right tool</label>
    <div class="search-field">
      <svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="8.8" cy="8.8" r="5.6" /><path d="m13 13 4 4" /></svg>
      <input
        id={`${uid}-query`}
        type="search"
        bind:value={query}
        placeholder="Try “make photo smaller”, “png to jpg” or “remove location”"
        autocomplete="off"
        spellcheck="false"
      />
    </div>
    <ChoiceSelect
      label="Tool collection"
      bind:value={filter}
      options={["All tools", "Favourites", "Recent"].map((v) => ({
        value: v,
        label: v,
      }))}
    />
  </div>
  <div class="catalog-groups" aria-label={layout === "home" ? "File types" : "Tool categories"}>
    {#each groups as value}<button
        aria-pressed={active === value}
        class:active={active === value}
        onclick={() => (group = value)}
      >
        {value}
      </button>{/each}
  </div>
  {#if recentTools.length && browsing && active === "All"}<div class="catalog-recent" aria-label="Recently used">
      <span>Recent</span>
      {#each recentTools as tool (tool.id)}<button class="recent-chip" {disabled} onclick={() => select(tool.id)}>
          <OperationIcon kind={tool.icon} size={20} />{tool.title}
        </button>{/each}
    </div>{/if}
  {#each sections as section (section.key)}
    {#if section.name}<header class="catalog-section" class:family={!!section.family}>
        {#if section.family}<OperationIcon kind={section.family === "images" ? "image" : section.family === "pdf" ? "pdf" : "checksum"} size={28} />{/if}
        <h2>{section.name}</h2>
        <p>{section.note}</p>
        {#if section.family && onopen}<button class="catalog-more" onclick={() => onopen(section.family!)} {disabled}>
            Open {section.name}<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 8h9m-3.5-3.5L12.5 8 9 11.5" /></svg>
          </button>{/if}
      </header>{/if}
    <div class="catalog-grid">
      {#each section.tools as tool (tool.id)}<article class="catalog-tool" style={`--op:${operationHue[tool.icon] ?? "var(--accent)"}`}>
          <button
            class="catalog-open"
            {disabled}
            onclick={() => select(tool.id)}
            aria-label={tool.title}
          >
            <OperationIcon kind={tool.icon} size={40} /><span>
              <strong>{tool.title}</strong><small>{tool.description}</small>
            </span><span class="catalog-arrow" aria-hidden="true"
              ><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 8h9m-3.5-3.5L12.5 8 9 11.5" /></svg></span>
          </button><button
            class="catalog-favourite"
            aria-label={`${favourites.includes(tool.id) ? "Unfavourite" : "Favourite"} ${tool.title}`}
            aria-pressed={favourites.includes(tool.id)}
            onclick={() => toggle(tool.id)}
          >
            <svg
              viewBox="0 0 20 20"
              width="16"
              height="16"
              fill={favourites.includes(tool.id) ? "currentColor" : "none"}
              stroke="currentColor"
              stroke-width="1.4"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path
                d="m10 2.6 2.3 4.7 5.2.8-3.8 3.6.9 5.2-4.6-2.4-4.6 2.4.9-5.2-3.8-3.6 5.2-.8Z"
              />
            </svg>
          </button>
        </article>{/each}
    </div>
  {:else}<p class="catalog-empty" role="status">
      {filter === "Favourites"
        ? "Star a tool to keep it here."
        : filter === "Recent"
          ? "Tools you use will appear here."
          : "No matching tool. Try a format such as “WebP” or a task such as “smaller”."}
    </p>
  {/each}
</section>
