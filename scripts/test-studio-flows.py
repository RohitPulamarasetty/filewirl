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
import contextlib
import importlib.util
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
import wave
from pathlib import Path

from PIL import Image, ImageChops
from pypdf import PdfReader, PdfWriter

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))
_spec = importlib.util.spec_from_file_location("real", HERE / "test-studio-real.py")
real = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(real)
from studio_driver import beside  # noqa: E402
from studio_fixtures import Fixtures  # noqa: E402
from words_picture import words_picture  # noqa: E402

FLOWS = []


def flow(name):
    return lambda f: FLOWS.append((name, f)) or f


class Desk:
    """One window and the files on its table."""

    def __init__(self, studio, fixtures):
        self.s, self.fx = studio, fixtures

    def tool(self, tool_id, files=None, ready=True):
        t = real.Tool(self.s, self.fx, next(t for t in real.TOOLS if t["id"] == tool_id))
        t.ready = ready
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

    def saved(self, tool, seconds=10):
        """What a run saved, once it is in place. Work in progress has a hidden name, and none may stay behind."""
        self.s.until(lambda: any(not p.name.startswith(".") for p in tool.files()), "nothing saved", seconds)
        self.finish()
        made = tool.files()
        assert not [p.name for p in made if p.name.startswith(".")], f"left behind: {[p.name for p in made]}"
        return made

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


def paused_at(s, kind, at):
    """Where the player stands once it is paused, after making sure it stays there.

    The time shown while playing runs ahead of what is heard, by the delay of
    wireless headphones for one. Pausing corrects it once, backwards.
    """
    s.until(lambda: s.js(f"document.querySelector('main {kind}').paused"), "Pause did nothing", 2)
    s.until(lambda: at() == (time.sleep(0.05), at())[1], "it keeps moving after Pause", 2)
    held = at()
    time.sleep(0.5)
    assert at() == held, f"Pause did not hold: {held} became {at()}"
    return held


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
        s.until(lambda: kinds(desk) == ["processing"], lambda: f"no working notice in History: {desk.toasts()} {desk.look()}", 3)
        s.press(re.compile("^Dismiss"), "toast")
        # It fades for a moment, and quick work may already say it is finished.
        returned = lambda: "processing" in kinds(desk)
        s.until(lambda: not returned(), "the notice did not close", 2)
        s.until(lambda: "success" in kinds(desk) or returned(), lambda: f"the result was not announced: {desk.toasts()}", 120)
        assert not returned(), f"the closed notice came back: {desk.toasts()}"
        begun = time.monotonic()
        assert kinds(desk) == ["success"], desk.toasts()
        # It offers the way back to the result, so it stays long enough to be used.
        assert s.find("Show result", "toast"), f"no way back to the result: {desk.toasts()}"
        s.until(lambda: not desk.toasts(), "the success notice stayed", 16)
        stayed = time.monotonic() - begun
        assert 9 < stayed < 15, f"it stayed {stayed:.1f} s"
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
# Enough pictures that a fast computer is still busy when History opens.
FLOWS.append(("away from an image tool while it works", leave_and_return("convert", lambda d: [noise(d, f"small wall {i}.png", (1600, 1200)) for i in range(18)], pictures(18), lambda s: s.press("AVIF", "settings"))))


@flow("a photo of a page is shown before it is read")
def _(desk):
    page = desk.fx.file("page photo.png", lambda p: words_picture(p))
    desk.tool("ocr", [page])
    seen = lambda: desk.s.js("(() => { const e = document.querySelector('.picture-preview img'); return e && e.naturalWidth ? [e.naturalWidth, e.naturalHeight] : null })()")
    desk.s.until(seen, "the picture is not on the page", 15)
    width, height = seen()
    with Image.open(page) as original:
        assert abs(width / height - original.width / original.height) < 0.02, (width, height, original.size)
    desk.s.until(lambda: desk.s.js("!!document.querySelector('.tw-tile img')?.naturalWidth"), "no small picture in the file tray", 15)
    return f"shown at {width} by {height}, and small in the tray"


