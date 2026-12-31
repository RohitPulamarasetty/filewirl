#!/usr/bin/env python3
"""Presses every action Wirl offers, for every kind of file, in the installed app.

    test-wirl-actions.py --app STUDIO --shots DIR [--json FILE] [--part 1/3]

A row opens `studio --wirl FILES` as a file manager does, reads the wheel, and
presses one action by its number. A quick action must save a file that another
library can read, beside the original, without opening Studio. An action that
ends in "…" must open the right Studio tool with the files in it and save
nothing. Originals must stay the same. Uses the account's own settings folder,
so run it only on a disposable machine.
"""
import argparse
import json
import runpy
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import wave
import zipfile
from fractions import Fraction
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--app", required=True)
parser.add_argument("--shots", type=Path, required=True)
parser.add_argument("--json", type=Path)
parser.add_argument("--part", default="1/1")
parser.add_argument("--only")
options = parser.parse_args()
options.shots.mkdir(parents=True, exist_ok=True)

import av
import numpy
import openpyxl
from docx import Document
from PIL import Image
from pptx import Presentation
from pypdf import PdfReader, PdfWriter

# The window drivers of test-desktop-ui.py, without its checks.
here = Path(__file__).resolve().parent
source = (here / "test-desktop-ui.py").read_text("utf-8").split("\ndriver = None if WINDOWS")[0]
sys.path.insert(0, str(here))
sys.argv = ["test-desktop-ui.py", "--app", options.app, "--shots", str(options.shots)]
ui = {"__file__": str(here / "test-desktop-ui.py"), "__name__": "desktop_ui"}
exec(compile(source, "test-desktop-ui.py", "exec"), ui)
WINDOWS = ui["WINDOWS"]
Window = ui["WebView2Window"] if WINDOWS else ui["Window"]

made = Path(tempfile.mkdtemp(prefix="wirl-fixtures-"))


def picture(name, size=(320, 200), **how):
    base = Image.effect_noise(size, 40).convert(how.pop("mode", "RGB"))
    base.save(made / name, **how)
    return name


def sound(name, codec=None, seconds=2, rate=44100):
    tone = (numpy.sin(numpy.arange(seconds * rate) * 440 * 2 * numpy.pi / rate) * 12000).astype("int16")
    if name.endswith(".wav"):
        with wave.open(str(made / name), "wb") as file:
            file.setnchannels(1), file.setsampwidth(2), file.setframerate(rate)
            file.writeframes(tone.tobytes())
        return name
    with av.open(str(made / name), "w") as box:
        stream = box.add_stream(codec, rate=rate)
        stream.layout = "mono"
        frame = av.AudioFrame.from_ndarray(tone.reshape(1, -1), format="s16", layout="mono")
        frame.sample_rate = rate
        for part in av.AudioResampler(stream.format, "mono", rate, frame_size=stream.codec_context.frame_size or 1024).resample(frame):
            for packet in stream.encode(part):
                box.mux(packet)
        for packet in stream.encode():
            box.mux(packet)
    return name


def film(name, with_sound=True, codec="libx264", audio="aac"):
    with av.open(str(made / name), "w") as box:
        video = box.add_stream(codec, rate=24)
        video.width, video.height, video.pix_fmt = 320, 240, "yuv420p"
        track = box.add_stream(audio, rate=48000) if with_sound else None
        if track:
            track.layout = "stereo"
        for n in range(48):
            grey = numpy.full((240, 320, 3), (n * 5 % 255, 80, 160), dtype="uint8")
            for packet in video.encode(av.VideoFrame.from_ndarray(grey, format="rgb24")):
                box.mux(packet)
        for packet in video.encode():
            box.mux(packet)
        if track:
            tone = (numpy.sin(numpy.arange(96000) / 20) * 9000).astype("int16")
            frame = av.AudioFrame.from_ndarray(numpy.repeat(tone, 2).reshape(1, -1), format="s16", layout="stereo")
            frame.sample_rate = 48000
            frame.time_base = Fraction(1, 48000)
            for part in av.AudioResampler(track.format, "stereo", 48000, frame_size=track.codec_context.frame_size or 960).resample(frame):
                for packet in track.encode(part):
                    box.mux(packet)
            for packet in track.encode():
                box.mux(packet)
    return name


