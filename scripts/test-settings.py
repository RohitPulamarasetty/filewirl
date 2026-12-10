#!/usr/bin/env python3
"""Check that each setting changes the output the way it says it does.

    FILEWIRL_MEDIA_PROFILE=open test-settings.py --engine PATH

The sweep runs every tool once; this runs the settings, and reads each result
back with independent libraries (Pillow, pypdf, openpyxl, PyAV, py7zr).
The engine needs `filewirl-media` beside it for the audio and video checks.
"""
import argparse
import array
import hashlib
import json
import math
import struct
import subprocess
import sys
import tarfile
import tempfile
import traceback
import wave
import zipfile
from pathlib import Path

import av
import openpyxl
from PIL import Image, ImageDraw
from pypdf import PdfReader, PdfWriter

parser = argparse.ArgumentParser()
parser.add_argument("--engine", required=True)
parser.add_argument("--only", help="run checks whose name contains this")
args = parser.parse_args()

work = Path(tempfile.mkdtemp(prefix="filewirl-settings-"))
src = work / "sources"
src.mkdir()
CHECKS = []


def check(name):
    def register(function):
        CHECKS.append((name, function))
        return function

    return register


def engine(*a):
    return subprocess.run([args.engine, *map(str, a)], capture_output=True, text=True, timeout=300)


def run(*a):
    """Run a command that writes, and return what appeared."""
    out = Path(tempfile.mkdtemp(dir=work))
    done = engine(*a, "--output-dir", out)
    assert done.returncode == 0, (done.stderr + done.stdout).strip()[-300:]
    made = sorted(out.iterdir())
    assert made, "nothing was written"
    return made


def tool(tool_id, inputs, to=None, **options):
    a = ["tool", tool_id, *inputs]
    if to:
        a += ["--to", to]
    if options:
        a += ["--options", json.dumps(options)]
    return run(*a)


def one(tool_id, inputs, to=None, **options):
    made = tool(tool_id, inputs, to, **options)
    return made[0]


def tree(path):
    path = Path(path)
    return sorted(p for p in path.rglob("*") if p.is_file()) if path.is_dir() else [path]


def write(name, content):
    path = src / name
    path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
    return path


# ---------------------------------------------------------------- fixtures
def make_wav(name, seconds=4.0, rate=44100, channels=2, amplitude=6000, quiet=()):
    path = src / name
    samples = array.array("h")
    for i in range(int(seconds * rate)):
        t = i / rate
        silent = any(a <= t < b for a, b in quiet)
        value = 0 if silent else int(amplitude * math.sin(2 * math.pi * 440 * t))
        samples.extend([value] * channels)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(channels)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(samples.tobytes())
    return path


def make_video(name, seconds=4, size=(640, 360), fps=24, sound=True):
    path = src / name
    with av.open(str(path), "w", format="webm") as c:
        v = c.add_stream("libvpx", rate=fps)
        v.width, v.height, v.pix_fmt = *size, "yuv420p"
        v.bit_rate = 2_000_000
        a = c.add_stream("libopus", rate=48000, layout="stereo") if sound else None
        for n in range(int(seconds * fps)):
            img = Image.new("RGB", size, (200, 30, 30))
            d = ImageDraw.Draw(img)
            # Top-left quarter is blue, so turns and mirrors can be told apart.
            d.rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(30, 30, 200))
            d.rectangle([(n * 7) % size[0], size[1] - 20, (n * 7) % size[0] + 20, size[1]], fill=(240, 240, 240))
            for packet in v.encode(av.VideoFrame.from_image(img)):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
        if a:
            for n in range(int(seconds * 50)):
                frame = av.AudioFrame(format="s16", layout="stereo", samples=960)
                tone = array.array("h")
                for i in range(960):
                    value = int(5000 * math.sin(2 * math.pi * 440 * (n * 960 + i) / 48000))
                    tone.extend([value, value])
                frame.planes[0].update(tone.tobytes())
                frame.sample_rate, frame.pts = 48000, n * 960
                for packet in a.encode(frame):
                    c.mux(packet)
            for packet in a.encode():
                c.mux(packet)
    return path


