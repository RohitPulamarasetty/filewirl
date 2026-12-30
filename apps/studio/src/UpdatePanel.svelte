<script lang="ts">
  /**
   * Checking for, downloading and installing updates, for Settings (with the
   * automatic-update preference) and for About (status and actions only).
   */
  import {
    updates, checkForUpdates, downloadUpdate, installNow, discardUpdate, setInstallOnQuit,
    setUpdateMode, openPage, megabytes, cancelDownload, type UpdateMode,
  } from "./updates.svelte";
  import { releaseNotes } from "./releaseNotes";

  let { variant }: { variant: "settings" | "about" } = $props();
  let pageError = $state("");

  const modes: { id: UpdateMode; label: string; hint: string }[] = [
    { id: "off", label: "Off", hint: "Filewirl never contacts GitHub unless you choose Check for updates." },
    { id: "notify", label: "Tell me", hint: "Once a day, look for a new version and say so. Nothing is downloaded." },
    { id: "auto", label: "Download automatically", hint: "Also download and verify it, then install it when you next quit Filewirl." },
  ];

  const latest = $derived(updates.result?.newer ? updates.result.latest : null);
  const notes = $derived(releaseNotes(latest?.notes ?? ""));
  const status = $derived(
    updates.checking ? "Checking GitHub for a newer version…"
    : updates.cancelling && updates.downloading ? "Cancelling…"
    : updates.downloading && updates.progress?.total && updates.progress.received >= updates.progress.total ? "Verifying the update…"
    : updates.downloading ? "Downloading the update…"
    : updates.error ? updates.error
    : updates.staged?.failed ? `Version ${updates.staged.version} was not installed. Your previous version is still here.`
    : updates.staged ? `Version ${updates.staged.version} is downloaded and verified.`
    : latest ? `${latest.name} is available${latest.published ? ` (released ${latest.published})` : ""}.`
    : updates.result ? "You have the latest version."
    : updates.mode === "off" ? "Updates are checked only when you ask." : "Filewirl checks for a new version once a day.",
  );

  async function openRelease() {
    pageError = "";
    if (!latest) return;
    try {
      await openPage(`release:${latest.tag}`);
    } catch (e) {
      pageError = typeof e === "string" ? e : "Your browser could not open.";
    }
  }
</script>

{#snippet details()}
  <p aria-live="polite" class="update-status">{status}</p>
  {#if pageError}<p class="update-status" role="alert">{pageError}</p>{/if}
  {#if updates.downloading && updates.progress?.received}
    {@const p = updates.progress}
    <progress class="update-progress" aria-label="Download progress" value={p.total ? p.received : undefined} max={p.total || undefined}></progress>
    <p class="update-sub">{megabytes(p.received)}{p.total ? ` of ${megabytes(p.total)}` : ""}</p>
  {/if}
  {#if updates.staged}
    <p class="update-sub">Your settings and history stay as they are.</p>
  {:else if latest && !updates.result?.installable && updates.result?.blocker}
    <p class="update-sub">{updates.result.blocker}{updates.result.managed ? "" : " You can download it from GitHub and replace the app."}</p>
  {:else if latest?.installer}
    <p class="update-sub">{latest.installer.name}, {megabytes(latest.installer.bytes)}.</p>
  {/if}
  {#if notes.length}
    <details class="about-notes">
      <summary>What’s new</summary>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="notes-body" role="region" aria-label="What’s new" tabindex="0">
        {#each notes as part}
          {#if part.heading}<h4>{part.heading}</h4>{/if}
          {#each part.text as line}<p>{line}</p>{/each}
          {#if part.items.length}<ul>{#each part.items as item}<li>{item}</li>{/each}</ul>{/if}
        {/each}
      </div>
    </details>
  {/if}
{/snippet}

{#snippet actions()}
  {#if updates.staged}
    <button class="primary" onclick={installNow}>Restart to update</button>
    <label class="pref-switch"><input type="checkbox" checked={updates.staged.install_on_quit} onchange={(e) => setInstallOnQuit(e.currentTarget.checked)} /> Install when I quit</label>
    <button class="secondary" onclick={discardUpdate}>Discard</button>
  {:else if updates.downloading}
    <button class="secondary" disabled={updates.cancelling} onclick={cancelDownload}>Cancel download</button>
  {:else if latest && updates.result?.installable}
    <button class="primary" onclick={() => downloadUpdate(false)}>{updates.failed === "download" ? "Retry download" : "Download update"}</button>
  {:else if latest}
    <button class="primary" onclick={openRelease}>{updates.result?.managed ? "View release on GitHub" : "Download from GitHub"}</button>
  {/if}
  {#if latest}<button class="secondary" onclick={openRelease}>Release notes</button>{/if}
  {#if !updates.downloading && !updates.staged}
    <button class="secondary update-check" disabled={updates.checking} onclick={checkForUpdates}>
      {updates.checking ? "Checking…" : "Check for updates"}
    </button>
  {/if}
{/snippet}

{#if variant === "settings"}
  <div class="pref-row">
    <fieldset class="update-mode">
      <legend><strong>Automatic updates</strong></legend>
      {#each modes as mode (mode.id)}
        <label>
          <input type="radio" name="update-mode" value={mode.id} checked={updates.mode === mode.id} onchange={() => setUpdateMode(mode.id)} />
          <span><strong>{mode.label}</strong><small>{mode.hint}</small></span>
        </label>
      {/each}
      <p class="update-sub">Each check is one anonymous request to GitHub. It carries no files, names or usage details. Updates install only if their signature verifies.</p>
    </fieldset>
  </div>
  <div class="pref-row">
    <div><strong>Version {updates.version || "—"}</strong>{@render details()}</div>
    <div class="pref-actions">{@render actions()}</div>
  </div>
{:else}
  <section class="about-update" aria-label="Updates">
    {@render details()}
    <div class="about-actions">{@render actions()}</div>
  </section>
{/if}

<style>
  /* The label changes while checking; the button keeps its width. */
  :global(.studio) button.update-check { min-width: 148px; }
  .update-status { margin: 4px 0 0; font-size: 13px; line-height: 1.5; }
  :global(.about) .update-status { margin: 0; }
  .update-progress { display: block; width: 100%; max-width: 320px; margin-top: 8px; accent-color: var(--fw-accent); }
  .update-sub { margin: 4px 0 0; font-size: 12px; line-height: 1.5; color: var(--muted); }
  .update-mode { border: 0; margin: 0; padding: 0; display: grid; gap: 10px; min-width: 0; }
  .update-mode legend { padding: 0; margin-bottom: 6px; }
  .update-mode label { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; cursor: pointer; }
  .update-mode input { width: 16px; height: 16px; margin: 2px 0 0; accent-color: var(--fw-accent); }
  .update-mode span { display: grid; gap: 2px; text-align: left; }
  .update-mode small { font-size: 12px; line-height: 1.45; color: var(--muted); }
  .update-mode input:focus-visible { outline: 2px solid var(--fw-accent); outline-offset: 2px; }
</style>
