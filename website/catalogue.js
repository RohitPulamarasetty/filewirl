// The features page lists every tool in its HTML. This only searches and filters it.
(() => {
  const search = document.querySelector("#tool-search");
  if (!search) return;
  const groups = [...document.querySelectorAll(".tool-group")];
  const choices = [...document.querySelectorAll(".format-choice")];
  const heading = document.querySelector("#directory-heading");
  const count = document.querySelector("#tool-count");
  const empty = document.querySelector("#empty-search");
  const asked = new URLSearchParams(location.search).get("category");
  let category = groups.some((group) => group.dataset.category === asked) ? asked : "all";

  function show() {
    const words = search.value.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    let total = 0;
    for (const group of groups) {
      let found = 0;
      for (const card of group.querySelectorAll(".tool-card")) {
        card.hidden = card.dataset.status !== "source" || !words.every((word) => card.dataset.words.includes(word));
        if (!card.hidden) found++;
      }
      group.hidden = !found || (category !== "all" && group.dataset.category !== category);
      if (!group.hidden) total += found;
    }
    for (const choice of choices) choice.setAttribute("aria-pressed", String(choice.dataset.category === category));
    const chosen = groups.find((group) => group.dataset.category === category);
    heading.textContent = words.length ? "Search results" : chosen ? chosen.querySelector("h2").textContent : "All tools";
    count.textContent = `${total} ${total === 1 ? "tool" : "tools"}${words.length ? ` matching “${search.value.trim()}”` : ""}`;
    empty.hidden = total > 0;
  }
  function choose(next) {
    category = next;
    history.replaceState(null, "", next === "all" ? "/features" : `/features?category=${next}`);
    show();
  }
  for (const choice of choices) choice.addEventListener("click", () => choose(choice.dataset.category));
  search.addEventListener("input", show);
  document.querySelector("#clear-filters").addEventListener("click", () => {
    search.value = "";
    choose("all");
    search.focus();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "/" || event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.target.closest("input, textarea, select, [contenteditable]")) return;
    event.preventDefault();
    search.focus();
    search.select();
  });
  show();
})();
