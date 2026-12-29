"""Tests test-studio-real.py itself: breaks Studio on purpose, one way at a time,
and expects the test to object each time and never when nothing is broken.

    python scripts/check-studio-catches.py --app Test.app --work DIR [--port N] [--only TEXT]

The faults live in this process and in the test window's page, never in the app.
"""
import argparse
import importlib.util
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import studio_expected
from studio_driver import beside
from studio_fixtures import Fixtures

spec = importlib.util.spec_from_file_location("real", Path(__file__).parent / "test-studio-real.py")
real = importlib.util.module_from_spec(spec)
spec.loader.exec_module(real)

# Page faults. Each runs after every fresh page, as a build with that defect would.
# Tauri locks its invoke(), so the setting is taken out of the message on its way.
LOSES = "(() => { const real = window.fetch; window.fetch = (url, init) => { if (String(url).includes('ipc') && typeof init?.body === 'string' && init.body.includes(%s)) { const strip = (x) => { if (x && typeof x === 'object') for (const k of Object.keys(x)) k === %s ? (delete x[k], window.__lost = true) : strip(x[k]); }; const body = JSON.parse(init.body); strip(body); init = { ...init, body: JSON.stringify(body) }; } return real(url, init); }; return true; })()"
RESET_DEAD = "(() => { addEventListener('click', (e) => { if (e.target.closest?.('button')?.textContent.trim() === 'Reset') { e.stopImmediatePropagation(); e.preventDefault(); } }, true); return true; })()"
NAV_DEAD = "(() => { addEventListener('click', (e) => { if (e.target.closest?.('.rail button')) { e.stopImmediatePropagation(); e.preventDefault(); } }, true); return true; })()"
HIDES = "(() => { const s = document.createElement('style'); s.textContent = '[role=combobox] { display: none !important }'; document.head.append(s); return true; })()"


def spoil(how):
    """A fault in the saved files, between the save and the reading."""
    def act(tool):
        listed = tool.files

        def files():
            made = listed()
            for p in made:
                if p.is_file() and tool.spoilt.get(p) != p.stat().st_mtime_ns:
                    how(p)
                    # A later save can use the same name again, and is spoilt again.
                    tool.spoilt[p] = p.stat().st_mtime_ns if p.exists() else None
            return listed()
        tool.spoilt, tool.files = {}, files
    return act


