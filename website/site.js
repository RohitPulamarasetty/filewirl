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
const downloads = document.querySelector("[data-downloads]");
if (downloads) {
  const primary = document.querySelector("#download-primary");
  const file = document.querySelector("#download-file");
  function disableDownload() {
    primary.removeAttribute("href");
    primary.removeAttribute("download");
    primary.setAttribute("aria-disabled", "true");
    primary.setAttribute(
      "aria-label",
      "Download unavailable for the selected platform",
    );
    file.hidden = true;
  }
  primary.addEventListener("click", (event) => {
    if (primary.getAttribute("aria-disabled") === "true")
      event.preventDefault();
  });
  fetch("downloads.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .then((data) => {
      const ua = navigator.userAgentData?.platform || navigator.platform || "";
      const detected =
        /mac/i.test(ua) && navigator.maxTouchPoints <= 1
          ? "macos"
          : /win/i.test(ua)
            ? "windows"
            : /linux/i.test(ua) && !/android/i.test(navigator.userAgent)
              ? "linux"
              : null;
      const options = document.querySelector("#platform-options");
      function verifiedInstaller(platform, artifact) {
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
          const extensions = {
            macos: /\.dmg$/i,
            windows: /\.(exe|msi)$/i,
            linux: /\.(AppImage|deb|rpm|tar\.gz)$/i,
          };
          return (
            url.origin === "https://github.com" &&
            !url.search &&
            !url.hash &&
            /^\/RohitPulamarasetty\/filewirl\/releases\/download\/[^/]+\/[^/]+$/.test(
              url.pathname,
            ) &&
            extensions[platform.id]?.test(url.pathname)
          );
        } catch {
          return false;
        }
      }
      function choose(id) {
        const platform = data.platforms.find((p) => p.id === id);
        document.querySelector("#download-platform").textContent =
          `Filewirl for ${platform.name}`;
        const artifact = platform.artifacts.find((a) =>
          verifiedInstaller(platform, a),
        );
        disableDownload();
        document.querySelector("#download-explanation").textContent =
          platform.description;
        if (artifact) {
          primary.href = artifact.url;
          primary.setAttribute("download", "");
          primary.removeAttribute("aria-disabled");
          primary.setAttribute(
            "aria-label",
            `Download Filewirl for ${platform.name}`,
          );
          file.textContent = `${artifact.format} · ${artifact.architecture} · ${(artifact.bytes / 1024 / 1024).toFixed(1)} MB · ${artifact.version}`;
          file.hidden = false;
        }
        primary.querySelector("span").textContent = "Download";
      }
      for (const platform of data.platforms) {
        const label = document.createElement("label");
        const radio = document.createElement("input");
        radio.type = "radio";
        radio.name = "platform";
        radio.value = platform.id;
        radio.checked = platform.id === (detected || "macos");
        const image = document.createElement("img");
        image.className = "brand-icon";
        image.src = platform.icon;
        image.alt = "";
        image.width = 24;
        image.height = 24;
        image.draggable = false;
        const name = document.createElement("span");
        name.textContent = platform.name;
        label.append(radio, image, name);
        options.append(label);
        radio.addEventListener("change", () => choose(platform.id));
      }
      if (detected)
        document.querySelector("#platform-hint").textContent =
          `${data.platforms.find((p) => p.id === detected).name} detected · choose any platform`;
      choose(detected || "macos");
    })
    .catch(() => {
      disableDownload();
      document.querySelector("#download-explanation").textContent =
        "Download availability could not be loaded. Check GitHub Releases and try again.";
    });
}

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
