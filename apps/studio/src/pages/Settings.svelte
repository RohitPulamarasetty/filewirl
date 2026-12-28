<script lang="ts">
  /* The Settings page: one section at a time, beside its own list of sections. */
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { formatLabel } from "../files";
  import type { HistoryView } from "../HistoryWorkspace.svelte";
  import { resetToolPrefs, toolPrefs } from "../toolPrefs.svelte";
  import { updates, megabytes } from "../updates.svelte";
  import UpdatePanel from "../UpdatePanel.svelte";
  import SupportButtons from "../SupportButtons.svelte";
  import DesktopSettings from "../DesktopSettings.svelte";
  import PerformancePanel from "../PerformancePanel.svelte";
  import { notify } from "../toast.svelte";
  import { allowSupportNote, supportNoteAllowed } from "../support";
  import { ask } from "../dialog.svelte";
  import { chooseOutputDefault, clearOutputDefault, outputDefault } from "../outputDefault.svelte";
  import { resetAllSettings } from "../resetSettings";
  import { diagnostics } from "../diagnostics";
  import { showWelcome } from "../welcome.svelte";
  import { performance as performanceState } from "../performance.svelte";
  import { maxScale, minScale, modKey, stepScale } from "../interfaceScale";

  let {
    section = $bindable("general"),
    busy,
    appearance,
    interfaceScale,
    sidebarCollapsed,
    hostSettings,
    onappearance,
    onscale,
    ontogglesidebar,
    onsearch,
    onabout,
    onhistory,
    onhistorychange,
    onoutputchange,
  }: {
    section: string;
    busy: boolean;
    appearance: AppearancePreference;
    interfaceScale: number;
    sidebarCollapsed: boolean;
    hostSettings: boolean;
    onappearance: (value: AppearancePreference, control: HTMLElement) => void;
    onscale: (scale: number) => void;
    ontogglesidebar: () => void;
    onsearch: () => void;
    onabout: () => void;
    onhistory: () => void;
    onhistorychange: () => void;
    onoutputchange: () => void;
  } = $props();
  const onMac = /Mac/.test(navigator.userAgent);
  const message = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String((e as { message?: string })?.message ?? e));
  let supportNote = $state(supportNoteAllowed());
  async function openSupport(place: "coffee" | "sponsors") {
    try { await invoke("open_support_page", { place }); } catch (e) { notify("error", "The page could not be opened", message(e), "pref"); }
  }
  let settingsHistory = $state<HistoryView | null>(null);
  let savingHistory = $state(false);
  let historySettingsError = $state("");
  async function loadSettingsHistory() {
    try { settingsHistory = await invoke<HistoryView>("history_list"); } catch { settingsHistory = null; }
  }
  async function setHistoryEnabled(input: HTMLInputElement) {
    if (!settingsHistory || savingHistory) return;
    const previous = settingsHistory;
    const enabled = input.checked;
    savingHistory = true;
    historySettingsError = "";
    try {
      await invoke("history_configure", { enabled, retentionDays: previous.retention_days });
      settingsHistory = { ...previous, enabled };
      onhistorychange();
      await loadSettingsHistory();
    } catch (e) {
      input.checked = previous.enabled;
      historySettingsError = message(e);
    } finally {
      savingHistory = false;
    }
  }
  /** What this installation can write, as the app itself reports it. */
  let writable = $state("");
  async function loadWritable() {
    try {
      const [audio, video] = await Promise.all([invoke<string[]>("audio_outputs"), invoke<string[]>("video_outputs")]);
      const names = (list: string[]) => list.map(formatLabel).join(", ");
      writable = `This installation saves audio as ${names(audio)}${video.length ? ` and video as ${names(video)}` : ""}.`;
    } catch { writable = ""; }
  }
  /** H.264, HEVC and AAC come from the computer, so Settings says which route each has. */
  type CodecSupport = { codec: string; decode: string[]; encode: string[]; notes: string[] };
  let codecs = $state<CodecSupport[]>([]);
  async function loadCodecs() {
    try {
      const list = await invoke<CodecSupport[]>("media_codecs");
      codecs = Array.isArray(list) ? list : [];
    } catch { codecs = []; }
  }
  async function changeOutputDefault(change: () => Promise<void>) {
    try {
      await change();
      onoutputchange();
    } catch (e) {
      notify("error", "That output setting could not be changed", message(e), "pref");
    }
  }
  async function clearTemporary() {
    try {
      const done = await invoke<{ items: number; bytes: number }>("temporary_clear");
      if (done.items) notify("success", `Removed ${done.items} temporary ${done.items === 1 ? "item" : "items"}`, megabytes(done.bytes), "temporary");
      else notify("info", "There was nothing to remove", undefined, "temporary");
    } catch (e) {
      notify("error", "Temporary files could not be cleared", message(e), "temporary");
    }
  }
  let diagnosticsText = $state("");
  async function copyDiagnostics() {
    diagnosticsText = diagnostics({
      version: updates.version,
      system: navigator.userAgent,
      performance: performanceState.view,
      scale: interfaceScale,
      media: writable,
      codecs,
    });
    try {
      await navigator.clipboard.writeText(diagnosticsText);
      notify("success", "Diagnostics copied", "It holds no file names or folders.", "diagnostics");
    } catch {
      notify("info", "Select the text below to copy it", undefined, "diagnostics");
    }
  }
  async function resetSettingsToDefaults() {
    if (!(await ask({ title: "Reset all settings?", body: "Appearance, layout, output folder, performance, notifications and update choices return to their defaults. Studio reloads and lets go of the open files. History, favourites and your files stay.", action: "Reset", danger: true }))) return;
    try {
      await resetAllSettings();
      location.reload();
    } catch (e) {
      notify("error", "Settings could not be reset", message(e), "pref");
    }
  }
  const routes = (list: string[]) => (list.length ? list.join("; ") : "nothing on this computer");
  onMount(() => { void loadSettingsHistory(); void loadWritable(); void loadCodecs(); });
