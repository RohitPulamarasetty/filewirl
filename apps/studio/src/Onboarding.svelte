<script lang="ts">
  /**
   * The one-time welcome: what Filewirl does, the privacy promise, where
   * results are saved and how to open files. Skippable, and available again
   * from Settings.
   */
  import { onboarding, welcomeFirstRun, finishWelcome } from "./welcome.svelte";
  import { updates, setUpdateMode } from "./updates.svelte";
  import { modKey } from "./interfaceScale";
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
  <p class="lede">Convert, edit and organise images, PDFs, documents, spreadsheets, archives, audio and video on this computer.</p>
  <dl class="points">
    <div><dt>Start anywhere</dt><dd>Drop files on the window, choose them from Home, or press <kbd>{modKey}</kbd> <kbd>K</kbd> and type what you need, like “heic to jpg”.</dd></div>
    <div><dt>Your originals stay</dt><dd>Results are saved as new files beside them. If a name is taken, the new file gets a number.</dd></div>
    <div><dt>Nothing is uploaded</dt><dd>There is no account and no tracking. Filewirl only goes online to check for updates, if you let it.</dd></div>
  </dl>
  <label class="option">
    <input type="checkbox" bind:checked={notify} />
    <span><strong>Tell me when a new version is out</strong><small>One check a day with GitHub. You can change this in Settings.</small></span>
  </label>
  <div class="actions">
    <button class="secondary" onclick={() => done(false)}>Skip</button>
    <button class="primary" onclick={() => done(true)}>Get started</button>
  </div>
</dialog>

<style>
  .onboarding { box-sizing: border-box; width: min(540px, calc(100vw - 32px)); max-height: calc(100vh - 32px); margin: auto; padding: var(--s-8); overflow: auto; border: 0; border-radius: var(--r-xl); background: var(--fw-overlay); box-shadow: var(--elev-pop); color: var(--fw-ink); text-align: left; }
  .onboarding > img { display: block; margin-bottom: var(--s-3); }
  .onboarding h2 { margin: 0; font-size: var(--t-2xl); line-height: 1.2; }
  .lede { margin: var(--s-2) 0 var(--s-5); color: var(--fw-muted); font-size: var(--t-md); line-height: 1.5; }
  .points { display: grid; margin: 0; border-top: 1px solid var(--hairline); font-size: var(--t-sm); line-height: 1.5; }
  .points div { display: grid; grid-template-columns: 140px minmax(0, 1fr); gap: var(--s-4); padding: var(--s-3) 0; border-bottom: 1px solid var(--hairline); }
  .points dt { font-weight: 620; }
  .points dd { margin: 0; color: var(--fw-muted); }
  .option { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; margin: var(--s-5) 0; font-size: var(--t-sm); cursor: pointer; }
  .option input { width: 17px; height: 17px; margin: 2px 0 0; accent-color: var(--fill); }
  .option span { display: grid; gap: 2px; }
  .option strong { font-size: var(--t-sm); font-weight: 600; }
  .option small { color: var(--fw-muted); font-size: var(--t-xs); }
  .actions { display: flex; justify-content: flex-end; gap: var(--s-2); }
  @media (max-width: 520px) { .points div { grid-template-columns: minmax(0, 1fr); gap: 2px; } }
</style>
