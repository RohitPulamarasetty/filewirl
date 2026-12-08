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
  const LIMIT = 500;
  /** Only open folders are drawn, and no more than the limit. */
  const rows = $derived.by(() => {
    const out: { node: Node; depth: number }[] = [];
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
<ul class="archive-tree" aria-label="Contents of the archive">
  {#each rows.slice(0, LIMIT) as { node, depth } (node.path)}
    <li style={`padding-left: ${depth * 18}px`}>
      {#if node.folder}
        <button class="twist" aria-expanded={open.includes(node.path)} aria-label={`${open.includes(node.path) ? "Close" : "Open"} folder ${node.name}`} onclick={() => (open = open.includes(node.path) ? open.filter((p) => p !== node.path) : [...open, node.path])}>{open.includes(node.path) ? "▾" : "▸"}</button>
      {:else}<span class="twist" aria-hidden="true"></span>{/if}
      <label>
        <input type="checkbox" checked={picked.includes(node.path) || covered(node.path)} disabled={disabled || covered(node.path)} onchange={(e) => toggle(node.path, e.currentTarget.checked)} />
        <span>{node.name}{node.folder ? "/" : ""}</span>
      </label>
      <small>{formatBytes(node.size)}</small>
    </li>
  {/each}
</ul>
{#if rows.length > LIMIT}<p class="help">Only the first {LIMIT} rows are shown. Tick a folder to take everything in it.</p>{/if}
