(() => {
  const directory = document.querySelector("#tool-directory");
  const index = document.querySelector("[data-category-index]");
  const create = (tag, className, text) => {
    const el = document.createElement(tag);
    if (className) el.className = className;
    if (text !== undefined) el.textContent = text;
    return el;
  };
  fetch("features.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .then((data) => {
      document
        .querySelectorAll("[data-availability]")
        .forEach((el) => (el.textContent = data.availability));
      if (index)
        for (const category of data.categories) {
          const link = create("a", "category-index-row");
          link.href = `features.html?category=${category.id}`;
          const file = create("span", "catalogue-file", category.format);
          file.setAttribute("aria-hidden", "true");
          const copy = create("div");
          copy.append(
            create("h3", "", category.name),
            create("p", "", category.summary),
          );
          link.append(
            file,
            copy,
            create("span", "category-count", `${category.tools.length} tools`),
          );
          index.append(link);
        }
      if (!directory) return;
      let category =
        new URLSearchParams(location.search).get("category") || "all";
      if (!data.categories.some((c) => c.id === category)) category = "all";
      const search = document.querySelector("#tool-search"),
        availability = document.querySelector("#availability-filter"),
        filters = document.querySelector("#category-filters");
      const total = data.categories.reduce((n, c) => n + c.tools.length, 0);
      const formats = document.querySelector("[data-format-browser]");
      formats?.replaceChildren();
      for (const group of data.categories) {
        const button = create("button", "format-choice");
        button.type = "button";
        button.dataset.category = group.id;
        button.setAttribute("aria-pressed", String(category === group.id));
        button.setAttribute("aria-label", `Browse ${group.name}`);
        const file = create("span", "format-file");
        const paper = document.createElementNS(
          "http://www.w3.org/2000/svg",
          "svg",
        );
        paper.setAttribute("viewBox", "0 0 72 88");
        paper.setAttribute("aria-hidden", "true");
        const path = document.createElementNS(
          "http://www.w3.org/2000/svg",
          "path",
        );
        path.setAttribute(
          "d",
          "M12 1h28l31 31v43a12 12 0 0 1-12 12H12A11 11 0 0 1 1 76V12A11 11 0 0 1 12 1Zm28 0v20a11 11 0 0 0 11 11h20",
        );
        paper.append(path);
        file.append(paper, create("b", "", group.format));
        button.append(file, create("span", "", group.name));
        button.addEventListener("click", () => {
          category = group.id;
          history.replaceState(null, "", `features.html?category=${category}`);
          render();
          document.querySelector("#directory").scrollIntoView({
            behavior: matchMedia("(prefers-reduced-motion: reduce)").matches
              ? "instant"
              : "smooth",
            block: "start",
          });
        });
        formats?.append(button);
      }
      document.addEventListener("keydown", (event) => {
        if (
          event.key === "/" &&
          !event.metaKey &&
          !event.ctrlKey &&
          !event.altKey &&
          !event.target.closest("input,textarea,select,[contenteditable]")
        ) {
          event.preventDefault();
          search.focus();
          search.select();
        }
      });
      for (const item of [
        { id: "all", name: "All tools", tools: Array(total) },
        ...data.categories,
      ]) {
        const button = create("button", "category-filter");
        button.type = "button";
        button.dataset.category = item.id;
        button.append(
          create("span", "", item.name),
          create("span", "filter-count", String(item.tools.length)),
        );
        button.setAttribute("aria-pressed", String(category === item.id));
        button.addEventListener("click", () => {
          category = item.id;
          history.replaceState(
            null,
            "",
            category === "all"
              ? "features.html"
              : `features.html?category=${category}`,
          );
          render();
        });
        filters.append(button);
      }
      function render() {
        const query = search.value.trim().toLocaleLowerCase();
        document.querySelector("#directory-heading").textContent = query
          ? "Search results"
          : data.categories.find((group) => group.id === category)?.name ||
            "All tools";
        let count = 0;
        directory.replaceChildren();
        document
          .querySelectorAll(".category-filter, .format-choice")
          .forEach((b) =>
            b.setAttribute(
              "aria-pressed",
              String(b.dataset.category === category),
            ),
          );
        for (const group of data.categories) {
          if (category !== "all" && group.id !== category) continue;
          const tools = group.tools.filter(
            (tool) =>
              (availability.value === "all" ||
                tool.status === availability.value) &&
              `${group.name} ${tool.name} ${tool.description}`
                .toLocaleLowerCase()
                .includes(query),
          );
          if (!tools.length) continue;
          count += tools.length;
          const section = create("section", "tool-group");
          section.setAttribute("aria-labelledby", `category-${group.id}`);
          const heading = create("div", "tool-group-heading");
          const name = create("h2", "", group.name);
          name.id = `category-${group.id}`;
          const title = create("div");
          title.append(name, create("p", "", group.summary));
          heading.append(
            create("span", "group-format", group.format),
            title,
            create("span", "group-tool-count", `${tools.length} tools`),
          );
          section.append(heading);
          const list = create("ul", "tool-list");
          for (const tool of tools) {
            const row = create("li", "tool-row");
            row.dataset.tool = tool.id;
            row.dataset.availability = tool.status;
            const copy = create("div");
            copy.append(
              create("h3", "", tool.name),
              create("p", "", tool.description),
            );
            const implemented=data.studio_tools?.find(t=>t.title.toLowerCase()===tool.name.toLowerCase());
            if(implemented){copy.append(create('small','tool-formats',`Inputs: ${implemented.input_formats.join(', ').toUpperCase()} · Output: ${implemented.output}`));}
            const aliases={'image-svg-rasterize':'convert','image-target':'compress','image-adjustments':'adjust','image-canvas':'canvas','image-watermark':'watermark','image-metadata':'metadata','image-batch':'convert','image-export':'convert','image-palette':'palette','image-exif-inspect':'metadata','image-preview':'resize','image-icons':'icons','image-animation-frames':'animation','file-checksum':'checksum','file-inspect':'metadata'};
            const visual=implemented??data.studio_tools?.find(t=>t.id===aliases[tool.id]);
            const mark=create('span','tool-operation-icon');mark.setAttribute('aria-hidden','true');
            if(visual?.icon_svg){mark.innerHTML=visual.icon_svg;row.append(mark);}
            const status = create(
              "span",
              `tool-status status-${tool.status}`,
              { source: "✓", development: "◐", planned: "○" }[tool.status],
            );
            status.setAttribute("aria-label", data.statuses[tool.status]);
            status.setAttribute("role", "img");
            status.title = data.statuses[tool.status];
            row.append(copy, status);
            list.append(row);
          }
          section.append(list);
          directory.append(section);
          if (!matchMedia("(prefers-reduced-motion: reduce)").matches)
            section.animate(
              [
                { opacity: 0, translate: "0 7px" },
                { opacity: 1, translate: "0 0" },
              ],
              { duration: 220, easing: "cubic-bezier(.2,.8,.2,1)" },
            );
        }
        document.querySelector("#tool-count").textContent =
          `${count} of ${total} tools${query ? ` matching “${search.value.trim()}”` : ""}`;
        document.querySelector("#empty-search").hidden = count > 0;
      }
      search.addEventListener("input", render);
      availability.addEventListener("change", render);
      document.querySelector("#clear-filters").addEventListener("click", () => {
        search.value = "";
        availability.value = "all";
        category = "all";
        history.replaceState(null, "", "features.html");
        render();
        search.focus();
      });
      render();
    })
    .catch(() => {
      if (directory)
        directory.textContent =
          "The catalogue could not load. Reload the page or read features.json.";
    });
})();
