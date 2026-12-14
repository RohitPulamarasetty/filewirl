#!/usr/bin/env python3
"""Mutation-fuzz Filewirl's file tools with damaged and hostile input.

    fuzz-inputs.py --engine PATH [--rounds 30] [--seed 1] [--only NAME] [--keep DIR]

For each seed file (a valid file of one format, made here with Pillow, pypdf,
zipfile, tarfile, wave and plain text) it writes `--rounds` mutated copies:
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
    ("qr.png", png((120, 120)), [("tool:qr-read", "txt")]),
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engine", required=True)
    ap.add_argument("--rounds", type=int, default=30)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--timeout", type=float, default=30)
    ap.add_argument("--only")
    ap.add_argument("--keep", help="copy every defect's input into this folder")
    args = ap.parse_args()
    rng = random.Random(args.seed)
    runs = refused = ok = 0
    defects = []
    started = time.time()
    with tempfile.TemporaryDirectory(prefix="fuzz-") as tmp:
        tmp = Path(tmp)
        for name, seed, tools in SEEDS:
            if args.only and args.only not in name:
                continue
            for n in range(args.rounds):
                case = tmp / f"{name}-{n}"
                (case / "in").mkdir(parents=True)
                (case / "out").mkdir()
                source = case / "in" / name
                mutated = seed if n == 0 else mutate(seed, rng)
                source.write_bytes(mutated)
                before = digest(source)
                for tool, to in tools:
                    for stale in (case / "out").iterdir():
                        raise SystemExit(f"output folder not empty before run: {stale}")
                    cmd = command(args.engine, tool, to, source, case / "out")
                    runs += 1
                    why = None
                    try:
                        done = subprocess.run(cmd, capture_output=True, timeout=args.timeout, env={**os.environ, "RUST_BACKTRACE": "0"})
                    except subprocess.TimeoutExpired:
                        why = f"hang (>{args.timeout}s)"
                        done = None
                    if done is not None:
                        err = done.stderr.decode("utf-8", "replace")
                        out = done.stdout.decode("utf-8", "replace")
                        if done.returncode < 0:
                            why = f"killed by signal {-done.returncode}"
                        elif done.returncode == 101 or "panicked at" in err or "panicked at" in out:
                            why = "panic"
                        failed = '"event":"failed"' in out or done.returncode != 0
                        informational = tool.startswith("cli:")
                        left = [p.name for p in (case / "out").rglob("*")]
                        if why is None and failed and left:
                            why = f"failed but left output {left[:3]}"
                        if why is None and not informational and not failed and not left and '"event":"completed"' not in out:
                            why = "no result and no failure event"
                        if why is None:
                            refused += failed
                            ok += not failed
                    if why is None and digest(source) != before:
                        why = "input file was modified"
                    if why:
                        defects.append((name, n, tool, to, why))
                        if args.keep:
                            keep = Path(args.keep)
                            keep.mkdir(parents=True, exist_ok=True)
                            (keep / f"{name}.{n}.{tool.replace(':', '_')}.bin").write_bytes(mutated)
                    for p in sorted((case / "out").rglob("*"), reverse=True):
                        p.unlink() if p.is_file() or p.is_symlink() else p.rmdir()
    print(f"{runs} runs in {time.time() - started:.0f}s: {ok} converted, {refused} refused cleanly, {len(defects)} defects (seed {args.seed}, {args.rounds} rounds per seed)")
    for d in defects[:50]:
        print("DEFECT", *d)
    sys.exit(1 if defects else 0)


if __name__ == "__main__":
    main()
