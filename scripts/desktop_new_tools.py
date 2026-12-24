"""The newer tool screens for test-desktop-ui.py: their input files, what a
person does on each screen, and how the saved file is checked.

Making the media and reading results needs the verification libraries (pypdf,
cryptography, Pillow, av); they are imported only where they are used.
"""
import io
import itertools
import json
import math
import struct
import tempfile
import time
import wave
from array import array
from pathlib import Path

# Input files -----------------------------------------------------------------


def document(path, photo=False):
    """Three pages (the third landscape) each saying SecretN in the middle, two
    form fields and one bookmark; `photo` adds a large picture to page one."""
    objects = {}
    add = lambda number, body: objects.__setitem__(number, body if isinstance(body, bytes) else body.encode())

    def stream(number, head, data):
        add(number, f"<<{head}/Length {len(data)}>>\nstream\n".encode() + data + b"\nendstream")

    add(1, "<</Type/Catalog/Pages 2 0 R/Outlines 20 0 R/AcroForm<</Fields[10 0 R 11 0 R]/DR<</Font<</Helv 9 0 R>>>>>>>>")
    image = ""
    if photo:
        from PIL import Image

        noise = Image.effect_noise((1400, 1400), 12).convert("RGB")
        picture = Image.blend(Image.linear_gradient("L").resize((1400, 1400)).convert("RGB"), noise, 0.3)
        data = io.BytesIO()
        picture.save(data, "JPEG", quality=95)
        stream(12, "/Type/XObject/Subtype/Image/Width 1400/Height 1400/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode", data.getvalue())
        image = "/XObject<</Photo 12 0 R>>"
    add(2, f"<</Type/Pages/Count 3/Kids[3 0 R 4 0 R 5 0 R]/Resources<</Font<</F1 9 0 R>>{image}>>>>")
    for page, (width, height) in enumerate([(595, 842), (595, 842), (842, 595)]):
        annots = "/Annots[10 0 R 11 0 R]" if page == 1 else ""
        add(3 + page, f"<</Type/Page/Parent 2 0 R/MediaBox[0 0 {width} {height}]/Contents {6 + page} 0 R{annots}>>")
        content = f"BT /F1 14 Tf {width * 45 // 100} {height // 2 - 4} Td (Secret{page + 1}) Tj ET"
        if photo and page == 0:
            content += " q 90 0 0 90 40 640 cm /Photo Do Q"
        stream(6 + page, "", content.encode())
    add(9, "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>")
    add(10, "<</Type/Annot/Subtype/Widget/F 4/FT/Tx/T(Full name)/Rect[60 700 240 720]>>")
    add(11, "<</Type/Annot/Subtype/Widget/F 4/FT/Btn/T(I agree)/Rect[60 660 80 680]/AP<</N<</Yes 13 0 R/Off 14 0 R>>>>>>")
    stream(13, "/Type/XObject/Subtype/Form/BBox[0 0 20 20]", b"0 g 4 4 12 12 re f")
    stream(14, "/Type/XObject/Subtype/Form/BBox[0 0 20 20]", b"")
    add(20, "<</Type/Outlines/First 21 0 R/Last 21 0 R/Count 1>>")
    add(21, "<</Title(Start)/Parent 20 0 R/Dest[3 0 R/Fit]>>")
    out, offsets = bytearray(b"%PDF-1.7\n"), {}
    for number in sorted(objects):
        offsets[number] = len(out)
        out += b"%d 0 obj\n%s\nendobj\n" % (number, objects[number])
    start, size = len(out), max(objects) + 1
    out += b"xref\n0 %d\n0000000000 65535 f \n" % size
    for number in range(1, size):
        out += b"%010d 00000 n \n" % offsets[number] if number in offsets else b"0000000000 00000 f \n"
    out += b"trailer\n<</Size %d/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % (size, start)
    path.write_bytes(bytes(out))


RATE = 48000


def samples(seconds, amplitude=0.02):
    """A quiet 997 Hz sine, about -37 LUFS, so a loudness target has work to do."""
    return array("h", (int(amplitude * 32767 * math.sin(2 * math.pi * 997 * i / RATE)) for i in range(int(RATE * seconds))))


