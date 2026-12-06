for (const button of document.querySelectorAll(".theme-toggle")) {
  const sync = () => {
    const dark = document.documentElement.dataset.theme === "dark";
    button.setAttribute(
      "aria-label",
      `Switch to ${dark ? "light" : "dark"} appearance`,
    );
    button.title = `Switch to ${dark ? "light" : "dark"} appearance`;
  };
  sync();
  button.addEventListener("click", () => {
    window.FilewirlAppearance.reveal(
      document.documentElement.dataset.theme === "dark" ? "light" : "dark",
      button,
    );
  });
  addEventListener("filewirl-appearance", sync);
}
for (const button of document.querySelectorAll(".theme-system")) {
  const sync = () => {
    button.disabled = window.FilewirlAppearance.preference() === "system";
  };
  sync();
  button.addEventListener("click", () =>
    window.FilewirlAppearance.reveal("system", button),
  );
  addEventListener("filewirl-appearance", sync);
}
if ("IntersectionObserver" in window) {
  document.documentElement.classList.add("has-reveals");
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries)
        if (entry.isIntersecting) {
          entry.target.classList.add("in-view");
          observer.unobserve(entry.target);
        }
    },
    { threshold: 0.06 },
  );
  document
    .querySelectorAll(".reveal")
    .forEach((element) => observer.observe(element));
}
// ── Release metadata ────────────────────────────────────────────────────
// downloads.json is the single source for versions, installers and sizes.
// Only artifacts that are verified and hosted on this repository's GitHub
// Releases are ever offered.
const release = (() => {
  const REPO_PATH = /^\/RohitPulamarasetty\/filewirl\/releases\/download\/[^/]+\/[^/]+$/;
  const extensions = {
    macos: /\.dmg$/i,
    windows: /\.(exe|msi)$/i,
    linux: /\.(AppImage|deb|rpm|tar\.gz)$/i,
  };
  const verifiedInstaller = (platform, artifact) => {
    if (
      artifact.verified !== true ||
      !/^[a-f0-9]{64}$/.test(artifact.sha256) ||
      !artifact.version ||
      !Number.isSafeInteger(artifact.bytes) ||
      artifact.bytes <= 0
    )
      return false;
    try {
      const url = new URL(artifact.url);
      return (
        url.origin === "https://github.com" &&
        !url.search &&
        !url.hash &&
        REPO_PATH.test(url.pathname) &&
        extensions[platform.id]?.test(url.pathname)
      );
    } catch {
      return false;
    }
  };
  const platformOf = () => {
    const ua = navigator.userAgentData?.platform || navigator.platform || "";
    const agent = navigator.userAgent || "";
    if (/android|iphone|ipad|ipod/i.test(agent)) return null;
    if (/mac/i.test(ua) && navigator.maxTouchPoints <= 1) return "macos";
    if (/win/i.test(ua)) return "windows";
    if (/linux|cros|x11/i.test(ua + agent)) return "linux";
    return null;
  };
  const megabytes = (bytes) => `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  const data = fetch("downloads.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .catch(() => null);
  return { data, verifiedInstaller, platformOf, megabytes };
})();
window.FilewirlRelease = release;

// Download buttons outside the download page follow the visitor's system.
const downloadButtons = document.querySelectorAll("[data-download]");
if (downloadButtons.length)
  release.data.then((data) => {
    if (!data) return;
    const platform = data.platforms.find((p) => p.id === release.platformOf());
    const artifact = platform?.artifacts.find((a) => release.verifiedInstaller(platform, a));
    const meta = document.querySelector("[data-download-meta]");
    for (const button of downloadButtons) {
      if (platform) {
        button.querySelector("[data-download-label]").textContent = `Download for ${platform.name}`;
        button.href = `download.html#${platform.id}`;
      }
    }
    const pill = document.querySelector("[data-status-pill]");
    const hasInstaller = (p) => p.artifacts.some((a) => release.verifiedInstaller(p, a));
    if (pill && platform) {
      const waiting = data.platforms.filter((p) => !hasInstaller(p)).map((p) => p.name);
      pill.querySelector("b").textContent = "Open source";
      pill.querySelector("span").textContent = artifact
        ? `Free for ${platform.name}${waiting.length ? ` · ${waiting.join(" and ")} coming` : ""}`
        : `Free · ${platform.name} installer coming`;
    }
    if (meta) {
      const icons = { macos: "apple", windows: "windows11", linux: "linux" };
      meta.replaceChildren(
        ...data.platforms.map((p) => {
          const a = p.artifacts.find((x) => release.verifiedInstaller(p, x));
          const span = document.createElement("span");
          const img = Object.assign(document.createElement("img"), {
            className: "brand-icon", src: `assets/icons/${icons[p.id]}.svg`, alt: "", width: 15, height: 15, draggable: false,
          });
          const text = document.createElement("span");
          text.append(a ? `${p.name} · ${a.architecture}` : `${p.name} planned`);
          span.append(img, text);
          return span;
        }),
      );
    }
  });

