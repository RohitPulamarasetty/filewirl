// Runs before CSS so the first rendered frame uses the saved/system appearance.
(() => {
  const key = "filewirl-theme";
  const media = matchMedia("(prefers-color-scheme: dark)");
  const valid = (value) => ["light", "dark", "system"].includes(value);
  let preference = "system";
  try {
    const saved = localStorage.getItem(key);
    if (valid(saved)) preference = saved;
  } catch {}
  function apply(value, persist = false) {
    preference = valid(value) ? value : "system";
    const theme =
      preference === "system" ? (media.matches ? "dark" : "light") : preference;
    const root = document.documentElement;
    root.dataset.theme = theme;
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute("content", theme === "dark" ? "#10141b" : "#f6f7fa");
    root.dataset.appearance = preference;
    root.style.colorScheme = theme;
    root.style.backgroundColor = theme === "dark" ? "#10141b" : "#f6f7fa";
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
