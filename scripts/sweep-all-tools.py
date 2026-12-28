#!/usr/bin/env python3
"""Run every tool once through a packaged engine and check what each one wrote.

    sweep-all-tools.py --engine PATH [--markdown FILE]

Complements test-installed-app.py (deeper, fewer tools) and borrows its
fixtures. Needs the same verification libraries, plus cryptography. Covers one representative
setting per tool, damaged and empty input for each, and three files at once
for the tools that take several; it does not click through Studio.
"""
import argparse
import hashlib
import importlib.util
import json
import platform
import subprocess
import sys
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

spec = importlib.util.spec_from_file_location("base", Path(__file__).with_name("test-installed-app.py"))
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)

from PIL import Image  # noqa: E402
from pypdf import PdfReader  # noqa: E402
import av  # noqa: E402
import openpyxl  # noqa: E402
from words_picture import can_read, words_picture  # noqa: E402

parser = argparse.ArgumentParser()
parser.add_argument("--engine", required=True)
parser.add_argument("--markdown")
# Also: awkward file names, a second run into the same folder, a folder that
# cannot be written to, and empty input.
parser.add_argument("--edges", action="store_true")
args = parser.parse_args()
ENGINE = args.engine

work = Path(tempfile.mkdtemp(prefix="filewirl-sweep-"))
src = work / "in put éè 🎈"
src.mkdir()


def run(*a):
    return subprocess.run([ENGINE, *map(str, a)], capture_output=True, text=True, timeout=180)


def snapshot(folder):
    return {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.rglob("*") if p.is_file()}


edge_failures = []
edge_runs = 0


def edges(a, out):
    """The same command again must add to the folder, never replace; a locked folder must be refused."""
    global edge_runs
    edge_runs += 1
    label = " ".join(str(part.name if isinstance(part, Path) else part) for part in a)[:90]
    # A folder of their own, so the checks that count results are not disturbed.
    out = Path(tempfile.mkdtemp(dir=work))
    run(*a, "--output-dir", out)
    before = snapshot(out)
    again = run(*a, "--output-dir", out)
    after = snapshot(out)
    if any(after.get(name) != digest for name, digest in before.items()):
        edge_failures.append(f"second run replaced a file: {label}")
    elif again.returncode == 0 and len(after) <= len(before):
        edge_failures.append(f"second run reported success but added nothing: {label}")
    elif "panicked" in again.stderr:
        edge_failures.append(f"second run crashed: {label}")
    if platform.system() != "Windows":
        locked = Path(tempfile.mkdtemp(dir=work))
        locked.chmod(0o500)
        refused = run(*a, "--output-dir", locked)
        locked.chmod(0o700)
        if "panicked" in refused.stderr or refused.returncode < 0:
            edge_failures.append(f"locked folder crashed: {label}")
        elif refused.returncode == 0:
            edge_failures.append(f"locked folder reported success: {label}")
        elif list(locked.iterdir()):
            edge_failures.append(f"locked folder left files: {label}")


# The first command of each tool that reads one file, repeated later with three.
single = {}
current = None


def new(*a, count=1, folder=None):
    out = folder or Path(tempfile.mkdtemp(dir=work))
    done = run(*a, "--output-dir", out)
    if args.edges and done.returncode == 0:
        edges(a, out)
    assert done.returncode == 0, (done.stderr or done.stdout).strip()[:200]
    made = sorted(out.iterdir())
    assert not [p for p in made if p.name.startswith(".filewirl-")], "staging file left behind"
    if len([part for part in a if isinstance(part, Path)]) == 1:
        single.setdefault(current, a)
    assert len(made) >= count, f"expected {count} outputs, got {[p.name for p in made]}"
    return made


def one(*a):
    return new(*a)[0]


def tool(name, inputs, to=None, options=None, count=1):
    a = ["tool", name, *inputs]
    if to:
        a += ["--to", to]
    if options:
        a += ["--options", json.dumps(options)]
    return new(*a, count=count)


def size(path):
    with Image.open(path) as image:
        return image.size


def text(path):
    return Path(path).read_text(encoding="utf-8", errors="replace")


