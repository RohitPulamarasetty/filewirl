#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Build faithful brand derivatives (Python, Pillow, fonttools[woff])."""
import base64
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageOps

ROOT = Path(__file__).resolve().parents[1]
MASTER = ROOT / "filewirl_logo_new.png"
EXPECTED = "a33c16e81f252f027c095b4e94c1ce6c4d911aaf514966c720da3af6335ce16a"
if hashlib.sha256(MASTER.read_bytes()).hexdigest() != EXPECTED:
    raise SystemExit("Official logo checksum changed; review the source before rebuilding.")
brand = ROOT / "assets/brand"
web = ROOT / "website/assets"
source = Image.open(MASTER).convert("RGBA")
# Ignore almost invisible export pixels when computing optical padding.
bounds = source.getchannel("A").point(lambda a: 255 if a >= 16 else 0).getbbox()
x0, y0, x1, y1 = bounds
mark = source.crop((x0 - 8, y0 - 8, x1 + 8, y1 + 8))

def logo(size, fill=.94):
    result = Image.new("RGBA", (size, size))
    scaled = mark.copy()
    scaled.thumbnail((round(size * fill), round(size * fill)), Image.Resampling.LANCZOS)
    result.alpha_composite(scaled, ((size-scaled.width)//2, (size-scaled.height)//2))
    return result

for size in (96, 192):
    if size == 192:
        logo(size).save(brand / f"filewirl-{size}.png", optimize=True)
    logo(size).save(web / f"filewirl-{size}.png", optimize=True)
# App icons (filewirl-512.png, .ico, .icns) and the menu-bar mark come from
# scripts/build-menubar-glyph.py: a white mark on an indigo plate.
header = brand / "readme-header.svg"
header.write_text(re.sub(r'data:image/png;base64,[A-Za-z0-9+/=]+', "data:image/png;base64," + base64.b64encode((brand/"filewirl-192.png").read_bytes()).decode(), header.read_text()))
# The social preview (website/assets/social-preview.jpg) is a curated 1200x630 image,
# not generated here; see docs/website.md for how it was prepared.
