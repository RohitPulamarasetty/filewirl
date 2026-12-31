// Search and categories on the blog index. Without JavaScript every article is listed.
const cards = [...document.querySelectorAll("#posts > .post-card")];
const search = document.querySelector("#post-search");
const buttons = [...document.querySelectorAll("[data-post-tools] [data-category]")];
let category = "all";
const update = () => {
  const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
  let shown = 0;
  for (const card of cards) {
    const match = (category === "all" || card.dataset.category === category) && words.every((w) => card.dataset.text.includes(w));
    card.hidden = !match;
    shown += match;
  }
  for (const button of buttons) button.setAttribute("aria-pressed", String(button.dataset.category === category));
  document.querySelector("#posts").classList.toggle("is-filtered", shown < cards.length);
  document.querySelector("#no-posts").hidden = shown > 0;
  document.querySelector("#post-count").textContent = `${shown} ${shown === 1 ? "article" : "articles"}`;
};
const fromAddress = () => {
  const wanted = location.hash.slice(1);
  category = buttons.some((b) => b.dataset.category === wanted) ? wanted : "all";
  update();
};
document.querySelector("[data-post-tools]").hidden = false;
search.addEventListener("input", update);
for (const button of buttons)
  button.addEventListener("click", () => {
    category = button.dataset.category;
    history.replaceState(null, "", category === "all" ? location.pathname : `#${category}`);
    update();
  });
addEventListener("hashchange", fromAddress);
fromAddress();