def files(folder):
    return sorted(p for p in Path(folder).rglob("*") if p.is_file())


def streams(path):
    with av.open(str(path)) as container:
        duration = (container.duration or 0) / av.time_base
        return duration, [s.type for s in container.streams]


# Fixtures
odd = lambda name: src / (f"{name} 'q' & ünï #1 " + "long" * 20 if args.edges else name)
a = Path(f"{odd('a')}.png"); base.picture(a)
b = Path(f"{odd('b')}.png"); base.picture(b, seed=9)
doc = src / "report.docx"; base.docx(doc, ["Hello sweep", "Second line"])
two = Path(f"{odd('two')}.pdf"); base.pdf(two, ["Alpha page", "Beta page", "Gamma page"])
other = src / "other.pdf"; base.pdf(other, ["Delta page"])
table = Path(f"{odd('table')}.csv"); table.write_text("name,qty\n b ,2\na,1\na,1\n\n", encoding="utf-8")
table2 = src / "table2.csv"; table2.write_text("qty,name\n3,c\n", encoding="utf-8")
data = src / "data.json"; data.write_text('{"a":1,"b":["x","y"]}', encoding="utf-8")
note = src / "note.txt"; note.write_bytes("café\r\n".encode("cp1252"))
md = src / "note.md"; md.write_text("# Title\n\nBody text\n", encoding="utf-8")
deck = src / "deck.odp"
with zipfile.ZipFile(deck, "w") as z:
    z.writestr("mimetype", "application/vnd.oasis.opendocument.presentation")
    z.writestr("content.xml", '<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:presentation><draw:page><draw:frame><draw:text-box><text:p>Slide words</text:p></draw:text-box></draw:frame></draw:page></office:presentation></office:body></office:document-content>')
epub = src / "book.epub"
with zipfile.ZipFile(epub, "w") as z:
    z.writestr("mimetype", "application/epub+zip")
    z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    z.writestr("c.opf", '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="p" href="p.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="p"/></spine></package>')
    z.writestr("p.xhtml", '<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Chapter words</p></body></html>')
media_doc = src / "pictures.docx"; base.docx(media_doc, ["x"])
with zipfile.ZipFile(media_doc, "a") as z:
    z.write(a, "word/media/image1.png")
tone = src / "tone.wav"
import math, struct, wave  # noqa: E402
with wave.open(str(tone), "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(44100)
    w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(i / 16))) for i in range(88200)))
clip = base.video(src / "clip.mp4", 2, (160, 90))
gif = src / "anim.gif"
Image.new("RGB", (80, 60), "red").save(gif, save_all=True, append_images=[Image.new("RGB", (80, 60), "blue")], duration=200, loop=0)
originals = {p: hashlib.sha256(p.read_bytes()).hexdigest() for p in src.iterdir()}

checks = {}


def check(name):
    def wrap(f):
        checks[name] = f
        return f
    return wrap


def simple(name, f):
    checks[name] = f


def expect(condition, message="unexpected output"):
    assert condition, message


# Images
simple("convert", lambda: expect(size(one("convert", a, "--to", "webp")) == (640, 480)))
simple("compress", lambda: expect(one("convert", a, "--to", "jpeg", "--quality", "40").stat().st_size < a.stat().st_size))
simple("resize", lambda: expect(size(one("convert", a, "--to", "png", "--width", "320")) == (320, 240)))
simple("crop", lambda: expect(size(one("convert", a, "--to", "png", "--crop", "0,0,100,50")) == (100, 50)))
simple("rotate", lambda: expect(size(one("convert", a, "--to", "png", "--rotate", "90")) == (480, 640)))
simple("adjust", lambda: expect(Image.open(one("convert", a, "--to", "png", "--grayscale")).convert("RGB").getpixel((10, 10))[0] == Image.open(one("convert", a, "--to", "png", "--grayscale")).convert("RGB").getpixel((10, 10))[1]))
simple("enhance", lambda: expect(size(one("convert", a, "--to", "png", "--sharpen", "50", "--denoise", "20", "--auto-levels")) == (640, 480)))
simple("watermark", lambda: expect(one("convert", a, "--to", "png", "--watermark-text", "SWEEP").read_bytes() != one("convert", a, "--to", "png").read_bytes()))
simple("canvas", lambda: expect(size(one("convert", a, "--to", "png", "--canvas", "800x600")) == (800, 600)))
simple("redact", lambda: expect(Image.open(one("convert", a, "--to", "png", "--redact", "0,0,50,50", "--redact-style", "fill")).convert("RGB").getpixel((5, 5)) == (0, 0, 0)))
simple("icons", lambda: expect(size(one("convert", a, "--to", "ico", "--icon-sizes", "32")) == (32, 32)))
for name, command in [("metadata", "metadata"), ("palette", "palette"), ("checksum", "checksum")]:
    simple(name, lambda command=command: expect(run(command, a).returncode == 0 and run(command, a).stdout.strip()))
