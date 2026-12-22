<script lang="ts">
  import SupportNote from "../SupportNote.svelte";
  /*
   * Home: start work quickly. One search, one drop target, then what the person
   * actually does next - continue a recent task, reuse favourite tools, or browse
   * by file type. No tool is repeated in two sections.
   */
  import ToolSearch, { type Destination } from "../ToolSearch.svelte";
  import OperationIcon, { operationHue } from "../OperationIcon.svelte";
  import type { SearchParams } from "../search";
  import type { HistoryEntry } from "../HistoryWorkspace.svelte";
  import registry from "../toolRegistry.json";
  type Tool = (typeof registry)[number];
  type Family = { to: Destination; title: string; icon: string; sample: string; count: number };

  let {
    query = $bindable(""),
    input = $bindable<HTMLInputElement | undefined>(),
    locked,
    selectedFormats,
    dropState,
    dropCount,
    formats,
    tryRequests,
    tools,
    favourites,
    families,
    recent,
    release,
    error,
    totalTools,
    relativeTime,
    onchoose,
    onfolder,
    onselect,
    onnavigate,
    ontry,
    onopentool,
    onrepeat,
    onupdate,
    onremind,
    ondismiss,
  } = $props<{
    query: string;
    input: HTMLInputElement | undefined;
    locked: boolean;
    selectedFormats: string[];
    dropState: "idle" | "hover" | "loading";
    dropCount: number;
    formats: string[];
    tryRequests: string[];
    tools: Tool[];
    favourites: Tool[];
    families: Family[];
    recent: HistoryEntry[];
    release: { name: string; tag: string; current?: string } | null;
    error: string;
    totalTools: number;
    relativeTime: (ms: number) => string;
    onchoose: () => void;
    onfolder: () => void;
    onselect: (id: string, params?: SearchParams) => void;
    onnavigate: (to: Destination, query?: string) => void;
    ontry: (request: string) => void;
    onopentool: (id: string) => void;
    onrepeat: (entry: HistoryEntry) => void;
    onupdate: () => void;
    onremind: () => void;
    ondismiss: (tag: string) => void;
  }>();
  const iconFor = (id: string) => registry.find((t) => t.id === id)?.icon ?? "convert";
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

