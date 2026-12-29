/**
 * Puts settings back to their defaults. History, favourite and recent tools,
 * saved image looks, saved signatures and files are not settings and are left alone.
 */
import { invoke } from "@tauri-apps/api/core";

/** Preference keys this computer remembers. Update bookkeeping is kept. */
export const SETTING_KEYS = [
  "filewirl-theme",
  "filewirl-interface-scale",
  "filewirl-sidebar",
  "filewirl-catalog-view",
  "filewirl-nav-width",
  "filewirl-file-width",
  "filewirl-settings-width",
  "filewirl-pdf-files-width",
  "filewirl-pdf-settings-width",
  "filewirl-combine-settings",
  "filewirl-split-settings",
  "filewirl-recent-formats",
  "filewirl-update-mode",
  "filewirl-update-auto",
  "filewirl-update-later",
  "filewirl-update-dismissed",
];

export async function resetAllSettings() {
  await invoke("performance_set", { mode: "automatic" });
  await invoke("notification_set", {
    preferences: { completed: true, batch: true, failed: true, update: true },
  });
  await invoke("default_folder_clear");
  for (const key of SETTING_KEYS) {
    try {
      localStorage.removeItem(key);
    } catch {
      /* Nothing was remembered. */
    }
  }
}
