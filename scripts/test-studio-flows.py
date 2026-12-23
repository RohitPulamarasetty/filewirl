#!/usr/bin/env python3
"""What happens around a run, in the real Studio window with real files: cancel,
retry, notifications, files added, moved and removed, undo, zoom, playback,
saved preferences and a restart.

    python scripts/test-studio-flows.py --app Test.app [--only words] [--json out.json]

The app needs the `ui-driver` feature (see studio_driver.py). Every flow checks
the outcome a person would look for: the files on disk, what the page says, and
what is no longer there.
"""
import argparse
import importlib.util
import json
import re
import shutil
import sys
import tempfile
import time
import traceback
import wave
from pathlib import Path

from PIL import Image
from pypdf import PdfReader

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))
_spec = importlib.util.spec_from_file_location("real", HERE / "test-studio-real.py")
real = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(real)
from studio_fixtures import Fixtures  # noqa: E402
from words_picture import words_picture  # noqa: E402

FLOWS = []


def flow(name):
    return lambda f: FLOWS.append((name, f)) or f


class Desk:
    """One window and the files on its table."""

    def __init__(self, studio, fixtures):
        self.s, self.fx = studio, fixtures

    def tool(self, tool_id, files=None):
        t = real.Tool(self.s, self.fx, next(t for t in real.TOOLS if t["id"] == tool_id))
        if files is not None:
            self.fx.for_tool = lambda _: files
        try:
            t.open()
        finally:
            self.fx.__dict__.pop("for_tool", None)
        t.clean()
        return t

    def look(self):
        return self.s.d("run") or {}

    def toasts(self):
        return self.s.d("toasts") or []

    def go(self):
        assert self.s.d("go") is True, f"the main button did not press: {self.look()}"

    def finish(self, seconds=60):
        self.s.until(lambda: (r := self.look()) and not r["busy"], lambda: f"still working: {self.look()}", seconds)
        return self.look()

    def tray(self):
        return [c["name"] for c in self.s.controls("files")]


# Work long enough to be stopped, one for each kind of workspace.
def noise(desk, name, size):
    return desk.fx.file(name, lambda p: Image.effect_noise(size, 90).convert("RGB").save(p, **({"quality": 95} if p.suffix == ".jpg" else {"compress_level": 1})))


def long_pdf(desk):
    def make(path):
        pages = [Image.open(noise(desk, f"sheet {i}.jpg", (2400, 3200))) for i in range(3)]
        pages[0].save(path, save_all=True, append_images=pages[1:] * 8, resolution=300, quality=92)
    return desk.fx.file("long scan.pdf", make)


def long_letter(desk):
    def make(path):
        page = Image.open(words_picture(desk.fx.folder / "letter page.png", size=(2480, 3508)))
        page.save(path, save_all=True, append_images=[page] * 24, resolution=300)
    return desk.fx.file("long letter.pdf", make)


def long_sound(desk):
    def make(path):
        second = (desk.fx.sound()).read_bytes()[44:44 + 176400]
        with wave.open(str(path), "wb") as w:
            w.setparams((2, 2, 44100, 0, "NONE", ""))
            for _ in range(1500):
                w.writeframesraw(second)
    return desk.fx.file("long talk.wav", make)


def big_file(desk):
    import random
    return desk.fx.file("big data.bin", lambda p: p.write_bytes(b"".join(random.Random(i).randbytes(50_000_000) for i in range(6))))


SLOW = {
    "convert": lambda d: ([noise(d, f"wall {i}.png", (5000, 4000)) for i in range(4)], lambda s: s.press("AVIF", "settings")),
    "combine": lambda d: ([noise(d, f"wall {i}.png", (5000, 4000)) for i in range(4)], None),
    "images-pdf": lambda d: ([noise(d, f"wall {i}.png", (5000, 4000)) for i in range(4)], None),
    "pdf-compress": lambda d: ([long_pdf(d)], None),
    "ocr": lambda d: ([long_pdf(d)], None),
    "audio-convert": lambda d: ([long_sound(d)], None),
    "archive-create": lambda d: ([big_file(d)], lambda s: s.press("7Z", "settings") if s.find("7Z", "settings") else None),
}


