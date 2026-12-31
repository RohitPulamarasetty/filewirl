#!/usr/bin/env python3
"""Open files the way other programs really write them.

    check-file-variants.py ENGINE [--only TEXT]

Documents, sheets, data, text, archives, PDFs, sound and video, each in the
unusual but valid forms people have on disk. Every file is made here by a
library that is not Filewirl's, and the result is read back and compared.
Prints one line for each file and ends with 1 when a valid one is refused or
comes out wrong.
"""
import argparse, bz2, gzip, io, json, lzma, math, os, subprocess, sys, tarfile, tempfile, zipfile
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
from pathlib import Path

import av
import docx
import numpy as np
import openpyxl
import pptx
import py7zr
from PIL import Image
from pypdf import PdfReader, PdfWriter
from pypdf.generic import ArrayObject, DecodedStreamObject, DictionaryObject, FloatObject, NameObject, NumberObject, TextStringObject

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("engine")
parser.add_argument("--only", default="")
parser.add_argument("--jobs", type=int, default=min(4, os.cpu_count() or 2))
args = parser.parse_args()
work = Path(tempfile.mkdtemp(prefix="filewirl-variants-"))
cases = []


def case(name):
    def wrap(f):
        if args.only in name:
            cases.append((name, f))
        return f
    return wrap


def expect(ok, message="unexpected output"):
    if not ok:
        raise AssertionError(message)


def run(*a):
    out = Path(tempfile.mkdtemp(dir=work))
    done = subprocess.run([args.engine, *map(str, a), "--output-dir", str(out)], capture_output=True, text=True, encoding="utf-8", timeout=170)
    if done.returncode:
        raise AssertionError("refused: " + (done.stderr or done.stdout).strip()[:230])
    return sorted(p for p in out.rglob("*") if p.is_file())


def tool(name, inputs, to=None, **options):
    a = ["tool", name, *(inputs if isinstance(inputs, list) else [inputs])]
    if to:
        a += ["--to", to]
    if options:
        a += ["--options", json.dumps(options)]
    return run(*a)


def text(path):
    return Path(path).read_bytes().decode("utf-8-sig")


def put(name, data):
    path = Path(tempfile.mkdtemp(dir=work)) / name
    path.write_bytes(data if isinstance(data, bytes) else data.encode("utf-8"))
    return path


def saved(name, write):
    path = Path(tempfile.mkdtemp(dir=work)) / name
    write(path)
    return path


# Text and data -------------------------------------------------------------
SAMPLE = "name,qty\nCafé,2\nŁódź,3\n"
for label, codec, mark in [("utf8", "utf-8", b""), ("utf8-bom", "utf-8", b"\xef\xbb\xbf"), ("utf16le-bom", "utf-16-le", b"\xff\xfe"), ("utf16be-bom", "utf-16-be", b"\xfe\xff")]:
    @case(f"csv-{label}")
    def _(codec=codec, mark=mark):
        rows = json.loads(text(tool("sheet-convert", put("t.csv", mark + SAMPLE.encode(codec)), "json")[0]))
        expect("Café" in json.dumps(rows, ensure_ascii=False) and "Łódź" in json.dumps(rows, ensure_ascii=False), rows)

    @case(f"json-{label}")
    def _(codec=codec, mark=mark):
        got = json.loads(text(tool("data-format", put("t.json", mark + '{"a":"Café"}'.encode(codec)), pretty=True)[0]))
        expect(got == {"a": "Café"}, got)

    @case(f"text-to-pdf-{label}")
    def _(codec=codec, mark=mark):
        got = PdfReader(tool("document-convert", put("t.txt", mark + "Café line\n".encode(codec)), "pdf")[0]).pages[0].extract_text()
        expect("Café line" in got, got)

    @case(f"srt-{label}")
    def _(codec=codec, mark=mark):
        got = text(tool("subtitle-convert", put("t.srt", mark + "1\r\n00:00:01,000 --> 00:00:02,000\r\nCafé\r\n\r\n".encode(codec)), "vtt")[0])
        expect("Café" in got and "00:00:01.000" in got, got)


@case("csv-cp1252")
def _():
    got = text(tool("sheet-convert", put("t.csv", "name,qty\nCafé,2\n".encode("cp1252")), "json")[0])
    expect("Café" in got, got)


