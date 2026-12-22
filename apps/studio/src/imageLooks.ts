/** Colour looks: ready-made ones, and ones a person saves on this computer. */
export const NEUTRAL = {
  exposure: 0, contrast: 0, highlights: 0, shadows: 0,
  temperature: 0, tint: 0, saturation: 0, vibrance: 0,
  sepia: 0, grayscale: false,
};
export type Tone = typeof NEUTRAL;
export type Look = { name: string; tone: Tone };
const look = (name: string, tone: Partial<Tone>): Look => ({ name, tone: { ...NEUTRAL, ...tone } });
export const LOOKS: Look[] = [
  look("Vivid", { vibrance: 45, contrast: 12 }),
  look("Warm", { temperature: 35, vibrance: 10 }),
  look("Cool", { temperature: -35, vibrance: 5 }),
  look("Soft", { contrast: -18, shadows: 25, highlights: -20 }),
  look("Dramatic", { contrast: 28, highlights: -35, shadows: 20, vibrance: 15 }),
  look("Faded", { exposure: 0.2, contrast: -30, saturation: -20 }),
  look("Black & white", { grayscale: true, contrast: 10 }),
  look("Sepia", { sepia: 75 }),
];
const KEY = "filewirl-image-looks";
export const MOST_LOOKS = 20;

export const sameTone = (a: Tone, b: Tone) => (Object.keys(NEUTRAL) as (keyof Tone)[]).every((k) => a[k] === b[k]);

/** Anything unreadable or out of range is ignored rather than applied. */
export function savedLooks(): Look[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (!Array.isArray(list)) return [];
    return list
      .filter((l) => typeof l?.name === "string" && l.name.trim() && l.tone && typeof l.tone === "object")
      .slice(0, MOST_LOOKS)
      .map((l) => {
        const tone: Tone = { ...NEUTRAL, grayscale: l.tone.grayscale === true };
        for (const key of Object.keys(NEUTRAL) as (keyof Tone)[]) {
          const [low, high] = key === "exposure" ? [-5, 5] : key === "sepia" ? [0, 100] : [-100, 100];
          const value = l.tone[key];
          if (key !== "grayscale" && Number.isFinite(value) && value >= low && value <= high) tone[key] = key === "exposure" ? Math.round(value * 10) / 10 : Math.round(value);
        }
        return { name: l.name.trim().slice(0, 40), tone };
      });
  } catch {
    return [];
  }
}
export function keepLooks(looks: Look[]): boolean {
  try {
    localStorage.setItem(KEY, JSON.stringify(looks.slice(0, MOST_LOOKS)));
    return true;
  } catch {
    return false;
  }
}
