<script lang="ts">
  /*
   * Home: say what you want, or bring files. Below that, the tools this person
   * uses, what they made last and a way into every kind of file.
   */
  import { invoke } from "@tauri-apps/api/core";
  import SupportNote from "../SupportNote.svelte";
  import Orbit from "../Orbit.svelte";
  import ToolSearch, { type Destination } from "../ToolSearch.svelte";
  import OperationIcon from "../OperationIcon.svelte";
  import { noSaving } from "../savings";
  import { shelfOf, shelfOfId } from "../shelves";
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
    tryRequests,
    tools,
    used,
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
    tryRequests: string[];
    tools: Tool[];
    used: Tool[];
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
  const plural = (n: number, one: string, many: string) => `${n.toLocaleString()} ${n === 1 ? one : many}`;
  const formatsOf = (run: HistoryEntry) => {
    const list = (all: string[]) => all.slice(0, 2).map((f) => f.toUpperCase()).join(", ") + (all.length > 2 ? " +" + (all.length - 2) : "");
    const from = list(run.input_formats), to = list(run.output_formats);
    return !from ? to : !to || from === to ? from : `${from} to ${to}`;
  };
  const size = (bytes: number) => (bytes < 1_000_000 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : bytes < 1e9 ? `${(bytes / 1e6).toFixed(1)} MB` : `${(bytes / 1e9).toFixed(2)} GB`);
  /** Said only when the task really made its files smaller. */
  const saved = (run: HistoryEntry) => (!noSaving.has(run.operation) && !run.failed && !run.cancelled && run.output_bytes > 0 && run.output_bytes < run.input_bytes * 0.95 ? `${size(run.input_bytes - run.output_bytes)} smaller` : "");
  const trouble = (run: HistoryEntry) => (run.cancelled ? "Stopped" : run.failed ? `${run.failed} not saved` : "");
  /** What came out of a run: its first file, or what happened instead. */
  const made = (run: HistoryEntry) => (run.outputs.length ? run.outputs[0].name + (run.outputs.length > 1 ? ` and ${run.outputs.length - 1} more` : "") : [plural(run.files, "file", "files"), formatsOf(run)].filter(Boolean).join(", "));
  const about = (run: HistoryEntry) => `${run.title}, ${plural(run.files, "file", "files")} processed ${relativeTime(run.at_ms)}`;
  /** A saved file that is still where it was put. */
  const openable = (run: HistoryEntry) => run.outputs.findIndex((o) => o.available);
  let problem = $state("");
  async function open(run: HistoryEntry, command: "history_open" | "history_reveal") {
    problem = "";
    try {
      await invoke(command, { id: run.id, index: openable(run) });
    } catch (e) {
      problem = String(e);
    }
  }
  /** Starred tools stay first, then what this person opens most, then common starting points. */
  const shown = $derived([...new Set([...favourites, ...used, ...tools])].slice(0, Math.max(8, favourites.length)) as Tool[]);
  const own = $derived(favourites.length + used.length > 0);
</script>