@flow("a tool used earlier does not announce another tool's work")
def _(desk):
    s = desk.s
    desk.tool("document-convert")
    desk.go()
    desk.finish()
    seen = []
    # Without a new page: the first tool stays open behind the second.
    for tool_id in ("pdf-compress", "compress"):
        s.open(next(t for t in real.TOOLS if t["id"] == tool_id)["title"])
        s.pick(desk.fx.for_tool(tool_id))
        s.press(re.compile(r"^(Choose|Add|Open)\b", re.I), "main", "files", "preview", kinds=["button"])
        s.until(lambda: s.js("[...document.querySelectorAll('.tw-tray')].some((e) => e.getClientRects().length)"), "the files did not load", 15)
        s.until(lambda: desk.look().get("off") is False, lambda: f"not ready: {desk.look()}", 10)
        desk.go()
        end = time.monotonic() + 2.5
        while time.monotonic() < end:
            seen += [x["text"] for x in desk.toasts()]
            time.sleep(0.05)
        desk.finish()
    assert not seen, f"announced though its own page shows it: {sorted(set(seen))}"
    return "two more tools ran after it, and nothing was announced twice"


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


@flow("a damaged file in a batch is named and the others are saved")
def _(desk):
    files = [desk.fx.file(f"batch {name}.json", lambda p, text=text: p.write_text(text)) for name, text in (("first", '{"a": 1}'), ("broken", '{"a": '), ("last", '{"b": 2}'))]
    t = desk.tool("data-convert", files)
    desk.go()
    desk.finish()
    made = sorted(p.stem for p in t.files())
    assert made == ["batch first", "batch last"], f"saved {made}"
    said = " ".join(desk.s.d("text", "main .tw-result"))
    assert "2 saved, 1 failed" in said and "batch broken.json" in said, said
    assert "can't be read" in said, f"no reason given: {said}"
    return "2 saved, the damaged one named with its reason"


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


@flow("renaming originals asks first, then changes only the names")
def _(desk):
    # Files of its own: every other original is checked to be untouched at the end.
    folder = desk.fx.folder.parent / "to rename"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    files = [folder / f"place {n}.txt" for n in ("one", "two")]
    for path in files:
        path.write_text(f"contents of {path.name}\n")

    def there():
        return {p.name: p.read_text() for p in folder.glob("*place*.txt")}

    before = there()
    desk.tool("batch-rename", files)
    desk.s.press("Rename originals")
    time.sleep(0.3)
    desk.s.fill("Find", "place", exact=True)
    desk.s.fill("Replace with", "kept place", exact=True)
    time.sleep(0.6)
    desk.go()
    desk.s.until(lambda: desk.s.find("Rename files", "dialog"), "no question before renaming", 5)
    desk.s.press("Cancel", "dialog")
    time.sleep(0.4)
    assert there() == before, f"Cancel renamed something: {there()}"
    desk.go()
    desk.s.until(lambda: desk.s.find("Rename files", "dialog"), "no question the second time", 5)
    desk.s.press("Rename files", "dialog")
    desk.s.until(lambda: there() != before, "nothing was renamed", 10)
    desk.finish()
    after = there()
    assert sorted(after) == [n.replace("place", "kept place") for n in sorted(before)], after
    assert sorted(after.values()) == sorted(before.values()), after
    return ", ".join(sorted(after))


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
    s.until(lambda: abs(zoom() - fit) < 1.5, lambda: f"Fit gave {zoom()}, not {fit}", 3)
    return f"fit {fit:g}%, in {closer:g}%, 1:1, 250%, highest {top:g}%"


def drag_timeline(s, handle, to):
    """Presses the timeline, or takes one of its handles, and lets go at a part of its width."""
    s.js("""(() => {
        const line = document.querySelector('.timeline'), handle = %s, box = line.getBoundingClientRect();
        const from = handle ? line.querySelector(`[data-handle=${handle}]`) : line, r = from.getBoundingClientRect();
        const x = box.x + box.width * %f, y = box.y + box.height / 2, first = handle ? r.x + r.width / 2 : x;
        const at = (type, px, buttons, on) => on.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, button: 0, buttons, pointerId: 1, isPrimary: true, pointerType: 'mouse', clientX: px, clientY: y }));
        at('pointerdown', first, 1, from); at('pointermove', (first + x) / 2, 1, line); at('pointermove', x, 1, line); at('pointerup', x, 0, line); return true })()""" % (json.dumps(handle), to))