def tone(path):
    with wave.open(str(path), "wb") as sound:
        sound.setnchannels(1)
        sound.setsampwidth(2)
        sound.setframerate(RATE)
        sound.writeframes(samples(3).tobytes())


def encode(path, video=None, audio=None, seconds=2, metadata=None):
    import av

    with av.open(str(path), "w") as container:
        container.metadata.update(metadata or {})
        picture = container.add_stream(video, rate=10) if video else None
        if picture:
            picture.width, picture.height, picture.pix_fmt = 160, 96, "yuv420p"
        sound = container.add_stream(audio, rate=RATE) if audio else None
        if sound:
            sound.layout = "mono"
        if picture:
            for index in range(seconds * 10):
                frame = av.VideoFrame(160, 96, "yuv420p")
                for plane, value in zip(frame.planes, (40 + index * 8, 128, 128)):
                    plane.update(bytes([value]) * plane.buffer_size)
                frame.pts = index
                container.mux(picture.encode(frame))
            container.mux(picture.encode(None))
        if sound:
            data = samples(seconds, 0.2)
            for at in range(0, len(data), 960):
                part = data[at : at + 960]
                frame = av.AudioFrame(format="s16", layout="mono", samples=len(part))
                frame.planes[0].update(part.tobytes() + bytes(frame.planes[0].buffer_size - 2 * len(part)))
                frame.sample_rate, frame.pts = RATE, at
                container.mux(sound.encode(frame))
            container.mux(sound.encode(None))


# EAN-13 written and read here, so a barcode is never checked only by the code
# that drew it.
EAN_LEFT = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"]
EAN_RIGHT = ["".join("1" if bit == "0" else "0" for bit in code) for code in EAN_LEFT]
EAN_EVEN = [code[::-1] for code in EAN_RIGHT]
EAN_PARITY = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"]
EAN = "4006381333931"


def barcode(path):
    from PIL import Image

    digits = [int(d) for d in EAN]
    left = "".join((EAN_LEFT if side == "L" else EAN_EVEN)[d] for side, d in zip(EAN_PARITY[digits[0]], digits[1:7]))
    modules = "0" * 11 + "101" + left + "01010" + "".join(EAN_RIGHT[d] for d in digits[7:]) + "101" + "0" * 11
    image = Image.new("L", (len(modules), 1), 255)
    image.putdata([0 if bit == "1" else 255 for bit in modules])
    image.resize((len(modules) * 6, 300), Image.Resampling.NEAREST).save(path)