</script>

<div class="settings-layout">
  <nav class="settings-nav" aria-label="Settings sections">
    <h1 tabindex="-1">Settings</h1>
    <p class="settings-sub">Everything stays on this computer.</p>
    {#each [["general","General","M12 3v3m0 12v3M3 12h3m12 0h3M5.6 5.6l2.1 2.1m8.6 8.6 2.1 2.1m0-12.8-2.1 2.1m-8.6 8.6-2.1 2.1M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6"],["appearance","Appearance","M12 3a9 9 0 1 0 9 9c0-.5-.4-1-1-1a4 4 0 0 1-4-4c0-.6-.5-1-1-1-.7-.2-2-3-3-3z"],["output","Files and output","M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"],["performance","Performance","M4 17a8 8 0 1 1 16 0M12 17l4-5"],["wirl","Wirl and startup","M13 3 5 14h6l-1 7 8-11h-6z"],["privacy","Privacy and history","M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.500 7-10V6zm-3 9 2 2 4-4"],["updates","Updates","M20 12a8 8 0 1 1-2.500-5.800M20 4v5h-5"],["shortcuts","Keyboard shortcuts","M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8"],["advanced","Advanced","M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4"]] as [id,label,icon]}
      <button class="settings-tab" aria-current={section===id?"page":undefined} onclick={()=>{section=id;}}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={icon}/></svg>{label}
      </button>
    {/each}
  </nav>
  <section class="preferences" aria-label="Studio settings">
    <section class="pref-group" id="pref-general-panel" hidden={section!=="general"} aria-labelledby="pref-general"><header class="pref-head"><h2 id="pref-general">General</h2><p>Search, the tools Home remembers and how things are set now.</p></header>
      <div class="pref-row"><div><strong>Find any tool</strong><p>Search understands everyday requests, such as “make this photo smaller” or “word to pdf”.</p></div>
        <button class="secondary" onclick={onsearch}><kbd>{modKey}</kbd> <kbd>K</kbd> Search</button></div>
      <div class="pref-row"><div><strong>Favourite and most used tools</strong><p>{toolPrefs.favourites.length} favourite{toolPrefs.favourites.length===1?"":"s"} and {toolPrefs.recent.length} recent tool{toolPrefs.recent.length===1?"":"s"} remembered on this computer. Home puts the ones you use most first.</p></div>
        <button class="secondary" disabled={!toolPrefs.favourites.length&&!toolPrefs.recent.length} onclick={async()=>{if(await ask({title:"Forget favourites and most used tools?",body:"Your files and History are not affected.",action:"Forget",danger:true}))resetToolPrefs();}}>Reset</button></div>
      <h3 class="pref-sub">At a glance</h3>
      <div class="pref-glance">
        {#each [
          ["appearance", "Appearance", `${appearance === "system" ? "System" : appearance === "dark" ? "Dark" : "Light"} · ${Math.round(interfaceScale * 100)}%`],
          ["output", "New files go", outputDefault.folder ? outputDefault.folder.name : "Beside the originals"],
          ["privacy", "History", settingsHistory ? (settingsHistory.enabled ? "On, kept on this computer" : "Off") : "Kept on this computer"],
          ["shortcuts", "Keyboard", `${modKey} K finds any tool`],
        ] as [id, label, value] (id)}
          <button type="button" onclick={() => (section = id)}><span>{label}</span><strong title={value}>{value}</strong></button>
        {/each}
      </div>
      <h3 class="pref-sub">Support Filewirl</h3>
      <div class="pref-row"><div><strong>Help keep Filewirl free</strong><p>Optional, and nothing is locked either way. Both links open in your browser.</p></div>
        <SupportButtons onsupport={openSupport} /></div>
      <div class="pref-row"><div><strong>Support note</strong><p>A small note at the bottom of Home, at most once every three days and never while files are being worked on. Your choice is kept on this computer.</p></div>
        <label class="pref-switch"><input type="checkbox" checked={supportNote} onchange={(event)=>{allowSupportNote(event.currentTarget.checked);supportNote=supportNoteAllowed();event.currentTarget.checked=supportNote;}}/> Show</label></div>
    </section>
    <section class="pref-group" id="pref-appearance-panel" hidden={section!=="appearance"} aria-labelledby="pref-appearance"><header class="pref-head"><h2 id="pref-appearance">Appearance</h2><p>Colours, text size and the sidebar.</p></header>
      <div class="pref-row"><div><strong id="pref-theme">Theme</strong><p>{appearance === "system" ? "Following your computer’s appearance." : `Always ${appearance}.`}</p></div>
        <div class="theme-cards" role="radiogroup" aria-labelledby="pref-theme">
          {#each [["system","System"],["light","Light"],["dark","Dark"]] as [value,label]}
            <label class={`theme-card t-${value}`}><input type="radio" name="appearance-preference" {value} checked={appearance===value} onchange={(event) => onappearance(value as AppearancePreference, event.currentTarget)}/><span class="theme-prev" aria-hidden="true"><i></i><i></i><i></i></span><span>{label}</span></label>
          {/each}
        </div></div>
      <div class="pref-row"><div><strong>Interface size</strong><p>Text, controls and panels scale together. {modKey} + and {modKey} − also work; {modKey} 0 resets.</p></div>
        <div class="scale-control" role="group" aria-label="Interface size">
          <button aria-label="Smaller interface" onclick={()=>onscale(stepScale(interfaceScale,-1))} disabled={interfaceScale<=minScale}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9"/></svg></button>
          <output aria-live="polite" aria-label="Current interface size">{Math.round(interfaceScale*100)}%</output>
          <button aria-label="Larger interface" onclick={()=>onscale(stepScale(interfaceScale,1))} disabled={interfaceScale>=maxScale}><svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M3.5 8h9M8 3.5v9"/></svg></button>
          <button class="scale-reset" onclick={()=>onscale(1)} disabled={interfaceScale===1}>Reset</button>
        </div></div>
      <div class="pref-row"><div><strong>Sidebar</strong><p>Show labels, or only icons for more room. {modKey} \ switches.</p></div>
        <div class="segmented" role="radiogroup" aria-label="Sidebar">
          <label><input type="radio" name="sidebar-preference" checked={!sidebarCollapsed} onchange={()=>{if(sidebarCollapsed)ontogglesidebar();}}/>Labels</label>
          <label><input type="radio" name="sidebar-preference" checked={sidebarCollapsed} onchange={()=>{if(!sidebarCollapsed)ontogglesidebar();}}/>Icons</label>
        </div></div>
    </section>
    <section class="pref-group" id="pref-output-panel" hidden={section!=="output"} aria-labelledby="pref-output"><header class="pref-head"><h2 id="pref-output">Files and output</h2><p>Where results go and what happens to your originals.</p></header>
      <div class="pref-row"><div><strong>Where new files go</strong><p>{outputDefault.folder ? `Studio tools start with the folder “${outputDefault.folder.name}”. Wirl’s quick actions still save beside the originals.` : "Beside the originals, unless you choose a folder here or in a tool."} A name that’s taken gets a number; existing files are never replaced.</p>{#if outputDefault.missing}<p class="pref-note">The saved folder “{outputDefault.missing}” is not there, so files go beside the originals.</p>{/if}</div>
        <div class="pref-actions">
          <button class="secondary" disabled={busy} onclick={()=>changeOutputDefault(chooseOutputDefault)}>Choose folder…</button>
          {#if outputDefault.folder||outputDefault.missing}<button class="secondary" disabled={busy} onclick={()=>changeOutputDefault(clearOutputDefault)}>Beside originals</button>{/if}
        </div></div>
      <div class="pref-row"><div><strong>Originals</strong><p>Every tool writes new files and checks them before saving. Only Rename files can change an original’s name, and only after you confirm.</p></div></div>
    </section>
    <section class="pref-group" id="pref-performance-panel" hidden={section!=="performance"} aria-labelledby="pref-performance"><header class="pref-head"><h2 id="pref-performance">Performance</h2><p>How much of this computer Filewirl may use.</p></header>
      <PerformancePanel />
    </section>
    <section class="pref-group" id="pref-wirl-panel" hidden={section!=="wirl"} aria-labelledby="pref-wirl"><header class="pref-head"><h2 id="pref-wirl">Wirl and startup</h2><p>Quick actions outside the main window.</p></header>
      <div class="pref-row"><div><strong>Wirl</strong><p>{onMac ? "Quick actions from the menu bar and Finder: when Wirl appears, its quality preset, and whether Filewirl starts when you log in." : "Drag files and drop them on an action, without opening Studio first. It’s also in the tray and your file manager’s menu."}</p></div>
        {#if hostSettings}<button class="secondary" onclick={async()=>{try{await invoke("open_wirl_settings");}catch(e){notify("error","Wirl settings could not be opened",message(e),"pref");}}}>Open Wirl settings</button>{:else if onMac}<p class="pref-note">Available in the Filewirl app, or from the Wirl menu-bar icon.</p>{/if}</div>
      <DesktopSettings />
    </section>
    <section class="pref-group" id="pref-privacy-panel" hidden={section!=="privacy"} aria-labelledby="pref-privacy"><header class="pref-head"><h2 id="pref-privacy">Privacy and history</h2><p>What is kept, and where.</p></header>
      <div class="pref-row"><div><strong>Offline by design</strong><p>Files are processed on this computer. Nothing is uploaded and there is no usage tracking.</p></div></div>
      <div class="pref-row"><div><strong>History</strong><p>{settingsHistory ? (settingsHistory.enabled ? `On, kept for ${settingsHistory.retention_days ? `${settingsHistory.retention_days} days` : "until cleared"} · ${settingsHistory.entries.length} ${settingsHistory.entries.length === 1 ? "entry" : "entries"}` : "Off. Nothing new is recorded.") : "A private list of what you made, on this computer."}</p></div>
        <div class="pref-actions">
          {#if settingsHistory}<label class="pref-switch"><input type="checkbox" aria-label="Keep history" checked={settingsHistory.enabled} disabled={savingHistory} onchange={(event) => setHistoryEnabled(event.currentTarget)}/> Keep</label>{/if}
          <button class="secondary" onclick={onhistory}>Open History</button>
        </div></div>
      {#if historySettingsError}<p class="pref-note" role="alert">{historySettingsError}</p>{/if}
    </section>
    <section class="pref-group" id="pref-updates-panel" hidden={section!=="updates"} aria-labelledby="pref-updates"><header class="pref-head"><h2 id="pref-updates">Updates</h2><p>Check for new versions, and choose how they arrive.</p></header>
      <UpdatePanel variant="settings" />
    </section>
    <section class="pref-group" id="pref-shortcuts-panel" hidden={section!=="shortcuts"} aria-labelledby="pref-shortcuts"><header class="pref-head"><h2 id="pref-shortcuts">Keyboard shortcuts</h2><p>Everything here can be done from the keyboard.</p></header>
      <dl class="pref-shortcuts"><dt>Find a tool</dt><dd><kbd>{modKey}</kbd><kbd>K</kbd></dd><dt>Home · Images · PDF · File utilities · History</dt><dd><kbd>{modKey}</kbd><kbd>1–5</kbd></dd><dt>Show or hide the sidebar</dt><dd><kbd>{modKey}</kbd><kbd>\</kbd></dd><dt>Back · Forward</dt><dd><kbd>{modKey}</kbd><kbd>[</kbd> · <kbd>{modKey}</kbd><kbd>]</kbd></dd><dt>Interface size</dt><dd><kbd>{modKey}</kbd><kbd>+</kbd> · <kbd>{modKey}</kbd><kbd>−</kbd> · <kbd>{modKey}</kbd><kbd>0</kbd></dd></dl>
    </section>
    <section class="pref-group" id="pref-advanced-panel" hidden={section!=="advanced"} aria-labelledby="pref-advanced"><header class="pref-head"><h2 id="pref-advanced">Advanced</h2><p>Encoders, diagnostics and starting over.</p></header>
      <div class="pref-row"><div><strong>Audio and video encoders</strong><p>{writable || "WAV and FLAC are always built in. Other formats depend on this installation."}</p></div></div>
      {#if codecs.length}
        <div class="pref-row"><div><strong>Phone video: H.264, HEVC and AAC</strong>
          <p>Filewirl's bundled engine includes none of these. It uses what this computer has, and only when it is there.</p>
          {#each codecs as c (c.codec)}<p><strong>{c.codec}</strong>Opens with: {routes(c.decode)}. Saves with: {routes(c.encode)}.{#each c.notes as note}{` ${note}`}{/each}</p>{/each}
        </div></div>
      {/if}
      <div class="pref-row"><div><strong>Welcome tour</strong><p>What Filewirl does, how it keeps your files private, where results go and how to open files.</p></div>
        <button class="secondary" onclick={showWelcome}>Show welcome</button></div>
      <div class="pref-row"><div><strong>About and licences</strong><p>Version, author and the open-source software Filewirl uses.</p></div>
        <button class="secondary" onclick={onabout}>About Filewirl</button></div>
      <div class="pref-row"><div><strong>Temporary files</strong><p>Removes what an interrupted job left in the system’s temporary folder, once it is an hour old.</p></div>
        <button class="secondary" disabled={busy} onclick={clearTemporary}>Clear</button></div>
      <div class="pref-row"><div><strong>Diagnostics</strong><p>Version, system and encoders, to paste into a bug report. Nothing is sent.</p></div>
        <button class="secondary" onclick={copyDiagnostics}>Copy</button></div>
      <div class="pref-row"><div><strong>Reset settings</strong><p>Back to the defaults. History, favourites and your files stay.</p></div>
        <button class="secondary" disabled={busy} onclick={resetSettingsToDefaults}>Reset…</button></div>
      {#if diagnosticsText}<textarea readonly rows="6" style="width:100%;box-sizing:border-box" aria-label="Diagnostics text" value={diagnosticsText}></textarea>{/if}
    </section>
  </section>
</div>