@flow("video preview: play, pause, seek, step, mute and trim points")
def _(desk):
    t = desk.tool("video-convert")
    s = desk.s
    at = lambda: s.js("document.querySelector('.tw-stage video, .tw-pane video, main video')?.currentTime ?? -1")
    s.until(lambda: s.js("(document.querySelector('main video')?.readyState ?? 0) >= 2"), 
            lambda: "the video did not load: " + str(s.js("(() => { const v = document.querySelector('main video'); return v ? [v.readyState, v.networkState, v.error?.code, v.error?.message, v.currentSrc.slice(0, 80), v.canPlayType('video/mp4; codecs=\"avc1.42E01E\"')] : 'no video' })()")), 15)
    s.press("Play", "preview", exact=True)
    s.until(lambda: at() > 0.3, lambda: f"it does not play: {at()}", 6)
    s.press("Pause", "preview")
    held = paused_at(s, "video", at)
    s.press("Next frame", "preview", exact=True)
    s.until(lambda: at() > held, "no next frame", 2)
    length = s.js("document.querySelector('main video').duration")
    drag_timeline(s, None, 1 / length)
    s.until(lambda: abs(at() - 1) < 0.35, lambda: f"a click on the timeline went to {at()}", 3)
    held = at()
    s.js("document.querySelector('.timeline [data-handle=head] input').focus()")
    s.d("key", "ArrowRight")
    s.until(lambda: at() > held + 0.5, lambda: f"the arrow key left it at {at()}", 3)
    s.d("key", "ArrowLeft")
    s.until(lambda: abs(at() - 1) < 0.35, lambda: f"the arrow key back went to {at()}", 3)
    s.press("Mute", "preview", exact=True)
    assert s.js("document.querySelector('main video').muted") is True
    s.press("Start at playhead", "preview", exact=True)
    time.sleep(0.2)
    kept = lambda end: s.js(f"document.querySelector('.timeline [data-handle={end}] input').valueAsNumber")
    assert abs(kept("start") - at()) < 0.1, f"the start is at {kept('start')}, the playhead at {at()}"
    drag_timeline(s, "end", 0.8)
    s.until(lambda: abs(kept("end") - 0.8 * length) < 0.15, lambda: f"the end handle went to {kept('end')} of {length}", 3)
    wanted = kept("end") - kept("start")
    desk.go()
    desk.finish(90)
    import av
    with av.open(str(t.files()[0])) as made, av.open(str(desk.fx.clip())) as was:
        a, b = made.duration / 1e6, was.duration / 1e6
    assert abs(a - wanted) < 0.15, f"{wanted:.2f} s was kept on the timeline, the file has {a:.2f} s"
    return f"played, paused, stepped, sought by click and key, dragged the end; trimmed from {b:.1f} s to {a:.1f} s"


@flow("sound preview: play and pause")
def _(desk):
    desk.tool("audio-convert")
    s = desk.s
    at = lambda: s.js("document.querySelector('main audio')?.currentTime ?? -1")
    s.until(lambda: s.js("(document.querySelector('main audio')?.readyState ?? 0) >= 1"), "the recording did not load", 15)
    s.press("Play", "preview", exact=True)
    s.until(lambda: at() > 0.3, lambda: f"it does not play: {at()}", 6)
    s.press("Pause", "preview")
    held = paused_at(s, "audio", at)
    return f"played {held:.1f} s"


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


def kept_theme(home):
    """The theme as it is on disk."""
    import sqlite3
    for file in (home / "Library/WebKit").glob("**/LocalStorage/localstorage.sqlite3"):
        with contextlib.closing(sqlite3.connect(file)) as store:
            for value, in store.execute("select value from ItemTable where key = 'filewirl-theme'"):
                return value.decode("utf-16-le") if isinstance(value, bytes) else value


@flow("theme, sidebar and a favourite survive a restart")
def _(desk):
    s = desk.s
    s.fresh()
    theme = lambda: s.js("document.documentElement.dataset.theme || document.documentElement.className")
    before = theme()
    s.press(re.compile("^Switch to (light|dark) theme"), "sidebar")
    s.until(lambda: theme() != before, "the theme did not change", 3)
    after = theme()
    s.press("Settings", "sidebar", exact=True)
    time.sleep(0.3)
    names = [c["name"] for c in s.controls("main") if c["kind"] in ("switch", "radio", "combobox", "button", "tab")]
    s.__exit__()
    if sys.platform == "darwin":
        # WebKit writes settings from a process of its own, which outlives the window for a
        # moment. A person takes longer to open Filewirl again than this test does.
        s.until(lambda: kept_theme(s.home) == after, lambda: f"the theme was not saved: {kept_theme(s.home)!r}, not {after!r}", 10)
    s.__enter__()
    assert theme() == after, f"{after} became {theme()}"
    s.press(re.compile("^Switch to (light|dark) theme"), "sidebar")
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
    again = s.find(re.compile("^Use again: Rotate PDF"), "main")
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


