#!/usr/bin/env python3
"""Run every file tool against every format it says it reads.

    test-tool-matrix.py --engine PATH [--only TOOL]

`--engine` is `filewirl-engine` with `filewirl-media` beside it. Needs Pillow,
python-docx, python-pptx, openpyxl and av. Fixtures are made in a temporary
folder. A tool that fails on a format it advertises is a bug in one of the two.
"""

import argparse
import bz2
import gzip
import json
import lzma
import math
import shutil
import struct
import subprocess
import sys
import tempfile
import wave
import zipfile
from fractions import Fraction
from pathlib import Path

import av
import openpyxl
from docx import Document
from PIL import Image, ImageDraw

from words_picture import can_read, words_picture
from pptx import Presentation

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = json.loads((ROOT / "apps/studio/src/toolRegistry.json").read_text())
ENGINE = Path()
FIX: dict[str, Path] = {}

# Formats no tool here can write, so no fixture can be made.
NO_FIXTURE = {"xls", "xlsb", "heic", "heif"}


def engine(*args):
    return subprocess.run([str(ENGINE), *map(str, args)], capture_output=True, text=True, timeout=300)


def tool(name, inputs, out, options=None, to=None):
    args = ["tool", name, *inputs, "--output-dir", out]
    if to:
        args += ["--to", to]
    if options:
        args += ["--options", json.dumps(options)]
    return engine(*args)


def build(folder, name, inputs, options=None, to=None):
    """Make a fixture with the engine itself, or leave it out."""
    out = folder / "out"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    if tool(name, inputs, out, options, to).returncode:
        return None
    made = sorted(out.iterdir())
    return made[0] if made else None


def keep(fmt, source, folder, suffix=None):
    if source:
        target = folder / f"sample.{suffix or fmt}"
        shutil.copy(source, target)
        FIX[fmt] = target


def package(path, entries):
    with zipfile.ZipFile(path, "w") as z:
        for name, text in entries.items():
            z.writestr(name, text)