simple("animation", lambda: expect(len([p for p in files(one("extract-frames", gif)) if p.suffix == ".png"]) == 2))


@check("combine")
def _():
    done = run("combine-images", "--help").stdout
    expect("--output-dir" in done)
    expect(size(one("combine-images", a, b))[0] >= 640)


simple("split", lambda: expect(len(files(one("split-image", a))) >= 2))
simple("images-pdf", lambda: expect(len(PdfReader(one("images-to-pdf", a, b)).pages) == 2))

# PDF
pages = lambda p: len(PdfReader(p).pages)
simple("pdf-merge", lambda: expect(pages(one("pdf", "merge", two, other)) == 4))
simple("pdf-organize", lambda: expect("Gamma" in PdfReader(one("pdf", "pages", two, "--pages", "3,1")).pages[0].extract_text()))
simple("pdf-extract", lambda: expect(pages(one("pdf", "pages", two, "--pages", "2")) == 1))
simple("pdf-rotate", lambda: expect(PdfReader(one("pdf", "rotate", two, "--degrees", "90")).pages[0].rotation == 90))
simple("pdf-split", lambda: expect(len([p for p in files(one("pdf", "split", two)) if p.suffix == ".pdf"]) == 3))
simple("pdf-images", lambda: expect(len([p for p in files(one("pdf", "images", two, "--dpi", "72")) if p.suffix == ".png"]) == 3))
simple("pdf-compress", lambda: expect(pages(one("pdf", "compress", two)) == 3))
simple("pdf-properties", lambda: expect(PdfReader(one("pdf", "compress", two, "--title", "Swept")).metadata.title == "Swept"))
simple("pdf-number", lambda: expect("1" in PdfReader(one("pdf", "number", two)).pages[0].extract_text()))
simple("pdf-watermark", lambda: expect("DRAFT" in PdfReader(one("pdf", "watermark", two, "--text", "DRAFT")).pages[0].extract_text()))


@check("pdf-protect")
def _():
    expect(PdfReader(one("pdf", "protect", two, "--new-password", "s3cret-test")).is_encrypted)


@check("pdf-unlock")
def _():
    locked = one("pdf", "protect", two, "--new-password", "s3cret-test")
    expect(not PdfReader(one("pdf", "unlock", locked, "--password", "s3cret-test")).is_encrypted)


def form_pdf():
    from pypdf import PdfWriter
    from pypdf.generic import ArrayObject, DictionaryObject, NameObject, NumberObject, TextStringObject
    writer = PdfWriter(clone_from=two)
    field = DictionaryObject({
        NameObject("/Type"): NameObject("/Annot"), NameObject("/Subtype"): NameObject("/Widget"),
        NameObject("/FT"): NameObject("/Tx"), NameObject("/T"): TextStringObject("who"),
        NameObject("/Rect"): ArrayObject([NumberObject(n) for n in (30, 30, 200, 60)]),
    })
    ref = writer._add_object(field)
    writer.pages[0][NameObject("/Annots")] = ArrayObject([ref])
    writer._root_object[NameObject("/AcroForm")] = writer._add_object(DictionaryObject({NameObject("/Fields"): ArrayObject([ref])}))
    target = Path(tempfile.mkdtemp(dir=work)) / "form.pdf"
    writer.write(target)
    return target


