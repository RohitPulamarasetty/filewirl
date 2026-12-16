// Filewirl's own choice controls, driven as a person would. A dropdown is opened
// and an option clicked; a segmented set, preset cards, aspect tiles or the
// position grid are radio groups whose options carry their value.
const isGroup = async (control) => (await control.getAttribute("role")) === "radiogroup";
export async function chooseOption(trigger, value) {
  if (await isGroup(trigger)) return void (await trigger.locator(`[data-value="${value}"]`).click());
  const id = await trigger.getAttribute("aria-controls");
  await trigger.click();
  await trigger.page().locator(`[id="${id}"] [role="option"][data-value="${value}"]`).click();
}
/** The value the closed control shows. */
export const chosenOption = async (control) => (await control.getAttribute("data-value")) ?? control.inputValue();
/** Every value the control offers. */
export async function offeredOptions(trigger) {
  const enabled = (options) => options.filter((x) => !x.querySelector("input:disabled") && !x.disabled).map((x) => x.dataset.value);
  if (await isGroup(trigger)) return trigger.locator("[data-value]").evaluateAll(enabled);
  const id = await trigger.getAttribute("aria-controls");
  await trigger.click();
  const values = await trigger.page().locator(`[id="${id}"] [role="option"]`).evaluateAll((o) => o.map((x) => x.dataset.value));
  await trigger.page().keyboard.press("Escape");
  return values;
}
