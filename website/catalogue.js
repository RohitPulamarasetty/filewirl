(() => {
  const directory = document.querySelector("#tool-directory");
  const index = document.querySelector("[data-category-index]");
  const create = (tag, className, text) => {
    const el = document.createElement(tag);
    if (className) el.className = className;
    if (text !== undefined) el.textContent = text;
    return el;
  };
  // On the home page the catalogue loads as its section comes near, so the
  // first view stays light; the features page needs it at once.
  const near = new Promise((resolve) => {
    if (directory || !index || !("IntersectionObserver" in window)) return resolve();
    const watch = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          watch.disconnect();
          resolve();
        }
      },
      { rootMargin: "200px 0px" },
    );
    watch.observe(index);
  });
  near
    .then(() => fetch("features.json"))
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .then((data) => {
      const total = data.categories.reduce((n, c) => n + c.tools.filter((t) => t.status === "source").length, 0);
      if (index)
        for (const category of data.categories) {
          const link = create("a", "category-card");
          link.href = `features.html?category=${category.id}`;
          const top = create("div", "category-card-top");
          const file = create("span", "catalogue-icon");
          file.setAttribute("aria-hidden", "true");
          file.innerHTML = category.icon_svg ?? "";
          const ready = category.tools.filter((t) => t.status === "source");
          top.append(file, create("span", "category-count", `${ready.length} tools`));
          const examples = create("ul");
          examples.setAttribute("aria-label", "Example tools");
          for (const tool of ready.slice(0, 2)) examples.append(create("li", "", tool.name));
          link.append(
            top,
            create("h3", "", category.name),
            create("p", "", category.summary),
            examples,
          );
          index.append(link);
        }
      for (const stat of document.querySelectorAll("[data-stat]"))
        stat.textContent =
          stat.dataset.stat === "tools"
            ? total
            : data.categories.length;
      for (const note of document.querySelectorAll("[data-availability]"))
        note.textContent = data.availability;
      if (!directory) return;
      let category =
        new URLSearchParams(location.search).get("category") || "all";
      if (!data.categories.some((c) => c.id === category)) category = "all";
      const search = document.querySelector("#tool-search"),
        availability = document.querySelector("#availability-filter");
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
      function card(tool, group) {
        const item = create("li", "tool-card");
        item.dataset.tool = tool.id;
        item.dataset.status = tool.status;
        item.title = tool.description;
        const mark = create("span", "tool-operation-icon");
        mark.setAttribute("aria-hidden", "true");
        mark.innerHTML = tool.icon_svg ?? "";
        item.append(mark, create("h3", "", tool.name), create("p", "", tool.short ?? tool.description));
        if (tool.status !== "source") {
          const meta = create("span", "tool-meta");
          meta.append(create("span", `tool-badge status-${tool.status}`, data.statuses[tool.status]));
          item.append(meta);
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
              `${group.name} ${tool.name} ${tool.short ?? ""} ${tool.description}`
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
          heading.append(
            icon,
            name,
            create(
              "span",
              "group-tool-count",
              `${tools.length} ${tools.length === 1 ? "tool" : "tools"}`,
            ),
          );
          const list = create("ul", "tool-cards");
          list.append(...tools.map((tool) => card(tool, group)));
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
          `${count} ${count === 1 ? "tool" : "tools"}${availability.value === "all" ? " listed, including planned" : ""}${query ? ` matching “${search.value.trim()}”` : ""}`;
        document.querySelector("#empty-search").hidden = count > 0;
      }
      search.addEventListener("input", render);
      availability.addEventListener("change", render);
      document.querySelector("#clear-filters").addEventListener("click", () => {
        search.value = "";
        availability.value = "source";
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
