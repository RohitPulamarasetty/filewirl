/** When Wirl opens on Windows and Linux. The Mac's menu bar app has its own. */
import { invoke } from "@tauri-apps/api/core";

export type DragMode = "off" | "shift" | "automatic";
export type WirlSettings = { supported: boolean; /** Wayland: most drags cannot be noticed. */ limited?: boolean; drag: DragMode; login: boolean };

/** Null where this window has no say in it. */
export async function readWirl(): Promise<WirlSettings | null> {
  try {
    const found = await invoke<WirlSettings | null>("wirl_settings_get");
    return found?.supported ? found : null;
  } catch {
    return null;
  }
}

export const saveWirl = (change: { drag?: DragMode; login?: boolean }) =>
  invoke<WirlSettings>("wirl_settings_set", change);