simple("pdf-sign", lambda: expect("Signed by sweep" in PdfReader(one("pdf", "place", two, "--items", json.dumps([{"kind": "text", "page": 1, "rect": {"x": 0.1, "y": 0.8, "width": 0.8, "height": 0.08}, "text": "Signed by sweep"}]))).pages[0].extract_text()))
simple("pdf-fill", lambda: expect(PdfReader(one("pdf", "fill", form_pdf(), "--set", "who=Ada")).get_fields()["who"].get("/V") == "Ada"))


@check("pdf-redact")
def _():
    out = PdfReader(one("pdf", "redact", two, "--area", "1:0,0,100,100"))
    expect("Alpha" not in out.pages[0].extract_text() and "Beta" in out.pages[1].extract_text())


@check("pdf-header-footer")
def _():
    out = Path(tempfile.mkdtemp(dir=work))
    request = {"protocol": 1, "operation": "pdf_organize", "inputs": [str(two)], "pages": [[0, 1, 3, 0]], "output_dir": str(out),
               "options": {"stamp": {"header_footer": {"footer": {"center": "Page {n} of {total}"}}}}}
    done = subprocess.run([ENGINE, "worker"], input=json.dumps(request), capture_output=True, text=True, timeout=180)
    made = sorted(out.iterdir())
    expect(made, (done.stdout + done.stderr)[-200:])
    expect("Page 2 of 3" in PdfReader(made[0]).pages[1].extract_text())


simple("pdf-image-watermark", lambda: expect("/XObject" in PdfReader(one("pdf", "image-watermark", two, "--image", a)).pages[0]["/Resources"]))


@check("pdf-resize")
def _():
    box = PdfReader(one("pdf", "resize", two, "--size", "a4")).pages[0].mediabox
    sides = sorted([float(box.width), float(box.height)])
    expect(abs(sides[0] - 595.3) < 1 and abs(sides[1] - 841.9) < 1, sides)

simple("pdf-target-size", lambda: expect(tool("pdf-target-size", [two], options={"target_bytes": 500000})[0].stat().st_size <= 500000))
simple("pdf-text", lambda: expect("Alpha" in text(tool("pdf-text", [two], "txt")[0])))
@check("ocr")
def _():
    scan = words_picture(work / "letter.png")
    if not can_read(ENGINE):
        done = subprocess.run([ENGINE, "tool", "ocr", str(scan), "--to", "txt"], capture_output=True, text=True, timeout=60)
        return expect(done.returncode and "nstall" in done.stdout, done.stdout + done.stderr)
    expect("Invoice number 2041" in text(tool("ocr", [scan], "txt")[0]))
    expect("Invoice number 2041" in PdfReader(tool("ocr", [scan], "pdf")[0]).pages[0].extract_text())

@check("pdf-sheets")
def _():
    sheets = [page.extract_text() for page in PdfReader(tool("pdf-sheets", [two])[0]).pages]
    expect(len(sheets) == 2 and "Alpha" in sheets[0] and "Beta" in sheets[0] and "Gamma" in sheets[1])


simple("pdf-crop", lambda: expect(float(PdfReader(tool("pdf-crop", [two], options={"margins": [10, 10, 10, 10]})[0]).pages[0].cropbox.width) < 300))

