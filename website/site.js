for (const select of document.querySelectorAll(".theme-select")) {
  select.value = window.FilewirlAppearance.preference();
  select.addEventListener("change", () =>
    window.FilewirlAppearance.apply(select.value, true),
  );
  addEventListener("filewirl-appearance", (event) => {
    select.value = event.detail.preference;
  });
}
requestAnimationFrame(() =>
  requestAnimationFrame(() =>
    document.documentElement.classList.add("theme-ready"),
  ),
);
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
        primary.href = artifact
          ? artifact.url
          : "https://github.com/RohitPulamarasetty/filewirl/blob/main/CONTRIBUTING.md";
        primary.textContent = artifact
          ? `Download for ${platform.name}`
          : "Build from source";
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
