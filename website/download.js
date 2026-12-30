// Download page. Everything shown here, including versions, installers,
// architectures, sizes and install steps, comes from downloads.json, so a new
// release only needs that file to change.
(async () => {
  const root = document.querySelector("[data-downloads]");
  if (!root) return;
  // Never leave the page blank if something below fails.
  setTimeout(() => root.removeAttribute("data-loading"), 8000);
  const release = window.FilewirlRelease;
  const el = (tag, className, text) => {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  };
  const title = document.querySelector("#download-platform");
  const tag = document.querySelector("#release-tag");
  const explanation = document.querySelector("#download-explanation");
  const builds = document.querySelector("#download-builds");
  const install = document.querySelector("#download-install");
  const steps = document.querySelector("#download-steps");
  const requirements = document.querySelector("#download-requirements");
  const options = document.querySelector("#platform-options");
  const releases = "https://github.com/RohitPulamarasetty/filewirl/releases";

  const data = await release.data;
  if (!data) {
    root.removeAttribute("data-loading");
    explanation.textContent = "Download information could not be loaded. Check GitHub Releases and try again.";
    return;
  }
  const detected = release.platformOf();
  // The CPU family is only exposed to scripts as a hint; fall back to the first listed build.
  let architecture = null;
  try {
    const hints = await navigator.userAgentData?.getHighEntropyValues(["architecture"]);
    architecture = { arm: "arm64", x86: "x64" }[hints?.architecture] ?? null;
  } catch {}
  const available = (platform) => platform.artifacts.filter((a) => release.verifiedInstaller(platform, a));

  // Earlier full releases for the chosen system, from the same release records.
  const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
  function showOlder(platform) {
    const versions = (Array.isArray(data.older) ? data.older : [])
      .map((r) => ({ ...r, files: (r.platforms?.[platform.id] ?? []).filter((a) => release.verifiedInstaller(platform, a)) }))
      .filter((r) => r.files.length);
    document.querySelector("#older-list").replaceChildren(
      ...(versions.length
        ? versions.map((r) => {
            const row = el("div", "older-row");
            const about = el("div");
            about.append(el("b", "", `Filewirl ${r.version}`), el("span", "", day.format(new Date(`${r.published}T00:00:00Z`))));
            const links = el("div", "older-links");
            for (const file of r.files) {
              const link = el("a", "text-link", `${file.format.replace(/ \(.*/, "")} · ${release.megabytes(file.bytes)}`);
              link.href = file.url;
              link.setAttribute("download", "");
              link.setAttribute("aria-label", `Download Filewirl ${r.version} for ${platform.name}, ${file.format}, ${release.megabytes(file.bytes)}`);
              links.append(link);
            }
            const notes = el("a", "text-link", "Notes");
            Object.assign(notes, { href: `${releases}/tag/v${r.version}`, target: "_blank", rel: "noopener noreferrer" });
            notes.setAttribute("aria-label", `Release notes of Filewirl ${r.version}`);
            links.append(notes);
            row.append(about, links);
            return row;
          })
        : [el("p", "muted", `There is no older version for ${platform.name}.`)]),
    );
  }

  function choose(id) {
    const platform = data.platforms.find((p) => p.id === id) ?? data.platforms[0];
    const list = available(platform);
    const best = list.find((a) => a.arch?.includes(architecture)) ?? list[0];
    const ordered = best ? [best, ...list.filter((a) => a !== best)] : [];
    title.textContent = `Filewirl for ${platform.name}`;
    tag.textContent = best ? `${best.version}${best.development ? " · developer preview" : ""}` : "";
    explanation.textContent = best ? platform.description : platform.unavailable;
    requirements.textContent = platform.requirements ?? "";
    requirements.hidden = !platform.requirements;
    builds.replaceChildren();
    if (!ordered.length) {
      builds.append(el("p", "build-pending", `No ${platform.name} installer has been published yet.`));
      const follow = el("a", "button button-secondary button-small", "Follow releases on GitHub");
      follow.href = releases;
      follow.target = "_blank";
      follow.rel = "noopener noreferrer";
      follow.style.marginTop = "14px";
      builds.append(follow);
    }
    ordered.forEach((artifact, index) => {
      const row = el("div", "build");
      const info = el("div", "build-info");
      info.append(
        el("b", "", `${artifact.format} · ${artifact.architecture}`),
        el("span", "", `${release.megabytes(artifact.bytes)} · ${artifact.version}${artifact === best && list.length > 1 ? " · recommended" : ""}`),
      );
      info.lastChild.title = `${artifact.bytes.toLocaleString("en")} bytes (megabytes here are 1,000,000 bytes)`;
      const link = el("a", `button ${index === 0 ? "button-primary" : "button-secondary"}`);
      link.href = artifact.url;
      link.setAttribute("download", "");
      link.setAttribute("aria-label", `Download Filewirl for ${platform.name}, ${artifact.architecture}`);
      if (index === 0) link.id = "download-primary";
      link.innerHTML = '<svg viewBox="0 0 24 24" data-motion="download" aria-hidden="true"><path d="M12 4v11m-4.5-4.5L12 15l4.5-4.5M5 19.5h14"/></svg>';
      link.append(el("span", "", "Download"));
      row.append(info, link);
      builds.append(row);
    });
    if (ordered.length && platform.quick) {
      const quick = el("details", "quick-install");
      quick.append(el("summary", "", "Optional: install from the terminal"));
      const code = el("code", "", platform.quick.command);
      // Long commands scroll, so the keyboard must be able to reach them.
      code.tabIndex = 0;
      const copy = el("button", "button button-secondary button-small", "Copy");
      copy.type = "button";
      // The text is changed in place: Safari drops a click whose pressed text was replaced.
      const say = (label) => (copy.firstChild.data = label);
      let reset;
      copy.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(platform.quick.command);
          say("Copied");
        } catch {
          const range = document.createRange();
          range.selectNodeContents(code);
          getSelection().removeAllRanges();
          getSelection().addRange(range);
          say(platform.id === "macos" ? "Press Cmd+C" : "Press Ctrl+C");
        }
        clearTimeout(reset);
        reset = setTimeout(() => say("Copy"), 2000);
      });
      quick.append(el("p", "", platform.quick.text), el("div", "quick-command"));
      quick.lastChild.append(code, copy);
      builds.append(quick);
    }
    showOlder(platform);
    const guide = ordered.length ? (platform.install ?? []) : [];
    install.hidden = !guide.length;
    document.querySelector("#install-heading").textContent = `Install on ${platform.name}`;
    steps.replaceChildren(
      ...guide.map(([heading, text, help]) => {
        const item = el("li");
        item.append(el("b", "", heading), ` ${text}`);
        if (help) {
          const link = el("a", "text-link", help[0]);
          link.href = help[1];
          item.append(" ", link);
        }
        return item;
      }),
    );
    history.replaceState(null, "", `#${platform.id}`);
  }

  const wanted = location.hash.slice(1);
  const initial = data.platforms.some((p) => p.id === wanted) ? wanted : detected ?? data.platforms[0].id;
  for (const platform of data.platforms) {
    const label = el("label", "platform-option");
    const radio = el("input");
    radio.type = "radio";
    radio.name = "platform";
    radio.value = platform.id;
    radio.checked = platform.id === initial;
    const icon = el("img", "brand-icon");
    Object.assign(icon, { src: platform.icon, alt: "", width: 30, height: 30, draggable: false });
    const text = el("span");
    const list = available(platform);
    text.append(
      el("b", "", platform.name),
      el("small", "", list.length ? [...new Set(list.map((a) => a.architecture))].join(", ") : "Not published yet"),
    );
    label.append(radio, icon, text);
    options.append(label);
    radio.addEventListener("change", () => choose(platform.id));
  }
  if (detected) {
    const name = data.platforms.find((p) => p.id === detected)?.name;
    if (name) document.querySelector("#platform-hint").textContent = `${name} detected. Switch below if needed.`;
  }
  choose(initial);
  root.removeAttribute("data-loading");
})();