def probe(path):
    with av.open(str(path)) as c:
        info = {"seconds": (c.duration or 0) / av.time_base, "audio": None, "video": None}
        if c.streams.audio:
            s = c.streams.audio[0]
            info["audio"] = {"rate": s.rate, "channels": s.codec_context.channels, "codec": s.codec_context.name}
        if c.streams.video:
            s = c.streams.video[0]
            frames = [f for f in c.decode(s)]
            info["video"] = {
                "size": (s.width, s.height),
                "codec": s.codec_context.name,
                "frames": len(frames),
                "first": frames[0].to_image().convert("RGB") if frames else None,
            }
        return info


def pcm(path):
    with wave.open(str(path), "rb") as w:
        data = array.array("h", w.readframes(w.getnframes()))
        return data, w.getframerate(), w.getnchannels()


def peak(data):
    return max((abs(v) for v in data), default=0)


def blue(pixel):
    return pixel[2] > 120 and pixel[0] < 120


def corner(image, x, y):
    w, h = image.size
    return image.getpixel((int(w * x), int(h * y)))


def page_size(path, index=0):
    page = PdfReader(path).pages[index]
    box = page.mediabox
    return round(float(box.width)), round(float(box.height))


# ------------------------------------------------------------ data and text
@check("data: readable, compact and indent")
def _():
    j = write("d.json", '{"b":1,"a":[1,2]}')
    compact = one("data-format", [j], pretty=False).read_text()
    assert "\n" not in compact.strip(), compact
    four = one("data-format", [j], pretty=True, indent=4).read_text()
    assert '\n    "b"' in four, four
    assert list(json.loads(four)) == ["b", "a"], "key order changed"
    toml = one("data-convert", [j], "toml", pretty=False).read_text()
    assert "a = [1, 2]" in toml.replace("  ", " ") or "a=[1,2]" in toml, toml


@check("text-encoding: source encoding and line endings")
def _():
    n = write("n.txt", "café\r\nsecond\r\n".encode("cp1252"))
    lf = one("text-encoding", [n], encoding="windows-1252", line_endings="lf").read_bytes()
    assert lf == "café\nsecond\n".encode(), lf
    crlf = one("text-encoding", [write("m.txt", "a\nb\n")], line_endings="crlf").read_bytes()
    assert crlf == b"a\r\nb\r\n", crlf


@check("csv-clean: each option alone")
def _():
    t = write("c.csv", "n,q\n b ,2\na,1\na,1\n,\n")
    def rows(**o):
        base = {"trim": False, "dedupe": False, "drop_empty": False}
        return one("csv-clean", [t], **{**base, **o}).read_text().splitlines()
    assert " b ,2" in rows()
    assert "b,2" in rows(trim=True)
    assert rows(dedupe=True).count("a,1") == 1
    assert "," in rows() and "," not in rows(drop_empty=True)


@check("csv-split and csv-merge: rows and header")
def _():
    t = write("s.csv", "n\n" + "".join(f"{i}\n" for i in range(10)))
    parts = tree(one("csv-split", [t], rows_per_file=4, header=True))
    assert len(parts) == 3 and all(p.read_text().startswith("n\n") for p in parts), parts
    bare = tree(one("csv-split", [t], rows_per_file=4, header=False))
    assert bare[1].read_text().splitlines()[0] != "n", bare[1].read_text()
    u = write("s2.csv", "n\n99\n")
    with_header = one("csv-merge", [t, u], header=True).read_text().splitlines()
    without = one("csv-merge", [t, u], header=False).read_text().splitlines()
    assert with_header.count("n") == 1 and without.count("n") == 2


