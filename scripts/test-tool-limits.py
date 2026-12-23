#!/usr/bin/env python3
"""Run every tool on a large input and check how it behaves under load.

    test-tool-limits.py --engine PATH [--markdown FILE] [--only NAME ...]

For each tool this records wall time and peak memory, then repeats slow jobs and interrupts them. A cancelled job must stop
quickly, write nothing, and leave no staging or temporary files behind.
Companion to sweep-all-tools.py, which checks correctness on small inputs.
Needs Pillow, PyAV, pypdf and openpyxl. On POSIX it interrupts with SIGINT and reads peak memory from wait4. On Windows it
cancels the way Studio does, through FILEWIRL_CANCEL_FILE, and samples the
process's peak working set with psutil.
"""
import argparse
import hashlib
import json
import math
import os
import platform
import random
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import threading
import time
import wave
import zipfile
from pathlib import Path

import av
from PIL import Image, ImageDraw

from words_picture import can_read, words_picture
from pypdf import PdfWriter
from pypdf.generic import ArrayObject, DictionaryObject, NameObject, NumberObject, TextStringObject

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--engine", required=True)
parser.add_argument("--markdown")
parser.add_argument("--only", nargs="*")
args = parser.parse_args()
ENGINE = str(Path(args.engine).resolve())
MAC = platform.system() == "Darwin"
WINDOWS = os.name == "nt"
OPEN = os.environ.get("FILEWIRL_MEDIA_PROFILE") == "open"
CANCEL_AFTER_SECONDS = 0.8  # jobs faster than this cannot be meaningfully interrupted

work = Path(tempfile.mkdtemp(prefix="filewirl-limits-"))
src = work / "inputs"
src.mkdir()


def finish(process):
    """Wait for the child; return its exit code and peak memory in MB."""
    if not WINDOWS:
        _, status, usage = os.wait4(process.pid, 0)
        return os.waitstatus_to_exitcode(status), usage.ru_maxrss / (1024 * 1024 if MAC else 1024)
    import psutil

    peak = 0
    try:
        watched = psutil.Process(process.pid)
        while process.poll() is None:
            try:
                info = watched.memory_info()
                peak = max(peak, getattr(info, "peak_wset", info.rss))
            except psutil.Error:
                break
            time.sleep(0.05)
    except psutil.Error:
        pass
    return process.wait(), peak / (1024 * 1024)


def temp_leftovers(folder):
    # The per-user worker lock folder stays by design; Windows capitalises its name.
    return [p for p in folder.rglob("*") if not p.relative_to(folder).parts[0].lower().startswith("filewirl-worker")]


def execute(command, interrupt_after=None):
    """Run one engine command with private output and temporary folders."""
    out = Path(tempfile.mkdtemp(dir=work, prefix="out-"))
    tmp = Path(tempfile.mkdtemp(dir=work, prefix="tmp-"))
    log = work / "log"
    # Some requests have no command of their own and go to the worker as JSON.
    request = None
    if isinstance(command, dict):
        request = work / f"request-{out.name}.json"
        request.write_text(json.dumps({**command, "output_dir": str(out)}))
        command = None
    cancel_file = work / f"cancel-{out.name}"
    started = time.monotonic()
    with log.open("wb") as sink:
        process = subprocess.Popen(
            [ENGINE, "worker"] if request else [ENGINE, *map(str, command), "--output-dir", str(out)],
            stdin=request.open("rb") if request else None,
            stdout=sink, stderr=subprocess.STDOUT,
            env={**os.environ, "TMPDIR": str(tmp), "TEMP": str(tmp), "TMP": str(tmp), "FILEWIRL_CANCEL_FILE": str(cancel_file)},
        )
        guard = threading.Timer(900, process.kill)
        guard.start()
        if interrupt_after is not None:
            time.sleep(interrupt_after)
            interrupted = time.monotonic()
            if WINDOWS:
                cancel_file.touch()
            else:
                # Not send_signal: it collects a finished child, and wait4 needs it.
                os.kill(process.pid, signal.SIGINT)
        process.returncode, peak = finish(process)
        guard.cancel()
    ended = time.monotonic()
    text = log.read_text(errors="replace")
    result = {
        "code": process.returncode,
        "seconds": ended - started,
        "peak_mb": peak,
        "stop_seconds": ended - interrupted if interrupt_after is not None else None,
        "outputs": sorted(out.rglob("*")),
        "leftovers": [p.name for p in out.rglob(".filewirl*")] + [p.name for p in src.rglob(".filewirl*")]
        + [str(p.relative_to(tmp)) for p in temp_leftovers(tmp)],
        "message": text.strip().splitlines()[-1][:300] if text.strip() else "",
        "folder": out,
        "tmp": tmp,
    }
    return result


