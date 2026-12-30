/**
 * What each tool was left with, for as long as Filewirl is open. Every way back to a tool finds its
 * settings here; a tool opened with other files starts afresh. Nothing is written to disk, and
 * passwords are left out by the tools that have them.
 */
export class ToolMemory<T> {
  #left = new Map<string, { files: string; state: T }>();
  keep(tool: string, files: string, state: T) {
    if (tool) this.#left.set(tool, { files, state });
  }
  recall(tool: string, files: string): T | undefined {
    const left = this.#left.get(tool);
    return left?.files === files ? left.state : undefined;
  }
  forget(tool: string) {
    this.#left.delete(tool);
  }
}