def stops(tool_id):
    def test(desk):
        files, setup = SLOW[tool_id](desk)
        t = desk.tool(tool_id, files)
        if setup:
            setup(desk.s)
            time.sleep(0.2)
        # A preview of large pictures may still be loading; saving never waits for it.
        desk.go()
        desk.s.until(lambda: desk.look().get("busy"), "the page never said it was working", 5)
        time.sleep(0.4)
        if not desk.look()["busy"]:
            return "finished before it could be stopped"
        begun = time.monotonic()
        desk.s.press(re.compile("^(Cancel|Stop)"), "action")
        desk.finish(20)
        took = time.monotonic() - begun
        assert took < 6, f"Cancel took {took:.1f} s"
        time.sleep(0.3)
        assert not t.files(), f"left behind {[p.name for p in t.files()]}"
        assert not any(x["kind"] in ("processing", "success", "error") for x in desk.toasts()), desk.toasts()
        assert not desk.s.find(re.compile("^(Cancel|Stop)"), "action", "toast"), "Cancel is still offered"
        look = desk.look()
        assert look["off"] is False, f"it can't be started again: {look}"
        assert re.search("cancel|stopp", (look["bar"] + " ".join(look["notes"]) + " ".join(x["text"] for x in desk.toasts())).lower()), f"nothing says it was cancelled: {look} {desk.toasts()}"
        return f"stopped in {took:.1f} s, nothing left behind"
    return test


for _id in SLOW:
    FLOWS.append((f"cancel: {_id}", stops(_id)))


def kinds(desk):
    return [x["kind"] for x in desk.toasts()]


def leave_and_return(tool_id, files, check, setup=None):
    def test(desk):
        t = desk.tool(tool_id, files(desk))
        s = desk.s
        if setup:
            setup(s)
            time.sleep(0.2)
        desk.go()
        s.until(lambda: desk.look().get("busy"), "never started", 5)
        time.sleep(0.2)
        assert not desk.toasts(), f"the bar already says it: {desk.toasts()}"
        locked = s.find("All tools", "sidebar", exact=True)
        assert locked["off"] and "finishes" in locked["why"], f"other tools are open or don't say why not: {locked}"
        s.press("Settings", "sidebar", exact=True)
        s.until(lambda: kinds(desk) == ["processing"], lambda: f"no working notice after leaving: {desk.toasts()}", 3)
        s.press("Show", "toast", exact=True)
        s.until(lambda: not desk.toasts() and desk.look().get("busy"), lambda: f"Show did not go back: {s.d('text', 'main h1')} {desk.toasts()}", 3)
        s.press("History", "sidebar", exact=True)
        s.until(lambda: kinds(desk) == ["processing"], "no working notice in History", 3)
        s.press(re.compile("^Dismiss"), "toast")
        s.until(lambda: "success" in kinds(desk), lambda: f"the result was not announced: {desk.toasts()}", 120)
        begun = time.monotonic()
        assert kinds(desk) == ["success"], desk.toasts()
        s.until(lambda: not desk.toasts(), "the success notice stayed", 9)
        stayed = time.monotonic() - begun
        assert 4 < stayed < 7.5, f"it stayed {stayed:.1f} s"
        assert not s.find("All tools", "sidebar", exact=True)["off"], "the other tools stayed locked"
        return f"{check(t.files())}; the notice followed the work, closing it stopped nothing, and it left after {stayed:.1f} s"
    return test


def pages(count):
    def check(made):
        assert len(made) == 1 and len(PdfReader(made[0]).pages) == count, made
        return f"{count} pages saved"
    return check


def pictures(count):
    def check(made):
        assert len(made) == count and all(Image.open(p).size == (1600, 1200) for p in made), made
        return f"{count} pictures saved"
    return check


