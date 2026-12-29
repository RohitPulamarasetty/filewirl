#!/usr/bin/env python3
"""Run real processing through installed Filewirl binaries and verify the results.

    test-installed-app.py --engine PATH [--studio PATH] [--work DIRECTORY]

`--engine` is the installed `filewirl-engine` with `filewirl-media` beside it.
Outputs are checked with independent libraries that are never shipped:
    pip install Pillow pypdf openpyxl av py7zr psutil
This drives the command line and the worker protocol Studio uses. It does not
click through Studio's window, so file choosers and drag and drop stay manual.
"""
import argparse
import csv
import hashlib
import json
import math
import os
import signal
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import traceback
import wave
import zipfile
from fractions import Fraction
from pathlib import Path
from xml.sax.saxutils import escape

import av
import openpyxl
import psutil
import py7zr
from PIL import Image, ImageDraw
from pypdf import PdfReader, PdfWriter

WINDOWS = os.name == "nt"
# Spaces, accents, CJK, an emoji and characters that shells, URLs, printf-style
# patterns and filter graphs treat specially. All are legal on every platform.
ODD = "résumé 写真 😀 100% %d & it's [1] #2, a=b;c"
FOLDER = "Ünïcode folder – 100% %03d 'x' [y]"

ENGINE = None
ORIGINALS = {}
RESULTS = []


def extended(path):
    """The path Python itself needs to reach past 260 characters on Windows."""
    text = os.path.abspath(path)
    if WINDOWS and not text.startswith("\\\\?\\"):
        text = "\\\\?\\" + text
    return text


