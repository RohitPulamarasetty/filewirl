// Makes the native doubles of the interface checks answer late, as a real engine
// does, and scrolling arrive late, as on a busy computer. A check that only passes with instant answers reads the screen too early;
// a screen that breaks has a fault of its own. scripts/run-ui-checks.sh loads this
// when FILEWIRL_ANSWER_DELAY (milliseconds) is set.
import { chromium, firefox, webkit } from "../website/node_modules/playwright/index.mjs";

const delay = Number(process.env.FILEWIRL_ANSWER_DELAY || 80);

function slowAnswers(delay) {
  const pause = () => new Promise((go) => setTimeout(go, delay / 2));
  const slow = (answer) => async (...args) => {
    await pause();
    try { return await answer(...args); } finally { await pause(); }
  };
  // Checks replace the whole double or only its invoke; either way the new one is slow too.
  const wrap = (native) => {
    let invoke = native.invoke && slow(native.invoke);
    Object.defineProperty(native, "invoke", { configurable: true, enumerable: true, get: () => invoke, set: (next) => { invoke = slow(next); } });
    return native;
  };
  addEventListener("scroll", (event) => {
    if (event.late) return;
    event.stopImmediatePropagation();
    const { target, bubbles } = event;
    setTimeout(() => target.dispatchEvent(Object.assign(new Event("scroll", { bubbles }), { late: true })), delay * 2);
  }, true);
  let native;
  Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, get: () => native, set: (next) => { native = next && wrap(next); } });
}

for (const engine of [chromium, firefox, webkit]) {
  const launch = engine.launch.bind(engine);
  engine.launch = async (...options) => {
    const browser = await launch(...options), open = browser.newContext.bind(browser);
    browser.newContext = async (...settings) => {
      const context = await open(...settings);
      await context.addInitScript(slowAnswers, delay);
      return context;
    };
    browser.newPage = async (...settings) => (await browser.newContext(...settings)).newPage();
    return browser;
  };
}