for label, data in {
    "semicolon": "name;qty\nA;1,5\nB;2,5\n", "tab-in-csv": "name\tqty\nA\t1\n", "pipe": "name|qty\nA|1\nB|2\n",
    "cr-only": "name,qty\rA,1\rB,2\r", "quoted-newline": 'name,qty\n"A\nA",1\n', "uneven-rows": "name,qty\nA\nB,2,extra\n",
    "no-final-newline": "name,qty\nA,1", "sep-line": "sep=;\nname;qty\nA;1\n", "stray-quote": 'name,qty\n5" pipe A,1\n',
}.items():
    @case(f"csv-{label}")
    def _(data=data):
        book = openpyxl.load_workbook(tool("sheet-convert", put("t.csv", data), "xlsx")[0]).active
        rows = [[c for c in r if c is not None] for r in book.iter_rows(values_only=True)]
        expect(rows[0][:2] == ["name", "qty"] and "A" in str(rows[1][0]), rows)


@case("csv-wide-2000-columns")
def _():
    data = ",".join(f"c{i}" for i in range(2000)) + "\n" + ",".join("1" * 2000) + "\n"
    expect(openpyxl.load_workbook(tool("sheet-convert", put("t.csv", data), "xlsx")[0]).active.max_column == 2000)


for label, data, want in [
    ("json-big-integer", '{"id":12345678901234567890123}', "12345678901234567890123"), ("json-exponent", '{"v":1e400}', "1e"),
    ("json-duplicate-keys", '{"a":1,"a":2}', '"a"'), ("json-top-level-string", '"hello"', "hello"),
    ("json-deep-200", "[" * 200 + "1" + "]" * 200, "1"), ("json-escapes", '{"a":"\\ud83c\\udf88"}', "🎈"),
]:
    @case(label)
    def _(data=data, want=want):
        got = text(tool("data-format", put("t.json", data), pretty=True)[0])
        expect(want in got or "\\ud83c" in got, got[:200])


for label, name, data, want in [
    ("yaml-anchors", "t.yaml", "base: &b {x: 1}\nuse:\n  <<: *b\n  y: 2\n", '"y": 2'), ("yaml-several-documents", "t.yml", "---\na: 1\n---\na: 2\n", "2"),
    ("yaml-dates", "t.yaml", "d: 2024-01-02\nn: 012\n", "2024-01-02"), ("yaml-tags", "t.yaml", "a: !!str 12\nb: !custom x\n", '"12"'),
    ("toml-dates", "t.toml", "d = 2024-01-02T03:04:05Z\n[a.b]\nc = 1\n", "2024-01-02"),
    ("xml-namespaces", "t.xml", '<?xml version="1.0"?><a:r xmlns:a="u:x"><a:i k="1">v</a:i><!-- c --><b><![CDATA[<raw>]]></b></a:r>', "<raw>"),
    ("xml-doctype", "t.xml", '<?xml version="1.0"?><!DOCTYPE r [<!ENTITY n "v1">]><r><i>&n;</i></r>', "v1"),
    ("xml-latin1", "t.xml", '<?xml version="1.0" encoding="ISO-8859-1"?><r><i>Café</i></r>'.encode("latin-1"), "Café"),
    ("jsonl-blank-lines", "t.jsonl", '{"a":1}\n\n{"a":2}\n', "2"),
]:
    @case(label)
    def _(name=name, data=data, want=want):
        got = text(tool("data-convert", put(name, data), "json")[0])
        expect(want in got, got[:200])


# Sheets --------------------------------------------------------------------
def book(change):
    def write(path):
        w = openpyxl.Workbook()
        w.active.append(["name", "qty"])
        w.active.append(["A", 1])
        change(w)
        w.save(path)
    return write


def merged(w):
    w.active["A4"] = "wide"
    w.active.merge_cells("A4:B4")


def dates(w):
    import datetime
    w.active["C2"] = datetime.datetime(2024, 2, 29, 13, 30)
    w.active["D2"] = datetime.date(1899, 12, 31)
    w.active["E2"] = 0.5
    w.active["E2"].number_format = "0%"


def hidden(w):
    w.create_sheet("Second")["A1"] = "two"
    w["Second"].sheet_state = "hidden"
    w.create_chartsheet("Chart")


def far(w):
    w.active["B1048576"] = "stray"


