(() => {
  const directory = document.querySelector("#tool-directory");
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
      const total = data.categories.reduce((n, c) => n + c.tools.filter((t) => t.status === "source").length, 0);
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
      const search = document.querySelector("#tool-search");
      // The format chips are rendered into the page; they only need behaviour.
      document.querySelectorAll(".format-choice").forEach((button) =>
        button.addEventListener("click", () => {
          category = button.dataset.category;
          history.replaceState(
            null,
            "",
            category === "all"
              ? "/features"
              : `/features?category=${category}`,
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
      // The app's own search, fetched the first time someone looks for a tool.
      // Everything runs in the page; nothing typed here is sent anywhere.
      let engine, loading;
      function loadEngine() {
        loading ??= import("./search.js")
          .then((found) => {
            found.only(data.categories.flatMap((c) => c.tools.map((t) => t.id)));
            engine = found;
          })
          .catch(() => {}) // Plain text matching stays.
          .finally(() => { if (search.value.trim()) render(); });
      }
      search.addEventListener("focus", loadEngine);
      const everything = data.categories.flatMap((group) => group.tools.filter((t) => t.status === "source").map((tool) => ({ tool, group })));
      /** What the request means: tools in order, and why when there are none. */
      function find(query) {
        if (engine) {
          const found = engine.search(query);
          const byId = new Map(everything.map((e) => [e.tool.id, e]));
          return { ...found, tools: found.ids.map((id) => byId.get(id)).filter(Boolean), terms: engine.highlightTerms(query) };
        }
        const plain = query.toLocaleLowerCase();
        return { tools: everything.filter(({ tool, group }) => `${group.name} ${tool.name} ${tool.short ?? ""} ${tool.description}`.toLocaleLowerCase().includes(plain)), notes: {}, terms: [] };
      }
      const notice = create("p", "search-notice");
      notice.setAttribute("role", "status");
      notice.hidden = true;
      directory.before(notice);
      const browse = create("div", "search-suggestions");
      document.querySelector("#clear-filters").before(browse);
      const familyOf = { pdf: "pdfs", presentations: "documents" };
      function pick(id) {
        category = id;
        search.value = "";
        history.replaceState(null, "", id === "all" ? "/features" : `/features?category=${id}`);
        render();
        document.querySelector("#directory-heading").scrollIntoView({ block: "nearest" });
      }
      function heading(text, terms) {
        const el = create("h3");
        for (const part of terms.length ? engine.highlight(text, terms) : [{ text }]) el.append(part.hit ? create("mark", "", part.text) : part.text);
        return el;
      }
      function card(tool, group, terms = [], note = "") {
        const item = create("li", "tool-card has-guide");
        item.dataset.tool = tool.id;
        item.dataset.status = tool.status;
        item.title = tool.description;
        const mark = create("span", "tool-operation-icon");
        mark.setAttribute("aria-hidden", "true");
        mark.innerHTML = tool.icon_svg ?? "";
        const contents = [mark, heading(tool.name, terms), create("p", "", note || (tool.short ?? tool.description))];
        const link = create("a", "tool-card-link");
        link.href = `/${tool.guide ?? tool.page}`;
        link.append(...contents);
        item.append(link);
        if (tool.status !== "source") {
          const meta = create("span", "tool-meta");
          meta.append(create("span", `tool-badge status-${tool.status}`, data.statuses[tool.status]));
          item.append(meta);
        }
        return item;
      }
      function render() {
        const query = search.value.trim();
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
        notice.hidden = true;
        if (query) {
          const found = find(query);
          const inside = found.tools.filter(({ group }) => category === "all" || group.id === category);
          count = inside.length;
          if (count) {
            const list = create("ul", "tool-cards");
            list.append(...inside.map(({ tool, group }) => card(tool, group, found.terms, found.notes[tool.id])));
            directory.append(list);
          }
          const outside = !count && found.tools.length;
          notice.textContent = [found.notice, found.confidence === "low" && count ? "No exact match. These are the closest tools." : "", outside ? `Nothing in ${current.name}, but ${found.tools.length === 1 ? "another tool matches" : "other tools match"}.` : ""].filter(Boolean).join(" ");
          notice.hidden = !notice.textContent;
          const offers = outside ? [["all", "Search all tools"]] : count ? [] : [...new Set((found.suggestions ?? ["images", "pdf", "utilities"]).map((f) => familyOf[f] ?? f))].map((id) => [id, `Browse ${data.categories.find((c) => c.id === id)?.name ?? "all tools"}`]);
          browse.replaceChildren(...offers.map(([id, label]) => {
            const button = create("button", "button button-ghost", label);
            button.type = "button";
            button.addEventListener("click", () => {
              if (!outside) return pick(id);
              category = "all";
              render();
            });
            return button;
          }));
        } else for (const group of data.categories) {
          if (category !== "all" && group.id !== category) continue;
          const tools = group.tools.filter(
            (tool) => tool.status === "source",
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
        }
        document.querySelector("#tool-count").textContent =
          `${count} ${count === 1 ? "tool" : "tools"}${query ? ` matching “${query}”` : ""}`;
        document.querySelector("#empty-search").hidden = count > 0;
      }
      search.addEventListener("input", () => {
        loadEngine();
        render();
      });
      document.querySelector("#clear-filters").addEventListener("click", () => {
        search.value = "";
        category = "all";
        history.replaceState(null, "", "/features");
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
