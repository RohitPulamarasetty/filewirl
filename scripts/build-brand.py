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
MASTER = ROOT / "assets/brand/filewirl-logo-source.png"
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
# A pale lavender plate: the silver and graphite mark stands out on it, and it
# doesn't sink into dark docks, taskbars and tab strips.
def plate():
    shade = Image.new("RGBA", (1, 1024))
    for y in range(1024):
        shade.putpixel((0, y), tuple(round(a + (b - a) * y / 1023) for a, b in zip((236, 234, 255), (196, 198, 255))) + (255,))
    return shade.resize((1024, 1024))

icon = Image.new("RGBA", (1024, 1024))
corners = Image.new("L", (1024, 1024))
ImageDraw.Draw(corners).rounded_rectangle((14, 14, 1010, 1010), radius=222, fill=255)
icon.paste(plate(), (0, 0), corners)
ImageDraw.Draw(icon).rounded_rectangle((14, 14, 1010, 1010), radius=222, outline="#aeb0ee", width=3)
icon.alpha_composite(logo(1024, .86))
icon.resize((512, 512), Image.Resampling.LANCZOS).save(brand / "filewirl-512.png", optimize=True)
icon.save(brand / "filewirl.ico", sizes=[(s,s) for s in (16,24,32,48,64,128,256)])
# Browsers, search results and phones put their own shape around a site icon, so
# the web set is a full-bleed opaque square: no transparent margin to turn white.
tile = plate()
tile.alpha_composite(logo(1024, .9))
for name, size in (("favicon-96.png", 96), ("icon-192.png", 192), ("icon-512.png", 512), ("apple-touch-icon.png", 180)):
    tile.resize((size, size), Image.Resampling.LANCZOS).convert("RGB").save(web / name, optimize=True)
tile.save(web / "filewirl.ico", sizes=[(s,s) for s in (16,32,48,64,128,256)])
for copy, original in (("favicon.ico", "filewirl.ico"), ("apple-touch-icon.png", "apple-touch-icon.png")):
    (web.parent / copy).write_bytes((web / original).read_bytes())
# The macOS menu-bar template (assets/brand/filewirl-template.png) is made by
# scripts/build-menubar-glyph.py: a solid white mark, not the silver shading.
with tempfile.TemporaryDirectory() as temporary:
    iconset = Path(temporary) / "filewirl.iconset"
    iconset.mkdir()
    for size in (16,32,128,256,512):
        for scale in (1,2):
            name = f"icon_{size}x{size}" + ("@2x" if scale == 2 else "") + ".png"
            icon.resize((size*scale,size*scale), Image.Resampling.LANCZOS).save(iconset/name)
    subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(brand/"filewirl.icns")], check=True)
header = brand / "readme-header.svg"
header.write_text(re.sub(r'data:image/png;base64,[A-Za-z0-9+/=]+', "data:image/png;base64," + base64.b64encode((brand/"filewirl-192.png").read_bytes()).decode(), header.read_text()))
# The social preview (website/assets/social-preview.jpg) is a curated 1200x630 image,
# not generated here; see website/README.md.
