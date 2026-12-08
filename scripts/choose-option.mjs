// Filewirl's own dropdown, driven as a person would: open, then click an option.
export async function chooseOption(trigger, value) {
  const id = await trigger.getAttribute("aria-controls");
  await trigger.click();
  await trigger.page().locator(`[id="${id}"] [role="option"][data-value="${value}"]`).click();
}
/** The value the closed dropdown shows. */
export const chosenOption = async (control) => (await control.getAttribute("data-value")) ?? control.inputValue();
/** Every value an open-and-close of the dropdown offers. */
export async function offeredOptions(trigger) {
  const id = await trigger.getAttribute("aria-controls");
  await trigger.click();
  const values = await trigger.page().locator(`[id="${id}"] [role="option"]`).evaluateAll((o) => o.map((x) => x.dataset.value));
  await trigger.page().keyboard.press("Escape");
  return values;
}