@check("sheet-convert: delimiters, sheet choice, header")
def _():
    book = openpyxl.Workbook()
    book.active.title = "One"
    book.active.append(["k", "v"])
    book.active.append(["x", 1])
    two = book.create_sheet("Two")
    two.append(["other"])
    path = src / "book.xlsx"
    book.save(path)
    only = one("sheet-convert", [path], "csv", sheet="Two")
    assert only.read_text().strip() == "other", only.read_text()
    semi = one("sheet-convert", [path], "csv", sheet="One", delimiter=";").read_text()
    assert "k;v" in semi, semi
    assert len(tree(one("sheet-convert", [path], "csv"))) == 2
    objects = json.loads(one("sheet-convert", [path], "json", sheet="One", header=True).read_text())
    rows = json.loads(one("sheet-convert", [path], "json", sheet="One", header=False).read_text())
    assert objects != rows, "header made no difference"
    piped = write("p.csv", "a|b\n1|2\n")
    x = one("sheet-convert", [piped], "xlsx", input_delimiter="|")
    assert openpyxl.load_workbook(x).active.max_column == 2


@check("sheet-edit: columns, rename, find, filter, sort, fill, transpose, formulas")
def _():
    t = write("ed.csv", "name,qty,note\nb,2,=1+1\na,10,\n")
    def edit(**e):
        return one("sheet-edit", [t], "csv", header=True, edit=e).read_text().splitlines()
    assert edit(columns=["#2"])[0] == "qty"
    assert edit(rename=[{"from": "#1", "to": "who"}])[0].startswith("who,")
    assert edit(find="b", replace="Z")[1].startswith("Z,")
    assert len(edit(filter={"column": "#1", "op": "equals", "value": "a"})) == 2
    assert edit(sort={"column": "#2", "descending": False})[1].startswith("b,")
    assert edit(sort={"column": "#2", "descending": True})[1].startswith("a,")
    assert edit(fill_missing="-")[2].endswith(",-")
    assert edit(transpose=True)[0].startswith("name,b,a")
    assert "'=1+1" in edit()[1] and "'" not in edit(protect_formulas=False)[1]


@check("sheet-edit: hiding a column keeps every column the editor never listed")
def _():
    names = [f"c{i}" for i in range(60)]
    t = write("wide.csv", ",".join(names) + "\n" + ",".join(names) + "\n")
    head = one("sheet-edit", [t], "csv", header=True, edit={"drop_columns": ["#1"]}).read_text().splitlines()[0]
    assert head.split(",") == names[1:], len(head.split(","))


# -------------------------------------------------------------- documents
@check("documents: page size, combine, line endings, name")
def _():
    a = write("a.md", "# One\n\ntext\n")
    b = write("b.md", "# Two\n")
    assert page_size(one("document-convert", [a], "pdf", page="a4")) == (595, 842)
    assert page_size(one("document-convert", [a], "pdf", page="letter")) == (612, 792)
    assert len(tool("document-convert", [a, b], "txt")) == 2
    joined = one("document-convert", [a, b], "txt", combine=True, name="joined")
    assert joined.name == "joined.txt" and "Two" in joined.read_text()
    crlf = one("document-convert", [a], "txt", line_endings="crlf").read_bytes()
    assert b"\r\n" in crlf


@check("slides-convert: speaker notes")
def _():
    ns = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0"'
    deck = src / "notes.odp"
    with zipfile.ZipFile(deck, "w") as z:
        z.writestr("mimetype", "application/vnd.oasis.opendocument.presentation")
        z.writestr("content.xml", f'<?xml version="1.0"?><office:document-content {ns}><office:body><office:presentation><draw:page><draw:frame><draw:text-box><text:p>Slide words</text:p></draw:text-box></draw:frame><presentation:notes><draw:frame><draw:text-box><text:p>Secret remark</text:p></draw:text-box></draw:frame></presentation:notes></draw:page></office:presentation></office:body></office:document-content>')
    assert "Secret remark" in one("slides-convert", [deck], "txt", notes=True).read_text()
    assert "Secret remark" not in one("slides-convert", [deck], "txt", notes=False).read_text()