def pdf(name, pages=3, password=None):
    writer = PdfWriter()
    for _ in range(pages):
        writer.add_blank_page(300, 400)
    if password:
        writer.encrypt(password)
    writer.write(made / name)
    return name


def text(name, body):
    (made / name).write_text(body, encoding="utf-8")
    return name


def archive(name, how="zip"):
    (made / "inside.txt").write_text("inside")
    if how == "zip":
        with zipfile.ZipFile(made / name, "w", zipfile.ZIP_DEFLATED) as box:
            box.write(made / "inside.txt", "folder/inside.txt")
    else:
        import tarfile
        with tarfile.open(made / name, "w:gz") as box:
            box.add(made / "inside.txt", "folder/inside.txt")
    return name


book = openpyxl.Workbook()
book.active.append(["name", "count"]), book.active.append(["pear", 3])
book.save(made / "book.xlsx")
letter = Document()
letter.add_paragraph("Dear reader")
letter.save(made / "letter.docx")
talk = Presentation()
talk.slides.add_slide(talk.slide_layouts[1]).shapes.title.text = "Hello"
talk.save(made / "talk.pptx")
whole = b"abc" * 1000
(made / "whole.bin.001").write_bytes(whole[:1500]), (made / "whole.bin.002").write_bytes(whole[1500:])
Image.new("P", (40, 40)).save(made / "moving.gif", save_all=True, append_images=[Image.new("P", (40, 40), n) for n in (1, 2, 3)], duration=80)
(made / "broken.pdf").write_bytes((made / pdf("tmp.pdf")).read_bytes()[:-180])
(made / "unknown.xyz").write_bytes(bytes(range(256)) * 8)
(made / "empty.txt").write_bytes(b"")

SELECTIONS = {
    "png": [picture("photo.png")],
    "jpeg": [picture("holiday.jpg", quality=92)],
    "webp": [picture("web.webp")],
    "transparent": [picture("glass.png", mode="RGBA")],
    "images": [picture("one.png"), picture("two.jpg"), picture("three.webp")],
    "svg": [text("drawing.svg", '<svg xmlns="http://www.w3.org/2000/svg" width="90" height="60"><rect width="90" height="60" fill="red"/></svg>')],
    "gif": ["moving.gif"],
    "pdf": [pdf("report.pdf")],
    "pdfs": [pdf("part a.pdf", 2), pdf("part b.pdf", 1)],
    "locked": [pdf("locked.pdf", 1, "secret")],
    "broken": ["broken.pdf"],
    "docx": ["letter.docx"],
    "txt": [text("notes.txt", "Some notes\nover two lines\n")],
    "txts": [text("first.txt", "one\n"), text("second.txt", "two\n")],
    "pptx": ["talk.pptx"],
    "csv": [text("table.csv", "name,count\npear,3\napple,4\n")],
    "csvs": [text("t1.csv", "name,count\npear,3\n"), text("t2.csv", "name,count\nfig,1\n")],
    "xlsx": ["book.xlsx"],
    "json": [text("data.json", '{"a":[1,2,{"b":null}]}')],
    "yaml": [text("data.yaml", "a: 1\nb: [2, 3]\n")],
    "zip": [archive("things.zip")],
    "targz": [archive("things.tar.gz", "tar")],
    "wav": [sound("tone.wav")],
    "mp3": [sound("song.mp3", "mp3")],
    "sounds": [sound("a.wav"), sound("b.wav")],
    "mp4": [film("phone.mp4")],
    "silent": [film("screen.mp4", with_sound=False)],
    "webm": [film("clip.webm", codec="libvpx-vp9", audio="libopus")],
    "srt": [text("film.srt", "1\n00:00:01,000 --> 00:00:02,000\nHello\n")],
    "video and sound": ["phone.mp4", "tone.wav"],
    "video and subtitles": ["phone.mp4", "film.srt"],
    "mixed": ["photo.png", "report.pdf", "tone.wav"],
    "parts": ["whole.bin.001", "whole.bin.002"],
    "unknown": ["unknown.xyz"],
    "empty": ["empty.txt"],
    "odd name": [picture("résumé 写真 😀 100% & it's [1].png")],
}
# What the name of a quick action promises about the file it saves.
ENDING = {"JPEG": ".jpg", "WebP": ".webp", "PNG": ".png", "Make PDF": ".pdf", "To PDF": ".pdf", "ZIP": ".zip", "To ZIP": ".zip",
          "To MP3": ".mp3", "To M4A": ".m4a", "To WAV": ".wav", "To FLAC": ".flac", "To MP4": ".mp4", "To GIF": ".gif", "Thumbnail": ".jpg",
          "To Word": ".docx", "Outline": ".docx", "Plain text": ".txt", "To Excel": ".xlsx", "To CSV": ".csv", "To JSON": ".json", "To YAML": ".yaml",
          "To SRT": ".srt", "To VTT": ".vtt", "Compress": ".pdf", "Repair": ".pdf"}


