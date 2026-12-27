// Optional Google Analytics 4, off unless the build sets GA_MEASUREMENT_ID.
// Where the law allows it, visits are measured unless the visitor turned
// analytics off in the footer. Visitors from places that require consent first,
// and browsers that send Do Not Track or Global Privacy Control, are asked, and
// nothing is loaded from Google or stored before a yes.
// Turning analytics off sets Google's own "ga-disable-<ID>" switch so no further
// hit is sent, tells gtag consent is denied, and deletes the _ga and _ga_<ID>
// cookies from this site, in every open tab. Cookies Google may have set on
// other domains are not ours to read.
// The three advertising signals of Consent Mode v2 are always denied.
// See README.md.
// Events (one per action, never two for one click):
//   page_view (with content_group and URL pathname)
//   download_click {placement}      a link to the Download page
//   installer_download {os, format} an installer on GitHub Releases
//   release_link_click {}           the GitHub releases list or a release page
//   os_select {os}                  choosing a system on the Download page
//   tool_search {has_results}       once per page; the typed words are not sent
//   github_click {placement}        any other link to GitHub
//   nav_click {area, target}        other header and footer links
//   install_command_copy {os}
// Checking the setup: open any page with ?ga_debug=1; hits then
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
  let preference = read();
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
  // A browser that asks sites not to track needs a yes given while it says so;
  // an answer from before the setting was turned on doesn't count.
  const signal = navigator.doNotTrack === "1" || navigator.globalPrivacyControl === true;
  const YES = signal ? "granted-with-signal" : "granted";
  // Consent comes first in the EU and EEA (ePrivacy Directive, article 5(3)),
  // and in the United Kingdom, Switzerland and Quebec, where an exception for
  // Google Analytics is doubtful. India's rules start on 13 May 2027. The site
  // has no server to look up an address, so the time zone decides, and one
  // that says nothing about the place counts as "ask". Reviewed December 2026.
  const consentFirst = (() => {
    let zone = "";
    try {
      zone = Intl.DateTimeFormat().resolvedOptions().timeZone || "";
    } catch {}
    if (/^Asia\/(Kolkata|Calcutta)$/.test(zone)) return Date.now() >= Date.UTC(2027, 4, 13);
    return !zone.includes("/") || /^(Europe|Etc|Arctic)\//.test(zone) ||
      /^(Atlantic\/(Reykjavik|Canary|Madeira|Azores|Faroe|Faeroe|Jan_Mayen)|Africa\/Ceuta|Asia\/(Nicosia|Famagusta)|America\/(Toronto|Montreal|Martinique|Guadeloupe|Cayenne|Marigot|St_Barthelemy|Miquelon)|Indian\/(Reunion|Mayotte))$/.test(zone);
  })();
  const allowed = () => preference === YES || (!signal && !consentFirst && preference !== "denied");

  const osOf = (text) =>
    /\.(dmg|app\.tar\.gz)\b|macos/i.test(text) ? "macos" : /\.(exe|msi)\b|windows|powershell/i.test(text) ? "windows" : /\.(deb|rpm|appimage)\b|linux/i.test(text) ? "linux" : "other";
  // ?ga_debug=1 marks this tab's hits for GA4 DebugView. The visitor's choice still applies.
  const debug = /[?&]ga_debug=1\b/.test(location.search);
  // Query parameters, fragments and referrer paths can contain private text.
  const referrer = document.referrer ? new URL(document.referrer) : null;
  // The Google tag can also collect automatic events configured in GA4. A
  // referring page can send a full URL, so skip measurement for such arrivals.
  const safeReferrer = !referrer || (!referrer.search && !referrer.hash &&
    (referrer.origin === location.origin || referrer.pathname === "/"));
  const options = () => ({
    page_location: location.origin + location.pathname,
    page_referrer: referrer?.origin ?? "",
    content_group: document.querySelector('meta[name="content-group"]')?.content || "other",
    allow_google_signals: false,
    allow_ad_personalization_signals: false,
    ...(debug ? { debug_mode: true } : {}),
  });
  function removePrivateAddressParts() {
    const url = new URL(location.href);
    const category = url.searchParams.get("category");
    const knownCategory = [...document.querySelectorAll(".format-choice")].some((item) => item.dataset.category === category);
    url.search = "";
    if (url.pathname === "/features" && knownCategory) url.searchParams.set("category", category);
    const anchor = url.hash.slice(1);
    const realAnchor = document.getElementById(anchor) || (url.pathname === "/download" && /^(macos|windows|linux)$/.test(anchor));
    if (!realAnchor) url.hash = "";
    if (url.href !== location.href) history.replaceState(history.state, "", url);
  }
  let loaded = false;
  const send = (name, params) => {
    if (loaded && window.gtag) window.gtag("event", name, params);
  };
  const load = () => {
    if (loaded || !safeReferrer) return;
    // Enhanced measurement can use location.href independently of the options
    // we pass. Preserve known navigation state and remove arbitrary parameters
    // before loading the tag. Filters never write their typed text to the URL.
    removePrivateAddressParts();
    loaded = true;
    window[`ga-disable-${id}`] = false;
    if (window.gtag) {
      // The tag was loaded earlier in this page and then withdrawn: resume it.
      window.gtag("consent", "update", { ...NO_ADS, analytics_storage: "granted" });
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
    s.referrerPolicy = "no-referrer";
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
    } else if (url.hostname === "github.com") {
      send("github_click", { placement: area });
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
    preference = v;
    write(v);
    if (allowed()) load();
    else withdraw();
    if (panel?.isConnected) closeChoice(!panel.classList.contains("analytics-first"));
  };
  let panel;
  let reopen;
  // While that card is up the page ends that much lower, so the
  // footer can be scrolled clear of it and a focused link is never behind it.
  const room = new ResizeObserver(() => makeRoom());
  function makeRoom() {
    const height = panel?.isConnected && panel.classList.contains("analytics-first") ? `${Math.ceil(panel.offsetHeight) + 32}px` : "";
    document.body.style.paddingBottom = height;
    document.documentElement.style.scrollPaddingBottom = height;
  }
  function closeChoice(restoreFocus = false) {
    panel?.remove();
    room.disconnect();
    makeRoom();
    reopen?.setAttribute("aria-expanded", "false");
    reopen?.removeAttribute("aria-controls");
    if (restoreFocus) reopen?.focus();
  }
  // From the footer the panel opens beside its button and takes the focus. For
  // visitors who are asked first it is a card at the bottom of the page that
  // leaves focus alone.
  const ask = (first = false) => {
    closeChoice();
    panel = document.createElement("section");
    panel.id = "analytics-preferences";
    panel.className = first ? "analytics-preferences analytics-first" : "analytics-preferences";
    panel.setAttribute("aria-label", "Analytics preferences");
    const p = document.createElement("p");
    const on = allowed();
    p.append(first
      ? `${signal ? "Your browser asks websites not to track you. May this one" : "May this website"} count your visit with Google Analytics? Nothing is sent unless you accept. `
      : `Website analytics is ${on ? "on" : "off"}. Google Analytics counts page visits and download clicks. `);
    const more = document.createElement("a");
    more.href = "/privacy";
    more.textContent = "Privacy details";
    p.append(more);
    const yes = document.createElement("button");
    yes.type = "button";
    yes.className = `button ${first ? "button-secondary" : "button-primary"} button-small`;
    yes.textContent = on ? "Keep analytics on" : "Accept analytics";
    yes.addEventListener("click", () => choose(YES));
    const no = document.createElement("button");
    no.type = "button";
    no.className = "button button-secondary button-small";
    no.textContent = on ? "Turn off analytics" : "No thanks";
    no.addEventListener("click", () => choose("denied"));
    panel.append(p, no, yes);
    panel.addEventListener("keydown", (event) => {
      if (event.key === "Escape") closeChoice(!first);
    });
    if (first) {
      document.body.append(panel);
      room.observe(panel);
      return;
    }
    reopen.parentElement.append(panel);
    reopen.setAttribute("aria-expanded", "true");
    reopen.setAttribute("aria-controls", panel.id);
    no.focus();
  };
  const footer = document.querySelector(".footer-bottom");
  if (footer) {
    reopen = document.createElement("button");
    reopen.type = "button";
    reopen.className = "theme-system";
    reopen.textContent = "Analytics choice";
    reopen.setAttribute("aria-expanded", "false");
    reopen.addEventListener("click", () => {
      if (panel?.isConnected && !panel.classList.contains("analytics-first")) closeChoice(true);
      else ask();
    });
    const preferences = document.createElement("div");
    preferences.className = "analytics-control";
    preferences.append(reopen);
    footer.append(preferences);
  }
  // A choice made in another tab applies here at once.
  addEventListener("storage", (e) => {
    if (e.key !== KEY && e.key !== null) return;
    preference = e.newValue;
    closeChoice(panel?.contains(document.activeElement));
    if (allowed()) load();
    else withdraw();
  });
  if (allowed()) {
    load();
    return;
  }
  // Not allowed: make sure nothing from an earlier visit is left behind.
  window[`ga-disable-${id}`] = true;
  deleteCookies();
  // Asked until there is an answer. An arrival that would not be measured isn't asked.
  if ((signal || consentFirst) && preference !== "denied" && safeReferrer && footer) ask(true);
})();
