import { invoke } from "@tauri-apps/api/core";

// All preview consumers share native admission. Pending full previews take
// priority over thumbnails; abandoning a waiter never starts a second decoder.
type ImageTask = {
  id: string;
  edge: number;
  signal: AbortSignal;
  generation: number;
  resolve: (uri: string | null) => void;
};
type Task = ImageTask | { operation: () => Promise<void> };
const foreground: Task[] = [],
  background: Task[] = [];
const cache = new Map<string, string>();
let generation = 0;
let running = false,
  characters = 0;
const cacheLimit = 12 * 1024 * 1024;

async function drain() {
  if (running) return;
  running = true;
  try {
    for (;;) {
      const task = foreground.shift() ?? background.shift();
      if (!task) break;
      if ("operation" in task) {
        await task.operation();
        continue;
      }
      if (task.signal.aborted) {
        task.resolve(null);
        continue;
      }
      const key = `${task.id}:${task.edge}`;
      let uri = cache.get(key) ?? null;
      if (uri) {
        cache.delete(key);
        cache.set(key, uri);
      } else {
        try {
          uri = await invoke<string | null>("preview_image", {
            id: task.id,
            maxEdge: task.edge,
          });
        } catch {
          uri = null;
        }
        if (
          uri &&
          !task.signal.aborted &&
          task.generation === generation &&
          uri.length <= cacheLimit
        ) {
          while (cache.size >= 64 || characters + uri.length > cacheLimit) {
            const oldest = cache.keys().next().value;
            if (oldest === undefined) break;
            characters -= cache.get(oldest)!.length;
            cache.delete(oldest);
          }
          cache.set(key, uri);
          characters += uri.length;
        }
      }
      task.resolve(task.signal.aborted ? null : uri);
    }
  } finally {
    running = false;
  }
}
export function requestPreview(
  id: string,
  edge: number,
  signal: AbortSignal,
  thumbnail = false,
) {
  return new Promise<string | null>((resolve) => {
    (thumbnail ? background : foreground).push({
      id,
      edge,
      signal,
      generation,
      resolve,
    });
    queueMicrotask(() => {
      void drain();
    });
  });
}

/** A part of a picture at its actual pixels; null when it can't be made. */
export function requestDetail(id: string, area: { x: number; y: number; width: number; height: number }, signal: AbortSignal) {
  const { x, y, width, height } = area;
  return runPreviewOperation(() => invoke<string>("preview_detail", { id, from: { x, y }, width, height }), signal).catch(() => null);
}

export function clearPreviewCache() {
  generation++;
  cache.clear();
  characters = 0;
}

export function runPreviewOperation<T>(
  operation: () => Promise<T>,
  signal: AbortSignal,
): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    foreground.push({
      operation: async () => {
        if (signal.aborted) {
          reject("Preview cancelled.");
          return;
        }
        // A preview from before the window reloaded may still be finishing.
        for (let tries = 0; ; tries++) {
          try {
            resolve(await operation());
            return;
          } catch (error) {
            if (signal.aborted || tries >= 20 || !String(error).includes("Another preview is loading")) {
              reject(error);
              return;
            }
            await new Promise((next) => setTimeout(next, 150));
            if (signal.aborted) {
              reject("Preview cancelled.");
              return;
            }
          }
        }
      },
    });
    queueMicrotask(() => {
      void drain();
    });
  });
}