for label, change in {"plain": lambda w: None, "merged": merged, "dates": dates, "hidden-and-chart": hidden, "stray-last-row": far, "sheet-name-odd": lambda w: setattr(w.active, "title", "Q1 'café' & <x>")}.items():
    @case(f"xlsx-{label}")
    def _(label=label, change=change):
        got = "".join(text(p) for p in tool("sheet-convert", saved("t.xlsx", book(change)), "csv"))
        expect("name,qty" in got and "A,1" in got, got[:200])
        if label == "dates":
            expect("2024-02-29" in got, got[:200])


@case("xlsx-formula-without-value")
def _():
    got = "".join(text(p) for p in tool("sheet-convert", saved("t.xlsx", book(lambda w: w.active.append(["sum", "=B2*2"]))), "csv"))
    expect("sum" in got, got)


# Documents -----------------------------------------------------------------
def document(change):
    def write(path):
        d = docx.Document()
        d.add_heading("Title words", 1)
        d.add_paragraph("Body words")
        change(d)
        d.save(path)
    return write


def table(d):
    t = d.add_table(2, 2)
    t.cell(0, 0).text = "cell"
    t.cell(0, 0).merge(t.cell(0, 1))
    t.cell(1, 1).add_table(1, 1).cell(0, 0).text = "inner"


def picture(kind, mode="RGB"):
    def add(d):
        data = io.BytesIO()
        Image.new(mode, (40, 30)).save(data, kind)
        d.add_picture(data)
    return add


def many(d):
    for n in range(3000):
        d.add_paragraph(f"Line {n} of a long report with some words in it.")


for label, change in {"plain": lambda d: None, "nested-table": table, "png": picture("PNG"), "bmp": picture("BMP"), "tiff": picture("TIFF"), "gif": picture("GIF", "P"), "grey-alpha-png": picture("PNG", "LA"), "long": many, "scripts": lambda d: d.add_paragraph("العربية עברית 日本語 हिन्दी 🎈")}.items():
    for to in ["pdf", "odt", "html", "md"]:
        @case(f"docx-{label}-to-{to}")
        def _(change=change, to=to, label=label):
            made = tool("document-convert", saved("t.docx", document(change)), to)
            if to == "pdf":
                got = "".join(p.extract_text() for p in PdfReader(made[0]).pages)
            elif to == "odt":
                got = zipfile.ZipFile(made[0]).read("content.xml").decode()
            else:
                got = next(text(p) for p in made if p.suffix in (".html", ".md"))
            expect("Title words" in got and "Body words" in got, got[:200])
            if label == "nested-table":
                expect("inner" in got, "the inner table is missing")
            if label == "long":
                expect("Line 2999" in got, "the end is missing")


for label, name, data, want in [
    ("html-fragment", "t.html", "<p>One<p>Two &amp; <b>bold</b><br>three<script>alert(1)</script>", "Two & "),
    ("html-latin1", "t.html", '<html><head><meta charset="iso-8859-1"></head><body>Café</body></html>'.encode("latin-1"), "Café"),
    ("html-meta-1252", "t.htm", '<meta http-equiv="Content-Type" content="text/html; charset=windows-1252"><p>\u201cq\u201d €</p>'.encode("cp1252"), "€"),
    ("html-unclosed-table", "t.html", "<table><tr><td>a<td>b<tr><td>c</table>tail", "tail"),
    ("rtf-unicode", "t.rtf", r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0 Arial;}}\f0 Caf\'e9 \u8364? end\par}", "Café € end"),
    ("rtf-cp1251", "t.rtf", r"{\rtf1\ansi\ansicpg1251{\fonttbl{\f0\fcharset204 Arial;}}\f0 \'cf\'f0\'e8\'e2\'e5\'f2\par}", "Привет"),
    ("md-table-and-code", "t.md", "# H\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\ncode here\n```\n- [x] done\n", "code here"),
    ("md-front-matter", "t.md", "---\ntitle: X\n---\n\nBody words\n", "Body words"),
    ("txt-nul-free-form-feed", "t.txt", "one\x0ctwo\n", "two"),
]:
    @case(label)
    def _(name=name, data=data, want=want):
        got = text(tool("document-convert", put(name, data), "txt" if not name.endswith("txt") else "html")[0])
        expect(want in got and "alert(1)" not in got, got[:200])


