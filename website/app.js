const samples = {
  image: {
    filename: "photo.jpg",
    extension: "JPG",
    actions: [
      [
        "WebP",
        "Convert",
        "A format for the web.",
        "A new WebP image would be saved beside your original.",
      ],
      [
        "Compress",
        "Make it lighter",
        "Less weight. More room.",
        "Choose a quality or a maximum size in the desktop app.",
      ],
      [
        "Resize",
        "Find the right fit",
        "A better fit for the job.",
        "Set dimensions while keeping the image’s proportions.",
      ],
      [
        "PNG",
        "Convert",
        "A different kind of image.",
        "A new PNG image would leave the original untouched.",
      ],
      [
        "Metadata",
        "Privacy tools",
        "Keep the picture. Lose the extras.",
        "Review and remove supported metadata in the desktop app.",
      ],
      [
        "More tools",
        "Explore",
        "A little more possibility.",
        "Studio is planned for previews, editing and batch settings.",
      ],
    ],
  },
  pdf: {
    filename: "report.pdf",
    extension: "PDF",
    actions: [
      [
        "Split",
        "Pick your pages",
        "Just the pages you need.",
        "Choose page ranges and save them as new PDF documents.",
      ],
      [
        "Compress",
        "Reduce size",
        "A lighter report.",
        "Review compression options and compare the actual result.",
      ],
      [
        "Rotate",
        "Turn a page",
        "The right way around.",
        "Rotate selected pages, with a new document as the result.",
      ],
      [
        "Images",
        "Export pages",
        "Give each page a new format.",
        "Choose pages and image resolution in the desktop app.",
      ],
      [
        "Organize",
        "Put in order",
        "Everything in its place.",
        "Studio is planned for reordering and reviewing PDF pages.",
      ],
      [
        "More tools",
        "Explore",
        "There’s room for more.",
        "Merge and other PDF tools will appear as they are verified.",
      ],
    ],
  },
  video: {
    filename: "clip.mov",
    extension: "MOV",
    actions: [
      [
        "MP4",
        "Convert",
        "A new home for your clip.",
        "Choose a supported container and codec with the media engine.",
      ],
      [
        "Compress",
        "Make it lighter",
        "Ready for a smaller space.",
        "Review quality, resolution and bitrate in the desktop app.",
      ],
      [
        "Trim",
        "Keep the good bit",
        "Just the moment you wanted.",
        "Set the start and end in the planned media workspace.",
      ],
      [
        "Audio",
        "Extract a track",
        "Sometimes the sound is the story.",
        "Export a supported audio track as a separate file.",
      ],
      [
        "GIF",
        "A little loop",
        "A moment, on repeat.",
        "Choose a short range, size and frame rate for a GIF.",
      ],
      [
        "More tools",
        "Explore",
        "A little more control.",
        "Media tools will require an optional local processing engine.",
      ],
    ],
  },
};
const concept = document.querySelector(".concept");
const actions = document.querySelector("#wheel-actions");
const title = document.querySelector("#action-title");
const description = document.querySelector("#action-description");
const result = document.querySelector("#concept-result");
let sample = "image";
function resetSelection() {
  for (const button of actions.querySelectorAll("button"))
    button.setAttribute("aria-pressed", "false");
  title.textContent = "What would you like to do?";
  description.textContent =
    "Pick an action around the file. Wirl is designed to show tools that belong to your selection.";
  result.replaceChildren(
    Object.assign(document.createElement("span"), {
      className: "result-label",
      textContent: "TRY IT",
    }),
    Object.assign(document.createElement("span"), {
      textContent: "Choose an action on the wheel.",
    }),
  );
}
function selectSample(value) {
  if (!Object.hasOwn(samples, value)) return;
  sample = value;
  concept.dataset.file = value;
  document.querySelector("#sample-filename").textContent =
    samples[value].filename;
  document.querySelector("#sample-extension").textContent =
    samples[value].extension;
  for (const button of document.querySelectorAll("[data-sample]"))
    button.setAttribute(
      "aria-pressed",
      String(button.dataset.sample === value),
    );
  actions.replaceChildren();
  samples[value].actions.forEach(([label, caption, heading, detail], index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "wheel-action";
    button.style.setProperty("--enter-delay", `${index * 20}ms`);
    button.setAttribute("aria-pressed", "false");
    button.setAttribute(
      "aria-label",
      `${label}: ${caption}. Planned action concept.`,
    );
    const angle = ((-90 + index * 60) * Math.PI) / 180;
    button.style.left = `${50 + 36.5 * Math.cos(angle)}%`;
    button.style.top = `${50 + 36.5 * Math.sin(angle)}%`;
    button.append(
      Object.assign(document.createElement("strong"), { textContent: label }),
      Object.assign(document.createElement("span"), { textContent: caption }),
    );
    button.addEventListener("click", () => {
      for (const other of actions.querySelectorAll("button"))
        other.setAttribute("aria-pressed", String(other === button));
      title.textContent = heading;
      description.textContent = detail;
      result.replaceChildren(
        Object.assign(document.createElement("span"), {
          className: "result-label",
          textContent: "CONCEPT ONLY",
        }),
        Object.assign(document.createElement("span"), {
          textContent: `${samples[sample].filename} · ${label} selected`,
        }),
      );
    });
    button.addEventListener("keydown", (event) => {
      if (
        ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"].includes(event.key)
      ) {
        event.preventDefault();
        const step = ["ArrowRight", "ArrowDown"].includes(event.key) ? 1 : -1;
        actions.children[(index + step + 6) % 6].focus();
      }
    });
    actions.append(button);
  });
  resetSelection();
}
for (const button of document.querySelectorAll("[data-sample]"))
  button.addEventListener("click", () => selectSample(button.dataset.sample));
document
  .querySelector(".concept-reset")
  .addEventListener("click", resetSelection);
document.querySelector(".wheel-hub").addEventListener("click", resetSelection);
concept.addEventListener("keydown", (event) => {
  if (event.key === "Escape") resetSelection();
});
selectSample("image");
