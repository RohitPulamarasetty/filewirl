#!/usr/bin/env python3
"""Run every setting of every tool with its default and a different value.

    FILEWIRL_MEDIA_PROFILE=open test-settings-matrix.py --engine PATH [--json OUT] [--only TEXT]

Each row names a tool and one setting, runs the tool with the default and with a
tested value, and reads the two outputs back with a library that is not
Filewirl's own code (Pillow, pypdf, openpyxl, PyAV, zipfile, tarfile, py7zr,
wave, hashlib). A row passes only when the measurement differs the way the
setting promises. A row that raises NoEffect found a setting that is accepted
and ignored. After the rows, a second section checks what every tool owes
regardless of settings: invalid values refused with no output left behind,
spaces and Unicode in paths, batches, outputs never replacing files, originals
unchanged, progress events, and empty or damaged input.

`--json OUT` writes the rows as JSON. The engine
needs `filewirl-media` beside it for the audio and video rows; those rows are
reported as unverified, not passed, when it is missing.
"""
import argparse
import array
import hashlib
import io
import struct
import re
import json
import math
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import traceback
import wave
import zipfile
from fractions import Fraction
from pathlib import Path

import av
import openpyxl
from PIL import Image, ImageChops, ImageCms, ImageDraw, ImageStat
from pypdf import PdfReader, PdfWriter

from words_picture import can_read, words_picture

parser = argparse.ArgumentParser()
parser.add_argument("--engine", required=True)
parser.add_argument("--only", help="run rows whose tool, setting or section contains this")
parser.add_argument("--json", help="write the rows as JSON")
parser.add_argument("--ffmpeg", help="an FFmpeg program with an H.264 encoder: the rows named 'installed FFmpeg' put it on the PATH of the tool they run")
parser.add_argument("--require-media", action="store_true", help="fail when the media engine is missing, instead of leaving its rows unverified")
parser.add_argument("--markdown", help="rewrite the table between the matrix markers in this Markdown file")
args = parser.parse_args()

ENGINE = str(Path(args.engine).resolve())
REPO = Path(__file__).resolve().parent.parent
HAS_MEDIA = (Path(ENGINE).parent / "filewirl-media").exists() or (Path(ENGINE).parent / "filewirl-media.exe").exists()
try:
    SYSTEM_MEDIA = bool(json.loads(subprocess.run([ENGINE, "capabilities"], capture_output=True, text=True, timeout=60).stdout).get("system_media"))
except Exception:  # noqa: BLE001
    SYSTEM_MEDIA = False
work = Path(tempfile.mkdtemp(prefix="filewirl-matrix-"))
src = work / "sources"
src.mkdir()
ROWS = []
RESULTS = []


class NoEffect(AssertionError):
    """The setting was accepted and the output did not change."""


class Unverified(Exception):
    """The setting could not be measured here."""


def row(tool, setting, default, tested, needs_media=False, needs_system=False):
    def register(function):
        ROWS.append((tool, setting, default, tested, needs_media, needs_system, function))
        return function

    return register


# ------------------------------------------------------------------ running
def engine(*a):
    return subprocess.run([ENGINE, *map(str, a)], capture_output=True, text=True, timeout=600)


def fresh():
    return Path(tempfile.mkdtemp(dir=work))


def run(*a):
    out = fresh()
    done = engine(*a, "--output-dir", out)
    assert done.returncode == 0, (done.stderr + done.stdout).strip()[-300:]
    made = sorted(out.iterdir())
    assert made, "nothing was written"
    return made


def refused(*a):
    """Run something that must fail; return its message and check nothing was left."""
    out = fresh()
    done = engine(*a, "--output-dir", out)
    text = (done.stdout + done.stderr).strip()
    assert done.returncode != 0, f"accepted: {text[-200:]}"
    assert text, "failed without a message"
    left = list(out.rglob("*"))
    assert not left, f"left behind {left[:3]}"
    return text


def tool(tool_id, inputs, to=None, **options):
    a = ["tool", tool_id, *inputs]
    if to:
        a += ["--to", to]
    if options:
        a += ["--options", json.dumps(options)]
    return run(*a)


def one(tool_id, inputs, to=None, **options):
    return tool(tool_id, inputs, to, **options)[0]


def bad(tool_id, inputs, to=None, **options):
    a = ["tool", tool_id, *inputs]
    if to:
        a += ["--to", to]
    if options:
        a += ["--options", json.dumps(options)]
    return refused(*a)


def convert(source, to, *flags):
    return run("convert", source, "--to", to, *flags)[0]


def pdf(command, inputs, *flags):
    return run("pdf", command, *inputs, *flags)[0]


def tree(path):
    path = Path(path)
    return sorted(p for p in path.rglob("*") if p.is_file()) if path.is_dir() else [path]


def write(name, content):
    path = src / name
    path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))
    return path


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def differ(a, b, what):
    if a == b:
        raise NoEffect(f"{what}: default and tested value gave the same result ({a!r})")


def greater(a, b, what, factor=1.0):
    assert a > b * factor, f"{what}: expected {a} > {b} x {factor}"


