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
      artifact?.verified !== true ||
      !/^[a-f0-9]{64}$/.test(artifact.sha256) ||
      !artifact.version ||
      !Number.isSafeInteger(artifact.bytes) ||
      artifact.bytes <= 0
    )
      return false;
    try {
      const url = new URL(artifact.url);
      const tag = url.pathname.split("/").at(-2);
      return (
        url.origin === "https://github.com" &&
        !url.search &&
        !url.hash &&
        REPO_PATH.test(url.pathname) &&
        tag === `v${artifact.version}` &&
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
  // Decimal megabytes (1 MB = 1,000,000 bytes), the unit macOS Finder and the
  // GitHub release asset list use. The download page says so beside the sizes.
  const megabytes = (bytes) => `${(bytes / 1e6).toFixed(1)} MB`;
  const data = fetch("/downloads.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    // Anything that is not a list of platforms with artifact lists is treated as unreadable.
    .then((d) => (Array.isArray(d?.platforms) && d.platforms.length && d.platforms.every((p) => p && typeof p.id === "string" && Array.isArray(p.artifacts)) ? d : null))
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
      // Only name a system in the button when it has a published installer.
      if (platform) {
        if (artifact)
          button.querySelector("[data-download-label]").textContent = `Download for ${platform.name}`;
        button.href = `/download#${platform.id}`;
      }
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
          text.append(a ? `${p.name} · ${a.architecture}` : `${p.name} not published yet`);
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
  document.addEventListener("pointerdown", (event) => {
    if (button.getAttribute("aria-expanded") === "true" && !menu.contains(event.target) && !button.contains(event.target))
      set(false);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && button.getAttribute("aria-expanded") === "true") {
      set(false);
      button.focus();
    }
  });
  matchMedia("(min-width: 1024px)").addEventListener("change", () => set(false));
})();

// Studio screenshot tabs. Without script every screenshot is simply shown.
(() => {
  const root = document.querySelector("[data-showcase]");
  if (!root) return;
  const panels = [...root.querySelectorAll(".showcase-panel")];
  const list = root.querySelector('[role="tablist"]');
  const select = (next) => {
    tabs.forEach((tab, index) => {
      tab.setAttribute("aria-selected", String(index === next));
      tab.tabIndex = index === next ? 0 : -1;
      panels[index].hidden = index !== next;
    });
    panels[next].querySelector("img").loading = "eager";
  };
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
      const next = { ArrowRight: (index + 1) % panels.length, ArrowLeft: (index + panels.length - 1) % panels.length, Home: 0, End: panels.length - 1 }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      select(next);
      tabs[next].focus();
    });
    list.append(tab);
    return tab;
  });
  list.hidden = false;
  select(0);
})();

// ── GitHub stars and downloads: a same-origin file refreshed by a scheduled workflow
// (twice a day and on every release). Visitors never contact GitHub. A missing,
// malformed or implausible number simply leaves that counter out.
(() => {
  const stars = document.querySelector("[data-star-label]");
  const downloads = document.querySelector("[data-count-downloads]");
  if (!stars && !downloads) return;
  const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
  const valid = (n) => Number.isSafeInteger(n) && n >= 1 && n <= 1e9;
  const count = (n, one, many) => `${compact.format(n)} ${n === 1 ? one : many}`;
  fetch("/github-stats.json")
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((data) => {
      if (stars && valid(data.stars)) {
        const more = document.createElement("span");
        more.className = "pill-more";
        more.textContent = " on GitHub";
        stars.replaceChildren(count(data.stars, "star", "stars"), more);
      }
      if (downloads && valid(data.downloads)) {
        downloads.textContent = count(data.downloads, "download", "downloads");
        downloads.title = `${new Intl.NumberFormat("en").format(data.downloads)} installer downloads from GitHub releases, all versions`;
        downloads.hidden = false;
      }
    })
    .catch(() => {});
})();

// Some engines leave keyboard-focused links outside the viewport when moving
// between long sections. Correct only an actually offscreen focus, after
// native scrolling has had its chance; never scroll for pointer hover.
document.addEventListener("focusin", (event) => {
  const target = event.target;
  if (!(target instanceof HTMLElement) || !target.matches(":focus-visible") || target.matches(".skip-link")) return;
  requestAnimationFrame(() => {
    if (document.activeElement !== target) return;
    const box = target.getBoundingClientRect();
    if (box.height && box.width && (box.bottom <= 0 || box.top >= innerHeight || box.right <= 0 || box.left >= innerWidth)) {
      target.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" });
    }
  });
});