<div class="home">
  {#if release}
    <section class="update-note" aria-label="Update available">
      <p><strong>{release.name}</strong> is available. You have {release.current}.</p>
      <button class="text-link" onclick={onupdate}>View update</button>
      <button class="text-link quiet" onclick={onremind}>Remind me later</button>
      <button class="icon-button" aria-label="Hide this update notice" title="Hide" onclick={() => ondismiss(release.tag)}>{@render glyph("m4 4 8 8M12 4l-8 8")}</button>
    </section>
  {/if}

  <header class="home-start">
    <h1 id="home-title" tabindex="-1">What would you like to do?</h1>
    <div class="home-search"><ToolSearch bind:query bind:input disabled={locked} selected={selectedFormats} {onselect} {onnavigate} /></div>
    <div class="home-try" role="group" aria-label="Example requests">
      <span aria-hidden="true">For example</span>
      {#each tryRequests as request (request)}<button onclick={() => ontry(request)} disabled={locked}>{request}</button>{/each}
    </div>
  </header>

  <section class="home-drop" class:hover={dropState === "hover"} aria-label="Add files">
    <Orbit state={dropState} width={168} />
    <div>
      <h2>{dropState === "hover" ? (dropCount === 1 ? "Drop it here" : `Drop ${dropCount} files here`) : "Or start with your files"}</h2>
      <p>Drop files or a folder anywhere in this window. You’ll see the tools that open them.</p>
      <div class="home-choose"><button class="primary" onclick={onchoose} disabled={locked}>Choose files</button><button class="secondary" onclick={onfolder} disabled={locked}>Choose a folder</button></div>
    </div>
  </section>
  {#if error}<div role="alert" class="error">{error}</div>{/if}

  <div class="home-columns" class:single={!recent.length}>
    <section aria-labelledby="home-tools">
      <div class="home-head">
        <h2 id="home-tools">{own ? "Your tools" : "Popular tools"}</h2>
        <button class="text-link" onclick={() => onnavigate("all")} disabled={locked}>All {totalTools} tools</button>
      </div>
      <ul class="home-tools">
        {#each shown as tool (tool.id)}
          <li>
            <button onclick={() => onopentool(tool.id)} disabled={locked} title={tool.description}>
              <OperationIcon kind={tool.icon} family={shelfOf(tool)} size={26} />
              <strong>{tool.title}</strong>
              {#if favourites.includes(tool)}<svg class="starred" viewBox="0 0 20 20" width="14" height="14" fill="currentColor" role="img" aria-label="Favourite"><path d="m10 2.6 2.3 4.7 5.2.8-3.8 3.6.9 5.2-4.6-2.4-4.6 2.4.9-5.2-3.8-3.6 5.2-.8Z" /></svg>{/if}
            </button>
          </li>
        {/each}
      </ul>
    </section>

    {#if recent.length}
      <section aria-labelledby="home-recent">
        <div class="home-head">
          <h2 id="home-recent">Recent work</h2>
          <button class="text-link" onclick={() => onnavigate("history")} disabled={locked}>All history</button>
        </div>
        <ul class="home-recent">
          {#each recent as run (run.id)}
            <li>
              <OperationIcon kind={iconFor(run.operation)} family={shelfOfId(run.operation)} size={26} />
              <div class="home-run">
                <strong title={made(run)}>{made(run)}</strong>
                <p>{run.title}<span>{relativeTime(run.at_ms)}</span>{#if trouble(run)}<span class="warn">{trouble(run)}</span>{:else if saved(run)}<span class="good">{saved(run)}</span>{/if}</p>
              </div>
              <div class="home-run-actions">
                {#if openable(run) >= 0}
                  <button class="icon-button" aria-label={`Open result of ${about(run)}`} title="Open result" onclick={() => open(run, "history_open")} disabled={locked}>{@render glyph("M6.5 3.500H4A1.5 1.5 0 0 0 2.5 5v7A1.5 1.5 0 0 0 4 13.500h7a1.5 1.5 0 0 0 1.5-1.500V9.500M9.5 2.500h4v4M13 3 7.5 8.5")}</button>
                  <button class="icon-button" aria-label={`Show result of ${about(run)} in its folder`} title="Show in folder" onclick={() => open(run, "history_reveal")} disabled={locked}>{@render glyph("M2 4.500A1.5 1.5 0 0 1 3.5 3h2.600l1.4 1.500h5A1.5 1.5 0 0 1 14 6v5.500a1.5 1.5 0 0 1-1.5 1.500h-9A1.5 1.5 0 0 1 2 11.500z")}</button>
                {/if}
                <button class="secondary small" onclick={() => onrepeat(run)} disabled={locked} aria-label={`Use ${about(run)} again`}>Use again</button>
              </div>
            </li>
          {/each}
        </ul>
        {#if problem}<p class="home-problem" role="alert">{problem}</p>{/if}
      </section>
    {/if}
  </div>

  <section aria-labelledby="home-types">
    <div class="home-head"><h2 id="home-types">Browse by file type</h2></div>
    <ul class="home-types">
      {#each families as family (family.to)}
        <li>
          <button data-family={family.to} onclick={() => onnavigate(family.to)} disabled={locked}>
            <OperationIcon kind={family.icon} family={family.to} size={26} />
            <span><strong>{family.title}</strong><small>{family.sample}</small></span>
            <span class="home-count" title={plural(family.count, "tool", "tools")}>{family.count}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
</div>

<SupportNote ready={!locked && recent.some((run: HistoryEntry) => !run.failed && !run.cancelled)} />

{#snippet glyph(d: string)}
  <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>
{/snippet}
