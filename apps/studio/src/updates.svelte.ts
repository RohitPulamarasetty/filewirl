/**
 * Update checks and installs, remembered on this computer only.
 *
 * The preference has three settings: "off" (nothing is requested unless asked),
 * "notify" (the default: look for a new version at most once a day and say so)
 * and "auto" (also download and verify it, then install it when Filewirl is
 * next quit). A check is one anonymous request to GitHub Releases made by the
 * native side. Nothing is installed unless its signature verifies; see
 * docs/updates.md.
 */
import { onboarding } from "./welcome.svelte";
import { invoke } from "@tauri-apps/api/core";

export type Release = {
  tag: string;
  name: string;
  published: string;
  notes: string;
  prerelease: boolean;
  installer: { name: string; bytes: number } | null;
};
export type UpdateCheck = {
  current: string;
  newer: boolean;
  latest: Release | null;
  /** This build can download, verify and install the update itself. */
  installable: boolean;
  /** Why not, when it cannot; empty otherwise. */
  blocker: string;
  /** The system's package manager owns this copy. */
  managed?: boolean;
};
/** A verified update waiting on this computer. */
export type Staged = { version: string; install_on_quit: boolean; failed?: boolean };
export type Progress = { received: number; total: number };
export type UpdateMode = "off" | "notify" | "auto";

const MODE = "filewirl-update-mode";
/** The earlier on/off switch; "on" meant notify. */
const LEGACY_AUTO = "filewirl-update-auto";
const LAST = "filewirl-update-last";
const DISMISSED = "filewirl-update-dismissed";
const SNOOZED = "filewirl-update-later";
const DAY = 24 * 60 * 60 * 1000;

function read(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
/** False when this window cannot remember anything. */
function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

export function savedMode(): UpdateMode {
  let mode: string | null;
  try {
    mode = localStorage.getItem(MODE);
  } catch {
    // The choice can't be read, and it may have been Off.
    return "off";
  }
  if (mode === "off" || mode === "notify" || mode === "auto") return mode;
  // A new install says when a newer version exists. Turning checks off before is kept.
  return read(LEGACY_AUTO) === "off" ? "off" : "notify";
}

export const updates = $state({
  version: "",
  mode: savedMode(),
  checking: false,
  downloading: false,
  progress: null as Progress | null,
  result: null as UpdateCheck | null,
  staged: null as Staged | null,
  error: "",
  cancelling: false,
  /** What failed, so Retry repeats the right step. */
  failed: null as "check" | "download" | null,
  snoozedUntil: Number(read(SNOOZED)) || 0,
  checkedAt: Number(read(LAST)) || 0,
  dismissed: read(DISMISSED) ?? "",
});

/** The newer release to mention outside About, unless the person dismissed it. */
export function pendingRelease(): Release | null {
  const r = updates.result;
  return r?.newer && r.latest && r.latest.tag !== updates.dismissed && Date.now() >= updates.snoozedUntil
    ? r.latest
    : null;
}

function describe(e: unknown, fallback: string) {
  return typeof e === "string" && e ? e : fallback;
}

export async function checkForUpdates() {
  if (updates.checking) return;
  updates.checking = true;
  updates.error = "";
  updates.failed = null;
  try {
    updates.result = await invoke<UpdateCheck>("check_for_updates");
    updates.checkedAt = Date.now();
    write(LAST, String(updates.checkedAt));
  } catch (e) {
    updates.error = describe(e, "The update check didn’t finish. Try again later.");
    updates.failed = "check";
    // An earlier answer is no reason to notify or download now.
    return;
  } finally {
    updates.checking = false;
  }
  const r = updates.result;
  if (r?.newer && r.latest) void invoke("notify_update", { tag: r.latest.tag })?.catch(() => {});
  if (updates.mode === "auto" && r?.newer && r.installable && !updates.staged) {
    await downloadUpdate(true);
  }
}

/** Downloads and verifies the update; `installOnQuit` installs it at the next quit. */
export async function downloadUpdate(installOnQuit: boolean) {
  if (updates.downloading) return;
  updates.downloading = true;
  updates.error = "";
  updates.failed = null;
  updates.cancelling = false;
  updates.progress = null;
  const poll = setInterval(async () => {
    const progress = await invoke<Progress | null>("update_progress").catch(() => null);
    if (updates.downloading) updates.progress = progress;
  }, 400);
  try {
    updates.staged = await invoke<Staged>("download_update", { installOnQuit });
  } catch (e) {
    updates.error = describe(e, "The update could not be downloaded. Try again later.");
    // A cancelled download is not a failure; the Download button comes back.
    if (!updates.cancelling) updates.failed = "download";
  } finally {
    clearInterval(poll);
    updates.downloading = false;
    updates.progress = null;
  }
}

export async function cancelDownload() {
  updates.cancelling = true;
  await invoke("cancel_download").catch(() => {});
}

/** Hides the notice outside About and Settings until tomorrow. */
export function remindLater() {
  updates.snoozedUntil = Date.now() + DAY;
  write(SNOOZED, String(updates.snoozedUntil));
}

export async function setInstallOnQuit(enabled: boolean) {
  try {
    await invoke("set_install_on_quit", { enabled });
    if (updates.staged) updates.staged = { ...updates.staged, install_on_quit: enabled };
  } catch (e) {
    updates.error = describe(e, "That could not be saved.");
  }
}

/** Quits Filewirl, installs the verified update and reopens it. */
export async function installNow() {
  try {
    await invoke("install_update");
  } catch (e) {
    updates.error = describe(e, "The update could not be installed.");
  }
}

export async function discardUpdate() {
  try {
    await invoke("discard_update");
    updates.staged = null;
  } catch {
    /* The staged copy stays until the next run clears it. */
  }
}

export async function loadUpdates() {
  try {
    updates.version = await invoke<string>("app_version");
  } catch {
    updates.version = "";
  }
  try {
    updates.staged = (await invoke<Staged | null>("update_status")) ?? null;
  } catch {
    updates.staged = null;
  }
  // On first launch nothing is checked until the welcome has offered the choice.
  if (onboarding.seen && updates.mode !== "off" && Date.now() - updates.checkedAt > DAY) await checkForUpdates();
}

export function setUpdateMode(mode: UpdateMode) {
  updates.mode = mode;
  updates.error = "";
  updates.failed = null;
  if (!write(MODE, mode)) updates.error = "This choice could not be saved, so it lasts only until Filewirl closes.";
  if (mode !== "off" && Date.now() - updates.checkedAt > DAY) void checkForUpdates();
  else if (mode === "auto" && updates.result?.newer && updates.result.installable && !updates.staged) {
    void downloadUpdate(true);
  }
}

export function dismissRelease(tag: string) {
  updates.dismissed = tag;
  write(DISMISSED, tag);
}

export function openPage(page: "website" | "source" | "issues" | "releases" | `release:${string}`) {
  return invoke("open_filewirl_page", { page });
}

export function megabytes(bytes: number) {
  // Decimal megabytes, as the website and the release page show them.
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}