def orphans():
    """Processes still running with this run's folder on their command line."""
    import psutil

    found = []
    for p in psutil.process_iter(["pid", "cmdline"]):
        try:
            if p.info["pid"] != os.getpid() and any(str(work) in part for part in p.info["cmdline"] or []):
                found.append(str(p.info["pid"]))
        except psutil.Error:
            pass
    return found


# Large fixtures -------------------------------------------------------------
print("building large inputs...", flush=True)
rng = random.Random(7)


def photo(path, width, height):
    small = Image.frombytes("RGB", (width // 8, height // 8), rng.randbytes((width // 8) * (height // 8) * 3))
    image = small.resize((width, height), Image.BILINEAR)
    ImageDraw.Draw(image).rectangle((100, 100, width // 2, height // 2), fill=(200, 30, 60))
    image.save(path)
    return path


big = photo(src / "big.png", 10000, 8000)  # 80 megapixels
big_jpg = src / "big.jpg"
Image.open(big).save(big_jpg, quality=95)
photos = [photo(src / f"p{i:02}.jpg", 4000, 3000) for i in range(30)]
gif = src / "long.gif"
frames = [Image.new("RGB", (480, 360), (i % 255, 80, 160)) for i in range(120)]
frames[0].save(gif, save_all=True, append_images=frames[1:], duration=40, loop=0)

sys.path.insert(0, str(Path(__file__).parent))
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("base", Path(__file__).with_name("test-installed-app.py"))
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)

manypages = src / "manypages.pdf"
base.pdf(manypages, [f"Page number {i} of a long report" for i in range(400)])
photopdf = src / "photos.pdf"
# Twenty scanned pages.
scanned = src / "scanned.pdf"
_sheet = Image.open(words_picture(src / "sheet.png", size=(2480, 3508)))
_sheet.save(scanned, save_all=True, append_images=[_sheet] * 19, resolution=300)
subprocess.run([ENGINE, "images-to-pdf", *map(str, photos[:20]), "--output-dir", str(src)], check=True, capture_output=True)
next(p for p in src.glob("*.pdf") if p not in (manypages, scanned)).rename(photopdf)

paragraphs = [f"Paragraph {i}: " + "words that fill a long document. " * 6 for i in range(6000)]
doc = src / "long.docx"
base.docx(doc, paragraphs)
doc2 = src / "long2.docx"
base.docx(doc2, paragraphs[:2000])
markdown = src / "long.md"
markdown.write_text("\n\n".join(paragraphs), encoding="utf-8")
media_doc = src / "pictures.docx"
base.docx(media_doc, ["x"])
with zipfile.ZipFile(media_doc, "a") as z:
    for i, p in enumerate(photos):
        z.write(p, f"word/media/image{i}.jpg")
deck = src / "deck.odp"
with zipfile.ZipFile(deck, "w") as z:
    z.writestr("mimetype", "application/vnd.oasis.opendocument.presentation")
    slides = "".join(f"<draw:page><draw:frame><draw:text-box><text:p>Slide {i} words</text:p></draw:text-box></draw:frame></draw:page>" for i in range(500))
    z.writestr("content.xml", '<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:presentation>' + slides + "</office:presentation></office:body></office:document-content>")
epub = src / "book.epub"
with zipfile.ZipFile(epub, "w") as z:
    z.writestr("mimetype", "application/epub+zip")
    z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    z.writestr("c.opf", '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="p" href="p.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="p"/></spine></package>')
    z.writestr("p.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml"><body>' + "".join(f"<p>{p}</p>" for p in paragraphs) + "</body></html>")

table = src / "table.csv"
with table.open("w", encoding="utf-8") as f:
    f.write("id,name,qty,price,note\n")
    for i in range(300_000):
        f.write(f"{i},item {i % 977},{i % 13},{i % 101}.50,some longer note text here\n")
records = src / "records.json"
records.write_text(json.dumps([{"id": i, "name": f"item {i}", "tags": ["a", "b"], "price": i / 7} for i in range(150_000)]), encoding="utf-8")
latin = src / "latin.txt"
latin.write_bytes(("café déjà vu\r\n" * 800_000).encode("cp1252"))
blob = src / "blob.bin"
with blob.open("wb") as f:
    for _ in range(600):
        f.write(os.urandom(1024 * 1024))
blob_copy = src / "blob-copy.bin"
shutil.copyfile(blob, blob_copy)
tree = src / "tree"
tree.mkdir()
for i in range(3000):
    (tree / f"file{i:04}.txt").write_text(f"content {i}\n" * 200)
many = sorted(tree.iterdir())
# Windows refuses a command line over 32,767 characters, so a 3,000-file command
# cannot be started there at all. Use as many files as one command line can hold.
if WINDOWS:
    used, many_cli = 0, []
    for p in many:
        used += len(str(p)) + 3
        if used > 24000:
            break
        many_cli.append(p)
else:
    many_cli = many
bundle = src / "bundle.zip"
with zipfile.ZipFile(bundle, "w", zipfile.ZIP_DEFLATED) as z:
    for p in many:
        z.write(p, p.name)
    z.write(blob, "blob.bin")

sound = src / "long.wav"
with wave.open(str(sound), "wb") as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(44100)
    second = b"".join(struct.pack("<hh", int(9000 * math.sin(i / 16)), int(7000 * math.sin(i / 23))) for i in range(44100))
    for _ in range(20 * 60):
        w.writeframes(second)

clip = src / "long.mp4"
with av.open(str(clip), "w") as container:
    stream = container.add_stream("libx264", rate=30)
    stream.width, stream.height, stream.pix_fmt = 1280, 720, "yuv420p"
    audio = container.add_stream("aac", rate=44100)
    still = Image.open(photos[0]).resize((1280, 720))
    for i in range(30 * 45):
        image = still.copy()
        ImageDraw.Draw(image).rectangle((i % 1200, 300, i % 1200 + 80, 420), fill=(255, 255, 0))
        for packet in stream.encode(av.VideoFrame.from_image(image)):
            container.mux(packet)
    for packet in stream.encode():
        container.mux(packet)
    for i in range(45 * 44100 // 1024):
        frame = av.AudioFrame(format="fltp", layout="stereo", samples=1024)
        for plane in frame.planes:
            plane.update(bytes(plane.buffer_size))
        frame.sample_rate, frame.pts = 44100, i * 1024
        for packet in audio.encode(frame):
            container.mux(packet)
    for packet in audio.encode():
        container.mux(packet)

originals = {p: hashlib.sha256(p.read_bytes()).hexdigest() for p in src.rglob("*") if p.is_file()}


def tool(name, inputs, to=None, **options):
    command = ["tool", name, *inputs]
    if to:
        command += ["--to", to]
    if options:
        command += ["--options", json.dumps(options)]
    return command


# The open media engine that releases ship neither reads nor writes H.264.
MOVIE = "webm" if OPEN or not MAC else "mp4"
SOUND = "opus" if OPEN or not MAC else "m4a"
h264 = clip
if MOVIE == "webm":
    clip = src / "long.webm"
    with av.open(str(clip), "w") as container:
        stream = container.add_stream("libvpx", rate=30)
        stream.width, stream.height, stream.pix_fmt = 1280, 720, "yuv420p"
        stream.options = {"deadline": "realtime", "cpu-used": "8"}
        stream.bit_rate = 2_000_000
        audio = container.add_stream("libopus", rate=48000)
        still = Image.open(photos[0]).resize((1280, 720))
        for i in range(30 * 45):
            image = still.copy()
            ImageDraw.Draw(image).rectangle((i % 1200, 300, i % 1200 + 80, 420), fill=(255, 255, 0))
            for packet in stream.encode(av.VideoFrame.from_image(image)):
                container.mux(packet)
        for packet in stream.encode():
            container.mux(packet)
        for i in range(45 * 48000 // 960):
            frame = av.AudioFrame(format="s16", layout="stereo", samples=960)
            for plane in frame.planes:
                plane.update(bytes(plane.buffer_size))
            frame.sample_rate, frame.pts = 48000, i * 960
            for packet in audio.encode(frame):
                container.mux(packet)
        for packet in audio.encode():
            container.mux(packet)
    originals[clip] = hashlib.sha256(clip.read_bytes()).hexdigest()
tagged_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "tool", "audio-convert", str(sound), "--to", "mp3", "--output-dir", str(tagged_folder)], check=True, capture_output=True)
song = next(tagged_folder.iterdir())
hashes = src / "SHA256SUMS"
hashes.write_text(f"{hashlib.sha256(blob.read_bytes()).hexdigest()}  blob.bin\n")
originals[hashes] = hashlib.sha256(hashes.read_bytes()).hexdigest()
parts_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "tool", "file-split", str(blob), "--options", '{"part_bytes":50000000}', "--output-dir", str(parts_folder)], check=True, capture_output=True)
parts = sorted(p for p in parts_folder.rglob("*") if p.is_file() and p.suffix[1:].isdigit())
locked_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "pdf", "protect", str(photopdf), "--new-password", "limits-test", "--output-dir", str(locked_folder)], check=True, capture_output=True)
locked = next(locked_folder.iterdir())
qr_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "tool", "qr-create", "--to", "png", "--options", '{"text":"limits"}', "--output-dir", str(qr_folder)], check=True, capture_output=True)
code = next(qr_folder.iterdir())

