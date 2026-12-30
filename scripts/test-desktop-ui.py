#!/usr/bin/env python3
"""Drive the installed Studio window through WebDriver (Windows and Linux).

    test-desktop-ui.py --app STUDIO --shots DIR

Linux needs `tauri-driver` and WebKitWebDriver. Windows needs the Playwright
Python package and administrator rights: it attaches to the app's WebView2
debugging port, set machine-wide while it runs. It clicks the real window the way a person would: first launch,
every tool's screen, real jobs from a file hand-off to a saved file, a damaged
picture, the newer screens worked through and their output read back
(desktop_new_tools.py, which needs the verification libraries: pypdf,
cryptography, Pillow and av), and the Wirl menu. It uses the account's own settings folder, so run
it only on a disposable machine.
"""
import argparse
import base64
import http.client
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import wave
from pathlib import Path

import desktop_new_tools as new_tools

parser = argparse.ArgumentParser()
parser.add_argument("--app", required=True)
parser.add_argument("--shots", required=True)
args = parser.parse_args()

ROOT = Path(__file__).resolve().parent.parent
REGISTRY = json.loads((ROOT / "apps/studio/src/toolRegistry.json").read_text("utf-8"))
SHOTS = Path(args.shots)
SHOTS.mkdir(parents=True, exist_ok=True)
URL = "http://127.0.0.1:4444"
WINDOWS = sys.platform == "win32"
CONTROL, ENTER = "", ""
ELEMENT = "element-6066-11e4-a52e-4f735466cecf"
problems = []


def call(method, path, body=None, timeout=90):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(URL + path, data=data, method=method, headers={"content-type": "application/json"})
    for attempt in (1, 2, 3):
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                return json.load(response)["value"]
        except urllib.error.HTTPError as error:
            raise RuntimeError(f"{method} {path}: {error.read()[:300]!r}") from None
        except TimeoutError:
            raise RuntimeError(f"{method} {path}: no answer in {timeout} seconds") from None
        except (ConnectionError, urllib.error.URLError, http.client.HTTPException) as error:
            # tauri-driver can reuse a connection its browser driver has closed;
            # the request never arrives, so sending it again is safe.
            if attempt == 3:
                raise RuntimeError(f"{method} {path}: {error}") from None
            time.sleep(0.5)


