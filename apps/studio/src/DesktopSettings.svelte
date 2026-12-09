<script lang="ts">
  import { explain } from "./errors";
  // Desktop settings: notifications, and file-manager entries on Linux.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Preferences = { completed: boolean; batch: boolean; failed: boolean; update: boolean };
  let preferences = $state<Preferences | null>(null);
  let menus = $state<{ supported: boolean; enabled: boolean } | null>(null);
  let blocked = $state(false);
  let problem = $state("");
  const kinds: [keyof Preferences, string][] = [
    ["completed", "Processing completed"],
    ["batch", "Batch completed"],
    ["failed", "Processing failed"],
    ["update", "Update available"],
  ];

  onMount(async () => {
    try {
      const found = await invoke<{ supported: boolean; blocked?: boolean; preferences: Preferences } | null>("notification_get");
      blocked = found?.blocked ?? false;
      preferences = found?.supported ? found.preferences : null;
      menus = await invoke<{ supported: boolean; enabled: boolean } | null>("integration_status");
    } catch {}
  });
  async function toggle(key: keyof Preferences, on: boolean) {
    const next = { ...preferences!, [key]: on };
    problem = "";
    try {
      await invoke("notification_set", { preferences: next });
      preferences = next;
    } catch (e) {
      problem = explain(e);
    }
  }
  async function integrate(on: boolean) {
    problem = "";
    try {
      await invoke("integration_set", { enabled: on });
    } catch (e) {
      problem = explain(e);
    }
    menus = await invoke("integration_status");
  }
</script>

{#if menus?.supported}
  <div class="pref-row">
    <div><strong>File manager menu</strong><p>Adds “Quick actions with Filewirl” for your account: Files (under Scripts) and Dolphin. Needed for the AppImage.</p></div>
    <label class="pref-switch"><input type="checkbox" checked={menus.enabled} onchange={(e) => integrate(e.currentTarget.checked)} /> Add</label>
  </div>
{/if}
{#if preferences}
  <div class="pref-row">
    <div><strong id="pref-notify">Notifications</strong><p>Shown only while Filewirl is not in front. They never include file names.</p>{#if blocked}<p class="pref-note">Turned off for Filewirl Studio in System Settings, Notifications.</p>{/if}</div>
    <div class="pref-actions" role="group" aria-labelledby="pref-notify">
      {#each kinds as [key, label]}
        <label class="pref-switch"><input type="checkbox" checked={preferences[key]} onchange={(e) => toggle(key, e.currentTarget.checked)} /> {label}</label>
      {/each}
    </div>
  </div>
{/if}
{#if problem}<p class="pref-note" role="alert">{problem}</p>{/if}