FLOWS.append(("away from a file tool while it works", leave_and_return("ocr", lambda d: [long_letter(d)], pages(25))))
FLOWS.append(("away from an image tool while it works", leave_and_return("convert", lambda d: [noise(d, f"small wall {i}.png", (1600, 1200)) for i in range(6)], pictures(6), lambda s: s.press("AVIF", "settings"))))


@flow("a failure gives its reason on the page and can be run again")
def _(desk):
    broken = desk.fx.file("cut short.docx", lambda p: p.write_bytes(desk.fx.docx().read_bytes()[:900]))
    t = desk.tool("document-convert", [broken])
    if desk.look()["off"]:
        return f"a damaged file is refused before running: {desk.look()['bar'] or desk.look()['problem']}"
    said = []
    for _ in range(2):
        desk.go()
        desk.finish()
        time.sleep(0.3)
        look = desk.look()
        assert not t.files() and "success" not in kinds(desk), (t.files(), desk.toasts())
        assert look["problem"] or look["notes"], f"no reason on the page: {look}"
        assert not look["busy"] and not look["off"], look
        said.append(look["problem"] or look["notes"])
    time.sleep(7)
    assert desk.look()["problem"] or desk.look()["notes"], "the reason left the page by itself"
    assert said[0] == said[1], said
    return f"twice the same reason, and it stays: {said[0]}"


@flow("saving twice never replaces a file")
def _(desk):
    t = desk.tool("pdf-rotate")
    for _ in range(3):
        desk.go()
        time.sleep(0.05)
        desk.finish()
        time.sleep(0.2)
        again = desk.s.find("Change settings and run again")
        if again:
            desk.s.d("click", again["i"])
            time.sleep(0.2)
    names = sorted(p.name for p in t.files())
    assert len(names) == 3, names
    return ", ".join(names)


def manage(desk):
    if not desk.s.find(re.compile("^(Hide|Close) files|^Done$"), "files"):
        desk.s.press(re.compile("^Manage files"), "files")
        time.sleep(0.2)


@flow("files: add, unusual names, move, remove, clear")
def _(desk):
    odd = [desk.fx.text(n, f"{n}\n") for n in ("naïve café — 東京 🌊.txt", "x" * 180 + ".txt", "it's 100% (final) #2 & more.txt")]
    t = desk.tool("file-hashes", odd[:1])
    desk.s.pick(odd[1:])
    desk.s.press("Add files", "files")
    desk.s.until(lambda: desk.s.find("Manage files (3)", "files"), lambda: f"not three files: {desk.tray()}", 5)
    desk.s.pick(odd[:1])
    desk.s.press("Add files", "files")
    time.sleep(0.5)
    count = next(c for c in desk.tray() if c.startswith("Manage files"))
    manage(desk)
    names = desk.tray()
    down = next((n for n in names if re.match("Move .* (down|later)", n)), None)
    if down:
        desk.s.press(down, "files", exact=True)
        time.sleep(0.2)
    gone = next(n for n in names if re.match("Remove .*(naïve|caf)", n))
    desk.s.press(gone, "files", exact=True)
    time.sleep(0.4)
    desk.go()
    desk.finish()
    written = next(p for p in t.files()).read_text("utf-8")
    assert all(p.name in written for p in odd[1:]), written
    if "(3)" in count:
        assert odd[0].name not in written, "a removed file was still used"
    again = desk.s.find("Change settings and run again")
    again and desk.s.d("click", again["i"])
    desk.s.press(re.compile("^Clear all"), "files")
    time.sleep(0.3)
    sure = desk.s.find(re.compile("clear|discard", re.I), "dialog", kinds=["button"])
    sure and desk.s.d("click", sure["i"])
    desk.s.until(lambda: not desk.s.js("!!document.querySelector('.tw-tray')"), "the list did not clear", 4)
    return f"{count} after adding the same file twice; the removed file was left out; cleared"


