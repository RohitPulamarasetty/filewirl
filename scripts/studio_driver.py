"""Work the real Studio window from Python.

The app must be built with the `ui-driver` feature (apps/studio/src-tauri/src/driver.rs);
no release can be. Everything the page asks for is answered by the real commands,
the real engine and real files; only the system file chooser is scripted.

    with Studio(app, port) as studio:
        studio.open("Convert images"); studio.pick([picture]); studio.press("Choose images")
"""
import json
import os
import re
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

PAGE = (Path(__file__).parent / "studio_driver.js").read_text("utf-8")


def beside(app, name):
    """A program that comes with the app: inside a Mac bundle, next to the program elsewhere."""
    app = Path(app)
    return app / "Contents/MacOS" / name if app.suffix == ".app" else app.parent / (name + app.suffix)


class Studio:
    def __init__(self, app, port=4590, home=None):
        self.app, self.port = Path(app), port
        self.home = Path(home or tempfile.mkdtemp(prefix="filewirl-ui-home-"))
        self.process = None

    def __enter__(self):
        env = {**os.environ, "HOME": str(self.home), "CFFIXED_USER_HOME": str(self.home), "FILEWIRL_UI_DRIVER": str(self.port)}
        with socket.socket() as knock:
            # Another window answering there would be worked in place of this one.
            if knock.connect_ex(("127.0.0.1", self.port)) == 0:
                raise SystemExit(f"Port {self.port} is in use by another window. Choose another with --port.")
        binary = beside(self.app, "filewirl-studio")
        self.process = subprocess.Popen([str(binary)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.until(lambda: self.js("document.readyState === 'complete' && !!document.querySelector('main h1')"), "the window did not open", 60)
        self.ready()
        return self

    def __exit__(self, *_):
        self.process.terminate()
        try:
            self.process.wait(10)
        except subprocess.TimeoutExpired:
            self.process.kill()

    def post(self, path, body):
        data = body.encode() if isinstance(body, str) else json.dumps([str(p) for p in body]).encode()
        with urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{self.port}/{path}", data), timeout=30) as reply:
            answer = reply.read().decode()
        return json.loads(answer) if answer else None

    def js(self, script):
        try:
            return self.post("eval", script)
        except (OSError, ValueError):
            if self.process.poll() is not None:
                raise SystemExit("Studio stopped") from None
            return None

    def d(self, method, *args):
        return self.js(f"window.__d.{method}({', '.join(json.dumps(a) for a in args)})")

    def until(self, test, message, seconds=10, every=0.03):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            value = test()
            if value:
                return value
            time.sleep(every)
        raise AssertionError(message() if callable(message) else message)

    def ready(self):
        self.js("localStorage.setItem('filewirl-welcomed-v1','yes')")
        assert self.js(PAGE) is True, "the page helper did not load"

    def call(self, command, args=None, seconds=30):
        slot = f"s{time.monotonic_ns()}"
        self.d("call", slot, command, args or {})
        answer = self.until(lambda: self.js(f"window.__slots[{slot!r}]"), f"{command} did not answer", seconds)
        assert "error" not in answer, answer["error"]
        return answer["ok"]

    def fresh(self):
        """A new page and an empty selection, as after a restart, keeping saved preferences."""
        for command in ("clear_documents", "clear_pdfs", "clear_selection", "clear_files"):
            try:
                self.call(command)
            except AssertionError:
                pass
        # Marked, so the page about to go is never taken for the new one.
        self.js("window.__leaving = true; location.reload(); true")
        self.until(lambda: self.js("document.readyState === 'complete' && !window.__leaving && !!document.querySelector('main h1')"), "the page did not reload")
        self.ready()

    def controls(self, *areas):
        return self.d("list", list(areas) or None) or []

    def find(self, name, *areas, kinds=None, group=None, exact=False):
        wanted = name if hasattr(name, "search") else re.compile(f"^{re.escape(name)}$" if exact else re.escape(name), re.I)
        for c in self.controls(*areas):
            if wanted.search(c["name"]) and (not kinds or c["kind"] in kinds) and (group is None or re.search(group, c["group"], re.I)):
                return c
        return None

    def press(self, name, *areas, **how):
        c = self.until(lambda: self.find(name, *areas, **how), f"no control named {getattr(name, 'pattern', name)!r}", 5)
        self.until(lambda: not (self.find(name, *areas, **how) or {"off": True})["off"], f"{c['name']!r} stays disabled", 5)
        # A list that is still unrolling lies under what comes after it.
        self.until(lambda: self.d("still"), "the page never stops moving", 5)
        c = self.find(name, *areas, **how)
        done = self.d("click", c["i"])
        assert done is True, f"{c['name']!r}: {done}"
        return c

    def pick(self, paths):
        self.post("pick", paths)

    def drop(self, paths):
        self.post("drop", paths)

    def open(self, title):
        """Finds the tool in All tools and opens its card, as a person would."""
        self.press("All tools", "sidebar", exact=True)
        self.until(lambda: "All tools" in (self.d("text", "main h1") or []), "All tools did not open")
        self.press(re.compile(rf"^{re.escape(title)}\b"), "main", kinds=["button"])
        self.until(lambda: title in (self.d("text", "main h1") or []), f"{title} did not open")

    def errors(self):
        return self.js("(() => { const e = window.__errors ?? []; window.__errors = []; return e })()") or []
