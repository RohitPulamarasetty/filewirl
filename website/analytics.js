// Optional Google Analytics 4, off unless the build sets GA_MEASUREMENT_ID.
// Nothing is loaded from Google and nothing is stored before the visitor
// accepts. Do Not Track and Global Privacy Control count as "no".
// Events: page_view, download_click {os}, install_command_copy {os}.
// No file names, contents or paths are ever sent; the site never sees them.
(() => {
  if (window.__filewirlAnalytics) return;
  window.__filewirlAnalytics = true;
  const id = document.querySelector('meta[name="ga-measurement-id"]')?.content;
  if (!id || !/^G-[A-Z0-9]{6,12}$/.test(id)) return;
  const KEY = "filewirl-analytics";
  const read = () => {
    try {
      return localStorage.getItem(KEY);
    } catch {
      return null;
    }
  };
  const write = (v) => {
    try {
      localStorage.setItem(KEY, v);
    } catch {}
  };
  const refused = navigator.doNotTrack === "1" || navigator.globalPrivacyControl === true;

  const osOf = (text) =>
    /\.(dmg|app\.tar\.gz)\b|macos/i.test(text) ? "macos" : /\.(exe|msi)\b|windows|powershell/i.test(text) ? "windows" : /\.(deb|rpm|appimage)\b|linux/i.test(text) ? "linux" : "other";
  let loaded = false;
  const send = (name, params) => {
    if (loaded && window.gtag) window.gtag("event", name, params);
  };
  const load = () => {
    if (loaded) return;
    loaded = true;
    window.dataLayer = window.dataLayer || [];
    window.gtag = function () {
      window.dataLayer.push(arguments);
    };
    window.gtag("js", new Date());
    window.gtag("config", id, { allow_google_signals: false, allow_ad_personalization_signals: false });
    const s = document.createElement("script");
    s.async = true;
    s.src = `https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(id)}`;
    document.head.append(s);
  };
  document.addEventListener("click", (e) => {
    const a = e.target.closest?.("a[href]");
    if (a && /\/releases\/(download\/|latest)/.test(a.href)) send("download_click", { os: osOf(a.href) });
    const b = e.target.closest?.(".quick-command .button");
    if (b) send("install_command_copy", { os: osOf(document.querySelector("#install-heading")?.textContent || "") });
  });

  const choose = (v) => {
    write(v);
    banner?.remove();
    if (v === "granted") load();
  };
  let banner;
  const ask = () => {
    banner = document.createElement("section");
    banner.className = "consent-banner";
    banner.setAttribute("aria-label", "Analytics choice");
    const p = document.createElement("p");
    p.append("Allow anonymous website analytics from Google? Files are never involved. ");
    const more = document.createElement("a");
    more.href = "/privacy";
    more.textContent = "Details";
    p.append(more);
    const yes = document.createElement("button");
    yes.type = "button";
    yes.className = "button button-primary button-small";
    yes.textContent = "Accept analytics";
    yes.addEventListener("click", () => choose("granted"));
    const no = document.createElement("button");
    no.type = "button";
    no.className = "button button-secondary button-small";
    no.textContent = "No thanks";
    no.addEventListener("click", () => choose("denied"));
    banner.append(p, no, yes);
    document.body.append(banner);
  };
  const footer = document.querySelector(".footer-bottom");
  if (footer) {
    const reopen = document.createElement("button");
    reopen.type = "button";
    reopen.className = "theme-system";
    reopen.textContent = "Analytics choice";
    reopen.addEventListener("click", () => {
      write("");
      if (!banner?.isConnected) ask();
    });
    if (!refused) footer.append(reopen);
  }
  const saved = read();
  if (refused) return;
  if (saved === "granted") load();
  else if (saved !== "denied") ask();
})();