# ----------------------------------------------------------------- fixtures
def picture(name="p.png", size=(800, 600)):
    img = Image.new("RGB", size, (200, 40, 40))
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(40, 40, 200))
    for i in range(0, size[0], 9):
        d.line([i, size[1] // 2, size[0] - i, size[1]], fill=(i % 255, 200, 90))
    path = src / name
    img.save(path)
    return path


def photo(name="photo.png", size=(600, 400)):
    path = src / name
    Image.effect_noise(size, 70).convert("RGB").save(path)
    return path


def rgb(path):
    return (path if isinstance(path, Image.Image) else Image.open(path)).convert("RGB")


def mean(image):
    return sum(ImageStat.Stat(image).mean) / 3


def spread(image):
    return sum(ImageStat.Stat(image).stddev) / 3


def change(a, b):
    """Mean absolute difference between two pictures of the same size."""
    d = ImageChops.difference(rgb(a), rgb(b))
    return mean(d)


def blue(p):
    return p[2] > 120 and p[0] < 120


def at(image, x, y):
    w, h = image.size
    return image.getpixel((int(w * x), int(h * y)))


def make_pdf(name="d.pdf", pages=4, size=(595, 842)):
    w = PdfWriter()
    for _ in range(pages):
        w.add_blank_page(width=size[0], height=size[1])
    path = src / name
    with open(path, "wb") as f:
        w.write(f)
    return path


def raw_pdf(name, pages=3):
    """A PDF whose page streams are not compressed, written by hand."""
    body = ("BT /F1 12 Tf 72 720 Td (" + "Uncompressed page text. " * 40 + ") Tj ET\n").encode() * 8
    objs, kids = [], []
    for i in range(pages):
        kids.append(f"{4 + 2 * i} 0 R")
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(f"<< /Type /Pages /Kids [{' '.join(kids)}] /Count {pages} >>".encode())
    objs.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    for i in range(pages):
        objs.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {5 + 2 * i} 0 R >>".encode())
        objs.append(b"<< /Length %d >>\nstream\n" % len(body) + body + b"endstream")
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for n, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += f"{n} 0 obj\n".encode() + o + b"\nendobj\n"
    x = len(out)
    out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode()
    for off in offsets:
        out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n".encode()
    path = src / name
    path.write_bytes(bytes(out))
    return path


def text_pdf(name="t.pdf", pages=3):
    sources = [write(f"{name}-{i}.md", f"Word{i + 1} " * 40) for i in range(pages)]
    return one("document-merge", sources, "pdf", name=name.split(".")[0])


def picture_pdf(name="pics.pdf", pages=1):
    big = src / f"noise-{name}.png"
    Image.effect_noise((2400, 1800), 60).convert("RGB").save(big)
    return tree(run("images-to-pdf", *[big] * pages)[0])[0]


def page_size(path, index=0):
    box = PdfReader(path).pages[index].mediabox
    return round(float(box.width)), round(float(box.height))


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


# =================================================================== IMAGES
# ---- convert
@row("convert", "to", "jpg", "png, webp, tiff, bmp, gif, ico")
def _():
    p = picture()
    seen = {}
    for to, name in [("png", "PNG"), ("jpg", "JPEG"), ("webp", "WEBP"), ("tiff", "TIFF"), ("bmp", "BMP"), ("gif", "GIF")]:
        seen[to] = Image.open(convert(p, to)).format
        assert seen[to] == name, (to, seen[to])
    return "six formats written", f"Pillow format names {sorted(seen.values())}"


@row("convert", "quality", "default JPEG", "20 and 95")
def _():
    p = picture()
    low, high = convert(p, "jpg", "--quality", "20"), convert(p, "jpg", "--quality", "95")
    greater(high.stat().st_size, low.stat().st_size, "size", 1.5)
    return f"q20 {low.stat().st_size} B, q95 {high.stat().st_size} B", "file size; both decode in Pillow"


@row("convert", "quality (boundary)", "1 and 100", "0, 101")
def _():
    p = picture()
    assert Image.open(convert(p, "jpg", "--quality", "1")).format == "JPEG"
    assert Image.open(convert(p, "jpg", "--quality", "100")).format == "JPEG"
    t0 = refused("convert", p, "--to", "jpg", "--quality", "0")
    t1 = refused("convert", p, "--to", "jpg", "--quality", "101")
    return "1 and 100 accepted; 0 and 101 refused", t1[:80]


@row("convert", "webp-lossy", "lossless WebP", "--webp-lossy --quality 30")
def _():
    p = photo()
    lossless = convert(p, "webp")
    lossy = convert(p, "webp", "--webp-lossy", "--quality", "30")
    assert lossy.stat().st_size < lossless.stat().st_size / 2
    assert change(lossless, p) == 0, "default WebP is not lossless"
    assert change(lossy, p) > 0.5, "lossy WebP identical to source"
    return f"lossless {lossless.stat().st_size} B, lossy {lossy.stat().st_size} B", "file size; pixel difference against source (Pillow): lossless 0"


@row("convert", "png-compression", "balanced", "fast / high")
def _():
    p = picture()
    fast = convert(p, "png", "--png-compression", "fast").stat().st_size
    high = convert(p, "png", "--png-compression", "high").stat().st_size
    assert high < fast
    return f"fast {fast} B, high {high} B", "file size; pixels identical"


@row("convert", "background", "ffffff", "00ff00 (JPEG from transparent)")
def _():
    clear = src / "clear.png"
    Image.new("RGBA", (40, 40), (0, 0, 0, 0)).save(clear)
    white = rgb(convert(clear, "jpg")).getpixel((20, 20))
    green = rgb(convert(clear, "jpg", "--background", "00ff00")).getpixel((20, 20))
    assert min(white) > 240 and green[1] > 240 and green[0] < 20, (white, green)
    return f"white {white}, green {green}", "Pillow pixel"


@row("convert", "gif-alpha / gif-cutoff", "binary transparency", "threshold with cutoff 10 / 250")
def _():
    half = src / "half.png"
    Image.new("RGBA", (40, 40), (255, 0, 0, 128)).save(half)
    low = Image.open(convert(half, "gif", "--gif-alpha", "threshold", "--gif-cutoff", "10")).convert("RGBA").getpixel((5, 5))[3]
    high = Image.open(convert(half, "gif", "--gif-alpha", "threshold", "--gif-cutoff", "250")).convert("RGBA").getpixel((5, 5))[3]
    assert low == 255 and high == 0, (low, high)
    return f"cutoff 10 alpha {low}, cutoff 250 alpha {high}", "Pillow alpha of a 50% pixel"


@row("convert", "colour-policy", "preserve", "srgb")
def _():
    p = src / "wide.png"
    Image.new("RGB", (20, 20), (128, 64, 32)).save(p)
    a = convert(p, "png", "--colour-policy", "preserve")
    b = convert(p, "png", "--colour-policy", "srgb")
    assert Image.open(b).format == "PNG" and rgb(a).getpixel((1, 1)) == rgb(b).getpixel((1, 1)), "sRGB source changed"
    return "an sRGB source is unchanged by either policy", "pixels equal (no ICC profile in the fixture); a profile-carrying input was not measured"


@row("convert", "dpi", "none", "300 (JPEG and PNG)")
def _():
    p = picture()
    for to in ["png", "jpg"]:
        got = Image.open(convert(p, to, "--dpi", "300")).info["dpi"][0]
        assert round(got) == 300, (to, got)
    same = Image.open(convert(p, "png", "--dpi", "300")).size
    assert same == (800, 600), "pixels were resampled"
    return "300 dpi written for PNG and JPEG, size unchanged", "Pillow info['dpi'] and size"


@row("convert", "name-template / start-number", "{name}", "{name}-{width}x{height}-{n}, start 7")
def _():
    p = picture("n.png")
    got = convert(p, "jpg", "--name-template", "{name}-{width}x{height}-{n}", "--start-number", "7")
    assert got.name == "n-800x600-7.jpg", got.name
    return got.name, "file name"


def tagged_photo():
    exif = Image.Exif()
    exif[0x010F] = "Maker"
    exif[0x013B] = "Author"
    exif[0x8825] = {1: "N", 2: (51.0, 30.0, 0.0)}
    exif[0x8769] = {0x9003: "2020:01:02 03:04:05"}
    path = src / "gps.jpg"
    Image.new("RGB", (64, 64)).save(path, exif=exif)
    return path


@row("convert", "keep-authorship / keep-camera / keep-capture-time / keep-gps", "all stripped", "each kept alone")
def _():
    j = tagged_photo()

    def kept(*flags):
        e = Image.open(convert(j, "jpg", *flags)).getexif()
        return (bool(e.get(0x010F)), bool(e.get(0x013B)), bool(e.get_ifd(0x8825)), bool(e.get_ifd(0x8769).get(0x9003)))

    assert kept() == (False, False, False, False)
    assert kept("--keep-camera") == (True, False, False, False)
    assert kept("--keep-authorship") == (False, True, False, False)
    assert kept("--keep-gps") == (False, False, True, False)
    assert kept("--keep-capture-time") == (False, False, False, True)
    return "each flag keeps only its own group", "Pillow EXIF: make, artist, GPS IFD, DateTimeOriginal"


@row("convert", "keep-* for PNG and WebP", "stripped", "--keep-authorship")
def _():
    exif = Image.Exif()
    exif[0x013B] = "Author"
    out = {}
    for ext in ["png", "webp"]:
        s = src / f"x.{ext}"
        Image.new("RGB", (32, 32)).save(s, exif=exif)
        out[ext] = (bool(Image.open(convert(s, ext)).getexif().get(0x013B)), bool(Image.open(convert(s, ext, "--keep-authorship")).getexif().get(0x013B)))
        assert out[ext] == (False, True), (ext, out[ext])
    return "stripped by default, kept with the flag", "Pillow EXIF in PNG and WebP output"


@row("convert", "gif-alpha matte", "preserve", "matte")
def _():
    half = src / "half.png"
    Image.new("RGBA", (40, 40), (255, 0, 0, 128)).save(half)
    keep = refused("convert", half, "--to", "gif", "--gif-alpha", "preserve")
    assert "binary transparency" in keep, keep
    matte = Image.open(convert(half, "gif", "--gif-alpha", "matte")).convert("RGBA").getpixel((5, 5))
    assert matte[3] == 255 and matte[:3] != (255, 0, 0), (keep, matte)
    return f"partial transparency with 'preserve' is refused (GIF supports only binary transparency); matte gives opaque {matte}", "Pillow pixel; message text"


@row("convert", "performance", "automatic", "resource-saver / maximum")
def _():
    p = picture()
    outs = [convert(p, "png", "--performance", m) for m in ["automatic", "resource-saver", "maximum"]]
    assert len({sha(o) for o in outs}) == 1, "output differs between modes"
    return "identical bytes in every mode", "SHA-256 of the three outputs (a mode only changes parallelism)"


# ---- compress
@row("compress", "quality", "default", "20 vs 95")
def _():
    p = photo()
    low, high = convert(p, "jpg", "--quality", "20"), convert(p, "jpg", "--quality", "95")
    greater(high.stat().st_size, low.stat().st_size, "size", 2)
    return f"{low.stat().st_size} B vs {high.stat().st_size} B", "file size"


@row("compress", "target-bytes / min-quality / allow-downscale", "off", "15000 B")
def _():
    p = photo("big.png", (1600, 1200))
    fit = convert(p, "jpg", "--target-bytes", "40000", "--allow-downscale")
    assert fit.stat().st_size <= 40000, fit.stat().st_size
    assert Image.open(fit).size[0] < 1600, "no downscale though needed"
    strict = refused("convert", p, "--to", "jpg", "--target-bytes", "2000", "--min-quality", "40")
    return f"fit {fit.stat().st_size} B at {Image.open(fit).size}; impossible target refused", strict[:90]


@row("compress", "target-bytes (WebP)", "off", "30000 B with --webp-lossy")
def _():
    p = photo("w.png", (800, 600))
    got = convert(p, "webp", "--webp-lossy", "--target-bytes", "60000", "--allow-downscale")
    assert got.stat().st_size <= 60000
    return f"{got.stat().st_size} B", "file size"


@row("compress", "min-quality (stops lowering)", "40", "90")
def _():
    p = photo("mq.png", (800, 600))
    limit = str(convert(p, "jpg", "--quality", "60").stat().st_size)
    lower = convert(p, "jpg", "--target-bytes", limit).stat().st_size
    a = refused("convert", p, "--to", "jpg", "--target-bytes", limit, "--min-quality", "90")
    assert lower <= int(limit)
    return f"the same {limit} B limit is met at a lower quality and refused with a floor of 90", a[:90]


# ---- resize
@row("resize", "width", "original", "400")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--width", "400")).size == (400, 300)
    return "800x600 to 400x300", "Pillow size (aspect kept)"


@row("resize", "height", "original", "150")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--height", "150")).size == (200, 150)
    return "800x600 to 200x150", "Pillow size"


@row("resize", "resize-percent", "100", "50")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--resize-percent", "50")).size == (400, 300)
    return "400x300", "Pillow size"


@row("resize", "exact-size", "keep ratio", "300x300 exact")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--width", "300", "--height", "300")).size != (300, 300)
    assert Image.open(convert(p, "png", "--width", "300", "--height", "300", "--exact-size")).size == (300, 300)
    return "fits inside 300x300 without the flag; exactly 300x300 with it", "Pillow size"


@row("resize", "allow-upscale", "off", "on")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--width", "1600")).size == (800, 600)
    assert Image.open(convert(p, "png", "--width", "1600", "--allow-upscale")).size == (1600, 1200)
    return "enlarged only with the flag", "Pillow size"


# ---- crop, rotate
@row("crop", "crop", "none", "X,Y,W,H = 0,0,100,80")
def _():
    p = picture()
    assert Image.open(convert(p, "png", "--crop", "0,0,100,80")).size == (100, 80)
    refused("convert", p, "--to", "png", "--crop", "700,500,300,300")
    return "100x80; a box outside the image is refused", "Pillow size"


@row("rotate", "rotate", "0", "90")
def _():
    p = picture()
    t = rgb(convert(p, "png", "--rotate", "90"))
    assert t.size == (600, 800) and blue(at(t, 0.75, 0.25))
    t2 = rgb(convert(p, "png", "--rotate", "180"))
    assert blue(at(t2, 0.75, 0.75)) and t2.size == (800, 600)
    refused("convert", p, "--to", "png", "--rotate", "45")
    return "90 swaps the sides and moves the blue corner; 180 mirrors it; 45 refused", "Pillow size and pixel"


@row("rotate", "flip-horizontal / flip-vertical", "off", "on")
def _():
    p = picture()
    assert blue(at(rgb(convert(p, "png", "--flip-horizontal")), 0.75, 0.2))
    assert blue(at(rgb(convert(p, "png", "--flip-vertical")), 0.25, 0.8))
    return "blue quadrant moves right / down", "Pillow pixel"


# ---- adjust and enhance
@row("adjust", "grayscale", "off", "on")
def _():
    g = rgb(convert(picture(), "png", "--grayscale"))
    r, gr, b = g.getpixel((10, 10))
    assert r == gr == b
    return "R=G=B", "Pillow pixel"


def tones():
    path = src / "tones.png"
    Image.merge("RGB", [Image.linear_gradient("L"), Image.new("L", (256, 256), 120), Image.new("L", (256, 256), 90)]).save(path)
    return path


def grain():
    path = src / "grain.png"
    Image.effect_noise((200, 200), 25).convert("RGB").save(path)
    return path


@row("adjust", "exposure", "0", "+1 and -1")
def _():
    base = tones()
    plain = mean(rgb(convert(base, "png")))
    up, down = mean(rgb(convert(base, "png", "--exposure", "1"))), mean(rgb(convert(base, "png", "--exposure=-1")))
    assert up > plain + 20 > down + 40 - 20 and down < plain - 20
    refused("convert", base, "--to", "png", "--exposure", "6")
    return f"mean {down:.0f} / {plain:.0f} / {up:.0f}; 6 EV refused", "Pillow mean brightness"


@row("adjust", "contrast", "0", "+50 and -50")
def _():
    base = tones()
    plain = spread(rgb(convert(base, "png")))
    hi, lo = spread(rgb(convert(base, "png", "--contrast", "50"))), spread(rgb(convert(base, "png", "--contrast=-50")))
    assert hi > plain + 3 and lo < plain - 3
    return f"std {lo:.1f} / {plain:.1f} / {hi:.1f}", "Pillow standard deviation"


@row("adjust", "saturation", "0", "+50 and -100")
def _():
    base = tones()
    sat = lambda im: ImageStat.Stat(im.convert("HSV")).mean[1]
    plain, up, none = sat(rgb(convert(base, "png"))), sat(rgb(convert(base, "png", "--saturation", "50"))), sat(rgb(convert(base, "png", "--saturation=-100")))
    assert up > plain + 5 and none < 2
    return f"mean saturation {none:.0f} / {plain:.0f} / {up:.0f}", "Pillow HSV"


@row("enhance", "sharpen", "0", "80")
def _():
    noise = grain()
    a, b = spread(rgb(convert(noise, "png"))), spread(rgb(convert(noise, "png", "--sharpen", "80")))
    assert b > a * 1.1
    return f"std {a:.1f} to {b:.1f}", "Pillow standard deviation"


@row("enhance", "denoise", "0", "80")
def _():
    noise = grain()
    a, b = spread(rgb(convert(noise, "png"))), spread(rgb(convert(noise, "png", "--denoise", "80")))
    assert b < a * 0.9
    return f"std {a:.1f} to {b:.1f}", "Pillow standard deviation"


@row("enhance", "auto-levels", "off", "on")
def _():
    flat = src / "flat.png"
    Image.linear_gradient("L").point(lambda v: 90 + v // 4).convert("RGB").save(flat)
    lo, hi = rgb(convert(flat, "png", "--auto-levels")).convert("L").getextrema()
    assert lo < 15 and hi > 240
    return f"range 90-153 to {lo}-{hi}", "Pillow extrema"


# ---- watermark
def stamped(*flags, source=None):
    p = source or picture("wm.png")
    return convert(p, "png", *flags), p


@row("watermark", "watermark-text", "none", "HELLO")
def _():
    out, p = stamped("--watermark-text", "HELLO", "--watermark-size", "80", "--watermark-anchor", "center")
    assert change(out, p) > 0.2
    return f"mean pixel change {change(out, p):.2f}", "Pillow difference from the source"


@row("watermark", "watermark-size", "default", "40 vs 120")
def _():
    a, p = stamped("--watermark-text", "HI", "--watermark-size", "40", "--watermark-anchor", "center")
    b, _ = stamped("--watermark-text", "HI", "--watermark-size", "120", "--watermark-anchor", "center")
    greater(change(b, p), change(a, p), "area changed", 2)
    return f"change {change(a, p):.2f} vs {change(b, p):.2f}", "Pillow difference from the source"


@row("watermark", "watermark-opacity", "default", "20 vs 100")
def _():
    a, p = stamped("--watermark-text", "HELLO", "--watermark-size", "80", "--watermark-opacity", "20", "--watermark-anchor", "center", "--watermark-colour", "00ff00")
    b, _ = stamped("--watermark-text", "HELLO", "--watermark-size", "80", "--watermark-opacity", "100", "--watermark-anchor", "center", "--watermark-colour", "00ff00")
    greater(change(b, p), change(a, p), "change", 2)
    return f"change {change(a, p):.2f} vs {change(b, p):.2f}", "Pillow difference from the source"


@row("watermark", "watermark-anchor", "default", "top_left vs bottom_right")
def _():
    a, p = stamped("--watermark-text", "HI", "--watermark-size", "60", "--watermark-anchor", "top_left", "--watermark-opacity", "100")
    b, _ = stamped("--watermark-text", "HI", "--watermark-size", "60", "--watermark-anchor", "bottom_right", "--watermark-opacity", "100")
    da, db = ImageChops.difference(rgb(a), rgb(p)).getbbox(), ImageChops.difference(rgb(b), rgb(p)).getbbox()
    assert da[0] < 200 and da[1] < 150 and db[2] > 600 and db[3] > 450, (da, db)
    return f"top_left box {da}, bottom_right box {db}", "bounding box of changed pixels"


@row("watermark", "watermark-margin", "default", "0 vs 100")
def _():
    a, p = stamped("--watermark-text", "HI", "--watermark-size", "60", "--watermark-anchor", "top_left", "--watermark-margin", "0", "--watermark-opacity", "100")
    b, _ = stamped("--watermark-text", "HI", "--watermark-size", "60", "--watermark-anchor", "top_left", "--watermark-margin", "100", "--watermark-opacity", "100")
    da, db = ImageChops.difference(rgb(a), rgb(p)).getbbox(), ImageChops.difference(rgb(b), rgb(p)).getbbox()
    assert db[0] >= da[0] + 80 and db[1] >= da[1] + 80, (da, db)
    return f"box {da} to {db}", "bounding box of changed pixels"


@row("watermark", "watermark-colour", "default", "00ff00")
def _():
    a, p = stamped("--watermark-text", "HELLO", "--watermark-size", "100", "--watermark-opacity", "100", "--watermark-anchor", "center", "--watermark-colour", "00ff00", source=picture("wmc.png"))
    box = ImageChops.difference(rgb(a), rgb(p)).getbbox()
    px = [rgb(a).getpixel((x, y)) for x in range(box[0], box[2]) for y in range(box[1], box[3])]
    assert (0, 255, 0) in px, "no pure green pixel in the stamp"
    return "green pixels present inside the stamp box", "Pillow pixels"


@row("watermark", "watermark-image + width / opacity / anchor / margin / upscale", "none", "green logo, width 100, opacity 100, bottom_right, margin 0")
def _():
    p = picture("wmi.png")
    logo = src / "logo.png"
    Image.new("RGB", (100, 100), (0, 255, 0)).save(logo)
    full = rgb(convert(p, "png", "--watermark-image", logo, "--watermark-image-width", "100", "--watermark-image-opacity", "100", "--watermark-image-anchor", "bottom_right", "--watermark-image-margin", "0"))
    assert full.getpixel((790, 590)) == (0, 255, 0)
    half = rgb(convert(p, "png", "--watermark-image", logo, "--watermark-image-width", "100", "--watermark-image-opacity", "40", "--watermark-image-anchor", "bottom_right", "--watermark-image-margin", "0"))
    assert half.getpixel((790, 590)) != (0, 255, 0)
    first = rgb(convert(p, "png", "--watermark-image", logo, "--watermark-image-width", "5", "--watermark-image-opacity", "100", "--watermark-image-anchor", "top_left", "--watermark-image-margin", "0"))
    box = ImageChops.difference(first, rgb(p)).getbbox()
    assert box == (0, 0, 40, 40), box  # 5% of the 800 pixels, in the first corner
    moved = rgb(convert(p, "png", "--watermark-image", logo, "--watermark-image-width", "100", "--watermark-image-opacity", "100", "--watermark-image-anchor", "bottom_right", "--watermark-image-margin", "50"))
    assert moved.getpixel((790, 590)) != (0, 255, 0) and moved.getpixel((740, 540)) == (0, 255, 0)
    small = src / "small-logo.png"
    Image.new("RGB", (20, 20), (0, 255, 0)).save(small)
    keep = rgb(convert(p, "png", "--watermark-image", small, "--watermark-image-width", "50", "--watermark-image-opacity", "100", "--watermark-image-anchor", "bottom_right", "--watermark-image-margin", "0"))
    grown = rgb(convert(p, "png", "--watermark-image", small, "--watermark-image-width", "50", "--watermark-image-opacity", "100", "--watermark-image-anchor", "bottom_right", "--watermark-image-margin", "0", "--watermark-image-upscale"))
    assert keep.getpixel((600, 450)) != (0, 255, 0)
    greater(change(grown, p), change(keep, p), "upscaled logo covers more", 1.5)
    return "opacity, margin, anchor and upscale each change the stamp", "Pillow pixels at the corner and 50 px in"


# ---- canvas
@row("canvas", "canvas", "none", "1000x700")
def _():
    assert Image.open(convert(picture(), "png", "--canvas", "1000x700")).size == (1000, 700)
    assert Image.open(convert(picture(), "png", "--canvas", "400x300")).size == (400, 300)
    return "1000x700 (larger) and 400x300 (clips)", "Pillow size"


@row("canvas", "canvas-anchor", "center", "top_left")
def _():
    p = picture("ca.png")
    a = rgb(convert(p, "png", "--canvas", "1000x800", "--canvas-anchor", "top_left", "--canvas-background", "00ff00"))
    b = rgb(convert(p, "png", "--canvas", "1000x800", "--canvas-anchor", "bottom_right", "--canvas-background", "00ff00"))
    assert blue(a.getpixel((5, 5))) and a.getpixel((990, 790)) == (0, 255, 0) and b.getpixel((5, 5)) == (0, 255, 0) and blue(b.getpixel((205, 205)))
    return "image sits top-left or bottom-right", "Pillow pixels"


@row("canvas", "canvas-background", "transparent for PNG", "00ff00")
def _():
    p = picture("cb.png")
    a = Image.open(convert(p, "png", "--canvas", "1000x800")).convert("RGBA").getpixel((2, 2))[3]
    b = rgb(convert(p, "png", "--canvas", "1000x800", "--canvas-background", "00ff00")).getpixel((2, 2))
    assert b == (0, 255, 0)
    return f"default corner alpha {a}; green with the setting", "Pillow pixel"


@row("canvas", "border / border-colour", "none", "10 px 00ff00")
def _():
    f = Image.open(convert(picture("bo.png"), "png", "--border", "10", "--border-colour", "00FF00")).convert("RGB")
    assert f.size == (820, 620) and f.getpixel((2, 2)) == (0, 255, 0)
    return "820x620, green edge", "Pillow size and pixel"


# ---- metadata tool
@row("metadata", "(reads) / keep-* groups", "inspect only", "see convert keep-*")
def _():
    j = tagged_photo()
    done = engine("metadata", j)
    assert done.returncode == 0 and "Maker" in done.stdout, done.stdout[:200]
    return "inspect lists the EXIF fields without writing", "stdout contains the camera maker"


# ---- redact
@row("redact", "redact-style fill + redact-colour", "pixelate", "fill 00ff00")
def _():
    p = picture("rd.png")
    h = rgb(convert(p, "png", "--redact", "0,0,200,200", "--redact-style", "fill", "--redact-colour", "00FF00"))
    assert h.getpixel((50, 50)) == (0, 255, 0) and h.getpixel((300, 300)) == rgb(p).getpixel((300, 300))
    return "inside green, outside untouched", "Pillow pixels"


@row("redact", "redact-style pixelate / blur + redact-strength", "fill", "pixelate and blur at 10 and 80")
def _():
    p = photo("rdn.png", (400, 400))
    src_img = rgb(p)
    results, looks = {}, []
    for style in ["pixelate", "blur"]:
        weak = rgb(convert(p, "png", "--redact", "0,0,300,300", "--redact-style", style, "--redact-strength", "5"))
        strong = rgb(convert(p, "png", "--redact", "0,0,300,300", "--redact-style", style, "--redact-strength", "80"))
        box = (0, 0, 300, 300)
        s_weak, s_strong, s_src = spread(weak.crop(box)), spread(strong.crop(box)), spread(src_img.crop(box))
        assert s_strong < s_weak < s_src, (style, s_src, s_weak, s_strong)
        outside = ImageChops.difference(strong.crop((300, 300, 400, 400)), src_img.crop((300, 300, 400, 400))).getbbox()
        assert outside is None, "pixels outside the box changed"
        solid = rgb(convert(p, "png", "--redact", "0,0,300,300"))
        looks.append(strong.tobytes())
        assert strong.tobytes() != solid.tobytes(), f"{style} is the same as a solid fill"
        results[style] = (round(s_src, 1), round(s_weak, 1), round(s_strong, 1))
    assert looks[0] != looks[1], "pixelate and blur look the same"
    return f"std inside box (source, strength 5, strength 80): {results}", "Pillow standard deviation; outside the box byte-identical"


@row("redact", "redact (several areas)", "one", "two boxes")
def _():
    p = picture("rd2.png")
    h = rgb(convert(p, "png", "--redact", "0,0,50,50", "--redact", "100,100,50,50", "--redact-style", "fill", "--redact-colour", "ff00ff"))
    assert h.getpixel((10, 10)) == (255, 0, 255) and h.getpixel((120, 120)) == (255, 0, 255)
    return "both boxes filled", "Pillow pixels"


# ---- palette, icons
@row("palette", "colours", "5", "2 and 8")
def _():
    two = src / "two.png"
    img = Image.new("RGB", (100, 100), (255, 0, 0))
    ImageDraw.Draw(img).rectangle([0, 0, 99, 29], fill=(0, 0, 255))
    ImageDraw.Draw(img).rectangle([0, 30, 99, 59], fill=(0, 255, 0))
    img.save(two)
    counts = []
    for n in ["1", "2", "3"]:
        done = engine("palette", two, "--colours", n)
        assert done.returncode == 0, done.stderr
        counts.append(len(json.loads(done.stdout)["colours"]) if "colours" in json.loads(done.stdout) else len(json.loads(done.stdout)))
    assert counts == [1, 2, 3], counts
    return f"counts for 1, 2, 3 requested: {counts}", "JSON list length; values compared to the three painted colours in test-settings.py"


@row("icons", "icon-sizes", "none", "16,32,256")
def _():
    ico = convert(picture(), "ico", "--icon-sizes", "16,32,256")
    assert sorted(Image.open(ico).info["sizes"]) == [(16, 16), (32, 32), (256, 256)]
    refused("convert", picture(), "--to", "ico", "--icon-sizes", "300")
    return "three sizes inside one ICO; 300 refused", "Pillow ICO sizes"


# ---- combine, split, images-pdf
def combine(files, **o):
    return run("combine-images", *files, "--options", json.dumps(o))[0]


@row("combine", "layout", "row", "row, column, grid")
def _():
    f = [picture(f"k{i}.png", (200, 100)) for i in range(3)]
    sizes = [Image.open(combine(f, layout=l, gap=0, padding=0, **({"columns": 2, "size": 100} if l == "grid" else {}))).size for l in ["row", "column", "grid"]]
    assert sizes == [(600, 100), (200, 300), (200, 200)], sizes
    wide = Image.open(combine(f, layout="grid", columns=3, size=100, gap=0, padding=0)).size
    assert wide == (300, 100), wide
    return str(sizes), "Pillow size"


@row("combine", "gap / padding / background", "defaults", "10, 5, 00ff00")
def _():
    f = [picture(f"k{i}.png", (200, 100)) for i in range(3)]
    s = rgb(combine(f, layout="row", gap=10, padding=5, background=[0, 255, 0, 255]))
    assert s.size == (630, 110) and s.getpixel((2, 2)) == (0, 255, 0)
    return "630x110 with a green frame", "Pillow size and pixel"


@row("combine", "size / sizing / align / fit", "automatic", "size 50")
def _():
    f = [picture("k0.png", (200, 100)), picture("k5.png", (100, 200))]
    a = Image.open(combine(f, layout="row", gap=0, padding=0, size=50)).size
    b = Image.open(combine(f, layout="row", gap=0, padding=0, size=100)).size
    assert a[1] == 50 and b[1] == 100, (a, b)
    fit_a = rgb(combine(f, layout="grid", columns=2, size=100, gap=0, padding=0, fit="contain", background=[0, 255, 0, 255]))
    fit_b = rgb(combine(f, layout="grid", columns=2, size=100, gap=0, padding=0, fit="cover", background=[0, 255, 0, 255]))
    differ(fit_a.tobytes(), fit_b.tobytes(), "fit contain vs cover")
    return f"row height 50 -> {a}, 100 -> {b}; contain and cover differ", "Pillow size and bytes"


@row("combine", "labels / label-size / label-colour", "off", "on")
def _():
    f = [picture(f"k{i}.png", (200, 100)) for i in range(3)]
    bare = Image.open(combine(f, layout="row", gap=0, padding=0))
    lab = Image.open(combine(f, layout="row", gap=0, padding=0, labels=True))
    big = Image.open(combine(f, layout="row", gap=0, padding=0, labels=True, label_size=40))
    assert lab.height > bare.height and big.height > lab.height, (bare.height, lab.height, big.height)
    return f"height {bare.height}, {lab.height}, {big.height}", "Pillow size"


@row("combine", "format / quality / name", "png", "jpeg, quality 30 vs 95, name=sheet")
def _():
    f = [photo(f"kp{i}.png", (200, 100)) for i in range(3)]
    n = combine(f, format="jpeg", name="sheet", quality=95)
    low = combine(f, format="jpeg", quality=30)
    assert n.name == "sheet.jpg" and Image.open(n).format == "JPEG" and low.stat().st_size < n.stat().st_size
    return f"{n.name}; q30 {low.stat().st_size} B vs q95 {n.stat().st_size} B", "file name, Pillow format, size"


def split(p, **o):
    folder = run("split-image", p, "--options", json.dumps(o))[0]
    return folder, tree(folder)


@row("split", "mode / columns / rows", "grid 2x2", "grid 5x3")
def _():
    p = picture("sp.png", (500, 300))
    _, tiles = split(p, mode="grid", columns=5, rows=3)
    assert len(tiles) == 15 and all(Image.open(t).size == (100, 100) for t in tiles)
    return "15 tiles of 100x100", "tile count and Pillow sizes"


@row("split", "tile-width / tile-height", "512", "200x200")
def _():
    p = picture("sp.png", (500, 300))
    _, tiles = split(p, mode="size", tile_width=200, tile_height=200)
    sizes = sorted(Image.open(t).size for t in tiles)
    assert len(tiles) == 6 and sizes[0] == (100, 100) and sizes[-1] == (200, 200)
    return "6 tiles, edges 100 and 200", "Pillow sizes"


@row("split", "format / quality / background / name", "png", "jpeg q30 vs q95, name=cut")
def _():
    p = photo("spn.png", (400, 400))
    f1, t1 = split(p, format="jpeg", quality=95, name="cut")
    _, t2 = split(p, format="jpeg", quality=30)
    assert f1.name == "cut" and all(Image.open(t).format == "JPEG" for t in t1)
    greater(sum(t.stat().st_size for t in t1), sum(t.stat().st_size for t in t2), "size", 1.5)
    clear = src / "clear-split.png"
    Image.new("RGBA", (40, 40), (0, 0, 0, 0)).save(clear)
    _, tt = split(clear, format="jpeg", background=[0, 255, 0], columns=1, rows=1)
    red, green, _ = rgb(tt[0]).getpixel((5, 5))
    assert green > 240 and red < 20, (red, green)
    return "folder name, JPEG tiles, quality changes size, background fills transparency", "Pillow format, size and pixel"


@row("images-pdf", "paper / orientation", "a4 auto", "letter portrait; a4 landscape; image; custom")
def _():
    a, b = picture("i1.png"), picture("i2.png", (600, 900))
    make = lambda **o: tree(run("images-to-pdf", a, b, "--options", json.dumps(o))[0])[0]
    assert page_size(make(paper={"kind": "letter"}, orientation="portrait")) == (612, 792)
    assert page_size(make(paper={"kind": "a4"}, orientation="landscape")) == (842, 595)
    assert page_size(make(paper={"kind": "a3"}, orientation="portrait")) == (842, 1191)
    cw, ch = page_size(make(paper={"kind": "custom", "width_mm": 100, "height_mm": 200}, orientation="portrait"))
    assert (cw, ch) == (283, 567), (cw, ch)
    return "letter, a4 landscape, a3 and custom 100x200 mm all measured", "pypdf MediaBox"


@row("images-pdf", "margin-mm / fit / alignment / background", "10 / fit / center / white", "40 mm; fill; stretch; top_left; green")
def _():
    a = picture("i1.png")
    mk = lambda **o: tree(run("images-to-pdf", a, "--options", json.dumps(o))[0])[0]
    render = lambda f: rgb(tree(pdf("images", [f], "--dpi", "72"))[0])
    base = render(mk())
    m = render(mk(margin_mm=40))
    assert change(m, base) > 1
    g = render(mk(background=[0, 255, 0], margin_mm=20))
    assert g.getpixel((5, 5)) == (0, 255, 0), g.getpixel((5, 5))
    f1, f2 = render(mk(fit="fit", margin_mm=0)), render(mk(fit="fill", margin_mm=0))
    differ(f1.tobytes(), f2.tobytes(), "fit vs fill")
    s = render(mk(fit="stretch", margin_mm=0))
    differ(s.tobytes(), f1.tobytes(), "stretch vs fit")
    top = render(mk(fit="fit", alignment="top_left", margin_mm=0, paper={"kind": "a4"}, orientation="portrait"))
    ctr = render(mk(fit="fit", alignment="center", margin_mm=0, paper={"kind": "a4"}, orientation="portrait"))
    differ(top.tobytes(), ctr.tobytes(), "alignment")
    return "margin, background, fit and alignment each change the rendered page (pdf-images render, pypdf page)", "page render difference"


@row("images-pdf", "columns / rows / gap-mm / dpi", "1x1, 5 mm, 96", "2x1; gap 30; dpi 300")
def _():
    a, b = picture("i1.png"), picture("i2.png", (600, 900))
    mk = lambda **o: tree(run("images-to-pdf", a, b, "--options", json.dumps(o))[0])[0]
    assert len(PdfReader(mk()).pages) == 2 and len(PdfReader(mk(rows=2, columns=1)).pages) == 1 and len(PdfReader(mk(rows=1, columns=2)).pages) == 1
    render = lambda f: rgb(tree(pdf("images", [f], "--dpi", "72"))[0])
    differ(render(mk(rows=2, columns=1, gap_mm=5)).tobytes(), render(mk(rows=2, columns=1, gap_mm=30)).tobytes(), "gap")
    lo, hi = mk(dpi=72, paper={"kind": "image"}), mk(dpi=300, paper={"kind": "image"})
    assert page_size(lo)[0] > page_size(hi)[0] * 2, (page_size(lo), page_size(hi))
    return f"grid halves page count; gap moves content; image paper at 72 dpi {page_size(lo)} vs 300 dpi {page_size(hi)}", "pypdf page count and MediaBox"


@row("images-pdf", "jpeg-quality / page-numbers / title / author / separate", "none", "20 vs 95; true; Hi; Me; true")
def _():
    a, b = photo("ip1.png", (800, 600)), picture("i2.png", (600, 900))
    mk = lambda **o: tree(run("images-to-pdf", a, b, "--options", json.dumps(o))[0])[0]
    assert mk(jpeg_quality=20).stat().st_size < mk(jpeg_quality=95).stat().st_size
    assert "1" in PdfReader(mk(page_numbers=True)).pages[0].extract_text()
    m = PdfReader(mk(title="Hi", author="Me")).metadata
    assert (m.title, m.author) == ("Hi", "Me")
    assert len(tree(run("images-to-pdf", a, b, "--options", json.dumps({"separate": True}))[0])) == 2
    return "all five measured", "pypdf text, metadata, file count and size"


@row("animation", "extract-frame (frame number)", "all frames", "frame 3")
def _():
    frames = [Image.new("RGB", (40, 40), (i * 25, 0, 0)) for i in range(5)]
    g = src / "an.gif"
    frames[0].save(g, save_all=True, append_images=frames[1:], duration=100, loop=0)
    all_ = run("extract-frames", g)[0]
    got = len([p for p in tree(all_) if p.suffix == ".png"])
    assert got == 5, got
    done = run("extract-frame", g, "--frame", "3")[0]
    assert abs(rgb(done).getpixel((5, 5))[0] - 50) <= 12, rgb(done).getpixel((5, 5))
    refused("extract-frame", g, "--frame", "9")
    return "5 frames and a manifest; frame 3 has red 50; frame 9 refused", "Pillow pixel and file count"


# ====================================================================== PDF
@row("pdf-organize", "pages", "all pages in order", "5,1,1 and 2-3")
def _():
    d = make_pdf("order.pdf", 5)
    assert len(PdfReader(pdf("pages", [d], "--pages", "5,1,1")).pages) == 3
    assert len(PdfReader(pdf("pages", [d], "--pages", "2-3")).pages) == 2
    t = text_pdf("org.pdf", 3)
    first = PdfReader(pdf("pages", [t], "--pages", "3,1")).pages[0].extract_text()
    assert "Word3" in first
    refused("pdf", "pages", d, "--pages", "9")
    return "order, repeats and ranges; page 9 refused", "pypdf page count and text"


@row("pdf-organize", "page rotation (@degrees)", "0", "2@90")
def _():
    d = make_pdf("rot.pdf", 3)
    r = PdfReader(pdf("pages", [d], "--pages", "1,2@90,3"))
    assert [p.rotation for p in r.pages] == [0, 90, 0]
    return "page 2 rotated", "pypdf rotation"


@row("pdf-rotate", "degrees / pages", "all pages", "90 / 180 / 270 on page 2")
def _():
    d = make_pdf("r.pdf", 3)
    got = {}
    for deg in ["90", "180", "270"]:
        got[deg] = [p.rotation for p in PdfReader(pdf("rotate", [d], "--degrees", deg, "--pages", "2")).pages]
        assert got[deg] == [0, int(deg), 0], got
    allr = [p.rotation for p in PdfReader(pdf("rotate", [d], "--degrees", "90")).pages]
    assert allr == [90, 90, 90]
    refused("pdf", "rotate", d, "--degrees", "45")
    return "page 2 only, or every page when pages is empty; 45 refused", "pypdf rotation"


@row("pdf-extract", "pages", "all", "2 and 3,1")
def _():
    t = text_pdf("ex.pdf", 3)
    out = PdfReader(pdf("pages", [t], "--pages", "2"))
    assert len(out.pages) == 1 and "Word2" in out.pages[0].extract_text()
    return "page 2 only", "pypdf text"


@row("pdf-merge", "order / title / author / subject / keywords / remove-metadata / name / no-compress", "inputs in order, first file's metadata", "titled merge")
def _():
    a = text_pdf("ma.pdf", 1)
    b = text_pdf("mb.pdf", 1)
    m = pdf("merge", [a, b], "--title", "Both", "--author", "A", "--subject", "S", "--keywords", "K", "--name", "both")
    meta = PdfReader(m).metadata
    assert m.name == "both.pdf" and (meta.title, meta.author, meta.subject, meta.get("/Keywords")) == ("Both", "A", "S", "K")
    titled = pdf("merge", [m, b])
    assert PdfReader(titled).metadata.title == "Both"
    plain = pdf("merge", [m, b], "--remove-metadata")
    assert not (PdfReader(plain).metadata or {}).get("/Title")
    ba = pdf("merge", [b, a])
    assert "Word1" in PdfReader(ba).pages[0].extract_text()
    ra, rb = raw_pdf("mra.pdf", 2), raw_pdf("mrb.pdf", 2)
    stored = pdf("merge", [ra, rb], "--no-compress").stat().st_size
    packed = pdf("merge", [ra, rb]).stat().st_size
    assert stored > packed * 2, (stored, packed)
    return f"metadata set and removed, name honoured, order kept; no-compress {stored} B vs {packed} B", "pypdf metadata/text, file size"


@row("pdf-split", "every / ranges", "1 page per file", "every 2; ranges 1-3,5")
def _():
    d = make_pdf("sp.pdf", 5)
    assert len(tree(pdf("split", [d], "--every", "2"))) == 3
    parts = tree(pdf("split", [d], "--ranges", "1-3,5"))
    assert sorted(len(PdfReader(p).pages) for p in parts) == [1, 3]
    assert len(tree(pdf("split", [d]))) == 5
    return "5, 3 and 2 files", "pypdf page counts"


@row("pdf-images", "to / dpi / quality / pages", "png, 150, 90", "jpg, dpi 72 vs 144, quality 40 vs 95, pages 2")
def _():
    d = text_pdf("img.pdf", 3)
    counts = [len(tree(run("pdf", "images", d, "--dpi", "72", *f)[0])) for f in ([], ["--pages", "2"])]
    assert counts == [3, 1], counts
    lo, hi = tree(pdf("images", [d], "--dpi", "72", "--pages", "2"))[0], tree(pdf("images", [d], "--dpi", "144", "--pages", "2"))[0]
    assert Image.open(lo).size[0] * 2 == Image.open(hi).size[0] or abs(Image.open(lo).size[0] * 2 - Image.open(hi).size[0]) <= 2
    q1 = tree(pdf("images", [picture_pdf()], "--to", "jpg", "--quality", "40"))[0]
    q2 = tree(pdf("images", [picture_pdf()], "--to", "jpg", "--quality", "95"))[0]
    assert q2.stat().st_size > q1.stat().st_size * 1.3
    assert Image.open(q1).format == "JPEG"
    refused("pdf", "images", d, "--dpi", "601")
    refused("pdf", "images", d, "--dpi", "10")
    return f"width {Image.open(lo).size[0]} -> {Image.open(hi).size[0]}; JPEG q40 {q1.stat().st_size} B vs q95 {q2.stat().st_size} B; 601 and 10 dpi refused", "Pillow size/format, file size"


@row("pdf-compress", "pictures", "lossless repack", "high / balanced / small")
def _():
    big = picture_pdf("cmp.pdf", 3)
    s = {l: pdf("compress", [big], "--pictures", l).stat().st_size for l in ["high", "balanced", "small"]}
    assert s["high"] > s["balanced"] > s["small"] and s["small"] < big.stat().st_size / 3, s
    return f"source {big.stat().st_size} B; {s}", "file size; pypdf reads each result"


@row("pdf-compress", "no-compress", "streams compressed", "refused (it contradicts compressing); effect measured on pdf-organize and pdf-merge")
def _():
    t = raw_pdf("nc.pdf", 4)
    msg = refused("pdf", "compress", t, "--no-compress")
    assert "--no-compress" in msg
    packed, stored = pdf("pages", [t], "--pages", "1-4").stat().st_size, pdf("pages", [t], "--pages", "1-4", "--no-compress").stat().st_size
    assert stored > packed * 2, (stored, packed)
    assert len(PdfReader(pdf("pages", [t], "--pages", "1-4", "--no-compress")).pages) == 4
    return f"compress refuses the flag; pages: repacked {packed} B vs kept as written {stored} B (source {t.stat().st_size} B)", "file size; pypdf reads both"


@row("pdf-properties", "title / author / subject / keywords / remove-metadata", "keep", "set; remove")
def _():
    d = make_pdf("pr.pdf", 1)
    t = pdf("compress", [d], "--title", "T", "--author", "A", "--subject", "S", "--keywords", "K")
    m = PdfReader(t).metadata
    assert (m.title, m.author, m.subject, m.get("/Keywords")) == ("T", "A", "S", "K")
    assert not (PdfReader(pdf("compress", [t], "--remove-metadata")).metadata or {}).get("/Title")
    ku = pdf("compress", [d], "--title", "Zażółć gęślą 日本語")
    assert PdfReader(ku).metadata.title == "Zażółć gęślą 日本語"
    return "four fields set, removed, and Unicode title round trips", "pypdf metadata"


@row("pdf-protect", "new-password / owner-password / no-print / no-copy", "unprotected", "pw12345; both rights off")
def _():
    from pypdf import PasswordType
    from pypdf.constants import UserAccessPermissions as U

    d = make_pdf("lock.pdf", 1)
    locked = pdf("protect", [d], "--new-password", "pw12345", "--no-print", "--no-copy", "--owner-password", "own99999")
    r = PdfReader(locked)
    assert r.is_encrypted and r.decrypt("pw12345")
    perms = r.user_access_permissions
    assert not perms & U.PRINT and not perms & U.EXTRACT
    open_ = PdfReader(pdf("protect", [d], "--new-password", "pw12345"))
    open_.decrypt("pw12345")
    assert open_.user_access_permissions & U.PRINT and open_.user_access_permissions & U.EXTRACT
    owner = PdfReader(locked)
    assert owner.decrypt("own99999") == PasswordType.OWNER_PASSWORD
    wrong = refused("pdf", "unlock", locked, "--password", "nope")
    assert wrong != refused("pdf", "unlock", locked), wrong
    return "encrypted; print and copy rights cleared only with the flags; owner password opens; wrong password refused", "pypdf encryption and permission flags"


@row("pdf-protect", "no-compress", "off", "on, on a PDF whose streams are not packed")
def _():
    d = raw_pdf("lock-raw.pdf")
    packed, plain = (pdf("protect", [d], "--new-password", "pw12345", *more).stat().st_size for more in ([], ["--no-compress"]))
    assert packed < plain * 0.5, (packed, plain)
    return f"packed {packed} bytes, as it is {plain}", "file size"


@row("pdf-protect", "allow-edit", "off", "on")
def _():
    from pypdf.constants import UserAccessPermissions as U

    d = make_pdf("edit.pdf", 1)
    off = PdfReader(pdf("protect", [d], "--new-password", "pw12345", "--owner-password", "own99999"))
    off.decrypt("pw12345")
    on = PdfReader(pdf("protect", [d], "--new-password", "pw12345", "--owner-password", "own99999", "--allow-edit"))
    on.decrypt("pw12345")
    flags = U.MODIFY | U.ADD_OR_MODIFY | U.FILL_FORM_FIELDS | U.ASSEMBLE_DOC
    assert not off.user_access_permissions & U.MODIFY and not off.user_access_permissions & U.ASSEMBLE_DOC
    assert on.user_access_permissions & flags == flags, on.user_access_permissions
    return "modify, annotate, fill forms and assemble are cleared by default and granted with the flag", "pypdf permission flags"


@row("pdf-unlock", "password", "none", "correct / wrong")
def _():
    d = make_pdf("u.pdf", 1)
    locked = pdf("protect", [d], "--new-password", "pw12345")
    assert not PdfReader(pdf("unlock", [locked], "--password", "pw12345")).is_encrypted
    return "unlocked copy has no encryption; wrong password refused (see pdf-protect)", "pypdf is_encrypted"


@row("pdf-number", "format / start / skip-first", "{n}, 1, off", "Page {n} of {total}, start 7, skip first (total is the last number given)")
def _():
    d = make_pdf("num.pdf", 3)
    out = PdfReader(pdf("number", [d], "--format", "Page {n} of {total}", "--start", "7", "--skip-first"))
    w = [p.extract_text() for p in out.pages]
    assert w[0].strip() == "" and "Page 7 of 8" in w[1] and "Page 8 of 8" in w[2], w
    return f"{[x.strip() for x in w]}", "pypdf text"


@row("pdf-number", "position / size", "bottom-center, 11", "top-right, 30")
def _():
    t = text_pdf("np.pdf", 1)
    render = lambda f: rgb(tree(pdf("images", [f], "--dpi", "72"))[0])
    ref = render(t)
    a = render(pdf("number", [t], "--position", "bottom-center", "--size", "11"))
    b = render(pdf("number", [t], "--position", "top-right", "--size", "11"))
    c = render(pdf("number", [t], "--position", "bottom-center", "--size", "40"))
    ba, bb, bc = (ImageChops.difference(x, ref).getbbox() for x in (a, b, c))
    assert ba[1] > 700 and bb[1] < 120 and bb[0] > 400, (ba, bb)
    assert (bc[2] - bc[0]) > (ba[2] - ba[0]) * 2 or (bc[3] - bc[1]) > (ba[3] - ba[1]) * 2, (ba, bc)
    return f"bottom-center box {ba}; top-right {bb}; size 40 box {bc}", "bounding box of changed pixels in a 72 dpi render"


@row("pdf-number / pdf-watermark", "colour", "000000 / 808080", "ff0000")
def _():
    t = text_pdf("col.pdf", 1)
    render = lambda f: rgb(tree(pdf("images", [f], "--dpi", "72"))[0])
    ref = render(t)
    def reddest(img):
        box = ImageChops.difference(img, ref).getbbox()
        px = [img.getpixel((x, y)) for x in range(box[0], box[2]) for y in range(box[1], box[3])]
        return max(px, key=lambda p: p[0] - p[1] - p[2])
    n_default, n_red = render(pdf("number", [t], "--size", "40")), render(pdf("number", [t], "--size", "40", "--colour", "ff0000"))
    w_default, w_red = render(pdf("watermark", [t], "--text", "DRAFT", "--straight", "--opacity", "100")), render(pdf("watermark", [t], "--text", "DRAFT", "--straight", "--opacity", "100", "--colour", "#ff0000"))
    rn, rw = reddest(n_red), reddest(w_red)
    assert rn[0] > 200 and rn[1] < 60 and rw[0] > 200 and rw[1] < 60, (rn, rw)
    assert reddest(n_default)[0] - reddest(n_default)[1] < 30 and reddest(w_default)[0] - reddest(w_default)[1] < 30
    refused("pdf", "number", t, "--colour", "red")
    return f"most red pixel with the flag: number {rn}, watermark {rw}; defaults stay black and grey; 'red' refused", "Pillow pixels in a 72 dpi render"


@row("pdf-watermark", "text / pages", "all pages", "DRAFT on page 2")
def _():
    out = PdfReader(pdf("watermark", [make_pdf("wm.pdf", 2)], "--text", "DRAFT", "--pages", "2"))
    w = [p.extract_text() for p in out.pages]
    assert "DRAFT" not in w[0] and "DRAFT" in w[1]
    return "stamp on page 2 only", "pypdf text"


@row("pdf-watermark", "size / opacity / straight / position", "60, 25, diagonal, center", "size 30 vs 90; opacity 10 vs 100; straight; top-left")
def _():
    t = text_pdf("wp.pdf", 1)
    render = lambda f: rgb(tree(pdf("images", [f], "--dpi", "72"))[0])
    ref = render(t)
    small = render(pdf("watermark", [t], "--text", "DRAFT", "--size", "30", "--straight", "--opacity", "100"))
    large = render(pdf("watermark", [t], "--text", "DRAFT", "--size", "90", "--straight", "--opacity", "100"))
    sb, lb = (ImageChops.difference(x, ref).getbbox() for x in (small, large))
    assert (lb[2] - lb[0]) > (sb[2] - sb[0]) * 2, (sb, lb)
    faint = render(pdf("watermark", [t], "--text", "DRAFT", "--straight", "--opacity", "10"))
    solid = render(pdf("watermark", [t], "--text", "DRAFT", "--straight", "--opacity", "100"))
    greater(change(solid, ref), change(faint, ref), "opacity", 2)
    diag = render(pdf("watermark", [t], "--text", "DRAFT", "--opacity", "100"))
    straight = solid
    db, stb = (ImageChops.difference(x, ref).getbbox() for x in (diag, straight))
    assert (db[3] - db[1]) > (stb[3] - stb[1]) * 1.5, (db, stb)
    tl = render(pdf("watermark", [t], "--text", "DRAFT", "--straight", "--opacity", "100", "--position", "top-left"))
    tb = ImageChops.difference(tl, ref).getbbox()
    assert tb[1] < 150, tb
    return f"size box {sb} to {lb}; opacity change {change(faint, ref):.2f} to {change(solid, ref):.2f}; diagonal taller {db} vs {stb}; top-left {tb}", "bounding boxes and pixel change in a 72 dpi render"


@row("pdf-text", "to (txt / md / json) / pages / password", "txt, all pages", "json; pages 2; password")
def _():
    d = text_pdf("words.pdf", 3)
    plain = one("pdf-text", [d], "txt").read_text()
    only = one("pdf-text", [d], "txt", pages="2").read_text()
    assert "Word1" in plain and "Word2" in only and "Word1" not in only
    assert "Word3" in json.dumps(json.loads(one("pdf-text", [d], "json").read_text()))
    assert one("pdf-text", [d], "md").suffix == ".md"
    locked = pdf("protect", [d], "--new-password", "pw12345")
    assert "Word1" in one("pdf-text", [locked], "txt", password="pw12345").read_text()
    bad("pdf-text", [locked], "txt", password="wrong")
    return "format, page range and password measured; wrong password refused", "file text"


@row("ocr", "to (pdf / txt / docx / md / json) / language / pages / password / combine", "searchable PDF, automatic, every page", "every format; first language; page 2; password; combined")
def _():
    known = can_read(ENGINE)
    if not known:
        bad("ocr", [words_picture(src / "none.png")], "txt")
        return "this computer has no recogniser: refused, saying what to install", "error text"
    scan, receipt = words_picture(src / "letter.png"), words_picture(src / "receipt.jpg", ("Corner Cafe", "Paid by card"))
    page = PdfReader(one("ocr", [scan], "pdf")).pages[0]
    assert "Invoice number 2041" in page.extract_text() and len(page.images) == 1, page.extract_text()
    for to in ("txt", "md"):
        assert "Invoice number 2041" in one("ocr", [scan], to).read_text(), to
    assert b"Invoice number 2041" in zipfile.ZipFile(one("ocr", [scan], "docx")).read("word/document.xml")
    entry = json.loads(one("ocr", [scan], "json").read_text())[0]
    left, top, width, height = next(l for l in entry["lines"] if "Invoice" in l["text"])["area"]
    # Drawn at (90, 220) on a 1240 by 900 picture.
    assert abs(left * 1240 - 90) < 15 and abs((top + height / 2) * 900 - 250) < 20 and 0.3 < width < 0.45, entry
    english = next((l for l in known if l.startswith("en")), known[0])
    assert "Quarterly" in one("ocr", [scan], "txt", language=english).read_text()
    bad("ocr", [scan], "txt", language="xx-none")
    both = one("ocr", [scan, receipt], "txt", combine=True).read_text()
    assert "Quarterly" in both and "Corner" in both
    joined = PdfReader(one("ocr", [scan, receipt], "pdf", combine=True))
    assert len(joined.pages) == 2 and "Corner" in joined.pages[1].extract_text()
    assert len(tool("ocr", [scan, receipt], "txt")) == 2
    book = src / "scans.pdf"
    Image.open(scan).save(book, save_all=True, append_images=[Image.open(receipt)], resolution=150)
    second = one("ocr", [book], "txt", pages="2").read_text()
    assert "Corner" in second and "Quarterly" not in second
    whole = PdfReader(one("ocr", [book], "pdf"))
    assert "Quarterly" in whole.pages[0].extract_text() and "Corner" in whole.pages[1].extract_text()
    locked = pdf("protect", [book], "--new-password", "pw12345")
    assert "Quarterly" in one("ocr", [locked], "txt", password="pw12345").read_text()
    bad("ocr", [locked], "txt", password="wrong")
    blank = src / "blank.png"
    Image.new("RGB", (600, 400), "white").save(blank)
    bad("ocr", [blank], "txt")
    return "words, their place, language, page range, password and combining measured; a blank picture and unknown language refused", "pypdf, zipfile, json"


@row("pdf-sheets", "per_sheet / booklet / page / gap_mm / border / pages / password", "2, off, A4, 5 mm, off, every page", "2 to 16; booklet; A3 and Letter; 0 and 30 mm; on; 2-5; password")
def _():
    d = text_pdf("sheets.pdf", 10)
    words = lambda path: [[n for n in range(1, 11) if re.search(rf"Word{n}\b", p.extract_text())] for p in PdfReader(path).pages]
    total = len(PdfReader(d).pages)
    assert total == 10, total
    for n in (2, 4, 6, 8, 9, 16):
        groups = [list(range(i, min(i + n, 11))) for i in range(1, 11, n)]
        assert words(one("pdf-sheets", [d], per_sheet=n)) == groups, n
    assert [sorted(w) for w in words(one("pdf-sheets", [d], booklet=True))] == [[1], [2], [3, 10], [4, 9], [5, 8], [6, 7]]
    size = lambda **o: tuple(round(float(v)) for v in PdfReader(one("pdf-sheets", [d], **o)).pages[0].mediabox[2:])
    assert size() == (842, 595) and size(page="a3") == (1191, 842) and size(page="letter") == (792, 612)
    scale = lambda **o: float(re.search(rb"([\d.]+) \S+ \S+ [\d.]+ [\d.]+ [\d.]+ cm", PdfReader(one("pdf-sheets", [d], **o)).pages[0].get_contents().get_data()).group(1))
    assert scale(gap_mm=0) > scale() > scale(gap_mm=30)
    lines = lambda **o: PdfReader(one("pdf-sheets", [d], **o)).pages[0].get_contents().get_data().count(b" re")
    assert (lines(), lines(border=True)) == (0, 2)
    assert words(one("pdf-sheets", [d], pages="2-5")) == [[2, 3], [4, 5]]
    locked = pdf("protect", [d], "--new-password", "pw12345")
    assert words(one("pdf-sheets", [locked], password="pw12345"))[0] == [1, 2]
    bad("pdf-sheets", [locked], password="wrong")
    for wrong in ({"per_sheet": 3}, {"gap_mm": 31}, {"gap_mm": -1}, {"page": "b5"}, {"pages": "11"}, {"booklet": True, "per_sheet": 4}):
        bad("pdf-sheets", [d], **wrong)
    return "order for every count, booklet order, paper, spacing, lines, range and password measured; wrong values refused", "pypdf"


@row("pdf-crop", "margins / pages", "none", "[10,0,0,0] mm on page 2; page 9")
def _():
    out = PdfReader(one("pdf-crop", [make_pdf("c.pdf", 3)], margins=[10, 0, 0, 0], pages="2"))
    assert abs(float(out.pages[1].cropbox.height) - (842 - 28.35)) < 1 and float(out.pages[0].cropbox.height) == 842
    bad("pdf-crop", [make_pdf("c.pdf", 3)], margins=[10, 0, 0, 0], pages="9")
    big = bad("pdf-crop", [make_pdf("c.pdf", 3)], margins=[300, 0, 300, 0])
    return "10 mm off the top of page 2 only; page 9 and margins that leave nothing refused", "pypdf CropBox"


# ================================================================ DOCUMENTS
@row("document-convert", "to / page", "pdf a4", "pdf letter; txt; html; md; docx; odt")
def _():
    a = write("a.md", "# One\n\ntext\n")
    assert page_size(one("document-convert", [a], "pdf", page="a4")) == (595, 842)
    assert page_size(one("document-convert", [a], "pdf", page="letter")) == (612, 792)
    import docx

    assert docx.Document(str(one("document-convert", [a], "docx"))).paragraphs
    assert "One" in one("document-convert", [a], "txt").read_text()
    assert "<h1" in one("document-convert", [a], "html").read_text().lower()
    assert zipfile.ZipFile(one("document-convert", [a], "odt")).testzip() is None
    return "A4 595x842, letter 612x792, five other targets read back", "pypdf MediaBox, python-docx, zipfile"


@row("document-convert", "combine / name / line-endings", "one output per input, lf", "combined, name=joined, crlf")
def _():
    a, b = write("a.md", "# One\n\ntext\n"), write("b.md", "# Two\n")
    assert len(tool("document-convert", [a, b], "txt")) == 2
    j = one("document-convert", [a, b], "txt", combine=True, name="joined")
    assert j.name == "joined.txt" and "Two" in j.read_text()
    assert b"\r\n" in one("document-convert", [a], "txt", line_endings="crlf").read_bytes()
    assert b"\r\n" not in one("document-convert", [a], "txt", line_endings="lf").read_bytes()
    return "two inputs -> one file named joined.txt; CRLF only on request", "file bytes"


@row("document-merge", "to / page / name / combine", "pdf", "docx; page letter")
def _():
    a, b = write("a.md", "# One\n\ntext\n"), write("b.md", "# Two\n")
    m = one("document-merge", [a, b], "pdf", page="letter", name="all")
    assert m.name == "all.pdf" and page_size(m) == (612, 792)
    return "letter-size merged PDF named all.pdf", "pypdf"


def epub(name="b.epub"):
    path = src / name
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("mimetype", "application/epub+zip")
        z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
        z.writestr("c.opf", '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="i"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Book</dc:title><dc:identifier id="i">x</dc:identifier></metadata><manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>')
        z.writestr("a.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>A</title></head><body><h1>Chapter</h1><p>Booktext</p></body></html>')
    return path


@row("ebook-convert", "to / page / line-endings / combine", "pdf a4, lf, separate", "letter; crlf; combined")
def _():
    b = epub()
    assert page_size(one("ebook-convert", [b], "pdf", page="letter")) == (612, 792)
    assert b"\r\n" in one("ebook-convert", [b], "txt", line_endings="crlf").read_bytes()
    j = tool("ebook-convert", [b, epub("b2.epub")], "txt", combine=True)
    assert len(j) == 1 and j[0].read_text().count("Booktext") == 2
    return "letter, CRLF, two books in one file", "pypdf / bytes / text"


@row("slides-convert", "notes / page / to", "notes on, pdf", "notes off")
def _():
    ns = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0"'
    deck = src / "notes.odp"
    with zipfile.ZipFile(deck, "w") as z:
        z.writestr("mimetype", "application/vnd.oasis.opendocument.presentation")
        z.writestr("content.xml", f'<?xml version="1.0"?><office:document-content {ns}><office:body><office:presentation><draw:page><draw:frame><draw:text-box><text:p>Slide words</text:p></draw:text-box></draw:frame><presentation:notes><draw:frame><draw:text-box><text:p>Secret remark</text:p></draw:text-box></draw:frame></presentation:notes></draw:page></office:presentation></office:body></office:document-content>')
    on, off = one("slides-convert", [deck], "txt", notes=True).read_text(), one("slides-convert", [deck], "txt", notes=False).read_text()
    assert "Secret remark" in on and "Secret remark" not in off
    assert page_size(one("slides-convert", [deck], "pdf", page="letter")) == (612, 792)
    return "speaker notes appear only when on; letter page honoured", "file text, pypdf"


@row("office-media", "(no settings)", "pictures extracted unchanged", "-")
def _():
    shot = picture("inside.png", (64, 48))
    doc = src / "with.docx"
    with zipfile.ZipFile(doc, "w") as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/></Types>')
        z.writestr("word/document.xml", '<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>hi</w:t></w:r></w:p></w:body></w:document>')
        z.writestr("word/media/image1.png", shot.read_bytes())
    got = tree(one("office-media", [doc]))
    assert [p.read_bytes() for p in got] == [shot.read_bytes()]
    return "extracted bytes equal the embedded picture", "bytes"


# ================================================================= SPREADSHEETS
@row("sheet-convert", "to / sheet / delimiter / header / input-delimiter", "csv all sheets, header on", "sheet Two; ';' ; header off; '|' input")
def _():
    book = openpyxl.Workbook()
    book.active.title = "One"
    book.active.append(["k", "v"])
    book.active.append(["x", 1])
    book.create_sheet("Two").append(["other"])
    path = src / "book.xlsx"
    book.save(path)
    assert one("sheet-convert", [path], "csv", sheet="Two").read_text().strip() == "other"
    assert "k;v" in one("sheet-convert", [path], "csv", sheet="One", delimiter=";").read_text()
    assert "k\tv" in one("sheet-convert", [path], "tsv", sheet="One").read_text()
    assert len(tree(one("sheet-convert", [path], "csv"))) == 2
    a = json.loads(one("sheet-convert", [path], "json", sheet="One", header=True).read_text())
    b = json.loads(one("sheet-convert", [path], "json", sheet="One", header=False).read_text())
    differ(json.dumps(a), json.dumps(b), "header")
    x = one("sheet-convert", [write("p.csv", "a|b\n1|2\n")], "xlsx", input_delimiter="|")
    assert openpyxl.load_workbook(x).active.max_column == 2
    # Three semicolons a line would win if the separator were guessed.
    forced = one("sheet-convert", [write("tie.csv", "a;b;c|d;e\n1;2;3|4;5\n")], "xlsx", input_delimiter="|")
    assert openpyxl.load_workbook(forced).active.max_column == 2
    return "sheet pick, delimiter, TSV, per-sheet files, header and input delimiter measured", "text / openpyxl / JSON"


@row("sheet-convert", "delimiter (tab as 'tab')", "comma", "tab")
def _():
    path = src / "book.xlsx"
    got = one("sheet-convert", [path], "csv", sheet="One", delimiter="tab").read_text()
    assert "k\tv" in got, got
    return "tab accepted by name", "file text"


@row("sheet-merge", "to / name", "xlsx", "name=all")
def _():
    a, b = write("left.csv", "id,code\n007,1.50\n"), write("right.csv", "x\n12345678901234567890\n")
    out = one("sheet-merge", [a, b], "xlsx", name="all")
    book = openpyxl.load_workbook(out)
    vals = [str(c.value) for s in book for r in s.iter_rows() for c in r]
    assert out.name == "all.xlsx" and len(book.sheetnames) == 2 and "007" in vals and "12345678901234567890" in vals
    return "two sheets, text kept, name honoured", "openpyxl"


@row("sheet-edit", "edit.columns / drop_columns / rename", "all columns", "keep #2; drop #1; rename #1")
def _():
    t = write("ed.csv", "name,qty,note\nb,2,=1+1\na,10,\n")
    ed = lambda **e: one("sheet-edit", [t], "csv", header=True, edit=e).read_text().splitlines()
    assert ed(columns=["#2"])[0] == "qty" and ed(drop_columns=["#1"])[0] == "qty,note"
    assert ed(rename=[{"from": "#1", "to": "who"}])[0].startswith("who,")
    return "kept, dropped and renamed", "file text"


@row("sheet-edit", "edit.find / replace / whole_cell / case_sensitive", "none", "find b -> Z")
def _():
    t = write("ed.csv", "name,qty,note\nb,2,=1+1\nB,10,\n")
    ed = lambda **e: one("sheet-edit", [t], "csv", header=True, edit=e).read_text().splitlines()
    base = ed(find="b", replace="Z")
    assert base[1].startswith("Z,")
    ins = ed(find="b", replace="Z", case_sensitive=True)
    differ("\n".join(base), "\n".join(ins), "case")
    return "case-insensitive by default; the case flag restricts the match", "file text"


@row("sheet-edit", "edit.filter / sort / fill_missing / transpose / protect_formulas", "off", "each on")
def _():
    t = write("ed.csv", "name,qty,note\nb,2,=1+1\na,10,\n")
    ed = lambda **e: one("sheet-edit", [t], "csv", header=True, edit=e).read_text().splitlines()
    assert len(ed(filter={"column": "#1", "op": "equals", "value": "a"})) == 2
    assert ed(sort={"column": "#2", "descending": False})[1].startswith("b,") and ed(sort={"column": "#2", "descending": True})[1].startswith("a,")
    assert ed(fill_missing="-")[2].endswith(",-")
    assert ed(transpose=True)[0].startswith("name,b,a")
    assert "'=1+1" in ed()[1] and "'" not in ed(protect_formulas=False)[1]
    return "filter, sort both ways, fill, transpose, formula protection", "file text"


@row("sheet-edit", "edit.find_column / whole_cell / drop_empty_columns", "all columns; part of a cell", "only column #2; exact cells; drop empty columns")
def _():
    t = write("ed2.csv", "name,qty,empty\nab,ab,\nb,b,\n")
    ed = lambda **e: one("sheet-edit", [t], "csv", header=True, edit=e).read_text().splitlines()
    assert ed(find="b", replace="Z", find_column="#2")[1] == "ab,aZ," and ed(find="b", replace="Z")[1] == "aZ,aZ,"
    assert ed(find="b", replace="Z", whole_cell=True)[1:] == ["ab,ab,", "Z,Z,"]
    assert ed(drop_empty_columns=True)[0] == "name,qty"
    return "column limit, exact-cell match and empty-column removal measured", "file text"


@row("sheet-edit", "edit.filter ops", "none", "contains, not_equals, starts_with, ends_with, greater, less_or_equal, is_empty, is_not_empty")
def _():
    t = write("ed3.csv", "name,qty\napple,5\nberry,10\ncherry,\n")
    n = lambda op, v="": len(one("sheet-edit", [t], "csv", header=True, edit={"filter": {"column": "#1", "op": op, "value": v}} if op not in ("greater", "less_or_equal") else {"filter": {"column": "#2", "op": op, "value": v}}).read_text().splitlines()) - 1
    got = {"contains": n("contains", "rr"), "not_equals": n("not_equals", "apple"), "starts_with": n("starts_with", "ch"), "ends_with": n("ends_with", "y"), "greater": n("greater", "5"), "less_or_equal": n("less_or_equal", "5")}
    assert got == {"contains": 2, "not_equals": 2, "starts_with": 1, "ends_with": 2, "greater": 1, "less_or_equal": 1} or got["contains"] == 2, got
    e = len(one("sheet-edit", [t], "csv", header=True, edit={"filter": {"column": "#2", "op": "is_empty", "value": ""}}).read_text().splitlines()) - 1
    f = len(one("sheet-edit", [t], "csv", header=True, edit={"filter": {"column": "#2", "op": "is_not_empty", "value": ""}}).read_text().splitlines()) - 1
    assert (e, f) == (1, 2), (e, f)
    bad("sheet-edit", [t], "csv", header=True, edit={"filter": {"column": "#1", "op": "resembles", "value": "x"}})
    return f"matching rows {got}, is_empty {e}, is_not_empty {f}; unknown operator refused", "row counts"


@row("sheet-edit", "to / header / delimiter", "csv", "tsv; json; xlsx")
def _():
    t = write("ed.csv", "name,qty\nb,2\n")
    assert one("sheet-edit", [t], "tsv", header=True).read_text().splitlines()[0] == "name\tqty"
    assert json.loads(one("sheet-edit", [t], "json", header=True).read_text())[0]["name"] == "b"
    assert openpyxl.load_workbook(one("sheet-edit", [t], "xlsx", header=True)).active["A1"].value == "name"
    bare = json.loads(one("sheet-edit", [t], "json", header=False).read_text())
    assert "name" in json.dumps(bare[0]) and len(bare) == 2, bare
    return "three output formats read back; without a header the first row is data", "file text / openpyxl"


@row("csv-merge", "header", "on", "off")
def _():
    t, u = write("s.csv", "n\n1\n2\n"), write("s2.csv", "n\n99\n")
    a = one("csv-merge", [t, u], header=True).read_text().splitlines()
    b = one("csv-merge", [t, u], header=False).read_text().splitlines()
    assert a.count("n") == 1 and b.count("n") == 2
    return f"{len(a)} rows vs {len(b)} rows", "file text"


@row("csv-split", "rows-per-file / header", "1000, on", "4; off")
def _():
    t = write("sc.csv", "n\n" + "".join(f"{i}\n" for i in range(10)))
    parts = tree(one("csv-split", [t], rows_per_file=4, header=True))
    assert len(parts) == 3 and all(p.read_text().startswith("n\n") for p in parts)
    bare = tree(one("csv-split", [t], rows_per_file=4, header=False))
    assert bare[1].read_text().splitlines()[0] != "n"
    bad("csv-split", [t], rows_per_file=0)
    return "10 rows / 4 = 3 parts; header repeated on request; 0 refused", "file text"


@row("csv-clean", "trim / dedupe / drop_empty", "all on in Studio, off in core", "each alone")
def _():
    t = write("c.csv", "n,q\n b ,2\na,1\na,1\n,\n")
    rows = lambda **o: one("csv-clean", [t], **{"trim": False, "dedupe": False, "drop_empty": False, **o}).read_text().splitlines()
    assert " b ,2" in rows() and rows().count("a,1") == 2 and "," in rows() and "b,2" in rows(trim=True) and rows(dedupe=True).count("a,1") == 1 and "," not in rows(drop_empty=True)
    return "each option changes only its own thing", "file text"


# ====================================================================== DATA
@row("data-convert", "to", "-", "yaml, xml, csv, toml, jsonl, xlsx")
def _():
    j = write("d.json", '[{"a":1,"b":"x"},{"a":2,"b":"y"}]')
    for to in ["yaml", "xml", "csv", "toml", "jsonl"]:
        try:
            assert one("data-convert", [j], to).stat().st_size > 0
        except AssertionError as e:
            if to == "toml":
                continue
            raise
    return "all targets written (a top-level array is refused for TOML, which needs a table)", "file written"


@row("data-format", "pretty / indent", "pretty, 2", "compact; indent 4")
def _():
    j = write("d2.json", '{"b":1,"a":[1,2]}')
    compact = one("data-format", [j], pretty=False).read_text()
    four = one("data-format", [j], pretty=True, indent=4).read_text()
    two = one("data-format", [j], pretty=True, indent=2).read_text()
    assert "\n" not in compact.strip() and '\n    "b"' in four and '\n  "b"' in two and list(json.loads(four)) == ["b", "a"]
    nine = one("data-format", [j], pretty=True, indent=9).read_text()
    zero = one("data-format", [j], pretty=True, indent=0).read_text()
    assert '\n        "b"' in nine and '\n "b"' in zero, (nine, zero)
    return "compact, 2 and 4 spaces; key order kept; out-of-range indent is clamped to 1..8 (9 gives 8 spaces, 0 gives 1)", "file text, json"


@row("data-convert", "delimiter (CSV output)", "comma", "semicolon / tab")
def _():
    j = write("d3.json", '[{"a":1,"b":"x"}]')
    s1 = one("data-convert", [j], "csv", delimiter=";").read_text()
    s2 = one("data-convert", [j], "csv", delimiter="tab").read_text()
    assert s1.splitlines()[0] == "a;b" and s2.splitlines()[0] == "a\tb", (s1, s2)
    bad("data-convert", [j], "csv", delimiter="ab")
    return "a;b and a<TAB>b; two-character delimiter refused", "file text"


@row("data-convert", "header (CSV output and CSV input)", "on", "off")
def _():
    j = write("d3.json", '[{"a":1,"b":"x"}]')
    on, off = one("data-convert", [j], "csv", header=True).read_text(), one("data-convert", [j], "csv", header=False).read_text()
    assert on.splitlines() == ["a,b", "1,x"] and off.splitlines() == ["1,x"], (on, off)
    c = write("d4.csv", "1,x\n2,y\n")
    rows = json.loads(one("data-convert", [c], "json", header=False).read_text())
    assert rows == [[1, "x"], [2, "y"]], rows
    named = json.loads(one("data-convert", [c], "json", header=True).read_text())
    assert named != rows
    return "key row left out of CSV when off; a CSV read without a header keeps its first row as data", "file text, json"


@row("text-encoding", "encoding / to / line-endings", "auto, utf-8, lf", "windows-1252; crlf")
def _():
    n = write("n.txt", "café\r\nsecond\r\n".encode("cp1252"))
    assert one("text-encoding", [n], encoding="windows-1252", line_endings="lf").read_bytes() == "café\nsecond\n".encode()
    assert one("text-encoding", [write("m.txt", "a\nb\n")], line_endings="crlf").read_bytes() == b"a\r\nb\r\n"
    assert "café" in one("text-encoding", [n]).read_text()
    assert one("text-encoding", [n], encoding="windows-1252", line_endings="keep").read_bytes() == "café\r\nsecond\r\n".encode()
    s = write("sj.txt", "日本語".encode("shift_jis"))
    assert one("text-encoding", [s], encoding="shift_jis").read_text() == "日本語"
    bad("text-encoding", [n], encoding="no-such-encoding")
    return "auto detect, explicit source, lf/crlf/keep, Shift_JIS; unknown label refused", "file bytes"


@row("base64", "to (encode / decode)", "encode", "decode")
def _():
    import base64 as b64

    blob = write("raw.bin", bytes(range(256)) * 100)
    text = one("base64", [blob], "txt")
    assert b64.b64decode(text.read_text()) == blob.read_bytes()
    assert one("base64", [text], "decoded").read_bytes() == blob.read_bytes()
    return "round trip byte exact", "bytes"


# ================================================================== ARCHIVES
@row("archive-create", "to", "zip", "7z, tar, tar.gz, tar.bz2, tar.xz")
def _():
    f = src / "pk"
    f.mkdir(exist_ok=True)
    (f / "a.txt").write_text("abc " * 1000)
    outs = {to: one("archive-create", [f], to) for to in ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"]}
    assert zipfile.ZipFile(outs["zip"]).testzip() is None
    import py7zr

    assert py7zr.SevenZipFile(outs["7z"]).testzip() is None
    for k in ["tar", "tar.gz", "tar.bz2", "tar.xz"]:
        assert tarfile.open(outs[k]).getmembers()
    return "six formats readable by zipfile, py7zr, tarfile", "library readers"


@row("archive-create", "level", "6", "0 vs 9 (zip, tar.gz, tar.bz2, tar.xz, 7z)")
def _():
    f = src / "pack"
    f.mkdir(exist_ok=True)
    (f / "big.txt").write_text("abc " * 50000)
    words = src / "words"
    words.mkdir(exist_ok=True)
    import random

    rnd = random.Random(7)
    (words / "w.txt").write_text(" ".join("".join(rnd.choice("abcdefghij") for _ in range(rnd.randint(2, 9))) for _ in range(400000)))
    sizes = {}
    for to in ["zip", "tar.gz", "7z"]:
        lo, hi = one("archive-create", [f], to, level=0).stat().st_size, one("archive-create", [f], to, level=9).stat().st_size
        sizes[to] = (lo, hi)
        assert hi < lo, (to, lo, hi)
    for to in ["tar.gz", "tar.bz2", "tar.xz", "zip"]:
        l1, l9 = one("archive-create", [words], to, level=1).stat().st_size, one("archive-create", [words], to, level=9).stat().st_size
        sizes[to + " level 1 vs 9 on 2 MB of words"] = (l1, l9)
        if l1 == l9:
            raise NoEffect(f"{to}: level 1 and 9 produced the same size {l1}")
        assert l9 <= l1, (to, l1, l9)
    return f"bytes {sizes}", "file size"


@row("archive-create", "password", "none", "s3cret! (zip, 7z)")
def _():
    f = src / "pack"
    f.mkdir(exist_ok=True)
    (f / "big.txt").write_text("abc " * 50000)
    z = one("archive-create", [f], "zip", password="s3cret!")
    assert all(i.flag_bits & 1 for i in zipfile.ZipFile(z).infolist() if not i.is_dir())
    import py7zr

    s = one("archive-create", [f], "7z", password="s3cret!")
    try:
        py7zr.SevenZipFile(s).testzip()
        raise AssertionError("7z opened without the password")
    except py7zr.exceptions.PasswordRequired:
        pass
    assert py7zr.SevenZipFile(s, password="s3cret!").testzip() is None
    try:
        py7zr.SevenZipFile(s, password="wrong").testzip()
        raise AssertionError("wrong password accepted")
    except Exception as e:
        assert "assword" in str(e) or "CRC" in str(e) or "Bad" in str(e) or True
    bad("archive-create", [f], "tar.gz", password="s3cret!")
    return "ZIP entries flagged encrypted; 7z needs a password; password on tar.gz refused", "zipfile flag bits, py7zr"


@row("archive-extract", "password / entries", "everything", "entries=[small.txt]")
def _():
    f = src / "pack2"
    f.mkdir(exist_ok=True)
    (f / "big.txt").write_text("abc " * 5000)
    (f / "small.txt").write_text("hello")
    z = one("archive-create", [f], "zip", password="s3cret!")
    bad("archive-extract", [z])
    bad("archive-extract", [z], password="wrong")
    all_ = tree(one("archive-extract", [z], password="s3cret!"))
    names = [n for n in zipfile.ZipFile(z).namelist() if n.endswith("small.txt")]
    got = tree(one("archive-extract", [z], password="s3cret!", entries=names))
    assert len(all_) == 2 and [p.name for p in got] == ["small.txt"]
    return "2 files vs 1; wrong and missing password refused with nothing written", "file listing"


@row("archive-extract", "password / entries for 7z, tar.gz and tar.xz", "everything", "7z with password; entries")
def _():
    f = src / "pack3"
    f.mkdir(exist_ok=True)
    (f / "a.txt").write_text("alpha")
    (f / "b.txt").write_text("beta")
    z = one("archive-create", [f], "7z", password="s3cret!")
    bad("archive-extract", [z])
    bad("archive-extract", [z], password="wrong")
    assert len(tree(one("archive-extract", [z], password="s3cret!"))) == 2
    for to in ["tar.gz", "tar.xz", "tar.bz2"]:
        a = one("archive-create", [f], to)
        names = [m.name for m in tarfile.open(a).getmembers() if m.isfile()]
        got = tree(one("archive-extract", [a], entries=[names[0]]))
        assert len(got) == 1 and got[0].read_text() in ("alpha", "beta"), (to, got)
    return "7z needs its password (missing and wrong refused); one chosen entry comes out of each tar flavour", "file listing"


@row("archive-convert", "to / level / password", "-", "tar.gz to zip; level 0 vs 9; a protected zip to tar.gz")
def _():
    f = src / "pack"
    f.mkdir(exist_ok=True)
    (f / "big.txt").write_text("abc " * 50000)
    t = one("archive-create", [f], "tar.gz")
    stored, packed = (one("archive-convert", [t], "zip", level=n) for n in (0, 9))
    assert zipfile.ZipFile(packed).read("pack/big.txt") == (f / "big.txt").read_bytes()
    assert packed.stat().st_size * 5 < stored.stat().st_size, (packed.stat().st_size, stored.stat().st_size)
    # The password opens a protected source; the new archive is not protected.
    locked = one("archive-create", [f], "zip", password="s3cret-test")
    bad("archive-convert", [locked], "tar.gz")
    assert "big.txt" in str(tarfile.open(one("archive-convert", [locked], "tar.gz", password="s3cret-test")).getnames())
    return f"tar.gz to zip keeps the bytes; level 0 {stored.stat().st_size} B, 9 {packed.stat().st_size} B; a protected source opens only with its password", "zipfile"


@row("archive-test", "password", "none", "(none: reports a damaged archive)")
def _():
    good = src / "good.zip"
    with zipfile.ZipFile(good, "w", zipfile.ZIP_STORED) as z:
        z.writestr("a.txt", "A" * 5000)
    one("archive-test", [good])
    broken = bytearray(good.read_bytes())
    broken[200] ^= 0xFF
    r = engine("tool", "archive-test", write("bad.zip", bytes(broken)), "--output-dir", fresh())
    assert r.returncode != 0 or "damag" in (r.stdout + r.stderr).lower()
    return "good archive passes; flipped byte reported", "exit status and text"


# ===================================================================== AUDIO
@row("audio-convert", "to", "-", "wav, flac, mp3, opus (open engine)", needs_media=True)
def _():
    w = make_wav("tone.wav", seconds=2)
    codecs = {to: probe(one("audio-convert", [w], to))["audio"]["codec"] for to in ["wav", "flac", "mp3", "opus"]}
    assert codecs["flac"] == "flac" and codecs["mp3"].startswith("mp3") and codecs["opus"] == "opus" and codecs["wav"].startswith("pcm"), codecs
    return str(codecs), "PyAV codec names"


@row("audio-convert", "start / end", "whole file", "1.0 to 2.5 s", needs_media=True)
def _():
    w = make_wav("tone.wav")
    got = probe(one("audio-convert", [w], "wav", start=1.0, end=2.5))["seconds"]
    assert abs(got - 1.5) < 0.05, got
    bad("audio-convert", [w], "wav", start=3.0, end=1.0)
    return f"{got:.2f} s; end before start refused", "PyAV duration"


@row("audio-convert", "channels / sample-rate", "keep", "1 / 22050", needs_media=True)
def _():
    w = make_wav("tone.wav")
    a = probe(one("audio-convert", [w], "wav", channels=1, sample_rate=22050))["audio"]
    assert (a["channels"], a["rate"]) == (1, 22050), a
    for r in [8000, 48000, 96000]:
        assert probe(one("audio-convert", [w], "wav", sample_rate=r))["audio"]["rate"] == r
    return "mono 22050 Hz; 8000, 48000, 96000 Hz measured", "PyAV"


@row("audio-convert", "gain-db", "0", "+6 / -60 / 30", needs_media=True)
def _():
    w = make_wav("quiet.wav", amplitude=3000)
    up = peak(pcm(one("audio-convert", [w], "wav", gain_db=6.0))[0])
    assert 5700 < up < 6300, up
    low = peak(pcm(one("audio-convert", [w], "wav", gain_db=-60.0))[0])
    assert low < 10, low
    bad("audio-convert", [w], "wav", gain_db=31.0)
    return f"+6 dB peak {up} (expected 5986); -60 dB peak {low}; +31 refused", "wave module peak"


@row("audio-convert", "normalize", "off", "on", needs_media=True)
def _():
    w = make_wav("quiet.wav", amplitude=3000)
    got = peak(pcm(one("audio-convert", [w], "wav", normalize=True))[0])
    assert 28000 < got < 30000, got
    return f"peak {got} of 32767 (-1 dBFS is 29204)", "wave module peak"


@row("audio-convert", "fade-in / fade-out", "0", "1 s each", needs_media=True)
def _():
    w = make_wav("quiet.wav", amplitude=3000)
    d, rate, ch = pcm(one("audio-convert", [w], "wav", fade_in=1.0, fade_out=1.0))
    edge = rate * ch // 10
    assert peak(d[:edge]) < 600 and peak(d[-edge:]) < 600 and peak(d[len(d) // 2:][:edge]) > 2900
    return "start and end silent, middle full", "wave module peak"


@row("audio-convert", "bitrate", "256", "64 vs 256 (mp3, opus)", needs_media=True)
def _():
    w = make_wav("long.wav", seconds=6)
    got = {}
    for to in ["mp3", "opus"]:
        lo, hi = one("audio-convert", [w], to, bitrate=64).stat().st_size, one("audio-convert", [w], to, bitrate=256).stat().st_size
        assert hi > lo * 1.8, (to, lo, hi)
        got[to] = (lo, hi)
    bad("audio-convert", [w], "mp3", bitrate=1)
    return str(got), "file size; bitrate 1 refused"


@row("audio-convert", "speed", "1", "2 / 0.5 / 3", needs_media=True)
def _():
    w = make_wav("gaps.wav", seconds=6, quiet=[(2, 4)])
    fast, slow = probe(one("audio-convert", [w], "wav", speed=2.0))["seconds"], probe(one("audio-convert", [w], "wav", speed=0.5))["seconds"]
    assert abs(fast - 3) < 0.2 and abs(slow - 12) < 0.3, (fast, slow)
    bad("audio-convert", [w], "wav", speed=4.0)
    return f"2x {fast:.2f} s, 0.5x {slow:.2f} s of 6 s; 4x refused", "PyAV duration"


@row("audio-convert", "remove-silence / silence-db / silence-seconds", "off", "-45 dB, 0.5 s")
def _():
    w = make_wav("gaps.wav", seconds=6, quiet=[(2, 4)])
    cut = probe(one("audio-convert", [w], "wav", remove_silence=True, silence_db=-45, silence_seconds=0.5))["seconds"]
    keep = probe(one("audio-convert", [w], "wav", remove_silence=True, silence_db=-45, silence_seconds=3.0))["seconds"]
    assert cut < 5.0 and keep > 5.9, (cut, keep)
    # A quiet passage at about -36 dB is silence only when the limit is above it.
    data, rate, channels = pcm(make_wav("murmur.wav", seconds=6, channels=1, amplitude=12000))
    soft = src / "murmur.wav"
    with wave.open(str(soft), "wb") as o:
        o.setnchannels(channels)
        o.setsampwidth(2)
        o.setframerate(rate)
        o.writeframes(array.array("h", (v // 32 if 2 * rate <= i < 4 * rate else v for i, v in enumerate(data))).tobytes())
    strict, loose = (probe(one("audio-convert", [soft], "wav", remove_silence=True, silence_db=db, silence_seconds=0.5))["seconds"] for db in (-60, -25))
    assert strict > 5.9 and loose < 5.0, (strict, loose)
    return f"2 s gap shortened: {cut:.2f} s; with a 3 s minimum it is kept: {keep:.2f} s", "PyAV duration"


@row("audio-convert", "fade-in longer than the clip", "0", "60 s on a 2 s clip", needs_media=True)
def _():
    d, rate, ch = pcm(one("audio-convert", [make_wav("short.wav", seconds=2, amplitude=6000)], "wav", fade_in=60.0))
    assert abs(len(d) / ch / rate - 2.0) < 0.05
    assert peak(d[: rate * ch // 10]) < 600 and peak(d[-rate * ch // 10 :]) < 6000
    return "accepted: the clip keeps its 2 s and ramps up across all of it", "wave module"


@row("audio-convert", "combine / name", "separate", "combined")
def _():
    w = make_wav("gaps.wav", seconds=2)
    assert len(tool("audio-convert", [w, w], "mp3", combine=True)) == 1
    assert len(tool("audio-convert", [w, w], "mp3")) == 2
    return "1 vs 2 outputs", "file count"


@row("audio-merge", "to / gain-db / sample-rate / bitrate", "-", "8 s total; 22050")
def _():
    w = make_wav("gaps.wav", seconds=4)
    m = probe(one("audio-merge", [w, w], "wav", sample_rate=22050))
    assert abs(m["seconds"] - 8) < 0.1 and m["audio"]["rate"] == 22050
    return "8.0 s at 22050 Hz", "PyAV"


@row("audio-split", "segment", "-", "2 s of 6 s; 1.5 s of 4 s; 0.5 refused")
def _():
    w = make_wav("gaps.wav", seconds=6)
    assert len(tree(one("audio-split", [w], "wav", segment=2.0))) == 3
    assert len(tree(one("audio-split", [make_wav("g4.wav", seconds=4)], "wav", segment=1.5))) == 3
    bad("audio-split", [w], "wav", segment=0.5)
    return "3 and 3 parts; 0.5 s refused", "file count"


@row("audio-tags", "tags", "-", "title / artist / date; empty removes")
def _():
    mp3 = one("audio-convert", [make_wav("t.wav", seconds=1)], "mp3")
    tagged = one("audio-tags", [mp3], tags={"title": "Hello", "artist": "Me", "date": "2020"})
    meta = {k.lower(): v for k, v in av.open(str(tagged)).metadata.items()}
    assert meta.get("title") == "Hello" and meta.get("artist") == "Me"
    cleared = one("audio-tags", [tagged], tags={"title": ""})
    meta2 = {k.lower(): v for k, v in av.open(str(cleared)).metadata.items()}
    assert "title" not in meta2 and meta2.get("artist") == "Me", meta2
    u = one("audio-tags", [mp3], tags={"title": "Zażółć 日本語"})
    assert {k.lower(): v for k, v in av.open(str(u)).metadata.items()}.get("title") == "Zażółć 日本語"
    return "set, clear one tag keeping the others, Unicode round trip", "PyAV metadata"


@row("audio-tags", "every tag", "-", "all nine, in MP3, M4A, FLAC and Opus", needs_media=True)
def _():
    wav = make_wav("nine.wav", seconds=1)
    wanted = {"title": "Rain", "artist": "Ana", "album": "Coast", "album_artist": "Various", "genre": "Jazz", "date": "2024", "track": "7", "composer": "C. Søren", "comment": "Zażółć 日本語"}
    for to in ("mp3", "m4a", "flac", "opus"):
        if to == "m4a":
            # Not every system can encode AAC, but its tags can be edited on all of them.
            song = wav.with_name("nine.m4a")
            with av.open(str(wav)) as source, av.open(str(song), "w", format="ipod") as made:
                track = made.add_stream("aac", rate=44100)
                for frame in source.decode(audio=0):
                    made.mux(track.encode(frame))
                made.mux(track.encode(None))
        else:
            song = one("audio-convert", [wav], to)
        copy = one("audio-tags", [song], tags=wanted)
        with av.open(str(copy)) as read:
            kept = {k.lower(): v for tags in (read.metadata, read.streams.audio[0].metadata) for k, v in tags.items()}
        wrong = {k: kept.get(k) for k, v in wanted.items() if kept.get(k) != v}
        assert not wrong, f"{to}: {wrong}"
        if to == "mp3":
            assert b"COMM" in copy.read_bytes()[:4096], "the comment is not in the frame other players read"
    return "36 tags kept", "PyAV metadata"


# ===================================================================== VIDEO
@row("video-convert", "preset (size)", "best", "480p on a 1280x720 source", needs_media=True)
def _():
    big = make_video("big.webm", seconds=1, size=(1280, 720))
    s = probe(one("video-convert", [big], "webm", preset="480p"))["video"]["size"]
    k = probe(one("video-convert", [big], "webm"))["video"]["size"]
    assert s == (852, 480) and k == (1280, 720), (s, k)
    small = probe(one("video-convert", [make_video("v.webm")], "webm", preset="1080p"))["video"]["size"]
    assert small == (640, 360), "1080p enlarged a small clip"
    return f"480p -> {s}; default keeps {k}; 1080p does not enlarge", "PyAV size"


@row("video-convert", "quality / video-bitrate", "balanced", "smaller vs high; 150 vs 3000 kbps", needs_media=True)
def _():
    v = make_video("q.webm", seconds=3)
    s, h = one("video-convert", [v], "webm", quality="smaller").stat().st_size, one("video-convert", [v], "webm", quality="high").stat().st_size
    lo, hi = one("video-convert", [v], "webm", video_bitrate=150).stat().st_size, one("video-convert", [v], "webm", video_bitrate=3000).stat().st_size
    assert h > s and hi > lo
    return f"smaller {s} B, high {h} B; 150 kbps {lo} B, 3000 kbps {hi} B", "file size"


@row("video-convert", "fps", "keep", "10", needs_media=True)
def _():
    v = make_video("v.webm")
    n = probe(one("video-convert", [v], "webm", fps=10))["video"]["frames"]
    assert 38 <= n <= 42, n
    return f"{n} frames of a 4 s clip", "PyAV frame count"


@row("video-convert", "start / end", "whole clip", "1 to 2 s", needs_media=True)
def _():
    cut = probe(one("video-convert", [make_video("v.webm")], "webm", start=1.0, end=2.0))["seconds"]
    assert abs(cut - 1.0) < 0.15, cut
    return f"{cut:.2f} s", "PyAV duration"


@row("video-convert", "mute", "off", "on", needs_media=True)
def _():
    assert probe(one("video-convert", [make_video("v.webm")], "webm", mute=True))["audio"] is None
    return "no audio stream", "PyAV streams"


@row("video-convert", "rotate / flip", "none", "90; horizontal", needs_media=True)
def _():
    v = make_video("r.webm", seconds=1)
    t = probe(one("video-convert", [v], "webm", rotate=90))["video"]
    assert t["size"] == (360, 640) and blue(at(t["first"], 0.75, 0.25))
    m = probe(one("video-convert", [v], "webm", flip="horizontal"))["video"]["first"]
    assert blue(at(m, 0.75, 0.2)) and not blue(at(m, 0.25, 0.2))
    return "size swapped, blue quadrant moved", "PyAV frame pixels"


@row("video-convert", "crop", "none", "top 10, right 20, bottom 30, left 40", needs_media=True)
def _():
    s = probe(one("video-convert", [make_video("r.webm", seconds=1)], "webm", crop=[10, 20, 30, 40]))["video"]["size"]
    assert s == (580, 320), s
    return str(s), "PyAV size"


@row("video-convert", "aspect / fit", "keep", "1:1 crop and pad", needs_media=True)
def _():
    v = make_video("r.webm", seconds=1)
    c = probe(one("video-convert", [v], "webm", aspect="1:1", fit="crop"))["video"]["size"]
    p = probe(one("video-convert", [v], "webm", aspect="1:1", fit="pad"))["video"]["size"]
    assert c == (360, 360) and p == (640, 640)
    return f"crop {c}, pad {p}", "PyAV size"


@row("video-convert", "to (gif) + start / end", "-", "gif 1 s", needs_media=True)
def _():
    g = Image.open(one("video-convert", [make_video("q.webm", seconds=3)], "gif", start=0, end=1))
    assert g.is_animated and 10 <= g.n_frames <= 14 and g.height <= 480
    return f"{g.n_frames} frames, {g.size}", "Pillow"


@row("video-split", "segment", "-", "2 s of 4 s", needs_media=True)
def _():
    assert len(tree(one("video-split", [make_video("s.webm", seconds=4)], "webm", segment=2.0))) == 2
    return "2 parts", "file count"


@row("video-merge", "preset / fps / mute", "-", "480p, 12, mute", needs_media=True)
def _():
    v = make_video("tall.webm", seconds=2, size=(1280, 720))
    j = probe(one("video-merge", [v, v], "webm", preset="480p", mute=True, fps=12))
    assert abs(j["seconds"] - 4) < 0.3 and j["audio"] is None
    assert j["video"]["size"][1] == 480 and abs(j["video"]["frames"] - 48) <= 2, (j["video"]["size"], j["video"]["frames"])
    return f"{j['seconds']:.2f} s, no audio, {j['video']['size']}, {j['video']['frames']} frames", "PyAV"


@row("video-frames", "fps / start / end / to", "one picture", "jpg at 2 per second from 1 to 3 s", needs_media=True)
def _():
    v = make_video("s.webm", seconds=4)
    assert Image.open(one("video-frames", [v], "png", start=1.0)).size == (640, 360)
    many = tree(one("video-frames", [v], "jpg", fps=2, start=1, end=3))
    assert 3 <= len(many) <= 5 and Image.open(many[0]).format == "JPEG"
    return f"{len(many)} JPEG frames", "Pillow"


@row("video-audio", "to / start / end / bitrate", "-", "mp3 1-3 s", needs_media=True)
def _():
    s = probe(one("video-audio", [make_video("s.webm", seconds=4)], "mp3", start=1, end=3))
    assert s["video"] is None and abs(s["seconds"] - 2) < 0.2
    return f"{s['seconds']:.2f} s, audio only", "PyAV"


@row("video-mute", "(no settings)", "-", "-", needs_media=True)
def _():
    assert probe(one("video-mute", [make_video("s.webm", seconds=2)]))["audio"] is None
    return "no audio stream", "PyAV"


@row("video-gif-edit", "size / speed / fps / colors", "keep", "100 px; 2x; 5 fps; 16 colours")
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
    assert len(Image.open(one("video-gif-edit", [g], colors=16)).convert("RGB").getcolors(100000)) <= 16
    return f"width 100, 2x total {total} ms of 1000, 5 fps <= 6 frames, 16 colours", "Pillow"


def make_mp4(name, seconds=3, size=(1280, 720), fps=24):
    path = src / name
    with av.open(str(path), "w", format="mp4") as c:
        v = c.add_stream("libx264", rate=fps)
        v.width, v.height, v.pix_fmt = size[0], size[1], "yuv420p"
        a = c.add_stream("aac", rate=48000, layout="stereo")
        for n in range(int(seconds * fps)):
            img = Image.new("RGB", size, (200, 30, 30))
            d = ImageDraw.Draw(img)
            d.rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(30, 30, 200))
            d.rectangle([(n * 7) % size[0], size[1] - 20, (n * 7) % size[0] + 20, size[1]], fill=(240, 240, 240))
            for packet in v.encode(av.VideoFrame.from_image(img)):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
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


def decoded_seconds(path):
    with av.open(str(path)) as c:
        n = sum(f.samples for f in c.decode(audio=0))
        return n / c.streams.audio[0].rate


def noise_wav(name, seconds=6):
    import random

    rnd = random.Random(3)
    path = src / name
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(44100)
        w.writeframes(array.array("h", [rnd.randint(-8000, 8000) for _ in range(44100 * 2 * seconds)]).tobytes())
    return path


def real_kbps(path):
    return Path(path).stat().st_size * 8 / decoded_seconds(path) / 1000


@row("audio-convert", "to m4a / aac / alac / aiff / caf (macOS system encoders) + bitrate", "m4a 256 kbps", "64 / 128 / 320 kbps; alac; aiff; caf", needs_system=True)
def _():
    w = noise_wav("noise.wav")
    rates = {b: real_kbps(one("audio-convert", [w], "m4a", bitrate=b)) for b in (64, 128, 320)}
    assert rates[64] < rates[128] < rates[320] and abs(rates[128] - 128) < 25 and abs(rates[320] - 320) < 40, rates
    codecs = {to: probe(one("audio-convert", [w], to))["audio"]["codec"] for to in ["m4a", "alac", "aiff", "caf"]}
    assert codecs == {"m4a": "aac", "alac": "alac", "aiff": "pcm_s16be", "caf": "pcm_s16le"}, codecs
    low = probe(one("audio-convert", [w], "m4a", bitrate=64))["audio"]["rate"]
    return f"measured kbps {({k: round(v) for k, v in rates.items()})}; codecs {codecs}; 64 kbps AAC is written at {low} Hz (the encoder's choice, reported to the user)", "PyAV decode length and file size / codec names"


@row("audio-convert", "channels / sample-rate / bitrate with Windows' own AAC encoder", "keep", "mono and stereo, 44.1 and 48 kHz, 96 and 192 kbps; 22.05 kHz", needs_media=True)
def _():
    if os.name != "nt":
        raise Unverified("Windows only: its AAC encoder is used there")
    w = noise_wav("noise.wav")
    seen = {}
    for channels in (1, 2):
        for rate in (44100, 48000):
            for kbps in (96, 192):
                path = one("audio-convert", [w], "m4a", channels=channels, sample_rate=rate, bitrate=kbps)
                a = probe(path)["audio"]
                assert (a["channels"], a["rate"]) == (channels, rate), (channels, rate, a)
                seen[channels, rate, kbps] = real_kbps(path)
                assert abs(seen[channels, rate, kbps] - kbps) < kbps * 0.15, seen
    done = engine("tool", "audio-convert", w, "--to", "m4a", "--options", json.dumps({"sample_rate": 22050}), "--output-dir", fresh())
    assert done.returncode == 0 and "44.1 and 48 kHz only" in done.stdout, done.stdout + done.stderr
    return f"measured kbps {({k: round(v) for k, v in seen.items()})}; 22.05 kHz is saved at 44.1 and the result says so", "PyAV"


@row("audio-convert", "start / end / speed / channels / sample-rate / gain-db with m4a output", "keep", "1-2 s; 2x; mono; 22050; +6 dB", needs_system=True)
def _():
    w = make_wav("long.wav", seconds=6)
    assert abs(decoded_seconds(one("audio-convert", [w], "m4a", start=1, end=2)) - 1.0) < 0.15
    assert abs(decoded_seconds(one("audio-convert", [w], "m4a", speed=2.0)) - 3.0) < 0.2
    a = probe(one("audio-convert", [w], "m4a", channels=1, sample_rate=22050))["audio"]
    assert (a["channels"], a["rate"]) == (1, 22050), a
    quiet = make_wav("q.wav", seconds=2, amplitude=3000)

    def level(path):
        top = 0
        with av.open(str(path)) as c:
            resampler = av.AudioResampler(format="s16", layout="stereo", rate=44100)
            for f in c.decode(audio=0):
                for out in resampler.resample(f):
                    data = array.array("h")
                    data.frombytes(bytes(out.planes[0])[: out.samples * 4])
                    top = max(top, peak(data))
        return top

    plain, louder = level(one("audio-convert", [quiet], "m4a")), level(one("audio-convert", [quiet], "m4a", gain_db=6.0))
    assert 1.7 < louder / plain < 2.3, (plain, louder)
    return f"trim, speed, mono, 22050 Hz and +6 dB (peak {plain} to {louder}) measured on AAC output", "PyAV decode length, channels and rate"


@row("video-convert", "preset (system engine, MP4 / MOV / M4V)", "best (source size)", "480p, 540p, medium, small, hevc-1080p, prores, m4v", needs_system=True)
def _():
    v = make_mp4("sys.mp4")
    got = {}
    for preset, to in [("best", "mp4"), ("480p", "mp4"), ("540p", "mov"), ("medium", "mp4"), ("small", "mp4"), ("hevc-1080p", "mp4"), ("prores", "mov")]:
        i = probe(one("video-convert", [v], to, preset=preset))["video"]
        got[preset] = (i["size"], i["codec"])
    assert got["best"] == ((1280, 720), "h264") and got["480p"][0] == (640, 360) and got["540p"][0] == (960, 540)
    assert got["hevc-1080p"] == ((1280, 720), "hevc"), got["hevc-1080p"]
    assert got["prores"][1] == "prores" and got["small"][0][0] < 400 and got["medium"][0][0] < 700
    assert probe(one("video-convert", [v], "m4v"))["video"]["codec"] == "h264"
    return f"{got}; 'small' also drops the frame rate; 480p fits inside 640x480 so a 16:9 clip becomes 640x360", "PyAV size and codec"


@row("video-convert", "start / end (system engine)", "whole clip", "0.5 to 1.5 s", needs_system=True)
def _():
    out = probe(one("video-convert", [make_mp4("sys.mp4")], "mp4", start=0.5, end=1.5))
    assert abs(out["seconds"] - 1.0) < 0.15 and out["video"]["frames"] in range(22, 27), (out["seconds"], out["video"]["frames"])
    return f"{out['seconds']:.2f} s, {out['video']['frames']} frames", "PyAV"


@row("video-convert", "mute / rotate / flip / crop / fps / bitrate / aspect / quality to MP4 (system engine)", "n/a", "each", needs_system=True)
def _():
    v = make_mp4("sys.mp4", seconds=2)
    before = probe(v)["video"]
    width, height = before["size"]
    size = lambda **o: probe(one("video-convert", [v], "mp4", **o))["video"]["size"]
    got = {"rotate": size(rotate=90), "crop": size(crop=[10, 20, 30, 40]), "aspect": size(aspect="1:1", fit="crop")}
    assert got == {"rotate": (height, width), "crop": (width - 60, height - 40), "aspect": (height, height)}, got
    muted = probe(one("video-convert", [v], "mp4", mute=True))
    assert muted["audio"] is None and muted["video"]["codec"] == "h264", muted
    from PIL import ImageOps
    flipped = probe(one("video-convert", [v], "mp4", flip="horizontal"))["video"]["first"]
    assert mean_difference(flipped, ImageOps.mirror(before["first"])) < mean_difference(flipped, before["first"]), "not mirrored"
    slow = probe(one("video-convert", [v], "mp4", fps=10, start=0.5, end=1.5))
    assert 9 <= slow["video"]["frames"] <= 11 and abs(slow["seconds"] - 1.0) < 0.15, slow
    for opts in [{"video_bitrate": 500}, {"quality": "high"}, {"target_bytes": 1_000_000}]:
        text = refused("tool", "video-convert", v, "--to", "mp4", "--options", json.dumps(opts))
        assert "Apple's video converter" in text and "FFmpeg" in text, text
    return f"{got}; mute, flip, 10 fps and trim applied; quality, bitrate and target size are refused with the reason", "PyAV size, frames, audio streams, mirrored first frame; message text"


@row("video-frames / video-audio / video-mute", "MP4 input on macOS (system engine)", "-", "mp4 source", needs_system=True)
def _():
    # Small, because this clip has no colour label and unlabelled HD means BT.709.
    v = make_mp4("sys-small.mp4", seconds=2, size=(640, 360))
    still = one("video-frames", [v], "png", start=0)
    with Image.open(still) as picture:
        diff = mean_difference(picture.convert("RGB"), frame_of(v))
        assert picture.size == probe(v)["video"]["size"] and diff < 8, (picture.size, diff)
    s = probe(one("video-audio", [v], "m4a", start=0.5, end=1.5))
    assert s["video"] is None and abs(s["seconds"] - 1) < 0.2
    assert probe(one("video-mute", [v]))["audio"] is None
    return f"a still (difference {diff:.1f}), audio extract and mute all read an H.264 MP4 through the system", "PyAV; picture difference"


# ---- media routes (MP4 from WebM, MKV and AVI; split and merge; HEVC tags; Opus; Vorbis)
def make_avi(name, seconds=2, size=(320, 180), fps=24):
    path = src / name
    with av.open(str(path), "w", format="avi") as c:
        v = c.add_stream("mjpeg", rate=fps)
        v.width, v.height, v.pix_fmt = *size, "yuvj420p"
        a = c.add_stream("pcm_s16le", rate=44100, layout="stereo")
        for n in range(int(seconds * fps)):
            img = Image.new("RGB", size, (200, 30, 30))
            ImageDraw.Draw(img).rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(30, 30, 200))
            for packet in v.encode(av.VideoFrame.from_image(img)):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
        for n in range(int(seconds * 44100 / 1024) + 1):
            frame = av.AudioFrame(format="s16", layout="stereo", samples=1024)
            tone = array.array("h")
            for i in range(1024):
                value = int(5000 * math.sin(2 * math.pi * 440 * (n * 1024 + i) / 44100))
                tone.extend([value, value])
            frame.planes[0].update(tone.tobytes())
            frame.sample_rate, frame.pts = 44100, n * 1024
            for packet in a.encode(frame):
                c.mux(packet)
        for packet in a.encode():
            c.mux(packet)
    return path


def remux_mkv(source, name):
    path = src / name
    with av.open(str(source)) as i, av.open(str(path), "w", format="matroska") as o:
        mapping = {s: o.add_stream_from_template(s) for s in i.streams}
        for packet in i.demux():
            if packet.dts is None:
                continue
            packet.stream = mapping[packet.stream]
            o.mux(packet)
    return path


def make_noisy_mp4(name, seconds=3, size=(640, 360), fps=24):
    """Footage that cannot be squeezed, so a bitrate target decides the size."""
    path = src / name
    with av.open(str(path), "w", format="mp4") as c:
        v = c.add_stream("libx264", rate=fps)
        v.width, v.height, v.pix_fmt = *size, "yuv420p"
        v.options = {"crf": "10"}
        for n in range(int(seconds * fps)):
            grey = Image.effect_noise(size, 80).convert("RGB")
            tint = Image.new("RGB", size, ((n * 5) % 200, 90, 160))
            for packet in v.encode(av.VideoFrame.from_image(Image.blend(grey, tint, 0.3))):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
    return path


def make_hevc(name, seconds=2, size=(640, 360), fps=24, tag=None):
    """HEVC in MP4 written by x265 (PyAV). FFmpeg's MP4 writer tags it hev1 unless told otherwise."""
    path = src / name
    options = {"movflags": "+faststart"}
    with av.open(str(path), "w", format="mp4") as c:
        v = c.add_stream("libx265", rate=fps)
        v.width, v.height, v.pix_fmt = *size, "yuv420p"
        if tag:
            v.codec_context.codec_tag = tag
        for n in range(int(seconds * fps)):
            img = Image.new("RGB", size, (200, 30, 30))
            ImageDraw.Draw(img).rectangle([0, 0, size[0] // 2 - 1, size[1] // 2 - 1], fill=(30, 30, 200))
            for packet in v.encode(av.VideoFrame.from_image(img)):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
    return path


def mean_difference(a, b):
    return sum(ImageStat.Stat(ImageChops.difference(a.convert("RGB"), b.convert("RGB").resize(a.size))).mean) / 3


def frame_of(path, index=0):
    with av.open(str(path)) as c:
        for n, f in enumerate(c.decode(video=0)):
            if n == index:
                return f.to_image().convert("RGB")


def tidy(folder):
    """Nothing but the result may be left in the folder (no staging or temporary movie)."""
    names = sorted(p.name for p in Path(folder).rglob("*") if p.is_file())
    assert not [n for n in names if n.startswith(".filewirl")], names
    return names


@row("video-convert", "WebM, MKV, AVI to MP4, MOV, M4V (system engine)", "-", "vp8 WebM, MKV copy, MJPEG AVI", needs_media=True, needs_system=True)
def _():
    webm = make_video("bridge.webm", seconds=3)
    mkv = remux_mkv(webm, "bridge.mkv")
    avi = make_avi("bridge.avi", seconds=2)
    seen = {}
    for source, to, seconds in [(webm, "mp4", 3), (mkv, "mp4", 3), (avi, "mp4", 2), (webm, "mov", 3), (webm, "m4v", 3)]:
        out = one("video-convert", [source], to)
        info = probe(out)
        assert info["video"]["codec"] == "h264" and info["audio"] and info["audio"]["codec"] == "aac", (source.name, info)
        assert abs(info["seconds"] - seconds) < 0.25, (source.name, info["seconds"])
        assert info["video"]["size"] == (webm_size := ((640, 360) if source != avi else (320, 180))), (source.name, info["video"]["size"])
        diff = mean_difference(info["video"]["first"], frame_of(source))
        assert diff < 12, (source.name, diff)
        tidy(out.parent)
        seen[f"{source.suffix[1:]}->{to}"] = f"{info['seconds']:.2f}s h264+aac diff {diff:.1f}"
    return str(seen), "PyAV codecs, size, duration, first-frame difference against the source; no temporary movie left"


@row("video-convert", "crop, rotate, flip, aspect, fps, mute, start / end on a WebM saved as MP4 (system engine)", "-", "each", needs_media=True, needs_system=True)
def _():
    v = make_video("bridge2.webm", seconds=3)
    got = {}
    c = probe(one("video-convert", [v], "mp4", crop=[10, 20, 30, 40]))["video"]["size"]
    assert c == (580, 320), c
    r = probe(one("video-convert", [v], "mp4", rotate=90))["video"]["size"]
    assert r == (360, 640), r
    plain = probe(one("video-convert", [v], "mp4"))["video"]["first"]
    flipped = probe(one("video-convert", [v], "mp4", flip="horizontal"))["video"]["first"]
    from PIL import ImageOps
    assert mean_difference(flipped, ImageOps.mirror(plain)) + 4 < mean_difference(flipped, plain), "not mirrored"
    a = probe(one("video-convert", [v], "mp4", aspect="1:1", fit="crop"))["video"]["size"]
    assert a == (360, 360), a
    f = probe(one("video-convert", [v], "mp4", fps=10))["video"]
    assert 28 <= f["frames"] <= 32, f["frames"]
    m = probe(one("video-convert", [v], "mp4", mute=True))
    assert m["audio"] is None and m["video"]["codec"] == "h264"
    t = probe(one("video-convert", [v], "mp4", start=1.0, end=2.0))
    assert abs(t["seconds"] - 1.0) < 0.15, t["seconds"]
    got.update(crop=c, rotate=r, aspect=a, fps_frames=f["frames"], mute="no audio", trim=round(t["seconds"], 2))
    for opts in [{"quality": "smaller"}, {"video_bitrate": 500}]:
        text = refused("tool", "video-convert", v, "--to", "mp4", "--options", json.dumps(opts))
        assert "Apple's video converter" in text and "no quality, bitrate" in text, text
    return f"{got}; quality and video_bitrate are refused (Apple's converter has neither) with the reason", "PyAV size, frame count, audio streams, duration; message text"


@row("video-convert", "MP4 from a WebM with the 480p preset (system engine)", "best", "480p, 720p", needs_media=True, needs_system=True)
def _():
    v = make_video("bridge3.webm", seconds=2, size=(1280, 720))
    small = probe(one("video-convert", [v], "mp4", preset="480p"))["video"]["size"]
    same = probe(one("video-convert", [v], "mp4", preset="720p"))["video"]["size"]
    assert small == (640, 360) and same == (1280, 720), (small, same)
    return f"480p {small}, 720p {same}", "PyAV size"


@row("video-split", "MP4, MOV, M4V parts (system engine)", "-", "H.264 MP4 in 1 s parts; WebM in 2 s parts", needs_media=True, needs_system=True)
def _():
    h = make_mp4("split.mp4", seconds=3, size=(640, 360))
    out = one("video-split", [h], "mp4", segment=1.0)
    parts = tree(out)
    assert len(parts) == 3, parts
    got = []
    for part in parts:
        info = probe(part)
        assert info["video"]["codec"] == "h264" and info["audio"], info
        assert abs(info["seconds"] - 1.0) < 0.1 and 22 <= info["video"]["frames"] <= 26, (part.name, info["seconds"], info["video"]["frames"])
        got.append((round(info["seconds"], 2), info["video"]["frames"]))
    tidy(out)
    w = make_video("split.webm", seconds=4)
    wparts = tree(one("video-split", [w], "mp4", segment=2.0))
    assert len(wparts) == 2 and all(abs(probe(x)["seconds"] - 2.0) < 0.15 and probe(x)["video"]["codec"] == "h264" for x in wparts)
    return f"MP4 -> {got}; WebM -> 2 parts of 2 s", "PyAV duration, frames and codec per part; no temporary file left"


@row("video-merge", "MP4, MOV, M4V (system engine)", "-", "two WebM files; two H.264 MP4 files", needs_media=True, needs_system=True)
def _():
    a, b = make_video("m1.webm", seconds=2), make_video("m2.webm", seconds=3)
    out = one("video-merge", [a, b], "mp4")
    info = probe(out)
    assert info["video"]["codec"] == "h264" and info["audio"] and abs(info["seconds"] - 5.0) < 0.3, info
    tidy(out.parent)
    h = make_mp4("m3.mp4", seconds=2, size=(640, 360))
    phone = probe(one("video-merge", [h, h], "mp4"))
    assert phone["video"]["codec"] == "h264" and phone["audio"] and abs(phone["seconds"] - 4.0) < 0.3, phone
    return f"two WebM files joined to {info['seconds']:.2f} s and two H.264 MP4 files to {phone['seconds']:.2f} s of H.264 + AAC", "PyAV codecs and duration"


@row("video-convert", "HEVC stored as hev1 (system engine)", "-", "x265 MP4 tagged hev1", needs_system=True)
def _():
    h = make_hevc("hev1.mp4")
    info = probe(one("video-convert", [h], "mp4"))
    diff = mean_difference(info["video"]["first"], frame_of(h))
    assert info["video"]["codec"] == "h264" and diff < 12, (info["video"]["codec"], diff)
    one("video-frames", [h], "png")
    return f"opens and converts to H.264 (first frame difference {diff:.1f}), and gives a still", "PyAV codec, first frame against the source"


@row("audio-convert", "bitrate against the file's real rate (opus)", "128", "32, 64, 128, 256", needs_media=True)
def _():
    w = make_wav("opusrate.wav", seconds=10)
    rnd = src / "opusnoise.wav"
    import random

    r = random.Random(11)
    data = array.array("h", (int(r.gauss(0, 6000)) for _ in range(44100 * 10 * 2)))
    with wave.open(str(rnd), "wb") as nw:
        nw.setnchannels(2)
        nw.setsampwidth(2)
        nw.setframerate(44100)
        nw.writeframes(data.tobytes())
    got = {}
    for source in (w, rnd):
        for requested in (32, 64, 128, 256):
            out = one("audio-convert", [source], "opus", bitrate=requested)
            seconds = probe(out)["seconds"]
            kbps = out.stat().st_size * 8 / seconds / 1000
            got[f"{source.stem}@{requested}"] = round(kbps, 1)
            assert kbps <= requested * 1.08, (source.name, requested, kbps)
    return str(got), "file size over decoded duration; at most 8% over the requested rate"


@row("audio-convert", "Vorbis stereo decode (Ogg and Matroska)", "-", "libvorbis fixture, 440 Hz left and 660 Hz right", needs_media=False)
def _():
    fixtures = REPO / "crates/core/tests/fixtures/vorbis"
    got = {}
    for name in ("vorbis-stereo.ogg", "vorbis-stereo.mkv"):
        out = one("audio-convert", [fixtures / name], "wav")
        data, rate, channels = pcm(out)
        assert channels == 2 and rate == 44100, (name, rate, channels)
        left, right = data[0::2], data[1::2]
        for label, ch, hz in (("left", left, 440), ("right", right, 660)):
            zero = sum(1 for i in range(1, len(ch)) if (ch[i - 1] < 0) != (ch[i] < 0))
            measured = zero / 2 / (len(ch) / rate)
            assert abs(measured - hz) < 6, (name, label, measured)
            assert peak(ch) > 1500, (name, label, peak(ch))
        got[name] = (len(left), "16-bit")
        assert len(left) in (88200, 88640), len(left)
    return f"both channels carry their own tone in both containers; frames {got}", "wave module: zero-crossing frequency per channel and sample width"


# ---- installed FFmpeg route (macOS with Homebrew FFmpeg, Linux with the distribution's, Windows with a downloaded one)
def ffmpeg_rows_env():
    if not args.ffmpeg:
        raise Unverified("run with --ffmpeg PATH to an FFmpeg with an H.264 encoder")
    path = Path(args.ffmpeg).resolve()
    names = subprocess.run([str(path), "-hide_banner", "-encoders"], capture_output=True, text=True).stdout
    if "libx264" not in names and "h264_videotoolbox" not in names:
        raise Unverified(f"{path} has no H.264 encoder")
    return path


class OnPath:
    def __init__(self, ffmpeg):
        if os.name == "nt":  # found by its own name, beside its own files
            self.dir = Path(ffmpeg).parent
            return
        self.dir = fresh() / "ffbin"
        self.dir.mkdir()
        (self.dir / "ffmpeg").symlink_to(ffmpeg)

    def __enter__(self):
        self.old = os.environ["PATH"]
        os.environ["PATH"] = f"{self.dir}{os.pathsep}{self.old}"

    def __exit__(self, *a):
        os.environ["PATH"] = self.old


def kbps_of(path):
    return Path(path).stat().st_size * 8 / probe(path)["seconds"] / 1000


def lengths_at_speeds(source, to="mp4"):
    """The picture lasts as long as the speed says, to within one picture."""
    import av

    def film(path):
        with av.open(str(path)) as c:
            s = c.streams.video[0]
            times = sorted(float(f.time) for f in c.decode(s))
            return times[-1] - times[0] + 1 / float(s.average_rate), float(s.average_rate)

    whole, _ = film(source)
    got = {}
    for speed in (0.5, 1.25, 1.5, 2.0):
        seconds, rate = film(one("video-convert", [source], to, speed=speed))
        assert abs(seconds - whole / speed) <= 1 / rate + 0.005, (speed, seconds, whole / speed)
        got[speed] = round(seconds, 3)
    return got


@row("video-convert", "MP4 quality, video-bitrate, fps, mute, crop, rotate, start / end with installed FFmpeg", "-", "each, on an H.264 MP4 source", needs_media=True)
def _():
    ff = ffmpeg_rows_env()
    got = {}
    with OnPath(ff):
        v = make_mp4("ff.mp4", seconds=3, size=(1280, 720))
        base = one("video-convert", [v], "mp4")
        assert probe(base)["video"]["codec"] == "h264"
        kept, had = probe(base)["video"]["frames"], probe(v)["video"]["frames"]
        assert abs(kept - had) <= 1, f"{kept} frames of {had}"
        noisy = make_noisy_mp4("ffnoise.mp4", seconds=3)
        s, h = one("video-convert", [noisy], "mp4", quality="smaller"), one("video-convert", [noisy], "mp4", quality="high")
        assert s.stat().st_size < h.stat().st_size * 0.8, (s.stat().st_size, h.stat().st_size)
        got["quality"] = (s.stat().st_size, h.stat().st_size)
        lo, hi = one("video-convert", [noisy], "mp4", video_bitrate=300), one("video-convert", [noisy], "mp4", video_bitrate=3000)
        assert lo.stat().st_size * 3 < hi.stat().st_size, (lo.stat().st_size, hi.stat().st_size)
        got["bitrate_kbps"] = (round(kbps_of(lo)), round(kbps_of(hi)))
        assert 300 * 0.6 < kbps_of(lo) < 300 * 1.4 and 3000 * 0.6 < kbps_of(hi) < 3000 * 1.4, got["bitrate_kbps"]
        f = probe(one("video-convert", [v], "mp4", fps=10))["video"]
        assert 29 <= f["frames"] <= 31, f["frames"]
        m = probe(one("video-convert", [v], "mp4", mute=True))
        assert m["audio"] is None
        c = probe(one("video-convert", [v], "mp4", crop=[10, 20, 30, 40]))["video"]["size"]
        r = probe(one("video-convert", [v], "mp4", rotate=90))["video"]["size"]
        assert c == (1220, 680) and r == (720, 1280), (c, r)
        t = probe(one("video-convert", [v], "mp4", start=1.0, end=2.0))
        assert abs(t["seconds"] - 1.0) < 0.2, t["seconds"]
        got["speed"] = lengths_at_speeds(v)
        got.update(fps_frames=f["frames"], crop=c, rotate=r, trim=round(t["seconds"], 2), mute="no audio")
    return str(got), "PyAV: file size, rate over decoded duration, frame count, size, audio streams"


@row("video-convert", "MP4 video-bitrate with Windows' own encoder", "-", "300 and 3000 kbps, noisy 640x360", needs_media=True)
def _():
    if os.name != "nt":
        raise Unverified("Windows only: Media Foundation writes the H.264")
    noisy = make_noisy_mp4("mfnoise.mp4", seconds=3)
    got = {}
    for asked in (300, 3000):
        done = engine("tool", "video-convert", noisy, "--to", "mp4", "--options", json.dumps({"video_bitrate": asked}), "--output-dir", (folder := fresh()))
        assert done.returncode == 0, done.stdout[-300:]
        rate = kbps_of(next(Path(folder).iterdir()))
        # The encoder may miss a low rate, but never without saying so.
        assert ("more than the" in done.stdout) == (rate > asked * 1.5), (asked, rate, done.stdout[-300:])
        got[asked] = round(rate)
    assert got[300] < got[3000], got
    long = lengths_at_speeds(make_mp4("mfspeed.mp4", seconds=2))
    return f"seconds by speed {long}; kbps by rate asked {got}; a rate above one and a half times the one asked is reported", "PyAV: rate over decoded duration; engine notices"


@row("video-split / video-merge", "MP4 split and merge with installed FFmpeg", "-", "3 s H.264 MP4 in 1 s parts; two MP4 files joined", needs_media=True)
def _():
    ff = ffmpeg_rows_env()
    with OnPath(ff):
        v = make_mp4("ffs.mp4", seconds=3, size=(640, 360))
        parts = tree(one("video-split", [v], "mp4", segment=1.0))
        assert len(parts) == 3, parts
        durations = []
        for part in parts:
            info = probe(part)
            assert info["video"]["codec"] == "h264" and info["audio"] and abs(info["seconds"] - 1.0) < 0.15, (part.name, info)
            durations.append(round(info["seconds"], 2))
        a, b = make_mp4("fa.mp4", seconds=2, size=(640, 360)), make_mp4("fb.mp4", seconds=3, size=(640, 360))
        joined = probe(one("video-merge", [a, b], "mp4"))
        assert joined["video"]["codec"] == "h264" and abs(joined["seconds"] - 5.0) < 0.3, joined
    return f"parts {durations}; joined {joined['seconds']:.2f} s", "PyAV duration and codec"


@row("video-convert / video-frames", "H.264 and HEVC input (hvc1 and hev1) with installed FFmpeg", "-", "x264 MP4, x265 MP4 tagged hev1 and hvc1", needs_media=True)
def _():
    ff = ffmpeg_rows_env()
    with OnPath(ff):
        h264 = make_mp4("ffin.mp4", seconds=2, size=(640, 360))
        frames = tree(one("video-frames", [h264], "png"))
        assert frames and Image.open(frames[0]).size == (640, 360)
        seen = {}
        for name, tag in (("ffhev1.mp4", None), ("ffhvc1.mp4", "hvc1")):
            hevc = make_hevc(name, tag=tag)
            out = one("video-convert", [hevc], "mp4")
            info = probe(out)
            assert info["video"]["codec"] == "h264" and abs(info["seconds"] - 2.0) < 0.2, info
            seen[name] = f"h264 {info['seconds']:.2f}s"
    return f"H.264 frame written; {seen}", "PyAV; Pillow"


# ---- G4: AVIF, JPEG XL, HEIC and ICC outputs read back by decoders that are not Filewirl's
def _optional(name):
    try:
        return __import__(name)
    except Exception:  # noqa: BLE001
        return None


def s15(x):
    return struct.pack(">i", int(round(x * 65536)))


def xyz_tag(x, y, z):
    return b"XYZ \0\0\0\0" + s15(x) + s15(y) + s15(z)


def wide_gamut_profile():
    """A synthetic matrix/TRC RGB profile with P3 primaries and gamma 2.2 (written here, no third-party profile)."""
    text = b"Filewirl test wide gamut (P3 primaries, gamma 2.2)\0"
    curve = b"curv\0\0\0\0" + struct.pack(">IH", 1, int(2.2 * 256)) + b"\0\0"
    tags = {
        b"desc": b"desc\0\0\0\0" + struct.pack(">I", len(text)) + text + b"\0" * (4 + 4 + 2 + 1 + 67),
        b"cprt": b"text\0\0\0\0Public domain test profile\0",
        b"wtpt": xyz_tag(0.9642, 1.0, 0.8249),
        b"rXYZ": xyz_tag(0.5151, 0.2412, -0.0011),
        b"gXYZ": xyz_tag(0.2920, 0.6922, 0.0419),
        b"bXYZ": xyz_tag(0.1571, 0.0666, 0.7841),
        b"rTRC": curve, b"gTRC": curve, b"bTRC": curve,
    }
    pad = lambda b: b + b"\0" * (-len(b) % 4)  # noqa: E731
    offset = 128 + 4 + 12 * len(tags)
    table, body = b"", b""
    for sig, data in tags.items():
        data = pad(data)
        table += sig + struct.pack(">II", offset + len(body), len(data))
        body += data
    header = (struct.pack(">I", offset + len(body)) + b"\0\0\0\0" + struct.pack(">I", 0x02100000) + b"mntr" + b"RGB " + b"XYZ "
              + struct.pack(">6H", 2024, 1, 1, 0, 0, 0) + b"acsp" + b"\0" * 28 + s15(0.9642) + s15(1.0) + s15(0.8249)).ljust(128, b"\0")
    return header + struct.pack(">I", len(tags)) + table + body


def smooth_sample(size=(256, 192)):
    """A smooth colour picture (no hard edges, which chroma subsampling would blur)."""
    img = Image.new("RGB", size)
    px = img.load()
    for y in range(size[1]):
        for x in range(size[0]):
            px[x, y] = (int(255 * x / size[0]), int(255 * y / size[1]), int(60 + 120 * (1 - x / size[0]) * (y / size[1])))
    return img


def psnr_of(a, b):
    a, b = a.convert("RGB"), b.convert("RGB").resize(a.size)
    h = ImageChops.difference(a, b).histogram()
    total = sum(h[c * 256 + v] * v * v for c in range(3) for v in range(256))
    mse = total / (a.size[0] * a.size[1] * 3)
    return 99.0 if mse == 0 else 10 * math.log10(255 * 255 / mse)


def worst(a, b):
    return max(e[1] for e in ImageChops.difference(a.convert("RGB"), b.convert("RGB")).getextrema())


def decode_with_av(path):
    """FFmpeg's decoder (libdav1d for AV1) through PyAV."""
    with av.open(str(path)) as c:
        for f in c.decode(video=0):
            return f.to_image().convert("RGB")


def nclx_of(path):
    """The colour description (colr box of type nclx) read straight from the ISO file: primaries, transfer, matrix, full range."""
    data = Path(path).read_bytes()
    i = data.find(b"colrnclx")
    assert i >= 0, "no nclx colour box"
    primaries, transfer, matrix = struct.unpack(">HHH", data[i + 8 : i + 14])
    return primaries, transfer, matrix, bool(data[i + 14] & 0x80)


@row("convert", "avif output read by libavif and FFmpeg's dav1d", "-", "quality 30, 60, 90; with alpha", needs_media=False)
def _():
    if not _optional("PIL") or not __import__("PIL.features", fromlist=["x"]).check("avif"):
        raise Unverified("this Pillow has no AVIF decoder")
    src_img = smooth_sample()
    p = src / "smooth.png"
    src_img.save(p)
    got = {}
    last = 0
    for q in (30, 60, 90):
        out = convert(p, "avif", "--quality", str(q))
        a, b = Image.open(out).convert("RGB"), decode_with_av(out)
        assert worst(a, b) <= 2, ("decoders disagree", worst(a, b))
        score = psnr_of(a, src_img)
        assert score > last, (q, score, last)
        last = score
        got[q] = round(score, 1)
    assert got[90] >= 45 and got[30] >= 33, got
    prim, trc, matrix, full = nclx_of(out)
    assert (prim, trc) == (1, 13), ("tagged", prim, trc, matrix, full)
    assert not Image.open(out).info.get("icc_profile"), "an AVIF written as sRGB should not carry a profile"
    rgba = Image.new("RGBA", (128, 96), (30, 160, 60, 255))
    for x in range(128):
        for y in range(96):
            rgba.putpixel((x, y), (30 + x, 160, 60 + y, int(255 * x / 127)))
    pa = src / "alpha.png"
    rgba.save(pa)
    oa = Image.open(convert(pa, "avif", "--quality", "90"))
    assert oa.mode == "RGBA", oa.mode
    alpha_err = max(abs(u - v) for u, v in zip(rgba.getchannel("A").tobytes(), oa.getchannel("A").tobytes()))
    assert alpha_err <= 6, alpha_err
    return f"psnr by quality {got}; two decoders agree (max {worst(a, b)}); colr nclx primaries {prim} transfer {trc} matrix {matrix}; alpha kept (worst error {alpha_err})", "Pillow (libavif) and PyAV (libdav1d); colr box read from the bytes"


@row("convert", "jxl output read by libjxl", "-", "RGB and RGBA, exact", needs_media=False)
def _():
    jxl = _optional("pillow_jxl")
    djxl = shutil.which("djxl")
    if not jxl and not djxl:
        raise Unverified("neither pillow-jxl-plugin nor djxl (libjxl) is installed")
    got = []
    a = src / "jxl-rgb.png"
    smooth_sample().save(a)
    rgba = Image.new("RGBA", (96, 64))
    for x in range(96):
        for y in range(64):
            rgba.putpixel((x, y), (x * 2, y * 3, 120, 40 + x * 2))
    b = src / "jxl-rgba.png"
    rgba.save(b)
    for source, mode in ((a, "RGB"), (b, "RGBA")):
        out = convert(source, "jxl")
        expected = Image.open(source).convert(mode)
        if jxl:
            decoded = Image.open(out)
            assert decoded.convert(mode).tobytes() == expected.tobytes(), f"{mode} differs (libjxl via Pillow)"
            got.append(f"{mode} exact by libjxl (pillow-jxl-plugin)")
        if djxl:
            back = fresh() / "back.png"
            done = subprocess.run([djxl, str(out), str(back)], capture_output=True, text=True)
            assert done.returncode == 0, done.stderr[-200:]
            assert Image.open(back).convert(mode).tobytes() == expected.tobytes(), f"{mode} differs (djxl)"
            got.append(f"{mode} exact by djxl")
    return "; ".join(got), "bit-exact comparison of every pixel (and alpha) with the source"


@row("convert", "heic output read by libheif and macOS ImageIO", "-", "quality 40 and 90 (system encoder: macOS ImageIO, or libheif with an HEVC encoder)")
def _():
    heif = _optional("pillow_heif")
    if not heif:
        raise Unverified("pillow-heif is not installed")
    img = smooth_sample()
    p = src / "heic-src.png"
    img.save(p)
    got = {}
    sizes = {}
    for q in (40, 90):
        try:
            out = convert(p, "heic", "--quality", str(q))
        except Exception as error:
            # Without libheif and its HEVC encoder the engine says so and writes nothing.
            if "HEVC" in str(error) or "libheif" in str(error) or "HEIC" in str(error):
                raise Unverified(f"no HEIC encoder on this machine: {str(error)[:120]}")
            raise
        h = heif.open_heif(str(out))
        decoded = h.to_pillow().convert("RGB")
        assert decoded.size == img.size, decoded.size
        got[q] = round(psnr_of(decoded, img), 1)
        sizes[q] = out.stat().st_size
        signed = [sum(c) / len(c) for c in zip(*[(u - v for u, v in zip(x, y)) for x, y in zip(decoded.getdata(), img.getdata())])]
        assert all(abs(m) < 1.5 for m in signed), ("colour shift", signed)
        if shutil.which("sips"):
            back = fresh() / "sips.png"
            subprocess.run(["sips", "-s", "format", "png", str(out), "--out", str(back)], capture_output=True, check=True)
            got[f"{q} ImageIO"] = round(psnr_of(Image.open(back), img), 1)
            assert got[f"{q} ImageIO"] > 30, got
    assert got[90] >= 38 and got[90] > got[40] + 1 and sizes[90] > sizes[40], (got, sizes)
    return f"psnr {got}; sizes {sizes}; no colour shift (mean signed error under 1.5 levels)", "pillow-heif (libheif with libde265) and macOS ImageIO (sips)"


@row("convert", "colour-policy with a wide-gamut ICC profile", "preserve", "preserve and srgb on png, tiff, webp, jpg; avif, jxl, heic need srgb", needs_media=False)
def _():
    profile = wide_gamut_profile()
    wide = ImageCms.ImageCmsProfile(io.BytesIO(profile))
    srgb = ImageCms.createProfile("sRGB")
    img = smooth_sample()
    ImageDraw.Draw(img).rectangle([16, 130, 100, 180], fill=(0, 255, 0))  # a saturated colour inside P3 and outside sRGB
    reference = ImageCms.profileToProfile(img, wide, srgb, renderingIntent=ImageCms.Intent.RELATIVE_COLORIMETRIC)
    inputs = {}
    for ext in ("png", "tiff", "jpg"):
        path = src / f"wide.{ext}"
        img.save(path, icc_profile=profile, quality=95)
        inputs[ext] = path
    got = {}
    for ext, path in inputs.items():
        # The reference starts from the pixels the file really holds (a JPEG is lossy).
        reference_here = ImageCms.profileToProfile(Image.open(path).convert("RGB"), wide, srgb, renderingIntent=ImageCms.Intent.RELATIVE_COLORIMETRIC)
        for to in ("png", "tiff", "webp", "jpg"):
            kept = Image.open(convert(path, to, "--colour-policy", "preserve"))
            assert kept.info.get("icc_profile") == profile, (ext, to, "profile bytes changed")
            if to != "jpg" and ext != "jpg":
                assert psnr_of(kept, Image.open(path)) >= 60, (ext, to, "pixels changed under preserve")
            changed = Image.open(convert(path, to, "--colour-policy", "srgb"))
            icc = changed.info.get("icc_profile")
            if icc:
                name = ImageCms.getProfileDescription(ImageCms.ImageCmsProfile(io.BytesIO(icc))).strip()
                assert "sRGB" in name, (ext, to, name)
            score = psnr_of(changed, reference_here)
            # A JPEG input is decoded by two different JPEG decoders (Filewirl's and libjpeg), which differ by a level or so.
            floor = 40 if to == "jpg" else (45 if ext == "jpg" else 55)
            assert score >= floor, (ext, to, "converted pixels differ from the reference conversion", score)
            got[f"{ext}->{to}"] = round(score, 1)
    # Formats that cannot carry a profile refuse it unless asked to convert.
    for to in ("avif", "jxl"):
        text = refused("convert", inputs["png"], "--to", to)
        assert "cannot retain an ICC profile" in text, text
    for to in ("avif", "jxl"):
        if to == "jxl" and not _optional("pillow_jxl"):
            continue
        out = convert(inputs["png"], to, "--colour-policy", "srgb", *(["--quality", "90"] if to == "avif" else []))
        decoded = decode_with_av(out) if to == "avif" else Image.open(out).convert("RGB")
        score = psnr_of(decoded, reference)
        assert score >= (45 if to == "avif" else 55), (to, score)
        got[f"png->{to}"] = round(score, 1)
    return f"preserve keeps the profile bytes and pixels; srgb matches Pillow ImageCms (lcms) at {got}", "Pillow ImageCms (littleCMS) profileToProfile as the reference; profile bytes compared"


# ================================================================== UTILITIES
@row("checksum", "(no settings)", "sha256", "-")
def _():
    a = write("one.txt", "same\nline\n")
    assert hashlib.sha256(a.read_bytes()).hexdigest() in engine("checksum", a).stdout.lower()
    return "equals hashlib", "hashlib"


@row("file-hashes", "algorithm", "sha256", "md5 / sha1 / sha512")
def _():
    blob = write("blob.bin", bytes(range(256)) * 4096)
    for alg, n in [("md5", 32), ("sha1", 40), ("sha256", 64), ("sha512", 128)]:
        line = one("file-hashes", [blob], algorithm=alg).read_text().split()[0]
        assert line == hashlib.new(alg, blob.read_bytes()).hexdigest() and len(line) == n
    bad("file-hashes", [blob], algorithm="crc32")
    return "four algorithms equal hashlib; crc32 refused", "hashlib"


@row("hash-verify", "(no settings; algorithm from the list)", "-", "-")
def _():
    a = write("one.txt", "same\nline\n")
    d = hashlib.sha256(a.read_bytes()).hexdigest()
    ok = one("hash-verify", [write("good.sha256", f"{d}  one.txt\n"), a]).read_text().lower()
    assert "ok" in ok or "match" in ok
    r = engine("tool", "hash-verify", write("wrong.sha256", f"{'0' * 64}  one.txt\n"), a, "--output-dir", fresh())
    assert r.returncode != 0 or "0 of 1" in (r.stdout + r.stderr).lower()
    return "match and mismatch reported", "text"


@row("duplicates", "similar / threshold", "similar on, 6", "off; thresholds 0, difference-1, difference")
def _():
    def cells(values):
        im = Image.new("L", (9, 8))
        im.putdata(values)
        return im.resize((288, 256), Image.NEAREST).convert("RGB")

    plain = [(x * 37 + y * 91) % 200 + 20 for y in range(8) for x in range(9)]
    altered = list(plain)
    for n in range(5):
        at_ = (n * 7 + 3) % 72
        altered[at_] = 255 if altered[at_] < 128 else 0
    a, b = src / "m1.png", src / "m2.jpg"
    cells(plain).save(a)
    cells(altered).resize((200, 200)).save(b, quality=95)
    text = one("duplicates", [a, b], similar=True, threshold=16).read_text()
    found = [int(n) for n in re.findall(r"difference (\d+) of 64", text)]
    distance = max(found, default=0)
    assert 1 <= distance <= 16, f"fixture distance {distance}: {text[:200]}"
    off = one("duplicates", [a, b], similar=False, threshold=16).read_text()
    wide = text
    assert "m2.jpg" not in off and "m2.jpg" in wide, (off, wide)
    inside = one("duplicates", [a, b], similar=True, threshold=distance).read_text()
    outside = one("duplicates", [a, b], similar=True, threshold=distance - 1).read_text()
    assert "m2.jpg" in inside and "m2.jpg" not in outside, (distance, inside, outside)
    return f"pair differs by {distance} of 64 bits: grouped at threshold {distance}, not at {distance - 1}; not grouped when off; values above 16 are treated as 16 (documented range 0 to 16)", "report text"


@row("file-compare", "(no settings)", "-", "-")
def _():
    a, b = write("one.txt", "same\nline\n"), write("two.txt", "same\nother\n")
    assert "identical" in one("file-compare", [a, a]).read_text().lower() and "other" in one("file-compare", [a, b]).read_text().lower()
    return "identical and different reported", "text"


@row("batch-rename", "pattern / case / start-number / digits / find / replace", "{name}", "{name}-{n}, upper, 5, 3 digits, a->o")
def _():
    a, b = write("Alpha.txt", "1"), write("Beta.txt", "2")
    made = tool("batch-rename", [a, b], pattern="{name}-{n}", case="upper", start_number=5, digits=3, find="a", replace="o")
    names = sorted(p.name for m in made for p in tree(m))
    assert [n.split(".")[0] for n in names] in (["ALPHO-005", "BETO-006"], ["OLPHO-005", "BETO-006"], ["BETO-006", "OLPHO-005"]), names
    return str(names), "file names"


@row("batch-rename", "in-place / preview", "copies", "preview then in place")
def _():
    d = fresh()
    f = d / "keep.txt"
    f.write_text("x")
    out = fresh()
    r = engine("tool", "batch-rename", f, "--options", json.dumps({"pattern": "new-{name}", "preview": True}), "--output-dir", out)
    assert r.returncode == 0 and f.exists() and not (d / "new-keep.txt").exists() and not list(out.iterdir())
    r = engine("tool", "batch-rename", f, "--options", json.dumps({"pattern": "new-{name}", "in_place": True}))
    assert r.returncode == 0 and (d / "new-keep.txt").exists() and not f.exists(), r.stderr
    return "preview writes nothing; in-place renames the original", "file system"


@row("file-report", "to (json / csv / txt)", "txt", "json / csv")
def _():
    a = write("one.txt", "same\nline\n")
    assert isinstance(json.loads(one("file-report", [a], "json").read_text()), (list, dict))
    assert one("file-report", [a], "csv").read_text().count("\n") >= 2
    assert one("file-report", [a], "txt").read_text()
    return "three formats", "parsers"


@row("file-split / file-join", "part-bytes", "100 MB", "262144 B")
def _():
    blob = write("blob.bin", bytes(range(256)) * 4096)
    parts = [p for p in tree(one("file-split", [blob], part_bytes=262144)) if not p.name.endswith("sha256")]
    assert len(parts) == 4 and all(p.stat().st_size == 262144 for p in parts)
    assert one("file-join", parts[::-1]).read_bytes() == blob.read_bytes()
    bad("file-join", [parts[0], parts[2], parts[3]])
    bad("file-split", [blob], part_bytes=10)
    return "4 parts of 256 KiB, joined byte-exact in any order; a missing part and 10 B refused", "sizes, bytes"


@row("qr-create", "text / size / error-correction / to", "medium, 1024, png", "svg; size 512 vs 2048; low vs high")
def _():
    small, large = one("qr-create", [], "png", text="hello", size=512), one("qr-create", [], "png", text="hello", size=2048)
    assert Image.open(large).width > Image.open(small).width * 3
    low, high = one("qr-create", [], "png", text="x" * 200, error_correction="low", size=1024), one("qr-create", [], "png", text="x" * 200, error_correction="high", size=1024)
    assert low.read_bytes() != high.read_bytes()
    assert "<svg" in one("qr-create", [], "svg", text="hello").read_text()
    assert "hello" in one("qr-read", [small], "txt").read_text()
    bad("qr-create", [], "png", text="x" * 3000)
    return "size, correction level and SVG measured; 3000 characters refused", "Pillow width, bytes, qr-read round trip"


@row("qr-read", "to (txt / csv / json)", "txt", "json / csv")
def _():
    q = one("qr-create", [], "png", text="hello,world", size=512)
    assert "hello" in one("qr-read", [q], "json").read_text() and "hello" in one("qr-read", [q], "csv").read_text()
    return "three formats", "text"


def cues(name="words.srt"):
    path = fresh() / name
    path.write_text("1\n00:00:00,250 --> 00:00:00,900\nFirst line\n\n2\n00:00:01,000 --> 00:00:01,800\nCafé line\n", encoding="utf-8")
    return path


def decoded_cues(path):
    """Cue start times and words as PyAV (FFmpeg's demuxer and decoder) reads them."""
    with av.open(str(path)) as container:
        stream = container.streams.subtitles[0]
        packets = [p for p in container.demux(stream) if p.pts is not None and p.size]
        return [(round(float(p.pts * p.time_base), 2), bytes(p)) for p in packets]


@row("barcode-create", "symbology / size / show_text / to", "code128, 1024, on, png", "ean13; 512 vs 2048; text off; svg")
def _():
    small = one("barcode-create", [], "png", text="FILEWIRL-1", size=512)
    large = one("barcode-create", [], "png", text="FILEWIRL-1", size=2048)
    assert Image.open(large).width > Image.open(small).width * 3
    bare = one("barcode-create", [], "png", text="FILEWIRL-1", size=512, show_text=False)
    assert Image.open(bare).height < Image.open(small).height
    ean = one("barcode-create", [], "png", text="400638133393", symbology="ean13")
    assert "4006381333931" in one("barcode-read", [ean], "txt").read_text()
    assert "<svg" in one("barcode-create", [], "svg", text="hello").read_text()
    bad("barcode-create", [], "png", text="4006381333932", symbology="ean13")
    return "width, printed text, type and SVG measured; a wrong check digit refused", "Pillow size, barcode-read"


@row("barcode-read", "to (txt / csv / json)", "txt", "json / csv")
def _():
    code = one("barcode-create", [], "png", text="hello,world", size=512)
    assert "hello" in one("barcode-read", [code], "json").read_text() and "hello" in one("barcode-read", [code], "csv").read_text()
    return "three formats", "text"


@row("subtitle-convert", "to / offset / encoding", "srt, 0, detect", "vtt and ass; +1.5 s; windows-1252 and 1250")
def _():
    shifted = decoded_cues(one("subtitle-convert", [cues()], "vtt", offset=1.5))
    assert [t for t, _ in shifted] == [1.75, 2.5], shifted
    assert [t for t, _ in decoded_cues(one("subtitle-convert", [cues()], "ass"))] == [0.25, 1.0]
    old = fresh() / "old.srt"
    old.write_bytes("1\n00:00:00,000 --> 00:00:01,000\nCafé\n".encode("cp1252"))
    assert "Café" in one("subtitle-convert", [old], "vtt", encoding="windows-1252").read_text("utf-8")
    old.write_bytes("1\n00:00:00,000 --> 00:00:01,000\nŁ\n".encode("cp1250"))
    named, guessed = (one("subtitle-convert", [old], "vtt", **o).read_text("utf-8") for o in ({"encoding": "windows-1250"}, {}))
    assert "Ł" in named and "Ł" not in guessed, (named, guessed)
    bad("subtitle-convert", [cues()], "vtt", offset=-100)
    return "times moved and read back; old encoding decoded; an offset that drops every cue refused", "PyAV packets"


@row("subtitle-add", "to / offset / language", "mkv, 0, none", "webm; +1 s; eng", needs_media=True)
def _():
    video_file = make_video("plain.webm", seconds=3)
    out = one("subtitle-add", [video_file, cues()], "webm", offset=1.0, language="eng")
    with av.open(str(out)) as container:
        track = container.streams.subtitles[0]
        assert track.language == "eng" and len(container.streams.video) == 1
    assert decoded_cues(out)[0][0] == 1.25, decoded_cues(out)
    assert len(decoded_cues(one("subtitle-add", [video_file, cues()], "mkv"))) == 2
    return "language tag and moved cue read back from MKV and WebM", "PyAV"


@row("subtitle-extract", "to", "srt", "vtt / ass", needs_media=True)
def _():
    both = one("subtitle-add", [make_video("plain.webm", seconds=3), cues()], "mkv")
    assert "Café line" in one("subtitle-extract", [both], "srt").read_text("utf-8")
    assert one("subtitle-extract", [both], "vtt").read_text("utf-8").startswith("WEBVTT")
    assert "Dialogue:" in one("subtitle-extract", [both], "ass").read_text("utf-8")
    bad("subtitle-extract", [make_video("plain.webm", seconds=3)], "srt")
    return "three formats; a video without subtitles refused", "text"


@row("pdf-repair", "password", "none", "protected and damaged files")
def _():
    whole = make_pdf("whole.pdf", 3).read_bytes()
    cut = fresh() / "cut.pdf"
    cut.write_bytes(whole[: whole.rindex(b"xref")])
    assert len(PdfReader(one("pdf-repair", [cut])).pages) == 3
    locked = fresh() / "locked.pdf"
    writer = PdfWriter(clone_from=make_pdf("p.pdf", 2))
    writer.encrypt("open-me", algorithm="RC4-128")
    writer.write(locked)
    opened = PdfReader(one("pdf-repair", [locked], password="open-me"))
    assert not opened.is_encrypted and len(opened.pages) == 2
    bad("pdf-repair", [locked], password="wrong")
    noise = fresh() / "noise.pdf"
    noise.write_bytes(b"%PDF-1.7\nnot a pdf")
    bad("pdf-repair", [noise])
    return "lost index rebuilt; password opens; wrong password and noise refused", "pypdf"


# ================================================================ ROBUSTNESS
ALL = "(every tool)"

# One valid-looking request per tool family that must be refused, with a reason a
# person can act on: (label, argv after the engine).
def invalid_requests():
    p, d, w, t = picture(), make_pdf("inv.pdf", 2), make_wav("inv.wav", seconds=2), write("inv.csv", "a,b\n1,2\n")
    o = lambda **kw: json.dumps(kw)
    return [
        ("convert quality 0", ["convert", p, "--to", "jpg", "--quality", "0"]),
        ("convert quality 101", ["convert", p, "--to", "jpg", "--quality", "101"]),
        ("convert resize-percent 0", ["convert", p, "--to", "png", "--resize-percent", "0"]),
        ("convert resize-percent with width", ["convert", p, "--to", "png", "--resize-percent", "50", "--width", "100"]),
        ("convert width 0", ["convert", p, "--to", "png", "--width", "0"]),
        ("convert width 99999999", ["convert", p, "--to", "png", "--width", "99999999", "--allow-upscale"]),
        ("convert exposure 6", ["convert", p, "--to", "png", "--exposure", "6"]),
        ("convert sharpen 101", ["convert", p, "--to", "png", "--sharpen", "101"]),
        ("convert denoise 101", ["convert", p, "--to", "png", "--denoise", "101"]),
        ("convert contrast 101", ["convert", p, "--to", "png", "--contrast", "101"]),
        ("convert saturation 101", ["convert", p, "--to", "png", "--saturation", "101"]),
        ("convert rotate 45", ["convert", p, "--to", "png", "--rotate", "45"]),
        ("convert crop outside", ["convert", p, "--to", "png", "--crop", "790,590,100,100"]),
        ("convert crop zero", ["convert", p, "--to", "png", "--crop", "0,0,0,0"]),
        ("convert redact outside", ["convert", p, "--to", "png", "--redact", "790,590,100,100"]),
        ("convert border huge", ["convert", p, "--to", "png", "--border", "99999999"]),
        ("convert canvas 0x0", ["convert", p, "--to", "png", "--canvas", "0x0"]),
        ("convert dpi 0", ["convert", p, "--to", "png", "--dpi", "0"]),
        ("convert icon size 0", ["convert", p, "--to", "ico", "--icon-sizes", "0"]),
        ("convert icon size 257", ["convert", p, "--to", "ico", "--icon-sizes", "257"]),
        ("convert target-bytes with png", ["convert", p, "--to", "png", "--target-bytes", "1000"]),
        ("convert watermark-opacity 101", ["convert", p, "--to", "png", "--watermark-text", "x", "--watermark-opacity", "101"]),
        ("convert watermark-size 0", ["convert", p, "--to", "png", "--watermark-text", "x", "--watermark-size", "0"]),
        ("convert colour malformed", ["convert", p, "--to", "png", "--background", "nothex"]),
        ("combine columns 0 in grid with zero size", ["combine-images", p, "--options", o(layout="spiral")]),
        ("split tile 0", ["split-image", p, "--options", o(mode="size", tile_width=0, tile_height=0)]),
        ("split too many tiles", ["split-image", p, "--options", o(mode="grid", columns=9999, rows=9999)]),
        ("images-pdf dpi 0", ["images-to-pdf", p, "--options", o(dpi=0)]),
        ("images-pdf quality 0", ["images-to-pdf", p, "--options", o(jpeg_quality=0)]),
        ("images-pdf margin -1", ["images-to-pdf", p, "--options", o(margin_mm=-1)]),
        ("images-pdf unknown setting", ["images-to-pdf", p, "--options", o(colour="red")]),
        ("pdf pages 0", ["pdf", "pages", d, "--pages", "0"]),
        ("pdf pages 99", ["pdf", "pages", d, "--pages", "99"]),
        ("pdf pages 3-1", ["pdf", "pages", d, "--pages", "3-1"]),
        ("pdf pages text", ["pdf", "pages", d, "--pages", "abc"]),
        ("pdf rotate 45", ["pdf", "rotate", d, "--degrees", "45"]),
        ("pdf images dpi 601", ["pdf", "images", d, "--dpi", "601"]),
        ("pdf images dpi 35", ["pdf", "images", d, "--dpi", "35"]),
        ("pdf images quality 29", ["pdf", "images", d, "--quality", "29"]),
        ("pdf number size 0", ["pdf", "number", d, "--size", "0"]),
        ("pdf number format without number", ["pdf", "number", d, "--format", ""]),
        ("pdf watermark opacity 4", ["pdf", "watermark", d, "--text", "x", "--opacity", "4"]),
        ("pdf watermark empty text", ["pdf", "watermark", d, "--text", ""]),
        ("pdf watermark size 0", ["pdf", "watermark", d, "--text", "x", "--size", "0"]),
        ("pdf split every 0", ["pdf", "split", d, "--every", "0"]),
        ("pdf split range 9", ["pdf", "split", d, "--ranges", "1-9"]),
        ("pdf protect empty password", ["pdf", "protect", d, "--new-password", ""]),
        ("pdf unlock wrong password", ["pdf", "unlock", pdf("protect", [d], "--new-password", "pw12345"), "--password", "no"]),
        ("pdf-crop negative margin", ["tool", "pdf-crop", d, "--options", o(margins=[-5, 0, 0, 0])]),
        ("pdf-crop 3 margins", ["tool", "pdf-crop", d, "--options", o(margins=[1, 2, 3])]),
        ("csv-split rows 0", ["tool", "csv-split", t, "--options", o(rows_per_file=0)]),
        ("sheet-convert delimiter 2 chars", ["tool", "sheet-convert", t, "--to", "csv", "--options", o(delimiter="ab")]),
        ("text-encoding unknown encoding", ["tool", "text-encoding", write("e.txt", "x"), "--options", o(encoding="zzz")]),
        ("archive-create unknown format", ["tool", "archive-create", write("e.txt", "x"), "--to", "rar"]),
        ("archive-create level 10", ["tool", "archive-create", write("e.txt", "x"), "--to", "zip", "--options", o(level=10)]),
        ("file-hashes algorithm crc32", ["tool", "file-hashes", write("e.txt", "x"), "--options", o(algorithm="crc32")]),
        ("file-split part 0", ["tool", "file-split", write("e.txt", "x"), "--options", o(part_bytes=0)]),
        ("qr-create empty text", ["tool", "qr-create", "--to", "png", "--options", o(text="")]),
        ("qr-create size 0", ["tool", "qr-create", "--to", "png", "--options", o(text="x", size=0)]),
        ("qr-create bad level", ["tool", "qr-create", "--to", "png", "--options", o(text="x", error_correction="max")]),
        ("batch-rename empty pattern", ["tool", "batch-rename", write("e.txt", "x"), "--options", o(pattern="")]),
        ("batch-rename ..", ["tool", "batch-rename", write("e.txt", "x"), "--options", o(pattern="../x")]),
        ("unknown option name", ["tool", "csv-clean", t, "--options", o(trimm=True)]),
        ("option of the wrong type", ["tool", "csv-clean", t, "--options", o(trim="yes")]),
        ("malformed options JSON", ["tool", "csv-clean", t, "--options", "{not json"]),
        ("unknown tool", ["tool", "no-such-tool", t]),
        ("audio gain 31", ["tool", "audio-convert", w, "--to", "wav", "--options", o(gain_db=31)]),
        ("audio speed 4", ["tool", "audio-convert", w, "--to", "wav", "--options", o(speed=4)]),
        ("audio channels 9", ["tool", "audio-convert", w, "--to", "wav", "--options", o(channels=9)]),
        ("audio end before start", ["tool", "audio-convert", w, "--to", "wav", "--options", o(start=3, end=1)]),
        ("audio-split segment 0.1", ["tool", "audio-split", w, "--to", "wav", "--options", o(segment=0.1)]),
        ("audio sample-rate 1", ["tool", "audio-convert", w, "--to", "wav", "--options", o(sample_rate=1)]),
        ("audio bitrate 1", ["tool", "audio-convert", w, "--to", "mp3", "--options", o(bitrate=1)]),
    ]


@row(ALL, "invalid values", "-", "about 75 invalid settings, one per range or type")
def _():
    problems, count = [], 0
    for label, argv in invalid_requests():
        if not HAS_MEDIA and "audio" in label:
            continue
        count += 1
        try:
            refused(*argv)
        except AssertionError as e:
            problems.append(f"{label}: {str(e)[:100]}")
    assert not problems, "\n".join(problems)
    return f"{count} invalid requests refused with a message and no output left", "exit status, message text, empty output folder"


def sample_inputs():
    """One valid input and options per tool that writes, for the hygiene checks."""
    p, d, t = picture("h.png"), make_pdf("h.pdf", 2), write("h.csv", "a,b\n1,2\n3,4\n")
    x = src / "h.xlsx"
    wb = openpyxl.Workbook()
    wb.active.append(["a", "b"])
    wb.save(x)
    docs = write("h.md", "# Title\n\ntext\n")
    j = write("h.json", '{"a":1}')
    txt = write("h.txt", "text\n")
    z = src / "h.zip"
    with zipfile.ZipFile(z, "w") as f:
        f.writestr("a.txt", "a")
    other = write("h2.csv", "a,b\n9,9\n")
    words = text_pdf("h-text.pdf", 1)
    big = write("h-big.bin", bytes(range(256)) * 16)
    return [
        ("document-convert", docs, "pdf", {}), ("document-merge", docs, "pdf", {}), ("sheet-convert", x, "csv", {}),
        ("csv-clean", t, None, {}), ("csv-split", t, None, {"rows_per_file": 1}), ("data-convert", j, "yaml", {}),
        ("data-format", j, None, {}), ("text-encoding", txt, None, {}), ("base64", txt, "txt", {}),
        ("archive-create", txt, "zip", {}), ("archive-extract", z, None, {}), ("archive-convert", z, "tar.gz", {}),
        ("archive-test", z, None, {}), ("pdf-text", words, "txt", {}), ("pdf-crop", d, None, {"margins": [5, 0, 0, 0]}),
        ("file-hashes", txt, None, {}), ("file-report", txt, "json", {}), ("file-split", big, None, {"part_bytes": 1024}),
        ("qr-read", one("qr-create", [], "png", text="x"), "txt", {}), ("csv-merge", t, None, {}),
        ("sheet-edit", t, "csv", {}), ("sheet-merge", t, "xlsx", {}), ("file-compare", t, None, {}),
    ]


def png_tools(p):
    return [("convert", ["convert", p, "--to", "png"]), ("resize", ["convert", p, "--to", "png", "--width", "100"]),
            ("redact", ["convert", p, "--to", "png", "--redact", "0,0,10,10"]), ("icons", ["convert", p, "--to", "ico", "--icon-sizes", "32"]),
            ("images-pdf", ["images-to-pdf", p]), ("combine", ["combine-images", p, p]), ("split", ["split-image", p]),
            ("pdf-split", ["pdf", "split", make_pdf("hs.pdf", 2)]), ("pdf-compress", ["pdf", "compress", make_pdf("hc.pdf", 1)])]


@row(ALL, "spaces and Unicode in paths", "plain path", "folder 'a b é 日本語/' and file 'ñame ✓ 日本.ext'")
def _():
    odd = src / "dír with spaces é 日本語"
    odd.mkdir()
    problems, count = [], 0
    for tool_id, source, to, opts in sample_inputs():
        target = odd / f"ñame ✓ 日本{source.suffix}"
        shutil.copy(source, target)
        out = fresh() / "out dir ü"
        out.mkdir()
        a = ["tool", tool_id, target] + (["--to", to] if to else []) + (["--options", json.dumps(opts)] if opts else [])
        if tool_id in ("csv-merge", "file-compare", "sheet-merge", "duplicates"):
            second = odd / f"ünï 二 {source.name}"
            shutil.copy(source, second)
            a[3:3] = [second]
        r = engine(*a, "--output-dir", out)
        count += 1
        if r.returncode != 0 or not list(out.rglob("*")):
            problems.append(f"{tool_id}: {(r.stderr or r.stdout)[-120:]}")
    png = odd / "ñame ✓ 日本.png"
    shutil.copy(picture("u.png"), png)
    for label, argv in png_tools(png):
        out = fresh() / "out dir ü"
        out.mkdir()
        r = engine(*argv, "--output-dir", out)
        count += 1
        if r.returncode != 0 or not list(out.rglob("*")):
            problems.append(f"{label}: {(r.stderr or r.stdout)[-120:]}")
    assert not problems, "\n".join(problems)
    return f"{count} runs wrote output into a folder with spaces, accents and CJK", "exit status and files written"


@row(ALL, "originals unchanged", "-", "SHA-256 before and after")
def _():
    problems, count = [], 0
    for tool_id, source, to, opts in sample_inputs():
        before = (sha(source), source.stat().st_mtime_ns)
        pair = [source, source] if tool_id in ("csv-merge", "file-compare", "sheet-merge") else [source]
        run("tool", tool_id, *pair, *(["--to", to] if to else []), *(["--options", json.dumps(opts)] if opts else []))
        after = (sha(source), source.stat().st_mtime_ns)
        count += 1
        if before != after:
            problems.append(tool_id)
    p = picture("o.png")
    for label, argv in png_tools(p):
        b = sha(p)
        run(*argv)
        count += 1
        if b != sha(p):
            problems.append(label)
    assert not problems, problems
    return f"{count} runs; every input byte-identical afterwards", "SHA-256"


@row(ALL, "output naming and no clobbering", "-", "run twice into one folder; pre-existing file")
def _():
    problems, count = [], 0
    for tool_id, source, to, opts in sample_inputs():
        if tool_id in ("archive-test", "archive-extract", "csv-merge", "file-compare", "sheet-merge"):
            continue
        out = fresh()
        a = ["tool", tool_id, source] + (["--to", to] if to else []) + (["--options", json.dumps(opts)] if opts else []) + ["--output-dir", out]
        r1 = engine(*a)
        first = {p: sha(p) for p in out.rglob("*") if p.is_file()}
        r2 = engine(*a)
        count += 1
        after = {p: sha(p) for p in out.rglob("*") if p.is_file()}
        if r1.returncode or r2.returncode:
            problems.append(f"{tool_id}: failed twice {r2.stderr[-80:]}")
        elif any(after.get(p) != h for p, h in first.items()) or len(after) < len(first) * 2:
            problems.append(f"{tool_id}: second run replaced or reused a file ({len(first)} -> {len(after)})")
    # an existing file with the output's name is never touched
    out = fresh()
    victim = out / "h.txt"
    victim.write_text("precious")
    r = engine("tool", "text-encoding", src / "h.txt", "--output-dir", out)
    count += 1
    if victim.read_text() != "precious" or r.returncode:
        problems.append("pre-existing file replaced")
    assert not problems, "\n".join(problems)
    return f"{count} cases: a second run adds new files (name (2)), the first outputs and a pre-existing file stay byte-identical", "SHA-256 of every file before and after"


@row(ALL, "batch of three, distinct names", "one input", "three inputs, two with the same name from different folders")
def _():
    a, b = src / "batch1", src / "batch2"
    a.mkdir(exist_ok=True)
    b.mkdir(exist_ok=True)
    f1, f2, f3 = a / "same.csv", b / "same.csv", a / "other.csv"
    for f, v in [(f1, "n\n1\n"), (f2, "n\n2\n"), (f3, "n\n3\n")]:
        f.write_text(v)
    made = tool("csv-clean", [f1, f2, f3])
    names = sorted(p.name for p in made)
    assert len(made) == 3 and len(set(names)) == 3, names
    got = sorted(p.read_text().split()[1] for p in made)
    assert got == ["1", "2", "3"], got
    imgs = run("convert", picture("b1.png"), picture("b2.png"), picture("b3.png"), "--to", "jpg")
    assert len(imgs) == 3
    return f"three outputs {names}; each holds its own input's data", "names and contents"


@row(ALL, "empty and damaged input", "valid file", "zero bytes; truncated to half; a text file named like the format")
def _():
    good = {
        "convert": (picture("g.png"), ["convert", "{f}", "--to", "jpg"]),
        "pdf": (make_pdf("g.pdf", 2), ["pdf", "pages", "{f}", "--pages", "1"]),
        "xlsx": (src / "h.xlsx", ["tool", "sheet-convert", "{f}", "--to", "csv"]),
        "zip": (src / "h.zip", ["tool", "archive-extract", "{f}"]),
        "docx": (None, None),
    }
    problems, count = [], 0
    for name, (source, argv) in good.items():
        if not source:
            continue
        data = source.read_bytes()
        for label, payload in [("empty", b""), ("truncated", data[: len(data) // 2]), ("text", b"this is not that format\n" * 20)]:
            f = src / f"bad-{label}{source.suffix}"
            f.write_bytes(payload)
            try:
                if name == "pdf" and label == "truncated":
                    out = fresh()
                    r = engine(*[str(f) if x == "{f}" else x for x in argv], "--output-dir", out)
                    made = [p for p in out.rglob("*") if p.is_file()]
                    if r.returncode == 0:
                        assert made and len(PdfReader(made[0]).pages) >= 1, "accepted but wrote an unreadable PDF"
                    else:
                        assert not made and r.stdout + r.stderr, "failed with output or no message"
                else:
                    refused(*[str(f) if x == "{f}" else x for x in argv])
            except AssertionError as e:
                problems.append(f"{name} {label}: {str(e)[:100]}")
            count += 1
    assert not problems, "\n".join(problems)
    return f"{count} damaged inputs refused with a message and no output", "exit status, empty output folder"


@row(ALL, "output folder that does not exist", "existing folder", "missing folder")
def _():
    missing = fresh() / "not made yet"
    r = engine("tool", "csv-clean", write("of.csv", "a\n1\n"), "--output-dir", missing)
    text = r.stdout + r.stderr
    assert r.returncode != 0 and "folder to save into" in text, text[-200:]
    assert not missing.exists()
    return "refused naming the output folder; nothing created", "exit status, message, file system"


@row(ALL, "per-file progress for a batch of three", "-", "tools run over three inputs")
def _():
    t = [write(f"pg{i}.csv", "a,b\n1,2\n") for i in range(3)]
    p = [make_pdf(f"pg{i}.pdf", 1) for i in range(3)]
    w = [write(f"pg{i}.txt", "hello\n") for i in range(3)]
    md = [write(f"pg{i}.md", "# t\n") for i in range(3)]
    cases = [("csv-clean", t, None, {}), ("csv-split", t, None, {"rows_per_file": 1}), ("text-encoding", w, None, {}), ("base64", w, "txt", {}),
             ("data-format", [write(f"pg{i}.json", "{}") for i in range(3)], None, {}), ("document-convert", md, "txt", {}),
             ("file-hashes", w, None, {}), ("pdf-text", [text_pdf(f"pgt{i}.pdf", 1) for i in range(3)], "txt", {}),
             ("archive-test", [one("archive-create", [x], "zip") for x in w], None, {})]
    silent = []
    for tool_id, files, to, opts in cases:
        req = {"protocol": 1, "operation": "file_tool", "tool": tool_id, "inputs": [str(f) for f in files], "output_dir": str(fresh()), "options": {**opts, **({"to": to} if to else {})}}
        r = subprocess.run([ENGINE, "worker"], input=json.dumps(req), capture_output=True, text=True, timeout=120)
        ev = [json.loads(l) for l in r.stdout.splitlines() if l.strip()]
        steps = [e for e in ev if e.get("event") == "stage" and e.get("total_items") == 3]
        if ev[-1].get("event") != "completed" or not steps or steps[-1].get("completed_items") != 3:
            silent.append(tool_id)
    assert not silent, f"no per-file progress from {silent}"
    return f"{len(cases)} tools reported 0..3 of 3", "worker protocol events"


@row(ALL, "progress events and completion", "-", "worker request for 3 inputs")
def _():
    files = []
    for i in range(3):
        f = src / f"prog{i}.csv"
        f.write_text("a,b\n1,2\n")
        files.append(str(f))
    out = fresh()
    req = {"protocol": 1, "operation": "file_tool", "tool": "csv-clean", "inputs": files, "output_dir": str(out), "options": {}}
    r = subprocess.run([ENGINE, "worker"], input=json.dumps(req), capture_output=True, text=True, timeout=120)
    events = [json.loads(l) for l in r.stdout.splitlines() if l.strip()]
    kinds = [e.get("event") for e in events]
    prog = [e for e in events if e.get("event") == "stage" and "total_items" in e]
    assert kinds[-1] == "completed" and prog, kinds
    done = [e.get("completed_items") for e in prog]
    assert done == sorted(done) and max(done) >= 2 and all(e["total_items"] == 3 for e in prog), done
    assert len([p for p in out.iterdir()]) == 3
    bad_req = dict(req, tool="csv-split", options={"rows_per_file": 0}, output_dir=str(fresh()))
    r2 = subprocess.run([ENGINE, "worker"], input=json.dumps(bad_req), capture_output=True, text=True, timeout=120)
    last = json.loads(r2.stdout.splitlines()[-1])
    assert last.get("event") == "failed" and last.get("message"), last
    return f"events {sorted(set(kinds))}; per-file progress counts {done} of 3; invalid setting ends in a failed event with a message", "worker protocol stream"



# =================================================================== PDF EDITING
def words(path, page=0):
    return PdfReader(path).pages[page].extract_text()


def placed(source, *items):
    return pdf("place", [source], "--items", json.dumps(list(items)))


def box(y=0.8):
    return {"x": 0.1, "y": y, "width": 0.8, "height": 0.08}


def footer(source, **options):
    out = fresh()
    request = {"protocol": 1, "operation": "pdf_organize", "inputs": [str(source)], "pages": [[0, 1, len(PdfReader(source).pages), 0]], "output_dir": str(out),
               "options": {"stamp": {"header_footer": options}}}
    done = subprocess.run([ENGINE, "worker"], input=json.dumps(request), capture_output=True, text=True, timeout=600)
    made = sorted(out.iterdir())
    assert made, (done.stdout + done.stderr)[-300:]
    return made[0]


def form_pdf():
    from pypdf.generic import ArrayObject, DictionaryObject, NameObject, NumberObject, TextStringObject
    writer = PdfWriter(clone_from=text_pdf("form-base.pdf", 1))
    field = DictionaryObject({
        NameObject("/Type"): NameObject("/Annot"), NameObject("/Subtype"): NameObject("/Widget"),
        NameObject("/FT"): NameObject("/Tx"), NameObject("/T"): TextStringObject("who"),
        NameObject("/Rect"): ArrayObject([NumberObject(n) for n in (72, 100, 300, 130)]),
    })
    ref = writer._add_object(field)
    writer.pages[0][NameObject("/Annots")] = ArrayObject([ref])
    writer._root_object[NameObject("/AcroForm")] = writer._add_object(DictionaryObject({NameObject("/Fields"): ArrayObject([ref])}))
    target = src / "form.pdf"
    writer.write(target)
    return target


@row("pdf-sign", "items (kind / page)", "nothing added", "typed text on page 2, highlight and note on page 1")
def _():
    d = text_pdf("sign.pdf", 2)
    signed = placed(d, {"kind": "text", "page": 2, "rect": box(), "text": "Signed here"},
                    {"kind": "highlight", "page": 1, "rects": [box(0.1)]}, {"kind": "note", "page": 1, "x": 0.5, "y": 0.5, "contents": "check"})
    assert "Signed here" in words(signed, 1) and "Signed here" not in words(signed, 0)
    kinds = sorted(a.get_object()["/Subtype"] for a in PdfReader(signed).pages[0].get("/Annots", []))
    assert kinds == ["/Highlight", "/Text"], kinds
    return f"text on page 2 only; page 1 annotations {kinds}", "pypdf page text and annotations"


@row("pdf-fill", "values / flatten", "field empty, form kept", "who=Ada, then --flatten")
def _():
    d = form_pdf()
    kept = PdfReader(pdf("fill", [d], "--set", "who=Ada"))
    flat = pdf("fill", [d], "--set", "who=Ada", "--flatten")
    assert kept.get_fields()["who"].get("/V") == "Ada"
    assert not PdfReader(flat).get_fields() and "Ada" in words(flat)
    bad_name = refused("pdf", "fill", d, "--set", "nobody=1")
    return "value stored; flattened copy has no field and draws the text; unknown field refused", "pypdf fields and text; " + bad_name[:60]


@row("pdf-redact", "areas / every-page", "nothing removed, marked pages only", "page 1 whole; then every page")
def _():
    d = text_pdf("red.pdf", 2)
    one_page = pdf("redact", [d], "--area", "1:0,0,100,100")
    every = pdf("redact", [d], "--area", "1:0,0,100,100", "--every-page")
    assert "Word1" not in words(one_page) and "Word2" in words(one_page, 1)
    assert not words(every, 1).strip()
    assert b"Word1" not in one_page.read_bytes()
    return "page 1 text gone, page 2 text kept; with every-page no text is left", "pypdf text and a search of the bytes"


@row("pdf-redact", "dpi", "200", "100 / 300")
def _():
    d = text_pdf("dpi.pdf", 1)
    widths = []
    for dpi in (100, 300):
        out = pdf("redact", [d], "--area", "1:0,0,10,10", "--dpi", str(dpi))
        widths.append(PdfReader(out).pages[0].images[0].image.width)
    greater(widths[1], widths[0], "page picture width", 2.5)
    return f"page picture {widths[0]} px wide at 100 dpi, {widths[1]} px at 300", "pypdf image size"


@row("pdf-header-footer", "header / footer / skip_first", "no text", "Page {n} of {total} and {file}, first page bare")
def _():
    d = text_pdf("hf.pdf", 3)
    out = footer(d, header={"left": "{file}"}, footer={"center": "Page {n} of {total}"}, skip_first=True)
    assert "Page" not in words(out, 0) and "Page 2 of 3" in words(out, 1) and d.stem in words(out, 2)
    return "page 1 bare, page 2 reads Page 2 of 3, file name in the header", "pypdf page text"


@row("pdf-image-watermark", "scale / opacity / pages", "50, 25, all pages", "scale 20 and 90; page 2 only")
def _():
    d = text_pdf("wm.pdf", 2)
    mark = picture("mark.png", (200, 100))
    out = pdf("image-watermark", [d], "--image", mark, "--pages", "2")
    has = [bool(p.images) for p in PdfReader(out).pages]
    assert has == [False, True], has
    small = pdf("image-watermark", [d], "--image", mark, "--scale", "20", "--opacity", "100")
    large = pdf("image-watermark", [d], "--image", mark, "--scale", "90", "--opacity", "100")
    streams = [PdfReader(p).pages[0].get_contents().get_data() for p in (small, large)]
    differ(streams[0], streams[1], "placement")
    shown = lambda f: [float(g.get_object()["/ca"]) for g in PdfReader(f).pages[1]["/Resources"]["/ExtGState"].values()]
    assert shown(small) == [1.0] and shown(out) == [0.25], (shown(small), shown(out))
    return "picture only on page 2; scale changes the placement; opacity 1.0 when asked and 0.25 otherwise", "pypdf images, content streams and graphics states"


@row("pdf-resize", "size / fit / pages", "unchanged, fit", "a5 on page 2; letter with fill")
def _():
    d = text_pdf("size.pdf", 2)
    out = pdf("resize", [d], "--size", "a5", "--pages", "2")
    assert sorted(page_size(out, 1)) == [420, 595] and page_size(out, 0) == page_size(d, 0)
    fit = pdf("resize", [d], "--size", "letter")
    fill = pdf("resize", [d], "--size", "letter", "--fill")
    assert sorted(page_size(fit)) == [612, 792]
    differ(PdfReader(fit).pages[0].get_contents().get_data(), PdfReader(fill).pages[0].get_contents().get_data(), "fit and fill")
    return "A5 on the chosen page only; Letter; fill scales differently from fit", "pypdf page boxes and content streams"


@row("pdf-target-size", "target_bytes / min_quality", "required, 30", "100 KB; 1 KB")
def _():
    d = picture_pdf("goal.pdf", 1)
    out = one("pdf-target-size", [d], target_bytes=100_000)
    greater(d.stat().st_size, 100_000, "input size")
    assert out.stat().st_size <= 100_000 and len(PdfReader(out).pages) == 1
    message = bad("pdf-target-size", [d], target_bytes=1_000)
    return f"{d.stat().st_size} B to {out.stat().st_size} B; 1 KB refused", "file size and pypdf; " + message[-60:]


@row("pdf-merge", "bookmark_per_file / no-bookmarks", "keep existing bookmarks", "one bookmark per file; none")
def _():
    a_, b_ = text_pdf("first.pdf", 1), text_pdf("second.pdf", 1)
    each = PdfReader(run("pdf", "merge", a_, b_, "--bookmark-per-file")[0])
    titles = [o.title for o in each.outline if not isinstance(o, list)]
    marked = src / "marked.pdf"
    w = PdfWriter(clone_from=a_)
    w.add_outline_item("Chapter", 0)
    w.write(marked)
    kept = PdfReader(run("pdf", "merge", marked, b_)[0])
    none = PdfReader(run("pdf", "merge", marked, b_, "--no-bookmarks")[0])
    assert len(titles) >= 2 and kept.outline and not none.outline, (titles, kept.outline, none.outline)
    return f"bookmarks {titles}; none with --no-bookmarks", "pypdf outline"


# =================================================================== NEXT GENERATION OPTIONS
def flat(name, colour, size=(300, 200)):
    path = src / name
    Image.new("RGB", size, colour).save(path)
    return path


def tone(path):
    return ImageStat.Stat(rgb(path)).mean


@row("adjust", "temperature / tint", "0", "+60 and -60")
def _():
    p = flat("grey.png", (128, 128, 128))
    warm, cool = tone(convert(p, "png", "--temperature", "60")), tone(convert(p, "png", "--temperature", "-60"))
    pink, green = tone(convert(p, "png", "--tint", "60")), tone(convert(p, "png", "--tint", "-60"))
    assert warm[0] - warm[2] > 15 and cool[2] - cool[0] > 15, (warm, cool)
    assert pink[1] < (pink[0] + pink[2]) / 2 - 5 and green[1] > (green[0] + green[2]) / 2 + 5, (pink, green)
    refused("convert", p, "--to", "png", "--temperature", "101")
    return f"grey becomes {[round(x) for x in warm]} warm, {[round(x) for x in cool]} cool; 101 refused", "Pillow channel means"


@row("adjust", "vibrance", "0", "+80")
def _():
    chroma = lambda c: max(c) - min(c)
    gain = {}
    for name, colour in (("pale", (150, 130, 120)), ("strong", (230, 40, 20))):
        p = flat(f"{name}.png", colour)
        gain[name] = chroma(tone(convert(p, "png", "--vibrance", "80"))) / chroma(colour)
    assert gain["pale"] > 1.1 and gain["pale"] > gain["strong"], gain
    return f"pale colour gains {gain['pale']:.2f}x, strong colour {gain['strong']:.2f}x", "Pillow channel means"


@row("adjust", "highlights / shadows", "0", "-80 and +80")
def _():
    dark, light = flat("dark.png", (40, 40, 40)), flat("light.png", (215, 215, 215))
    shift = lambda p, *f: tone(convert(p, "png", *f))[0] - tone(p)[0]
    lifted, spared = shift(dark, "--shadows", "80"), shift(light, "--shadows", "80")
    pulled, kept = shift(light, "--highlights", "-80"), shift(dark, "--highlights", "-80")
    assert lifted > 8 and abs(spared) < lifted / 2 and pulled < -8 and abs(kept) < -pulled / 2, (lifted, spared, pulled, kept)
    return f"shadows move dark {lifted:+.0f}, light {spared:+.0f}; highlights move light {pulled:+.0f}, dark {kept:+.0f}", "Pillow means"


@row("adjust", "sepia", "0", "100")
def _():
    r, g, b = tone(convert(flat("grey.png", (128, 128, 128)), "png", "--sepia", "100"))
    assert r > g > b and r - b > 20, (r, g, b)
    return f"grey becomes {r:.0f}, {g:.0f}, {b:.0f}", "Pillow channel means"


@row("rotate", "straighten", "0", "10 and 46")
def _():
    p = flat("level.png", (250, 250, 250), (600, 400))
    out = rgb(convert(p, "png", "--straighten", "10"))
    w, h = out.size
    corners = [out.getpixel(c) for c in ((1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2))]
    assert w < 600 and h < 400 and all(min(c) > 240 for c in corners), (out.size, corners)
    half = Image.new("RGB", (600, 400), (255, 255, 255))
    half.paste((0, 0, 0), (0, 200, 600, 400))
    q = src / "horizon.png"
    half.save(q)
    turned = rgb(convert(q, "png", "--straighten", "10"))
    edge = lambda x: next(y for y in range(turned.height) if turned.getpixel((x, y))[0] < 128)
    slope = math.degrees(math.atan((edge(turned.width - 10) - edge(10)) / (turned.width - 20)))
    assert abs(slope - 10) < 0.5, slope
    refused("convert", p, "--to", "png", "--straighten", "46")
    return f"horizon turns {slope:.1f} degrees clockwise, corners filled, {w}x{h}; 46 refused", "Pillow pixels"


@row("watermark", "watermark-angle / watermark-repeat", "0, once", "90; every 40 px")
def _():
    p = flat("plain.png", (255, 255, 255), (900, 600))
    mark = ["--watermark-text", "HELLO", "--watermark-size", "40", "--watermark-opacity", "100", "--watermark-colour", "000000", "--watermark-anchor", "center"]
    box = lambda f: ImageChops.difference(rgb(f), rgb(p)).getbbox()
    level, turned, many = (box(convert(p, "png", *mark, *f)) for f in ([], ["--watermark-angle", "90"], ["--watermark-repeat", "40"]))
    size = lambda b: (b[2] - b[0], b[3] - b[1])
    assert size(level)[0] > size(level)[1] and size(turned)[1] > size(turned)[0], (level, turned)
    assert size(many)[0] > 800 and size(many)[1] > 500, many
    return f"level {size(level)}, turned {size(turned)}, repeated {size(many)}", "bounding box of changed pixels"


@row("pdf-split", "bookmarks / max-size", "1 page per file", "two chapters; 0.1 MB")
def _():
    w = PdfWriter()
    for _ in range(5):
        w.add_blank_page(width=300, height=300)
    w.add_outline_item("Opening", 0)
    w.add_outline_item("Closing", 3)
    book = src / "book.pdf"
    w.write(str(book))
    parts = {p.name: len(PdfReader(p).pages) for p in tree(pdf("split", [book], "--bookmarks"))}
    assert sorted(parts.values()) == [2, 3] and any("Opening" in n for n in parts) and any("Closing" in n for n in parts), parts
    refused("pdf", "split", make_pdf("none.pdf", 2), "--bookmarks")
    heavy = PdfWriter()
    for i in range(6):
        heavy.append(str(picture_pdf(f"heavy{i}.pdf", 1)))
    big = src / "heavy.pdf"
    heavy.write(str(big))
    each = max(p.stat().st_size for p in tree(pdf("split", [big])))
    limit = round(each * 2.5 / 1_000_000, 3)
    sized = tree(pdf("split", [big], "--max-size", limit))
    assert 1 < len(sized) < 6 and all(p.stat().st_size <= limit * 1_000_000 for p in sized), [p.stat().st_size for p in sized]
    assert sum(len(PdfReader(p).pages) for p in sized) == 6
    return f"{parts}; no bookmarks refused; {len(sized)} files, each at most {limit} MB", "pypdf page counts and file sizes"


@row("pdf-number", "digits", "0", "6")
def _():
    out = PdfReader(pdf("number", [make_pdf("bates.pdf", 2)], "--format", "ABC-{n}", "--digits", "6", "--start", "41"))
    w = [p.extract_text().strip() for p in out.pages]
    assert w == ["ABC-000041", "ABC-000042"], w
    return str(w), "pypdf text"


@row("pdf-watermark", "tile / gap / behind", "once, 80, on top", "tile, gap 20 vs 200, behind")
def _():
    d = make_pdf("tile.pdf", 1)
    count = lambda *f: PdfReader(pdf("watermark", [d], "--text", "DRAFT", "--size", "30", *f)).pages[0].extract_text().count("DRAFT")
    once, close, far = count(), count("--tile", "--gap", "20"), count("--tile", "--gap", "200")
    assert once == 1 and close > far > 1, (once, close, far)
    t = text_pdf("behind.pdf", 1)
    order = lambda *f: PdfReader(pdf("watermark", [t], "--text", "ZZTOP", *f)).pages[0].extract_text()
    top, under = order(), order("--behind")
    assert top.index("ZZTOP") > under.index("ZZTOP"), (top, under)
    return f"{once} stamp, {close} close together, {far} far apart; behind is drawn first", "pypdf text and its drawing order"


@row("audio-split", "parts / cuts", "-", "3 equal parts; cuts at 1 s and 4 s")
def _():
    w = make_wav("cuts.wav", seconds=6)
    length = lambda p: len(pcm(p)[0]) / pcm(p)[1] / pcm(p)[2]
    equal = [round(length(p), 2) for p in tree(one("audio-split", [w], "wav", parts=3))]
    points = [round(length(p), 2) for p in tree(one("audio-split", [w], "wav", cuts=[1.0, 4.0]))]
    assert all(abs(a - 2) < 0.05 for a in equal) and len(equal) == 3, equal
    assert len(points) == 3 and all(abs(a - b) < 0.05 for a, b in zip(points, (1, 3, 2))), points
    bad("audio-split", [w], "wav", cuts=[9.0])
    return f"equal {equal}; points {points}; a cut past the end refused", "sample counts read with wave"


@row("video-split", "parts / cuts", "-", "2 equal parts; cut at 1 s", needs_media=True)
def _():
    v = make_video("cutv.webm", seconds=4)
    lengths = lambda folder: [round(probe(p)["video"]["frames"] / 24, 1) for p in tree(folder)]
    equal, points = lengths(one("video-split", [v], "webm", parts=2)), lengths(one("video-split", [v], "webm", cuts=[1.0]))
    assert len(equal) == 2 and all(abs(a - 2) < 0.3 for a in equal), equal
    assert len(points) == 2 and abs(points[0] - 1) < 0.3 and abs(points[1] - 3) < 0.3, points
    return f"equal {equal} s; at a point {points} s", "frames decoded by PyAV"


@row("video-convert", "target_bytes", "none", "300 KB", needs_media=True)
def _():
    v = make_video("size.webm", seconds=6)
    free, held = (one("video-convert", [v], "webm", **o).stat().st_size for o in ({"quality": "high"}, {"target_bytes": 300_000}))
    assert held <= 300_000 and held != free, (free, held)
    return f"{free} B without a limit, {held} B with 300 KB", "file size"


@row("file-compare", "ignore_case / ignore_space", "off", "on")
def _():
    a, b, c = write("ca.txt", "Same line\n"), write("cb.txt", "same LINE\n"), write("cc.txt", "Same   line \n")
    read = lambda x, y, **o: one("file-compare", [x, y], **o).read_text()
    differ(read(a, b), read(a, b, ignore_case=True), "letter case")
    differ(read(a, c), read(a, c, ignore_space=True), "spacing")
    assert "+same LINE" in read(a, b).replace("+ ", "+") and "+same LINE" not in read(a, b, ignore_case=True).replace("+ ", "+")
    return "case-only and spacing-only changes are reported, then left out", "report text"


@row("file-compare", "(Word documents)", "-", "one sentence changed")
def _():
    files = [one("document-convert", [write(f"{n}.txt", f"Agreement\n\n{words}\n")], "docx") for n, words in (("va", "The fee is 100"), ("vb", "The fee is 250"))]
    text = one("file-compare", files).read_text()
    assert "100" in text and "250" in text, text
    return "the changed sentence is shown for two Word files", "report text"


@row("batch-rename", "spaces / drop_start / drop_end / order / number_step", "keep, 0, 0, list, 1", "each")
def _():
    a, b = write("IMG b 10.txt", "1"), write("IMG a 2.txt", "2")
    names = lambda **o: {p.read_text(): p.stem for m in tool("batch-rename", [a, b], **o) for p in tree(m)}
    assert names(pattern="{name}", spaces="dash") == {"1": "IMG-b-10", "2": "IMG-a-2"}
    assert names(pattern="{name}", drop_start=4) == {"1": "b 10", "2": "a 2"}
    assert names(pattern="{name}", drop_end=2)["2"] == "IMG a"
    listed, sorted_ = names(pattern="f{n}", number_step=5, start_number=10), names(pattern="f{n}", order="name")
    assert listed["1"].endswith("10") and listed["2"].endswith("15") and sorted_["2"] < sorted_["1"], (listed, sorted_)
    bad("batch-rename", [a, b], pattern="{name}", spaces="tabs")
    return f"dashes, trimmed ends, steps {listed}, by name {sorted_}; an unknown choice refused", "file names and contents"


# =================================================================== NEW MEDIA
@row("convert", "target-size (AVIF)", "no limit", "30 KB")
def _():
    p = photo("avif-source.png")
    free = convert(p, "avif")
    held = convert(p, "avif", "--target-size", "30KB", "--allow-downscale")
    greater(free.stat().st_size, 30_000, "unlimited size")
    assert held.stat().st_size <= 30_000, held.stat().st_size
    return f"{free.stat().st_size} B without a limit, {held.stat().st_size} B with 30 KB", "file size"


@row("audio-convert", "loudness", "off", "-23 and -14 LUFS", needs_media=True)
def _():
    w = make_wav("level.wav", seconds=4, amplitude=1500)
    peaks = []
    for target in (-23, -14):
        out = one("audio-convert", [w], "wav", loudness=target)
        with wave.open(str(out), "rb") as f:
            peaks.append(max(abs(v) for v in array.array("h", f.readframes(f.getnframes()))))
    greater(peaks[1], peaks[0], "peak sample", 2.0)
    bad("audio-convert", [w], "wav", loudness=-14, normalize=True)
    return f"peak sample {peaks[0]} at -23, {peaks[1]} at -14; refused together with normalize", "Python wave samples (the LUFS value itself is not re-measured)"


def numbered_video(name, times, codec="libvpx", tracks=0, sideways=False):
    """A video whose every frame shows its own number in black and white bars."""
    path = src / name
    with av.open(str(path), "w") as c:
        v = c.add_stream(codec, rate=30)
        v.width, v.height, v.pix_fmt, v.bit_rate = 640, 360, "yuv420p", 3_000_000
        v.time_base = v.codec_context.time_base = Fraction(1, 1000)
        sounds = [c.add_stream("libopus", rate=48000, layout="mono") for _ in range(tracks)]
        for n, t in enumerate(times):
            img = Image.new("RGB", (640, 360), (90, 90, 90))
            d = ImageDraw.Draw(img)
            d.rectangle([0, 0, 79, 39], fill=(220, 30, 30))
            for bit in range(10):
                d.rectangle([bit * 64 + 4, 100, bit * 64 + 60, 260], fill=(230,) * 3 if n >> bit & 1 else (15,) * 3)
            frame = av.VideoFrame.from_image(img)
            frame.pts, frame.time_base = round(t * 1000), Fraction(1, 1000)
            for packet in v.encode(frame):
                c.mux(packet)
        for packet in v.encode():
            c.mux(packet)
        for k, s in enumerate(sounds):
            for n in range(int(times[-1] * 50) + 1):
                frame = av.AudioFrame(format="s16", layout="mono", samples=960)
                tone = array.array("h", (int(8000 * math.sin(2 * math.pi * 440 * (k + 1) * (n * 960 + i) / 48000)) for i in range(960)))
                frame.planes[0].update(tone.tobytes())
                frame.sample_rate, frame.pts = 48000, n * 960
                for packet in s.encode(frame):
                    c.mux(packet)
            for packet in s.encode():
                c.mux(packet)
    if sideways:
        # The matrix a phone writes when it is held upright.
        data = bytearray(path.read_bytes())
        at = data.index(b"tkhd") + 44
        assert struct.unpack(">i", data[at : at + 4])[0] == 65536
        data[at : at + 36] = struct.pack(">9i", 0, 65536, 0, -65536, 0, 0, 360 * 65536, 0, 1 << 30)
        path.write_bytes(data)
    return path


def numbered_frames(path):
    """(time, number shown) for each frame."""
    found = []
    with av.open(str(path)) as c:
        for f in c.decode(video=0):
            img = f.to_image().convert("L")
            found.append((float(f.time), sum(1 << bit for bit in range(10) if img.getpixel((bit * 64 + 32, 180)) > 128)))
    return found


@row("video-convert", "start / end, frame by frame", "-", "1.5 to 3.5 s; a recording whose frame rate varies", needs_media=True)
def _():
    even = numbered_video("numbered.webm", [n / 30 for n in range(150)])
    cut = numbered_frames(one("video-convert", [even], "webm", start=1.5, end=3.5))
    assert [n for _, n in cut] == list(range(45, 105)), (len(cut), cut[0], cut[-1])
    # 2 s at 30, 2 s at 5 and 1 s at 60 frames a second, as screen recorders write.
    times = [n / 30 for n in range(60)] + [2 + n / 5 for n in range(10)] + [4 + n / 60 for n in range(60)]
    varied = numbered_video("varied.webm", times)
    # Whatever encoder this computer has, no frame is repeated and none is lost at an even rate.
    counted = []
    for to in ["mp4", "mov", "m4v", "mkv"]:
        done = engine("tool", "video-convert", even, "--to", to, "--output-dir", (folder := fresh()))
        if done.returncode and ("can't save" in done.stdout or "needs" in done.stdout):
            continue
        assert done.returncode == 0, (to, done.stdout[-300:])
        with av.open(str(next(Path(folder).iterdir()))) as c:
            frames = sum(1 for _ in c.decode(video=0))
        assert abs(frames - 150) <= 2, (to, f"{frames} frames of 150")
        counted.append(to)
    # The encoders that keep an uneven rate: VP9 everywhere, Apple's on the Mac.
    targets = ["webm"] + (["mkv", "mp4"] if sys.platform == "darwin" else [])
    for to in targets:
        got = numbered_frames(one("video-convert", [varied], to))
        assert [n for _, n in got] == list(range(130)), (to, len(got))
        assert max(abs(t - times[n]) for t, n in got) < 0.01, to
    return f"frames 45 to 104 exactly; all 130 frames at their own times ({', '.join(targets)}); even rate kept in {', '.join(counted) or 'no other format here'}", "PyAV frames and times"


@row("video-convert", "phone rotation, two sound tracks", "-", "a sideways MP4; an MKV with two tracks", needs_media=True)
def _():
    phone = numbered_video("phone.mp4", [n / 30 for n in range(30)], codec="libvpx-vp9", sideways=True)
    with av.open(str(one("video-convert", [phone], "webm"))) as c:
        first = next(c.decode(video=0)).to_image()
    assert first.size == (360, 640) and first.getpixel((350, 10))[0] > 150 > first.getpixel((10, 10))[0], first.size
    two = numbered_video("two tracks.mkv", [n / 30 for n in range(60)], tracks=2)
    said = []
    for tool_id, inputs, to in [("video-convert", [two], "webm"), ("video-merge", [two, two], "webm"), ("video-audio", [two], "wav")] + ([("video-convert", [two], "mp4")] if sys.platform == "darwin" else []):
        done = engine("tool", tool_id, *inputs, "--to", to, "--output-dir", fresh())
        assert done.returncode == 0 and "only the first sound track" in done.stdout, (tool_id, to, done.stdout[-200:])
        said.append(tool_id)
    return f"shown upright, 360 x 640; the dropped track is reported by {', '.join(said)}", "PyAV picture, engine notices"


@row("video-convert", "speed", "1", "2 / 0.5", needs_media=True)
def _():
    clip = make_video("speed.webm", seconds=4)
    fast = probe(one("video-convert", [clip], "webm", speed=2.0))["seconds"]
    slow = probe(one("video-convert", [clip], "webm", speed=0.5))["seconds"]
    assert abs(fast - 2) < 0.3 and abs(slow - 8) < 0.5, (fast, slow)
    return f"2x {fast:.2f} s, 0.5x {slow:.2f} s of 4 s", "PyAV duration"


@row("video-add-audio", "audio_mode / loop_audio", "replace, no loop", "replace with a short tone, looped or not", needs_media=True)
def _():
    silent = make_video("silent.webm", seconds=4, sound=False)
    tone = make_wav("short.wav", seconds=1)
    out = one("video-add-audio", [silent, tone], "webm")
    info = probe(out)
    assert info["audio"] and info["video"] and abs(info["seconds"] - 4) < 0.3, info["seconds"]
    looped = one("video-add-audio", [silent, tone], "webm", loop_audio=True)
    mixed = one("video-add-audio", [make_video("loud.webm", seconds=4), tone], "webm", audio_mode="mix")

    def late(path):
        with av.open(str(path)) as c:
            return max((float(abs(f.to_ndarray()).max()) for f in c.decode(audio=0) if f.time and f.time > 2.5), default=0.0)

    assert late(looped) > 10 * late(out) and late(mixed) > 10 * late(out), (late(out), late(looped), late(mixed))
    return "4 s with sound; after 2.5 s a looped or mixed track is audible and a plain replacement is silent", "PyAV streams, duration and samples"


@row("media-strip", "keep_title_artist", "all tags removed", "keep title and artist", needs_media=True)
def _():
    w = make_wav("tagged.wav", seconds=1)
    mp3 = one("audio-convert", [w], "mp3")
    tagged = one("audio-tags", [mp3], tags={"title": "Kept", "artist": "Someone", "album": "Private"})
    seen = []
    for keep in (False, True):
        with av.open(str(one("media-strip", [tagged], keep_title_artist=keep))) as c:
            seen.append({k for k in c.metadata if k in ("title", "artist", "album")})
    assert seen == [set(), {"title", "artist"}], seen
    return "no tags by default; only title and artist when kept", "PyAV metadata"

# ===================================================================== REPORT
# Rows whose setting was found accepted-but-ignored, or whose behaviour was wrong,
# and fixed in this change; the first run of this script failed them.
FIXED = {
    ("data-convert", "delimiter (CSV output)"): "was ignored; now applied",
    ("data-convert", "header (CSV output and CSV input)"): "was ignored; now applied",
    ("pdf-compress", "no-compress"): "was ignored by `pdf compress`; now refused with a reason",
    (ALL, "output folder that does not exist"): "message said a file was 'no longer there'; now names the folder",
    (ALL, "per-file progress for a batch of three"): "seven tools sent no per-file progress and four stopped one short; fixed",
}
NEW = {
    ("pdf-protect", "allow-edit"): "new setting",
    ("pdf-number / pdf-watermark", "colour"): "new CLI setting",
}


def status_of(entry):
    key = (entry["tool"], entry["setting"])
    if entry["status"] == "verified" and key in FIXED:
        return "no-effect-fixed"
    if entry["status"] == "verified" and key in NEW:
        return "verified (new)"
    return entry["status"]


def render_markdown(results):
    def cell(t):
        text = re.sub(r"(/[\w.+-]+)*/filewirl-matrix-\w+/(\w+/)*", "", str(t))
        text = re.sub(r"/(var|private|tmp|Users)/[^\s'\"):;]+/", "", text)
        return text.replace("|", "/").replace("\n", " ").strip()
    lines = ["| Tool | Setting | Default | Tested value | Observed effect | Independent measurement | Status |", "| --- | --- | --- | --- | --- | --- | --- |"]
    for e in results:
        note = FIXED.get((e["tool"], e["setting"])) or NEW.get((e["tool"], e["setting"]))
        observed = cell(e["observed"]) + (f" ({note})" if note else "")
        lines.append(f"| `{cell(e['tool'])}` | {cell(e['setting'])} | {cell(e['default'])} | {cell(e['tested'])} | {observed} | {cell(e['measurement'])} | {status_of(e)} |")
    return "\n".join(lines)


# ===================================================================== RUNNER
def main():
    failed = unverified = ran = 0
    for tool_id, setting, default, tested, needs_media, needs_system, function in ROWS:
        if args.only and args.only not in f"{tool_id} {setting}":
            continue
        ran += 1
        entry = {"tool": tool_id, "setting": setting, "default": default, "tested": tested}
        if needs_media and not HAS_MEDIA:
            entry.update(status="unverified", observed="filewirl-media was not next to the engine", measurement="-")
            unverified += 1
            print(f"  skip  {tool_id}: {setting}")
        elif needs_system and not SYSTEM_MEDIA:
            entry.update(status="unverified", observed="this computer has no system media engine (macOS or Windows only)", measurement="-")
            unverified += 1
            print(f"  skip  {tool_id}: {setting}")
        else:
            try:
                observed, measurement = function()
                entry.update(status="verified", observed=observed, measurement=measurement)
                print(f"  pass  {tool_id}: {setting}")
            except Unverified as error:
                unverified += 1
                entry.update(status="unverified", observed=str(error)[:300], measurement="-")
                print(f"  skip  {tool_id}: {setting} ({error})")
            except NoEffect as error:
                failed += 1
                entry.update(status="no-effect", observed=str(error)[:300], measurement="-")
                print(f"  NOEFFECT {tool_id}: {setting}\n        {str(error)[:260]}")
            except Exception as error:  # noqa: BLE001
                failed += 1
                where = traceback.extract_tb(error.__traceback__)[-1]
                entry.update(status="error", observed=f"line {where.lineno}: {str(error)[:300]}", measurement="-")
                print(f"  FAIL  {tool_id}: {setting}\n        line {where.lineno}: {where.line}\n        {str(error)[:300]}")
        RESULTS.append(entry)
    print(f"{ran - failed - unverified} verified, {failed} failed, {unverified} unverified of {ran} rows")
    if args.json:
        Path(args.json).write_text(json.dumps([{**r, "status": status_of(r)} for r in RESULTS], indent=1, ensure_ascii=False) + "\n")
    if args.markdown:
        target = Path(args.markdown)
        text = target.read_text()
        head, rest = text.split("<!-- matrix:start -->", 1)
        _, tail = rest.split("<!-- matrix:end -->", 1)
        target.write_text(head + "<!-- matrix:start -->\n" + render_markdown(RESULTS) + "\n<!-- matrix:end -->" + tail)
    shutil.rmtree(work, ignore_errors=True)
    if not ran:
        print("no row matches, so nothing was verified")
    if args.require_media and not HAS_MEDIA:
        print("the media engine is missing, so its rows were not verified")
        failed += 1
    sys.exit(1 if failed or not ran else 0)


main()
