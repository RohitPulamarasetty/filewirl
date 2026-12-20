<script lang="ts">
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
    toolsHeading,
    families,
    recent,
    release,
    error,
    totalTools,
    relativeTime,
    onchoose,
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
    toolsHeading: string;
    families: Family[];
    recent: HistoryEntry[];
    release: { name: string; tag: string; current?: string } | null;
    error: string;
    totalTools: number;
    relativeTime: (ms: number) => string;
    onchoose: () => void;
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

  <header class="hm-intro">
    <div>
      <h1 id="home-title" tabindex="-1">What would you like to do?</h1>
      <p>{totalTools} tools for images, documents, media and data. Everything runs on this computer, and your originals stay untouched.</p>
    </div>
    <span class="hm-status" title="Nothing is uploaded and no account is needed"><span class="hm-dot" aria-hidden="true"></span>Offline · Private</span>
  </header>

  <section class="hm-start" class:hover={dropState === "hover"} aria-label="Start a task">
    <div class="hm-search"><ToolSearch bind:query bind:input disabled={locked} selected={selectedFormats} {onselect} {onnavigate} /></div>
    <div class="hm-try" role="group" aria-label="Example requests">
      <span aria-hidden="true">Try</span>
      {#each tryRequests as request (request)}<button class="try-chip" onclick={() => ontry(request)} disabled={locked}>{request}</button>{/each}
    </div>
    <div class="hm-drop" aria-label="Add files">
      <span class="hm-drop-icon" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12 15V4m0 0L8 8m4-4 4 4M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3" /></svg>
      </span>
      <div class="hm-drop-copy">
        <strong>{dropState === "hover" ? `Drop ${dropCount === 1 ? "it" : `${dropCount} files`} to see what you can do` : "Drop files anywhere in this window"}</strong>
        <span>We sort them by type and suggest the right tools.</span>
      </div>
      <ul class="hm-formats" aria-label="Supported file types">{#each formats as format (format)}<li>{format}</li>{/each}</ul>
      <button class="choose" onclick={onchoose} disabled={locked}>Choose files</button>
    </div>
  </section>
  {#if error}<div role="alert" class="error">{error}</div>{/if}

  <div class="hm-grid">
    <div class="hm-main">
      <section aria-labelledby="home-recent">
        <div class="hm-head"><h2 id="home-recent">Continue</h2>{#if recent.length}<button class="text-link" onclick={() => onnavigate("history")} disabled={locked}>View history</button>{/if}</div>
        {#if recent.length}
          <ul class="hm-rows">
            {#each recent as run (run.id)}
              <li>
                <button class="hm-row" onclick={() => onrepeat(run)} disabled={locked} aria-label={`Use ${run.title} again, ${plural(run.files, "file", "files")} processed ${relativeTime(run.at_ms)}`}>
                  <OperationIcon kind={iconFor(run.operation)} size={32} />
                  <span class="hm-row-text"><strong>{run.title}</strong><small>{plural(run.files, "file", "files")} · {relativeTime(run.at_ms)}</small></span>
                  <span class="hm-row-go" aria-hidden="true">Use again</span>
                </button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="hm-empty">Files you process show up here, so you can repeat a task in one click. History stays on this computer.</p>
        {/if}
      </section>

      <section aria-labelledby="home-tools">
        <div class="hm-head"><h2 id="home-tools">{toolsHeading}</h2></div>
        <ul class="hm-tiles">
          {#each tools as tool (tool.id)}
            <li>
              <button class="hm-tile" style={`--op:${operationHue[tool.icon] ?? "var(--fw-accent)"}`} onclick={() => onopentool(tool.id)} disabled={locked}>
                <OperationIcon kind={tool.icon} size={34} />
                <span class="hm-tile-text"><strong>{tool.title}</strong><small>{tool.description}</small></span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    </div>

    <nav class="hm-side" aria-labelledby="home-types">
      <div class="hm-head"><h2 id="home-types">Browse by type</h2><button class="text-link" onclick={() => onnavigate("all")} disabled={locked}>All {totalTools}</button></div>
      <ul class="hm-types">
        {#each families as family (family.to)}
          <li>
            <button class={`hm-type family-${family.to}`} onclick={() => onnavigate(family.to)} disabled={locked} title={family.sample}>
              <OperationIcon kind={family.icon} size={28} />
              <span class="hm-type-text"><strong>{family.title}</strong><small>{family.sample}</small></span>
              <span class="hm-count">{family.count}</span>
            </button>
          </li>
        {/each}
      </ul>
    </nav>
  </div>
</div>
