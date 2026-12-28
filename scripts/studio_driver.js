// Page side of studio_driver.py: finds controls the way a person sees them and
// works them with the events a pointer or keyboard makes.
(() => {
  if (window.__d) return true;
  const KINDS = "button, input, select, textarea, summary, a[href], [role=combobox], [role=switch], [role=slider], [role=tab], [role=option], [role=menuitem], [contenteditable=true], [tabindex='0'][role]";
  const text = (e) => (e?.innerText ?? "").replace(/\s+/g, " ").trim();
  const seen = (e) => {
    const r = e.getBoundingClientRect();
    if (r.width < 1 || r.height < 1 || e.closest("[inert], [hidden]")) return false;
    const s = getComputedStyle(e);
    return s.visibility !== "hidden" && s.display !== "none" && !(e.closest("details:not([open])") && !e.closest("summary"));
  };
  const name = (e) => {
    const by = e.getAttribute("aria-labelledby");
    if (e.getAttribute("aria-label")) return e.getAttribute("aria-label").trim();
    if (by) return by.split(/\s+/).map((id) => text(document.getElementById(id))).join(" ").trim();
    if (e.labels?.length) return text(e.labels[0]) || e.name;
    // The − and + beside a number take its name, so each is known apart from the others.
    const beside = e.tagName === "BUTTON" && e.closest(".stepper-box")?.querySelector("input");
    if (beside) return `${text(e)} ${name(beside)}`;
    return text(e) || e.title || e.placeholder || "";
  };
  const group = (e) => {
    const g = e.parentElement?.closest("[role=group], [role=radiogroup], [role=toolbar], [role=listbox], fieldset");
    if (!g) return "";
    return g.getAttribute("aria-label") || (g.getAttribute("aria-labelledby") ? name(g) : text([...g.children].find((c) => c.tagName === "LEGEND")));
  };
  const kind = (e) => {
    const role = e.getAttribute("role");
    if (e.tagName === "INPUT") return e.type === "checkbox" && role === "switch" ? "switch" : e.type;
    if (e.tagName === "SELECT") return "select";
    if (e.tagName === "TEXTAREA") return "textarea";
    if (e.tagName === "SUMMARY") return "summary";
    if (role) return role;
    return e.tagName === "A" ? "link" : e.hasAttribute("aria-pressed") ? "toggle" : "button";
  };
  const state = (e) => {
    if (e.type === "checkbox" || e.type === "radio") return e.checked;
    if (e.tagName === "SUMMARY") return e.parentElement.open;
    if ("value" in e && e.tagName !== "BUTTON") return e.value;
    for (const a of ["aria-checked", "aria-pressed", "aria-selected", "aria-expanded", "aria-valuenow"]) if (e.hasAttribute(a) && !(a === "aria-expanded" && kind(e) === "combobox")) return e.getAttribute(a);
    return kind(e) === "combobox" ? text(e) : null;
  };
  const AREAS = [["toast", ".toaster"], ["dialog", "dialog, [role=dialog]"], ["sidebar", ".rail"], ["topbar", ".topbar"], ["files", ".tw-tray"], ["action", ".tool-action-bar"], ["result", ".tw-result"],
    ["settings", ".tw-settings, .tw-panel, .pdf-settings"], ["preview", ".tw-stage, .tw-pane"], ["main", "main"]];
  const area = (e) => AREAS.find(([, selector]) => e.closest(selector))?.[0] ?? "shell";
  let nodes = [];
  const d = (window.__d = {
    list(where) {
      nodes = [...document.querySelectorAll(KINDS)].filter(seen);
      const found = nodes.map((e, i) => ({ i, area: area(e), kind: kind(e), name: name(e), group: group(e), state: state(e), off: !!e.disabled || e.getAttribute("aria-disabled") === "true", why: e.title || "", min: e.min || null, max: e.max || null, step: e.step || null }));
      return where ? found.filter((c) => where.includes(c.area)) : found;
    },
    /** Nothing is sliding or fading into place. Spinners never end, so they don't count. */
    still: () => !document.getAnimations().some((a) => a.playState === "running" && a.effect?.getComputedTiming().endTime !== Infinity),
    /** What sits on top at the control's middle: true when a click there reaches it. */
    reach(i) {
      const e = nodes[i];
      if (!e?.isConnected) return "gone";
      let target = (e.type === "checkbox" || e.type === "radio") && e.labels?.length ? e.labels[0] : e;
      target.scrollIntoView({ block: "center", inline: "center" });
      // Buttons that appear under the pointer appear for the keyboard too.
      // A window in the background has neither, so the group is shown the way hovering shows it.
      if (getComputedStyle(target).pointerEvents === "none") {
        e.focus({ preventScroll: true });
        const hidden = !document.hasFocus() && [target.parentElement, target.parentElement?.parentElement].find((p) => p && getComputedStyle(p).opacity === "0");
        if (hidden) hidden.style.cssText += "; pointer-events: auto; opacity: 1; transition: none";
      }
      const r = target.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
      const top = document.elementFromPoint(x, y);
      if (top && (target.contains(top) || top.contains(e) || e.contains(top) || (e.labels && [...e.labels].some((l) => l.contains(top))))) return true;
      return `covered by ${top ? top.tagName.toLowerCase() + "." + String(top.className?.baseVal ?? top.className).split(" ").slice(0, 2).join(".") : "nothing (outside the window)"} at ${Math.round(x)},${Math.round(y)}`;
    },
    /** Brings a control into view; says whether anything had to scroll. */
    moved(i) {
      const e = nodes[i], before = e.getBoundingClientRect().top;
      e.scrollIntoView({ block: "center", inline: "center" });
      return Math.abs(e.getBoundingClientRect().top - before) > 1;
    },
    click(i, options = {}) {
      const e = nodes[i];
      const reach = d.reach(i);
      if (reach !== true) return reach;
      const r = e.getBoundingClientRect();
      const at = { bubbles: true, cancelable: true, composed: true, view: window, button: 0, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2, pointerId: 1, isPrimary: true, pointerType: "mouse", ...options };
      e.dispatchEvent(new PointerEvent("pointerdown", { ...at, buttons: 1 }));
      e.dispatchEvent(new MouseEvent("mousedown", { ...at, buttons: 1, detail: 1 }));
      if (!e.disabled) e.focus?.({ preventScroll: true });
      e.dispatchEvent(new PointerEvent("pointerup", at));
      e.dispatchEvent(new MouseEvent("mouseup", { ...at, detail: 1 }));
      e.click();
      return true;
    },
    /** Draws on a surface with the pointer held down; points are shares of its width and height. */
    drag(selector, points) {
      const e = document.querySelector(selector);
      if (!e) return `nothing to draw on: ${selector}`;
      e.scrollIntoView({ block: "center" });
      const r = e.getBoundingClientRect();
      const send = (type, [x, y], buttons) => e.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, view: window, button: type === "pointermove" ? -1 : 0, buttons, clientX: r.x + x * r.width, clientY: r.y + y * r.height, pointerId: 1, isPrimary: true, pointerType: "mouse" }));
      // Only a real pointer can be captured, and this one is made here.
      const capture = e.setPointerCapture;
      e.setPointerCapture = () => {};
      send("pointerdown", points[0], 1);
      for (const point of points.slice(1)) send("pointermove", point, 1);
      send("pointerup", points.at(-1), 0);
      e.setPointerCapture = capture;
      return true;
    },
    set(i, value) {
      const e = nodes[i];
      const reach = d.reach(i);
      if (reach !== true) return reach;
      e.focus();
      const proto = e.tagName === "TEXTAREA" ? HTMLTextAreaElement : e.tagName === "SELECT" ? HTMLSelectElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(proto.prototype, "value").set.call(e, value);
      e.dispatchEvent(new InputEvent("input", { bubbles: true }));
      e.dispatchEvent(new Event("change", { bubbles: true }));
      e.blur();
      return true;
    },
    key(key, extra = {}) {
      const e = document.activeElement ?? document.body;
      const o = { key, bubbles: true, cancelable: true, composed: true, ...extra };
      const kept = e.dispatchEvent(new KeyboardEvent("keydown", o));
      e.dispatchEvent(new KeyboardEvent("keyup", o));
      return kept;
    },
    state: (i) => (nodes[i]?.isConnected ? state(nodes[i]) : null),
    options: (i) => [...(nodes[i]?.options ?? [])].map((o) => ({ value: o.value, text: o.text, off: o.disabled })),
    /** One look at a run: whether it is still going, and what the page says about it. */
    run: () => {
      const bar = document.querySelector(".tool-action-bar");
      const buttons = [...(bar?.querySelectorAll("button") ?? [])];
      const primary = bar?.querySelector("button.primary");
      return { busy: buttons.some((b) => /^(Cancel|Stop)/.test(text(b))) || !!bar?.querySelector(".ab-spin, .ab-progress"), problem: text(bar?.querySelector(".action-problem")), bar: text(bar?.querySelector(".ab-text")),
        primary: primary ? text(primary) : "", off: primary ? primary.disabled || primary.getAttribute("aria-disabled") === "true" : null, notes: [...document.querySelectorAll(".tw-note, .error, [role=alert]")].filter(seen).map(text) };
    },
    go: () => { const b = document.querySelector(".tool-action-bar button.primary"); if (!b || b.disabled) return false; b.click(); return true; },
    text: (selector) => [...document.querySelectorAll(selector)].filter(seen).map(text),
    toasts: () => [...document.querySelectorAll(".toaster .toast")].map((t) => ({ kind: t.className.replace("toast", "").trim(), text: text(t.querySelector(".toast-text")) })),
    /** Settles the page: resolves the running promise into a slot Python can read. */
    call(slot, command, args) {
      window.__slots ??= {};
      window.__slots[slot] = null;
      window.__TAURI_INTERNALS__.invoke(command, args ?? {}).then((v) => (window.__slots[slot] = { ok: v ?? null }), (e) => (window.__slots[slot] = { error: String(e?.message ?? e) }));
      return true;
    },
  });
  window.__errors = [];
  addEventListener("error", (e) => window.__errors.push(String(e.message)));
  addEventListener("unhandledrejection", (e) => window.__errors.push("unhandled: " + String(e.reason?.message ?? e.reason)));
  return true;
})();