class Window:
    """One launch of the app."""

    def __init__(self, *arguments):
        options = {"application": args.app, "args": [str(a) for a in arguments]}
        value = call("POST", "/session", {"capabilities": {"alwaysMatch": {"tauri:options": options}}})
        self.base = f"/session/{value['sessionId']}"

    def close(self):
        try:
            call("DELETE", self.base)
        except RuntimeError:
            pass
        time.sleep(2)

    def js(self, script, *values):
        return call("POST", self.base + "/execute/sync", {"script": script, "args": list(values)})

    def until(self, what, script, seconds=45):
        end = time.time() + seconds
        while time.time() < end:
            try:
                found = self.js(script)
            except RuntimeError:
                found = None
            if found:
                return found
            time.sleep(0.4)
        raise RuntimeError(f"timed out waiting for {what}")

    def find(self, css):
        return call("POST", self.base + "/element", {"using": "css selector", "value": css})[ELEMENT]

    def click(self, css):
        self.reveal(css)
        call("POST", f"{self.base}/element/{self.find(css)}/click", {})

    def reveal(self, css):
        """Scrolls a panel to its control, as a person would. WebKit's driver
        counts a control hidden below the fold of a scrolling panel as on
        screen, and then refuses to click it."""
        self.js(f"document.querySelector({json.dumps(css)})?.scrollIntoView({{ block: 'center', inline: 'nearest' }})")

    def keys(self, *sequence):
        down = [{"type": "keyDown", "value": k} for k in sequence]
        up = [{"type": "keyUp", "value": k} for k in reversed(sequence)]
        call("POST", self.base + "/actions", {"actions": [{"type": "key", "id": "k", "actions": down + up}]})

    def resize(self, width, height):
        call("POST", self.base + "/window/rect", {"width": int(width), "height": int(height)})
        time.sleep(1)

    def drag_from(self, x, y, path):
        """A real pointer press at (x, y), moves through `path`, release."""
        steps = [{"type": "pointerMove", "duration": 0, "x": int(x), "y": int(y), "origin": "viewport"},
                 {"type": "pointerDown", "button": 0}]
        steps += [{"type": "pointerMove", "duration": 40, "x": int(px), "y": int(py), "origin": "viewport"} for px, py in path]
        steps += [{"type": "pointerUp", "button": 0}]
        call("POST", self.base + "/actions", {"actions": [{"type": "pointer", "id": "mouse", "parameters": {"pointerType": "mouse"}, "actions": steps}]})

    def press(self, x, y):
        """Puts the pointer down at (x, y) and leaves it down until release()."""
        self.pointer({"type": "pointerMove", "duration": 0, "x": int(x), "y": int(y), "origin": "viewport"}, {"type": "pointerDown", "button": 0})

    def release(self):
        self.pointer({"type": "pointerUp", "button": 0})

    def pointer(self, *steps):
        call("POST", self.base + "/actions", {"actions": [{"type": "pointer", "id": "mouse", "parameters": {"pointerType": "mouse"}, "actions": list(steps)}]})

    def type_into(self, css, text):
        self.reveal(css)
        element = self.find(css)
        call("POST", f"{self.base}/element/{element}/clear", {})
        call("POST", f"{self.base}/element/{element}/value", {"text": text})

    def upload(self, css, path):
        element = self.find(css)
        call("POST", f"{self.base}/element/{element}/value", {"text": str(path)})

    def switch_to_window_with(self, text):
        for handle in call("GET", self.base + "/window/handles"):
            call("POST", self.base + "/window", {"handle": handle})
            if text in (self.js("return document.body.innerText") or ""):
                return True
        return False

    def shot(self, name):
        time.sleep(1)  # a virtual display paints behind the page
        try:
            if self.js("return window.__TAURI_INTERNALS__.metadata.currentWindow.label") == "wirl":
                # The driver never answers for this window, which is drawn
                # without the graphics card. The screen shows what is there.
                from PIL import ImageGrab
                ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).convert("RGB").save(SHOTS / f"{name}.png")
                return
            (SHOTS / f"{name}.png").write_bytes(base64.b64decode(call("GET", self.base + "/screenshot")))
        except RuntimeError as error:
            print("no screenshot:", error)

    def watch_errors(self):
        self.js("""window.__errors = window.__errors || [];
            addEventListener('error', e => __errors.push(String(e.message)));
            addEventListener('unhandledrejection', e => __errors.push(String(e.reason)));""")

    def errors(self):
        return self.js("const e = window.__errors || []; window.__errors = []; return e;")

    def text(self):
        return self.js("return document.body.innerText")


