<script lang="ts">
  import { noSaving } from "../savings";
  import { invoke } from "@tauri-apps/api/core";
  import SupportNote from "../SupportNote.svelte";
  /*
   * Home: start work quickly. Search or drop files, then the tools this person
   * uses most, the last tasks, something new to try and every file type.
   */
  import ToolSearch, { type Destination } from "../ToolSearch.svelte";
  import OperationIcon, { operationHue } from "../OperationIcon.svelte";
  import type { SearchParams } from "../search";
  import type { HistoryEntry } from "../HistoryWorkspace.svelte";
  import registry from "../toolRegistry.json";
  import { IDEAS, toolPrefs } from "../toolPrefs.svelte";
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
    formats: string[];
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
  /** The newest task gets the detail; the rest are one line each. */
  const [last, ...earlier] = $derived(recent) as [HistoryEntry | undefined, ...HistoryEntry[]];
  const formatsOf = (run: HistoryEntry) => {
    const list = (all: string[]) => all.slice(0, 2).map((f) => f.toUpperCase()).join(", ") + (all.length > 2 ? " +" + (all.length - 2) : "");
    const from = list(run.input_formats), to = list(run.output_formats);
    return !from ? to : !to || from === to ? from : `${from} to ${to}`;
  };
  const size = (bytes: number) => (bytes < 1_000_000 ? `${Math.max(1, Math.round(bytes / 1000))} KB` : bytes < 1e9 ? `${(bytes / 1e6).toFixed(1)} MB` : `${(bytes / 1e9).toFixed(2)} GB`);
  /** Said only when the task really made its files smaller. */
  const saved = (run: HistoryEntry) => (!noSaving.has(run.operation) && !run.failed && !run.cancelled && run.output_bytes > 0 && run.output_bytes < run.input_bytes * 0.95 ? `${size(run.input_bytes - run.output_bytes)} smaller` : "");
  const trouble = (run: HistoryEntry) => (run.cancelled ? "Stopped" : run.failed ? `${run.failed} not saved` : "");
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
  /** The tools this person opens most, filled up with what most people start with. */
  const shown = $derived([...used, ...tools.filter((t: Tool) => !used.includes(t))].slice(0, 9) as Tool[]);
  const [lead, ...others] = $derived(shown);
  const times = (id: string) => toolPrefs.uses[id]?.count ?? 0;
  /** Three tools not used yet. The order moves on every week; opening one only replaces that one. */
  const turn = (Math.floor(Date.now() / 604_800_000) * 3) % IDEAS.length;
  const order = [...IDEAS.slice(turn), ...IDEAS.slice(0, turn)].map((id) => registry.find((t) => t.id === id)).filter((t): t is Tool => !!t);
  const fresh = $derived(order.filter((t) => !shown.includes(t) && !favourites.includes(t) && !toolPrefs.uses[t.id] && !recent.some((r: HistoryEntry) => r.operation === t.id)).slice(0, 3));
  const hue = (tool: Tool) => `--op:${operationHue[tool.icon] ?? "var(--fw-accent)"}`;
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
    <div class="hm-start">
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
    </div>
    <section class="hm-drop" class:hover={dropState === "hover"} aria-label="Add files">
      <div class="hm-drop-art" aria-hidden="true">
        <svg viewBox="0 0 168 120" width="132" height="94" fill="none">
          <g class="art-card art-pdf"><rect x="18" y="26" width="58" height="74" rx="10" transform="rotate(-10 47 63)" /><path d="M32 58h26M32 68h30M32 78h20" transform="rotate(-10 47 63)" /></g>
          <g class="art-card art-image"><rect x="92" y="26" width="58" height="74" rx="10" transform="rotate(10 121 63)" /><path d="m100 84 13-14 9 9 6-6 12 12" transform="rotate(10 121 63)" /><circle cx="132" cy="48" r="5" transform="rotate(10 121 63)" /></g>
          <g class="art-card art-main"><rect x="54" y="12" width="60" height="78" rx="11" /><path d="M84 36v28m-11-11 11 11 11-11" /></g>
        </svg>
      </div>
      <div class="hm-drop-copy">
        <strong>Drop files or a folder</strong>
        <span>Filewirl sorts them by type and shows the tools that fit.</span>
      </div>
      <div class="hm-choose"><button class="choose" onclick={onchoose} disabled={locked}>Choose files</button><button class="secondary" onclick={onfolder} disabled={locked}>Choose a folder</button></div>
      <ul class="hm-formats" aria-label="Supported file types">{#each formats as format (format)}<li>{format}</li>{/each}</ul>
    </section>
  </section>
  {#if error}<div role="alert" class="error">{error}</div>{/if}

  <section class="hm-tools" aria-labelledby="home-tools">
    <div class="hm-head">
      <div><h2 id="home-tools">{used.length ? "Most used" : "Popular tools"}</h2><p>{used.length ? "Follows what you open, on this computer only." : "Good places to start. This changes to the tools you use most."}</p></div>
      <button class="text-link" onclick={() => onnavigate("all")} disabled={locked}>All {totalTools} tools</button>
    </div>
    <ul class="hm-bento">
      {#if lead}
        <li class="lead">
          <button class="hm-lead" style={hue(lead)} onclick={() => onopentool(lead.id)} disabled={locked}>
            <span class="hm-lead-art" aria-hidden="true"><OperationIcon kind={lead.icon} size={150} /></span>
            <OperationIcon kind={lead.icon} size={56} />
            <strong>{lead.title}</strong>
            <small>{lead.description}</small>
            <span class="hm-lead-foot">{#if times(lead.id) > 1}<span class="hm-count">Opened {times(lead.id)} times</span>{/if}<span class="hm-open">Open{@render go()}</span></span>
          </button>
        </li>
      {/if}
      {#each others as tool (tool.id)}
        <li>
          <button class="hm-tile" style={hue(tool)} onclick={() => onopentool(tool.id)} disabled={locked} title={tool.description}>
            <OperationIcon kind={tool.icon} size={40} />
            <strong>{tool.title}</strong>
            <small>{tool.description}</small>
          </button>
        </li>
      {/each}
    </ul>
    <section class="hm-favourites" aria-labelledby="home-fav">
      <h3 id="home-fav">Favourites</h3>
      {#if favourites.length}
        <ul class="hm-quick">{#each favourites.slice(0, 10) as tool (tool.id)}<li>{@render quick(tool)}</li>{/each}</ul>
      {:else}
        <p class="hm-hint">Choose the star beside a tool in <button class="text-link" onclick={() => onnavigate("all")} disabled={locked}>All tools</button> to keep it here.</p>
      {/if}
    </section>
  </section>

  <div class="hm-pair" class:single={!last}>
    {#if last}
      <section class="hm-recent" aria-labelledby="home-recent">
        <div class="hm-head"><h2 id="home-recent">Continue</h2><button class="text-link" onclick={() => onnavigate("history")} disabled={locked}>All activity</button></div>
        <article class="hm-last" style={`--op:${operationHue[iconFor(last.operation)] ?? "var(--fw-accent)"}`}>
          <OperationIcon kind={iconFor(last.operation)} size={44} />
          <div class="hm-last-text">
            <strong>{last.title}</strong>
            <p>{plural(last.files, "file", "files")}{formatsOf(last) ? ` · ${formatsOf(last)}` : ""} · {relativeTime(last.at_ms)}</p>
            {#if last.outputs.length}<p class="hm-last-file" title={last.outputs[0].name}>{last.outputs[0].name}{#if last.outputs.length > 1}<span>{` and ${last.outputs.length - 1} more`}</span>{/if}</p>{/if}
          </div>
          {#if trouble(last)}<span class="hm-tag warn">{trouble(last)}</span>{:else if saved(last)}<span class="hm-tag good">{saved(last)}</span>{/if}
          <div class="hm-last-actions">
            <button class="choose" onclick={() => onrepeat(last)} disabled={locked} aria-label={`Use ${last.title} again, ${plural(last.files, "file", "files")} processed ${relativeTime(last.at_ms)}`}>Use again</button>
            {#if openable(last) >= 0}
              <button class="secondary" onclick={() => open(last, "history_open")} disabled={locked}>Open result</button>
              <button class="secondary" onclick={() => open(last, "history_reveal")} disabled={locked}>Show in folder</button>
            {/if}
          </div>
          {#if problem}<p class="hm-problem" role="alert">{problem}</p>{/if}
        </article>
        {#if earlier.length}
          <ul class="hm-rows">
            {#each earlier as run (run.id)}
              <li>
                <button class="hm-row" onclick={() => onrepeat(run)} disabled={locked} aria-label={`Use ${run.title} again, ${plural(run.files, "file", "files")} processed ${relativeTime(run.at_ms)}`}>
                  <OperationIcon kind={iconFor(run.operation)} size={30} />
                  <span class="hm-row-text"><strong>{run.title}</strong><small>{plural(run.files, "file", "files")}{formatsOf(run) ? ` · ${formatsOf(run)}` : ""}</small></span>
                  {#if trouble(run)}<span class="hm-tag warn">{trouble(run)}</span>{/if}
                  <span class="hm-row-when">{relativeTime(run.at_ms)}</span>
                  <span class="hm-row-go" aria-hidden="true">Use again</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}

    {#if fresh.length}
      <section class="hm-new" aria-labelledby="home-new">
        <div class="hm-head"><h2 id="home-new">Something new to try</h2><span class="hm-note">Changes every week</span></div>
        <ul>
          {#each fresh as tool (tool.id)}
            <li><button class="hm-idea" style={hue(tool)} onclick={() => onopentool(tool.id)} disabled={locked}>
              <OperationIcon kind={tool.icon} size={38} />
              <span><strong>{tool.title}</strong><small>{tool.description}</small></span>
              {@render go()}
            </button></li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>

  <section aria-labelledby="home-types">
    <div class="hm-head"><h2 id="home-types">Explore by file type</h2></div>
    <ul class="hm-types">
      {#each families as family (family.to)}
        <li>
          <button class={`hm-type family-${family.to}`} style={`--op:${operationHue[family.icon] ?? "var(--fw-accent)"}`} onclick={() => onnavigate(family.to)} disabled={locked} title={family.sample}>
            <OperationIcon kind={family.icon} size={36} />
            <span class="hm-type-text"><strong>{family.title}</strong><small>{family.sample}</small></span>
            <span class="hm-type-count">{plural(family.count, "tool", "tools")}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>

  <ul class="hm-promises" aria-label="How Filewirl handles your files">
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10a7 7 0 1 0 14 0 7 7 0 0 0-14 0M3.5 7.5h13M3.5 12.5h13M10 3c-2.2 2-2.2 12 0 14M10 3c2.2 2 2.2 12 0 14" /><path d="m3 3 14 14" /></svg><span><strong>Works offline</strong> Nothing is uploaded.</span></li>
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="3" width="9" height="12" rx="2" /><path d="M7 17h7a2 2 0 0 0 2-2V7" /></svg><span><strong>Originals untouched</strong> Results are new copies.</span></li>
    <li><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 2.8 4 5v4.6c0 3.7 2.5 6.4 6 7.6 3.5-1.2 6-3.9 6-7.6V5z" /><path d="m7.4 10 1.8 1.8 3.5-3.6" /></svg><span><strong>Private history</strong> Kept only on this computer.</span></li>
  </ul>
</div>

<SupportNote ready={!locked && recent.some((run: HistoryEntry) => !run.failed && !run.cancelled)} />

{#snippet quick(tool: Tool)}
  <button class="hm-quick-tool" style={`--op:${operationHue[tool.icon] ?? "var(--fw-accent)"}`} onclick={() => onopentool(tool.id)} disabled={locked}><OperationIcon kind={tool.icon} size={28} /><span>{tool.title}</span></button>
{/snippet}

{#snippet go()}
  <svg class="hm-go" viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.500 8h9M8.500 4l4 4-4 4" /></svg>
{/snippet}