def sha256(path):
    digest = hashlib.sha256()
    with open(extended(path), "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def original(path):
    ORIGINALS[str(path)] = sha256(path)
    return Path(path)


def listing(folder):
    return set(os.listdir(extended(folder)))


def run(*args, ok=True):
    done = subprocess.run(
        [str(ENGINE), *map(str, args)], capture_output=True, timeout=600
    )
    out = done.stdout.decode("utf-8", "replace")
    err = done.stderr.decode("utf-8", "replace")
    if ok and done.returncode != 0:
        raise AssertionError(f"{args[:3]} failed ({done.returncode}): {out} {err}")
    if not ok and done.returncode == 0:
        raise AssertionError(f"{args[:3]} should have failed: {out}")
    return out


def made(folder, *args, count=1):
    """Run the engine and return what appeared in `folder`; nothing else may."""
    before = listing(folder)
    run(*args)
    new = sorted(listing(folder) - before)
    assert not [n for n in new if n.startswith(".filewirl-")], f"stage left: {new}"
    assert len(new) == count, f"expected {count} new entries, got {new}"
    paths = [Path(folder) / name for name in new]
    return paths[0] if count == 1 else paths


def tool(folder, name, inputs, to=None, options=None, count=1):
    args = ["tool", name, *inputs, "--output-dir", folder]
    if to:
        args += ["--to", to]
    if options:
        args += ["--options", json.dumps(options)]
    return made(folder, *args, count=count)


# Fixtures ---------------------------------------------------------------------


def picture(path, size=(640, 480), seed=0):
    """A noisy picture with a red left half, so edits and compression show."""
    image = Image.effect_noise(size, 40 + seed).convert("RGB")
    ImageDraw.Draw(image).rectangle([0, 0, size[0] // 2 - 1, size[1]], (200, 20, 20))
    image.save(extended(path))
    return original(path)


def pdf(path, labels, width=300):
    """A PDF with one line of text per page, written by hand."""
    count = len(labels)
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        f"<< /Type /Pages /Count {count} /Kids [{' '.join(f'{4 + 2 * i} 0 R' for i in range(count))}] >>".encode(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    for index, label in enumerate(labels):
        stream = f"BT /F1 18 Tf 30 100 Td ({label}) Tj ET".encode()
        objects.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} 200] /Resources << /Font << /F1 3 0 R >> >> /Contents {5 + 2 * index} 0 R >>".encode()
        )
        objects.append(
            b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream"
        )
    data = bytearray(b"%PDF-1.7\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(data))
        data += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    xref = len(data)
    data += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for offset in offsets:
        data += b"%010d 00000 n \n" % offset
    data += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(objects) + 1,
        xref,
    )
    Path(extended(path)).write_bytes(data)
    return original(path)


def docx(path, paragraphs):
    body = "".join(
        f'<w:p><w:r><w:t xml:space="preserve">{escape(p)}</w:t></w:r></w:p>'
        for p in paragraphs
    )
    with zipfile.ZipFile(extended(path), "w") as package:
        package.writestr(
            "[Content_Types].xml",
            '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
        )
        package.writestr(
            "_rels/.rels",
            '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
        )
        package.writestr(
            "word/document.xml",
            f'<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>',
        )
    return original(path)


def tone(path, seconds=2.0, rate=44100):
    frames = b"".join(
        struct.pack("<h", int(12000 * math.sin(2 * math.pi * 440 * n / rate)))
        for n in range(int(seconds * rate))
    )
    with wave.open(extended(path), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(rate)
        file.writeframes(frames)
    return original(path)


# The open-formats engine reads and writes neither MPEG-4 nor AAC, so its
# fixtures and targets are WebM. Set to match the packaged engine.
OPEN_PROFILE = os.environ.get("FILEWIRL_MEDIA_PROFILE") == "open"
MOVIE = "webm" if OPEN_PROFILE else "mp4"
SOUND = "opus" if OPEN_PROFILE else "m4a"


def video(path, seconds=3, size=(640, 360), fps=24, phone=False):
    """A short clip made by PyAV rather than by Filewirl; `phone` makes H.264 and AAC in MP4, as phones do."""
    kind = "mp4" if phone else MOVIE
    path = path.with_suffix("." + kind)
    with av.open(extended(path), "w", format=kind) as container:
        picture_stream = container.add_stream("libx264" if phone else "libvpx" if OPEN_PROFILE else "mpeg4", rate=fps)
        picture_stream.width, picture_stream.height = size
        picture_stream.pix_fmt = "yuv420p"
        picture_stream.bit_rate = 4_000_000
        sound = container.add_stream("libopus" if OPEN_PROFILE and not phone else "aac", rate=48000, layout="mono")
        # Soft blotches drifting sideways: detail and motion an encoder can
        # trade for size, as in camera footage. Per-pixel noise stays large at
        # any quality.
        wide = (size[0] * 2, size[1])
        coarse = (wide[0] // 4, wide[1] // 4)
        scene = Image.effect_noise(coarse, 60).resize(wide, Image.BICUBIC).convert("RGB")
        for index in range(seconds * fps):
            left = index * 3 % size[0]
            frame = av.VideoFrame.from_image(scene.crop((left, 0, left + size[0], size[1])))
            container.mux(picture_stream.encode(frame))
        for index in range(seconds * 48000 // 1024):
            frame = av.AudioFrame(format="fltp", layout="mono", samples=1024)
            samples = (
                0.3 * math.sin(2 * math.pi * 440 * (index * 1024 + n) / 48000)
                for n in range(1024)
            )
            frame.planes[0].update(struct.pack("<1024f", *samples))
            frame.sample_rate = 48000
            frame.pts = index * 1024
            frame.time_base = Fraction(1, 48000)
            container.mux(sound.encode(frame))
        container.mux(picture_stream.encode(None))
        container.mux(sound.encode(None))
    return original(path)


def probe(path):
    """Decode everything with PyAV; return codecs, size, length and frames."""
    info = {"video": None, "audio": None, "frames": 0, "samples": 0, "rate": 0}
    with av.open(extended(path)) as container:
        info["format"] = container.format.name
        for stream in container.streams:
            info[stream.type] = stream.codec_context.name
        for packet in container.demux():
            for frame in packet.decode():
                if isinstance(frame, av.VideoFrame):
                    info["frames"] += 1
                    info["size"] = (frame.width, frame.height)
                elif isinstance(frame, av.AudioFrame):
                    info["samples"] += frame.samples
                    info["rate"] = frame.sample_rate
    info["seconds"] = info["samples"] / info["rate"] if info["rate"] else 0
    return info


def opened(path):
    image = Image.open(extended(path))
    image.load()
    return image


def pages(path):
    reader = PdfReader(extended(path))
    return [(p.extract_text().strip(), int(p.mediabox.width)) for p in reader.pages]


# Checks -----------------------------------------------------------------------


def images(src, out):
    source = picture(src / f"{ODD}.png")
    for target, kind in [("jpeg", "JPEG"), ("webp", "WEBP"), ("tiff", "TIFF")]:
        result = made(out, "convert", source, "--to", target, "--output-dir", out)
        image = opened(result)
        assert image.format == kind and image.size == (640, 480), (image.format, result)
        red = image.convert("RGB").getpixel((50, 50))
        assert red[0] > 170 and red[1] < 60, red
    large = made(out, "convert", source, "--to", "jpeg", "--quality", "95",
                 "--output-dir", out)
    small = made(out, "convert", source, "--to", "jpeg", "--quality", "35",
                 "--output-dir", out)
    assert small.stat().st_size < large.stat().st_size * 0.7
    capped = made(out, "convert", source, "--to", "jpeg", "--target-bytes", "40000",
                  "--min-quality", "1", "--allow-downscale", "--output-dir", out)
    assert 0 < capped.stat().st_size <= 40000
    opened(capped)


def pdfs(src, out):
    first = pdf(src / f"{ODD} one.pdf", ["alpha", "bravo"], 300)
    second = pdf(src / f"{ODD} two.pdf", ["charlie"], 400)
    merged = made(out, "pdf", "merge", first, second, "--output-dir", out)
    assert pages(merged) == [("alpha", 300), ("bravo", 300), ("charlie", 400)], pages(merged)
    folder = made(out, "pdf", "split", merged, "--output-dir", out)
    parts = [pages(folder / name) for name in sorted(os.listdir(extended(folder)))]
    assert parts == [[("alpha", 300)], [("bravo", 300)], [("charlie", 400)]], parts
    rotated = made(out, "pdf", "rotate", first, "--degrees", "90", "--output-dir", out)
    assert [p.rotation for p in PdfReader(extended(rotated)).pages] == [90, 90]
    scan = picture(src / f"{ODD} scan.jpg")
    made_pdf = made(out, "images-to-pdf", scan, scan, "--output-dir", out)
    assert len(PdfReader(extended(made_pdf)).pages) == 2


def spreadsheets(src, out):
    rows = [["name", "city", "count"], ["Zoë, \"Z\"", "東京", 7], ["O'Neil", "Łódź", 12]]
    book = openpyxl.Workbook()
    for row in rows:
        book.active.append(row)
    source = src / f"{ODD}.xlsx"
    book.save(extended(source))
    original(source)
    text = tool(out, "sheet-convert", [source], "csv")
    with open(extended(text), encoding="utf-8-sig", newline="") as file:
        assert list(csv.reader(file)) == [[str(v) for v in r] for r in rows]
    data = tool(out, "sheet-convert", [source], "json")
    assert "東京" in Path(extended(data)).read_text("utf-8")
    plain = src / f"{ODD}.csv"
    Path(extended(plain)).write_text("name,city\nZoë,東京\n", "utf-8")
    original(plain)
    back = tool(out, "sheet-convert", [plain], "xlsx")
    sheet = openpyxl.load_workbook(extended(back), read_only=True).active
    assert [list(r) for r in sheet.iter_rows(values_only=True)] == [["name", "city"], ["Zoë", "東京"]]


def documents(src, out):
    words = ["Quarterly review", "Café façade, naïve coöperation."]
    source = docx(src / f"{ODD}.docx", words)
    for target in ["txt", "md", "html"]:
        text = Path(extended(tool(out, "document-convert", [source], target))).read_text("utf-8")
        assert "Quarterly review" in text and "fa" in text and "ade" in text, text
    printed = tool(out, "document-convert", [source], "pdf")
    extracted = " ".join(p[0] for p in pages(printed))
    assert "Quarterly review" in extracted and "façade" in extracted, extracted
    markdown = src / f"{ODD}.md"
    Path(extended(markdown)).write_text("# Heading ünïcode\n\nBody text.\n", "utf-8")
    original(markdown)
    word = tool(out, "document-convert", [markdown], "docx")
    with zipfile.ZipFile(extended(word)) as package:
        assert package.testzip() is None
        body = package.read("word/document.xml").decode("utf-8")
    assert "Heading ünïcode" in body and "Body text." in body


def archives(src, out):
    files = {f"{ODD}.txt": b"first\n" * 1000, "second ñ.bin": os.urandom(4096)}
    inputs = []
    for name, data in files.items():
        Path(extended(src / name)).write_bytes(data)
        inputs.append(original(src / name))
    zipped = tool(out, "archive-create", inputs, "zip")
    with zipfile.ZipFile(extended(zipped)) as package:
        assert {n: package.read(n) for n in package.namelist()} == files
    tarred = tool(out, "archive-create", inputs, "tar.gz")
    with tarfile.open(extended(tarred)) as package:
        assert {m.name: package.extractfile(m).read() for m in package if m.isfile()} == files
    sevened = tool(out, "archive-create", inputs, "7z")
    with tempfile.TemporaryDirectory() as unpacked:
        with py7zr.SevenZipFile(extended(sevened)) as package:
            package.extractall(unpacked)
        assert {p.name: p.read_bytes() for p in Path(unpacked).iterdir()} == files
    for archive in [zipped, tarred, sevened]:
        folder = tool(out, "archive-extract", [archive])
        assert {n: Path(extended(folder / n)).read_bytes() for n in listing(folder)} == files
    # An entry that climbs out of the destination must not be written.
    hostile = src / "hostile.zip"
    with zipfile.ZipFile(extended(hostile), "w") as package:
        package.writestr("../escaped.txt", "no")
        package.writestr("fine.txt", "yes")
    original(hostile)
    subprocess.run([str(ENGINE), "tool", "archive-extract", str(hostile),
                    "--output-dir", str(out)], capture_output=True, timeout=60)
    assert not os.path.exists(extended(out.parent / "escaped.txt"))
    assert not os.path.exists(extended(out / "escaped.txt"))


def audio(src, out):
    source = tone(src / f"{ODD}.wav")
    mp3 = tool(out, "audio-convert", [source], "mp3")
    info = probe(mp3)
    assert info["audio"].startswith("mp3") and abs(info["seconds"] - 2) < 0.15, info
    flac = tool(out, "audio-convert", [source], "flac")
    info = probe(flac)
    assert info["audio"] == "flac" and info["rate"] == 44100 and info["samples"] == 88200, info
    with av.open(extended(flac)) as container:
        decoded = b"".join(
            bytes(f.planes[0])[: f.samples * 2] for f in container.decode(audio=0)
        )
    with wave.open(extended(source), "rb") as file:
        assert decoded == file.readframes(file.getnframes()), "FLAC is not lossless"
    joined = tool(out, "audio-merge", [source, mp3], "flac")
    assert abs(probe(joined)["seconds"] - 4) < 0.2


def videos(src, out):
    source = video(src / f"{ODD}.mp4")
    for target in ["webm", "mkv"] if OPEN_PROFILE else ["mp4", "mkv", "webm", "mov"]:
        result = tool(out, "video-convert", [source], target)
        info = probe(result)
        assert info["size"] == (640, 360) and abs(info["frames"] - 72) <= 2, (target, info)
        assert info["audio"] and abs(info["seconds"] - 3) < 0.2, (target, info)
    # Rate control needs a few seconds to settle, so compress a longer clip.
    longer = video(src / f"{ODD} longer.mp4", 12)
    smaller = tool(out, "video-convert", [longer], MOVIE,
                   {"preset": "480p", "quality": "smaller", "video_bitrate": 400})
    info = probe(smaller)
    bytes_out = smaller.stat().st_size
    assert info["size"][1] <= 360, (bytes_out, info)
    # The open build's source clip is already compact, so only the rate is held there.
    assert OPEN_PROFILE or bytes_out < longer.stat().st_size / 2, (bytes_out, info)
    # Under twice the 400 kbps asked for, sound included.
    rate = bytes_out * 8 / 12
    assert rate < 800_000, f"asked for 400 kbps, got {rate:.0f} bit/s"
    gif = tool(out, "video-convert", [source], "gif", {"start": 0, "end": 1})
    image = opened(gif)
    assert image.format == "GIF" and 10 <= image.n_frames <= 14, image.n_frames
    thumbnail = tool(out, "video-frames", [source], "jpg", {"start": 1})
    image = opened(thumbnail)
    assert image.format == "JPEG" and image.size == (640, 360)
    folder = tool(out, "video-frames", [source], "png", {"fps": 2})
    names = sorted(listing(folder))
    assert 5 <= len(names) <= 7 and names[0] == "frame-00001.png", names
    assert opened(folder / names[0]).size == (640, 360)
    sound = tool(out, "video-audio", [source], "mp3")
    assert abs(probe(sound)["seconds"] - 3) < 0.2
    muted = tool(out, "video-mute", [source])
    info = probe(muted)
    assert info["audio"] is None and info["frames"] == 72, info


def batch(src, out):
    pictures = [picture(src / f"{ODD} {n}.png", (320, 200), n) for n in range(12)]
    results = made(out, "convert", *pictures, "--to", "webp", "--output-dir", out,
                   count=12)
    assert all(opened(p).size == (320, 200) for p in results)
    sounds = [tone(src / f"{ODD} {n}.wav", 0.5) for n in range(3)]
    for result in tool(out, "audio-convert", sounds, "mp3", count=3):
        probe(result)
    clips = [video(src / f"{ODD} {n}.mp4", 1, (160, 90)) for n in range(2)]
    for result in tool(out, "video-convert", clips, "webm", count=2):
        assert probe(result)["frames"] >= 23
    # One bad file must not stop or damage the rest.
    broken = src / "broken.png"
    Path(extended(broken)).write_bytes(b"\x89PNG\r\n\x1a\nnot a picture")
    original(broken)
    before = listing(out)
    run("convert", pictures[0], broken, pictures[1], "--to", "jpeg",
        "--output-dir", out, ok=False)
    assert len(listing(out) - before) == 2


def conflicts(src, out):
    """Existing files, folders and the inputs themselves are never replaced."""
    source = picture(src / "photo.png")
    sound = tone(src / "photo.wav", 0.5)
    clip = video(src / "photo.mp4", 1, (160, 90))
    text = pdf(src / "photo.pdf", ["a", "b"])
    taken = ["photo.jpg", "photo.png", "photo.mp3", f"photo.{MOVIE}", "photo.gif",
             "photo.zip", "photo.pdf", "photo-1.jpg"]
    for name in taken:
        (out / name).write_bytes(b"already here " + name.encode())
        original(out / name)
    for folder in ["photo", "photo frames", "photo pages"]:
        (out / folder).mkdir()
        (out / folder / "keep.txt").write_text("keep")
        original(out / folder / "keep.txt")
    jpeg = made(out, "convert", source, "--to", "jpeg", "--output-dir", out)
    assert jpeg.name == "photo-2.jpg", jpeg.name
    assert tool(out, "audio-convert", [sound], "mp3").name == "photo-1.mp3"
    assert tool(out, "video-convert", [clip], MOVIE).name == f"photo-1.{MOVIE}"
    assert tool(out, "video-convert", [clip], "gif").name == "photo-1.gif"
    zipped = tool(out, "archive-create", [source], "zip")
    assert zipped.name != "photo.zip", zipped.name
    assert (out / tool(out, "archive-extract", [zipped])).is_dir()
    tool(out, "video-frames", [clip], "png", {"fps": 2})
    made(out, "pdf", "split", text, "--output-dir", out)
    made(out, "pdf", "merge", text, text, "--output-dir", out)
    for folder in ["photo", "photo frames", "photo pages"]:
        assert listing(out / folder) == {"keep.txt"}, folder
    # Writing beside the input in its own format makes a second file.
    again = made(src, "convert", source, "--to", "png")
    assert again.name == "photo-1.png"
    made(src, "tool", "video-convert", clip, "--to", MOVIE)


def long_paths(src, out):
    deep = src.parent
    while len(str(deep)) < 300:
        deep = deep / ("long segment ñ " + "x" * 40)
    src, out = deep / "in", deep / "out"
    os.makedirs(extended(src))
    os.makedirs(extended(out))
    source = picture(src / "photo.png")
    assert opened(made(out, "convert", source, "--to", "jpeg", "--output-dir", out)).size
    first = pdf(src / "a.pdf", ["one", "two"])
    merged = made(out, "pdf", "merge", first, first, "--output-dir", out)
    assert len(pages(merged)) == 4
    folder = made(out, "pdf", "split", first, "--output-dir", out)
    assert len(listing(folder)) == 2
    document = docx(src / "d.docx", ["deep text"])
    assert "deep text" in Path(extended(tool(out, "document-convert", [document], "txt"))).read_text("utf-8")
    zipped = tool(out, "archive-create", [source], "zip")
    assert listing(tool(out, "archive-extract", [zipped])) == {"photo.png"}
    sound = tone(src / "s.wav", 0.5)
    probe(tool(out, "audio-convert", [sound], "mp3"))
    probe(tool(out, "audio-convert", [sound], "flac"))
    clip = video(src / "v.mp4", 1, (160, 90))
    assert probe(tool(out, "video-convert", [clip], "webm"))["frames"] >= 23
    opened(tool(out, "video-convert", [clip], "gif"))
    opened(tool(out, "video-frames", [clip], "jpg"))
    assert listing(tool(out, "video-frames", [clip], "png", {"fps": 2}))


def studio_environment():
    """The cleared environment Studio gives its worker."""
    temporary = tempfile.gettempdir()
    env = {"TMPDIR": temporary, "TMP": temporary, "TEMP": temporary, "LANG": "en_US.UTF-8"}
    if WINDOWS:
        root = os.environ["SystemRoot"]
        env.update(PATH=os.path.join(root, "System32"), SystemRoot=root)
    else:
        env["PATH"] = "/usr/bin:/bin"
    return env


def request(tool_name, inputs, out, **options):
    return json.dumps({
        "protocol": 1, "operation": "file_tool", "tool": tool_name,
        "inputs": [str(p) for p in inputs], "output_dir": str(out), "options": options,
    }).encode()


def media_processes():
    folder = os.path.normcase(os.path.realpath(ENGINE.parent))
    found = []
    for process in psutil.process_iter(["name", "exe"]):
        name = (process.info["name"] or "").lower()
        exe = process.info["exe"]
        if name.startswith("filewirl-me") and exe:
            if os.path.normcase(os.path.realpath(os.path.dirname(exe))) == folder:
                found.append(process.pid)
    return found


def worker(src, out):
    """The jobs Studio sends, in the environment Studio sends them."""
    clip = video(src / f"{ODD}.mp4", 1, (160, 90))
    for tool_name, options in [("video-convert", {"to": MOVIE}), ("video-audio", {"to": "mp3"})]:
        done = subprocess.run(
            [str(ENGINE), "worker"], input=request(tool_name, [clip], out, **options),
            capture_output=True, env=studio_environment(), timeout=120,
        )
        events = [json.loads(line) for line in done.stdout.splitlines()]
        assert done.returncode == 0 and events[-1]["event"] == "completed", events
        for output in events[-1]["result"]["outputs"]:
            probe(Path(output["path"]))


def cancel_run(out, start, stop):
    """Start a long job, wait until it is writing, cancel and check the folder."""
    before = listing(out)
    process = start()
    deadline = time.time() + 60
    while not (any(n.startswith(".filewirl-") for n in listing(out) - before) and media_processes()):
        assert process.poll() is None, "the job ended before it could be cancelled"
        assert time.time() < deadline, "the job never started writing"
        time.sleep(0.02)
    time.sleep(0.3)
    assert process.poll() is None, "the job ended before it could be cancelled"
    started = time.time()
    stop(process)
    stdout, stderr = process.communicate(timeout=30)
    assert time.time() - started < 15, "cancellation was slow"
    for _ in range(100):
        if not media_processes():
            break
        time.sleep(0.05)
    assert not media_processes(), "the media engine kept running after cancellation"
    assert listing(out) == before, f"cancellation left {listing(out) - before}"
    assert process.returncode != 0 and b'"cancelled"' in stdout, (process.returncode, stdout, stderr)


def interrupt(process):
    process.send_signal(signal.CTRL_BREAK_EVENT if WINDOWS else signal.SIGINT)


def cancellation(src, out):
    clip = video(src / f"{ODD}.mp4", 40, (1280, 720))
    group = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if WINDOWS else {}
    pipes = {"stdout": subprocess.PIPE, "stderr": subprocess.PIPE}
    cases = [("video-convert", "webm", {}), ("video-frames", "png", {"fps": 24.0})]
    for name, to, options in cases:
        # Ctrl+C (Ctrl+Break on Windows) at a terminal.
        arguments = [str(ENGINE), "tool", name, str(clip), "--to", to,
                     "--output-dir", str(out), "--options", json.dumps(options)]
        cancel_run(out, lambda: subprocess.Popen(arguments, **pipes, **group), interrupt)

        # Studio's Cancel button: SIGINT on Unix. Windows has no signal to send
        # to a windowless worker, so Studio creates the file it named at start.
        flag = src / f"cancel {name}"
        env = studio_environment()
        if WINDOWS:
            env["FILEWIRL_CANCEL_FILE"] = str(flag)

        def start():
            process = subprocess.Popen(
                [str(ENGINE), "worker"], stdin=subprocess.PIPE, env=env, **pipes,
                **({"creationflags": subprocess.CREATE_NO_WINDOW} if WINDOWS else {}),
            )
            process.stdin.write(request(name, [clip], out, to=to, **options))
            process.stdin.close()
            process.stdin = None
            return process

        cancel_run(out, start, (lambda p: flag.touch()) if WINDOWS else interrupt)


def studio_binary(path):
    data = path.read_bytes()[:4096]
    offset = struct.unpack_from("<I", data, 0x3C)[0]
    subsystem = struct.unpack_from("<H", data, offset + 24 + 68)[0]
    assert subsystem == 2, f"Studio opens a console window (PE subsystem {subsystem})"


def check(name, function):
    started = time.time()
    try:
        function()
        RESULTS.append((name, "passed"))
    except Exception:
        traceback.print_exc()
        RESULTS.append((name, "FAILED"))
    print(f"{name}: {RESULTS[-1][1]} ({time.time() - started:.1f} s)", flush=True)


def main():
    global ENGINE
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--engine", required=True, type=Path)
    parser.add_argument("--studio", type=Path)
    parser.add_argument("--work", type=Path, help="an existing directory to work in")
    parser.add_argument("--only", action="append", help="run just these checks")
    args = parser.parse_args()
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    ENGINE = args.engine.resolve(strict=True)
    print(run("--version").strip())

    checks = [images, pdfs, spreadsheets, documents, archives, audio, videos, batch,
              conflicts, long_paths, worker, cancellation]
    if args.only:
        checks = [c for c in checks if c.__name__ in args.only]
    with tempfile.TemporaryDirectory(dir=args.work, ignore_cleanup_errors=True) as temporary:
        root = Path(temporary).resolve()
        for function in checks:
            base = root / f"{FOLDER} {function.__name__}"
            src, out = base / "in", base / "out"
            src.mkdir(parents=True)
            out.mkdir()
            check(function.__name__, lambda: function(src, out))

        def unchanged():
            changed = [p for p, digest in ORIGINALS.items()
                       if not os.path.exists(extended(p)) or sha256(p) != digest]
            assert ORIGINALS and not changed, f"changed originals: {changed}"
            stages = [os.path.join(d, n) for d, folders, files in os.walk(extended(root))
                      for n in folders + files if n.startswith(".filewirl-")]
            assert not stages, f"staging files left behind: {stages}"

        check(f"originals unchanged ({len(ORIGINALS)} files)", unchanged)
    if args.studio and WINDOWS:
        check("Studio is a windowed program", lambda: studio_binary(args.studio))
    failed = [name for name, result in RESULTS if result != "passed"]
    print(f"\n{len(RESULTS) - len(failed)} of {len(RESULTS)} checks passed on {sys.platform}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