class WebView2Window(Window):
    """The same window, driven over WebView2's DevTools port (Windows)."""

    NAMES = {CONTROL: "Control", ENTER: "Enter"}
    playwright = None

    def __init__(self, *arguments):
        from playwright.sync_api import sync_playwright

        if WebView2Window.playwright is None:
            WebView2Window.playwright = sync_playwright().start()
        # A port of its own for every start. The browser tries to open it once, so one the
        # window before still held would leave this window running but out of reach.
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        webview_debugging(port)
        self.process = subprocess.Popen([args.app, *(str(a) for a in arguments)])
        end = time.time() + 45
        while True:
            try:
                self.browser = self.playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{port}", timeout=5000)
                # The Wirl wheel is loaded ahead of time as a hidden page of its own.
                pages = [p for p in self.browser.contexts[0].pages if p.url not in ("", "about:blank")]
                studio = [p for p in pages if not p.url.endswith("/wirl.html")]
                if not studio and "--wirl" not in arguments:
                    raise RuntimeError(f"no Studio page yet: {[p.url for p in pages]}")
                self.page = (studio or pages)[0]
                break
            except Exception as error:
                if time.time() > end:
                    print("app exit code:", self.process.poll())
                    subprocess.run(["powershell", "-NoProfile", "-Command",
                                    "Get-CimInstance Win32_Process -Filter \"Name like '%filewirl%' or Name='msedgewebview2.exe'\""
                                    " | ForEach-Object { $_.CommandLine }"])
                    self.close()
                    raise RuntimeError(f"could not attach to the app window: {error}") from None
                time.sleep(1)

    def close(self):
        # Closing the window only hides it to the tray, so end the process tree.
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(self.process.pid)], capture_output=True)
        subprocess.run(["taskkill", "/F", "/T", "/IM", Path(args.app).name], capture_output=True)
        import psutil

        # Its browser processes share one profile, which the next window needs to itself.
        name = f"--webview-exe-name={Path(args.app).name}"
        end = time.time() + 30
        while left := [p.pid for p in psutil.process_iter(["name", "cmdline"])
                       if p.info["name"] == Path(args.app).name or name in (p.info["cmdline"] or [])]:
            if time.time() > end:
                raise RuntimeError(f"the closed window's processes are still running: {left}")
            time.sleep(0.2)

    def js(self, script, *values):
        # A page that is still committing its document (the wheel window just opened, or the
        # app reloaded it) destroys the execution context under a running evaluate. Wait for
        # the document the page itself reports, then run the script again once.
        for attempt in (0, 1):
            try:
                self.page.wait_for_load_state("domcontentloaded", timeout=15000)
                return self.page.evaluate("() => { " + script + " }")
            except Exception as error:
                if attempt == 0 and "Execution context was destroyed" in str(error):
                    continue
                raise RuntimeError(str(error)) from None

    def click(self, css):
        self.page.click(css, timeout=15000)

    def resize(self, width, height):
        session = self.page.context.new_cdp_session(self.page)
        window = session.send("Browser.getWindowForTarget")["windowId"]
        session.send("Browser.setWindowBounds", {"windowId": window, "bounds": {"windowState": "normal", "width": int(width), "height": int(height)}})
        time.sleep(1)

    def drag_from(self, x, y, path):
        self.page.mouse.move(x, y)
        self.page.mouse.down()
        for px, py in path:
            self.page.mouse.move(px, py, steps=3)
        self.page.mouse.up()

    def press(self, x, y):
        self.page.mouse.move(x, y)
        self.page.mouse.down()

    def release(self):
        self.page.mouse.up()

    def type_into(self, css, text):
        self.page.fill(css, text, timeout=15000)

    def upload(self, css, path):
        self.page.set_input_files(css, str(path), timeout=15000)

    def keys(self, *sequence):
        self.page.keyboard.press("+".join(self.NAMES.get(k, k) for k in sequence))

    def switch_to_window_with(self, text):
        for page in self.browser.contexts[0].pages:
            self.page = page
            try:
                if text in (self.js("return document.body.innerText") or ""):
                    return True
            except RuntimeError as problem:
                # The Wirl menu can close between being listed and being read. If the
                # app itself is gone, no window is ever found and the caller says so.
                if "has been closed" not in str(problem):
                    raise
        return False

    def shot(self, name):
        try:
            self.page.screenshot(path=str(SHOTS / f"{name}.png"), timeout=15000)
        except Exception as error:
            print("no screenshot:", error)


def check(name, work, window_args=()):
    """Runs one scenario, keeping a picture and going on after a failure."""
    window = None
    try:
        window = (WebView2Window if WINDOWS else Window)(*window_args)
        work(window)
        window.shot(name)
        print("pass", name)
    except Exception as error:  # every failure is a finding, not the end of the run
        problems.append(f"{name}: {error}")
        print("FAIL", name, error)
        if window:
            window.shot(f"{name}-failed")
            try:
                print(window.text()[:1500])
            except RuntimeError:
                pass
    finally:
        if window:
            window.close()


