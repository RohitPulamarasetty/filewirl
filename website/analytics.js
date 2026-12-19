// Optional Google Analytics 4, off unless the build sets GA_MEASUREMENT_ID.
// Nothing is loaded from Google and nothing is stored before the visitor
// accepts. Do Not Track and Global Privacy Control count as "no".
// Withdrawing (No thanks after Accept, or Do Not Track / GPC) sets Google's
// own "ga-disable-<ID>" switch so no further hit is sent, tells gtag consent is
// denied, and deletes the _ga and _ga_<ID> cookies from this site, in every
// open tab. Cookies Google may have set on other domains are not ours to read.
// Consent Mode v2: the tag is only loaded after Accept (basic mode), and all
// four signals are set first; the three advertising ones are always denied.
// No arrival popup: visitors may explicitly enable measurement in the footer.
// The site does not look up the country and never loads Google without a yes. See docs/upgrade/analytics-verification.md.
// Events (one per action, never two for one click):
//   page_view (with content_group; address without query or fragment)
//   download_click {placement}      a link to the Download page
//   installer_download {os, format} an installer on GitHub Releases
//   release_link_click {}           the GitHub releases list or a release page
//   os_select {os}                  choosing a system on the Download page
//   tool_search {has_results}       once per page; the typed words are not sent
//   nav_click {area, target}        other header and footer links
//   install_command_copy {os}
// Checking the setup: open any page with ?ga_debug=1 after accepting; hits then
// carry debug_mode, so they appear in GA4 > Admin > DebugView within seconds.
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
  // Google Analytics' cookies: _ga, _ga_<container>, and the older _gid/_gat*.
  const GA_COOKIE = /^(_ga|_ga_[A-Za-z0-9]+|_gid|_gat(_[A-Za-z0-9_-]+)?)$/;
  const deleteCookies = () => {
    const host = location.hostname;
    const parts = host.split(".");
    const domains = [undefined, host];
    // gtag chooses the highest domain it may write to (for example the bare
    // domain of a custom domain), so try every parent that has two labels or more.
    if (!/^[\d.]+$/.test(host) && !host.includes(":"))
      for (let i = 1; i < parts.length - 1; i++) domains.push(parts.slice(i).join("."), "." + parts.slice(i).join("."));
    const names = document.cookie.split(";").map((c) => c.split("=")[0].trim()).filter((n) => GA_COOKIE.test(n));
    for (const name of names)
      for (const domain of domains)
        for (const path of ["/", location.pathname.replace(/[^/]*$/, "") || "/"])
          document.cookie = `${name}=; Max-Age=0; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=${path}${domain ? `; domain=${domain}` : ""}; SameSite=Lax${location.protocol === "https:" ? "; Secure" : ""}`;
  };
  const NO_ADS = { ad_storage: "denied", ad_user_data: "denied", ad_personalization: "denied" };
  // Stop sending and remove what Google stored. Safe to call at any time.
  const withdraw = () => {
    window[`ga-disable-${id}`] = true;
    if (loaded && window.gtag) window.gtag("consent", "update", { ...NO_ADS, analytics_storage: "denied" });
    loaded = false;
    deleteCookies();
    // A hit already in flight may still write its cookie; clear once more.
    setTimeout(deleteCookies, 500);
  };
  const refused = navigator.doNotTrack === "1" || navigator.globalPrivacyControl === true;

  const osOf = (text) =>
    /\.(dmg|app\.tar\.gz)\b|macos/i.test(text) ? "macos" : /\.(exe|msi)\b|windows|powershell/i.test(text) ? "windows" : /\.(deb|rpm|appimage)\b|linux/i.test(text) ? "linux" : "other";
  // ?ga_debug=1 marks this tab's hits for GA4 DebugView. Consent still applies.
  const debug = /[?&]ga_debug=1\b/.test(location.search);
  // What page_view reports: no query or fragment, which could hold typed text.
  const address = () => location.origin + location.pathname;
  const options = () => ({
    page_location: address(),
    page_referrer: document.referrer ? new URL(document.referrer).origin : "",
    content_group: document.querySelector('meta[name="content-group"]')?.content || "other",
    allow_google_signals: false,
    allow_ad_personalization_signals: false,
    ...(debug ? { debug_mode: true } : {}),
  });
  let loaded = false;
  const send = (name, params) => {
    if (loaded && window.gtag) window.gtag("event", name, params);
  };
  const load = () => {
    if (loaded) return;
    loaded = true;
    window[`ga-disable-${id}`] = false;
    if (window.gtag) {
      // The tag was loaded earlier in this page and then withdrawn: resume it.
      window.gtag("consent", "update", { ...NO_ADS, analytics_storage: "granted" });
      window.gtag("config", id, { ...options(), send_page_view: false });
      return;
    }
    window.dataLayer = window.dataLayer || [];
    window.gtag = function () {
      window.dataLayer.push(arguments);
    };
    window.gtag("consent", "default", { ...NO_ADS, analytics_storage: "denied" });
    window.gtag("consent", "update", { analytics_storage: "granted" });
    window.gtag("js", new Date());
    window.gtag("config", id, options());
    const s = document.createElement("script");
    s.async = true;
    s.src = `https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(id)}`;
    document.head.append(s);
  };
  const RELEASES = "/RohitPulamarasetty/filewirl/releases";
  document.addEventListener("click", (e) => {
    if (e.target.closest?.(".quick-command .button")) {
      send("install_command_copy", { os: osOf(document.querySelector("#install-heading")?.textContent || "") });
      return;
    }
    const a = e.target.closest?.("a[href]");
    if (!a) return;
    const url = new URL(a.href, location.href);
    const area = a.closest(".site-header") ? "header" : a.closest(".site-footer") ? "footer" : "body";
    if (url.hostname === "github.com" && url.pathname.startsWith(RELEASES)) {
      const file = url.pathname.startsWith(`${RELEASES}/download/`) ? url.pathname.split("/").pop() : "";
      const format = file.match(/\.(dmg|exe|msi|appimage|deb|rpm)$/i)?.[1].toLowerCase();
      if (format) send("installer_download", { os: osOf(a.href), format });
      else send("release_link_click", {});
    } else if (url.origin === location.origin && url.pathname === "/download" && location.pathname !== "/download") {
      send("download_click", { placement: area });
    } else if (area !== "body") {
      // Only the site's own link targets, never anything a visitor typed.
      send("nav_click", { area, target: url.origin === location.origin ? url.pathname + url.hash : url.hostname });
    }
  });
  document.addEventListener("change", (e) => {
    if (e.target.matches?.('input[name="platform"]')) send("os_select", { os: e.target.value });
  });
  // That the tool search was used, and whether it found anything. Never the words.
  let searchTimer;
  let searched = false;
  document.addEventListener("input", (e) => {
    if (searched || e.target.id !== "tool-search") return;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      if (!loaded || e.target.value.trim().length < 2) return;
      searched = true;
      send("tool_search", { has_results: document.querySelector("#empty-search")?.hidden ? "yes" : "no" });
    }, 1000);
  });

  const choose = (v) => {
    write(v);
    banner?.remove();
    if (v === "granted") load();
    else withdraw();
  };
  let banner;
  const ask = () => {
    banner = document.createElement("section");
    banner.className = "consent-banner";
    banner.setAttribute("aria-label", "Analytics choice");
    const p = document.createElement("p");
    p.append("Allow optional website analytics from Google? Google receives usage and device information, not your files. ");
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
    // Reopening only asks again; the earlier choice stays in force until a new one is made.
    reopen.addEventListener("click", () => {
      if (!banner?.isConnected) ask();
      banner?.querySelector("button")?.focus();
    });
    if (!refused) footer.append(reopen);
    else {
      // Say why nothing is measured, so an owner testing from a browser that
      // sends Do Not Track or Global Privacy Control is not left guessing.
      const note = document.createElement("span");
      note.className = "analytics-note";
      note.textContent = "Analytics off: your browser asks sites not to track you.";
      footer.append(note);
    }
  }
  // A choice made in another tab applies here at once.
  addEventListener("storage", (e) => {
    if (e.key !== KEY) return;
    banner?.remove();
    if (e.newValue === "granted" && !refused) load();
    else withdraw();
  });
  const saved = read();
  if (refused || saved !== "granted") {
    // Not allowed: make sure nothing from an earlier visit is left behind.
    window[`ga-disable-${id}`] = true;
    deleteCookies();
  }
  if (refused) return;
  if (saved === "granted") load();
  // No automatic prompt. The footer opens the choice when requested.
})();
