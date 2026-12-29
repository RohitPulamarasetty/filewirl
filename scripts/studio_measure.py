"""Reads what Studio saved with libraries that are not Filewirl's own code."""
import csv
import hashlib
import io
import json
import shutil
import subprocess
import tarfile
import wave
import zipfile
from pathlib import Path

import av
import openpyxl
import py7zr
from PIL import Image, ImageSequence
from pypdf import PdfReader, PdfWriter

try:
    import pillow_heif
    pillow_heif.register_heif_opener()
except ImportError:
    pass

short = lambda data: hashlib.sha256(data).hexdigest()[:12]
PASSWORDS = ("", "test-pass", "open-me", "s3cret-test")
IMAGES = {".jpg", ".jpeg", ".png", ".webp", ".tif", ".tiff", ".bmp", ".gif", ".ico", ".avif", ".heic", ".jp2"}
MEDIA = {".mp4", ".mov", ".m4v", ".mkv", ".webm", ".avi", ".mp3", ".m4a", ".aac", ".flac", ".ogg", ".opus", ".aiff", ".aif", ".caf", ".alac"}


def picture(data):
    with Image.open(io.BytesIO(data)) as image:
        frames = [(short(f.convert("RGBA").tobytes()), f.info.get("duration")) for f in ImageSequence.Iterator(image)]
        exif = image.getexif()
        return {"format": image.format, "size": image.size, "mode": image.mode, "frames": frames, "dpi": image.info.get("dpi"), "loop": image.info.get("loop"), "sizes": sorted(image.info.get("sizes", [])),
                "exif": sorted(exif), "gps": bool(exif.get_ifd(0x8825)), "icc": bool(image.info.get("icc_profile")), "progressive": bool(image.info.get("progressive")), "bytes": len(data)}


def drawn(data):
    """How each page looks, drawn by Poppler: placement, size and colour show here and not in the text."""
    if not shutil.which("pdftoppm"):
        return None
    for password in PASSWORDS:
        done = subprocess.run(["pdftoppm", "-r", "50", *(["-upw", password] if password else []), "-"], input=data, capture_output=True, timeout=60)
        if done.returncode == 0 and done.stdout:
            break
    return short(done.stdout) if done.stdout else "not drawn"


def document(data):
    reader = PdfReader(io.BytesIO(data))
    if reader.is_encrypted:
        opened = next((p for p in PASSWORDS if reader.decrypt(p)), None)
        if opened is None:
            return {"encrypted": True}
    pages = [{"text": p.extract_text(), "box": [round(float(v), 1) for v in p.mediabox], "crop": [round(float(v), 1) for v in p.cropbox], "rotate": p.rotation, "drawing": short(p.get_contents().get_data()) if p.get_contents() else "",
              "images": sorted((i.image.size if i.image else (0, 0)) + (len(i.data),) for i in p.images), "notes": len(p.get("/Annots") or [])} for p in reader.pages]
    # A protected copy is salted anew each time, which alone moves its size by a few bytes: count what it holds.
    size = len(data) if not reader.is_encrypted else sum(len(o._data) for o in PdfWriter(clone_from=reader)._objects if hasattr(o, "_data"))
    meta = {k: str(v) for k, v in (reader.metadata or {}).items() if "Date" not in k}
    fields = {k: str(v.get("/V")) for k, v in (reader.get_fields() or {}).items()}
    return {"drawn": drawn(data), "pages": pages, "meta": meta, "outline": len(reader.outline), "encrypted": reader.is_encrypted, "rights": int(reader.user_access_permissions or 0) if reader.is_encrypted else None, "fields": fields, "xmp": reader.xmp_metadata is not None, "bytes": size}


