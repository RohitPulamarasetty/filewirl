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
  let saving = $state(false);
  const kinds: [keyof Preferences, string][] = [
    ["completed", "Processing completed"],
    ["batch", "Batch completed"],
    ["failed", "Processing failed"],
    ["update", "Update available"],
  ];

  onMount(() => {
    void invoke<{ supported: boolean; blocked?: boolean; preferences: Preferences } | null>("notification_get")
      .then((found) => {
        blocked = found?.blocked ?? false;
        preferences = found?.supported ? found.preferences : null;
      }).catch(() => {});
    void invoke<{ supported: boolean; enabled: boolean } | null>("integration_status")
      .then((found) => { menus = found; }).catch(() => {});
  });
  async function toggle(key: keyof Preferences, input: HTMLInputElement) {
    if (!preferences || saving) return;
    const previous = preferences[key];
    const next = { ...preferences, [key]: input.checked };
    problem = "";
    saving = true;
    try {
      await invoke("notification_set", { preferences: next });
      preferences = next;
    } catch (e) {
      input.checked = previous;
      problem = explain(e);
    } finally {
      saving = false;
    }
  }
  async function integrate(input: HTMLInputElement) {
    if (!menus || saving) return;
    const previous = menus.enabled;
    const enabled = input.checked;
    problem = "";
    saving = true;
    try {
      await invoke("integration_set", { enabled });
      menus = { ...menus, enabled };
    } catch (e) {
      input.checked = previous;
      problem = explain(e);
    } finally {
      saving = false;
    }
  }
</script>

{#if menus?.supported}
  <div class="pref-row">
    <div><strong>File manager menu</strong><p>Adds “Quick actions with Filewirl” for your account: Files (under Scripts) and Dolphin. Needed for the AppImage.</p></div>
    <label class="pref-switch"><input type="checkbox" checked={menus.enabled} disabled={saving} onchange={(e) => integrate(e.currentTarget)} /> Add</label>
  </div>
{/if}
{#if preferences}
  <div class="pref-row">
    <div><strong id="pref-notify">Notifications</strong><p>Shown only while Filewirl is not in front. They never include file names.</p>{#if blocked}<p class="pref-note">Turned off for Filewirl Studio in System Settings, Notifications.</p>{/if}</div>
    <div class="pref-actions pref-switches" role="group" aria-labelledby="pref-notify">
      {#each kinds as [key, label]}
        <label class="pref-switch"><input type="checkbox" checked={preferences[key]} disabled={saving} onchange={(e) => toggle(key, e.currentTarget)} /> {label}</label>
      {/each}
    </div>
  </div>
{/if}
{#if problem}<p class="pref-note" role="alert">{problem}</p>{/if}