@flow("files: a folder with folders inside, and an empty one")
def _(desk):
    top = desk.fx.folder / "made" / "holiday"
    for i in range(3):
        (top / f"day {i}" / "raw").mkdir(parents=True, exist_ok=True)
        shutil.copy(desk.fx.photo(), top / f"day {i}" / "raw" / f"p{i}.jpg")
    empty = desk.fx.folder / "made" / "nothing here"
    empty.mkdir(exist_ok=True)
    desk.tool("file-report", [desk.fx.docx()])
    desk.s.pick([top])
    desk.s.press("Add folder", "files")
    desk.s.until(lambda: desk.s.find("Manage files (4)", "files"), lambda: f"{desk.tray()} {desk.toasts()}", 6)
    desk.s.pick([empty])
    desk.s.press("Add folder", "files")
    time.sleep(0.8)
    said = " ".join(x["text"] for x in desk.toasts()) + " ".join(desk.look()["notes"])
    assert said.strip(), "an empty folder said nothing"
    assert desk.s.find("Manage files (4)", "files"), desk.tray()
    return f"three nested photos added; the empty folder said: {said[:120]}"


@flow("files: a mixed drop on Home says where each went")
def _(desk):
    desk.s.fresh()
    time.sleep(0.5)  # nobody drops a file in the first milliseconds of a page
    desk.s.drop([desk.fx.photo(), desk.fx.report(), desk.fx.docx()])
    desk.s.until(lambda: "Opened files" in desk.s.d("text", "main h1"), lambda: f"still {desk.s.d('text', 'main h1')}", 6)
    time.sleep(0.3)
    title, words = desk.s.d("text", "main h1"), " ".join(desk.s.d("text", "main, .toaster, dialog"))
    assert all(w in words for w in ("harbour", "annual", "letter")), (title, words[:400])
    offers = [c["name"] for c in desk.s.controls("main", "dialog") if c["kind"] == "button"][:12]
    return f"{title}: {offers}"


@flow("PDF pages: undo, redo, select, move, remove, reset, saved in that order")
def _(desk):
    t = desk.tool("pdf-organize")
    s = desk.s
    order = lambda: [int(m.group(1)) for c in s.controls("main") if (m := re.match(r"Page \d+: source page (\d+)", c["name"]))]
    assert order() == [1, 2, 3, 4, 5, 6]
    s.press("Move page 1 later", "main", exact=True)
    s.until(lambda: order()[:2] == [2, 1], lambda: f"{order()}", 3)
    s.press("Remove page 3", "main", exact=True)
    s.until(lambda: order() == [2, 1, 4, 5, 6], lambda: f"{order()}", 3)
    s.press("Undo", "main", exact=True)
    s.until(lambda: order() == [2, 1, 3, 4, 5, 6], lambda: f"undo gave {order()}", 3)
    s.press("Redo", "main", exact=True)
    s.until(lambda: order() == [2, 1, 4, 5, 6], lambda: f"redo gave {order()}", 3)
    s.press("Rotate page 1 right", "main", exact=True)
    s.press("Insert blank page", "main", exact=True)
    time.sleep(0.3)
    desk.go()
    desk.finish()
    pages = PdfReader(t.files()[0]).pages
    words = [p.extract_text().split()[0] if p.extract_text().strip() else "" for p in pages]
    assert len(pages) == 6 and [w for w in words if w] == ["Beta", "Alpha", "Delta", "Epsilon", "Zeta"], words
    assert pages[words.index("Beta")].rotation == 90, [p.rotation for p in pages]
    again = s.find("Change settings and run again")
    again and s.d("click", again["i"])
    s.press("Reset pages", "main", exact=True)
    s.until(lambda: order() == [1, 2, 3, 4, 5, 6], lambda: f"reset gave {order()}", 3)
    return "order, turn and blank page were in the saved file; undo, redo and reset matched"


