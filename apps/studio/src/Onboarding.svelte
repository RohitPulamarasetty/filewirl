<script lang="ts">
  /**
   * The one-time welcome: what Filewirl does, the privacy promise, where
   * results are saved and how to open files. Skippable, and available again
   * from Settings.
   */
  import { onboarding, welcomeFirstRun, finishWelcome } from "./welcome.svelte";
  import { updates, setUpdateMode } from "./updates.svelte";
  import { modKey, isMac } from "./interfaceScale";
  import { readWirl, saveWirl, type DragMode, type WirlSettings } from "./wirlSettings";
  import { notify as notifyToast } from "./toast.svelte";
  import { explain } from "./errors";
  import { onMount } from "svelte";
  import logo from "../../../assets/brand/filewirl-192.png";

  let dialog = $state<HTMLDialogElement>();
  let notify = $state(false);
  let wirl = $state<WirlSettings | null>(null);
  /** Ticked: Hold Shift and drag, always ready after signing in. */
  let gesture = $state(true);

  onMount(async () => {
    wirl = await readWirl();
    welcomeFirstRun();
  });

  $effect(() => {
    if (!dialog) return;
    if (onboarding.open && !dialog.open) {
      notify = updates.mode !== "off";
      if (wirl && onboarding.seen) gesture = wirl.drag !== "off" && wirl.login;
      // Not promised where the desktop hides most drags; Settings explains it.
      else if (wirl?.limited) gesture = false;
      dialog.showModal();
    } else if (!onboarding.open && dialog.open) dialog.close();
  });

  function done(start: boolean) {
    finishWelcome();
    // The box decides only on or off; downloading automatically stays as chosen.
    if (start) setUpdateMode(!notify ? "off" : updates.mode === "off" ? "notify" : updates.mode);
    if (start && wirl) {
      const drag = !gesture ? "off" : wirl.drag === "off" ? "shift" : wirl.drag;
      void setUp({ drag, login: gesture });
    }
  }
  async function setUp(change: { drag: DragMode; login: boolean }) {
    try {
      wirl = await saveWirl(change);
    } catch (e) {
      // Part of it may have been saved, so what is shown comes from the system.
      wirl = await readWirl();
      notifyToast("error", "Wirl could not be set up", `${explain(e)} You can try again in Settings, under Wirl and startup.`, "wirl-setup");
    }
  }
</script>

<dialog
  bind:this={dialog}
  class="onboarding"
  aria-labelledby="welcome-title"
  oncancel={(e) => { e.preventDefault(); done(false); }}
>
  <header>
    <img src={logo} width="56" height="56" alt="" />
    <div>
      <h2 id="welcome-title">Welcome to Filewirl</h2>
      <p>All your file tools in one app, working on this computer.</p>
    </div>
  </header>
  <ol class="points">
    <li><strong>What it does.</strong> Convert, resize, merge, split and tidy images, PDFs, documents, sheets, data, archives, audio and video. Describe a task, like “heic to jpg”, and Filewirl suggests the tool.</li>
    <li><strong>Private by design.</strong> Files are processed offline and never uploaded. No account, no tracking. The only network use is an update check, which you can turn off below.</li>
    <li><strong>Where results go.</strong> New files are saved beside your originals unless you pick a folder in a tool. Originals are never changed, and a taken name gets a number instead of being replaced.</li>
    <li><strong>Opening files.</strong> Drop them on the window, choose them from Home, use {isMac ? "Open With in Finder" : "Open With in your file manager"}, or press <kbd>{modKey}</kbd><kbd>K</kbd> to search for a tool.</li>
  </ol>
  {#if wirl}
    <label class="option">
      <input type="checkbox" bind:checked={gesture} />
      <span><strong>Hold Shift while dragging files to open Wirl</strong><small>Quick actions appear under the pointer: drop the files on one. Filewirl starts in the background when you sign in, {wirl.limited ? "but on Wayland it works only with apps that run through XWayland" : "so this always works"}. Change it in Settings.</small></span>
    </label>
  {/if}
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
  .onboarding { width: min(560px, calc(100vw - 32px)); max-width: none; max-height: calc(100vh - 32px); margin: auto; padding: 28px; overflow: auto; border: 0; border-radius: var(--r-xl); background: var(--fw-overlay); color: var(--ink); box-shadow: var(--elev-pop); }
  .onboarding::backdrop { background: rgb(8 9 12 / .45); backdrop-filter: blur(3px); }
  header { display: flex; align-items: center; gap: 16px; margin-bottom: 20px; }
  header img { flex: none; }
  h2 { margin: 0; font-size: 22px; line-height: 1.25; }
  header p { margin: 4px 0 0; color: var(--muted); font-size: 14px; line-height: 1.45; }
  .points { margin: 0 0 20px; padding-left: 20px; display: grid; gap: 10px; font-size: 13.5px; line-height: 1.55; color: var(--muted); }
  .points strong { color: var(--ink); }
  kbd { font: inherit; font-size: 12px; padding: 1px 5px; margin-right: 2px; border-radius: 4px; box-shadow: inset 0 0 0 1px var(--hairline); }
  .option { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; font-size: 13px; cursor: pointer; margin-bottom: 14px; }
  .actions { margin-top: 22px; }
  .option input { width: 16px; height: 16px; margin: 2px 0 0; accent-color: var(--fw-accent); }
  .option span { display: grid; gap: 2px; text-align: left; }
  .option strong { font-size: 13px; color: var(--ink); }
  .option small { color: var(--muted); font-size: 12px; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; }
  .onboarding :global(button:focus-visible), .option input:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: 2px; }
</style>