many_cues = src / "long.srt"
many_cues.write_text("".join(f"{i}\n{(i - 1) // 3600:02}:{(i - 1) // 60 % 60:02}:{(i - 1) % 60:02},000 --> {(i - 1) // 3600:02}:{(i - 1) // 60 % 60:02}:{(i - 1) % 60:02},900\nLine {i}\n\n" for i in range(1, 20001)), encoding="utf-8")
bars_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "tool", "barcode-create", "--to", "png", "--options", '{"text":"limits","size":2048}', "--output-dir", str(bars_folder)], check=True, capture_output=True)
bars = next(bars_folder.iterdir())
subbed_folder = Path(tempfile.mkdtemp(dir=work))
subprocess.run([ENGINE, "tool", "subtitle-add", str(clip), str(many_cues), "--to", "mkv", "--output-dir", str(subbed_folder)], check=True, capture_output=True)
subbed = next(subbed_folder.iterdir())

formpdf = src / "form.pdf"
form = PdfWriter(clone_from=manypages)
field = DictionaryObject({
    NameObject("/Type"): NameObject("/Annot"), NameObject("/Subtype"): NameObject("/Widget"),
    NameObject("/FT"): NameObject("/Tx"), NameObject("/T"): TextStringObject("who"),
    NameObject("/Rect"): ArrayObject([NumberObject(n) for n in (30, 30, 200, 60)]),
})
ref = form._add_object(field)
form.pages[0][NameObject("/Annots")] = ArrayObject([ref])
form._root_object[NameObject("/AcroForm")] = form._add_object(DictionaryObject({NameObject("/Fields"): ArrayObject([ref])}))
form.write(formpdf)
originals[formpdf] = hashlib.sha256(formpdf.read_bytes()).hexdigest()