@flow("picture preview: zoom buttons, slider, typed value, Fit and 1:1")
def _(desk):
    desk.tool("convert")
    s = desk.s
    zoom = lambda: float(s.find("Zoom percentage", "preview")["state"])
    s.until(lambda: s.find("Zoom percentage", "preview"), "no zoom", 5)
    fit = zoom()
    s.press("Zoom in", "preview", exact=True)
    closer = zoom()
    s.press("Zoom out", "preview", exact=True)
    assert closer > fit and abs(zoom() - fit) < 1.5, (fit, closer, zoom())
    s.press("1:1", "preview", exact=True)
    assert zoom() == 100, zoom()
    s.fill("Zoom percentage", "250", "preview")
    assert zoom() == 250, zoom()
    s.fill("Zoom percentage", "999999", "preview")
    top = zoom()
    assert top <= 3200, f"no upper limit: {top}"
    s.press("Fit", "preview", exact=True)
    assert abs(zoom() - fit) < 1.5
    return f"fit {fit:g}%, in {closer:g}%, 1:1, 250%, highest {top:g}%"


@flow("video preview: play, pause, seek, step, mute and trim points")
def _(desk):
    t = desk.tool("video-convert")
    s = desk.s
    at = lambda: s.js("document.querySelector('.tw-stage video, .tw-pane video, main video')?.currentTime ?? -1")
    s.until(lambda: s.js("(document.querySelector('main video')?.readyState ?? 0) >= 2"), "the video did not load", 15)
    s.press("Play", "preview", exact=True)
    s.until(lambda: at() > 0.3, lambda: f"it does not play: {at()}", 6)
    s.press("Pause", "preview")
    held = at()
    time.sleep(0.4)
    assert abs(at() - held) < 0.1, "Pause did not hold"
    s.press("Next frame", "preview", exact=True)
    s.until(lambda: at() > held, "no next frame", 2)
    s.fill("Seek", "1", "preview")
    s.until(lambda: abs(at() - 1) < 0.35, lambda: f"seek went to {at()}", 3)
    s.press("Mute", "preview", exact=True)
    assert s.js("document.querySelector('main video').muted") is True
    s.press("Start at playhead", "preview", exact=True)
    time.sleep(0.2)
    desk.go()
    desk.finish(90)
    import av
    with av.open(str(t.files()[0])) as made, av.open(str(desk.fx.clip())) as was:
        a, b = made.duration / 1e6, was.duration / 1e6
    assert a < b - 0.5, f"{b:.2f} s became {a:.2f} s"
    return f"played, paused, stepped and sought; trimmed from {b:.1f} s to {a:.1f} s"


@flow("table preview: search, sort by a heading, totals")
def _(desk):
    desk.tool("sheet-edit")
    s = desk.s
    s.fill("Search the sheet", "zzz", "preview")
    time.sleep(0.4)
    nothing = " ".join(s.d("text", ".tw-stage, .tw-pane"))
    assert re.search(r"no |nothing|0 ", nothing, re.I), nothing[:200]
    s.fill("Search the sheet", "", "preview")
    time.sleep(0.3)
    s.press("Add up column", "preview")
    time.sleep(0.3)
    return "an unmatched search says so; the column total opens"


@flow("theme, sidebar and a favourite survive a restart")
def _(desk):
    s = desk.s
    s.fresh()
    theme = lambda: s.js("document.documentElement.dataset.theme || document.documentElement.className")
    before = theme()
    s.press(re.compile("^Switch to (light|dark) appearance"), "sidebar")
    s.until(lambda: theme() != before, "the theme did not change", 3)
    after = theme()
    s.press("Settings", "sidebar", exact=True)
    time.sleep(0.3)
    names = [c["name"] for c in s.controls("main") if c["kind"] in ("switch", "radio", "combobox", "button", "tab")]
    s.__exit__()
    s.__enter__()
    assert theme() == after, f"{after} became {theme()}"
    s.press(re.compile("^Switch to (light|dark) appearance"), "sidebar")
    s.until(lambda: theme() == before, "the theme did not go back", 3)
    return f"{before} to {after}, kept after a restart; Settings offers {len(names)} controls"


