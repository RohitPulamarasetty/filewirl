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
  } = $props<{
    onselect: (id: string) => void;
    disabled?: boolean;
    allowed?: string[];
    query?: string;
    group?: string;
    filter?: string;
  }>();
  const uid = $props.id();
  let favourites = $state<string[]>([]),
    recent = $state<string[]>([]);
  const groupInfo: Record<string, string> = {
    Convert: "Change formats",
    Optimise: "Make files smaller",
    Edit: "Size, shape and colour",
    Create: "Make something new",
    PDF: "Merge, split and arrange pages",
    Privacy: "Control what you share",
    Utilities: "Check and verify files",
  };
  const order = Object.keys(groupInfo);
  const usable = $derived(
    registry.filter((t) => !allowed || allowed.includes(t.id)),
  );
  const groups = $derived([
    "All",
    ...order.filter((g) => usable.some((t) => t.group === g)),
  ]);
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
        (group === "All" || t.group === group) &&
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
  /** Home groups intentions, not registry groups, so no section is a lone card. */
  const shelves: { name: string; note: string; groups: string[] }[] = [
    { name: "Convert and compress", note: "Change formats or make files smaller", groups: ["Convert", "Optimise"] },
    { name: "Edit", note: "Size, shape and colour", groups: ["Edit"] },
    { name: "Create", note: "Make something new from your images", groups: ["Create"] },
    { name: "PDF", note: "Merge, split and arrange pages", groups: ["PDF"] },
    { name: "Protect and verify", note: "Control what you share", groups: ["Privacy", "Utilities"] },
  ];
  const sections = $derived(
    group === "All" && !words.length && filter === "All tools"
      ? shelves
          .map((s) => ({ name: s.name, note: s.note, tools: visible.filter((t) => s.groups.includes(t.group)) }))
          .filter((s) => s.tools.length)
      : [{ name: "", note: "", tools: visible }],
  );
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
  <div class="catalog-groups" aria-label="Tool categories">
    {#each groups as value}<button
        aria-pressed={group === value}
        class:active={group === value}
        onclick={() => (group = value)}
      >
        {value}
      </button>{/each}
  </div>
  {#if recentTools.length && sections.length > 1}<div class="catalog-recent" aria-label="Recently used">
      <span>Recent</span>
      {#each recentTools as tool (tool.id)}<button class="recent-chip" {disabled} onclick={() => select(tool.id)}>
          <OperationIcon kind={tool.icon} size={20} />{tool.title}
        </button>{/each}
    </div>{/if}
  {#each sections as section (section.name)}
    {#if section.name}<header class="catalog-section">
        <h2>{section.name}</h2>
        <p>{section.note}</p>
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