VISIBLE_H1 = "return [...document.querySelectorAll('h1')].find(h => h.offsetParent)?.textContent.trim()"


def ready(window):
    window.until("the page", "return !!document.querySelector('h1, dialog')")
    window.watch_errors()


def welcome(window):
    ready(window)
    window.until("the welcome", "return !!document.querySelector('dialog[open] #welcome-title')")
    window.shot("first-launch-welcome")
    window.click("dialog[open] button.primary")
    window.until("the welcome to close", "return !document.querySelector('dialog[open]')")
    # This harness ends the process by force; give the web view time to save.
    time.sleep(10)


def welcome_stays_dismissed(window):
    ready(window)
    time.sleep(2)
    if window.js("return !!document.querySelector('dialog[open]')"):
        raise RuntimeError("the welcome opened again")


def still_at_rest(window):
    """Without a graphics card, one endless animation keeps whole processor cores busy."""
    ready(window)
    window.until("the page to come to rest", "return !document.getAnimations().some(a => a.playState === 'running')", 15)


def every_tool(window):
    ready(window)
    wrong = []
    for tool in REGISTRY:
        # Home has its own search box; elsewhere the shortcut opens a dialog.
        window.keys(CONTROL, "k")
        window.until("the search box", "return document.activeElement?.getAttribute('role') === 'combobox'", 10)
        window.js("document.querySelectorAll('[data-ui-search]').forEach(e => e.removeAttribute('data-ui-search'));"
                  "document.activeElement.setAttribute('data-ui-search', '1')")
        window.type_into("[data-ui-search]", tool["title"])
        window.keys(ENTER)
        time.sleep(0.3)
        heading = window.js(VISIBLE_H1)
        if heading != tool["title"]:
            wrong.append(f"{tool['id']} opened under {heading!r}")
        wrong += [f"{tool['id']}: {e}" for e in window.errors()]
    if wrong:
        raise RuntimeError("; ".join(wrong[:12]))


# The one primary button of the open tool.
RUN = ".tool-action-bar button.primary"

DIAGNOSE = """return JSON.stringify({
    run: [...document.querySelectorAll('.tool-action-bar button.primary')].map(b => [b.textContent.trim(), !!b.offsetParent, b.disabled]),
    headings: [...document.querySelectorAll('h1')].filter(h => h.offsetParent).map(h => h.textContent.trim()),
    visibility: document.visibilityState, errors: window.__errors,
    problem: [...document.querySelectorAll('.pdf-problem, [role=status], [role=alert]')].map(e => e.textContent.trim()).filter(Boolean)})"""


def listing(folder):
    return {p.name for p in folder.iterdir()}


def job(tool, names, expect_suffix, name=None, prepare=None, verify=None):
    """Hand files to a tool, set it up, press its button and wait for a new file."""
    folder = Path(tempfile.mkdtemp(prefix="filewirl-ui-"))
    try:
        for file in names:
            FIXTURES[file](folder / file)
    except Exception as error:
        problems.append(f"{name or f'job-{tool}'}: the input files could not be made: {error}")
        print("FAIL", problems[-1])
        return
    before = listing(folder)
    originals = {n: (folder / n).read_bytes() for n in before}

    def work(window):
        ready(window)
        if prepare:
            # Some tools show the same settings on their start page, so wait for the file itself.
            window.until("the file on screen", f"return {json.dumps(names)}.some(n => document.body.innerText.includes(n))", 60)
            prepare(new_tools.Screen(window))
        button = f"[...document.querySelectorAll('{RUN}')].find(b => b.offsetParent && !b.disabled)"
        try:
            window.until("an enabled run button", f"return !!({button})", 60)
        except RuntimeError:
            print(window.js(DIAGNOSE))
            raise
        window.js(f"({button}).setAttribute('data-ui-test', '1')")
        window.click("button[data-ui-test]")
        new_tools.confirm(window, tool)
        end = time.time() + 90
        while time.time() < end:
            made = [n for n in listing(folder) - before if n.lower().endswith(expect_suffix) and not n.startswith(".")
                    and ((folder / n).is_dir() or (folder / n).stat().st_size > 0)]
            if made:
                break
            time.sleep(0.5)
        else:
            raise RuntimeError(f"no new {expect_suffix} file; folder holds {sorted(listing(folder))}")
        time.sleep(1.5)
        if verify:
            verify(folder / sorted(made)[0])
        for name, data in originals.items():
            if (folder / name).read_bytes() != data:
                raise RuntimeError(f"{name} was changed")
        if any(n.startswith(".filewirl") for n in listing(folder)):
            raise RuntimeError("a temporary file was left behind")
        if errors := window.errors():
            raise RuntimeError(f"script errors during the job: {errors}")

    check(name or f"job-{tool}", work, ["--open", tool, *(folder / n for n in names)])


