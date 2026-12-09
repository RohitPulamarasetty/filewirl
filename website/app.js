(() => {
  const scene = document.querySelector("#demo-scene");
  if (!scene) return;
  const wheel = document.querySelector("#wheel"),
    source = document.querySelector("#sample-file"),
    play = document.querySelector("#play-demo");
  const actions = [...document.querySelectorAll(".wheel-action")],
    keys = actions.map((b) => b.dataset.action);
  const status = document.querySelector("#demo-status"),
    save = document.querySelector("#save-sample"),
    output = document.querySelector("#sample-output");
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  let manifest,
    drag,
    preview,
    frame,
    animation,
    generation = 0,
    suppressUntil = 0,
    playing = false;
  const size = (n) =>
    new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(
      n / 1000,
    ) + " KB";
  const point = (angle, r) => [
    250 + r * Math.sin((angle * Math.PI) / 180),
    250 - r * Math.cos((angle * Math.PI) / 180),
  ];
  const sectors = document.querySelector("#wheel-sectors");
  for (let i = 0; i < 6; i++) {
    const [a, b, c, d] = [
      point(i * 60 - 28.4, 91),
      point(i * 60 - 28.4, 230),
      point(i * 60 + 28.4, 230),
      point(i * 60 + 28.4, 91),
    ];
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    p.setAttribute("d", `M${a}L${b}A230 230 0 0 1 ${c}L${d}A91 91 0 0 0 ${a}Z`);
    p.classList.add("wheel-sector");
    sectors.append(p);
  }
  const paths = [...sectors.children],
    ticks = document.querySelector("#wheel-ticks");
  for (let i = 0; i < 60; i++) {
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    p.setAttribute(
      "d",
      `M${point(i * 6, 238)}L${point(i * 6, i % 5 === 0 ? 244 : 241)}`,
    );
    p.classList.add("wheel-tick");
    ticks.append(p);
  }
  function highlight(index) {
    actions.forEach((b, i) => b.classList.toggle("active", i === index));
    paths.forEach((p, i) => p.classList.toggle("active", i === index));
  }
  function sectorAt(x, y) {
    const r = wheel.getBoundingClientRect(),
      dx = ((x - r.left - r.width / 2) * 500) / r.width,
      dy = ((y - r.top - r.height / 2) * 500) / r.height;
    if (Math.hypot(dx, dy) < 91 || Math.hypot(dx, dy) > 232) return -1;
    return (
      Math.floor(
        ((((Math.atan2(dx, -dy) * 180) / Math.PI + 360) % 360) + 30) / 60,
      ) % 6
    );
  }
  function clearPreview() {
    document.documentElement.classList.remove("file-dragging");
    cancelAnimationFrame(frame);
    frame = null;
    animation?.cancel();
    animation = null;
    preview?.remove();
    preview = null;
    source.classList.remove("drag-origin");
    source.removeAttribute("aria-disabled");
  }
  function stop() {
    generation++;
    playing = false;
    play.disabled = !manifest;
    clearPreview();
    const old = drag;
    drag = null;
    if (old && source.hasPointerCapture(old.id))
      source.releasePointerCapture(old.id);
    scene.classList.remove("is-playing");
    wheel.classList.remove("drag-over");
  }
  function reset(focus = false) {
    stop();
    highlight(-1);
    scene.dataset.state = "ready";
    for (const b of actions) {
      b.classList.remove("chosen");
      b.setAttribute("aria-pressed", "false");
    }
    paths.forEach((p) => p.classList.remove("chosen"));
    document.querySelector("#output-name").textContent = "A new copy.";
    document.querySelector("#output-type").textContent = "COPY";
    document.querySelector("#output-size").textContent = "Original untouched.";
    save.hidden = true;
    document.querySelector("#output-thumbnail").hidden = true;
    status.textContent = manifest
      ? "Drag the sample onto an action, or choose an action with a tap or click."
      : "Loading the prepared sample…";
    if (focus) source.focus({ preventScroll: true });
  }
  function pick(index) {
    if (!manifest || index < 0) return;
    // The last position never makes a file: in the app it opens Studio.
    if (keys[index] === "more") {
      reset();
      actions[index].classList.add("chosen");
      paths[index].classList.add("chosen");
      status.textContent =
        "In the app, More tools opens Filewirl Studio with your files already loaded, so you never choose them again.";
      scene.dataset.state = "ready";
      document.querySelector("#output-name").textContent = "Opens in Studio";
      document.querySelector("#output-type").textContent = "STUDIO";
      document.querySelector("#output-size").textContent =
        "Same files, same order.";
      return;
    }
    stop();
    highlight(-1);
    const result = manifest.actions[keys[index]];
    scene.dataset.state = "done";
    actions.forEach((b, i) => {
      b.classList.toggle("chosen", i === index);
      b.setAttribute("aria-pressed", String(i === index));
    });
    paths.forEach((p, i) => p.classList.toggle("chosen", i === index));
    document.querySelector("#output-name").textContent = result.filename;
    document.querySelector("#output-type").textContent =
      result.format.toUpperCase();
    document.querySelector("#output-size").textContent =
      `${result.pages ? `${result.pages} page` : `${result.width} × ${result.height}`} · ${size(result.bytes)}`;
    save.href = result.path;
    save.download = result.filename;
    save.hidden = false;
    // The file icon shows the result itself: the image, or the PDF's page.
    const thumb = document.querySelector("#output-thumbnail");
    const wanted = result.preview || result.path;
    thumb.classList.toggle("is-page", !!result.pages);
    if (thumb.dataset.src !== wanted || thumb.hidden) {
      thumb.hidden = true;
      thumb.dataset.src = wanted;
      const next = new Image();
      next.src = wanted;
      // Shown once decoded, and only if this is still the result on screen.
      next
        .decode()
        .catch(() => {})
        .then(() => {
          if (thumb.dataset.src !== wanted) return;
          thumb.src = wanted;
          thumb.hidden = false;
        });
    }
    status.textContent = `${result.title} ${result.detail}`;
    if (!motion.matches)
      output.animate(
        [
          { opacity: 0, translate: "0 12px", scale: ".97" },
          { opacity: 1, translate: "0 0", scale: "1" },
        ],
        { duration: 340, easing: "cubic-bezier(.2,.8,.2,1)" },
      );
  }
  function makePreview(rect) {
    document.documentElement.classList.add("file-dragging");
    preview = source.cloneNode(true);
    preview.removeAttribute("id");
    preview.removeAttribute("aria-label");
    preview.setAttribute("aria-hidden", "true");
    preview.tabIndex = -1;
    preview.disabled = true;
    preview.classList.remove("drag-origin");
    preview.classList.add("drag-preview");
    preview.querySelectorAll("[id]").forEach((e) => e.removeAttribute("id"));
    Object.assign(preview.style, {
      width: `${rect.width}px`,
      height: `${rect.height}px`,
      left: "0",
      top: "0",
      transform: `translate3d(${rect.left}px,${rect.top}px,0)`,
    });
    document.body.append(preview);
    source.classList.add("drag-origin");
    source.setAttribute("aria-disabled", "true");
    if (!motion.matches)
      preview.animate([{ scale: "1" }, { scale: "1.045" }], {
        duration: 170,
        easing: "cubic-bezier(.2,.8,.2,1)",
        fill: "forwards",
      });
  }
  // The flying file reads live positions every frame, so scrolling while it
  // travels cannot leave it behind in the viewport.
  function fly(file, from, to, ms) {
    let stopped = false;
    const finished = new Promise((resolve, reject) => {
      const t0 = performance.now();
      const ease = (t) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);
      const step = (now) => {
        if (stopped) return reject(new Error("cancelled"));
        const t = Math.min(1, (now - t0) / ms),
          e = ease(t),
          a = from.getBoundingClientRect(),
          b = to.getBoundingClientRect(),
          x = b.left + b.width / 2 - a.width / 2,
          y = b.top + b.height / 2 - a.height / 2;
        file.style.transform = `translate3d(${a.left + (x - a.left) * e}px,${a.top + (y - a.top) * e}px,0)`;
        if (t < 1) requestAnimationFrame(step);
        else resolve();
      };
      requestAnimationFrame(step);
    });
    finished.catch(() => {});
    return { finished, cancel: () => (stopped = true) };
  }
  window.addEventListener(
    "scroll",
    () => {
      if (drag?.moved && !frame) frame = requestAnimationFrame(track);
    },
    { passive: true },
  );
  function track() {
    frame = null;
    if (!drag?.moved || !preview) return;
    preview.style.transform = `translate3d(${drag.x - drag.offsetX}px,${drag.y - drag.offsetY}px,0)`;
    drag.index = sectorAt(drag.x, drag.y);
    highlight(drag.index);
    const r = wheel.getBoundingClientRect();
    wheel.classList.toggle(
      "drag-over",
      Math.hypot(drag.x - r.left - r.width / 2, drag.y - r.top - r.height / 2) <
        r.width / 2,
    );
  }
  async function finish(event, cancelled = false) {
    if (!drag || event.pointerId !== drag.id) return;
    track();
    const old = drag;
    drag = null;
    if (source.hasPointerCapture(old.id)) source.releasePointerCapture(old.id);
    if (!old.moved) {
      clearPreview();
      return;
    }
    suppressUntil = performance.now() + 500;
    highlight(-1);
    wheel.classList.remove("drag-over");
    const ticket = generation;
    if (!cancelled && old.index >= 0) {
      scene.dataset.state = "dropping";
      const target = actions[old.index].getBoundingClientRect();
      if (preview && !motion.matches) {
        const rect = preview.getBoundingClientRect();
        animation = preview.animate(
          [
            { transform: preview.style.transform, opacity: 1 },
            {
              transform: `translate3d(${target.left + target.width / 2 - rect.width / 2}px,${target.top + target.height / 2 - rect.height / 2}px,0)`,
              opacity: 0,
              scale: ".7",
            },
          ],
          {
            duration: 180,
            easing: "cubic-bezier(.4,0,.2,1)",
            fill: "forwards",
          },
        );
        try {
          await animation.finished;
        } catch {
          return;
        }
      }
      if (ticket === generation) pick(old.index);
    } else {
      if (preview && !motion.matches) {
        const r = source.getBoundingClientRect();
        animation = preview.animate(
          [
            { transform: preview.style.transform, opacity: 1 },
            {
              transform: `translate3d(${r.left}px,${r.top}px,0)`,
              opacity: 0.4,
              scale: "1",
            },
          ],
          {
            duration: 190,
            easing: "cubic-bezier(.2,.8,.2,1)",
            fill: "forwards",
          },
        );
        try {
          await animation.finished;
        } catch {
          return;
        }
      }
      if (ticket === generation) {
        clearPreview();
        scene.dataset.state = "ready";
        status.textContent =
          "No action selected. Drag again, or tap an action.";
      }
    }
  }
  source.draggable = false;
  source.querySelectorAll("img").forEach((i) => (i.draggable = false));
  source.addEventListener("dragstart", (e) => e.preventDefault());
  source.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.isPrimary === false || !manifest) return;
    e.preventDefault();
    suppressUntil = 0;
    reset();
    source.focus({ preventScroll: true });
    const r = source.getBoundingClientRect();
    drag = {
      id: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX,
      y: e.clientY,
      offsetX: e.clientX - r.left,
      offsetY: e.clientY - r.top,
      rect: r,
      moved: false,
      index: -1,
    };
    source.setPointerCapture(e.pointerId);
  });
  source.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (
      !drag.moved &&
      Math.hypot(drag.x - drag.startX, drag.y - drag.startY) > 6
    ) {
      drag.moved = true;
      makePreview(drag.rect);
      scene.dataset.state = "dragging";
      status.textContent = "Drop the complete file on an action.";
    }
    if (drag.moved && !frame) frame = requestAnimationFrame(track);
  });
  source.addEventListener("pointerup", (e) => void finish(e));
  source.addEventListener("pointercancel", (e) => void finish(e, true));
  source.addEventListener("lostpointercapture", (e) => {
    if (drag) void finish(e, true);
  });
  source.addEventListener("click", (e) => {
    if (drag?.moved) return;
    if (e.detail > 0 && performance.now() < suppressUntil) return;
    if (!manifest) return;
    reset();
    scene.dataset.state = "choosing";
    status.textContent =
      "Choose an action. Use Tab or arrow keys and Enter, or tap an action.";
    actions[0].focus({ preventScroll: true });
  });
  actions.forEach((b, index) => {
    let touchStart,
      touchSelectedAt = -Infinity;
    b.setAttribute("aria-pressed", "false");
    // A browser can suppress the compatibility click immediately after a drag.
    // Handle a stationary touch release directly; keep click for mouse/keyboard.
    b.addEventListener("pointerdown", (e) => {
      if (e.pointerType === "touch" && e.isPrimary)
        touchStart = { id: e.pointerId, x: e.clientX, y: e.clientY };
    });
    b.addEventListener("pointermove", (e) => {
      if (
        touchStart?.id === e.pointerId &&
        Math.hypot(e.clientX - touchStart.x, e.clientY - touchStart.y) > 8
      )
        touchStart = null;
    });
    b.addEventListener("pointercancel", () => {
      touchStart = null;
    });
    b.addEventListener("pointerup", (e) => {
      const start = touchStart;
      touchStart = null;
      if (
        !start ||
        start.id !== e.pointerId ||
        Math.hypot(e.clientX - start.x, e.clientY - start.y) > 8
      )
        return;
      const rect = b.getBoundingClientRect();
      if (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      )
        return;
      touchSelectedAt = performance.now();
      pick(index);
    });
    b.addEventListener("click", (e) => {
      if (e.detail > 0 && performance.now() - touchSelectedAt < 500) return;
      pick(index);
    });
    b.addEventListener("focus", () => highlight(index));
    b.addEventListener("blur", () => highlight(-1));
    b.addEventListener("keydown", (e) => {
      let next;
      if (["ArrowRight", "ArrowDown"].includes(e.key)) next = (index + 1) % 6;
      if (["ArrowLeft", "ArrowUp"].includes(e.key)) next = (index + 5) % 6;
      if (e.key === "Home") next = 0;
      if (e.key === "End") next = 5;
      if (next !== undefined) {
        e.preventDefault();
        actions[next].focus({ preventScroll: true });
      }
    });
  });
  wheel.addEventListener("pointermove", (e) => {
    if (!drag && !playing) highlight(sectorAt(e.clientX, e.clientY));
  });
  wheel.addEventListener("pointerleave", () => {
    if (!drag) highlight(-1);
  });
  wheel.addEventListener("click", (e) => {
    if (!e.target.closest("button")) pick(sectorAt(e.clientX, e.clientY));
  });
  document
    .querySelector("#reset-demo")
    .addEventListener("click", () => reset());
  document.querySelector("#wirl").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      reset(true);
    }
  });
  // Each run shows a different action from the last one.
  function nextDemo() {
    let last = -1;
    try {
      last = Number(localStorage.getItem("wirl-last-demo") ?? -1);
    } catch {}
    let next;
    do next = Math.floor(Math.random() * (actions.length - 1));
    while (next === last);
    try {
      localStorage.setItem("wirl-last-demo", String(next));
    } catch {}
    return next;
  }
  play.addEventListener("click", async () => {
    reset();
    if (!manifest) return;
    const demo = nextDemo();
    if (motion.matches) {
      pick(demo);
      return;
    }
    playing = true;
    play.disabled = true;
    const ticket = generation;
    scene.dataset.state = "dragging";
    makePreview(source.getBoundingClientRect());
    status.textContent = "Drag a file to the action you need.";
    animation = fly(preview, source, actions[demo], 780);
    try {
      await animation.finished;
    } catch {
      return;
    }
    if (ticket !== generation) return;
    highlight(demo);
    await new Promise((r) => setTimeout(r, 180));
    if (ticket === generation) pick(demo);
  });
  // Play the demonstration once, when the visitor reaches it. The button replays it.
  if ("IntersectionObserver" in window && !motion.matches && !navigator.webdriver) {
    const watch = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        watch.disconnect();
        let tries = 0;
        const start = () => {
          if (drag || playing || preview) return;
          if (!play.disabled) play.click();
          else if (++tries < 40) setTimeout(start, 150);
        };
        setTimeout(start, 500);
      },
      { threshold: 0.6 },
    );
    watch.observe(scene);
  }
  source.disabled = true;
  play.disabled = true;
  actions.forEach((button) => (button.disabled = true));
  status.textContent = "Loading the prepared sample…";
  fetch("samples/manifest.json")
    .then((r) => {
      if (!r.ok) throw Error();
      return r.json();
    })
    .then((data) => {
      manifest = data;
      // Fetch each result's picture once the demo is about to be reached, so none is
      // late when an action is chosen (and the first screen stays light).
      const near = new IntersectionObserver(
        (entries) => {
          if (!entries.some((e) => e.isIntersecting)) return;
          near.disconnect();
          Object.values(data.actions).forEach((a) => {
            const warm = new Image();
            warm.src = a.preview || a.path;
          });
        },
        { rootMargin: "700px 0px" },
      );
      near.observe(scene);
      source.setAttribute(
        "aria-label",
        `PNG ${data.source.filename}, ${size(data.source.bytes)} · sample. Drag the complete sample onto an action, or press Enter to choose.`,
      );
      source.querySelector("strong").textContent = data.source.filename;
      document.querySelector("#source-size").textContent =
        `${size(data.source.bytes)} · sample`;
      source.disabled = false;
      actions.forEach((button) => (button.disabled = false));
      play.disabled = false;
      reset();
    })
    .catch(() => {
      status.textContent =
        "The prepared sample could not load. Reload to try again.";
      source.disabled = true;
      play.disabled = true;
      actions.forEach((b) => (b.disabled = true));
    });
  for (const type of ["dragover", "drop"])
    document.addEventListener(type, (e) => {
      if (e.dataTransfer?.types.includes("Files")) {
        e.preventDefault();
        if (type === "drop")
          status.textContent =
            "This website only uses the prepared sample. Your own files are never opened or uploaded.";
      }
    });
  motion.addEventListener("change", () => {
    if (motion.matches && (playing || drag)) reset();
  });
  addEventListener("blur", () => {
    if (drag) reset();
  });
  addEventListener("resize", () => {
    if (drag || playing) reset();
  });
})();
