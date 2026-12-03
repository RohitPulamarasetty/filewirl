// Resolve appearance before styles paint; no service or account is involved.
(() => {
  const media = matchMedia("(prefers-color-scheme: dark)");
  const valid = (value) => ["system", "light", "dark"].includes(value);
  let preference = "system";
  try {
    const saved = localStorage.getItem("filewirl-theme");
    if (valid(saved)) preference = saved;
  } catch {}
  const theme = () =>
    preference === "system" ? (media.matches ? "dark" : "light") : preference;
  function apply(value, persist = false) {
    preference = valid(value) ? value : "system";
    const resolved = theme();
    document.documentElement.dataset.theme = resolved;
    document.documentElement.style.colorScheme = resolved;
    document.documentElement.style.backgroundColor =
      resolved === "dark" ? "#10141b" : "#f6f7fa";
    if (persist) {
      try {
        localStorage.setItem("filewirl-theme", preference);
      } catch {}
    }
    dispatchEvent(new Event("studio-appearance"));
  }
  media.addEventListener("change", () => {
    if (preference === "system") apply(preference);
  });
  addEventListener("storage", (event) => {
    if (event.key === "filewirl-theme" || event.key === null)
      apply(event.newValue);
  });
  window.StudioAppearance = Object.freeze({
    preference: () => preference,
    theme,
    set: (value) => apply(value, true),
  });
  apply(preference);
})();
