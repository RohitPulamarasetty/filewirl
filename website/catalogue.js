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
        let count = 0;
        directory.replaceChildren();
        filters
          .querySelectorAll("button")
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
          heading.append(name, create("p", "", group.summary));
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