# Documents, sheets, data
simple("document-convert", lambda: expect("Hello sweep" in text(tool("document-convert", [doc], "txt")[0])))
simple("document-merge", lambda: expect(pages(tool("document-merge", [doc, md], "pdf")[0]) >= 1))
simple("ebook-convert", lambda: expect("Chapter words" in text(tool("ebook-convert", [epub], "txt")[0])))
simple("office-media", lambda: expect(any(p.suffix == ".png" for p in files(tool("office-media", [media_doc])[0].parent))))
simple("slides-convert", lambda: expect("Slide words" in text(tool("slides-convert", [deck], "txt")[0])))
simple("sheet-convert", lambda: expect(openpyxl.load_workbook(tool("sheet-convert", [table], "xlsx")[0]).active.max_row >= 3))
simple("sheet-merge", lambda: expect(len(openpyxl.load_workbook(tool("sheet-merge", [table, table2], "xlsx")[0]).sheetnames) == 2))
simple("sheet-edit", lambda: expect("name" in text(tool("sheet-edit", [table], "csv")[0])))
simple("csv-merge", lambda: expect("c,3" in text(tool("csv-merge", [table, table2], "csv")[0])))
simple("csv-split", lambda: expect(len([p for p in files(tool("csv-split", [table], "csv", {"rows_per_file": 1})[0].parent) if p.suffix == ".csv"]) >= 2))
simple("csv-clean", lambda: expect(text(tool("csv-clean", [table], "csv", {"dedupe": True, "trim": True, "drop_empty": True})[0]).split() == ["name,qty", "b,2", "a,1"]))
simple("data-convert", lambda: expect("a: 1" in text(tool("data-convert", [data], "yaml")[0])))
simple("data-format", lambda: expect(json.loads(text(tool("data-format", [data], options={"pretty": True})[0]))["a"] == 1))
simple("text-encoding", lambda: expect("café" in tool("text-encoding", [note], options={"encoding": "windows-1252"})[0].read_text("utf-8-sig")))
simple("base64", lambda: expect(text(tool("base64", [data])[0]).startswith("eyJ")))


# Archives
def archive():
    return tool("archive-create", [a, data], "zip")[0]


simple("archive-create", lambda: expect(len(zipfile.ZipFile(archive()).namelist()) == 2))
simple("archive-extract", lambda: expect(any(p.name == "data.json" for p in files(tool("archive-extract", [archive()])[0].parent))))
simple("archive-test", lambda: expect(text(tool("archive-test", [archive()], "txt")[0]).strip()))
simple("archive-convert", lambda: expect(tool("archive-convert", [archive()], "7z")[0].read_bytes()[:2] == b"7z"))

# Audio and video
simple("audio-convert", lambda: expect(abs(streams(tool("audio-convert", [tone], "mp3")[0])[0] - 2) < 0.2))
simple("audio-merge", lambda: expect(abs(streams(tool("audio-merge", [tone, tone], "wav")[0])[0] - 4) < 0.1))
simple("audio-split", lambda: expect(len([p for p in files(tool("audio-split", [tone], "wav", {"segment": 1})[0].parent) if p.suffix == ".wav"]) == 2))


@check("audio-tags")
def _():
    mp3 = tool("audio-convert", [tone], "mp3")[0]
    tagged = tool("audio-tags", [mp3], options={"tags": {"title": "Swept"}})[0]
    with av.open(str(tagged)) as c:
        expect(c.metadata.get("title") == "Swept", c.metadata)


simple("video-convert", lambda: expect("video" in streams(tool("video-convert", [clip], "webm")[0])[1]))
simple("video-split", lambda: expect(len([p for p in files(tool("video-split", [clip], base.MOVIE, {"segment": 1})[0].parent) if p.suffix == "." + base.MOVIE]) >= 2))
simple("video-merge", lambda: expect(abs(streams(tool("video-merge", [clip, clip], base.MOVIE)[0])[0] - 4) < 0.3))
simple("video-gif-edit", lambda: expect(size(tool("video-gif-edit", [gif], "gif", {"size": 40})[0])[0] <= 80))
simple("video-frames", lambda: expect(size(tool("video-frames", [clip], "png")[0]) == (160, 90)))
simple("video-audio", lambda: expect(streams(tool("video-audio", [clip], base.SOUND)[0])[1] == ["audio"]))
simple("video-mute", lambda: expect(streams(tool("video-mute", [clip])[0])[1] == ["video"]))


@check("video-add-audio")
def _():
    movie = tool("video-convert", [clip], "webm")[0]
    expect(sorted(streams(tool("video-add-audio", [movie, tone])[0])[1]) == ["audio", "video"])


@check("media-strip")
def _():
    mp3 = tool("audio-convert", [tone], "mp3")[0]
    tagged = tool("audio-tags", [mp3], options={"tags": {"title": "Private"}})[0]
    with av.open(str(tool("media-strip", [tagged])[0])) as c:
        expect("title" not in c.metadata, c.metadata)


# Utilities
def sums():
    return tool("file-hashes", [data], "sha256")[0]


