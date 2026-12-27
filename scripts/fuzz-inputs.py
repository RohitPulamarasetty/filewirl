#!/usr/bin/env python3
"""Mutation-fuzz Filewirl's file tools with damaged and hostile input.

    fuzz-inputs.py --engine PATH [--rounds 30] [--seed 1] [--jobs 2] [--only NAME] [--keep DIR]

For each seed file (a valid file of one format, made here with Pillow, pypdf,
zipfile, tarfile, wave and plain text, or taken from the test fixtures) it writes `--rounds` mutated copies:
bit flips, byte runs overwritten, truncation, a chunk duplicated, a header
overwritten with 0x00 or 0xFF, and extreme-length fields. Each copy is run
through the tool(s) that read that format, as the CLI does for Studio.

A run is a DEFECT when any of these happen:
  * the process dies from a signal (crash, abort, out of memory kill);
  * it exits with Rust's panic status (101) or prints "panicked at";
  * it does not finish within `--timeout` seconds (a hang);
  * it fails but leaves a file or folder in the output folder (half output);
  * the mutated input file changed (originals must never be touched).
A clean refusal (a `failed` event with a message) is the expected outcome and
is not a defect. This does not prove absence of bugs; it is evidence for the
crash, hang and clean-up claims only, for the seeds listed below.
"""
import argparse
import concurrent.futures
import hashlib
import io
import json
import os
import random
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import wave
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw
from pypdf import PdfWriter


def png(size=(64, 48)):
    img = Image.new("RGB", size, (200, 40, 40))
    ImageDraw.Draw(img).rectangle((8, 8, 40, 30), fill=(20, 90, 200))
    b = io.BytesIO()
    img.save(b, "PNG")
    return b.getvalue()


def image(fmt, **kw):
    img = Image.new("RGB", (64, 48), (30, 160, 90))
    ImageDraw.Draw(img).ellipse((10, 6, 50, 40), fill=(250, 220, 10))
    b = io.BytesIO()
    img.save(b, fmt, **kw)
    return b.getvalue()


def pdf(pages=3):
    w = PdfWriter()
    for _ in range(pages):
        w.add_blank_page(width=300, height=300)
    b = io.BytesIO()
    w.write(b)
    return b.getvalue()


def zipped(files):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(name, data)
    return b.getvalue()


def tgz():
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w:gz") as t:
        for name, data in {"a.txt": b"hello" * 50, "d/b.txt": b"world" * 80}.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            t.addfile(info, io.BytesIO(data))
    return b.getvalue()


def wav():
    b = io.BytesIO()
    with wave.open(b, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(8000)
        w.writeframes(struct.pack("<800h", *[(i * 37) % 2000 - 1000 for i in range(800)]))
    return b.getvalue()


DOCX = zipped({
    "[Content_Types].xml": '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
    "_rels/.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
    "word/document.xml": '<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Hello fuzz</w:t></w:r></w:p></w:body></w:document>',
})

REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
PKG = "http://schemas.openxmlformats.org/package/2006"


def office(main_type, main, parts):
    """A small Office package: `parts` maps a path to its XML."""
    head = '<?xml version="1.0"?>'
    return zipped({
        "[Content_Types].xml": f'{head}<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{main}" ContentType="application/vnd.openxmlformats-officedocument.{main_type}.main+xml"/></Types>',
        "_rels/.rels": f'{head}<Relationships xmlns="{PKG}/relationships"><Relationship Id="r1" Type="{REL}/officeDocument" Target="{main}"/></Relationships>',
        **{name: head + xml for name, xml in parts.items()},
    })


XLSX = office("spreadsheetml.sheet", "xl/workbook.xml", {
    "xl/workbook.xml": f'<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{REL}"><sheets><sheet name="One" sheetId="1" r:id="r1"/></sheets></workbook>',
    "xl/_rels/workbook.xml.rels": f'<Relationships xmlns="{PKG}/relationships"><Relationship Id="r1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>',
    "xl/worksheets/sheet1.xml": '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Name</t></is></c><c r="B1"><v>2</v></c></row><row r="2"><c r="A2"><v>45000.5</v></c><c r="C2" t="b"><v>1</v></c></row></sheetData></worksheet>',
})
PPTX = office("presentationml.presentation", "ppt/presentation.xml", {
    "ppt/presentation.xml": f'<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="{REL}"><p:sldIdLst><p:sldId id="256" r:id="r1"/></p:sldIdLst></p:presentation>',
    "ppt/_rels/presentation.xml.rels": f'<Relationships xmlns="{PKG}/relationships"><Relationship Id="r1" Type="{REL}/slide" Target="slides/slide1.xml"/></Relationships>',
    "ppt/slides/slide1.xml": '<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>Hello slide</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>',
})
EPUB = zipped({
    "mimetype": "application/epub+zip",
    "META-INF/container.xml": '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>',
    "book.opf": '<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Book</dc:title></metadata><manifest><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>',
    "c1.xhtml": '<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>One</h1><p>Text <i>here</i></p></body></html>',
})


def text_pdf():
    """Pages with drawn text, a form field, a note and an outline, uncompressed so mutations reach them."""
    stream = b"BT /F1 24 Tf 40 200 Td (Hello fuzz) Tj 0 -30 Td [(Se) -120 (cond)] TJ ET 0.5 g 20 20 100 50 re f"
    objects = [
        b"<</Type/Catalog/Pages 2 0 R/AcroForm<</Fields[6 0 R]/DA(/F1 12 Tf 0 g)/DR<</Font<</F1 5 0 R>>>>>>/Outlines 8 0 R>>",
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>/Annots[6 0 R 7 0 R]>>",
        b"<</Length %d>>stream\n" % len(stream) + stream + b"\nendstream",
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>",
        b"<</Type/Annot/Subtype/Widget/FT/Tx/T(name)/V(value)/Rect[40 100 200 120]/P 3 0 R>>",
        b"<</Type/Annot/Subtype/Text/Contents(note)/Rect[10 10 30 30]/P 3 0 R>>",
        b"<</Type/Outlines/First 9 0 R/Last 9 0 R/Count 1>>",
        b"<</Title(Start)/Parent 8 0 R/Dest[3 0 R/Fit]>>",
    ]
    out, offsets = b"%PDF-1.7\n", []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj" % number + body + b"endobj\n"
    table = b"".join(b"%010d 00000 n \n" % o for o in offsets)
    return out + b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1) + table + b"trailer<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % (len(objects) + 1, len(out))