JOBS = {
    "convert": ["convert", big, "--to", "webp"],
    "convert (AVIF)": ["convert", big_jpg, "--to", "avif"],
    "convert (JPEG XL)": ["convert", big_jpg, "--to", "jxl"],
    "convert (batch of 30)": ["convert", *photos, "--to", "png"],
    "compress": ["convert", big_jpg, "--to", "jpeg", "--quality", "60"],
    "resize": ["convert", big, "--to", "png", "--width", "4000"],
    "crop": ["convert", big, "--to", "png", "--crop", "0,0,5000,4000"],
    "rotate": ["convert", big, "--to", "png", "--rotate", "90"],
    "adjust": ["convert", big_jpg, "--to", "jpeg", "--grayscale"],
    "enhance": ["convert", big_jpg, "--to", "jpeg", "--sharpen", "50", "--denoise", "20", "--auto-levels"],
    "watermark": ["convert", big_jpg, "--to", "jpeg", "--watermark-text", "LARGE"],
    "canvas": ["convert", big_jpg, "--to", "jpeg", "--canvas", "11000x9000"],
    "redact": ["convert", big_jpg, "--to", "jpeg", "--redact", "0,0,500,500", "--redact-style", "blur"],
    "icons": ["convert", big, "--to", "ico", "--icon-sizes", "256"],
    "combine": ["combine-images", *photos[:12]],
    "split": ["split-image", big],
    "images-pdf": ["images-to-pdf", *photos],
    "animation": ["extract-frames", gif],
    "pdf-merge": ["pdf", "merge", manypages, photopdf],
    "pdf-organize": ["pdf", "pages", manypages, "--pages", "400,1-399"],
    "pdf-extract": ["pdf", "pages", manypages, "--pages", "1-200"],
    "pdf-rotate": ["pdf", "rotate", manypages, "--degrees", "90"],
    "pdf-split": ["pdf", "split", manypages],
    "pdf-images": ["pdf", "images", manypages, "--dpi", "96"],
    "pdf-compress": ["pdf", "compress", photopdf, "--pictures", "small"],
    "pdf-properties": ["pdf", "compress", manypages, "--title", "Long"],
    "pdf-number": ["pdf", "number", manypages],
    "pdf-watermark": ["pdf", "watermark", manypages, "--text", "DRAFT"],
    "pdf-protect": ["pdf", "protect", photopdf, "--new-password", "limits-test"],
    "pdf-unlock": ["pdf", "unlock", locked, "--password", "limits-test"],
    # 150 pages: the list is an argument, and Windows caps a command line near 32 KB.
    "pdf-sign": ["pdf", "place", manypages, "--items", json.dumps([{"kind": "text", "page": n, "rect": {"x": 0.1, "y": 0.8, "width": 0.5, "height": 0.05}, "text": "Signed"} for n in range(1, 151)])],
    "pdf-fill": ["pdf", "fill", formpdf, "--set", "who=Limits"],
    "pdf-redact": ["pdf", "redact", manypages, "--area", "1:0,0,50,50", "--every-page"],
    "pdf-header-footer": {"protocol": 1, "operation": "pdf_organize", "inputs": [str(manypages)], "pages": [[0, 1, 400, 0]], "options": {"stamp": {"header_footer": {"footer": {"center": "Page {n} of {total}"}}}}},
    "pdf-image-watermark": ["pdf", "image-watermark", manypages, "--image", photos[0]],
    "pdf-resize": ["pdf", "resize", manypages, "--size", "a4"],
    "pdf-target-size": tool("pdf-target-size", [photopdf], target_bytes=3_000_000),
    "video-add-audio": tool("video-add-audio", [clip, sound]),
    "media-strip": tool("media-strip", [clip]),
    "pdf-text": tool("pdf-text", [manypages], "txt"),
    **({"ocr": tool("ocr", [scanned], "pdf")} if can_read(ENGINE) else {}),
    "pdf-sheets": tool("pdf-sheets", [manypages], per_sheet=4, border=True),
    "pdf-crop": tool("pdf-crop", [manypages], margins=[10, 10, 10, 10]),
    "document-convert": tool("document-convert", [doc], "pdf"),
    "document-merge": tool("document-merge", [doc, doc2, markdown], "docx"),
    "ebook-convert": tool("ebook-convert", [epub], "pdf"),
    "office-media": tool("office-media", [media_doc]),
    "slides-convert": tool("slides-convert", [deck], "pdf"),
    "sheet-convert": tool("sheet-convert", [table], "xlsx"),
    "sheet-merge": tool("sheet-merge", [table, table], "xlsx"),
    "sheet-edit": tool("sheet-edit", [table], "csv"),
    "csv-merge": tool("csv-merge", [table, table], "csv"),
    "csv-split": tool("csv-split", [table], "csv", rows_per_file=1000),
    "csv-clean": tool("csv-clean", [table], "csv", dedupe=True, trim=True),
    "data-convert": tool("data-convert", [records], "yaml"),
    "data-format": tool("data-format", [records], pretty=True),
    "text-encoding": tool("text-encoding", [latin], encoding="windows-1252"),
    "base64": tool("base64", [blob]),
    "archive-create": tool("archive-create", [tree, blob], "zip"),
    "archive-create (7z)": tool("archive-create", [blob], "7z"),
    "archive-extract": tool("archive-extract", [bundle]),
    "archive-test": tool("archive-test", [bundle], "txt"),
    "archive-convert": tool("archive-convert", [bundle], "tar.gz"),
    "audio-convert": tool("audio-convert", [sound], "mp3"),
    "audio-convert (FLAC)": tool("audio-convert", [sound], "flac"),
    "audio-merge": tool("audio-merge", [sound, sound], "flac"),
    "audio-split": tool("audio-split", [sound], "mp3", segment=60),
    "audio-tags": tool("audio-tags", [song], tags={"title": "Limits"}),
    "video-convert": tool("video-convert", [clip], MOVIE, preset="480p"),
    **({"video-convert (H.264)": tool("video-convert", [h264], "mp4", preset="480p")} if MAC else {}),
    "video-split": tool("video-split", [clip], MOVIE, segment=15),
    "video-merge": tool("video-merge", [clip, clip], MOVIE),
    "video-gif-edit": tool("video-gif-edit", [gif], "gif", size=200),
    "video-frames": tool("video-frames", [clip], "png"),
    "video-audio": tool("video-audio", [clip], SOUND),
    "video-mute": tool("video-mute", [clip]),
    "file-hashes": tool("file-hashes", [blob, blob_copy], "sha256"),
    "hash-verify": tool("hash-verify", [hashes, blob], "txt"),
    "duplicates": tool("duplicates", [blob, blob_copy, *many_cli], "csv"),
    "file-compare": tool("file-compare", [blob, blob_copy], "txt"),
    "batch-rename": tool("batch-rename", many_cli, pattern="renamed-{n}"),
    "file-report": tool("file-report", [blob, *many_cli[:500]], "json"),
    "file-split": tool("file-split", [blob], part_bytes=50_000_000),
    "file-join": tool("file-join", parts),
    "qr-create": tool("qr-create", [], "png", text="x" * 1200),
    "qr-read": tool("qr-read", [code], "txt"),
    "barcode-create": tool("barcode-create", [], "png", text="x" * 60),
    "barcode-read": tool("barcode-read", [bars], "txt"),
    "subtitle-convert": tool("subtitle-convert", [many_cues], "vtt", offset=1),
    "subtitle-add": tool("subtitle-add", [clip, many_cues], "mkv"),
    "subtitle-extract": tool("subtitle-extract", [subbed], "srt"),
    "pdf-repair": tool("pdf-repair", [photopdf]),
}