simple("file-hashes", lambda: expect(hashlib.sha256(data.read_bytes()).hexdigest() in text(sums())))


@check("hash-verify")
def _():
    out = Path(tempfile.mkdtemp(dir=work))
    (out / "data.json").write_bytes(data.read_bytes())
    listing = out / "SHA256SUMS"
    listing.write_text(f"{hashlib.sha256(data.read_bytes()).hexdigest()}  data.json\n")
    expect(text(tool("hash-verify", [listing, out / "data.json"], "txt")[0]).strip())




@check("duplicates")
def _():
    out = Path(tempfile.mkdtemp(dir=work))
    copy = out / "data copy.json"
    copy.write_bytes(data.read_bytes())
    report = text(tool("duplicates", [data, copy, md], "csv")[0])
    expect("data.json" in report and "data copy.json" in report and md.name not in report, report[:200])

simple("file-compare", lambda: expect(text(tool("file-compare", [table, table2], "txt")[0]).strip()))
simple("batch-rename", lambda: expect(tool("batch-rename", [a, b], options={"pattern": "photo-{n}"}, count=1)))
simple("file-report", lambda: expect(json.loads(text(tool("file-report", [a, data], "json")[0]))))


@check("file-split")
def _():
    parts = [p for p in files(tool("file-split", [a], options={"part_bytes": 100000})[0].parent) if p.is_file()]
    expect(len(parts) >= 2)


@check("file-join")
def _():
    parts = [p for p in files(tool("file-split", [a], options={"part_bytes": 100000})[0].parent) if p.suffix[1:].isdigit()]
    expect(tool("file-join", sorted(parts))[0].read_bytes() == a.read_bytes())


def qr():
    return tool("qr-create", [], "png", {"text": "filewirl sweep"})[0]


simple("qr-create", lambda: expect(size(qr())[0] > 50))
simple("qr-read", lambda: expect("filewirl sweep" in text(tool("qr-read", [qr()], "txt")[0])))

words = src / "words.srt"
words.write_text("1\n00:00:00,250 --> 00:00:00,900\nFirst line\n\n2\n00:00:01,000 --> 00:00:01,800\nSweep words\n", encoding="utf-8")
originals[words] = hashlib.sha256(words.read_bytes()).hexdigest()


def bars():
    return tool("barcode-create", [], "png", {"symbology": "ean13", "text": "400638133393"})[0]


def subtitled():
    return tool("subtitle-add", [clip, words], "mkv")[0]


simple("barcode-create", lambda: expect(size(bars())[0] > 500))
simple("barcode-read", lambda: expect("4006381333931" in text(tool("barcode-read", [bars()], "txt")[0])))
simple("subtitle-convert", lambda: expect("00:00:01.750 -->" in text(tool("subtitle-convert", [words], "vtt", {"offset": 1.5})[0])))
simple("subtitle-add", lambda: expect(streams(subtitled())[1].count("subtitle") == 1))
simple("subtitle-extract", lambda: expect("Sweep words" in text(tool("subtitle-extract", [subtitled()], "srt")[0])))


@check("pdf-repair")
def _():
    cut = Path(tempfile.mkdtemp(dir=work)) / "cut.pdf"
    whole = two.read_bytes()
    cut.write_bytes(whole[: whole.rindex(b"xref")])
    out = PdfReader(tool("pdf-repair", [cut])[0])
    expect(len(out.pages) == 3 and "Gamma" in out.pages[2].extract_text())


registry = json.loads((Path(__file__).parent.parent / "apps/studio/src/toolRegistry.json").read_text())
results = {}
for entry in registry:
    name = entry["id"]
    if name not in checks:
        results[name] = "NOT COVERED"
        continue
    current = name
    try:
        checks[name]()
        results[name] = "pass"
    except Exception as error:  # report every failure, keep going
        results[name] = f"FAIL: {error}".replace("\n", " ")[:220]