# --------------------------------------------------------------- archives
@check("archives: level, password and chosen entries")
def _():
    folder = src / "pack"
    folder.mkdir()
    (folder / "big.txt").write_text("abc " * 50000)
    (folder / "small.txt").write_text("hello")
    stored = one("archive-create", [folder], "zip", level=0)
    packed = one("archive-create", [folder], "zip", level=9)
    assert packed.stat().st_size * 10 < stored.stat().st_size
    for to in ["tar.gz", "tar.bz2", "tar.xz", "7z"]:
        made = one("archive-create", [folder], to, level=9)
        assert made.stat().st_size < 20000, (to, made.stat().st_size)
    locked = one("archive-create", [folder], "zip", password="s3cret!")
    with zipfile.ZipFile(locked) as z:
        assert all(i.flag_bits & 1 for i in z.infolist() if not i.is_dir()), "not encrypted"
    assert engine("tool", "archive-extract", locked, "--output-dir", work).returncode != 0
    assert tree(one("archive-extract", [locked], password="s3cret!"))
    nested = src / "tree"
    (nested / "inner").mkdir(parents=True)
    (nested / "top.txt").write_text("1")
    (nested / "inner" / "deep.txt").write_text("2")
    kept = one("archive-create", [nested], "zip")
    assert sorted(zipfile.ZipFile(kept).namelist()) == ["tree/inner/deep.txt", "tree/top.txt"], zipfile.ZipFile(kept).namelist()
    entries = [n for n in zipfile.ZipFile(packed).namelist() if n.endswith("small.txt")]
    got = tree(one("archive-extract", [packed], entries=entries))
    assert [p.name for p in got] == ["small.txt"], got
    converted = one("archive-convert", [packed], "tar.gz")
    with tarfile.open(converted) as t:
        assert len([m for m in t.getmembers() if m.isfile()]) == 2


# -------------------------------------------------------------- utilities
@check("batch-rename: pattern, case, numbering, find and replace")
def _():
    a, b = write("Alpha.txt", "1"), write("Beta.txt", "2")
    made = tool("batch-rename", [a, b], pattern="{name}-{n}", case="upper", start_number=5, digits=3, find="a", replace="o")
    names = sorted(p.name for m in made for p in tree(m))
    assert any("005" in n for n in names) and any("006" in n for n in names), names
    assert all(n.split(".")[0] == n.split(".")[0].upper() for n in names), names


@check("file-split and file-hashes")
def _():
    blob = write("blob.bin", bytes(range(256)) * 4096)
    parts = [p for p in tree(one("file-split", [blob], part_bytes=262144)) if not p.name.endswith("sha256")]
    assert len(parts) == 4 and all(p.stat().st_size == 262144 for p in parts), parts
    joined = one("file-join", parts)
    assert joined.read_bytes() == blob.read_bytes()
    for algorithm, size in [("md5", 32), ("sha1", 40), ("sha256", 64), ("sha512", 128)]:
        line = one("file-hashes", [blob], algorithm=algorithm).read_text().split()[0]
        assert line == hashlib.new(algorithm, blob.read_bytes()).hexdigest() and len(line) == size


@check("qr-create: size and error correction")
def _():
    small = one("qr-create", [], "png", text="hello", size=512)
    large = one("qr-create", [], "png", text="hello", size=2048)
    assert Image.open(large).width > Image.open(small).width * 3
    low = one("qr-create", [], "png", text="x" * 200, error_correction="low", size=1024)
    high = one("qr-create", [], "png", text="x" * 200, error_correction="high", size=1024)
    assert low.read_bytes() != high.read_bytes()
    assert "hello" in one("qr-read", [small], "txt").read_text()


@check("duplicates: look-alike pictures and threshold")
def _():
    base = Image.effect_mandelbrot((256, 256), (-2, -1.5, 1, 1.5), 60).convert("RGB")
    a, b = src / "m1.png", src / "m2.jpg"
    base.save(a)
    base.resize((200, 200)).save(b, quality=60)
    on = one("duplicates", [a, b], similar=True, threshold=10).read_text()
    off = one("duplicates", [a, b], similar=False).read_text()
    assert "m2.jpg" in on and "m2.jpg" not in off, (on, off)


# ------------------------------------------------------------------ audio
@check("audio: trim, channels, sample rate")
def _():
    w = make_wav("tone.wav")
    out = one("audio-convert", [w], "wav", start=1.0, end=2.5)
    assert abs(probe(out)["seconds"] - 1.5) < 0.05, probe(out)
    mono = probe(one("audio-convert", [w], "wav", channels=1, sample_rate=22050))["audio"]
    assert (mono["channels"], mono["rate"]) == (1, 22050), mono