def media(path):
    with av.open(str(path)) as box:
        streams = [{"type": s.type, "codec": s.codec_context.name if s.codec_context else "?", "profile": getattr(s.codec_context, "profile", None) if s.type != "subtitle" else None, "language": s.metadata.get("language"), "disposition": str(s.disposition) if hasattr(s, "disposition") else None} for s in box.streams]
        tags = {k: v for k, v in box.metadata.items() if k not in ("creation_time", "encoder")}
        seconds = round((box.duration or 0) / av.time_base, 1)
        held = 0
        looks = hashlib.sha256()
        for i, stream in enumerate(box.streams):
            if stream.type == "video":
                c = stream.codec_context
                streams[i].update(size=(c.width, c.height), fps=round(float(stream.average_rate or 0), 2), pix=c.pix_fmt)
            elif stream.type == "audio":
                c = stream.codec_context
                streams[i].update(rate=c.sample_rate, channels=c.layout.nb_channels if c.layout else 0, bits=c.format.name if c.format else "")
        words = {}
        if any(s.type == "subtitle" for s in box.streams):
            for packet in box.demux(*[s for s in box.streams if s.type == "subtitle"]):
                if packet.size:
                    words.setdefault(packet.stream_index, []).append([round(float(packet.pts * packet.time_base), 2), bytes(packet).decode("utf-8", "replace")[:60]])
            box.seek(0)
        for packet in box.demux(*[s for s in box.streams if s.type in ("video", "audio")]):
            held += packet.size
            for frame in packet.decode():
                looks.update(bytes(frame.planes[0]))
        # Of the sound and pictures alone: a short file's own headers would count as much.
        rate = round(held * 8 * av.time_base / box.duration) if box.duration else None
    return {"streams": streams, "tags": tags, "seconds": seconds, "rate": rate, "decoded": looks.hexdigest()[:12], "words": words, "bytes": path.stat().st_size}


def entries(items):
    return {name: short(data) for name, data in sorted(items)}


def measure(path):
    """A comparable description of one output. Raises when the file cannot be read."""
    path = Path(path)
    kind = path.suffix.lower()
    if path.is_dir():
        return {"folder": {p.relative_to(path).as_posix(): measure(p) for p in sorted(path.rglob("*")) if p.is_file()}}
    data = path.read_bytes()
    assert data, f"{path.name} is empty"
    if kind in IMAGES:
        return picture(data)
    if kind == ".pdf":
        return document(data)
    if kind == ".wav":
        with wave.open(str(path)) as w:
            return {"rate": w.getframerate(), "channels": w.getnchannels(), "bits": w.getsampwidth() * 8, "frames": w.getnframes(), "samples": short(w.readframes(w.getnframes()))}
    if kind in MEDIA:
        return media(path)
    if kind in (".xlsx", ".xlsm"):
        return {"sheets": {s.title: [list(r) for r in s.iter_rows(values_only=True)] for s in openpyxl.load_workbook(io.BytesIO(data))}}
    if kind in (".zip", ".docx", ".odt", ".epub", ".ods", ".pptx"):
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            items = z.infolist()
            locked = any(i.flag_bits & 1 for i in items)
            found = {"methods": sorted({i.compress_type for i in items}), "packed": sum(i.compress_size for i in items) if kind == ".zip" else None, "locked": locked}
            if any(i.compress_type == 99 for i in items):  # AES, which zipfile cannot open
                return {**found, "names": sorted(i.filename for i in items)}
            if locked:
                z.setpassword(b"s3cret-test")
            assert z.testzip() is None
            return {**found, "entries": entries((i.filename, z.read(i)) for i in items)}
    if kind == ".7z":
        with py7zr.SevenZipFile(io.BytesIO(data)) as z:
            return {"names": sorted(z.getnames()), "locked": z.needs_password(), "bytes": len(data)}
    if kind == ".tar" or path.name.endswith((".tar.gz", ".tar.xz", ".tar.bz2", ".tgz")):
        with tarfile.open(fileobj=io.BytesIO(data)) as t:
            return {"entries": entries((m.name, t.extractfile(m).read()) for m in t if m.isfile()), "bytes": len(data)}
    if kind == ".json":
        json.loads(data)
    if kind == ".csv":
        list(csv.reader(io.StringIO(data.decode("utf-8-sig", "replace"))))
    return {"raw": short(data), "bytes": len(data), "head": data[:160].decode("utf-8", "replace")}


def differences(a, b, path=""):
    """The names of what differs, for a report a person can read."""
    if type(a) is not type(b):
        return [path or "kind"]
    if isinstance(a, dict):
        return [d for k in sorted({*a, *b}, key=str) for d in (differences(a[k], b[k], f"{path}.{k}".strip(".")) if k in a and k in b else [f"{path}.{k}".strip(".")])]
    if isinstance(a, list):
        return [f"{path} count {len(a)}→{len(b)}"] if len(a) != len(b) else [d for i, (x, y) in enumerate(zip(a, b)) for d in differences(x, y, f"{path}[{i}]")]
    return [] if a == b else [f"{path} {str(a)[:30]}→{str(b)[:30]}".replace("\n", " ")]
