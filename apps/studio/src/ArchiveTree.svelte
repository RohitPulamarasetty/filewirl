<script lang="ts">
  import { formatBytes } from "./pdfPages";

  /** `entries` are the engine's listing: a path (folders end in "/") and its size in bytes. */
  let { entries, picked = $bindable([]), disabled = false }: { entries: [string, string][]; picked?: string[]; disabled?: boolean } = $props();

  type Node = { path: string; name: string; size: number; files: number; folder: boolean; children: Node[] };

  const tree = $derived.by(() => {
    const root: Node = { path: "", name: "", size: 0, files: 0, folder: true, children: [] };
    const seen = new Map<string, Node>([["", root]]);
    for (const [raw, size] of entries) {
      const folder = raw.endsWith("/");
      const parts = raw.replace(/\/$/, "").split("/");
      let parent = root;
      for (let i = 0; i < parts.length; i++) {
        const path = parts.slice(0, i + 1).join("/");
        const leaf = i === parts.length - 1 && !folder;
        let node = seen.get(path);
        if (!node) {
          node = { path, name: parts[i], size: 0, files: 0, folder: !leaf, children: [] };
          seen.set(path, node);
          parent.children.push(node);
        }
        if (!folder) {
          node.size += Number(size);
          if (!leaf) node.files += 1;
        }
        parent = node;
      }
      if (!folder) {
        root.size += Number(size);
        root.files += 1;
      }
    }
    const sort = (n: Node) => {
      n.children.sort((a, b) => Number(b.folder) - Number(a.folder) || a.name.localeCompare(b.name));
      n.children.forEach(sort);
    };
    sort(root);
    return root;
  });

  let open = $state<string[]>([]);
  let query = $state("");
  const needle = $derived(query.trim().toLowerCase());
  const LIMIT = 500;
  /** Only open folders are drawn, and no more than the limit. A search lists matches from every folder. */
  const rows = $derived.by(() => {
    const out: { node: Node; depth: number }[] = [];
    if (needle) {
      const find = (n: Node) => {
        for (const node of n.children) {
          if (out.length > LIMIT) return;
          if (node.name.toLowerCase().includes(needle)) out.push({ node, depth: 0 });
          find(node);
        }
      };
      find(tree);
      return out;
    }
    const walk = (n: Node, depth: number) => {
      for (const node of n.children) {
        if (out.length > LIMIT) return;
        out.push({ node, depth });
        if (node.folder && open.includes(node.path)) walk(node, depth + 1);
      }
    };
    walk(tree, 0);
    return out;
  });
  const covered = (path: string) => picked.some((p) => path.startsWith(p + "/"));
  function toggle(path: string, on: boolean) {
    // A chosen folder already includes what is inside it.
    picked = on ? [...picked.filter((p) => !p.startsWith(path + "/")), path] : picked.filter((p) => p !== path);
  }
</script>

<p class="help">{tree.files} {tree.files === 1 ? "file" : "files"} · {formatBytes(tree.size)} unpacked. Tick items to extract only those.</p>
{#if entries.length > 8}<input class="archive-find" type="search" aria-label="Find in the archive" placeholder="Find a file or folder…" bind:value={query} />{/if}
{#if needle && !rows.length}<p class="help" role="status">Nothing in this archive has that name.</p>{/if}
<div class="archive-head" aria-hidden="true"><span>Name</span><span>{picked.length ? `${picked.length} chosen` : "All included"} · Size</span></div>
<ul class="archive-tree" aria-label="Contents of the archive">
  {#each rows.slice(0, LIMIT) as { node, depth } (node.path)}
    <li class:on={picked.includes(node.path) || covered(node.path)} style={`padding-left: ${depth * 18 + 4}px`}>
      {#if node.folder && !needle}
        <button class="twist" aria-expanded={open.includes(node.path)} aria-label={`${open.includes(node.path) ? "Close" : "Open"} folder ${node.name}`} onclick={() => (open = open.includes(node.path) ? open.filter((p) => p !== node.path) : [...open, node.path])}>{open.includes(node.path) ? "▾" : "▸"}</button>
      {:else}<span class="twist" aria-hidden="true"></span>{/if}
      <label>
        <input type="checkbox" checked={picked.includes(node.path) || covered(node.path)} disabled={disabled || covered(node.path)} onchange={(e) => toggle(node.path, e.currentTarget.checked)} />
        <svg class="glyph" class:folder={node.folder} viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" aria-hidden="true">{#if node.folder}<path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h2.6l1.4 1.5h5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z"/>{:else}<path d="M4 2.5h5l3 3V13a.5.5 0 0 1-.5.5h-7.5A.5.5 0 0 1 3.5 13V3a.5.5 0 0 1 .5-.5zM9 2.5V6h3"/>{/if}</svg>
        <span>{needle ? node.path : node.name}{node.folder ? "/" : ""}</span>
      </label>
      <small>{formatBytes(node.size)}</small>
    </li>
  {/each}
</ul>
{#if rows.length > LIMIT}<p class="help">Only the first {LIMIT} rows are shown. Tick a folder to take everything in it.</p>{/if}

<style>
  .archive-find { width: 100%; margin: 0 0 8px; }
  .archive-tree li { border-radius: var(--r-xs, 6px); transition: background var(--t-quick, 120ms); min-height: 34px; }
  .archive-tree li:hover { background: var(--hover); }
  .archive-tree li.on { background: color-mix(in srgb, var(--fw-accent) 9%, transparent); }
  .glyph { flex: none; margin-inline: 2px 6px; color: var(--fw-muted); }
  .glyph.folder { color: var(--fw-accent); }
  .archive-tree small { font-variant-numeric: tabular-nums; }
  .archive-head { display: flex; justify-content: space-between; padding: 6px 4px; margin-bottom: 2px; border-bottom: 1px solid var(--card-border); color: var(--fw-muted); font-size: var(--t-xs); font-weight: 600; letter-spacing: .02em; }
</style>
