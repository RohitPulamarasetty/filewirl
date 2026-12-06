// Features page: search and category filters over the tools that work today.
// The directory and chips are rendered into the page by
// scripts/sync-website-tools.py (so they are crawlable and appear instantly);
// this script only filters them, using features.json for search text.
(() => {
  const directory = document.querySelector("#tool-directory");
  if (!directory) return;
  const search = document.querySelector("#tool-search");
  const chips = [...document.querySelectorAll(".format-choice")];
  const heading = document.querySelector("#directory-heading");
  const count = document.querySelector("#tool-count");
  const empty = document.querySelector("#empty-search");
  const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  const sections = [...directory.querySelectorAll(".tool-group")];
  const names = new Map(
    chips.map((chip) => [chip.dataset.category, chip.firstChild.nextSibling?.textContent ?? ""]),
  );
  let category = new URLSearchParams(location.search).get("category") || "all";
  if (!chips.some((chip) => chip.dataset.category === category)) category = "all";
  const tally = (n) => `${n} ${n === 1 ? "tool" : "tools"}`;
  // Search text comes from the rendered cards plus the full description.
  const haystack = new Map(
    [...directory.querySelectorAll(".tool-card")].map((card) => [
      card,
      `${card.closest(".tool-group").querySelector("h2").textContent} ${card.textContent} ${card.title}`.toLocaleLowerCase(),
    ]),
  );

  function render(animate = true) {
    const query = search.value.trim().toLocaleLowerCase();
    let total = 0;
    for (const section of sections) {
      const show = category === "all" || section.dataset.category === category;
      let visible = 0;
      for (const card of section.querySelectorAll(".tool-card")) {
        const match = show && haystack.get(card).includes(query);
        card.hidden = !match;
        if (match) visible++;
      }
      total += visible;
      section.querySelector(".group-tool-count").textContent = tally(visible);
      const wasHidden = section.hidden;
      section.hidden = visible === 0;
      if (animate && wasHidden && !section.hidden && !reduced())
        section.animate(
          [{ opacity: 0, translate: "0 8px" }, { opacity: 1, translate: "0 0" }],
          { duration: 240, easing: "cubic-bezier(.2,.8,.2,1)" },
        );
    }
    chips.forEach((chip) =>
      chip.setAttribute("aria-pressed", String(chip.dataset.category === category)),
    );
    heading.textContent = query ? "Search results" : names.get(category) || "All tools";
    count.textContent = `${tally(total)}${query ? ` matching “${search.value.trim()}”` : ""}`;
    empty.hidden = total > 0;
  }

  chips.forEach((chip) =>
    chip.addEventListener("click", () => {
      category = chip.dataset.category;
      history.replaceState(null, "", category === "all" ? "features.html" : `features.html?category=${category}`);
      render();
    }),
  );
  search.addEventListener("input", () => render());
  document.querySelector("#clear-filters").addEventListener("click", () => {
    search.value = "";
    category = "all";
    history.replaceState(null, "", "features.html");
    render();
    search.focus();
  });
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
  render(false);
})();
