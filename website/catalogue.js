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
          const file = create("span", "catalogue-icon");
          file.setAttribute("aria-hidden", "true");
          file.innerHTML = category.icon_svg ?? "";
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
        availability = document.querySelector("#availability-filter");
      const total = data.categories.reduce((n, c) => n + c.tools.length, 0);
      const reduced = () =>
        matchMedia("(prefers-reduced-motion: reduce)").matches;
      // The format chips are rendered into the page; they only need behaviour.
      document.querySelectorAll(".format-choice").forEach((button) =>
        button.addEventListener("click", () => {
          category = button.dataset.category;
          history.replaceState(
            null,
            "",
            category === "all"
              ? "features.html"
              : `features.html?category=${category}`,
          );
          render();
        }),
      );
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
      const studio = new Map(
        (data.studio_tools ?? []).map((t) => [t.title.toLowerCase(), t]),
      );
      function card(tool) {
        const item = create("li", "tool-card");
        item.dataset.tool = tool.id;
        item.dataset.availability = tool.status;
        const mark = create("span", "tool-operation-icon");
        mark.setAttribute("aria-hidden", "true");
        mark.innerHTML = tool.icon_svg ?? "";
        item.append(
          mark,
          create(
            "span",
            `tool-badge status-${tool.status}`,
            data.statuses[tool.status],
          ),
          create("h3", "", tool.name),
        );
        // Compact cards: the first sentence shows; the rest and the formats sit
        // behind a Details disclosure, matching the generated page.
        const parts = /^([\s\S]+?[.!?])\s+([\s\S]+)$/.exec(tool.description);
        item.append(create("p", "", parts ? parts[1] : tool.description));
        const implemented = studio.get(tool.name.toLowerCase());
        if ((parts && parts[2]) || implemented) {
          const more = create("details", "tool-more");
          more.append(create("summary", "", "Details"));
          if (parts) more.append(create("p", "", parts[2]));
          if (implemented)
            more.append(
              create(
                "small",
                "tool-formats",
                `Inputs: ${implemented.input_formats.join(", ").toUpperCase()} · Output: ${implemented.output}`,
              ),
            );
          item.append(more);
        }
        return item;
      }
      function render() {
        const query = search.value.trim().toLocaleLowerCase();
        const current = data.categories.find((group) => group.id === category);
        document.querySelector("#directory-heading").textContent = query
          ? "Search results"
          : current?.name || "All tools";
        let count = 0;
        directory.replaceChildren();
        document
          .querySelectorAll(".format-choice")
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
          section.style.setProperty("--group", group.hue);
          const heading = create("div", "tool-group-heading");
          const icon = create("span", "group-icon");
          icon.setAttribute("aria-hidden", "true");
          icon.innerHTML = group.icon_svg ?? "";
          const name = create("h2", "", group.name);
          name.id = `category-${group.id}`;
          const title = create("div");
          title.append(name, create("p", "", group.summary));
          heading.append(
            icon,
            title,
            create(
              "span",
              "group-tool-count",
              `${tools.length} ${tools.length === 1 ? "tool" : "tools"}`,
            ),
          );
          const list = create("ul", "tool-cards");
          list.append(...tools.map(card));
          section.append(heading, list);
          directory.append(section);
          if (!reduced())
            section.animate(
              [
                { opacity: 0, translate: "0 8px" },
                { opacity: 1, translate: "0 0" },
              ],
              { duration: 240, easing: "cubic-bezier(.2,.8,.2,1)" },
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
