/*
 * HEIC is opened and saved by the computer's own codec: always there on a Mac,
 * an extension on Windows, a library on Linux. The app is asked which of the
 * two it can do here, so nothing is offered that would fail, or hidden though
 * it works.
 */
import { invoke } from "@tauri-apps/api/core";
import { heicSearch } from "./search";
const mac = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent);
export const heic = $state({ open: mac, save: mac });
export async function loadHeic() {
  try {
    const found = await invoke<{ open: boolean; save: boolean } | null>("heic_support");
    if (found) Object.assign(heic, { open: found.open, save: found.save });
  } catch {
    // An older app without the command: the guess above stands.
  }
  heicSearch({ open: heic.open, save: heic.save });
}
