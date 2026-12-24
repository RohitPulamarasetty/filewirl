<script lang="ts">
  /**
   * The one-time welcome: what Filewirl does, the privacy promise, where
   * results are saved and how to open files. Skippable, and available again
   * from Settings.
   */
  import { onboarding, welcomeFirstRun, finishWelcome } from "./welcome.svelte";
  import { updates, setUpdateMode } from "./updates.svelte";
  import { modKey, isMac } from "./interfaceScale";
  import { onMount } from "svelte";
  import logo from "../../../assets/brand/filewirl-192.png";

  let dialog = $state<HTMLDialogElement>();
  let notify = $state(false);

  onMount(welcomeFirstRun);

  $effect(() => {
    if (!dialog) return;
    if (onboarding.open && !dialog.open) {
      notify = updates.mode !== "off";
      dialog.showModal();
    } else if (!onboarding.open && dialog.open) dialog.close();
  });

  function done(start: boolean) {
    finishWelcome();
    // The box decides only on or off; downloading automatically stays as chosen.
    if (start) setUpdateMode(!notify ? "off" : updates.mode === "off" ? "notify" : updates.mode);
  }
</script>

<dialog
  bind:this={dialog}
  class="about onboarding"
  aria-labelledby="welcome-title"
  oncancel={(e) => { e.preventDefault(); done(false); }}
>
  <img src={logo} width="56" height="56" alt="" />
  <h2 id="welcome-title">Welcome to Filewirl</h2>
  <p class="lede">All your file tools in one app, working on this computer.</p>
  <ol class="points">
    <li><strong>What it does.</strong> Convert, resize, merge, split and tidy images, PDFs, documents, sheets, data, archives, audio and video. Describe a task, like “heic to jpg”, and Filewirl suggests the tool.</li>
    <li><strong>Private by design.</strong> Files are processed offline and never uploaded. No account, no tracking. The only network use is an update check, which you can turn off below.</li>
    <li><strong>Where results go.</strong> New files are saved beside your originals unless you pick a folder in a tool. Originals are never changed, and a taken name gets a number instead of being replaced.</li>
    <li><strong>Opening files.</strong> Drop them on the window, choose them from Home, use {isMac ? "Open With in Finder" : "Open With in your file manager"}, or press <kbd>{modKey}</kbd><kbd>K</kbd> to search for a tool.</li>
  </ol>
  <label class="option">
    <input type="checkbox" bind:checked={notify} />
    <span><strong>Tell me when a new version is out</strong><small>One anonymous check a day with GitHub. Change this any time in Settings.</small></span>
  </label>
  <div class="actions">
    <button class="secondary" onclick={() => done(false)}>Skip</button>
    <button class="primary" onclick={() => done(true)}>Get started</button>
  </div>
</dialog>

<style>
  .onboarding { width: min(520px, calc(100vw - 32px)); max-height: calc(100vh - 32px); overflow: auto; text-align: left; padding: 28px; }
  .onboarding > img { display: block; margin: 0 0 12px; border-radius: 12px; }
  .onboarding h2 { margin: 0; font-size: 22px; }
  .lede { margin: 4px 0 16px; color: var(--muted); font-size: var(--t-sm); }
  .points { margin: 0 0 16px; padding-left: 20px; display: grid; gap: 10px; font-size: var(--t-xs); line-height: 1.55; color: var(--muted); }
  .points strong { color: var(--ink); }
  kbd { font: inherit; font-size: var(--t-xs); padding: 1px 5px; margin-right: 2px; border-radius: 4px; box-shadow: inset 0 0 0 1px var(--hairline); }
  .option { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; font-size: var(--t-xs); cursor: pointer; margin-bottom: 18px; }
  .option input { width: 16px; height: 16px; margin: 2px 0 0; accent-color: var(--fw-accent); }
  .option span { display: grid; gap: 2px; text-align: left; }
  .option strong { font-size: var(--t-xs); color: var(--ink); }
  .option small { color: var(--muted); font-size: var(--t-xs); }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
  .onboarding :global(button:focus-visible), .option input:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: 2px; }
</style>
