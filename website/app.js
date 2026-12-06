// The Wirl preview. A prepared sample stands in for a file: it can be dragged
// onto the wheel, tapped, or driven from the keyboard, and "Play demo" shows
// the whole gesture. Nothing here opens, reads or uploads a visitor's files.
//
// State lives on #demo-scene:  data-state = ready | choosing | dragging |
// dropping | processing | done, and data-menu = closed | open. The page runs
// no timers or animation loops while the preview is off screen.
(() => {
  const scene = document.querySelector("#demo-scene");
  if (!scene) return;
  const wheel = document.querySelector("#wheel"),
    source = document.querySelector("#sample-file"),
    play = document.querySelector("#play-demo"),
    playLabel = play.querySelector("span"),
    cursor = document.querySelector("#demo-cursor"),
    caption = document.querySelector("#drag-caption");
  const actions = [...document.querySelectorAll(".wheel-action")],
    keys = actions.map((b) => b.dataset.action);
  const status = document.querySelector("#demo-status"),
    save = document.querySelector("#save-sample"),
    output = document.querySelector("#sample-output");
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const coarse = matchMedia("(pointer: coarse)");
  const verbs = {
    webp: "Converting to WebP…",
    jpeg: "Converting to JPEG…",
    resize: "Resizing…",
    rotate: "Rotating…",
    compress: "Compressing…",
    metadata: "Removing metadata…",
  };
  // The order the demo cycles through each time it plays.
  const showcase = ["webp", "compress", "jpeg", "metadata", "resize", "rotate"];
  let manifest,
    drag,
    preview,
    frame,
    animation,
    generation = 0,
    suppressUntil = 0,
    plays = 0,
    playing = false,
    hovering = false,
    touchOpened = false,
    onScreen = false,
    engaged = false,
    autoplayed = false;
  const size = (n) =>
    new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(n / 1000) + " KB";
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const point = (angle, r) => [
    250 + r * Math.sin((angle * Math.PI) / 180),
    250 - r * Math.cos((angle * Math.PI) / 180),
  ];
  const svg = (name) => document.createElementNS("http://www.w3.org/2000/svg", name);
  const sectors = document.querySelector("#wheel-sectors");
  for (let i = 0; i < 6; i++) {
    const [a, b, c, d] = [
      point(i * 60 - 28.4, 91),
      point(i * 60 - 28.4, 230),
      point(i * 60 + 28.4, 230),
      point(i * 60 + 28.4, 91),
    ];
    const p = svg("path");
    p.setAttribute("d", `M${a}L${b}A230 230 0 0 1 ${c}L${d}A91 91 0 0 0 ${a}Z`);
    p.classList.add("wheel-sector");
    sectors.append(p);
  }
  const paths = [...sectors.children],
    ticks = document.querySelector("#wheel-ticks");
  for (let i = 0; i < 60; i++) {
    const p = svg("path");
    p.setAttribute("d", `M${point(i * 6, 238)}L${point(i * 6, i % 5 === 0 ? 244 : 241)}`);
    p.classList.add("wheel-tick");
    ticks.append(p);
  }

  const isOpen = () => scene.dataset.menu === "open";
  function syncMenu() {
    const open =
      motion.matches || scene.dataset.state !== "ready" || hovering || wheel.matches(":focus-within");
    scene.dataset.menu = open ? "open" : "closed";
  }
  function setState(state) {
    scene.dataset.state = state;
    syncMenu();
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
      Math.floor(((((Math.atan2(dx, -dy) * 180) / Math.PI + 360) % 360) + 30) / 60) % 6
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
  function hideCursor() {
    cursor.classList.remove("pressed");
    cursor.style.opacity = "0";
  }
  function stop() {
    generation++;
    playing = false;
    play.disabled = !manifest;
    playLabel.textContent = plays ? "Replay demo" : "Play demo";
    clearPreview();
    hideCursor();
    const old = drag;
    drag = null;
    if (old && source.hasPointerCapture(old.id)) source.releasePointerCapture(old.id);
    wheel.classList.remove("drag-over");
  }
  function reset(focus = false) {
    stop();
    highlight(-1);
    setState("ready");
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
      ? coarse.matches
        ? "Tap the file, then choose an action. Or drag it onto the wheel."
        : "Drag the sample onto the wheel, or click it to choose an action."
      : "Loading the prepared sample…";
    if (focus) source.focus({ preventScroll: true });
  }
  function finishPick(index, result) {
    setState("done");
    document.querySelector("#output-name").textContent = result.filename;
    document.querySelector("#output-type").textContent = result.format.toUpperCase();
    document.querySelector("#output-size").textContent =
      `${result.width} × ${result.height} · ${size(result.bytes)}`;
    save.href = result.path;
    save.download = result.filename;
    save.hidden = false;
    const thumbnail = document.querySelector("#output-thumbnail");
    thumbnail.src = result.path;
    thumbnail.hidden = false;
    status.textContent = `${result.title} ${result.detail}`;
    if (!motion.matches)
      output.animate(
        [
          { opacity: 0, translate: "0 12px", scale: ".96" },
          { opacity: 1, translate: "0 0", scale: "1" },
        ],
        { duration: 420, easing: "cubic-bezier(.2,.8,.2,1)" },
      );
  }
  async function pick(index) {
    if (!manifest || index < 0) return;
    stop();
    highlight(-1);
    const ticket = generation;
    const result = manifest.actions[keys[index]];
    actions.forEach((b, i) => {
      b.classList.toggle("chosen", i === index);
      b.setAttribute("aria-pressed", String(i === index));
    });
    paths.forEach((p, i) => p.classList.toggle("chosen", i === index));
    if (motion.matches) return finishPick(index, result);
    setState("processing");
    scene.style.setProperty("--progress", "650ms");
    status.textContent = verbs[keys[index]];
    await sleep(700);
    if (ticket === generation) finishPick(index, result);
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
  function track() {
    frame = null;
    if (!drag?.moved || !preview) return;
    preview.style.transform = `translate3d(${drag.x - drag.offsetX}px,${drag.y - drag.offsetY}px,0)`;
    drag.index = sectorAt(drag.x, drag.y);
    highlight(drag.index);
    const r = wheel.getBoundingClientRect();
    wheel.classList.toggle(
      "drag-over",
      Math.hypot(drag.x - r.left - r.width / 2, drag.y - r.top - r.height / 2) < r.width / 2,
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
      setState("dropping");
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
          { duration: 180, easing: "cubic-bezier(.4,0,.2,1)", fill: "forwards" },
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
            { transform: `translate3d(${r.left}px,${r.top}px,0)`, opacity: 0.4, scale: "1" },
          ],
          { duration: 190, easing: "cubic-bezier(.2,.8,.2,1)", fill: "forwards" },
        );
        try {
          await animation.finished;
        } catch {
          return;
        }
      }
      if (ticket === generation) {
        clearPreview();
        setState("ready");
        status.textContent = "No action selected. Drag again, or tap an action.";
      }
    }
  }

  // ── Pointer, touch and keyboard ──
  const noteUse = () => (engaged = true);
  source.draggable = false;
  source.querySelectorAll("img").forEach((i) => (i.draggable = false));
  source.addEventListener("dragstart", (e) => e.preventDefault());
  source.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.isPrimary === false || !manifest) return;
    e.preventDefault();
    noteUse();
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
    if (!drag.moved && Math.hypot(drag.x - drag.startX, drag.y - drag.startY) > 6) {
      drag.moved = true;
      makePreview(drag.rect);
      setState("dragging");
      status.textContent = "Drop the file on an action.";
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
    setState("choosing");
    status.textContent = "Choose an action. Use Tab or the arrow keys and Enter, or tap an action.";
    if (e.detail === 0) actions[0].focus({ preventScroll: true });
  });
  actions.forEach((b, index) => {
    let touchStart,
      touchSelectedAt = -Infinity;
    b.setAttribute("aria-pressed", "false");
    // A browser can suppress the compatibility click immediately after a drag.
    // Handle a stationary touch release directly; keep click for mouse/keyboard.
    b.addEventListener("pointerdown", (e) => {
      noteUse();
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
      if (e.clientX < rect.left || e.clientX > rect.right || e.clientY < rect.top || e.clientY > rect.bottom)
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
  // The menu rests closed. A mouse opens it by hovering; a first touch opens it
  // without choosing anything; the keyboard opens it with focus.
  wheel.addEventListener("pointerenter", (e) => {
    if (e.pointerType !== "mouse") return;
    hovering = true;
    syncMenu();
  });
  wheel.addEventListener("pointerleave", (e) => {
    if (e.pointerType === "mouse") hovering = false;
    if (!drag) highlight(-1);
    syncMenu();
  });
  wheel.addEventListener("pointerdown", (e) => {
    noteUse();
    if (e.pointerType !== "mouse" && !isOpen()) {
      touchOpened = true;
      hovering = true;
      syncMenu();
    }
  });
  document.addEventListener("pointerdown", (e) => {
    if (hovering && !wheel.contains(e.target) && !source.contains(e.target)) {
      hovering = false;
      syncMenu();
    }
  });
  wheel.addEventListener("focusin", syncMenu);
  wheel.addEventListener("focusout", () => queueMicrotask(syncMenu));
  wheel.addEventListener("pointermove", (e) => {
    if (!drag && !playing && isOpen()) highlight(sectorAt(e.clientX, e.clientY));
  });
  wheel.addEventListener("click", (e) => {
    if (touchOpened) {
      touchOpened = false;
      return;
    }
    if (!e.target.closest("button") && isOpen()) pick(sectorAt(e.clientX, e.clientY));
  });
  document.querySelector("#reset-demo").addEventListener("click", () => reset());
  document.querySelector("#wirl").addEventListener("keydown", (e) => {
    noteUse();
    if (e.key === "Escape") {
      e.preventDefault();
      hovering = false;
      reset(true);
    }
  });

  // ── Play demo: the whole gesture, driven by the same code paths ──
  const ease = (k) => (k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2);
  function tween(from, to, ms, ticket, update) {
    return new Promise((resolve) => {
      const start = performance.now();
      const step = (now) => {
        if (ticket !== generation) return resolve(false);
        const k = Math.min(1, (now - start) / ms);
        update(from.map((v, i) => v + (to[i] - v) * ease(k)), k);
        if (k < 1) requestAnimationFrame(step);
        else resolve(true);
      };
      requestAnimationFrame(step);
    });
  }
  const centre = (r) => [r.left + r.width / 2, r.top + r.height / 2];
  async function playDemo() {
    reset();
    if (!manifest) return;
    plays++;
    const index = keys.indexOf(showcase[(plays - 1) % showcase.length]);
    if (motion.matches) {
      pick(index);
      return;
    }
    playing = true;
    play.disabled = true;
    playLabel.textContent = "Playing…";
    const ticket = generation;
    const place = (x, y) => {
      const s = scene.getBoundingClientRect();
      cursor.style.transform = `translate3d(${x - s.left - 4}px,${y - s.top - 3}px,0)`;
    };
    const fileRect = source.getBoundingClientRect();
    const [fx, fy] = centre(fileRect);
    status.textContent = "Select a file…";
    place(fx + 90, fy + 70);
    cursor.style.opacity = "1";
    if (!(await tween([fx + 90, fy + 70], [fx, fy], 520, ticket, (p) => place(...p)))) return;
    cursor.classList.add("pressed");
    await sleep(160);
    if (ticket !== generation) return;
    makePreview(fileRect);
    setState("dragging");
    status.textContent = "Drag it to the action you need.";
    const move = (p) => {
      preview.style.transform = `translate3d(${p[0] - fileRect.width / 2}px,${p[1] - fileRect.height / 2}px,0)`;
      place(...p);
    };
    const hub = centre(wheel.getBoundingClientRect());
    if (!(await tween([fx, fy], hub, 640, ticket, move))) return;
    const target = centre(actions[index].getBoundingClientRect());
    let lit = false;
    const reached = await tween(hub, target, 560, ticket, (p, k) => {
      move(p);
      if (k > 0.55 && !lit) {
        lit = true;
        highlight(index);
      }
    });
    if (!reached) return;
    await sleep(240);
    if (ticket !== generation) return;
    cursor.classList.remove("pressed");
    animation = preview.animate(
      [
        { transform: preview.style.transform, opacity: 1 },
        {
          transform: preview.style.transform,
          opacity: 0,
          scale: ".6",
        },
      ],
      { duration: 200, easing: "cubic-bezier(.4,0,.2,1)", fill: "forwards" },
    );
    try {
      await animation.finished;
    } catch {
      return;
    }
    if (ticket !== generation) return;
    clearPreview();
    cursor.style.opacity = "0";
    await pick(index);
    plays = Math.max(plays, 1);
    playing = false;
    play.disabled = !manifest;
    playLabel.textContent = "Replay demo";
  }
  play.addEventListener("click", () => {
    engaged = true;
    playDemo();
  });

  // ── Stay idle off screen; play once when first seen ──
  const maybeAutoplay = () => {
    if (autoplayed || engaged || !manifest || !onScreen || motion.matches) return;
    autoplayed = true;
    playDemo();
  };
  if ("IntersectionObserver" in window)
    new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          onScreen = entry.intersectionRatio >= 0.6;
          scene.classList.toggle("demo-live", entry.isIntersecting);
          if (!entry.isIntersecting && (playing || drag)) reset();
          if (onScreen) setTimeout(maybeAutoplay, 500);
        }
      },
      { threshold: [0, 0.6] },
    ).observe(document.querySelector(".demo-window"));

  // ── Load the prepared sample ──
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
      source.setAttribute(
        "aria-label",
        `PNG ${data.source.filename}, ${size(data.source.bytes)} · sample. Drag the complete sample onto an action, or press Enter to choose.`,
      );
      source.querySelector("strong").textContent = data.source.filename;
      document.querySelector("#source-size").textContent = `${size(data.source.bytes)} · sample`;
      source.disabled = false;
      actions.forEach((button) => (button.disabled = false));
      play.disabled = false;
      caption.textContent = coarse.matches ? "Drag or tap" : "Drag to the wheel";
      reset();
      setTimeout(maybeAutoplay, 500);
    })
    .catch(() => {
      status.textContent = "The prepared sample could not load. Reload to try again.";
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