@check("audio: gain, normalise and fades")
def _():
    w = make_wav("quiet.wav", amplitude=3000)
    louder, _, _ = pcm(one("audio-convert", [w], "wav", gain_db=6.0))
    assert 5700 < peak(louder) < 6300, peak(louder)
    full, _, _ = pcm(one("audio-convert", [w], "wav", normalize=True))
    assert 28000 < peak(full) < 30000, peak(full)
    faded, rate, ch = pcm(one("audio-convert", [w], "wav", fade_in=1.0, fade_out=1.0))
    edge = rate * ch // 10
    assert peak(faded[:edge]) < 600 and peak(faded[-edge:]) < 600 and peak(faded[len(faded) // 2:][:edge]) > 2900


@check("audio: bitrate for MP3 and Opus")
def _():
    w = make_wav("long.wav", seconds=6)
    for to in ["mp3", "opus"]:
        low = one("audio-convert", [w], to, bitrate=64).stat().st_size
        high = one("audio-convert", [w], to, bitrate=256).stat().st_size
        assert high > low * 1.8, (to, low, high)


@check("audio: speed, silence removal, split, merge, combine")
def _():
    w = make_wav("gaps.wav", seconds=6, quiet=[(2, 4)])
    fast = probe(one("audio-convert", [w], "wav", speed=2.0))["seconds"]
    assert abs(fast - 3.0) < 0.2, fast
    cut = probe(one("audio-convert", [w], "wav", remove_silence=True, silence_db=-45, silence_seconds=0.5))["seconds"]
    assert cut < 5.0, cut
    parts = tree(one("audio-split", [w], "wav", segment=2.0))
    assert len(parts) == 3, parts
    merged = probe(one("audio-merge", [w, w], "wav"))["seconds"]
    assert abs(merged - 12) < 0.1, merged
    assert len(tool("audio-convert", [w, w], "mp3", combine=True)) == 1


@check("audio-tags")
def _():
    mp3 = one("audio-convert", [make_wav("t.wav", seconds=1)], "mp3")
    tagged = one("audio-tags", [mp3], tags={"title": "Hello", "artist": "Me", "date": "2020"})
    with av.open(str(tagged)) as c:
        meta = {k.lower(): v for k, v in c.metadata.items()}
    assert meta.get("title") == "Hello" and meta.get("artist") == "Me", meta


# ------------------------------------------------------------------ video
@check("video-convert: size limit, mute, frame rate, trim")
def _():
    v = make_video("v.webm")
    out = probe(one("video-convert", [v], "webm", preset="480p"))
    assert out["video"]["size"] == (640, 360), "was enlarged"
    big = make_video("big.webm", seconds=1, size=(1280, 720))
    small = probe(one("video-convert", [big], "webm", preset="480p"))["video"]["size"]
    assert small == (852, 480), small
    muted = probe(one("video-convert", [v], "webm", mute=True))
    assert muted["audio"] is None
    slow = probe(one("video-convert", [v], "webm", fps=10))["video"]["frames"]
    assert 38 <= slow <= 42, slow
    cut = probe(one("video-convert", [v], "webm", start=1.0, end=2.0))["seconds"]
    assert abs(cut - 1.0) < 0.15, cut


@check("video-convert: rotate, flip, crop, aspect")
def _():
    v = make_video("r.webm", seconds=1)
    turned = probe(one("video-convert", [v], "webm", rotate=90))["video"]
    assert turned["size"] == (360, 640) and blue(corner(turned["first"], 0.75, 0.25)), turned["size"]
    mirrored = probe(one("video-convert", [v], "webm", flip="horizontal"))["video"]["first"]
    assert blue(corner(mirrored, 0.75, 0.2)) and not blue(corner(mirrored, 0.25, 0.2))
    cropped = probe(one("video-convert", [v], "webm", crop=[10, 20, 30, 40]))["video"]["size"]
    assert cropped == (580, 320), cropped
    square = probe(one("video-convert", [v], "webm", aspect="1:1", fit="crop"))["video"]["size"]
    padded = probe(one("video-convert", [v], "webm", aspect="1:1", fit="pad"))["video"]["size"]
    assert square == (360, 360) and padded == (640, 640), (square, padded)


@check("video-convert: quality, bitrate and GIF")
def _():
    v = make_video("q.webm", seconds=3)
    low = one("video-convert", [v], "webm", video_bitrate=150).stat().st_size
    high = one("video-convert", [v], "webm", video_bitrate=3000).stat().st_size
    assert high > low, (low, high)
    small = one("video-convert", [v], "webm", quality="smaller").stat().st_size
    best = one("video-convert", [v], "webm", quality="high").stat().st_size
    assert best > small, (small, best)
    gif = Image.open(one("video-convert", [v], "gif", start=0, end=1))
    assert gif.is_animated and 10 <= gif.n_frames <= 14 and gif.height <= 480, (gif.n_frames, gif.size)


@check("video: split, merge, frames, audio, mute")
def _():
    v = make_video("s.webm", seconds=4)
    parts = tree(one("video-split", [v], "webm", segment=2.0))
    assert len(parts) == 2, parts
    joined = probe(one("video-merge", [v, v], "webm", preset="480p", mute=True, fps=12))
    assert abs(joined["seconds"] - 8) < 0.3 and joined["audio"] is None, joined["seconds"]
    still = one("video-frames", [v], "png", start=1.0)
    assert Image.open(still).size == (640, 360)
    many = tree(one("video-frames", [v], "jpg", fps=2, start=0, end=2))
    assert 3 <= len(many) <= 5, len(many)
    sound = probe(one("video-audio", [v], "mp3", start=0, end=2))
    assert sound["video"] is None and abs(sound["seconds"] - 2) < 0.2, sound["seconds"]
    assert probe(one("video-mute", [v]))["audio"] is None


@check("video-gif-edit: width, speed, frame rate, colours")
def _():
    frames = [Image.effect_noise((200, 100), 80).convert("RGB") for _ in range(10)]
    g = src / "a.gif"
    frames[0].save(g, save_all=True, append_images=frames[1:], duration=100, loop=0)
    assert Image.open(one("video-gif-edit", [g], size=100)).width == 100
    fast = Image.open(one("video-gif-edit", [g], speed=2.0))
    total = 0
    for i in range(fast.n_frames):
        fast.seek(i)
        total += fast.info.get("duration", 0)
    assert 400 <= total <= 600, total
    assert Image.open(one("video-gif-edit", [g], fps=5)).n_frames <= 6
    few = Image.open(one("video-gif-edit", [g], colors=16)).convert("RGB")
    assert len(few.getcolors(100000)) <= 16


# ----------------------------------------------------------------- images
def picture(name="p.png", size=(800, 600)):
    img = Image.new("RGB", size, (200, 40, 40))
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(40, 40, 200))
    for i in range(0, size[0], 9):
        d.line([i, size[1] // 2, size[0] - i, size[1]], fill=(i % 255, 200, 90))
    path = src / name
    img.save(path)
    return path


def convert(source, to, *flags):
    return run("convert", source, "--to", to, *flags)[0]


@check("images: quality and target size")
def _():
    p = picture()
    low = convert(p, "jpg", "--quality", "20").stat().st_size
    high = convert(p, "jpg", "--quality", "95").stat().st_size
    assert high > low * 1.5, (low, high)
    fit = convert(p, "jpg", "--target-bytes", "15000", "--allow-downscale").stat().st_size
    assert fit <= 15000, fit


@check("images: resize, crop, rotate, flip")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--width", "400")).size == (400, 300)
    assert Image.open(convert(p, "png", "--crop", "0,0,100,80")).size == (100, 80)
    turned = Image.open(convert(p, "png", "--rotate", "90")).convert("RGB")
    assert turned.size == (600, 800) and blue(corner(turned, 0.75, 0.25))


@check("images: grayscale, canvas, border")
def _():
    p = picture()
    grey = Image.open(convert(p, "png", "--grayscale")).convert("RGB")
    r, g, b = grey.getpixel((10, 10))
    assert r == g == b, (r, g, b)
    assert Image.open(convert(p, "png", "--canvas", "1000x700")).size == (1000, 700)
    framed = Image.open(convert(p, "png", "--border", "10", "--border-colour", "00FF00")).convert("RGB")
    assert framed.size == (820, 620) and framed.getpixel((2, 2)) == (0, 255, 0)


@check("images to PDF: page size, orientation, margin, grid, numbers, metadata")
def _():
    a, b = picture("i1.png"), picture("i2.png", (600, 900))
    def make(**o):
        made = run("images-to-pdf", a, b, "--options", json.dumps(o))
        return tree(made[0])[0]
    plain = make()
    assert len(PdfReader(plain).pages) == 2
    assert page_size(make(paper={"kind": "letter"}, orientation="portrait")) == (612, 792)
    assert page_size(make(paper={"kind": "a4"}, orientation="landscape")) == (842, 595)
    assert len(PdfReader(make(rows=2, columns=1)).pages) == 1
    assert "1" in PdfReader(make(page_numbers=True)).pages[0].extract_text()
    assert PdfReader(make(title="Hi", author="Me")).metadata.title == "Hi"
    assert make(jpeg_quality=20).stat().st_size < make(jpeg_quality=95).stat().st_size
    assert len(tree(run("images-to-pdf", a, b, "--options", json.dumps({"separate": True}))[0])) == 2


# -------------------------------------------------------------------- PDF
def make_pdf(name="d.pdf", pages=4):
    writer = PdfWriter()
    for _ in range(pages):
        writer.add_blank_page(width=595, height=842)
    path = src / name
    with open(path, "wb") as f:
        writer.write(f)
    return path


@check("pdf-crop: margins and pages")
def _():
    out = one("pdf-crop", [make_pdf()], margins=[10, 0, 0, 0], pages="2")
    reader = PdfReader(out)
    assert abs(float(reader.pages[1].cropbox.height) - (842 - 28.35)) < 1
    assert float(reader.pages[0].cropbox.height) == 842


def text_pdf(name="t.pdf", pages=4):
    sources = []
    for i in range(pages):
        sources.append(write(f"{name}-{i}.md", f"Word{i + 1} " * 40))
    made = one("document-merge", sources, "pdf", name=name.split(".")[0])
    return made


def pdf(command, inputs, *flags):
    return run("pdf", command, *inputs, *flags)[0]


@check("pdf: pages, rotate, split, merge")
def _():
    d = make_pdf("order.pdf", 5)
    assert len(PdfReader(pdf("pages", [d], "--pages", "5,1,1")).pages) == 3
    turned = PdfReader(pdf("rotate", [d], "--degrees", "90", "--pages", "2"))
    assert [p.rotation for p in turned.pages][:3] == [0, 90, 0]
    assert len(tree(pdf("split", [d], "--every", "2"))) == 3
    parts = tree(pdf("split", [d], "--ranges", "1-3,5"))
    assert sorted(len(PdfReader(p).pages) for p in parts) == [1, 3]
    assert len(PdfReader(pdf("merge", [d, d], "--title", "Both")).pages) == 10


@check("pdf: protect permissions, unlock, metadata")
def _():
    d = make_pdf("lock.pdf", 1)
    locked = pdf("protect", [d], "--new-password", "pw12345", "--no-print", "--no-copy")
    reader = PdfReader(locked)
    assert reader.is_encrypted and reader.decrypt("pw12345")
    from pypdf.constants import UserAccessPermissions as U

    allowed = reader.user_access_permissions
    assert not allowed & U.PRINT and not allowed & U.EXTRACT, allowed
    assert not PdfReader(pdf("unlock", [locked], "--password", "pw12345")).is_encrypted
    titled = pdf("compress", [d], "--title", "T", "--author", "A", "--subject", "S", "--keywords", "K")
    meta = PdfReader(titled).metadata
    assert (meta.title, meta.author, meta.subject, meta.get("/Keywords")) == ("T", "A", "S", "K"), meta
    bare = PdfReader(pdf("compress", [titled], "--remove-metadata")).metadata
    assert not bare or not bare.title, bare


@check("pdf: pictures resolution, format and quality")
def _():
    d = make_pdf("img.pdf", 3)
    low = tree(pdf("images", [d], "--dpi", "72"))
    assert len(low) == 3 and Image.open(low[0]).size == (595, 842), Image.open(low[0]).size
    one_page = tree(pdf("images", [d], "--dpi", "144", "--to", "jpg", "--pages", "2"))
    assert len(one_page) == 1 and Image.open(one_page[0]).format == "JPEG"
    assert abs(Image.open(one_page[0]).width - 1190) <= 1


@check("pdf: compress picture levels")
def _():
    noisy = src / "noise.png"
    Image.effect_noise((3200, 2400), 60).convert("RGB").save(noisy)
    made = run("images-to-pdf", noisy)
    big = tree(made[0])[0]
    sizes = {level: pdf("compress", [big], "--pictures", level).stat().st_size for level in ["high", "balanced", "small"]}
    assert sizes["high"] > sizes["balanced"] > sizes["small"], sizes
    assert sizes["small"] < big.stat().st_size / 3, sizes


@check("pdf: page numbers")
def _():
    d = make_pdf("num.pdf", 3)
    out = PdfReader(pdf("number", [d], "--format", "Page {n} of {total}", "--start", "7", "--skip-first"))
    words = [p.extract_text() for p in out.pages]
    assert "Page" not in words[0] and "Page 7 of" in words[1] or "Page 8 of" in words[1], words


@check("pdf: watermark text and pages")
def _():
    d = make_pdf("wm.pdf", 2)
    out = PdfReader(pdf("watermark", [d], "--text", "DRAFT", "--pages", "2", "--straight", "--size", "40", "--opacity", "60", "--position", "top-left"))
    words = [p.extract_text() for p in out.pages]
    assert "DRAFT" not in words[0] and "DRAFT" in words[1], words


@check("images: watermark, redact, metadata, icons, GIF, DPI, PNG effort")
def _():
    p = picture("w.png")
    plain = Image.open(convert(p, "png")).convert("RGB")
    marked = Image.open(convert(p, "png", "--watermark-text", "HELLO", "--watermark-size", "80", "--watermark-anchor", "center")).convert("RGB")
    assert plain.tobytes() != marked.tobytes()
    hidden = Image.open(convert(p, "png", "--redact", "0,0,200,200", "--redact-style", "fill", "--redact-colour", "00FF00")).convert("RGB")
    assert hidden.getpixel((50, 50)) == (0, 255, 0)
    exif = Image.Exif()
    exif[0x013B] = "Author"
    exif[0x010F] = "Maker"
    j = src / "meta.jpg"
    plain.save(j, exif=exif)
    assert not Image.open(convert(j, "jpg")).getexif().get(0x013B)
    kept = Image.open(convert(j, "jpg", "--keep-authorship")).getexif()
    assert kept.get(0x013B) == "Author" and not kept.get(0x010F), dict(kept)
    icon = convert(p, "ico", "--icon-sizes", "16,32")
    assert sorted(Image.open(icon).info["sizes"]) == [(16, 16), (32, 32)]
    assert round(Image.open(convert(p, "png", "--dpi", "300")).info["dpi"][0]) == 300
    fast = convert(p, "png", "--png-compression", "fast").stat().st_size
    high = convert(p, "png", "--png-compression", "high").stat().st_size
    assert high <= fast, (high, fast)


def main():
    failed = []
    for name, function in CHECKS:
        if args.only and args.only not in name:
            continue
        try:
            function()
            print(f"  pass  {name}")
        except Exception as error:  # noqa: BLE001
            where = traceback.extract_tb(error.__traceback__)[-1]
            failed.append(name)
            print(f"  FAIL  {name}\n        line {where.lineno}: {where.line}\n        {str(error)[:260]}")
    ran = len([n for n, _ in CHECKS if not args.only or args.only in n])
    print(f"{ran - len(failed)} of {ran} setting checks passed")
    sys.exit(1 if failed else 0)


main()