# Damaged and empty input must be refused without writing anything.
refusals = {}
empty = src / "empty.bin"
for entry in registry:
    name = entry["id"]
    formats = entry.get("input_formats") or []
    if name in ("checksum", "file-hashes", "duplicates", "file-compare", "batch-rename", "file-report", "file-split", "base64", "qr-create") or not formats:
        continue
    first = formats[0].replace("jpeg", "jpg")
    if first == "any_regular_file":
        continue
    bad = src / f"broken.{first}"
    bad.write_bytes(b"\x00\x01not really")
    if name == "video-add-audio":
        command = ["tool", name, bad, tone]
    elif name.startswith("pdf-") and name != "pdf-repair":
        command = ["pdf", "compress", bad]
    elif run("tool", "--list").stdout.find(f"\n{name} ") >= 0:
        command = ["tool", name, bad]
    else:
        command = ["convert", bad, "--to", "png"]
    out = Path(tempfile.mkdtemp(dir=work))
    done = run(*command, "--output-dir", out)
    written = list(out.iterdir())
    crashed = done.returncode < 0 or "panicked" in done.stderr
    tolerant = name in ("text-encoding", "csv-merge", "csv-split", "csv-clean", "sheet-edit", "archive-test", "file-join", "hash-verify", "document-convert", "document-merge", "sheet-convert", "sheet-merge", "data-format", "data-convert")
    if crashed:
        refusals[name] = "FAIL: crashed"
    elif done.returncode == 0 and written and not tolerant:
        refusals[name] = f"FAIL: accepted {bad.name}"
    elif done.returncode != 0 and written:
        refusals[name] = "FAIL: left output after an error"
    else:
        refusals[name] = "pass"

# Three files at once, then three of which one is damaged: the others must still
# be saved, the damaged one named, and the exit code must say that not all worked.
ONE_FILE = "takes one file"
NO_BATCH = {
    "split": ONE_FILE, "animation": ONE_FILE, "file-split": ONE_FILE, "pdf-split": ONE_FILE, "pdf-images": ONE_FILE,
    "pdf-rotate": ONE_FILE, "pdf-compress": ONE_FILE, "pdf-properties": ONE_FILE, "pdf-protect": ONE_FILE,
    "pdf-unlock": ONE_FILE, "pdf-number": ONE_FILE, "pdf-header-footer": ONE_FILE, "pdf-watermark": ONE_FILE,
    "pdf-image-watermark": ONE_FILE, "pdf-sign": ONE_FILE, "pdf-fill": ONE_FILE, "pdf-redact": ONE_FILE,
    "pdf-resize": ONE_FILE, "metadata": ONE_FILE, "palette": ONE_FILE,
    "pdf-organize": "makes one PDF from all", "pdf-extract": "makes one PDF from all", "images-pdf": "makes one PDF from all",
    "archive-create": "makes one archive from all", "file-join": "takes the parts of one file", "hash-verify": "reads one list",
    "qr-create": "reads one list", "barcode-create": "reads one list",
}
ONE_REPORT = ("archive-test", "file-hashes", "qr-read", "barcode-read", "file-report")
# Any bytes are valid input for these, so nothing counts as damaged.
ANY_BYTES = ("base64", "csv-clean", "sheet-convert", "sheet-edit", "archive-test", "file-hashes", "file-report")


def batch(name):
    a = single[name]
    at = next(i for i, part in enumerate(a) if isinstance(part, Path))

    def three(broken):
        folder = Path(tempfile.mkdtemp(dir=work))
        files = [folder / f"{stem}{a[at].suffix}" for stem in ("first", "second", "third")]
        for file in files:
            damaged = broken and file.stem == "second"
            file.write_bytes(b"\x00\x01not really" if damaged else a[at].read_bytes())
        before = snapshot(folder)
        out = Path(tempfile.mkdtemp(dir=work))
        done = run(*a[:at], *files, *a[at + 1:], "--output-dir", out)
        assert snapshot(folder) == before, "an original changed"
        assert "panicked" not in done.stderr and done.returncode >= 0, "crashed"
        return done, sorted(p.name for p in out.iterdir())

    done, made = three(False)
    assert done.returncode == 0, (done.stderr or done.stdout).strip()[-200:]
    if name in ONE_REPORT:
        assert len(made) == 1, f"three files made {made}"
    else:
        for stem in ("first", "second", "third"):
            assert [n for n in made if n.startswith(stem)], f"nothing for {stem}: {made}"
    done, made = three(True)
    if name in ANY_BYTES:
        assert done.returncode == 0 and made, "refused valid input"
        return
    assert done.returncode != 0, "a damaged file was not reported"
    said = done.stdout + done.stderr
    assert "second" in said, f"the damaged file is not named: {said[-200:]}"
    if name in ONE_REPORT:
        assert len(made) == 1, f"no report for the other files: {made}"
    else:
        for stem in ("first", "third"):
            assert [n for n in made if n.startswith(stem)], f"{stem} was lost to a damaged file: {made}"
        assert not [n for n in made if n.startswith("second")], f"output from a damaged file: {made}"


