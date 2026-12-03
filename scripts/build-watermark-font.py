#!/usr/bin/env python3
"""Build the renamed OFL watermark font without replacing source or existing assets."""
import hashlib
import os
from pathlib import Path
import tempfile
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
source = ROOT / "website/assets/fonts/mona-sans.woff2"
destination = ROOT / "assets/fonts/filewirl-sans.ttf"
before = hashlib.sha256(source.read_bytes()).hexdigest()
font = TTFont(source, recalcTimestamp=False)
original_cmap = font.getBestCmap()
original_glyphs = font.getGlyphOrder()
original_metrics = dict(font["hmtx"].metrics)
# OFL regards a format conversion as a modified version. Respect reserved "Mona".
names = {1: "Filewirl Sans", 3: "FilewirlSans-1.0", 4: "Filewirl Sans", 6: "FilewirlSans", 16: "Filewirl Sans", 25: "FilewirlSans"}
for record in font["name"].names:
    if record.nameID in names:
        record.string = names[record.nameID].encode(record.getEncoding())
    elif record.nameID not in {0, 7, 8, 9, 10, 11, 12, 13, 14}:
        value = record.toUnicode().replace("Mona Sans", "Filewirl Sans").replace("MonaSans", "FilewirlSans").replace("Mona", "Filewirl")
        record.string = value.encode(record.getEncoding())
font.flavor = None
destination.parent.mkdir(parents=True, exist_ok=True)
handle, name = tempfile.mkstemp(prefix=".watermark-font-", dir=destination.parent)
os.close(handle)
staged = Path(name)
try:
    font.save(staged)
    checked = TTFont(staged, recalcTimestamp=False)
    assert checked.getBestCmap() == original_cmap
    assert checked.getGlyphOrder() == original_glyphs
    assert checked["hmtx"].metrics == original_metrics
    assert all("Mona" not in record.toUnicode() for record in checked["name"].names if record.nameID in names)
    assert staged.stat().st_size <= 4 * 1024 * 1024
    assert hashlib.sha256(source.read_bytes()).hexdigest() == before
    os.chmod(staged, 0o644)
    if destination.exists():
        assert destination.read_bytes() == staged.read_bytes(), "Existing font differs; refusing to overwrite it."
    else:
        os.link(staged, destination)
    licence = source.with_name("MonaSans-OFL.txt").read_bytes()
    notice = destination.with_name("OFL.txt")
    if notice.exists():
        assert notice.read_bytes() == licence, "Existing font licence differs."
    else:
        with notice.open("xb") as output:
            output.write(licence)
    print(f"Validated renamed OFL font: {len(original_glyphs)} glyphs; source unchanged.")
finally:
    staged.unlink(missing_ok=True)
