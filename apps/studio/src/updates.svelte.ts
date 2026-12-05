/**
 * Update checks and the one-time welcome, remembered on this computer only.
 *
 * Checking is off until the person asks: either with "Check for updates" or by
 * turning on automatic checks, which then look at most once a day. A check is
 * one anonymous request to GitHub Releases made by the native side; Filewirl
 * never downloads or installs anything itself.
 */
import { invoke } from "@tauri-apps/api/core";

export type Release = {
  tag: string;
  name: string;
  published: string;
  notes: string;
  prerelease: boolean;
  installer: { name: string; bytes: number } | null;
};
export type UpdateCheck = { current: string; newer: boolean; latest: Release | null };

const AUTO = "filewirl-update-auto";
const LAST = "filewirl-update-last";
const DISMISSED = "filewirl-update-dismissed";
const WELCOMED = "filewirl-welcomed-v1";
const DAY = 24 * 60 * 60 * 1000;

function read(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* Remembering this is optional. */
  }
}

export const updates = $state({
  version: "",
  auto: read(AUTO) === "on",
  checking: false,
  result: null as UpdateCheck | null,
  error: "",
  checkedAt: Number(read(LAST)) || 0,
  dismissed: read(DISMISSED) ?? "",
  welcomed: read(WELCOMED) === "yes",
});

/** The newer release to mention outside About, unless the person dismissed it. */
export function pendingRelease(): Release | null {
  const r = updates.result;
  return r?.newer && r.latest && r.latest.tag !== updates.dismissed ? r.latest : null;
}

export async function checkForUpdates() {
  if (updates.checking) return;
  updates.checking = true;
  updates.error = "";
  try {
    updates.result = await invoke<UpdateCheck>("check_for_updates");
    updates.checkedAt = Date.now();
    write(LAST, String(updates.checkedAt));
  } catch (e) {
    updates.error = typeof e === "string" ? e : "The update check didn’t finish. Try again later.";
  } finally {
    updates.checking = false;
  }
}

export async function loadUpdates() {
  try {
    updates.version = await invoke<string>("app_version");
  } catch {
    updates.version = "";
  }
  if (updates.auto && Date.now() - updates.checkedAt > DAY) await checkForUpdates();
}

export function setAutoUpdates(on: boolean) {
  updates.auto = on;
  write(AUTO, on ? "on" : "off");
  if (on && Date.now() - updates.checkedAt > DAY) void checkForUpdates();
}

export function dismissRelease(tag: string) {
  updates.dismissed = tag;
  write(DISMISSED, tag);
}

export function finishWelcome() {
  updates.welcomed = true;
  write(WELCOMED, "yes");
}

export function openPage(page: "website" | "source" | "issues" | "releases" | `release:${string}`) {
  return invoke("open_filewirl_page", { page });
}

export function megabytes(bytes: number) {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
