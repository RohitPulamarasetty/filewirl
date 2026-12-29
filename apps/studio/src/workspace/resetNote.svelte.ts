/** Says that a Reset worked. Kept outside the button, which a tool may draw afresh as it resets. */
export const resetNote = $state({ shown: false });

let timer: ReturnType<typeof setTimeout> | undefined;

export function sayReset() {
  clearTimeout(timer);
  resetNote.shown = true;
  timer = setTimeout(() => (resetNote.shown = false), 2500);
}
