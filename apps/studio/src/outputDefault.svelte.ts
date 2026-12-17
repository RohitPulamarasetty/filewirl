/**
 * The default output folder. The native side keeps the path; the page holds a
 * name and a token. Without one, new files go beside their originals.
 */
import { invoke } from "@tauri-apps/api/core";

export type Folder = { id: string; name: string };
type Saved = { folder: Folder | null; missing: string | null } | null | undefined;

export const outputDefault = $state({ folder: null as Folder | null, missing: null as string | null });

function apply(saved: Saved) {
  outputDefault.folder = saved?.folder ?? null;
  outputDefault.missing = saved?.missing ?? null;
}

/** Where a tool starts saving. */
export const startDestination = (): "originals" | "folder" => (outputDefault.folder ? "folder" : "originals");

export async function loadOutputDefault() {
  try {
    apply(await invoke<Saved>("default_folder_get"));
  } catch {
    apply(null);
  }
}

export async function chooseOutputDefault() {
  apply(await invoke<Saved>("default_folder_choose"));
}

export async function clearOutputDefault() {
  await invoke("default_folder_clear");
  apply(null);
}
