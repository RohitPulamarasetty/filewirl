#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Build faithful brand derivatives (Python, Pillow, fonttools[woff])."""
import base64
import hashlib
from io import BytesIO
from pathlib import Path
import re
import subprocess
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageOps
from fontTools.ttLib import TTFont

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
# A dark, quiet plate keeps the silver mark legible against every desktop.
icon = Image.new("RGBA", (1024, 1024))
draw = ImageDraw.Draw(icon)
draw.rounded_rectangle((14, 14, 1010, 1010), radius=222, fill="#1b1e24", outline="#555b65", width=3)
icon.alpha_composite(logo(1024, .86))
icon.resize((512, 512), Image.Resampling.LANCZOS).save(brand / "filewirl-512.png", optimize=True)
icon.save(brand / "filewirl.ico", sizes=[(s,s) for s in (16,24,32,48,64,128,256)])
(web / "filewirl.ico").write_bytes((brand / "filewirl.ico").read_bytes())
# macOS template images use only alpha, never the source's silver shading.
template = logo(44)
alpha = ImageChops.multiply(template.getchannel("A"), ImageOps.grayscale(template))
template = Image.new("RGBA", template.size, (0, 0, 0, 0))
template.putalpha(alpha)
template.save(brand / "filewirl-template.png", optimize=True)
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
font = TTFont(web / "fonts/mona-sans.woff2")
font.flavor = None
buffer = BytesIO()
font.save(buffer)
font_bytes = buffer.getvalue()
social = Image.new("RGB", (1200,630), "#090a0d")
social.paste(logo(160), (520,70), logo(160))
draw = ImageDraw.Draw(social)
for text, y, size, color in [("All your file tools.",255,76,"#f6f7fa"),("One app.",345,76,"#aab3c5"),("Filewirl · Open source · Offline first",505,25,"#aab3c5")]:
    draw.text((600,y), text, font=ImageFont.truetype(BytesIO(font_bytes),size), fill=color, anchor="mt")
social.save(web / "social-preview.png", optimize=True)