# Tools with a command of their own that writes nothing.
READ_ONLY = {"metadata": ["metadata", big_jpg], "palette": ["palette", big], "checksum": ["checksum", blob]}

registry = json.loads((Path(__file__).parent.parent / "apps/studio/src/toolRegistry.json").read_text())
uncovered = [t["id"] for t in registry if t["id"] not in JOBS and t["id"] not in READ_ONLY and (t["id"] != "ocr" or can_read(ENGINE))]
rows, failures = [], [f"no large-input case for {name}" for name in uncovered]

for name, command in JOBS.items():
    if args.only and name not in args.only:
        continue
    done = execute(command)
    problems = []
    if done["code"] != 0:
        problems.append(f"failed: {done['message']}")
    elif not done["outputs"]:
        problems.append("wrote nothing")
    if done["leftovers"]:
        problems.append(f"left behind {done['leftovers'][:3]}")
    cancel = "too quick to interrupt"
    if done["code"] == 0 and done["seconds"] > CANCEL_AFTER_SECONDS:
        stopped = execute(command, interrupt_after=max(0.3, done["seconds"] * 0.4))
        time.sleep(0.2)
        if stopped["code"] == 0:
            cancel = "finished before it noticed"
            if stopped["stop_seconds"] > 5:
                problems.append(f"ignored cancel for {stopped['stop_seconds']:.1f}s")
        else:
            cancel = f"stopped in {stopped['stop_seconds']:.2f}s"
            finished = [p.name for p in stopped["outputs"] if p.is_file()]
            batch = name.startswith("convert (batch") or name in ("pdf-split",)
            if finished and not batch:
                problems.append(f"cancel left output {finished[:3]}")
            if stopped["stop_seconds"] > 5:
                problems.append(f"cancel took {stopped['stop_seconds']:.1f}s")
        if stopped["leftovers"]:
            problems.append(f"cancel left behind {stopped['leftovers'][:3]}")
        if orphans():
            problems.append("a child process kept running after cancel")
        shutil.rmtree(stopped["folder"], ignore_errors=True)
        shutil.rmtree(stopped["tmp"], ignore_errors=True)
    shutil.rmtree(done["folder"], ignore_errors=True)
    shutil.rmtree(done["tmp"], ignore_errors=True)
    rows.append((name, done["seconds"], done["peak_mb"], cancel, "; ".join(problems) or "pass"))
    failures += [f"{name}: {p}" for p in problems]
    print(f"{name:24} {done['seconds']:7.1f}s {done['peak_mb']:7.0f} MB {cancel:28} {'; '.join(problems)}", flush=True)