def readable(path, files):
    """Opens a result with something that is not Filewirl; returns what it saw."""
    if path.is_dir():
        inside = [p for p in path.rglob("*") if p.is_file()]
        assert inside, "an empty folder"
        return "; ".join(f"{p.relative_to(path)}: {readable(p, files)}" for p in inside[:4])
    kind = path.suffix.lower()
    assert path.stat().st_size, "an empty file"
    if kind in (".jpg", ".png", ".webp", ".gif"):
        with Image.open(path) as image:
            image.load()
            return f"{image.format} {image.size} {getattr(image, 'n_frames', 1)} frame(s)"
    if kind == ".pdf":
        return f"PDF, {len(PdfReader(path).pages)} page(s)"
    if kind == ".zip":
        with zipfile.ZipFile(path) as box:
            assert box.testzip() is None
            for item in files:
                if item.name in box.namelist():
                    assert box.read(item.name) == item.read_bytes(), f"{item.name} differs in the archive"
            return f"ZIP {sorted(box.namelist())}"
    if kind in (".mp3", ".m4a", ".wav", ".flac", ".mp4", ".webm"):
        with av.open(str(path)) as box:
            seen = [f"{s.type} {s.codec_context.name} {sum(1 for _ in box.decode(s)) if s is box.streams[0] else ''}".strip() for s in box.streams]
            assert box.duration and box.duration > 1_500_000, f"only {box.duration} µs long"
            return f"{seen} {box.duration / 1e6:.2f} s"
    if kind == ".xlsx":
        return f"XLSX {[row for row in openpyxl.load_workbook(path).active.iter_rows(values_only=True)][:3]}"
    if kind == ".docx":
        return f"DOCX {[p.text for p in Document(path).paragraphs][:3]}"
    if kind == ".json":
        return f"JSON {json.dumps(json.loads(path.read_text('utf-8')))[:80]}"
    return f"{kind} {path.read_bytes()[:60]!r}"


SHOWN = "return [...document.querySelectorAll('.seg')].map(s => s.getAttribute('aria-label'))"
rows = []


driver = None


