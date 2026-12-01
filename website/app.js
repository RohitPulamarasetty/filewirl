const scene = document.querySelector("#demo-scene");
const wheel = document.querySelector("#wheel");
const source = document.querySelector("#sample-file");
const sectors = document.querySelector("#wheel-sectors");
const ticks = document.querySelector("#wheel-ticks");
const actions = [...document.querySelectorAll(".wheel-action")];
const outputName = document.querySelector("#output-name");
const outputType = document.querySelector("#output-type");
const outputSize = document.querySelector("#output-size");
const save = document.querySelector("#save-sample");
const status = document.querySelector("#demo-status");
const play = document.querySelector("#play-demo");
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
const keys = actions.map((button) => button.dataset.action);
let manifest;
let dragging;
let suppressClick = false;
let playing = false;
let animation;
let playGeneration = 0;
const size = (bytes) =>
  `${new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(bytes / 1000)} KB`;
const point = (angle, radius) => [
  250 + radius * Math.sin((angle * Math.PI) / 180),
  250 - radius * Math.cos((angle * Math.PI) / 180),
];
for (let index = 0; index < 6; index++) {
  const angle = index * 60;
  const [a, b, c, d] = [
    point(angle - 28.4, 91),
    point(angle - 28.4, 230),
    point(angle + 28.4, 230),
    point(angle + 28.4, 91),
  ];
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute(
    "d",
    `M${a}L${b}A230 230 0 0 1 ${c}L${d}A91 91 0 0 0 ${a}Z`,
  );
  path.setAttribute("class", "wheel-sector");
  path.dataset.index = index;
  sectors.append(path);
}
for (let index = 0; index < 60; index++) {
  const a = point(index * 6, 238),
    b = point(index * 6, index % 5 === 0 ? 244 : 241);
  const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
  line.setAttribute("d", `M${a}L${b}`);
  line.setAttribute("class", "wheel-tick");
  ticks.append(line);
}
const paths = [...sectors.children];
function highlight(index) {
  actions.forEach((button, i) =>
    button.classList.toggle("active", i === index),
  );
  paths.forEach((path, i) => path.classList.toggle("active", i === index));
}
function stopPlayback() {
  playGeneration++;
  animation?.cancel();
  animation = undefined;
  playing = false;
  source.style.transform = "";
  source.classList.remove("is-dragging");
  scene.classList.remove("is-playing");
  play.disabled = false;
}
function reset({ focus = false } = {}) {
  if (dragging && source.hasPointerCapture(dragging.id))
    source.releasePointerCapture(dragging.id);
  dragging = undefined;
  stopPlayback();
  highlight(-1);
  wheel.classList.remove("drag-over");
  actions.forEach((button) => {
    button.classList.remove("chosen");
    button.setAttribute("aria-pressed", "false");
  });
  paths.forEach((path) => path.classList.remove("chosen"));
  scene.dataset.state = "ready";
  outputName.textContent = "A new file.";
  outputType.textContent = "COPY";
  outputSize.textContent = "Original untouched.";
  save.hidden = true;
  status.textContent =
    "Choose an action on the wheel, or drag the sample onto it.";
  if (focus) source.focus({ preventScroll: true });
}
function pick(index, automatic = false) {
  if (index < 0 || !manifest) return;
  if (!automatic) stopPlayback();
  const result = manifest.actions[keys[index]];
  highlight(-1);
  scene.dataset.state = "done";
  actions.forEach((button, i) => {
    button.classList.toggle("chosen", i === index);
    button.setAttribute("aria-pressed", String(i === index));
  });
  paths.forEach((path, i) => path.classList.toggle("chosen", i === index));
  outputName.textContent = result.filename;
  outputType.textContent = result.format.toUpperCase();
  outputSize.textContent = `${result.width} × ${result.height} · ${size(result.bytes)}`;
  save.href = result.path;
  save.download = result.filename;
  save.hidden = false;
  status.textContent = `${result.title} ${result.detail}`;
  if (!reducedMotion.matches) {
    document.querySelector("#sample-output").animate(
      [
        { translate: "0 8px", opacity: 0 },
        { translate: "0 0", opacity: 1 },
      ],
      { duration: 350, easing: "cubic-bezier(.2,.8,.2,1)" },
    );
  }
}
function sectorAt(x, y) {
  const bounds = wheel.getBoundingClientRect();
  const dx = ((x - bounds.left - bounds.width / 2) * 500) / bounds.width;
  const dy = ((y - bounds.top - bounds.height / 2) * 500) / bounds.height;
  const radius = Math.hypot(dx, dy);
  if (radius < 91 || radius > 232) return -1;
  return (
    Math.floor(
      ((((Math.atan2(dx, -dy) * 180) / Math.PI + 360) % 360) + 30) / 60,
    ) % 6
  );
}
actions.forEach((button, index) => {
  button.setAttribute("aria-pressed", "false");
  button.addEventListener("click", () => pick(index));
  button.addEventListener("focus", () => highlight(index));
  button.addEventListener("blur", () => highlight(-1));
});
wheel.addEventListener("pointermove", (event) => {
  if (!dragging && !playing) highlight(sectorAt(event.clientX, event.clientY));
});
wheel.addEventListener("pointerleave", () => {
  if (!dragging) highlight(-1);
});
wheel.addEventListener("click", (event) => {
  if (!event.target.closest("button"))
    pick(sectorAt(event.clientX, event.clientY));
});
document.querySelector("#reset-demo").addEventListener("click", () => reset());
source.addEventListener("click", () => {
  if (suppressClick) {
    suppressClick = false;
    return;
  }
  stopPlayback();
  scene.dataset.state = "choosing";
  status.textContent =
    "Choose an action. Use Tab and Enter, or click the wheel.";
  actions[0].focus({ preventScroll: true });
});
source.addEventListener("pointerdown", (event) => {
  if (event.button !== 0) return;
  stopPlayback();
  dragging = {
    id: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    moved: false,
    index: -1,
  };
  source.setPointerCapture(event.pointerId);
});
source.addEventListener("pointermove", (event) => {
  if (!dragging || event.pointerId !== dragging.id) return;
  const x = event.clientX - dragging.x,
    y = event.clientY - dragging.y;
  if (Math.hypot(x, y) > 6) dragging.moved = true;
  if (!dragging.moved) return;
  source.classList.add("is-dragging");
  source.style.transform = `translate(${x}px,${y}px) scale(.92)`;
  dragging.index = sectorAt(event.clientX, event.clientY);
  highlight(dragging.index);
  const bounds = wheel.getBoundingClientRect();
  wheel.classList.toggle(
    "drag-over",
    Math.hypot(
      event.clientX - bounds.left - bounds.width / 2,
      event.clientY - bounds.top - bounds.height / 2,
    ) <
      bounds.width / 2,
  );
});
function endDrag(event, cancelled = false) {
  if (!dragging || dragging.id !== event.pointerId) return;
  const old = dragging;
  dragging = undefined;
  if (source.hasPointerCapture(event.pointerId))
    source.releasePointerCapture(event.pointerId);
  source.style.transform = "";
  source.classList.remove("is-dragging");
  wheel.classList.remove("drag-over");
  suppressClick = old.moved;
  if (!cancelled && old.moved && old.index >= 0) pick(old.index);
  else if (old.moved) {
    highlight(-1);
    status.textContent =
      "Drop the sample on an action, or click an action to try it.";
  }
}
source.addEventListener("pointerup", (event) => endDrag(event));
source.addEventListener("pointercancel", (event) => endDrag(event, true));
document.querySelector("#wirl").addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    reset({ focus: true });
  }
});
play.addEventListener("click", async () => {
  reset();
  if (!manifest) return;
  if (reducedMotion.matches) {
    pick(0);
    return;
  }
  playing = true;
  play.disabled = true;
  scene.classList.add("is-playing");
  const generation = playGeneration;
  const a = source.getBoundingClientRect(),
    b = actions[0].getBoundingClientRect();
  const x = b.left + b.width / 2 - a.left - a.width / 2,
    y = b.top + b.height / 2 - a.top - a.height / 2;
  source.classList.add("is-dragging");
  status.textContent = "Drag the sample to the action you need.";
  animation = source.animate(
    [
      { transform: "translate(0,0) rotate(0)" },
      { transform: `translate(${x}px,${y}px) rotate(-6deg) scale(.8)` },
    ],
    { duration: 820, easing: "cubic-bezier(.4,0,.2,1)", fill: "forwards" },
  );
  try {
    await animation.finished;
  } catch {
    return;
  }
  if (generation !== playGeneration) return;
  highlight(0);
  await new Promise((resolve) => setTimeout(resolve, 220));
  if (generation !== playGeneration) return;
  animation.cancel();
  source.classList.remove("is-dragging");
  scene.classList.remove("is-playing");
  playing = false;
  play.disabled = false;
  pick(0, true);
});
fetch("samples/manifest.json")
  .then((response) => {
    if (!response.ok) throw new Error("Sample manifest unavailable");
    return response.json();
  })
  .then((data) => {
    manifest = data;
    document.querySelector("#source-size").textContent =
      `${size(data.source.bytes)} · sample`;
  })
  .catch(() => {
    status.textContent =
      "The sample preview is unavailable. You can explore the source on GitHub.";
    actions.forEach((button) => (button.disabled = true));
    play.disabled = true;
    source.disabled = true;
  });
// This preview never reads dropped files. Prevent accidental browser navigation.
for (const type of ["dragover", "drop"])
  document.addEventListener(type, (event) => {
    if (event.dataTransfer?.types.includes("Files")) {
      event.preventDefault();
      if (type === "drop")
        status.textContent =
          "This preview uses a built-in sample. It does not open or upload your files.";
    }
  });
if ("IntersectionObserver" in window) {
  document.documentElement.classList.add("js");
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries)
        if (entry.isIntersecting) {
          entry.target.classList.add("in-view");
          observer.unobserve(entry.target);
        }
    },
    { threshold: 0.08 },
  );
  document
    .querySelectorAll(".reveal")
    .forEach((element) => observer.observe(element));
}

source.addEventListener("lostpointercapture", (event) => {
  if (dragging) endDrag(event, true);
});
reducedMotion.addEventListener("change", () => {
  if (reducedMotion.matches && playing) reset();
});