def press_after_done():
    """A press that begins while the button says Done and ends after its label is back runs the tool again."""
    folder = Path(tempfile.mkdtemp(prefix="filewirl-ui-"))
    FIXTURES["data.json"](folder / "data.json")
    shown = f"[...document.querySelectorAll('{RUN}')].find(b => b.offsetParent)"
    done = f"return !!({shown})?.classList.contains('is-done')"

    def work(window):
        ready(window)
        window.until("an enabled run button", f"return !!({shown}) && !({shown}).disabled", 60)
        window.js(f"({shown}).setAttribute('data-ui-test', '1')")
        window.click("button[data-ui-test]")
        window.until("Done on the button", done, 60)
        x, y = window.js(f"const r = ({shown}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]")
        window.press(x, y)
        if not window.js(done):
            raise RuntimeError("the press came after the button had stopped saying Done, so this shows nothing")
        window.until("the button's own label", done.replace("!!", "!"))
        before = listing(folder)
        window.release()
        end = time.time() + 30
        while listing(folder) == before:
            if time.time() > end:
                raise RuntimeError("the press did nothing: no second file was made")
            time.sleep(0.3)

    check("press-after-done", work, ["--open", "data-convert", folder / "data.json"])


def png(path):
    import struct
    import zlib

    width, height = 320, 240
    rows = b"".join(b"\0" + bytes(v % 256 for x in range(width) for v in (x, y, x + y)) for y in range(height))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def pdf(path):
    objects = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
               b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]>>"]
    out, offsets = bytearray(b"%PDF-1.5\n"), []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    start = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    out += b"".join(b"%010d 00000 n \n" % o for o in offsets)
    out += b"trailer\n<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, start)
    path.write_bytes(bytes(out))


def tone(path):
    with wave.open(str(path), "wb") as sound:
        sound.setnchannels(1)
        sound.setsampwidth(2)
        sound.setframerate(44100)
        sound.writeframes(bytes(88200))


def damaged_avif(path):
    data = bytearray((ROOT / "crates/core/tests/fixtures/modern/apple-alpha.avif").read_bytes())
    start = data.find(b"mdat") + 4
    data[start + 8 : start + 72] = b"\xff" * len(data[start + 8 : start + 72])
    path.write_bytes(bytes(data))


FIXTURES = {
    "photo one.png": png, "ünïcode photo.png": png, "a.pdf": pdf, "b.pdf": pdf, "tone.wav": tone,
    "damaged.avif": damaged_avif,
    "table.csv": lambda p: p.write_text("name,n\nAda,1\n", "utf-8"),
    "data.json": lambda p: p.write_text('{"a": 1}', "utf-8"),
    "notes.md": lambda p: p.write_text("# Notes\n\nText.\n", "utf-8"),
    **new_tools.FIXTURES,
}