FIXTURES = Path(__file__).resolve().parent.parent / "crates/core/tests/fixtures"


def fixture(path):
    return (FIXTURES / path).read_bytes()


# (seed name, bytes, [(tool, --to or None, options)])
SEEDS = [
    ("png.png", png(), [("convert", "jpg"), ("cli:inspect", None), ("cli:metadata", None), ("cli:palette", None)]),
    ("jpeg.jpg", image("JPEG", quality=85), [("convert", "png"), ("cli:inspect", None), ("cli:metadata", None)]),
    ("gif.gif", image("GIF"), [("convert", "png"), ("cli:animation-info", None)]),
    ("webp.webp", image("WEBP", lossless=True), [("convert", "png")]),
    ("tiff.tiff", image("TIFF"), [("convert", "png")]),
    ("bmp.bmp", image("BMP"), [("convert", "png")]),
    ("ico.ico", image("ICO", sizes=[(32, 32)]), [("convert", "png")]),
    ("doc.pdf", pdf(), [("tool:pdf-text", "txt"), ("tool:pdf-crop", None)]),
    ("doc.docx", DOCX, [("tool:document-convert", "txt"), ("tool:document-convert", "pdf")]),
    ("a.zip", zipped({"a.txt": b"x" * 500, "d/b.txt": b"y" * 900}), [("tool:archive-extract", None), ("tool:archive-test", "txt"), ("tool:archive-convert", "7z")]),
    ("a.tar.gz", tgz(), [("tool:archive-extract", None), ("tool:archive-test", "txt")]),
    ("data.csv", b"a,b,c\n1,2,3\n4,5,\"six\"\n" * 20, [("tool:csv-clean", "csv"), ("tool:sheet-convert", "xlsx"), ("tool:data-convert", "json")]),
    ("data.json", b'{"a":[1,2,{"b":null}],"c":"d"}', [("tool:data-convert", "yaml"), ("tool:data-format", None)]),
    ("data.yaml", b"a:\n  - 1\n  - b: 2\nc: d\n", [("tool:data-convert", "json")]),
    ("data.toml", b'[t]\na = 1\nb = "x"\n', [("tool:data-convert", "json")]),
    ("data.xml", b'<r><a x="1">t</a><b/></r>', [("tool:data-convert", "json"), ("tool:data-format", None)]),
    ("notes.md", b"# Title\n\nSome *text* and a [link](http://x).\n" * 5, [("tool:document-convert", "html"), ("tool:document-convert", "docx")]),
    ("page.html", b"<html><body><h1>Hi</h1><p>x<b>y</b></p></body></html>", [("tool:document-convert", "md")]),
    ("sound.wav", wav(), [("tool:audio-convert", "flac")]),
    ("text.txt", "caf\u00e9 text\r\nline2\n".encode("latin-1"), [("tool:text-encoding", None)]),
    ("qr.png", png((120, 120)), [("tool:qr-read", "txt"), ("tool:barcode-read", "txt")]),
    ("text.pdf", text_pdf(), [("tool:pdf-text", "md"), ("tool:pdf-sheets", None), ("tool:pdf-repair", None), ("tool:document-convert", "docx")]),
    ("picture.svg", b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30" viewBox="0 0 40 30"><defs><linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient></defs><path d="M2 2 L30 4 C9 9 8 8 20 28 Z" fill="url(#g)"/><text x="4" y="20">hi</text></svg>', [("convert", "png")]),
    ("picture.avif", fixture("tiled.avif"), [("convert", "png"), ("cli:inspect", None), ("cli:metadata", None)]),
    ("place.avif", fixture("modern/gps.avif"), [("convert", "jpg"), ("cli:metadata", None)]),
    ("place.heic", fixture("modern/gps.heic"), [("convert", "png"), ("cli:inspect", None), ("cli:metadata", None)]),
    ("alpha.heic", fixture("modern/alpha.heic"), [("convert", "png")]),
    ("alpha.jp2", fixture("modern/alpha.jp2"), [("convert", "png")]),
    ("tiny.jxl", fixture("modern/tiny.jxl"), [("convert", "png")]),
    ("book.xlsx", XLSX, [("tool:sheet-convert", "csv"), ("tool:sheet-edit", "json")]),
    ("deck.pptx", PPTX, [("tool:slides-convert", "txt"), ("tool:office-media", None)]),
    ("book.epub", EPUB, [("tool:ebook-convert", "md")]),
    ("letter.rtf", b"{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}\\b Bold\\b0 text\\par{\\*\\hidden x}\\u233?\\'e9\\trowd\\cellx900 a\\cell\\row{\\pict\\pngblip 89504e47}}", [("tool:document-convert", "md"), ("tool:document-convert", "odt")]),
    ("words.srt", b"1\n00:00:01,000 --> 00:00:02,500\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\n<i>Two</i>\nlines\n", [("tool:subtitle-convert", "vtt"), ("tool:subtitle-convert", "ass")]),
    ("words.ass", b"[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Layer, Start, End, Style, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,{\\b1}Hi\\Nyou\n", [("tool:subtitle-convert", "srt")]),
    ("clip.mp4", fixture("codecs/h264-aac.mp4"), [("tool:video-mute", None), ("tool:media-strip", None)]),
    ("sound.ogg", fixture("vorbis/vorbis-stereo.ogg"), [("tool:audio-convert", "wav"), ("tool:audio-tags", None)]),
    ("sound.mkv", fixture("vorbis/vorbis-stereo.mkv"), [("tool:video-audio", "wav")]),
    ("a.7z", None, [("tool:archive-extract", None), ("tool:archive-test", "txt")]),
]


def mutate(data, rng):
    d = bytearray(data)
    kind = rng.choice(["flip", "run", "truncate", "dup", "zero_head", "ff_head", "extreme", "insert", "empty"])
    if kind == "empty":
        return b""
    if kind == "truncate":
        return bytes(d[: rng.randrange(0, max(1, len(d)))])
    if kind == "flip":
        for _ in range(rng.randrange(1, 12)):
            i = rng.randrange(len(d))
            d[i] ^= 1 << rng.randrange(8)
    elif kind == "run":
        i = rng.randrange(len(d))
        n = rng.randrange(1, 64)
        d[i : i + n] = bytes(rng.randrange(256) for _ in range(min(n, len(d) - i)))
    elif kind == "dup":
        i = rng.randrange(len(d))
        j = min(len(d), i + rng.randrange(1, 200))
        d[i:i] = d[i:j]
    elif kind == "zero_head":
        n = rng.randrange(1, min(48, len(d)) + 1)
        d[:n] = bytes(n)
    elif kind == "ff_head":
        n = rng.randrange(1, min(48, len(d)) + 1)
        d[:n] = b"\xff" * n
    elif kind == "extreme":
        # 32-bit fields set to the largest values: sizes, counts, offsets, dimensions.
        for _ in range(rng.randrange(1, 5)):
            i = rng.randrange(max(1, len(d) - 4))
            d[i : i + 4] = rng.choice([b"\xff\xff\xff\xff", b"\xff\xff\xff\x7f", b"\x00\x00\x00\x80"])
    elif kind == "insert":
        i = rng.randrange(len(d) + 1)
        d[i:i] = bytes(rng.randrange(256) for _ in range(rng.randrange(1, 40)))
    return bytes(d)


def command(engine, tool, to, source, out):
    if tool.startswith("cli:"):
        return [engine, tool[4:], str(source)]
    if tool == "convert":
        return [engine, "convert", "--to", to, "--output-dir", str(out), str(source)]
    name = tool.split(":", 1)[1]
    cmd = [engine, "tool", name]
    if to:
        cmd += ["--to", to]
    return cmd + ["--output-dir", str(out), str(source)]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(argv, limit):
    """Runs the engine; on a hang, TimeoutExpired.output says where it was stuck."""
    child = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env={**os.environ, "RUST_BACKTRACE": "0"})
    try:
        out, err = child.communicate(timeout=limit)
    except subprocess.TimeoutExpired:
        where = "no stack: only macOS has `sample`"
        if sys.platform == "darwin":
            try:
                where = subprocess.run(["/usr/bin/sample", str(child.pid), "1"], capture_output=True, text=True, timeout=20).stdout[:6000]
            except (OSError, subprocess.TimeoutExpired) as e:
                where = f"no stack: {e}"
        child.kill()
        child.communicate()
        raise subprocess.TimeoutExpired(argv, limit, output=where) from None
    return subprocess.CompletedProcess(argv, child.returncode, out, err)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engine", required=True)
    ap.add_argument("--rounds", type=int, default=30)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--timeout", type=float, default=30)
    ap.add_argument("--jobs", type=int, default=2, help="how many damaged files to try at once")
    ap.add_argument("--only")
    ap.add_argument("--keep", help="copy every defect's input into this folder")
    args = ap.parse_args()
    rng = random.Random(args.seed)
    runs = refused = ok = 0
    defects, stacks = [], []
    started = time.time()

    def attempt(tmp, name, n, mutated, tools):
        """One damaged file through each of its tools: [(tool, to, why, refused)]."""
        case = tmp / f"{name}-{n}"
        (case / "in").mkdir(parents=True)
        (case / "out").mkdir()
        source = case / "in" / name
        source.write_bytes(mutated)
        before = digest(source)
        results = []
        for tool, to in tools:
            for stale in (case / "out").iterdir():
                raise SystemExit(f"output folder not empty before run: {stale}")
            why, failed = None, False
            try:
                done = run(command(args.engine, tool, to, source, case / "out"), args.timeout)
            except subprocess.TimeoutExpired as late:
                why = f"hang (>{args.timeout}s)"
                stacks.append(f"{name} {n} {tool}\n{late.output}")
            else:
                err = done.stderr.decode("utf-8", "replace")
                out = done.stdout.decode("utf-8", "replace")
                if done.returncode < 0:
                    why = f"killed by signal {-done.returncode}"
                elif done.returncode == 101 or "panicked at" in err or "panicked at" in out:
                    why = "panic: " + " ".join((err + out).split("panicked at", 1)[-1].split())[:160]
                failed = '"event":"failed"' in out or done.returncode != 0
                informational = tool.startswith("cli:")
                left = [p.name for p in (case / "out").rglob("*")]
                if why is None and failed and left:
                    why = f"failed but left output {left[:3]}"
                if why is None and not informational and not failed and not left and '"event":"completed"' not in out:
                    why = "no result and no failure event"
            if why is None and digest(source) != before:
                why = "input file was modified"
            results.append((tool, to, why, failed))
            for p in sorted((case / "out").rglob("*"), reverse=True):
                p.unlink() if p.is_file() or p.is_symlink() else p.rmdir()
        source.unlink()
        return results

    with tempfile.TemporaryDirectory(prefix="fuzz-") as tmp:
        tmp = Path(tmp)
        (tmp / "plain.txt").write_text("hello " * 90)
        subprocess.run([args.engine, "tool", "archive-create", "--to", "7z", "--output-dir", str(tmp), str(tmp / "plain.txt")], check=True, capture_output=True)
        made = next(tmp.glob("*.7z")).read_bytes()
        cases = []
        for name, seed, tools in SEEDS:
            if args.only and args.only not in name:
                continue
            seed = seed or made
            cases += [(name, n, seed if n == 0 else mutate(seed, rng), tools) for n in range(args.rounds)]
        # The mutations are drawn first and in order, so a seed gives the same files however many run at once.
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            for (name, n, mutated, _), results in zip(cases, pool.map(lambda c: attempt(tmp, *c), cases)):
                for tool, to, why, failed in results:
                    runs += 1
                    if why is None:
                        refused += failed
                        ok += not failed
                        if n == 0 and failed:
                            print(f"note: {name} is refused by {tool} on this computer even undamaged")
                        continue
                    defects.append((name, n, tool, to, why))
                    if args.keep:
                        keep = Path(args.keep)
                        keep.mkdir(parents=True, exist_ok=True)
                        (keep / f"{name}.{n}.{tool.replace(':', '_')}.bin").write_bytes(mutated)
    print(f"{runs} runs in {time.time() - started:.0f}s: {ok} converted, {refused} refused cleanly, {len(defects)} defects (seed {args.seed}, {args.rounds} rounds per seed)")
    for d in defects[:50]:
        print("DEFECT", *d)
    for stack in stacks[:5]:
        print("STUCK", stack)
    sys.exit(1 if defects else 0)


if __name__ == "__main__":
    main()