def half(path):
    data = path.read_bytes()
    path.write_bytes(data[: len(data) // 2])


def shrink(path):
    from PIL import Image
    with Image.open(path) as image:
        image.convert("RGB").resize((10, 10)).save(path, "WEBP" if path.suffix == ".webp" else None)


def touch_original(tool):
    ran = tool.run

    def run(*a, **k):
        done = ran(*a, **k)
        next(iter(sorted(tool.fx.folder / n for n in tool.fx.cache))).write_bytes(b"changed")
        return done
    tool.run = run


# (what is broken, tool, page fault, fault in the harness, what the test must say)
FAULTS = [
    ("nothing", "csv-clean", None, None, None),
    ("Reset does nothing", "csv-clean", RESET_DEAD, None, "Reset after"),
    ("the engine never hears of a setting", "csv-clean", LOSES % (("'dedupe'",) * 2), None, "duplicate rows.*same file"),
    ("a list is missing", "text-encoding", HIDES, None, "missing from the page"),
    ("the saved file is cut in half", "archive-create", None, spoil(half), "cannot be read|not finish|testzip|BadZip"),
    ("the saved picture has the wrong size", "crop", None, spoil(shrink), "not as asked: that wide"),
    ("nothing is saved", "csv-clean", None, spoil(lambda p: p.unlink()), "nothing saved|problem|did not finish"),
    ("an original is changed", "csv-clean", None, touch_original, "was changed"),
    ("the navigation is dead", "csv-clean", NAV_DEAD, None, "did not open"),
]


def rules():
    """The exact expectations, on results made up to be right and wrong."""
    film = {"seconds": 4.0, "rate": 2e6, "streams": [{"type": "video", "size": (640, 360), "fps": 24}, {"type": "audio", "channels": 2, "rate": 44100}]}
    song = {"seconds": 4.0, "rate": 128000, "streams": [{"type": "audio", "channels": 2, "rate": 44100}]}
    silent = {**film, "streams": film["streams"][:1]}
    cases = [  # tool, setting, file name, a right result, a wrong one, the result before
        ("video-convert", "Speed / 2× = click", "a.mp4", {**film, "seconds": 2.0}, film, film),
        ("audio-convert", "End = 0:01.5", "a.mp3", {**song, "seconds": 1.5}, song, song),
        ("audio-merge", "Bitrate = 128 kbps", "a.mp3", song, {**song, "rate": 64000}, song),
        ("audio-convert", "Bitrate = 128 kbps", "a.mp3", song, {**song, "rate": 32000}, song),
        ("audio-convert", "Bitrate = 128 kbps", "a.mp3", song, {**song, "rate": 192000}, song),
        ("audio-convert", "Channels / Mono = click", "a.mp3", {**song, "streams": [{"type": "audio", "channels": 1}]}, song, song),
        ("video-convert", "Frame rate = 24 per second", "a.mp4", film, {**film, "streams": [{"type": "video", "size": (640, 360), "fps": 30}]}, film),
        ("video-convert", "Resolution = Up to 360p", "a.mp4", film, {**film, "streams": [{"type": "video", "size": (1280, 720), "fps": 24}]}, film),
        ("video-convert", "Remove sound = click", "a.mp4", silent, film, film),
        ("convert", "Format / PNG = click", "a.png", {"format": "PNG", "size": (9, 9)}, {"format": "JPEG", "size": (9, 9)}, {}),
    ]
    missed = []
    for tool, label, name, right, wrong, before in cases:
        says = [studio_expected.wrong(tool, label, {name: x}, {name: before}) for x in (right, wrong)]
        good = not says[0] and bool(says[1])
        print("ok  " if good else "MISSED", "a wrong result for", label, "->", says[1] or says[0] or "nothing said", flush=True)
        missed += [] if good else [label]
    return missed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--port", type=int, default=4590)
    parser.add_argument("--only", default="")
    args = parser.parse_args()
    app, wrong = Path(args.app), rules()
    tools = {t["id"]: t for t in real.TOOLS}
    for i, (what, tool_id, page, harness, says) in enumerate(f for f in FAULTS if args.only in f[0]):
        folder = Path(args.work) / f"fault-{i}"
        with real.Person(app, args.port, folder / "home") as studio:
            if page:
                fresh = studio.fresh

                def broken(fresh=fresh, page=page, studio=studio):
                    fresh()
                    assert studio.js(page) is True, "the fault did not take"
                studio.fresh = broken
            tool = real.Tool(studio, Fixtures(folder / "files", beside(app, "filewirl-engine")), tools[tool_id])
            if harness:
                harness(tool)
            problems = tool.test()["problems"]
            if page and "__lost" in page and not studio.js("window.__lost === true"):
                problems = ["the fault never happened"]
        good = not problems if says is None else any(re.search(says, p) for p in problems)
        print("ok  " if good else "MISSED", what, "->", problems[:2] or "no problem reported", flush=True)
        if not good:
            wrong.append(what)
    # A reason that no longer happens must be reported too.
    studio_expected.EXPECTED.append(("csv-clean", "Never = this", "same file", "stale"))
    stale = real.Tool.__new__(real.Tool)
    stale.id, stale.idle, stale.tried, stale.record = "csv-clean", {}, set(), {"tested": [], "problems": []}
    stale.judge()
    if not any("no longer happens" in p for p in stale.record["problems"]):
        wrong.append("a stale reason")
    print(json.dumps({"window faults": len(FAULTS), "missed": wrong}))
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