def fresh_driver():
    """A driver of its own for every window: one whose app has quit keeps its only session."""
    global driver
    if WINDOWS:
        return
    if driver:
        driver.terminate()
        driver.wait(10)
        subprocess.run(["pkill", "-x", "WebKitWebDriver"])
        subprocess.run(["pkill", "-x", "filewirl-studio"])
    driver = subprocess.Popen(["tauri-driver", "--port", "4444"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    end = time.time() + 20
    while time.time() < end:
        try:
            with socket.create_connection(("127.0.0.1", 4444), 1):
                return
        except OSError:
            time.sleep(0.1)
    raise RuntimeError("tauri-driver did not start")


def open_wheel(files):
    fresh_driver()
    began = time.time()
    window = Window("--wirl", *files)
    end = time.time() + 45
    while not window.switch_to_window_with("More tools"):
        if time.time() > end:
            window.close()
            raise RuntimeError("the wheel never appeared")
        time.sleep(0.2)
    window.opened = time.time() - began
    return window


def place(names):
    folder = Path(tempfile.mkdtemp(prefix="wirl-row-"))
    for name in names:
        shutil.copyfile(made / name, folder / name)
    return folder, [folder / name for name in names]


def studio_shows(window, files, more):
    end, seen = time.time() + 40, ""
    while time.time() < end:
        for word in ("Studio", "Home", files[0].name):
            if window.switch_to_window_with(word):
                label = window.js("return window.__TAURI_INTERNALS__.metadata.currentWindow.label")
                seen = window.text()
                if label != "wirl" and (files[0].name in seen or re.search(rf"\b{len(files)} (images?|PDFs?|files?) selected", seen)):
                    return window.js(ui["VISIBLE_H1"])
        time.sleep(0.5)
    raise RuntimeError(f"Studio did not show the files; it said: {seen[:300]!r}")


def press(kind, names, number, title):
    folder, files = place(names)
    before = {p: p.read_bytes() for p in files}
    window = open_wheel(files)
    try:
        began = time.time()
        try:
            window.keys(str(number))
        except Exception as problem:
            if not any(word in str(problem) for word in ("no such window", "closed", "without a reply")):
                raise
        new = lambda: sorted(p for p in folder.iterdir() if p not in before)
        if title.endswith("…") or title == "More tools":
            heading = studio_shows(window, files, title == "More tools")
            assert not new(), f"it saved {new()}"
            result = f"Studio: {heading}"
        else:
            window.until("the end", "return [...document.querySelectorAll('.hub button')].some(b => b.textContent.trim() === 'Close')", 90)
            said = window.js("return document.querySelector('.hub').innerText").replace("\n", " | ")
            took = time.time() - began
            if kind == "broken" and title == "Compress":
                # The damaged file has nothing to gain, and the wheel says so.
                assert not new() and "Nothing was saved" in said, said
                return window.opened, f"refused: {said!r}"
            assert new(), f"nothing was saved; it said {said!r}"
            if title in ENDING:
                wrong = [p.name for p in new() if p.is_file() and p.suffix.lower() != ENDING[title]]
                assert not wrong, f"{title} saved {wrong}"
            result = f"{took:.1f} s, said {said!r}, saved {[p.name for p in new()]}: " + "; ".join(readable(p, files) for p in new()[:3])
            assert not [p for p in folder.iterdir() if p.name.startswith(".filewirl")], "a work file stayed"
        assert all(p.read_bytes() == body for p, body in before.items()), "an original changed"
        return window.opened, result
    except Exception:
        window.shot(f"{kind}-{number}-failed")
        raise
    finally:
        window.close()
        shutil.rmtree(folder, ignore_errors=True)


def running():
    import psutil
    return any(p.info["name"] in ("filewirl-studio", "filewirl-studio.exe") and p.info["status"] != psutil.STATUS_ZOMBIE
               for p in psutil.process_iter(["name", "status"]))


part, parts = map(int, options.part.split("/"))
try:
    for index, (kind, names) in enumerate(SELECTIONS.items()):
        if index % parts != part - 1 or (options.only and options.only != kind):
            continue
        folder, files = place(names)
        try:
            window = open_wheel(files)
            window.shot(f"wheel-{kind}")
            titles = window.js(SHOWN)
            # Escape ends an app that has only this wheel, and the driver's session with it.
            try:
                window.keys("Escape") if WINDOWS else window.keys("\ue00c")
            except Exception:
                pass
            end = time.time() + 15
            while running() and time.time() < end:
                time.sleep(0.2)
            gone = not running()
            window.close()
            assert gone, "Escape left the app running"
        except Exception as problem:
            rows.append({"files": kind, "action": "(open)", "status": "FAIL", "result": str(problem)[:600]})
            print("FAIL", kind, problem, flush=True)
            continue
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        print(f"-- {kind}: {titles}", flush=True)
        for number, title in enumerate(titles, 1):
            row = {"files": kind, "action": title}
            try:
                opened, result = press(kind, names, number, title)
                row |= {"status": "PASS", "opened_s": round(opened, 1), "result": result}
            except Exception as problem:
                row |= {"status": "FAIL", "result": f"{type(problem).__name__}: {problem}"[:700]}
            rows.append(row)
            print(row["status"], kind, "/", title, "->", row["result"], flush=True)
finally:
    if driver:
        driver.terminate()
    if WINDOWS:
        try:
            ui["webview_debugging"](None)
        except OSError:
            pass
    if options.json:
        options.json.write_text(json.dumps(rows, indent=1, ensure_ascii=False), encoding="utf-8")
bad = [r for r in rows if r["status"] != "PASS"]
print(f"\n{len(rows)} actions, {len(bad)} failed")
sys.exit(1 if bad or not rows else 0)
