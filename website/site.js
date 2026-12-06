// Behaviour shared by every page: appearance controls, reveals, header,
// mobile menu, the Studio showcase, FAQ and release-aware download buttons.
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

for (const button of document.querySelectorAll(".theme-toggle")) {
  const sync = () => {
    const dark = document.documentElement.dataset.theme === "dark";
    const label = `Switch to ${dark ? "light" : "dark"} appearance`;
    button.setAttribute("aria-label", label);
    button.title = label;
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
  document.querySelectorAll(".reveal").forEach((el) => observer.observe(el));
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
      pill.querySelector("b").textContent = platform.name === "macOS" ? "Mac" : platform.name;
      pill.querySelector("span").textContent = artifact
        ? `Free download${waiting.length ? ` · ${waiting.join(" and ")} coming` : ""}`
        : `Free and open source · ${platform.name} installer coming`;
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
          if (a && p.id === platform?.id) text.append(" · ", Object.assign(document.createElement("b"), { textContent: a.version }), ` · ${release.megabytes(a.bytes)}`);
          span.append(img, text);
          return span;
        }),
      );
    }
  });

// ── Header, menu, preview note ──────────────────────────────────────────
const header = document.querySelector(".site-header");
const directoryBar = document.querySelector(".directory-bar");
let frame;
function updateHeader() {
  frame = null;
  header?.classList.toggle("is-scrolled", scrollY > 8);
  if (directoryBar && getComputedStyle(directoryBar).position === "sticky")
    directoryBar.classList.toggle(
      "is-stuck",
      directoryBar.getBoundingClientRect().top <= (header?.offsetHeight ?? 0) + 1 && scrollY > 8,
    );
}
addEventListener(
  "scroll",
  () => {
    if (!frame) frame = requestAnimationFrame(updateHeader);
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
  matchMedia("(min-width: 821px)").addEventListener("change", () => set(false));
})();

// ── Studio screenshot tabs ──────────────────────────────────────────────
// Panels share one grid cell with a fixed aspect ratio, so switching never
// moves the page. Hidden screens load only when their tab is approached.
(() => {
  const root = document.querySelector("[data-showcase]");
  if (!root) return;
  const tabs = [...root.querySelectorAll('[role="tab"]')];
  const panels = tabs.map((tab) => document.getElementById(tab.getAttribute("aria-controls")));
  let current = 0;
  let fade;
  const wake = (index) =>
    panels[index].querySelectorAll("img").forEach((img) => (img.loading = "eager"));
  const ready = (index) => {
    const img = panels[index].querySelector("img");
    return Promise.race([
      img?.decode?.().catch(() => {}) ?? Promise.resolve(),
      new Promise((resolve) => setTimeout(resolve, 600)),
    ]);
  };
  async function select(next) {
    if (next === current) return;
    const previous = current;
    current = next;
    fade?.cancel();
    tabs.forEach((tab, index) => {
      tab.setAttribute("aria-selected", String(index === next));
      tab.tabIndex = index === next ? 0 : -1;
    });
    wake(next);
    panels[next].hidden = false;
    panels[next].style.zIndex = "2";
    panels[previous].style.zIndex = "1";
    panels.forEach((panel, index) => {
      if (index !== next && index !== previous) panel.hidden = true;
    });
    if (!reduced()) {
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
        [{ opacity: 0, transform: "scale(1.025) translateY(14px)", filter: "blur(6px)" }, { opacity: 1, transform: "scale(1) translateY(0)", filter: "blur(0)" }],
        { duration: 560, easing },
      );
      try {
        await fade.finished;
      } catch {
        out.cancel();
        return;
      }
      out.cancel();
    }
    if (current === next) panels[previous].hidden = true;
  }
  tabs.forEach((tab, index) => {
    for (const type of ["pointerenter", "focus"]) tab.addEventListener(type, () => wake(index), { once: true });
    tab.addEventListener("click", () => select(index));
    tab.addEventListener("keydown", (event) => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      const jump = { Home: 0, End: tabs.length - 1 }[event.key];
      if (step === undefined && jump === undefined) return;
      event.preventDefault();
      const next = jump ?? (index + step + tabs.length) % tabs.length;
      select(next);
      tabs[next].focus();
    });
  });
})();

// ── FAQ: smooth open and close; native <details> keeps keyboard support ──
for (const details of document.querySelectorAll(".faq-list details")) {
  const summary = details.querySelector("summary");
  let animation;
  summary.addEventListener("click", (event) => {
    if (reduced()) return;
    event.preventDefault();
    animation?.cancel();
    const from = details.offsetHeight;
    const options = { duration: 280, easing: "cubic-bezier(.2,.8,.2,1)" };
    if (details.open) {
      details.classList.add("closing");
      animation = details.animate(
        { height: [`${from}px`, `${summary.offsetHeight}px`] },
        options,
      );
      animation.onfinish = () => {
        details.open = false;
        details.classList.remove("closing");
      };
      animation.oncancel = () => details.classList.remove("closing");
    } else {
      details.open = true;
      animation = details.animate(
        { height: [`${summary.offsetHeight}px`, `${details.offsetHeight}px`] },
        options,
      );
    }
  });
}
