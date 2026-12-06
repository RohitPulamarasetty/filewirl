// Runs before CSS so the first rendered frame uses the saved/system appearance.
(() => {
  const key = "filewirl-theme";
  const media = matchMedia("(prefers-color-scheme: dark)");
  const valid = (value) => ["light", "dark", "system"].includes(value);
  const page = { light: "#f4f4f6", dark: "#0d0e11" };
  let preference = "system";
  try {
    const saved = localStorage.getItem(key);
    if (valid(saved)) preference = saved;
  } catch {}
  document.documentElement.classList.add("js");
  // Screenshots are <picture> elements with a dark and a light <source>. Without
  // script the browser follows the system setting; with it, the site's own
  // appearance (including the manual toggle) decides which source is eligible.
  function pictures(root, theme) {
    for (const source of root.querySelectorAll?.("source[data-scheme]") ?? [])
      source.media = source.dataset.scheme === theme ? "all" : "not all";
  }
  const watcher = new MutationObserver((records) => {
    const theme = document.documentElement.dataset.theme;
    for (const record of records)
      for (const node of record.addedNodes)
        if (node.nodeType === 1) pictures(node, theme);
  });
  watcher.observe(document.documentElement, { childList: true, subtree: true });
  addEventListener("DOMContentLoaded", () => watcher.disconnect(), {
    once: true,
  });
  function apply(value, persist = false) {
    preference = valid(value) ? value : "system";
    const theme =
      preference === "system" ? (media.matches ? "dark" : "light") : preference;
    const root = document.documentElement;
    root.dataset.theme = theme;
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute("content", page[theme]);
    root.dataset.appearance = preference;
    root.style.colorScheme = theme;
    root.style.backgroundColor = page[theme];
    pictures(document, theme);
    if (persist) {
      try {
        localStorage.setItem(key, preference);
      } catch {}
    }
    dispatchEvent(
      new CustomEvent("filewirl-appearance", { detail: { preference, theme } }),
    );
  }
  apply(preference);
  media.addEventListener("change", () => {
    if (preference === "system") apply("system");
  });
  addEventListener("storage", (event) => {
    if (event.key === key || event.key === null)
      apply(event.key === null ? "system" : event.newValue);
  });
  window.FilewirlAppearance = Object.freeze({
    reveal: async (value, control) => {
      const { revealAppearance } = await import("./appearance-reveal.js");
      return revealAppearance(() => apply(value, true), control);
    },
    apply,
    preference: () => preference,
  });
})();
