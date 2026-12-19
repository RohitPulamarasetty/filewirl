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
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && button.getAttribute("aria-expanded") === "true") {
      set(false);
      button.focus();
    }
  });
  matchMedia("(min-width: 1024px)").addEventListener("change", () => set(false));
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
    tab.addEventListener("click", () => { select(index); schedule(); });
    tab.addEventListener("keydown", (event) => {
      const next = {
        ArrowRight: (index + 1) % tabs.length,
        ArrowLeft: (index + tabs.length - 1) % tabs.length,
        Home: 0,
        End: tabs.length - 1,
      }[event.key];
      if (next === undefined) return;
      event.preventDefault();
      select(next);
      schedule();
      tabs[next].focus();
    });
    list.append(tab);
    return tab;
  });
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  let current = -1;
  let fade, ghost, transitionId = 0;
  const pause = root.querySelector("[data-slide-pause]");
  let timer, visible = false, hovering = false, focused = false, paused = false;
  function schedule() {
    clearTimeout(timer);
    if (!visible || hovering || focused || paused || reduced.matches || document.hidden) return;
    timer = setTimeout(() => { select((current + 1) % panels.length); schedule(); }, 5600);
  }
  if (pause) {
    pause.hidden = reduced.matches;
    pause.addEventListener("click", () => {
      paused = !paused;
      pause.textContent = paused ? "Resume" : "Pause";
      pause.setAttribute("aria-label", paused ? "Resume screenshot rotation" : "Pause screenshot rotation");
      schedule();
    });
  }
  root.addEventListener("pointerenter", () => { hovering = true; schedule(); });
  root.addEventListener("pointerleave", () => { hovering = false; schedule(); });
  root.addEventListener("focusin", () => { focused = true; schedule(); });
  root.addEventListener("focusout", e => { focused = root.contains(e.relatedTarget); schedule(); });
  document.addEventListener("visibilitychange", schedule);
  reduced.addEventListener("change", () => { if (pause) pause.hidden = reduced.matches; schedule(); });
  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(entries => {
      visible = entries.some(e => e.isIntersecting && e.intersectionRatio >= .2);
      schedule();
    }, {threshold: [.2]});
    observer.observe(root);
  }
  function select(next) {
    if (next === current) return;
    const id = ++transitionId;
    fade?.cancel();
    ghost?.remove();
    ghost = null;
    // Freeze the previous decoded screenshot in place while the next loads.
    if (current !== -1 && !reduced.matches) {
      const old = panels[current];
      const previous = old.querySelector("img");
      if (previous.complete && previous.naturalWidth && previous.currentSrc) {
        ghost = old.cloneNode(true);
        ghost.removeAttribute("id");
        ghost.removeAttribute("role");
        ghost.removeAttribute("aria-labelledby");
        ghost.className = "showcase-ghost";
        ghost.querySelector(".showcase-caption")?.remove();
        ghost.setAttribute("aria-hidden", "true");
        ghost.inert = true;
        ghost.querySelectorAll("source").forEach(source => source.remove());
        const image = ghost.querySelector("img");
        image.removeAttribute("srcset");
        image.removeAttribute("sizes");
        image.removeAttribute("fetchpriority");
        image.src = previous.currentSrc;
        root.querySelector(".showcase-panels").append(ghost);
      }
    }
    current = next;
    root.dataset.slide = String(next);
    tabs.forEach((tab, index) => {
      tab.setAttribute("aria-selected", String(index === next));
      tab.tabIndex = index === next ? 0 : -1;
      panels[index].hidden = index !== next;
    });
    const image = panels[next].querySelector("img");
    image.loading = "eager";
    if (ghost) {
      const overlay = ghost;
      const ready = image.decode ? image.decode().catch(() => {}) : Promise.resolve();
      Promise.race([ready, new Promise(resolve => setTimeout(resolve, 1200))]).then(() => {
        if (id !== transitionId || !overlay.isConnected) return;
        fade = overlay.animate([{opacity: 1}, {opacity: 0}], {
          duration: 480, easing: "ease-in-out", fill: "forwards"
        });
        fade.finished.catch(() => {}).then(() => {
          overlay.remove();
          if (ghost === overlay) ghost = null;
        });
      });
    }
  }
  reduced.addEventListener("change", () => { ++transitionId; fade?.cancel(); ghost?.remove(); ghost = null; });
  list.hidden = false;
  select(0);
  schedule();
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
        for (const el of document.querySelectorAll("[data-count-sep], [data-count-icon], [data-count-downloads]")) el.removeAttribute("hidden");
      }
    })
    .catch(() => {});
})();

// ── Hero screenshot grows into its full width over the first screenful of scrolling.
(() => {
  const showcase = document.querySelector("[data-showcase]");
  if (!showcase || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  let queued = false;
  const update = () => {
    queued = false;
    const progress = Math.min(1, Math.max(0, scrollY / (innerHeight * 0.55)));
    showcase.style.setProperty("--expand", progress.toFixed(3));
  };
  const queue = () => {
    if (!queued) {
      queued = true;
      requestAnimationFrame(update);
    }
  };
  addEventListener("scroll", queue, { passive: true });
  addEventListener("resize", queue, { passive: true });
  update();
})();


// Independent FAQ stacks: expanding one answer must not stretch its neighbour.
for (const list of document.querySelectorAll(".faq-list")) {
  const items = [...list.children].filter(el => el.matches("details"));
  if (items.length < 4) continue;
  const split = Math.ceil(items.length / 2);
  const columns = [document.createElement("div"), document.createElement("div")];
  columns.forEach(column => { column.className = "faq-column"; list.append(column); });
  items.forEach((item, index) => columns[index < split ? 0 : 1].append(item));
  list.classList.add("has-columns");
}

// The decorative footer texture is only downloaded as the footer approaches.
const signature = document.querySelector(".footer-signature");
if (signature) {
  if ("IntersectionObserver" in window) {
    const artworkObserver = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        signature.classList.add("art-ready");
        artworkObserver.disconnect();
      }
    }, { rootMargin: "240px" });
    artworkObserver.observe(signature);
  } else signature.classList.add("art-ready");
}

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