def sidebar_drag(window):
    """Dragging the navigation handle across the sidebar's text resizes it and selects nothing."""
    ready(window)
    window.until("the navigation handle", "return !!document.querySelector('[role=separator][aria-label=\"Navigation width\"]')")
    read = "const h = document.querySelector('[role=separator][aria-label=\"Navigation width\"]'); const r = h.getBoundingClientRect(); return [r.x + r.width / 2, 300, Number(h.getAttribute('aria-valuenow'))];"
    x, y, before = window.js(read)
    # The handle is only drawn above 1100 px; a small display can leave the window narrower.
    if window.js("return document.querySelector('[role=separator][aria-label=\"Navigation width\"]').getBoundingClientRect().width") == 0:
        print("sidebar-drag: handle hidden at", window.js("return innerWidth"), "px; widening the window")
        window.resize(1500, 950)
        window.until("the handle to appear", "return document.querySelector('[role=separator][aria-label=\"Navigation width\"]').getBoundingClientRect().width > 0")
        x, y, before = window.js(read)
    hit = window.js("const h = document.querySelector('[role=separator][aria-label=\"Navigation width\"]'); const r = h.getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, 300) === h;")
    if not hit:
        raise RuntimeError(f"the pointer would not land on the handle at x={x} (window {window.js('return innerWidth')} px)")
    window.js("getSelection().removeAllRanges()")
    # Sweep down and to the right across the navigation's labels, then far outside the window.
    window.drag_from(x, y, [(x + 12 * i, y + 15 * i) for i in range(1, 9)] + [(x + 400, y + 400)])
    after = window.js(read)[2]
    selected = window.js("return String(getSelection())")
    if selected:
        raise RuntimeError(f"dragging the handle selected text: {selected[:60]!r}")
    if after <= before:
        raise RuntimeError(f"the panel did not widen ({before} -> {after})")
    # Ordinary selection must still work elsewhere.
    window.js("const t = document.querySelector('main h1'); const g = getSelection(); g.selectAllChildren(t);")
    if not window.js("return String(getSelection())"):
        raise RuntimeError("normal text selection no longer works")
    window.js("getSelection().removeAllRanges()")
    window.shot("sidebar-after-drag")


def wirl():
    folder = Path(tempfile.mkdtemp(prefix="filewirl-ui-"))
    png(folder / "photo.png")
    before = listing(folder)

    def work(window):
        # The Wirl menu is its own window; pick whichever one holds it.
        end = time.time() + 45
        while not window.switch_to_window_with("More tools"):
            if time.time() > end:
                raise RuntimeError("the Wirl menu never appeared")
            time.sleep(1)
        window.watch_errors()
        window.shot("wirl-menu")
        if not WINDOWS:
            from PIL import Image
            colours = Image.open(SHOTS / "wirl-menu.png").getcolors(1 << 24)
            if len(colours) < 200:
                raise RuntimeError(f"the wheel was not drawn: the screen has {len(colours)} colours")
        # The wheel's six actions carry the numbers 1 to 6; 3 saves a JPEG.
        window.until("the actions", "return document.body.innerText.includes('JPEG')", 20)
        window.keys("3")
        end = time.time() + 60
        while time.time() < end and listing(folder) == before:
            time.sleep(0.5)
        if listing(folder) == before:
            raise RuntimeError("the chosen action wrote no file")

    check("wirl", work, ["--wirl", folder / "photo.png"])