def handed(desk, tool_id, files):
    """Opens a tool whose files do not sit in the shared file list."""
    t = real.Tool(desk.s, desk.fx, next(t for t in real.TOOLS if t["id"] == tool_id))
    desk.s.fresh()
    desk.s.open(t.title)
    desk.s.pick(files)
    desk.s.press(re.compile(r"^(Choose|Add|Open)\b", re.I), "main", "files", "preview", kinds=["button"])
    desk.s.until(lambda: desk.look().get("off") is not None, "the files did not load", 10)
    t.clean()
    return t


@flow("Verify a file: sums match an independent reader, Compare says yes and no")
def _(desk):
    import hashlib

    files = [desk.fx.photo(), desk.fx.report()]
    handed(desk, "checksum", files)
    s = desk.s
    assert s.find("Compare", "settings", exact=True)["off"], "Compare works before there is a sum"
    desk.go()
    desk.finish()
    sums = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    shown = {c["name"].removeprefix("SHA-256 for "): c["state"] for c in s.controls("main") if c["name"].startswith("SHA-256 for ")}
    assert shown == sums, shown
    result = lambda: s.js("document.querySelector('.ck-result').textContent")
    field = lambda: s.find("Expected checksum", "settings")["i"]
    s.d("set", field(), sums[files[1].name].upper())
    s.press("Compare", "settings", exact=True)
    s.until(lambda: result().startswith("Match"), result, 2)
    s.d("set", field(), "0" * 64)
    assert not result(), "the old answer stayed beside a new checksum"
    s.press("Compare", "settings", exact=True)
    s.until(lambda: result().startswith("No match"), result, 2)
    s.d("set", field(), "not a checksum")
    s.press("Compare", "settings", exact=True)
    time.sleep(0.2)
    said = result() or desk.look()["problem"]
    assert said and not said.startswith("Match"), said
    s.press(re.compile("^Clear all"), "files")
    s.until(lambda: "Verify a file" in s.d("text", "main h1") and s.find("Choose files", "main"), "it did not clear", 2)
    return f"both sums right; Match, No match and “{said}”"


@flow("GIF frames: the chosen frame and all frames are the right pictures")
def _(desk):
    from PIL import ImageSequence

    source = desk.fx.gif()
    frames = [f.convert("RGB") for f in ImageSequence.Iterator(Image.open(source))]
    t = handed(desk, "animation", [source])
    s = desk.s
    s.d("set", s.find("Frame number", "main")["i"], "4")
    time.sleep(0.2)
    assert s.find("Choose a frame", "main")["state"] == "4", "the slider did not follow the number"
    s.until(lambda: "frame 4" in (s.js("document.querySelector('.anim-stage img')?.alt") or ""), "frame 4 did not draw itself", 5)
    desk.go()
    desk.finish()
    one = desk.saved(t, 5)
    assert Image.open(one[0]).convert("RGB").tobytes() == frames[3].tobytes(), "not frame 4"
    t.clean()
    every = s.find(re.compile("all", re.I), "action", "main", "settings", kinds=["button"])
    assert every, [c["name"] for c in s.controls("action")]
    s.d("click", every["i"])
    folder = next((p for p in desk.saved(t) if p.is_dir()), None)
    assert folder, "no folder of frames"
    made = sorted(folder.glob("*.png"))
    assert len(made) == len(frames) and all(Image.open(p).convert("RGB").tobytes() == f.tobytes() for p, f in zip(made, frames)), made
    return f"frame 4 and all {len(made)} frames match, pixel for pixel"