const header = document.querySelector(".site-header");
let scrollFrame;
function updateHeader() {
  scrollFrame = null;
  header?.classList.toggle("is-scrolled", scrollY > 16);
}
addEventListener(
  "scroll",
  () => {
    if (!scrollFrame) scrollFrame = requestAnimationFrame(updateHeader);
  },
  { passive: true },
);
updateHeader();

for (const info of document.querySelectorAll(".preview-info")) {
  info.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && info.open) {
      event.preventDefault();
      event.stopPropagation();
      info.open = false;
      info.querySelector("summary").focus();
    }
  });
  document.addEventListener("pointerdown", (event) => {
    if (!info.contains(event.target)) info.open = false;
  });
}

// Mobile menu: links stay visible without script; with it they fold into a panel.
(() => {
  const button = document.querySelector(".menu-button");
  const menu = document.querySelector("#site-menu");
  if (!button || !menu) return;
  const set = (open) => {
    document.documentElement.classList.toggle("nav-open", open);
    button.setAttribute("aria-expanded", String(open));
    button.setAttribute("aria-label", open ? "Close menu" : "Menu");
  };
  button.addEventListener("click", () =>
    set(button.getAttribute("aria-expanded") !== "true"),
  );
  menu.addEventListener("click", (event) => {
    if (event.target.closest("a")) set(false);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && button.getAttribute("aria-expanded") === "true") {
      set(false);
      button.focus();
    }
  });
  matchMedia("(min-width: 881px)").addEventListener("change", () => set(false));
})();