def wirl_handoff():
    with tempfile.TemporaryDirectory(prefix="filewirl-handoff-") as temporary:
        folder = Path(temporary)
        report = folder / "Quarterly report.pdf"
        photo = folder / "Second file.png"
        pdf(report)
        png(photo)
        originals = {path: path.read_bytes() for path in folder.iterdir()}

        def work(window, mixed):
            end = time.time() + 45
            while not window.switch_to_window_with("More tools"):
                if time.time() > end:
                    raise RuntimeError("the Wirl menu never appeared")
                time.sleep(1)
            try:
                # Numbers follow the visible actions, and the last one is More tools.
                window.keys(window.js("return String(document.querySelectorAll('.seg:not(.empty)').length)"))
            except Exception as problem:
                # The menu can close on the press, before the release is sent.
                if "no such window" not in str(problem):
                    raise
            heading = "Opened files" if mixed else "PDF tools"
            end = time.time() + 45
            while not window.switch_to_window_with(heading):
                if time.time() > end:
                    raise RuntimeError(f"Studio never opened {heading}")
                time.sleep(1)
            window.watch_errors()
            window.until(heading, VISIBLE_H1.replace("return ", "return (") + f") === {json.dumps(heading)}")
            if mixed:
                window.until("both file groups", """return [...document.querySelectorAll('.opened-file-group li')]
                    .map(row => row.textContent.trim()).join('|') === 'Quarterly report.pdf|Second file.png'""")
                window.js("""[...document.querySelectorAll('.opened-file-group button')]
                    .find(b => b.textContent.trim() === 'View PDF tools').setAttribute('data-handoff-pdf', '')""")
                window.click("button[data-handoff-pdf]")
            window.until("the selected PDF", """return [...document.querySelectorAll('.selection-bar .selection-summary')]
                .some(bar => bar.offsetParent && bar.textContent.includes('Quarterly report.pdf'))""")
            window.click('.catalog-open[aria-label="Split PDF"]')
            window.until("Split PDF with existing input", """return [...document.querySelectorAll('h1')]
                .some(h => h.offsetParent && h.textContent.trim() === 'Split PDF')
                && [...document.querySelectorAll('.pdf-tool-view')]
                    .some(e => [...e.children].some(c => c.offsetParent) && e.textContent.includes('Quarterly report.pdf'))""")
            if set(folder.iterdir()) != set(originals) or any(path.read_bytes() != body for path, body in originals.items()):
                raise RuntimeError("opening a tool wrote or modified files")
            if errors := window.errors():
                raise RuntimeError(f"script errors during the handoff: {errors}")

        check("wirl-pdf-category", lambda window: work(window, False), ["--wirl", report])
        check("wirl-mixed-category", lambda window: work(window, True), ["--wirl", report, photo])


def webview_debugging(port):
    """Set the DevTools port of the next window, or None to remove it. WebView2 ignores per-user overrides in elevated processes, as CI's are."""
    import winreg

    key_path = r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, key_path, 0, winreg.KEY_SET_VALUE) as key:
        if port:
            winreg.SetValueEx(key, Path(args.app).name, 0, winreg.REG_SZ, f"--remote-debugging-port={port}")
        else:
            winreg.DeleteValue(key, Path(args.app).name)


driver = None if WINDOWS else subprocess.Popen(["tauri-driver", "--port", "4444"])
try:
    time.sleep(3)
    check("first-launch", welcome)
    if any("session not created" in p or "could not attach" in p for p in problems):
        sys.exit("The app window cannot be driven; stopping before more time is spent.")
    check("welcome-once", welcome_stays_dismissed)
    check("still-at-rest", still_at_rest)
    check("every-tool", every_tool)
    check("sidebar-drag", sidebar_drag)
    job("convert", ["photo one.png", "ünïcode photo.png"], "")
    job("pdf-merge", ["a.pdf", "b.pdf"], ".pdf")
    job("sheet-convert", ["table.csv"], ".xlsx")
    job("data-convert", ["data.json"], "")
    job("document-convert", ["notes.md"], "")
    job("audio-convert", ["tone.wav"], "")
    job("archive-create", ["notes.md", "table.csv"], ".zip")
    # A damaged picture in a batch must not stop the healthy one.
    job("convert", ["damaged.avif", "photo one.png"], "", name="job-damaged-picture")
    press_after_done()
    for tool, names, steps, suffix, verify in new_tools.JOBS:
        job(tool, names, suffix, name=f"new-{tool}", prepare=steps, verify=verify)
    wirl()
    wirl_handoff()
finally:
    if driver:
        driver.terminate()
    if WINDOWS:
        webview_debugging(None)

print(f"\n{len(problems)} problems")
for problem in problems:
    print("  " + problem)
sys.exit(1 if problems else 0)
