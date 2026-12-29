"""Real files for every Studio tool, made fresh for each run.

`Fixtures(folder).for_tool(id)` gives the files a person would choose for that
tool. The pictures, sounds and documents carry what the settings work on: a
photo has EXIF and GPS, a PDF has text, bookmarks and details, a sheet has
duplicates and empty rows.
"""
import hashlib
import importlib.util
import io
import json
import math
import os
import random
import struct
import subprocess
import sys
import tarfile
import wave
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw
from pypdf import PdfReader, PdfWriter
from pypdf.generic import ArrayObject, DictionaryObject, FloatObject, NameObject, NumberObject, TextStringObject

from words_picture import words_picture


def _base():
    spec = importlib.util.spec_from_file_location("installed", Path(__file__).parent / "test-installed-app.py")
    argv, sys.argv = sys.argv, ["x"]
    module = importlib.util.module_from_spec(spec)
    try:
        spec.loader.exec_module(module)
    finally:
        sys.argv = argv
    return module


base = _base()
# macOS and Windows read a phone's H.264 themselves. Linux needs an installed FFmpeg for it, so it keeps the free formats.
PHONE = sys.platform != "linux"
IMAGE_TOOLS = ("convert compress resize crop rotate adjust enhance watermark canvas metadata redact palette icons").split()


def display_p3():
    """A small Display P3 profile, made here because only macOS comes with one."""
    fixed = lambda *v: b"".join(struct.pack(">i", round(x * 65536)) for x in v)
    xyz = lambda *v: b"XYZ \0\0\0\0" + fixed(*v)
    name = b"Display P3\0"
    curve = b"curv\0\0\0\0" + struct.pack(">I1024H", 1024, *(
        round(65535 * (x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4)) for x in (i / 1023 for i in range(1024))))
    tags = {
        b"desc": b"desc\0\0\0\0" + struct.pack(">I", len(name)) + name + bytes(78), b"cprt": b"text\0\0\0\0No copyright\0",
        b"wtpt": xyz(0.9642, 1, 0.8249), b"rXYZ": xyz(0.51512, 0.2412, -0.00105), b"gXYZ": xyz(0.29198, 0.69225, 0.04189),
        b"bXYZ": xyz(0.1571, 0.06657, 0.78407), b"rTRC": curve, b"gTRC": curve, b"bTRC": curve}
    table, body, at = b"", b"", 132 + 12 * len(tags)
    for tag, data in tags.items():
        table += tag + struct.pack(">II", at + len(body), len(data))
        body += data + bytes(-len(data) % 4)
    head = struct.pack(">I4sI4s4s4s12x4s4s", at + len(body), b"\0\0\0\0", 0x02100000, b"mntr", b"RGB ", b"XYZ ", b"acsp", b"\0\0\0\0")
    return (head.ljust(68, b"\0") + fixed(0.9642, 1, 0.8249)).ljust(128, b"\0") + struct.pack(">I", len(tags)) + table + body