// Studio screenshot tabs. Without script every screen is shown in turn.
(() => {
  const root = document.querySelector("[data-showcase]");
  if (!root) return;
  const panels = [...root.querySelectorAll(".showcase-panel")];
  const list = root.querySelector('[role="tablist"]');
  const tabs = panels.map((panel, index) => {
    const tab = document.createElement("button");
    tab.type = "button";
    tab.role = "tab";
    tab.id = `tab-${panel.id}`;
    tab.textContent = panel.dataset.title;
    tab.setAttribute("aria-controls", panel.id);
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tab.id);
    tab.addEventListener("click", () => select(index));
    tab.addEventListener("keydown", (event) => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      if (step === undefined) return;
      event.preventDefault();
      const next = (index + step + tabs.length) % tabs.length;
      select(next);
      tabs[next].focus();
    });
    list.append(tab);
    return tab;
  });
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let current = 0;
  let fade;
  const wake = (index) =>
    panels[index].querySelectorAll("img").forEach((img) => (img.loading = "eager"));
  const ready = (index) =>
    Promise.race([
      panels[index].querySelector("img")?.decode?.().catch(() => {}) ?? Promise.resolve(),
      new Promise((resolve) => setTimeout(resolve, 600)),
    ]);
  // Panels share one grid cell, so switching never moves the page.
  async function select(next, first = false) {
    const previous = current;
    if (!first && next === previous) return;
    current = next;
    fade?.cancel();
    tabs.forEach((tab, index) => {
      tab.setAttribute("aria-selected", String(index === next));
      tab.tabIndex = index === next ? 0 : -1;
    });
    wake(next);
    panels[next].hidden = false;
    if (first || reduced.matches) {
      panels.forEach((panel, index) => (panel.hidden = index !== next));
      return;
    }
    panels[next].style.zIndex = "2";
    panels[previous].style.zIndex = "1";
    panels.forEach((panel, index) => {
      if (index !== next && index !== previous) panel.hidden = true;
    });
    panels[next].style.opacity = "0";
    await ready(next);
    if (current !== next) return;
    panels[next].style.opacity = "";
    const easing = "cubic-bezier(.2,.8,.2,1)";
    const out = panels[previous].animate(
      [{ opacity: 1, transform: "scale(1)" }, { opacity: 0, transform: "scale(.985) translateY(-6px)" }],
      { duration: 380, easing, fill: "forwards" },
    );
    fade = panels[next].animate(
      [{ opacity: 0, transform: "scale(1.02) translateY(12px)", filter: "blur(5px)" }, { opacity: 1, transform: "scale(1) translateY(0)", filter: "blur(0)" }],
      { duration: 520, easing },
    );
    try {
      await fade.finished;
    } catch {
      out.cancel();
      return;
    }
    out.cancel();
    if (current === next) panels[previous].hidden = true;
    panels[next].style.zIndex = "";
  }
  list.hidden = false;
  select(0, true);
})();

// ── Releases link: shows the newest published release ───────────────────────
// The badge starts from downloads.json (same origin, so opening the site never
// contacts a third party). When the visitor points at, focuses or touches the
// link, it asks GitHub once for the newest release, pre-releases included, and
// remembers the answer for half an hour. "New" appears when a release has been
// published since the visitor last opened the link.
(() => {
  const badge = document.querySelector("[data-release-badge]");
  if (!badge) return;
  const link = badge.closest("a");
  const KEY = "filewirl-release";
  const SEEN = "filewirl-release-seen";
  const store = (area) => {
    try {
      return window[area];
    } catch {
      return null;
    }
  };
  let current = "";
  const show = (tag) => {
    if (!tag || tag === current) return;
    current = tag;
    const seen = store("localStorage")?.getItem(SEEN);
    const fresh = Boolean(seen) && seen !== tag;
    badge.classList.toggle("is-new", fresh);
    badge.textContent = fresh ? `New · ${tag}` : tag;
    badge.hidden = false;
    link.setAttribute("aria-label", `Releases, latest ${tag}${fresh ? ", new" : ""}`);
    if (!seen) store("localStorage")?.setItem(SEEN, tag);
  };
  link.addEventListener("click", () => current && store("localStorage")?.setItem(SEEN, current));
  release.data.then((data) => {
    const version = data?.platforms.flatMap((p) => p.artifacts).find((a) => a.verified && a.version)?.version;
    if (version) show(/^v/.test(version) ? version : `v${version}`);
  });
  const live = () => {
    try {
      const value = JSON.parse(store("sessionStorage")?.getItem(KEY) ?? "null");
      if (value && Date.now() - value.at < 30 * 60 * 1000) return show(value.tag);
    } catch {}
    fetch("https://api.github.com/repos/RohitPulamarasetty/filewirl/releases?per_page=1", { headers: { Accept: "application/vnd.github+json" } })
      .then((r) => {
        if (!r.ok) throw Error();
        return r.json();
      })
      .then((list) => {
        const tag = list[0]?.tag_name;
        if (!/^[\w.+-]{1,40}$/.test(tag ?? "")) throw Error();
        store("sessionStorage")?.setItem(KEY, JSON.stringify({ tag, at: Date.now() }));
        show(tag);
      })
      .catch(() => {});
  };
  for (const type of ["pointerenter", "focus", "touchstart"]) link.addEventListener(type, live, { once: true, passive: true });
})();
