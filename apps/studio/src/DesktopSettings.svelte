<script lang="ts">
  import { explain } from "./errors";
  // Desktop settings: when Wirl opens, notifications, and file-manager entries on Linux.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { readWirl, saveWirl, type DragMode, type WirlSettings } from "./wirlSettings";

  type Preferences = { completed: boolean; batch: boolean; failed: boolean; update: boolean };
  let preferences = $state<Preferences | null>(null);
  let menus = $state<{ supported: boolean; enabled: boolean } | null>(null);
  let wirl = $state<WirlSettings | null>(null);
  let blocked = $state(false);
  let problem = $state("");
  let saving = $state(false);
  const kinds: [keyof Preferences, string][] = [
    ["completed", "Processing completed"],
    ["batch", "Batch completed"],
    ["failed", "Processing failed"],
    ["update", "Update available"],
  ];

  const modes: { value: DragMode; label: string; help: string }[] = [
    { value: "off", label: "Off", help: "Wirl opens from the tray and the file manager’s menu only." },
    { value: "shift", label: "Hold Shift", help: "Start dragging files, hold Shift, and drop them on an action." },
    { value: "automatic", label: "Automatic", help: "Wirl opens for every file drag, without a key." },
  ];

  onMount(() => {
    void readWirl().then((found) => { wirl = found; });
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
  async function changeWirl(change: { drag?: DragMode; login?: boolean }) {
    if (!wirl || saving) return;
    const previous = wirl;
    problem = "";
    saving = true;
    wirl = { ...wirl, ...change };
    try {
      wirl = await saveWirl(change);
    } catch (e) {
      wirl = previous;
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

{#if wirl}
  <div class="pref-row">
    <div><strong>Open Wirl when I drag files</strong><p id="pref-drag-help">{modes.find((m) => m.value === wirl?.drag)?.help}{wirl.drag === "off" ? "" : " Your originals are never moved or changed."}</p>{#if wirl.limited}<p class="pref-note">This desktop runs on Wayland, which keeps drags between other apps private. Wirl opens only for apps that run through XWayland. For the others, use Quick actions in the tray icon or Open With in the file manager.</p>{/if}</div>
    <div class="segmented" role="radiogroup" aria-label="Open Wirl when I drag files" aria-describedby="pref-drag-help">
      {#each modes as mode (mode.value)}
        <label><input type="radio" name="wirl-drag" value={mode.value} checked={wirl.drag === mode.value} disabled={saving} onchange={() => changeWirl({ drag: mode.value })} />{mode.label}</label>
      {/each}
    </div>
  </div>
  <div class="pref-row">
    <div><strong>Start when I sign in</strong><p>Filewirl waits in the background without a window, so Wirl is always ready.</p></div>
    <label class="pref-switch"><input type="checkbox" aria-label="Start Filewirl when I sign in" checked={wirl.login} disabled={saving} onchange={(e) => changeWirl({ login: e.currentTarget.checked })} /> Start</label>
  </div>
{/if}
{#if menus?.supported}
  <div class="pref-row">
    <div><strong>File manager menu</strong><p>Adds “Quick actions with Filewirl” for your account: Files (under Scripts) and Dolphin. Needed for the AppImage.</p></div>
    <label class="pref-switch"><input type="checkbox" aria-label="Add Filewirl to the file manager menu" checked={menus.enabled} disabled={saving} onchange={(e) => integrate(e.currentTarget)} /> Add</label>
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