for kind in ["pptx"]:
    @case("pptx-notes-table-group")
    def _():
        def write(path):
            deck = pptx.Presentation()
            slide = deck.slides.add_slide(deck.slide_layouts[5])
            slide.shapes.title.text = "Deck title"
            slide.shapes.add_table(1, 1, 0, 0, 999999, 999999).table.cell(0, 0).text = "In a table"
            group = slide.shapes.add_group_shape()
            group.shapes.add_textbox(0, 0, 999999, 999999).text_frame.text = "In a group"
            slide.notes_slide.notes_text_frame.text = "Spoken words"
            deck.slides.add_slide(deck.slide_layouts[6])
            deck.save(path)
        got = text(tool("slides-convert", saved("t.pptx", write), "txt")[0])
        expect(all(w in got for w in ["Deck title", "In a table", "In a group", "Spoken words"]), got)


# Archives ------------------------------------------------------------------
def zipped(method=zipfile.ZIP_DEFLATED, names=("a.txt", "dir/ü.txt"), **more):
    def write(path):
        with zipfile.ZipFile(path, "w", method) as z:
            for n in names:
                z.writestr(n, "hello")
            z.comment = more.get("comment", b"")
    return write


for label, write in {
    "stored": zipped(zipfile.ZIP_STORED), "bzip2": zipped(zipfile.ZIP_BZIP2), "lzma": zipped(zipfile.ZIP_LZMA), "comment": zipped(comment=b"made by x"),
    "backslashes": zipped(names=("a.txt", "dir\\b.txt")), "5000-files": zipped(names=["a.txt"] + [f"d/{n}.txt" for n in range(5000)]),
    "same-name-twice": lambda p: zipped(names=("a.txt", "b/A.txt", "B/a.txt"))(p), "windows-names": zipped(names=("a.txt", "con.txt", "what?.txt", "end. ")),
}.items():
    @case(f"zip-{label}")
    def _(write=write, label=label):
        source = saved("t.zip", write)
        made = tool("archive-extract", source)
        expect(any(p.name == "a.txt" and p.read_text() == "hello" for p in made), [p.name for p in made][:9])
        expect(len(made) >= len(zipfile.ZipFile(source).namelist()), f"{len(made)} files came out")


