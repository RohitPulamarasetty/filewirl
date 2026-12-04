<script lang="ts">
  import ChoiceSelect from "./ChoiceSelect.svelte";
  import registry from "./toolRegistry.json";
  import ToolIcon from "./ToolIcon.svelte";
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
  let favourites = $state<string[]>([]),
    recent = $state<string[]>([]);
  const groups = [
    "All",
    "Convert",
    "Optimise",
    "Edit",
    "Create",
    "Privacy",
    "Utilities",
  ];
  const aliases: Record<string, string> = {
    smaller: "compress",
    reduce: "compress",
    photo: "images",
    photos: "images",
    jpg: "jpeg",
    location: "metadata",
    information: "metadata",
    combine: "pdf",
  };
  const words = $derived(
    query
      .toLowerCase()
      .trim()
      .split(/\s+/)
      .filter(
        (w: string) =>
          ![
            "make",
            "a",
            "an",
            "the",
            "to",
            "into",
            "my",
            "file",
            "image",
            "size",
          ].includes(w),
      )
      .map((w: string) => aliases[w] ?? w),
  );
  const visible = $derived(
    registry
      .filter(
        (t) =>
          (!allowed || allowed.includes(t.id)) &&
          (group === "All" || t.group === group) &&
          (filter !== "Favourites" || favourites.includes(t.id)) &&
          (filter !== "Recent" || recent.includes(t.id)) &&
          words.every((word: string) =>
            `${t.title} ${t.description} ${t.keywords}`
              .toLowerCase()
              .includes(word),
          ),
      )
      .sort((a, b) =>
        filter === "Recent" ? recent.indexOf(a.id) - recent.indexOf(b.id) : 0,
      ),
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
    <label for="catalog-query">Find the right tool</label><input
      id="catalog-query"
      type="search"
      bind:value={query}
      placeholder="Search tools, formats or tasks…"
    /><ChoiceSelect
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
  <div class="catalog-grid">
    {#each visible as tool}<article class="catalog-tool">
        <button
          class="catalog-open"
          {disabled}
          onclick={() => select(tool.id)}
          aria-label={tool.title}
        >
          <ToolIcon kind={tool.icon} /><span>
            <strong>{tool.title}</strong><small>{tool.description}</small>
          </span><span class="catalog-arrow" aria-hidden="true">→</span>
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
            stroke-width="1.3"
            aria-hidden="true"
          >
            <path
              d="m10 2 2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8Z"
            />
          </svg>
        </button>
      </article>{:else}<p class="catalog-empty" role="status">
        {filter === "Favourites"
          ? "Star a tool to keep it here."
          : filter === "Recent"
            ? "Tools you use will appear here."
            : "No matching tool. Try a format or a shorter name."}
      </p>{/each}
  </div>
</section>