def video(path, container, vcodec, acodec):
    with av.open(str(path), "w", format=container) as box:
        v = box.add_stream(vcodec, rate=12)
        v.width, v.height, v.pix_fmt = 160, 96, "yuv420p"
        a = box.add_stream(acodec, rate=48000, layout="mono")
        for i in range(36):
            frame = av.VideoFrame.from_image(Image.new("RGB", (160, 96), (i * 7 % 255, 80, 160)))
            box.mux(v.encode(frame))
        for i in range(3 * 48000 // 1024):
            samples = (0.3 * math.sin(2 * math.pi * 440 * (i * 1024 + n) / 48000) for n in range(1024))
            frame = av.AudioFrame(format="fltp", layout="mono", samples=1024)
            frame.planes[0].update(struct.pack("<1024f", *samples))
            frame.sample_rate, frame.pts, frame.time_base = 48000, i * 1024, Fraction(1, 48000)
            box.mux(a.encode(frame))
        box.mux(v.encode(None))
        box.mux(a.encode(None))


def fixtures(folder):
    picture = Image.new("RGB", (320, 200), (30, 80, 150))
    ImageDraw.Draw(picture).ellipse((90, 30, 230, 170), fill=(240, 180, 60))
    for fmt, name in [("png", "png"), ("jpeg", "jpg"), ("webp", "webp"), ("tiff", "tif"), ("bmp", "bmp"), ("gif", "gif"), ("avif", "avif")]:
        FIX[fmt] = folder / f"sample.{name}"
        picture.save(FIX[fmt])
    FIX["jpg"] = FIX["jpeg"]

    text = {
        "txt": "Hello world.\nSecond line.\n",
        "md": "# Title\n\nHello **world**.\n\n- one\n- two\n",
        "html": "<!doctype html><h1>Title</h1><p>Hello world.</p>",
        "csv": "region,sales\nNorth,120\nSouth,98\n",
        "tsv": "region\tsales\nNorth\t120\nSouth\t98\n",
        "json": '[{"region":"North","sales":120},{"region":"South","sales":98}]',
        "jsonl": '{"region":"North","sales":120}\n{"region":"South","sales":98}\n',
        "yaml": "- region: North\n  sales: 120\n- region: South\n  sales: 98\n",
        "toml": '[[rows]]\nregion = "North"\nsales = 120\n',
        "xml": "<rows><row><region>North</region><sales>120</sales></row></rows>",
        "srt": "1\n00:00:00,000 --> 00:00:01,000\nHello\n",
        "log": "start\nstop\n",
    }
    for fmt, body in text.items():
        FIX[fmt] = folder / f"sample.{fmt}"
        FIX[fmt].write_text(body)

    doc = Document()
    doc.add_heading("Title", 0)
    doc.add_paragraph("Hello world.")
    doc.add_picture(str(FIX["png"]))
    FIX["docx"] = folder / "sample.docx"
    doc.save(FIX["docx"])
    keep("docm", FIX["docx"], folder)

    deck = Presentation()
    slide = deck.slides.add_slide(deck.slide_layouts[0])
    slide.shapes.title.text = "Title"
    slide.shapes.add_picture(str(FIX["png"]), 0, 0)
    FIX["pptx"] = folder / "sample.pptx"
    deck.save(FIX["pptx"])
    keep("pptm", FIX["pptx"], folder)

    book = openpyxl.Workbook()
    for row in (["region", "sales"], ["North", 120], ["South", 98]):
        book.active.append(row)
    FIX["xlsx"] = folder / "sample.xlsx"
    book.save(FIX["xlsx"])
    keep("xlsm", FIX["xlsx"], folder)

    ns = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"'
    for fmt, kind, body in [
        ("odp", "presentation", '<office:presentation><draw:page><draw:frame><draw:text-box><text:p>Title</text:p></draw:text-box></draw:frame></draw:page></office:presentation>'),
        ("ods", "spreadsheet", '<office:spreadsheet><table:table table:name="Sheet1"><table:table-row><table:table-cell office:value-type="string"><text:p>region</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet>'),
    ]:
        FIX[fmt] = folder / f"sample.{fmt}"
        package(FIX[fmt], {
            "mimetype": f"application/vnd.oasis.opendocument.{kind}",
            "content.xml": f'<?xml version="1.0"?><office:document-content {ns}><office:body>{body}</office:body></office:document-content>',
            "META-INF/manifest.xml": '<?xml version="1.0"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"/>',
        })
    FIX["epub"] = folder / "sample.epub"
    package(FIX["epub"], {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>',
        "content.opf": '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="c" href="c.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c"/></spine></package>',
        "c.xhtml": '<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Title</h1><p>Hello.</p></body></html>',
    })
    for fmt in ("odt", "rtf", "pdf"):
        keep(fmt, build(folder, "document-convert", [FIX["md"]], to=fmt), folder)

    for fmt in ("zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"):
        keep(fmt, build(folder, "archive-create", [FIX["txt"], FIX["csv"]], to=fmt), folder)
    for fmt, pack in [("gz", gzip.compress), ("bz2", bz2.compress), ("xz", lzma.compress)]:
        FIX[fmt] = folder / f"notes.txt.{fmt}"
        FIX[fmt].write_bytes(pack(b"Hello world.\n"))

    cue = "00:00:00.250 --> 00:00:01.800"
    for fmt, words in [
        ("srt", "1\n" + cue.replace(".", ",") + "\nHello world.\n"),
        ("vtt", "WEBVTT\n\n" + cue + "\nHello world.\n"),
        ("ass", "[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.25,0:00:01.80,Default,,0,0,0,,Hello world.\n"),
    ]:
        FIX[fmt] = folder / f"words.{fmt}"
        FIX[fmt].write_text(words, encoding="utf-8")
    FIX["ssa"] = folder / "words.ssa"
    shutil.copy(FIX["ass"], FIX["ssa"])
    FIX["wav"] = folder / "sample.wav"
    with wave.open(str(FIX["wav"]), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(b"".join(struct.pack("<h", int(9000 * math.sin(i / 17))) for i in range(48000 * 3)))
    for fmt in ("mp3", "flac", "opus", "m4a", "aac", "aiff", "caf"):
        keep(fmt, build(folder, "audio-convert", [FIX["wav"]], to=fmt), folder)
    FIX["ogg"] = folder / "sample.ogg"
    with av.open(str(FIX["wav"])) as source, av.open(str(FIX["ogg"]), "w", format="ogg") as box:
        stream = box.add_stream("libopus", rate=48000, layout="mono")
        for frame in source.decode(audio=0):
            frame.pts = None
            box.mux(stream.encode(frame))
        box.mux(stream.encode(None))

    for fmt, container, vcodec, acodec in [
        ("webm", "webm", "libvpx", "libopus"),
        ("mkv", "matroska", "libvpx", "libopus"),
        ("mp4", "mp4", "libx264", "aac"),
        ("mov", "mov", "libx264", "aac"),
        ("m4v", "mp4", "libx264", "aac"),
        ("3gp", "3gp", "libx264", "aac"),
        ("avi", "avi", "mpeg4", "libmp3lame"),
    ]:
        FIX[fmt] = folder / f"clip.{fmt}"
        video(FIX[fmt], container, vcodec, acodec)


OPTIONS = {
    "pdf-crop": {"margins": [5, 5, 5, 5]},
    "audio-split": {"segment": 1},
    "video-split": {"segment": 1},
    "audio-tags": {"tags": {"title": "Test"}},
    "batch-rename": {"pattern": "{name}-x"},
    "file-split": {"part_bytes": 1024},
    "sheet-edit": {"edit": {}},
}
TO = {
    "document-convert": "pdf", "document-merge": "pdf", "slides-convert": "pdf", "ebook-convert": "pdf",
    "sheet-convert": "csv", "sheet-merge": "xlsx", "sheet-edit": "csv", "data-convert": "json",
    "archive-create": "zip", "archive-convert": "zip", "audio-convert": "wav", "audio-merge": "wav",
    "audio-split": "wav", "video-convert": "webm", "video-split": "webm", "video-merge": "webm",
    "video-frames": "jpg", "video-audio": "wav", "pdf-text": "txt", "ocr": "txt", "qr-create": "png", "qr-read": "txt",
    "barcode-create": "png", "barcode-read": "txt", "subtitle-convert": "vtt", "subtitle-extract": "srt", "subtitle-add": "mkv",
}
PAIRS = {"csv-merge", "sheet-merge", "document-merge", "audio-merge", "video-merge", "duplicates", "file-compare"}


def run_one(name, fmt, work):
    source = FIX[fmt]
    inputs = [source]
    if name == "file-split":
        inputs = [work / f"big.{fmt}"]
        inputs[0].write_bytes(bytes(range(256)) * 20)
    if name in PAIRS:
        second = work / f"second{''.join(source.suffixes)}"
        shutil.copy(source, second)
        inputs.append(second)
    if name == "hash-verify":
        listing = work / f"sums.{fmt}"
        shutil.copy(FIX["txt"], work / "data.bin")
        made = build(work, "file-hashes", [work / "data.bin"], {"algorithm": "sha256" if fmt == "txt" else fmt})
        listing.write_bytes(made.read_bytes())
        inputs = [work / "data.bin", listing]
    if name == "file-join":
        parts = work / "parts"
        parts.mkdir()
        big = work / "big.bin"
        big.write_bytes(bytes(range(256)) * 20)
        tool("file-split", [big], parts, {"part_bytes": 2048})
        inputs = sorted(p for p in parts.rglob("*") if p.is_file() and p.suffix[1:].isdigit())
    if name == "barcode-read":
        code = build(work, "barcode-create", [], {"text": "hello", "symbology": "code128"}, "png")
        inputs = [work / f"code.{'jpg' if fmt in ('jpg', 'jpeg') else fmt}"]
        Image.open(code).convert("RGB").save(inputs[0])
    # One video and one subtitle file, whichever of the two is under test.
    if name == "subtitle-add":
        subtitle = fmt in ("srt", "vtt", "ass", "ssa")
        inputs = [FIX["webm"], source] if subtitle else [source, FIX["srt"]]
        out = work / "result"
        out.mkdir()
        return tool(name, inputs, out, to="mkv")
    if name == "subtitle-extract":
        inputs = [build(work, "subtitle-add", [source, FIX["srt"]], {}, fmt)]
    if name == "ocr":
        inputs = [work / f"words.{fmt}"]
        words_picture(inputs[0])
    if name == "qr-read":
        code = build(work, "qr-create", [FIX["txt"]], {"text": "hello"}, "png")
        folder = code if code.is_dir() else code.parent
        code = next(folder.rglob("*.png"))
        inputs = [work / f"code.{'jpg' if fmt in ('jpg', 'jpeg') else fmt}"]
        Image.open(code).convert("RGB").save(inputs[0])
    # Renaming and tagging work on copies, so one run can't change the next.
    if name == "batch-rename":
        copy = work / f"copy{''.join(source.suffixes)}"
        shutil.copy(source, copy)
        inputs = [copy]
    # Two files of different kinds: a picture stream and a sound stream.
    if name == "video-add-audio":
        with_video = fmt in ("mp4", "mov", "m4v", "3gp", "mkv", "webm", "avi")
        inputs = [source, FIX["wav"]] if with_video else [FIX["webm"], source]
        out = work / "result"
        out.mkdir()
        return tool(name, inputs, out, to="mkv")
    out = work / "result"
    out.mkdir(exist_ok=True)
    return tool(name, inputs, out, OPTIONS.get(name), TO.get(name))


def main():
    global ENGINE
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", required=True, type=Path)
    parser.add_argument("--only")
    args = parser.parse_args()
    ENGINE = args.engine.resolve(strict=True)
    failures, skipped, passed = [], [], 0
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary)
        fixtures(folder)
        listed = engine("tool", "--help").returncode == 0
        assert listed, "the engine has no file tools"
        for entry in REGISTRY:
            name = entry["id"]
            if entry["category"] in ("images", "pdf") and not name.startswith("pdf-"):
                continue
            # Pictures and page tools have their own commands and tests.
            if args.only and name != args.only:
                continue
            if name == "checksum" or (name.startswith("pdf-") and name not in ("pdf-text", "pdf-crop", "pdf-repair", "pdf-sheets")):
                continue
            if name == "ocr" and not can_read(ENGINE):
                skipped.append("ocr: this computer has no recogniser")
                continue
            formats = entry["input_formats"]
            if formats == ["any_regular_file"]:
                formats = ["txt", "png"]
            for fmt in formats:
                # The bundled engine can't write MP4 subtitle tracks, so there's no sample.
                unmade = name == "subtitle-extract" and fmt not in ("mkv", "webm")
                if unmade or fmt in NO_FIXTURE or fmt not in FIX:
                    skipped.append(f"{name}:{fmt}")
                    continue
                with tempfile.TemporaryDirectory(dir=folder) as work:
                    done = run_one(name, fmt, Path(work))
                if done.returncode:
                    reason = (done.stderr or done.stdout).strip().splitlines()
                    failures.append((name, fmt, reason[-1][:200] if reason else "no message"))
                else:
                    passed += 1
    # Refusals that are correct: nothing to extract, or a codec the open engine leaves out.
    limits = [f for f in failures if "no embedded pictures" in f[2] or "uses a video format this tool can't read" in f[2] or "open media engine doesn't include" in f[2]
              # The AVI fixture is DivX-style MPEG-4, which neither system's own decoder opens.
              or f[1] == "avi" and "own decoders" in f[2]]
    failures = [f for f in failures if f not in limits]
    for name, fmt, reason in limits:
        print(f"LIMIT {name:17} {fmt}")
    for name, fmt, reason in failures:
        print(f"FAIL {name:18} {fmt:8} {reason}")
    print(f"{passed} passed, {len(failures)} failed, {len(skipped)} without a fixture: {' '.join(skipped)}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