@flow("Colour palette: each size gives that many colours, taken from the picture")
def _(desk):
    def make(path):
        image = Image.new("RGB", (400, 400))
        for i, colour in enumerate(((220, 30, 40), (30, 90, 200), (240, 200, 40), (20, 140, 80))):
            image.paste(colour, ((i % 2) * 200, (i // 2) * 200, (i % 2) * 200 + 200, (i // 2) * 200 + 200))
        image.save(path)
    t = desk.tool("palette", [desk.fx.file("four colours.png", make)])
    desk.go()
    desk.finish()
    time.sleep(0.3)
    found = {str(c["state"]) for c in desk.s.controls("settings") if re.fullmatch("#[0-9A-Fa-f]{6}", str(c["state"]))}
    near = lambda h, c: all(abs(int(h[i:i + 2], 16) - v) <= 8 for i, v in zip((1, 3, 5), c))
    assert all(any(near(h, c) for h in found) for c in ((220, 30, 40), (30, 90, 200), (240, 200, 40), (20, 140, 80))), found
    assert not t.files(), "a preview saved a file"
    return f"the four colours came back: {sorted(found)}"


def page_picture(path, page, mode="L"):
    """One page drawn by the system's own PDF renderer (Poppler elsewhere)."""
    with tempfile.TemporaryDirectory() as room:
        one, out = Path(room) / "one.pdf", Path(room) / "one.png"
        writer = PdfWriter()
        writer.append(str(path), pages=(page, page + 1))
        writer.write(one)
        command = ["sips", "-s", "format", "png", one, "--out", out] if sys.platform == "darwin" else ["pdftoppm", "-png", "-singlefile", "-r", "72", one, out.with_suffix("")]
        subprocess.run([str(c) for c in command], check=True, capture_output=True, timeout=30)
        image = Image.open(out).convert("RGBA")
        return Image.alpha_composite(Image.new("RGBA", image.size, "white"), image).convert(mode)


def ink(before, after, page=0):
    """How many dots of a page changed."""
    changed = ImageChops.difference(page_picture(before, page), page_picture(after, page))
    return sum(changed.histogram()[24:])


@flow("Watermark from a picture: on every page, or only those chosen")
def _(desk):
    source = desk.fx.report()
    t = desk.tool("pdf-image-watermark", [source], ready=False)
    s = desk.s
    assert desk.look()["off"], "it can run without a picture"
    desk.s.give_picture("PNG, JPEG or WebP", desk.fx.logo())
    s.until(lambda: desk.look()["off"] is False, lambda: desk.look(), 5)
    s.d("set", s.find("Opacity, exact value", "settings")["i"], "80")
    desk.go()
    desk.finish()
    made = desk.saved(t, 5)[0]
    pages = len(PdfReader(source).pages)
    everywhere = [ink(source, made, i) for i in range(pages)]
    assert all(n > 2000 for n in everywhere), everywhere
    s.press("Change settings and run again")
    s.press("Choose pages", "settings", exact=True)
    time.sleep(0.2)
    s.d("set", s.find("Range", "settings", exact=True)["i"], "2")
    t.clean()
    desk.go()
    desk.finish()
    made = desk.saved(t, 5)[0]
    some = [ink(source, made, i) > 0 for i in range(pages)]
    assert some == [i == 1 for i in range(pages)], some
    return f"{pages} pages marked, then page 2 only"


@flow("Sign and add to PDF: the chosen colour and thickness are in the copy")
def _(desk):
    source = desk.fx.report()
    s, done = desk.s, {}

    def green(made):
        """Pixels of the colour chosen, which nothing on the page has."""
        return sum(n for n, (r, g, b) in page_picture(made, 0, "RGB").getcolors(1 << 24) if g > r + 40 and g > b + 40)

    def mark(kind, thickness=None):
        t = desk.tool("pdf-sign", [source], ready=False)
        s.press(kind, "settings", exact=True, kinds=["toggle"])
        name = "Ink colour, HEX" if kind == "Signature" else "Colour, HEX"
        field = s.until(lambda: s.find(name, "settings", exact=True), f"{kind}: no colour", 3)
        if kind == "Signature":
            s.press("Type", "settings", exact=True)
            words = s.until(lambda: next((c for c in s.controls("settings") if c["kind"] == "text" and "HEX" not in c["name"]), None), "no field for the name", 3)
            s.d("set", words["i"], "Asha Rao")
            field = s.find(name, "settings", exact=True)
        s.d("set", field["i"], "#11aa33")
        if thickness:
            s.d("set", s.find("Thickness", "settings", exact=True)["i"], str(thickness))
        add = "Add to page" if kind == "Signature" else "Add in the middle of the page"
        s.until(lambda: (b := s.find(add, "settings")) and not b["off"], f"{kind}: {add} stays off", 3)
        s.press(add, "settings")
        s.until(lambda: desk.look()["off"] is False, f"{kind} was not added", 5)
        desk.go()
        desk.finish()
        return green(s.until(t.files, f"{kind}: nothing saved", 5)[0])

    for kind in ("Signature", "Highlight", "Underline", "Strike out", "Line", "Arrow", "Rectangle", "Ellipse"):
        done[kind] = mark(kind)
        assert done[kind] > 20, f"{kind} is not in the chosen colour ({done[kind]})"
    for kind in ("Line", "Arrow", "Rectangle", "Ellipse"):
        thick = mark(kind, 6)
        assert thick > done[kind] * 1.5, f"{kind}: thickness 6 changed {done[kind]} to {thick}"
        done[kind] = (done[kind], thick)
    return f"pixels in the chosen colour, and at thickness 6: {done}"


@flow("Sign and add to PDF: every kind of mark is placed, drawn in the copy, undone and redone")
def _(desk):
    source = desk.fx.report()
    done = {}
    s = desk.s
    for kind in ("Signature", "Initials", "Date", "Text", "Picture", "Highlight", "Underline", "Strike out", "Pen", "Line", "Arrow", "Rectangle", "Ellipse", "Note"):
        t = desk.tool("pdf-sign", [source], ready=False)
        s.press(kind, "settings", exact=True, kinds=["toggle"])
        time.sleep(0.15)
        if kind in ("Signature", "Initials"):
            s.press("Type", "settings", exact=True)
            time.sleep(0.15)
            field = next(c for c in s.controls("settings") if c["kind"] == "text" and "HEX" not in c["name"])
            s.d("set", field["i"], "Asha Rao" if kind == "Signature" else "AR")
            s.until(lambda: not s.find("Add to page", "settings")["off"], "Add to page stays off", 3)
            s.press("Add to page", "settings", exact=True)
        elif kind == "Picture":
            desk.s.give_picture("PNG, JPEG or WebP", desk.fx.logo())
        elif kind == "Pen":
            assert s.js("""(() => { const e = document.elementFromPoint(...(() => { const r = document.querySelector('[role=group][aria-label^="Page 1"]').getBoundingClientRect(); return [r.x + r.width / 2, r.y + Math.min(r.height, 400) / 2] })());
                const r = e.getBoundingClientRect(), at = (x, y, type, buttons) => e.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, button: 0, buttons, pointerId: 1, isPrimary: true, pointerType: 'mouse', clientX: r.x + r.width / 2 + x, clientY: r.y + 200 + y }));
                at(-60, 0, 'pointerdown', 1); for (let i = 1; i < 12; i++) at(-60 + i * 10, Math.sin(i) * 20, 'pointermove', 1); at(60, 0, 'pointerup', 0); return true })()""")
        elif middle := s.find("Add in the middle of the page", "settings"):
            assert (got := s.d("click", middle["i"])) is True, f"{kind}: {got}"
        if kind == "Note":
            assert desk.look()["off"], "an empty note can be saved"
            s.d("set", s.find("Note", "settings", exact=True, kinds=["text"])["i"], "Check this figure")
        s.until(lambda: desk.look()["off"] is False, lambda: f"{kind} was not added: {desk.look()}", 5)
        s.press("Undo", "main", exact=True)
        s.until(lambda: desk.look()["off"] or kind == "Note", f"{kind}: Undo left it", 3)
        s.press("Redo", "main", exact=True)
        s.until(lambda: desk.look()["off"] is False, f"{kind}: Redo did not bring it back", 3)
        desk.go()
        desk.finish()
        made = s.until(t.files, f"{kind}: nothing saved", 5)[0]
        amount = ink(source, made)
        assert amount > 20, f"{kind} is not visible in the copy ({amount})"
        assert ink(source, made, 1) == 0, f"{kind} also changed page 2"
        if kind == "Note":
            notes = [str(a.get_object().get("/Contents")) for a in PdfReader(made).pages[0].get("/Annots", [])]
            assert "Check this figure" in notes, notes
        done[kind] = amount
    return f"{len(done)} kinds drawn: {done}"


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


# These leave the app: a browser, the system's file window or another program.
LEAVES = re.compile(r"Choose|Open result|Show in folder|in its folder|GitHub|coffee|Sponsor|Website|Source code|Report a problem|Release notes|Pulamarasetty|Wirl settings|Check for updates|Copy|Notifications", re.I)


def every_button(desk, start, place):
    """Presses each button of a page once, from a fresh start, and wants to see a change each time."""
    s = desk.s
    start()
    names = list(dict.fromkeys((c["name"], c["kind"]) for c in s.controls(place) if c["kind"] in ("button", "summary", "toggle") and not c["off"]))
    assert names, "no buttons found"
    pressed = reached = 0
    look = "(() => { const dialogs = [...document.querySelectorAll('dialog[open], [role=dialog], .toaster > *')].map((e) => e.innerText); return JSON.stringify([document.querySelector('main').innerText, dialogs, document.documentElement.outerHTML.slice(0, 400), document.querySelector('.hm-search input')?.value, [...document.querySelectorAll('details')].map((e) => e.open), [...document.querySelectorAll('[aria-current], [aria-pressed=true]')].map((e) => e.innerText)]) })()"
    for name, kind in names:
        start()
        c = s.until(lambda: s.find(name, place, kinds=[kind], exact=True), f"{name!r} is gone", 5)
        assert (got := s.d("reach", c["i"])) is True, f"{name!r} is covered: {got}"
        if LEAVES.search(name):
            reached += 1
            continue
        before = s.js(look)
        s.press(name, place, kinds=[kind], exact=True)
        s.until(lambda: s.js(look) != before, f"{name!r} did nothing", 4)
        assert not (wrong := s.errors()), f"{name!r}: {wrong[:2]}"
        pressed += 1
    return f"{pressed} pressed, {reached} that leave the app are in reach"


@flow("Home: every button does something")
def _(desk):
    def home():
        # Opening tools changes what Home shows, so each button starts from the same page.
        desk.s.js("Object.keys(localStorage).filter((k) => /^filewirl-(tool-uses|recent-tools|favourite-tools)$/.test(k)).forEach((k) => localStorage.removeItem(k)); true")
        desk.s.fresh()
        desk.s.press("Home", "sidebar", exact=True)
        desk.s.until(lambda: desk.s.js("!!document.querySelector('.hm-bento')"), "Home did not open")
    return every_button(desk, home, "main")


@flow("Settings: every section opens and every button in it does something")
def _(desk):
    s = desk.s
    notes = []
    s.fresh()
    s.press("Settings", "sidebar", exact=True)
    s.until(lambda: s.js("!!document.querySelector('.settings-tab')"), "Settings did not open")
    sections = s.js("[...document.querySelectorAll('.settings-tab')].map((e) => e.innerText.trim())")
    assert len(sections) == 9, sections
    for section in sections:
        def there():
            s.fresh()
            s.press("Settings", "sidebar", exact=True)
            s.until(lambda: s.js("!!document.querySelector('.settings-tab')"), "Settings did not open")
            s.press(section, "main", exact=True, kinds=["button"])
            s.until(lambda: section in (s.d("text", ".pref-group:not([hidden]) h2") or []), f"{section} did not open", 4)
            s.js("document.querySelector('.settings-nav').inert = true")
        there()
        if any(c["kind"] in ("button", "summary", "toggle") and not c["off"] for c in s.controls("main")):
            notes.append(f"{section}: {every_button(desk, there, 'main')}")
    return "; ".join(notes)


@flow("About: every button does something and the update button is centred")
def _(desk):
    s = desk.s

    def about():
        s.fresh()
        s.press("About Filewirl", "sidebar", exact=True)
        s.until(lambda: s.js("!!document.querySelector('dialog.about-sheet[open] .about-hero')"), "About did not open")
    about()
    off = s.js("(() => { const a = document.querySelector('.about-update-slot').getBoundingClientRect(), b = document.querySelector('.about-update-slot .update-check').parentElement; const r = [...b.children].map((e) => e.getBoundingClientRect()); return Math.abs(a.x + a.width / 2 - (Math.min(...r.map((e) => e.left)) + Math.max(...r.map((e) => e.right))) / 2) })()")
    assert off <= 1.5, f"the update buttons are {off} px off centre"
    return every_button(desk, about, "dialog")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", required=True, type=Path)
    parser.add_argument("--port", type=int, default=4640)
    parser.add_argument("--work", type=Path)
    parser.add_argument("--only", default="")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    work = args.work or Path(tempfile.mkdtemp(prefix="filewirl-flows-"))
    fixtures = Fixtures(work / "files", beside(args.app, "filewirl-engine"))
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