def read_barcode(path):
    from PIL import Image

    image = Image.open(path).convert("L")
    dark = [image.getpixel((x, image.height // 3)) < 128 for x in range(image.width)]
    first, last = dark.index(True), len(dark) - 1 - dark[::-1].index(True)
    unit = (last - first + 1) / 95
    modules = "".join("1" if dark[int(first + (i + 0.5) * unit)] else "0" for i in range(95))
    sides, digits = "", ""
    for i in range(6):
        code = modules[3 + 7 * i : 10 + 7 * i]
        side, table = ("L", EAN_LEFT) if code in EAN_LEFT else ("G", EAN_EVEN)
        sides, digits = sides + side, digits + str(table.index(code))
    digits += "".join(str(EAN_RIGHT.index(modules[50 + 7 * i : 57 + 7 * i])) for i in range(6))
    return str(EAN_PARITY.index(sides)) + digits


SUBTITLES = "1\n00:00:00,250 --> 00:00:00,900\nFirst line\n\n2\n00:00:01,000 --> 00:00:01,800\nSecond line\n"


def words(path):
    path.write_text(SUBTITLES, encoding="utf-8")


def subtitled(path):
    """A video that already carries one subtitle track."""
    import av

    with tempfile.TemporaryDirectory() as folder:
        video, text = Path(folder) / "plain.webm", Path(folder) / "words.srt"
        encode(video, video="libvpx-vp9", audio="libopus")
        words(text)
        with av.open(str(video)) as pictures, av.open(str(text)) as lines, av.open(str(path), "w") as out:
            made = {}
            for source in (*pictures.streams, *lines.streams):
                made[source] = out.add_stream_from_template(source)
            for box in (pictures, lines):
                for packet in box.demux():
                    if packet.dts is not None:
                        packet.stream = made[packet.stream]
                        out.mux(packet)


def cut_off(path):
    """A PDF whose index was lost."""
    document(path)
    whole = path.read_bytes()
    path.write_bytes(whole[: whole.rindex(b"xref")])


FIXTURES = {
    "codes.txt": lambda path: path.write_text(EAN[:12] + "\n", encoding="utf-8"),
    "bars.png": barcode,
    "words.srt": words,
    "subbed.mkv": subtitled,
    "cut.pdf": cut_off,
    "agreement.pdf": document,
    "appendix.pdf": document,
    "photo.pdf": lambda path: document(path, photo=True),
    "quiet.wav": tone,
    "tagged.mp3": lambda path: encode(path, audio="libmp3lame", seconds=3, metadata={"title": "TitleMarker", "album": "AlbumMarker"}),
    "clip.webm": lambda path: encode(path, video="libvpx-vp9", audio="libopus"),
}

# What a person does ------------------------------------------------------------

SETTINGS = "[...document.querySelectorAll('.pdf-settings, .tw-settings')].find(e => e.offsetParent)"


# A string or a selector written into a script.
js = css = json.dumps


class Screen:
    """Clicks and typing on the visible settings panel, found by their words."""

    marks = itertools.count(1)

    def __init__(self, window):
        self.window = window

    def mark(self, what, expression):
        """Waits for the element and returns a selector for it."""
        marked = next(self.marks)
        self.window.until(what, f"const S = {SETTINGS}; const e = S && ({expression}); if (!e || e.matches(':disabled')) return false;"
                                f" e.setAttribute('data-ui-new', '{marked}'); return true;", 30)
        return f'[data-ui-new="{marked}"]'

    def tap(self, what, expression):
        self.window.click(self.mark(what, expression))

    def button(self, name):
        self.tap(name, f"[...S.querySelectorAll('button')].find(b => b.offsetParent && b.textContent.trim() === {js(name)})")

    def label(self, name):
        found = "[...S.querySelectorAll('label')].filter(l => l.offsetParent)"
        return f"({found}.find(l => l.textContent.trim() === {js(name)}) || {found}.find(l => l.textContent.trim().startsWith({js(name)})))"

    def toggle(self, name):
        self.tap(name, self.label(name))

    def radio(self, group, choice):
        labels = css(f'[role=radiogroup][aria-label="{group}"] label')
        self.tap(f"{group}: {choice}", f"[...S.querySelectorAll({labels})].find(l => l.textContent.trim() === {js(choice)})")

    def field(self, name, text):
        self.window.type_into(self.mark(name, f"{self.label(name)}?.control"), text)

    def choose(self, label, value):
        """A short list is a row of choices, a long one a drop-down."""
        group = css(f'[role=radiogroup][aria-label="{label}"]')
        box = css(f'[role=combobox][aria-label="{label}"]')
        self.window.until(label, f"const S = {SETTINGS}; return !!(S && (S.querySelector({group}) || S.querySelector({box})))", 30)
        if self.window.js(f"return !!({SETTINGS}).querySelector({group})"):
            choice = css(f'[role=radiogroup][aria-label="{label}"] label[data-value="{value}"]')
            self.tap(label, f"S.querySelector({choice})")
        else:
            self.tap(label, f"S.querySelector({box})")
            option = css(f'.choice-popup [role=option][data-value="{value}"]')
            self.tap(value, f"document.querySelector({option})")

    def upload(self, path):
        self.window.upload(self.mark("the file box", "S.querySelector('input[type=file]')"), path)

    def advanced(self):
        self.window.until("the settings", f"return !!({SETTINGS})", 30)
        self.window.js(f"({SETTINGS}).querySelectorAll('details:not([open]) > summary').forEach(s => s.click())")


def sign(screen):
    screen.button("Signature")
    screen.radio("Make a signature", "Type")
    screen.field("Your name", "Ada Lovelace")
    screen.button("Add to page")
    screen.button("Text")
    screen.field("Text", "Signed by CI")


def fill(screen):
    screen.field("Full name", "Grace")
    screen.toggle("I agree")


def redact(screen):
    screen.button("Add an area to this page")


def header_footer(screen):
    screen.field("Footer centre", "Page {n} of {total}")


def image_watermark(screen):
    from_folder = Path(tempfile.mkdtemp(prefix="filewirl-ui-logo-")) / "logo.png"
    from_folder.write_bytes(red_png())
    screen.upload(from_folder)


def red_png():
    import zlib

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    rows = (b"\0" + b"\xcc\0\0" * 120) * 60
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 120, 60, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def resize(screen):
    screen.choose("Paper", "letter")


def target_size(screen):
    screen.radio("Common limits", "100 KB")


def media_strip(screen):
    screen.advanced()


def add_audio(screen):
    screen.advanced()
    screen.toggle("Repeat until the video ends")


def loudness(screen):
    screen.advanced()
    screen.radio("Loudness target", "-16")


def speed(screen):
    screen.choose("Save as", "webm")
    screen.advanced()
    screen.radio("Speed", "2×")


def owner_password(screen):
    screen.field("Password", "open-me")
    screen.field("Confirm", "open-me")
    screen.advanced()
    screen.field("Owner password", "owner-only")


def bookmarks_off(screen):
    screen.toggle("Keep bookmarks")


def barcode_type(screen):
    screen.choose("Barcode type", "ean13")


def as_vtt(screen):
    screen.choose("Save as", "vtt")


# Checking what was saved --------------------------------------------------------


def pdf(path, pages=3):
    from pypdf import PdfReader

    reader = PdfReader(path)
    assert len(reader.pages) == pages, f"{len(reader.pages)} pages"
    return reader


def pictured(page):
    return bool(page.get("/Resources", {}).get("/XObject"))


def check_sign(path):
    page = pdf(path).pages[0]
    assert "Signed by CI" in page.extract_text(), page.extract_text()
    assert pictured(page), "no signature picture"


def check_fill(path):
    fields = pdf(path).get_fields()
    assert fields["Full name"]["/V"] == "Grace", fields["Full name"]
    assert fields["I agree"].get("/V") not in (None, "/Off"), fields["I agree"]


def check_redact(path):
    pages = pdf(path).pages
    assert "Secret1" not in pages[0].extract_text(), "the marked words are still there"
    assert "Secret2" in pages[1].extract_text(), "an unmarked page lost its words"


def check_header_footer(path):
    for number, page in enumerate(pdf(path).pages, 1):
        assert f"Page {number} of 3" in page.extract_text(), page.extract_text()


def check_watermark(path):
    assert all(pictured(page) for page in pdf(path).pages), "a page has no watermark"


def check_resize(path):
    sizes = [(round(float(p.mediabox.width)), round(float(p.mediabox.height))) for p in pdf(path).pages]
    assert sizes == [(612, 792), (612, 792), (792, 612)], sizes


def check_target_size(path):
    assert path.stat().st_size <= 100_000, path.stat().st_size
    pdf(path)


def length(path):
    import av

    with av.open(str(path)) as container:
        return container.duration / av.time_base, len(container.streams.audio)


def check_media_strip(path):
    data = path.read_bytes()
    assert b"TitleMarker" not in data and b"AlbumMarker" not in data, "tags remain"
    assert abs(length(path)[0] - 3) < 0.3


def check_add_audio(path):
    seconds, audio = length(path)
    assert audio == 1 and abs(seconds - 2) < 0.3, (seconds, audio)


def check_loudness(path):
    import av

    total, count = 0.0, 0
    with av.open(str(path)) as container:
        channels = container.streams.audio[0].codec_context.channels
        resampler = av.AudioResampler(format="s16", layout="mono" if channels == 1 else "stereo")
        for frame in container.decode(audio=0):
            for out in resampler.resample(frame):
                data = array("h", bytes(out.planes[0])[: out.samples * channels * 2])
                total += sum(v * v for v in data)
                count += out.samples
    # Loudness adds the channels' power together (ITU-R BS.1770), so a stereo
    # file reaches the target with each side 3 dB lower. Windows' AAC encoder
    # writes stereo. At 997 Hz the sum in dBFS is the loudness in LUFS.
    assert channels in (1, 2), f"{channels} channels"
    level = 10 * math.log10(total / count / 32768**2)
    assert abs(level + 16) < 2, f"{level:.1f} LUFS, not about -16"


def check_speed(path):
    seconds = length(path)[0]
    assert abs(seconds - 1) < 0.25, seconds


def check_owner_password(path):
    from pypdf import PasswordType, PdfReader

    reader = PdfReader(path)
    assert reader.is_encrypted, "not protected"
    assert reader.decrypt("open-me") == PasswordType.USER_PASSWORD
    assert reader.decrypt("owner-only") == PasswordType.OWNER_PASSWORD


def check_bookmarks_off(path):
    assert not pdf(path, 6).outline, "bookmarks were kept"


def check_barcode(path):
    assert read_barcode(path) == EAN, read_barcode(path)


def check_barcode_text(path):
    assert EAN in path.read_text("utf-8"), path.read_text("utf-8")


def check_subtitles(path):
    text = path.read_text("utf-8-sig")
    assert "First line" in text and "Second line" in text, text


def check_vtt(path):
    assert path.read_text("utf-8-sig").startswith("WEBVTT")
    check_subtitles(path)


def check_added(path):
    import av

    with av.open(str(path)) as container:
        track = container.streams.subtitles[0]
        assert sum(1 for p in container.demux(track) if p.size) == 2


def check_repair(path):
    assert "Secret3" in pdf(path).pages[2].extract_text()


# tool, input files, what to do, the new file's ending, how to check it
JOBS = [
    ("pdf-sign", ["agreement.pdf"], sign, ".pdf", check_sign),
    ("pdf-fill", ["agreement.pdf"], fill, ".pdf", check_fill),
    ("pdf-redact", ["agreement.pdf"], redact, ".pdf", check_redact),
    ("pdf-header-footer", ["agreement.pdf"], header_footer, ".pdf", check_header_footer),
    ("pdf-image-watermark", ["agreement.pdf"], image_watermark, ".pdf", check_watermark),
    ("pdf-resize", ["agreement.pdf"], resize, ".pdf", check_resize),
    ("pdf-target-size", ["photo.pdf"], target_size, ".pdf", check_target_size),
    ("pdf-protect", ["agreement.pdf"], owner_password, ".pdf", check_owner_password),
    ("pdf-merge", ["agreement.pdf", "appendix.pdf"], bookmarks_off, ".pdf", check_bookmarks_off),
    ("media-strip", ["tagged.mp3"], media_strip, ".mp3", check_media_strip),
    ("video-add-audio", ["quiet.wav", "clip.webm"], add_audio, ".webm", check_add_audio),
    ("audio-convert", ["quiet.wav"], loudness, "", check_loudness),
    ("video-convert", ["clip.webm"], speed, ".webm", check_speed),
    ("barcode-create", ["codes.txt"], barcode_type, ".png", check_barcode),
    ("barcode-read", ["bars.png"], None, ".txt", check_barcode_text),
    ("subtitle-convert", ["words.srt"], as_vtt, ".vtt", check_vtt),
    ("subtitle-extract", ["subbed.mkv"], None, ".srt", check_subtitles),
    ("subtitle-add", ["clip.webm", "words.srt"], None, ".webm", check_added),
    ("pdf-repair", ["cut.pdf"], None, ".pdf", check_repair),
]
# Buttons that ask before they save.
CONFIRM = {"pdf-redact": "Redact and save"}


def confirm(window, tool):
    if name := CONFIRM.get(tool):
        time.sleep(0.5)
        screen = Screen(window)
        screen.tap(name, f"[...document.querySelectorAll('dialog[open] button')].find(b => b.textContent.trim() === {js(name)})")