def batch_result(name):
    if name in NO_BATCH:
        return "n/a: " + NO_BATCH[name]
    if name not in single:
        return "n/a: works on several files together" if results[name] == "pass" else "not run"
    try:
        batch(name)
        return "pass"
    except Exception as error:  # report every failure, keep going
        return f"FAIL: {error}".replace("\n", " ")[:260]


with ThreadPoolExecutor(3) as pool:
    batches = dict(zip(results, pool.map(batch_result, results)))

if args.edges:
    for entry in registry:
        formats = entry.get("input_formats") or []
        if not formats or formats[0] == "any_regular_file" or entry["id"] == "qr-create":
            continue
        nothing = Path(tempfile.mkdtemp(dir=work)) / f"empty.{formats[0].replace('jpeg', 'jpg')}"
        nothing.write_bytes(b"")
        name = entry["id"]
        if name.startswith("pdf-") and name != "pdf-repair":
            command = ["pdf", "compress", nothing]
        elif run("tool", "--list").stdout.find(f"\n{name} ") >= 0:
            command = ["tool", name, *([nothing, tone] if name == "video-add-audio" else [nothing])]
        else:
            command = ["convert", nothing, "--to", "png"]
        out = Path(tempfile.mkdtemp(dir=work))
        done = run(*command, "--output-dir", out)
        if done.returncode < 0 or "panicked" in done.stderr:
            edge_failures.append(f"empty input crashed: {name}")
        # An empty text file is a valid one, and the archive check reports the damage.
        elif done.returncode == 0 and name not in ("archive-create", "base64", "text-encoding", "archive-test"):
            edge_failures.append(f"empty input accepted: {name} wrote {[p.name for p in out.iterdir()]}")
changed = [p.name for p, digest in originals.items() if hashlib.sha256(p.read_bytes()).hexdigest() != digest]
version = run("--version").stdout.strip()
passed = sum(v == "pass" for v in results.values())
print(f"{version}: {passed} of {len(results)} tools passed")
for name, value in results.items():
    if value != "pass":
        print(f"  {name}: {value}")
bad_inputs = {k: v for k, v in refusals.items() if v != "pass"}
print(f"damaged input: {len(refusals) - len(bad_inputs)} of {len(refusals)} handled")
for name, value in bad_inputs.items():
    print(f"  {name}: {value}")
batch_problems = {k: v for k, v in batches.items() if v.startswith("FAIL")}
print(f"three files at once: {sum(v == 'pass' for v in batches.values())} tools passed, {len(batch_problems)} failed")
for name, value in batch_problems.items():
    print(f"  {name}: {value}")
print("originals unchanged" if not changed else f"ORIGINALS CHANGED: {changed}")

if args.edges:
    print(f"edge cases: {edge_runs} commands repeated and locked, {len(edge_failures)} problems")
    for line in edge_failures:
        print(f"  {line}")
if args.markdown:
    rows = "\n".join(f"| `{n}` | {v} | {refusals.get(n, 'n/a')} | {batches[n]} |" for n, v in results.items())
    Path(args.markdown).write_text(
        f"{version} on {platform.platform()}\n\n| Tool | Valid input | Damaged input | Three files at once |\n| --- | --- | --- | --- |\n{rows}\n", encoding="utf-8")
sys.exit(1 if passed != len(results) or bad_inputs or changed or batch_problems or edge_failures else 0)