<div class="home">
  {#if release}
    <section class="update-note" aria-label="Update available">
      <span class="update-dot" aria-hidden="true"></span>
      <p><strong>{release.name}</strong> is available. You have {release.current}.</p>
      <button class="primary" onclick={onupdate}>View update</button>
      <button class="secondary" onclick={onremind}>Remind me later</button>
      <button class="close-note" aria-label="Hide this update notice" onclick={() => ondismiss(release.tag)}>×</button>
    </section>
  {/if}

  <section class="hm-hero" class:hover={dropState === "hover"} aria-labelledby="home-title">
    <div class="hm-aurora" aria-hidden="true"><i></i><i></i><i></i></div>
    <p class="hm-eyebrow"><span class="hm-dot" aria-hidden="true"></span>Offline · Private · Free</p>
    <h1 id="home-title" tabindex="-1">What would you like to do?</h1>
    <p class="hm-lede">
      {#if dropState === "hover"}Drop {dropCount === 1 ? "it" : `${dropCount} files`} to see what you can do.{:else}Describe a task, drop your files or pick a tool. Everything runs on this computer, and your originals stay untouched.{/if}
    </p>
    <div class="hm-search"><ToolSearch bind:query bind:input disabled={locked} selected={selectedFormats} {onselect} {onnavigate} /></div>
    <div class="hm-try" role="group" aria-label="Example requests">
      <span aria-hidden="true">Try</span>
      {#each tryRequests as request (request)}<button class="try-chip" onclick={() => ontry(request)} disabled={locked}>{request}</button>{/each}
    </div>
  </section>
  {#if error}<div role="alert" class="error">{error}</div>{/if}

  <div class="hm-row2">
    <section class="hm-continue" aria-labelledby="home-recent">
      <div class="hm-head"><h2 id="home-recent">Continue</h2>{#if recent.length}<button class="text-link" onclick={() => onnavigate("history")} disabled={locked}>All activity</button>{/if}</div>
      {#if recent.length}
        <ul class="hm-rows">
          {#each recent as run (run.id)}
            <li>
              <button class="hm-row" onclick={() => onrepeat(run)} disabled={locked} aria-label={`Use ${run.title} again, ${plural(run.files, "file", "files")} processed ${relativeTime(run.at_ms)}`}>
                <OperationIcon kind={iconFor(run.operation)} size={34} />
                <span class="hm-row-text"><strong>{run.title}</strong><small>{plural(run.files, "file", "files")} · {relativeTime(run.at_ms)}</small></span>
                <span class="hm-row-go" aria-hidden="true">Use again <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3.5 10.5 8 6 12.5" /></svg></span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <div class="hm-empty">
          <svg viewBox="0 0 48 48" width="40" height="40" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="24" cy="24" r="16" /><path d="M24 15v9l6 4" /></svg>
          <p><strong>Nothing yet</strong>Tasks you run appear here so you can repeat them in one click. History stays on this computer.</p>
        </div>
      {/if}
    </section>

    <section class="hm-drop" aria-label="Add files">
      <div class="hm-drop-art" aria-hidden="true">
        <svg viewBox="0 0 168 120" width="132" height="94" fill="none">
          <g class="art-card art-pdf"><rect x="18" y="26" width="58" height="74" rx="10" transform="rotate(-10 47 63)" /><path d="M32 58h26M32 68h30M32 78h20" transform="rotate(-10 47 63)" /></g>
          <g class="art-card art-image"><rect x="92" y="26" width="58" height="74" rx="10" transform="rotate(10 121 63)" /><path d="m100 84 13-14 9 9 6-6 12 12" transform="rotate(10 121 63)" /><circle cx="132" cy="48" r="5" transform="rotate(10 121 63)" /></g>
          <g class="art-card art-main"><rect x="54" y="12" width="60" height="78" rx="11" /><path d="M84 36v28m-11-11 11 11 11-11" /></g>
        </svg>
      </div>
      <div class="hm-drop-copy">
        <strong>Drop files or a folder</strong>
        <span>We sort files by type and suggest the right tools.</span>
      </div>
      <div class="hm-choose"><button class="choose" onclick={onchoose} disabled={locked}>Choose files</button><button class="secondary" onclick={onfolder} disabled={locked}>Choose a folder</button></div>
      <ul class="hm-formats" aria-label="Supported file types">{#each formats as format (format)}<li>{format}</li>{/each}</ul>
    </section>
  </div>

  {#if favourites.length}
    <section aria-labelledby="home-fav">
      <div class="hm-head"><h2 id="home-fav">Favourites</h2></div>
      <ul class="hm-chips">
        {#each favourites as tool (tool.id)}
          <li><button class="hm-chip" style={`--op:${operationHue[tool.icon] ?? "var(--fw-accent)"}`} onclick={() => onopentool(tool.id)} disabled={locked}><OperationIcon kind={tool.icon} size={22} />{tool.title}</button></li>
        {/each}
      </ul>
    </section>
  {/if}

  <section aria-labelledby="home-tools">
    <div class="hm-head"><h2 id="home-tools">Popular tools</h2></div>
    <ul class="hm-tiles">
      {#each tools as tool (tool.id)}
        <li>
          <button class="hm-tile" style={`--op:${operationHue[tool.icon] ?? "var(--fw-accent)"}`} onclick={() => onopentool(tool.id)} disabled={locked}>
            <OperationIcon kind={tool.icon} size={38} />
            <span class="hm-tile-text"><strong>{tool.title}</strong><small>{tool.description}</small></span>
          </button>
        </li>
      {/each}
    </ul>
  </section>

  <section aria-labelledby="home-types">
    <div class="hm-head"><h2 id="home-types">Explore by file type</h2><button class="text-link" onclick={() => onnavigate("all")} disabled={locked}>All {totalTools} tools</button></div>
    <ul class="hm-types">
      {#each families as family (family.to)}
        <li>
          <button class={`hm-type family-${family.to}`} onclick={() => onnavigate(family.to)} disabled={locked} title={family.sample}>
            <OperationIcon kind={family.icon} size={32} />
            <span class="hm-type-text"><strong>{family.title}</strong><small>{plural(family.count, "tool", "tools")}</small></span>
          </button>
        </li>
      {/each}
    </ul>
  </section>

  <SupportNote ready={!locked && recent.some((run: HistoryEntry) => !run.failed && !run.cancelled)} />

  <ul class="hm-promises" aria-label="How Filewirl handles your files">
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10a7 7 0 1 0 14 0 7 7 0 0 0-14 0M3.5 7.5h13M3.5 12.5h13M10 3c-2.2 2-2.2 12 0 14M10 3c2.2 2 2.2 12 0 14" /><path d="m3 3 14 14" /></svg><span><strong>Works offline</strong> Nothing is uploaded.</span></li>
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="3" width="9" height="12" rx="2" /><path d="M7 17h7a2 2 0 0 0 2-2V7" /></svg><span><strong>Originals untouched</strong> Results are new copies.</span></li>
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 2.8 4 5v4.6c0 3.7 2.5 6.4 6 7.6 3.5-1.2 6-3.9 6-7.6V5z" /><path d="m7.4 10 1.8 1.8 3.5-3.6" /></svg><span><strong>Private history</strong> Kept only on this computer.</span></li>
  </ul>
</div>