class Fixtures:
    def __init__(self, folder, engine):
        self.folder, self.engine = Path(folder), str(engine)
        self.folder.mkdir(parents=True, exist_ok=True)
        self.cache = {}

    def file(self, name, make):
        path = self.folder / name
        if name not in self.cache:
            make(path)
            self.cache[name] = hashlib.sha256(path.read_bytes()).hexdigest()
        return path

    def unchanged(self):
        return [n for n, digest in self.cache.items() if not (self.folder / n).is_file() or hashlib.sha256((self.folder / n).read_bytes()).hexdigest() != digest]

    def tool(self, name, inputs, to=None, options=None):
        """An input that only Filewirl or a large program could make."""
        out = self.folder / "made" / f"{name}-{len(self.cache)}"
        out.mkdir(parents=True, exist_ok=True)
        command = [self.engine, "tool", name, *map(str, inputs), *(["--to", to] if to else []), *(["--options", json.dumps(options)] if options else []), "--output-dir", str(out)]
        done = subprocess.run(command, capture_output=True, text=True, timeout=120)
        assert done.returncode == 0, done.stderr[:300]
        return sorted(p for p in out.rglob("*") if p.is_file())

    # Pictures
    def photo(self, name="harbour photo.jpg", size=(1200, 800), seed=0):
        def make(path):
            image = Image.new("RGB", size)
            draw = ImageDraw.Draw(image)
            for y in range(size[1]):
                t = y / size[1]
                draw.line([(0, y), (size[0], y)], fill=(int(40 + 170 * t), int(70 + 80 * t), int(150 - 60 * t + seed) % 256))
            draw.ellipse([size[0] * 0.6, size[1] * 0.15, size[0] * 0.75, size[1] * 0.375], fill=(255, 230, 170))
            draw.rectangle([size[0] * 0.1, size[1] * 0.4, size[0] * 0.2, size[1] * 0.9], fill=(200, 40, 40))
            noise = Image.effect_noise(size, 24).convert("RGB")
            image = Image.blend(image, noise, 0.12)
            exif = Image.Exif()
            exif[0x010F], exif[0x0110], exif[0x0131] = "Example", "X100", "Editor 1"
            exif.get_ifd(0x8769)[0x9003] = "2026:05:02 06:12:44"
            gps = exif.get_ifd(0x8825)
            gps[1], gps[2], gps[3], gps[4] = "N", (12.0, 58.0, 17.0), "E", (77.0, 35.0, 40.0)
            image.save(path, exif=exif, quality=92) if path.suffix == ".jpg" else image.save(path)
        return self.file(name, make)

    def busy(self, name, size=(1400, 1050)):
        """A photograph with detail everywhere: its copies are large, so size limits bite."""
        def make(path):
            image = Image.open(self.photo("wide view.jpg", size)).convert("RGB")
            grain = Image.merge("RGB", [Image.effect_noise(size, 90) for _ in range(3)])
            exif = Image.Exif()
            exif[0x010F], exif[0x013B], exif[0x8298], exif[0x010E] = "Example", "Alex Morgan", "2026 Alex Morgan", "The harbour"
            exif.get_ifd(0x8769)[0x9003] = "2026:05:02 06:12:44"
            exif.get_ifd(0x8825).update({1: "N", 2: (12.0, 58.0, 17.0), 3: "E", 4: (77.0, 35.0, 40.0)})
            Image.blend(image, grain, 0.35).save(path, quality=95, exif=exif, icc_profile=display_p3())
        return self.file(name, make)

    def cutout(self):
        """A photo with a soft transparent edge: backgrounds, mattes and alpha cutoffs show on it."""
        def make(path):
            size = (900, 600)
            image = Image.open(self.photo()).convert("RGB").resize(size)
            image.putalpha(Image.linear_gradient("L").resize(size))
            image.save(path)
        return self.file("cutout photo.png", make)

    def on_white(self):
        def make(path):
            image = Image.new("RGB", (400, 300), "white")
            ImageDraw.Draw(image).ellipse([50, 25, 350, 275], fill=(30, 90, 220))
            image.save(path)
        return self.file("logo on white.png", make)

    def logo(self):
        def make(path):
            image = Image.new("RGBA", (400, 300), (0, 0, 0, 0))
            ImageDraw.Draw(image).ellipse([50, 25, 350, 275], fill=(30, 90, 220, 255))
            image.save(path)
        return self.file("logo clear.png", make)

    def wide_colour(self):
        """A picture tagged with Display P3."""
        def make(path):
            image = Image.new("RGB", (600, 400), (240, 60, 40))
            ImageDraw.Draw(image).rectangle([0, 0, 300, 400], fill=(30, 220, 90))
            image.save(path, quality=95, icc_profile=display_p3())
        return self.file("wide colour.jpg", make)

    def gif(self):
        def make(path):
            frames = []
            for i in range(6):
                f = Image.new("RGB", (160, 120), (20, 30, 60))
                ImageDraw.Draw(f).rectangle([i * 22, 40, i * 22 + 30, 80], fill=(240, 180, 60))
                frames.append(f)
            frames[0].save(path, save_all=True, append_images=frames[1:], duration=120, loop=0)
        return self.file("spinner.gif", make)

    def film_gif(self):
        """Wide, quick and full of colours: every smaller size, rate and palette changes it."""
        def make(path):
            whole = Image.open(self.photo()).convert("RGB")
            frames = [whole.crop((i * 12, 0, i * 12 + 900, 600)) for i in range(10)]
            frames[0].save(path, save_all=True, append_images=frames[1:], duration=30, loop=0)
        return self.file("harbour film.gif", make)

    # PDFs
    def report(self, name="annual report.pdf", labels=("Alpha page", "Beta page", "Gamma page", "Delta page", "Epsilon page", "Zeta page")):
        def make(path):
            plain = path.with_suffix(".tmp")
            base.pdf(plain, list(labels))
            writer = PdfWriter(clone_from=plain)
            plain.unlink()
            writer.add_metadata({"/Title": "Annual report", "/Author": "Alex Morgan"})
            for i, label in enumerate(labels):
                if i % 2 == 0:
                    writer.add_outline_item(f"Chapter {label}", i)
            writer.write(path)
        return self.file(name, make)

    def illustrated_report(self):
        """The report with a picture of about 20 KB on every page, so a size limit has something to split."""
        def make(path):
            writer = PdfWriter(clone_from=self.report())
            for i, page in enumerate(writer.pages):
                some, held = random.Random(i), io.BytesIO()
                Image.frombytes("L", (140, 140), some.randbytes(140 * 140)).save(held, "PDF")
                page.merge_page(PdfReader(held).pages[0])
            writer.write(path)
        return self.file("illustrated report.pdf", make)

    def scan(self):
        def make(path):
            pages = [self.photo(f"scan {i}.jpg", (2480, 3508), i * 40) for i in range(2)]
            images = [Image.open(p).convert("RGB") for p in pages]
            images[0].save(path, save_all=True, append_images=images[1:], resolution=300)
        return self.file("scan.pdf", make)

    def form(self):
        def make(path):
            writer = PdfWriter(clone_from=self.report())
            page = writer.pages[0]
            fields, notes = ArrayObject(), ArrayObject()
            def add(kind, name, rect, extra):
                field = DictionaryObject({NameObject("/Type"): NameObject("/Annot"), NameObject("/Subtype"): NameObject("/Widget"), NameObject("/F"): NumberObject(4),
                                          NameObject("/FT"): NameObject(kind), NameObject("/T"): TextStringObject(name), NameObject("/P"): page.indirect_reference,
                                          NameObject("/Rect"): ArrayObject([FloatObject(n) for n in rect]), **extra})
                ref = writer._add_object(field)
                fields.append(ref); notes.append(ref)
            look = {NameObject("/DA"): TextStringObject("/Helv 12 Tf 0 g")}
            add("/Tx", "Full name", (30, 30, 200, 55), look)
            add("/Btn", "Agree", (30, 70, 45, 85), {NameObject("/V"): NameObject("/Off"), NameObject("/AS"): NameObject("/Off"), NameObject("/AP"): DictionaryObject({NameObject("/N"): DictionaryObject({NameObject("/Yes"): writer._add_object(__import__("pypdf.generic", fromlist=["x"]).StreamObject()), NameObject("/Off"): writer._add_object(__import__("pypdf.generic", fromlist=["x"]).StreamObject())})})})
            add("/Ch", "Country", (30, 100, 200, 120), {**look, NameObject("/Ff"): NumberObject(1 << 17), NameObject("/Opt"): ArrayObject([TextStringObject("India"), TextStringObject("Kenya")])})
            page[NameObject("/Annots")] = notes
            font = writer._add_object(DictionaryObject({NameObject("/Type"): NameObject("/Font"), NameObject("/Subtype"): NameObject("/Type1"), NameObject("/BaseFont"): NameObject("/Helvetica")}))
            writer._root_object[NameObject("/AcroForm")] = writer._add_object(DictionaryObject({NameObject("/Fields"): fields, NameObject("/DA"): TextStringObject("/Helv 12 Tf 0 g"),
                NameObject("/DR"): DictionaryObject({NameObject("/Font"): DictionaryObject({NameObject("/Helv"): font})})}))
            writer.write(path)
        return self.file("form.pdf", make)

    def locked(self):
        def make(path):
            writer = PdfWriter(clone_from=self.report())
            writer.encrypt("open-me", algorithm="AES-256")
            writer.write(path)
        return self.file("locked.pdf", make)

    def broken_pdf(self):
        def make(path):
            whole = self.report().read_bytes()
            path.write_bytes(whole[: whole.rindex(b"xref")])
        return self.file("broken.pdf", make)

    # Documents and data
    def docx(self, name="letter.docx", lines=("Hello from the letter", "A second paragraph with café words")):
        return self.file(name, lambda p: base.docx(p, list(lines)))

    def illustrated(self):
        def make(path):
            base.docx(path, ["With pictures"])
            with zipfile.ZipFile(path, "a") as z:
                z.write(self.photo(), "word/media/image1.jpg"); z.write(self.logo(), "word/media/image2.png")
        return self.file("illustrated.docx", make)

    def text(self, name, content):
        return self.file(name, lambda p: p.write_bytes(content if isinstance(content, bytes) else content.encode()))

    def table(self):
        rows = ["Region,Item,Qty,Price"] + [f"{['North', 'South', 'East'][i % 3]}, Item {i % 5} ,{i},{i * 1.5}" for i in range(24)] + ["North, Item 0 ,0,0.0", "", ",,,"]
        return self.text("sales.csv", "\n".join(rows) + "\n")

    def accents(self):
        """A sheet with letters beyond ASCII, an empty column and a formula, for encodings and tidying."""
        rows = ["Region,Item,Qty,Price,"] + [f"{['North', 'South', 'East'][i % 3]}, Café {i % 5} ,{i or ''},{i * 1.5}," for i in range(12)] + ["=1+1,naïve,3,2,", "North, Café 0 ,,0.0,", ",,,,"]
        return self.text("café sales.csv", "\n".join(rows) + "\n")

    def second_table(self):
        return self.text("more sales.csv", "Qty,Region,Item,Price\n5,West,Item 9,3.5\n")

    def workbook(self):
        import openpyxl
        def make(path):
            book = openpyxl.Workbook()
            sheet = book.active; sheet.title = "Sales"
            for row in [["Region", "Item", "Qty"], ["North", "Pen", 4], ["South", "Ink", 9], ["North", "Pen", 4], ["East", None, 2]]:
                sheet.append(row)
            other = book.create_sheet("Targets"); other.append(["Region", "Goal"]); other.append(["North", 10])
            book.save(path)
        return self.file("book.xlsx", make)

    def slides(self):
        ns = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0"'
        def slide(n):
            return f'<draw:page draw:name="p{n}"><draw:frame><draw:text-box><text:p>Slide words {n}</text:p></draw:text-box></draw:frame><presentation:notes><draw:frame><draw:text-box><text:p>Speaker note {n}</text:p></draw:text-box></draw:frame></presentation:notes></draw:page>'
        def make(path):
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("mimetype", "application/vnd.oasis.opendocument.presentation")
                z.writestr("content.xml", f'<?xml version="1.0"?><office:document-content {ns}><office:body><office:presentation>{slide(1)}{slide(2)}{slide(3)}</office:presentation></office:body></office:document-content>')
        return self.file("deck.odp", make)

    def book(self):
        def make(path):
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("mimetype", "application/epub+zip")
                z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
                z.writestr("c.opf", '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest><item id="p" href="p.xhtml" media-type="application/xhtml+xml"/><item id="q" href="q.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="p"/><itemref idref="q"/></spine></package>')
                for n, words in (("p", "First chapter words"), ("q", "Second chapter words")):
                    z.writestr(f"{n}.xhtml", f'<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>{words}</h1><p>Body of it.</p></body></html>')
        return self.file("novel.epub", make)

    def archive(self):
        def make(path):
            with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
                z.write(self.photo(), "photos/harbour.jpg"); z.writestr("notes.txt", "hello notes\n" * 40); z.writestr("docs/deep/plan.md", "# Plan\n")
        return self.file("bundle.zip", make)

    # Sound and film
    def sound(self, name="talk.wav", seconds=4, pitch=440, level=8000):
        def make(path):
            with wave.open(str(path), "wb") as w:
                w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
                w.writeframes(b"".join(struct.pack("<hh", *(int(level * math.sin(2 * math.pi * f * i / 44100)) for f in (pitch, pitch * 1.5))) for i in range(int(44100 * seconds))))
        return self.file(name, make)

    def steady(self, name="steady.wav", seconds=4, seed=1):
        """Even noise, which uses all of the bitrate it is given; an encoder spends less on a pure tone."""
        def make(path):
            some = random.Random(seed)
            with wave.open(str(path), "wb") as w:
                w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
                w.writeframes(b"".join(struct.pack("<hh", some.randint(-8000, 8000), some.randint(-8000, 8000)) for _ in range(int(44100 * seconds))))
        return self.file(name, make)

    def pauses(self):
        """Speech-like tones with quiet stretches of several lengths and depths, each found by other silence settings."""
        def make(path):
            def tone(seconds, level):
                return b"".join(struct.pack("<hh", *[int(level * math.sin(2 * math.pi * 440 * i / 44100))] * 2) for i in range(int(44100 * seconds)))
            loud, near = 8000, lambda db: 32767 * 10 ** (db / 20)
            with wave.open(str(path), "wb") as w:
                w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
                for quiet, level in ((0.5, 0), (1.2, 0), (2, 0), (4, 0), (2.5, near(-50)), (2.5, near(-36))):
                    w.writeframes(tone(0.6, loud) + tone(quiet, level))
                w.writeframes(tone(0.6, loud))
        return self.file("talk with pauses.wav", make)

    def film_with_pauses(self):
        def make(path):
            silent = base.video(path.with_name("silent " + path.name), 18, (320, 180), phone=PHONE)
            path.write_bytes(self.tool("video-add-audio", [silent, self.pauses()], options={})[0].read_bytes())
            silent.unlink()
        return self.file("long talk.mp4", make)

    def album_song(self):
        """An MP3 with a title and a cover picture."""
        def make(path):
            cover = io.BytesIO()
            Image.new("RGB", (120, 120), (200, 60, 40)).save(cover, "JPEG")
            frame = lambda name, body: name + struct.pack(">I", len(body)) + b"\0\0" + body
            tags = frame(b"TIT2", b"\0Harbour") + frame(b"TPE1", b"\0Keepers") + frame(b"APIC", b"\0image/jpeg\0\x03\0" + cover.getvalue())
            size = bytes((len(tags) >> shift) & 0x7F for shift in (21, 14, 7, 0))
            path.write_bytes(b"ID3\x03\0\0" + size + tags + self.tool("audio-convert", [self.sound()], "mp3")[0].read_bytes())
        return self.file("album song.mp3", make)

    def song(self):
        def make(path):
            made = self.tool("audio-convert", [self.sound()], "mp3")[0]
            path.write_bytes(self.tool("audio-tags", [made], options={"tags": {"title": "Harbour", "artist": "Keepers", "album": "Coast"}})[0].read_bytes())
        return self.file("song.mp3", make)

    def clip(self, name="holiday clip.mp4", seconds=4, size=(640, 360)):
        """A film with sound, so every audio setting has something to work on."""
        def make(path):
            silent = base.video(path.with_name("silent " + path.name), seconds, size, phone=PHONE)
            made = self.tool("video-add-audio", [silent, self.sound()], options={})
            path.write_bytes(made[0].read_bytes())
            silent.unlink()
        return self.file(name, make)

    def large_clip(self):
        """Taller than 480 lines, so the smaller sizes have something to shrink."""
        return self.clip("large clip.mp4", 2, (960, 540))

    def words(self):
        return self.text("words.srt", "1\n00:00:00,250 --> 00:00:01,400\nFirst line\n\n2\n00:00:01,600 --> 00:00:03,000\nSecond café line\n")

    def film_with_words(self):
        return self.file("captioned.mkv", lambda p: p.write_bytes(self.tool("subtitle-add", [self.clip(), self.words()], "mkv")[0].read_bytes()))

    def code(self, kind):
        name, tool, options = ("code.png", "qr-create", {"text": "https://example.org/filewirl"}) if kind == "qr" else ("bars.png", "barcode-create", {"symbology": "ean13", "text": "400638133393"})
        return self.file(name, lambda p: p.write_bytes(self.tool(tool, [], "png", options)[0].read_bytes()))

    def sums(self):
        photo = self.photo()
        return self.text("SHA256SUMS.sha256", f"{hashlib.sha256(photo.read_bytes()).hexdigest()}  {photo.name}\n")

    def parts(self):
        whole = self.photo().read_bytes()
        step = len(whole) // 3 + 1
        return [self.file(f"harbour.jpg.{i + 1:03}", lambda p, i=i: p.write_bytes(whole[i * step:(i + 1) * step])) for i in range(3)]

    def dated(self):
        """Three pictures whose order in the list, by name and by date all differ."""
        chosen = [self.photo("Harbour Two.png", (90, 60)), self.photo("alley.png", (60, 60), 9), self.photo("Beach Hut.png", (60, 90), 30)]
        for path, day in zip(chosen, (2, 3, 1)):
            os.utime(path, (1_790_000_000 + day * 86400,) * 2)
        return chosen

    def for_tool(self, tool):
        two = lambda: [self.photo(), self.photo("second view.png", (900, 1200), 60)]
        if tool == "convert":
            return [self.wide_colour(), self.logo()]
        if tool in ("compress", "metadata"):
            return [self.busy("large photo.jpg"), self.cutout()]
        if tool == "resize":
            return [self.photo("large photo.jpg", (2100, 1400)), self.cutout()]
        if tool in IMAGE_TOOLS or tool == "combine" or tool == "images-pdf":
            return two()
        return {
            "split": lambda: [self.cutout()], "animation": lambda: [self.gif()],
            "pdf-merge": lambda: [self.report(), self.report("appendix.pdf", ("Appendix one", "Appendix two"))],
            "pdf-redact": lambda: [self.report("contacts.pdf", ("Alpha page", "Write to alex@example.org", "Call 020 7946 0958", "Card 4111 1111 1111 1111", "Page of pageants"))],
            "pdf-split": lambda: [self.illustrated_report()], "pdf-fill": lambda: [self.form()], "pdf-unlock": lambda: [self.locked()], "pdf-repair": lambda: [self.broken_pdf()],
            "ocr": lambda: [self.file("letter scan.pdf", words_picture), self.file("receipt photo.jpg", lambda p: words_picture(p, ("Corner Cafe", "Two coffees 7.50", "Paid by card")))],
            "pdf-compress": lambda: [self.scan()], "pdf-target-size": lambda: [self.scan()],
            "document-convert": lambda: [self.docx()], "document-merge": lambda: [self.docx(), self.slides(), self.text("notes.md", "# Notes\n\nBody of the notes\n")],
            "ebook-convert": lambda: [self.book()], "office-media": lambda: [self.illustrated()], "slides-convert": lambda: [self.slides()],
            "sheet-convert": lambda: [self.workbook()], "sheet-merge": lambda: [self.workbook(), self.accents()], "sheet-edit": lambda: [self.accents()],
            "csv-merge": lambda: [self.table(), self.second_table()], "csv-split": lambda: [self.text("long sales.csv", "Region,Qty\n" + "".join(f"North,{i}\n" for i in range(2500)))], "csv-clean": lambda: [self.table()],
            "data-convert": lambda: [self.text("people.json", '[{"name":"Ada","age":36,"likes":["maps","tea"]},{"name":"Bo","age":41,"likes":["rain"]}]')], "data-format": lambda: [self.text("config.json", '{"b":1,"a":["x","y"],"c":{"d":null}}')],
            "text-encoding": lambda: [self.text("old note.txt", "café déjà vu\r\nsecond line\r\n".encode("cp1252"))], "base64": lambda: [self.text("tiny.txt", "hello base64\n")],
            "archive-create": lambda: [self.photo(), self.docx(), self.text("long log.txt", "".join(f"{i * 7919 % 10007} line {i}\n" for i in range(20000)))], "archive-extract": lambda: [self.archive()], "archive-test": lambda: [self.archive()], "archive-convert": lambda: [self.archive()],
            "audio-convert": lambda: [self.pauses()], "audio-merge": lambda: [self.steady(), self.steady("reply.wav", 2, 2)], "audio-split": lambda: [self.steady()], "audio-tags": lambda: [self.song()],
            "video-convert": lambda: [self.large_clip()], "video-split": lambda: [self.clip("long clip.mp4", 4, (960, 540))], "video-merge": lambda: [self.large_clip(), self.clip("second clip.mp4", 2)], "video-gif-edit": lambda: [self.film_gif()],
            "video-frames": lambda: [self.large_clip()], "video-audio": lambda: [self.film_with_pauses()], "video-mute": lambda: [self.clip()], "video-add-audio": lambda: [self.clip(), self.sound()], "media-strip": lambda: [self.album_song()],
            "checksum": lambda: [self.photo(), self.docx()], "file-hashes": lambda: [self.photo(), self.docx()], "hash-verify": lambda: [self.sums(), self.photo()],
            "duplicates": lambda: [self.photo(), self.file("copy of harbour.jpg", lambda p: p.write_bytes(self.photo().read_bytes())), self.file("smaller harbour.png", lambda p: Image.open(self.photo()).resize((600, 400)).save(p)), self.docx()],
            "file-compare": lambda: [self.text("first draft.txt", "one\ntwo\nthree\nFour five\n"), self.text("second draft.txt", "one\n2\nTHREE\nFour  five\n")],
            "batch-rename": self.dated, "file-report": lambda: [self.photo(), self.docx()], "file-split": lambda: [self.photo()], "file-join": self.parts,
            "qr-create": lambda: [], "barcode-create": lambda: [], "qr-read": lambda: [self.code("qr")], "barcode-read": lambda: [self.code("bar")],
            "subtitle-convert": lambda: [self.words()], "subtitle-extract": lambda: [self.film_with_words()], "subtitle-add": lambda: [self.clip(), self.words()],
        }.get(tool, lambda: [self.report()])()
