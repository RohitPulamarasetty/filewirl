import { Channel, invoke } from "@tauri-apps/api/core";

/** What happens to files dropped on a page that keeps its own list. */
export type PageDrop =
  | { state: "hover"; count: number }
  | { state: "leave" }
  | { state: "loading" }
  | { state: "files"; files: unknown[] }
  | { state: "animation"; animation: unknown }
  | { state: "failed"; message: string };

/** Takes dropped files for one page while it is open. Returns what turns it off again. */
export function takeDrops(page: "checksum" | "animation", enabled: boolean, onupdate: (update: PageDrop) => void) {
  if (!enabled) return;
  const updates = new Channel<PageDrop>();
  updates.onmessage = onupdate;
  void invoke("enable_page_drop", { page, enabled: true, updates }).catch(() => {});
  return () => void invoke("enable_page_drop", { page, enabled: false, updates: new Channel<PageDrop>() }).catch(() => {});
}
