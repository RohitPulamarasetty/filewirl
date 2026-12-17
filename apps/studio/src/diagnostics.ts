/** A short text for bug reports. It never holds file names or folder paths. */
export function diagnostics(facts: {
  version: string;
  system: string;
  performance: { mode: string; cpus: number; total_memory: number | null } | null;
  scale: number;
  media: string;
  codecs: { codec: string; decode: string[]; encode: string[] }[];
}) {
  const p = facts.performance;
  const list = (v: string[]) => v.join(", ") || "none";
  return [
    `Filewirl ${facts.version || "(version unknown)"}`,
    `System: ${facts.system}`,
    p
      ? `Processing: ${p.mode}, ${p.cpus} processors, ${p.total_memory ? `${Math.round(p.total_memory / 2 ** 30)} GB memory` : "memory unknown"}`
      : "Processing: unknown",
    `Interface size: ${Math.round(facts.scale * 100)}%`,
    `Encoders: ${facts.media || "not reported"}`,
    ...facts.codecs.map((c) => `${c.codec}: opens with ${list(c.decode)}; saves with ${list(c.encode)}`),
  ].join("\n");
}
