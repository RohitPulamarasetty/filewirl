/**
 * The performance choice as the interface sees it. Resource saver also trims
 * decoration (blur, soft shadows, transitions); it never changes saved files.
 */
import { invoke } from "@tauri-apps/api/core";

export type Mode = "automatic" | "resource-saver" | "max-performance";
export interface PerformanceView {
  mode: Mode;
  workers: number;
  preview_edge: number;
  cpus: number;
  total_memory: number | null;
  available_memory: number | null;
}

export const performance = $state<{ view: PerformanceView | null }>({ view: null });

function apply(view: PerformanceView | null) {
  performance.view = view;
  if (view) document.documentElement.dataset.performance = view.mode;
  else delete document.documentElement.dataset.performance;
}

export async function loadPerformance() {
  try {
    apply(await invoke<PerformanceView>("performance_get"));
  } catch {
    apply(null);
  }
}

export async function setPerformance(mode: Mode) {
  apply(await invoke<PerformanceView>("performance_set", { mode }));
}
