// What a control is called must contain the words it shows, or someone who
// speaks to their computer ("click Dark theme") can't press it (WCAG 2.5.3).
// Compares the first words shown with the aria-label; decoration hidden from
// screen readers and signs such as + or ✓ are not words. The run button says
// "Done" for a moment after a run and keeps its name, so it is left out then; a drop-down
// shows its value, not its name.
export const misnamed = (page) =>
  page.evaluate(() => {
    const plain = (text) => text.replace(/\s+/g, " ").trim().toLowerCase();
    return [...document.querySelectorAll("button[aria-label], a[aria-label], summary[aria-label], [role=tab][aria-label], [role=menuitem][aria-label], [role=option][aria-label]")]
      .filter((control) => control.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && !control.classList.contains("is-done") && !control.matches("[role=combobox]") && !control.closest("[aria-hidden=true], [inert]"))
      .flatMap((control) => {
        const walk = document.createTreeWalker(control, NodeFilter.SHOW_TEXT);
        for (let text; (text = walk.nextNode()); ) {
          const box = text.parentElement;
          const shown = plain(text.data);
          if (!/\p{L}{2}/u.test(shown) || box.closest("[aria-hidden=true], svg") || !box.checkVisibility({ visibilityProperty: true, opacityProperty: true }) || box.getBoundingClientRect().width < 2) continue;
          const name = plain(control.getAttribute("aria-label"));
          return name.includes(shown) ? [] : [`shows “${shown}” but is called “${name}”`];
        }
        return [];
      });
  });