@case("zip-data-descriptor-and-prefix")
def _():
    data = io.BytesIO()
    class Stream(io.RawIOBase):
        def writable(self): return True
        def write(self, b): data.write(b); return len(b)
    with zipfile.ZipFile(Stream(), "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("a.txt", "hello" * 100)
    expect(len(tool("archive-extract", put("t.zip", data.getvalue()))) == 1)


@case("zip-deflate64")
def _():
    # The same stream as Deflate for short data; only the number differs.
    data = bytearray(Path(saved("t.zip", zipped())).read_bytes())
    for mark, offset in [(b"PK\x03\x04", 8), (b"PK\x01\x02", 10)]:
        at = data.find(mark)
        while at >= 0:
            data[at + offset] = 9
            at = data.find(mark, at + 4)
    expect(len(tool("archive-extract", put("t.zip", bytes(data)))) == 2)


def tarred(mode, form):
    def write(path):
        with tarfile.open(path, mode, format=form) as t:
            for n in ["a.txt", "long/" + "x" * 90 + "/" + "y" * 90 + ".txt"]:
                info = tarfile.TarInfo(n)
                info.size = 5
                t.addfile(info, io.BytesIO(b"hello"))
    return write


for ext, mode in [("tar", "w"), ("tar.gz", "w:gz"), ("tgz", "w:gz"), ("tar.bz2", "w:bz2"), ("tar.xz", "w:xz")]:
    for label, form in [("gnu", tarfile.GNU_FORMAT), ("pax", tarfile.PAX_FORMAT)]:
        @case(f"{ext}-{label}")
        def _(ext=ext, mode=mode, form=form):
            expect(len(tool("archive-extract", saved(f"t.{ext}", tarred(mode, form)))) == 2)

for ext, pack in [("gz", gzip.compress), ("bz2", bz2.compress), ("xz", lzma.compress)]:
    @case(f"{ext}-two-streams")
    def _(ext=ext, pack=pack):
        made = tool("archive-extract", put(f"t.txt.{ext}", pack(b"hello ") + pack(b"again")))
        expect(made[0].read_bytes() == b"hello again", made[0].read_bytes())

for label, filters in {"lzma2": None, "copy": [{"id": py7zr.FILTER_COPY}], "bzip2": [{"id": py7zr.FILTER_BZIP2}], "deflate": [{"id": py7zr.FILTER_DEFLATE}], "bcj": [{"id": py7zr.FILTER_X86}, {"id": py7zr.FILTER_LZMA2, "preset": 6}], "delta": [{"id": py7zr.FILTER_DELTA}, {"id": py7zr.FILTER_LZMA2, "preset": 6}]}.items():
    @case(f"7z-{label}")
    def _(filters=filters):
        def write(path):
            with py7zr.SevenZipFile(path, "w", filters=filters) as z:
                z.writestr("hello", "a.txt")
        expect(tool("archive-extract", saved("t.7z", write))[0].read_text() == "hello")


# PDFs ----------------------------------------------------------------------
def pdf(pages=2, box=(612, 792), size=18, change=None, password=None, algorithm=None, **save):
    w = PdfWriter()
    font = DictionaryObject({NameObject("/Type"): NameObject("/Font"), NameObject("/Subtype"): NameObject("/Type1"), NameObject("/BaseFont"): NameObject("/Helvetica")})
    for n in range(pages):
        page = w.add_blank_page(*box)
        page[NameObject("/Resources")] = DictionaryObject({NameObject("/Font"): DictionaryObject({NameObject("/F1"): font})})
        stream = DecodedStreamObject()
        stream.set_data(f"BT /F1 {size} Tf 9 6 Td (Page words {n + 1}) Tj ET".encode())
        page[NameObject("/Contents")] = w._add_object(stream)
    if change:
        change(w)
    if password is not None:
        w.encrypt(password, "owner-test", algorithm=algorithm)
    data = io.BytesIO()
    w.write(data)
    return data.getvalue()


def rotated(w):
    w.pages[0][NameObject("/Rotate")] = NumberObject(-90)


def shifted(w):
    w.pages[0][NameObject("/MediaBox")] = ArrayObject([FloatObject(v) for v in (-100, -50, 512, 742)])


def outlined(w):
    top = w.add_outline_item("One", 0)
    w.add_outline_item("Two", 1, parent=top)


def attached(w):
    w.add_attachment("a.txt", b"hello")


def scripted(w):
    w.add_js("app.alert('x')")


PDFS = {
    "plain": lambda: pdf(), "junk-before": lambda: b"\r\n<!-- mail -->\n" + pdf(), "junk-after": lambda: pdf() + b"\0" * 3000,
    "rotated-minus-90": lambda: pdf(change=rotated), "shifted-box": lambda: pdf(change=shifted), "outline": lambda: pdf(change=outlined),
    "attachment": lambda: pdf(change=attached), "script": lambda: pdf(change=scripted), "tiny-page": lambda: pdf(box=(20, 20), size=2), "poster": lambda: pdf(box=(14400, 14400), size=500),
    "wrong-xref": lambda: pdf().replace(b"startxref\n", b"startxref\n9"), "no-eof": lambda: pdf().replace(b"%%EOF", b""),
    "2000-pages": lambda: pdf(pages=2000), "owner-only-rc4": lambda: pdf(password="", algorithm="RC4-128"), "owner-only-aes256": lambda: pdf(password="", algorithm="AES-256"),
}
OPERATIONS = {
    "merge": lambda p: (["pdf", "merge", p, p], 2), "rotate": lambda p: (["pdf", "rotate", p, "--degrees", "90"], 1),
    "compress": lambda p: (["pdf", "compress", p], 1), "watermark": lambda p: (["pdf", "watermark", p, "--text", "DRAFT"], 1), "number": lambda p: (["pdf", "number", p], 1),
}
for label, make in PDFS.items():
    for name, build in OPERATIONS.items():
        @case(f"pdf-{label}-{name}")
        def _(make=make, build=build, pages=2000 if label == "2000-pages" else 2):
            source = put("t.pdf", make())
            command, times = build(source)
            made = PdfReader(run(*command)[0])
            expect(len(made.pages) == times * pages, f"{len(made.pages)} pages")
            if len(made.pages) < 10:
                expect("Page words 1" in made.pages[0].extract_text(), made.pages[0].extract_text())

    @case(f"pdf-{label}-text")
    def _(make=make):
        expect("Page words 2" in text(tool("pdf-text", put("t.pdf", make()), "txt")[0]))

    if label not in ("2000-pages",):
        @case(f"pdf-{label}-images")
        def _(make=make, label=label):
            made = [p for p in run("pdf", "images", put("t.pdf", make()), "--dpi", "36" if label == "poster" else "72") if p.suffix == ".png"]
            expect(len(made) == 2 and np.asarray(Image.open(made[1]).convert("L")).min() < 160, f"{len(made)} pictures, or an empty one")


for level in ["RC4-40", "RC4-128", "AES-128", "AES-256-R5", "AES-256"]:
    @case(f"pdf-unlock-{level}")
    def _(level=level):
        made = PdfReader(run("pdf", "unlock", put("t.pdf", pdf(password="pä-test", algorithm=level)), "--password", "pä-test")[0])
        expect(not made.is_encrypted and "Page words 1" in made.pages[0].extract_text())


# Sound and video -----------------------------------------------------------
def sound(path, codec, rate, layout="stereo", container=None, form=None, seconds=1.0, bits=None):
    with av.open(str(path), "w", format=container) as out:
        stream = out.add_stream(codec, rate=rate)
        stream.layout = layout
        if form:
            stream.format = form
        channels = len(stream.layout.channels)
        t = np.arange(int(rate * seconds)) / rate
        data = np.tile((np.sin(2 * math.pi * 440 * t) * 9000).astype(np.int16), (channels, 1))
        frame = av.AudioFrame.from_ndarray(data.T.reshape(1, -1).copy(), format="s16", layout=layout)
        frame.rate, frame.pts, frame.time_base = rate, 0, Fraction(1, rate)
        resampler = av.AudioResampler(format=stream.format, layout=layout, rate=rate, frame_size=stream.codec_context.frame_size or 0)
        for part in [*resampler.resample(frame), *resampler.resample(None)]:
            part.time_base = part.time_base or Fraction(1, rate)
            out.mux(stream.encode(part))
        out.mux(stream.encode(None))


def video(path, codec, size=(160, 120), fps=25, form="yuv420p", frames=25, options=None, container=None):
    with av.open(str(path), "w", format=container) as out:
        stream = out.add_stream(codec, rate=Fraction(fps).limit_denominator(1001), options=options or {})
        stream.width, stream.height, stream.pix_fmt = *size, form
        for n in range(frames):
            pixels = np.full((size[1], size[0], 3), (n * 9 % 255, 90, 160), np.uint8)
            out.mux(stream.encode(av.VideoFrame.from_ndarray(pixels, format="rgb24")))
        out.mux(stream.encode(None))


SOUNDS = {
    "wav-u8": ("t.wav", "pcm_u8", 8000, "mono"), "wav-s24": ("t.wav", "pcm_s24le", 96000, "stereo"), "wav-f32": ("t.wav", "pcm_f32le", 48000, "stereo"), "wav-f64": ("t.wav", "pcm_f64le", 44100, "stereo"),
    "wav-alaw": ("t.wav", "pcm_alaw", 8000, "mono"), "wav-mulaw": ("t.wav", "pcm_mulaw", 8000, "mono"), "wav-adpcm": ("t.wav", "adpcm_ima_wav", 22050, "mono"), "wav-5.1": ("t.wav", "pcm_s16le", 48000, "5.1"),
    "wav-192k": ("t.wav", "pcm_s16le", 192000, "stereo"), "aiff": ("t.aiff", "pcm_s16be", 44100, "stereo"), "aifc-sowt": ("t.aif", "pcm_s16le", 44100, "stereo"), "caf": ("t.caf", "pcm_s16le", 44100, "stereo"),
    "flac-24": ("t.flac", "flac", 96000, "stereo", None, "s32"), "flac-5.1": ("t.flac", "flac", 48000, "5.1"), "mp3-mono-22k": ("t.mp3", "libmp3lame", 22050, "mono"), "mp3-8k": ("t.mp3", "libmp3lame", 8000, "mono"),
    "ogg-vorbis": ("t.ogg", "libvorbis", 44100, "stereo"), "opus": ("t.opus", "libopus", 48000, "stereo"), "opus-5.1": ("t.opus", "libopus", 48000, "5.1"), "oga-flac": ("t.oga", "flac", 44100, "stereo", "ogg"),
    "m4a-alac": ("t.m4a", "alac", 44100, "stereo"), "m4a-aac": ("t.m4a", "aac", 44100, "stereo"), "aac-adts": ("t.aac", "aac", 44100, "stereo"), "webm-opus": ("t.webm", "libopus", 48000, "stereo"), "mka-flac": ("t.mka", "flac", 44100, "stereo", "matroska"),
}
for label, (name, codec, rate, layout, *more) in SOUNDS.items():
    @case(f"sound-{label}")
    def _(name=name, codec=codec, rate=rate, layout=layout, more=more):
        source = saved(name, lambda p: sound(p, codec, rate, layout, *more))
        made = tool("audio-convert", source, "wav")[0]
        with av.open(str(made)) as c:
            data = np.concatenate([f.to_ndarray().reshape(-1) for f in c.decode(audio=0)]).astype(float)
            length = (c.duration or 0) / av.time_base
        expect(abs(length - 1) < 0.15, f"{length:.2f} s")
        expect(np.abs(data).max() > 0, "silent")


VIDEOS = {
    "vp8-webm": ("t.webm", "libvpx"), "vp9-webm": ("t.webm", "libvpx-vp9"), "vp9-10bit": ("t.webm", "libvpx-vp9", (160, 120), 25, "yuv420p10le"), "vp9-444": ("t.webm", "libvpx-vp9", (160, 120), 25, "yuv444p"),
    "odd-size": ("t.webm", "libvpx-vp9", (161, 121), 25, "yuv444p"), "29.97": ("t.mkv", "libvpx-vp9", (160, 120), 30000 / 1001), "120fps": ("t.webm", "libvpx-vp9", (160, 120), 120), "tiny": ("t.webm", "libvpx-vp9", (16, 16)),
    "av1-mp4": ("t.mp4", "libsvtav1"), "mjpeg-avi": ("t.avi", "mjpeg", (160, 120), 25, "yuvj420p"), "mpeg4-avi": ("t.avi", "mpeg4"), "h264-mp4": ("t.mp4", "libx264"), "h264-mov": ("t.mov", "libx264"), "h264-mkv": ("t.mkv", "libx264"), "h265-mp4": ("t.mp4", "libx265"),
    "one-frame": ("t.webm", "libvpx-vp9", (160, 120), 25, "yuv420p", 1),
}
for label, (name, *more) in VIDEOS.items():
    @case(f"video-{label}")
    def _(name=name, more=more):
        try:
            source = saved(name, lambda p: video(p, *more))
        except Exception as error:
            raise RuntimeError(f"no encoder here: {error}")
        made = tool("video-convert", source, "webm")[0]
        with av.open(str(made)) as c:
            count = sum(1 for _ in c.decode(video=0))
        want = more[4] if len(more) > 4 else 25
        expect(abs(count - want) <= 1, f"{count} frames, not {want}")


@case("video-mpeg4-b-frames")
def _():
    """Many DivX and Xvid films. macOS reads only the simpler kind, and must say so."""
    source = saved("t.avi", lambda p: video(p, "mpeg4", options={"bf": "2"}))
    try:
        made = tool("video-convert", source, "webm")[0]
    except Exception as error:
        if sys.platform != "darwin":
            raise
        expect("the simpler kind of MPEG-4" in str(error), str(error)[-300:])
        return
    with av.open(str(made)) as c:
        expect(sum(1 for _ in c.decode(video=0)) >= 24, "frames are missing")


def attempt(item):
    name, f = item
    try:
        f()
        return name, "ok", ""
    except RuntimeError as error:
        return name, "skipped", str(error)[:200]
    except Exception as error:
        # These depend on the system or an installed FFmpeg, and say so. macOS decodes all but AV1.
        optional = ["av1"] if sys.platform == "darwin" else ["av1", "h264", "h265", "mpeg4", "mjpeg", "aac"]
        if "codec_unavailable" in str(error) and any(k in name for k in optional):
            return name, "skipped", str(error)[-200:]
        return name, "FAIL", f"{type(error).__name__}: {error}".replace("\n", " ")[:330]


count = {"ok": 0, "FAIL": 0, "skipped": 0}
with ThreadPoolExecutor(args.jobs) as pool:
    for name, state, why in pool.map(attempt, cases):
        count[state] += 1
        if state != "ok":
            print(f"{state:8}{name}: {why}", flush=True)
print(f"{count['ok']} of {len(cases)} files worked, {count['FAIL']} did not, {count['skipped']} need a codec this system lacks")
sys.exit(bool(count["FAIL"]))
