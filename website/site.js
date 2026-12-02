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
      function choose(id) {
        const platform = data.platforms.find((p) => p.id === id);
        document.querySelector("#download-platform").textContent =
          `Filewirl for ${platform.name}`;
        const primary = document.querySelector("#download-primary");
        const artifact = platform.artifacts.find(
          (a) =>
            a.verified === true &&
            /^https:\/\/github\.com\/RohitPulamarasetty\/filewirl\/releases\/download\//.test(
              a.url,
            ) &&
            a.sha256 &&
            a.version,
        );
        document.querySelector("#download-explanation").textContent = artifact
          ? `Verified release ${artifact.version}.`
          : platform.description;
        primary.href = artifact ? artifact.url : data.source_archive;
        let label = primary.querySelector("span");
        if (!label) {
          label = document.createElement("span");
          primary.replaceChildren(label);
        }
        label.textContent = artifact
          ? `Download for ${platform.name}`
          : "Download source";
        primary.toggleAttribute("download", !!artifact);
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
      document.querySelector("#download-explanation").textContent =
        "Check GitHub Releases for verified downloads, or build from source.";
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
