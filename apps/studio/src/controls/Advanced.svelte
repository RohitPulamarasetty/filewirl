<!-- Settings most people never need, closed until asked for. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  let { label = "Advanced", open = $bindable(false), children }: { label?: string; open?: boolean; children: Snippet } = $props();
</script>

<details class="edit-disclosure" bind:open>
  <summary>{label}</summary>
  {@render children()}
</details>
