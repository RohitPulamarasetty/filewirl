<script lang="ts">
  /* Identity of the open tool, with room for tool-level actions on the right. */
  import type { Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import OperationIcon from "../OperationIcon.svelte";
  let { icon, title, description, actions }: { icon: string; title: string; description: string; actions?: Snippet } = $props();
  let problem = $state("");
  async function guide() {
    problem = "";
    try { await invoke("open_tool_guide", { name: title }); }
    catch (e) { problem = typeof e === "string" ? e : "Your browser could not open."; }
  }
</script>

<header class="tw-header" title={description}>
  <span class="tw-header-icon"><OperationIcon kind={icon} size={40} /></span>
  <div class="tw-header-text">
    <h1 tabindex="-1">{title}</h1>
    {#if problem}<p class="tw-guide-problem" role="alert">{problem}</p>{:else}<p>{description}</p>{/if}
  </div>
  <button type="button" class="tw-guide" onclick={guide} aria-label={`Guide to ${title}, opens in your browser`} title="Open this tool's guide in your browser">
    <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="6.2" /><path d="M6.2 6.2a1.9 1.9 0 1 1 2.6 2c-.6.3-.8.6-.8 1.2M8 11.6v.1" /></svg><span>Guide</span>
  </button>
  {#if actions}<div class="tw-header-actions">{@render actions()}</div>{/if}
</header>