for name, command in READ_ONLY.items():
    if args.only and name not in args.only:
        continue
    started = time.monotonic()
    process = subprocess.Popen([ENGINE, *map(str, command)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    output = process.stdout.read()
    process.returncode, peak = finish(process)
    verdict = "pass" if process.returncode == 0 and output.strip() else f"failed: {output[-200:]!r}"
    rows.append((name, time.monotonic() - started, peak, "read only", verdict))
    if verdict != "pass":
        failures.append(f"{name}: {verdict}")
    print(f"{name:24} {time.monotonic() - started:7.1f}s {peak:7.0f} MB  {verdict}", flush=True)

changed = [p.name for p, digest in originals.items() if hashlib.sha256(p.read_bytes()).hexdigest() != digest]
if changed:
    failures.append(f"originals changed: {changed[:5]}")
print(f"\n{len(rows)} large-input cases, {len(failures)} problems")
for failure in failures:
    print("  " + failure)
if args.markdown:
    table_rows = "\n".join(f"| {n} | {s:.1f} | {m:.0f} | {c} | {v} |" for n, s, m, c, v in rows)
    Path(args.markdown).write_text(
        f"{platform.platform()}\n\n| Case | Seconds | Peak MB | Cancel | Result |\n| --- | --- | --- | --- | --- |\n{table_rows}\n", encoding="utf-8")
shutil.rmtree(work, ignore_errors=True)
sys.exit(1 if failures else 0)