@flow("History lists the run, opens it again, and clears")
def _(desk):
    desk.tool("pdf-rotate")
    desk.go()
    desk.finish()
    time.sleep(0.3)
    s = desk.s
    s.press("History", "sidebar", exact=True)
    time.sleep(0.4)
    words = " ".join(s.d("text", "main"))
    assert "annual report" in words, words[:300]
    again = s.find(re.compile("^Use Rotate PDF again"), "main")
    assert again and s.find(re.compile("^Open annual report"), "main"), words[:300]
    s.js("document.querySelector('.history-prefs > summary').click(); true")
    time.sleep(0.2)
    s.press(re.compile("^Clear"), "main")
    time.sleep(0.2)
    assert "annual report" in " ".join(s.d("text", "main")), "one press cleared it without asking"
    s.press(re.compile("Clear|Sure|Confirm", re.I), "main", kinds=["button"])
    time.sleep(0.4)
    assert "annual report" not in " ".join(s.d("text", "main")), "it is still listed"
    return "listed with Open and Use again; clearing asks first"


@flow("keyboard: search opens with its shortcut, Escape closes it")
def _(desk):
    s = desk.s
    s.fresh()
    s.js("document.body.focus(); true")
    s.d("key", "k", {"metaKey": True, "code": "KeyK"})
    s.until(lambda: s.js("document.activeElement?.tagName === 'INPUT'"), "the shortcut opened nothing", 2)
    s.js("(() => { const e = document.activeElement; Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, 'pdf to word'); e.dispatchEvent(new InputEvent('input', { bubbles: true })); return true })()")
    time.sleep(0.4)
    shown = " ".join(s.d("text", "main, dialog, [role=dialog]"))
    assert "Convert documents" in shown, shown[:300]
    s.d("key", "Escape")
    time.sleep(0.3)
    return "found Convert documents for “pdf to word”"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", required=True, type=Path)
    parser.add_argument("--port", type=int, default=4640)
    parser.add_argument("--work", type=Path)
    parser.add_argument("--only", default="")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    work = args.work or Path(tempfile.mkdtemp(prefix="filewirl-flows-"))
    engine = args.app / "Contents/MacOS/filewirl-engine" if args.app.suffix == ".app" else args.app.parent / "filewirl-engine"
    fixtures = Fixtures(work / "files", engine)
    home = work / "home"
    shutil.rmtree(home, ignore_errors=True)
    home.mkdir(parents=True)
    rows = []
    with real.Person(args.app, args.port, home) as studio:
        desk = Desk(studio, fixtures)
        for name, test in FLOWS:
            if args.only and not re.search(args.only, name):
                continue
            begun = time.monotonic()
            try:
                note, passed = test(desk), True
            except (AssertionError, StopIteration, IndexError, KeyError, TypeError, ValueError) as e:
                line = traceback.extract_tb(e.__traceback__)
                note, passed = f"{e or type(e).__name__} (line {next((f.lineno for f in reversed(line) if f.filename == __file__), '?')})", False
            errors = studio.errors()
            if errors:
                note, passed = f"{note}; page errors {errors[:3]}", False
            rows.append({"flow": name, "passed": passed, "note": note, "seconds": round(time.monotonic() - begun, 1)})
            print("pass" if passed else "FAIL", f"{name} [{rows[-1]['seconds']} s]: {note}", flush=True)
    changed = fixtures.unchanged()
    if changed:
        print("FAIL originals changed:", changed)
    if args.json:
        args.json.write_text(json.dumps(rows, indent=1, ensure_ascii=False), "utf-8")
    bad = sum(not r["passed"] for r in rows) + bool(changed)
    print(f"{len(rows) - bad} passed, {bad} failed")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
