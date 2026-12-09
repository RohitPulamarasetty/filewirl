#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Make the solid white menu-bar glyph (assets/brand/filewirl-template.png) and the
website tab icons (website/assets/favicon.ico, favicon-192.png, apple-touch-icon.png).

The silver mark has dark shading, so using its brightness as transparency made the
menu-bar icon faint. This keeps the official logo's own shapes (the ring and the
page) but fills them solid and cuts the page lines out, so the macOS template image
is a clear white mark on any menu bar. Needs numpy, scipy and Pillow; run it only
when the logo changes (build-brand.py leaves this file alone).
"""
import hashlib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ndi

ROOT = Path(__file__).resolve().parents[1]
MASTER = ROOT / "filewirl_logo_new.png"
EXPECTED = "a33c16e81f252f027c095b4e94c1ce6c4d911aaf514966c720da3af6335ce16a"
if hashlib.sha256(MASTER.read_bytes()).hexdigest() != EXPECTED:
    raise SystemExit("Official logo checksum changed; review the source before rebuilding.")

pixels = np.array(Image.open(MASTER).convert("RGBA")).astype(float)
alpha = pixels[..., 3] / 255 > 0.5
lum = pixels[..., :3].mean(axis=2)

# The mark is a ring orbiting a page. The ring's shape comes from the official logo
# itself; the page is redrawn as a clean rounded sheet with a folded corner (its
# position measured from the logo), with two bars cut out of it and a clear gap round
# it, so the ring reads as passing behind the page.
height, width = alpha.shape
left, top, right, bottom, fold, radius, scale = 392, 367, 833, 894, 135, 44, 4
sheet = Image.new("L", (width * scale, height * scale), 0)
pen = ImageDraw.Draw(sheet)
corners = [(left + radius, top), (right - fold, top), (right, top + fold), (right, bottom - radius),
           (right - radius, bottom), (left + radius, bottom), (left, bottom - radius), (left, top + radius)]
pen.polygon([(x * scale, y * scale) for x, y in corners], fill=255)
for cx, cy in ((left + radius, top + radius), (right - radius, bottom - radius), (left + radius, bottom - radius)):
    pen.ellipse(((cx - radius) * scale, (cy - radius) * scale, (cx + radius) * scale, (cy + radius) * scale), fill=255)
page = np.array(sheet.resize((width, height), Image.Resampling.LANCZOS)) > 128
bars = Image.new("L", (width, height), 0)
pen = ImageDraw.Draw(bars)
for box in ((475, 553, 738, 599), (474, 629, 711, 674)):
    pen.rounded_rectangle(box, radius=(box[3] - box[1]) // 2, fill=255)
ring = alpha & ~ndi.binary_dilation(page, iterations=16)
glyph = ring | (page & ~(np.array(bars) > 0))
coverage = np.clip(ndi.gaussian_filter(glyph.astype(float), 1.2) * 1.7 - 0.35, 0, 1)

ys, xs = np.where(coverage > 0.05)
box = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)
mask = Image.fromarray((coverage * 255).astype("uint8"), "L").crop(box)
side = max(mask.size)
square = Image.new("L", (side, side), 0)
square.paste(mask, ((side - mask.width) // 2, (side - mask.height) // 2))
size, fill = 44, 0.92  # 22 points at 2x, with a little air round the mark
inner = square.resize((round(size * fill),) * 2, Image.Resampling.LANCZOS)
final = Image.new("L", (size, size), 0)
final.paste(inner, ((size - inner.width) // 2, (size - inner.height) // 2))
out = Image.new("RGBA", (size, size), (255, 255, 255, 0))
out.putalpha(final)
out.save(ROOT / "assets/brand/filewirl-template.png", optimize=True)
print("wrote assets/brand/filewirl-template.png")

# Tab icons: the white mark on an indigo plate, so it stands out on light and dark
# browser chrome alike instead of blending in as silver on silver or on dark.
def plate(px, fill):
    big = px * 4
    top, bottom = np.array((92, 106, 244)), np.array((44, 55, 184))
    column = (top + (bottom - top) * np.linspace(0, 1, big)[:, None]).astype("uint8")
    base = Image.fromarray(np.repeat(column[:, None, :], big, axis=1), "RGB")
    shape = Image.new("L", (big, big), 0)
    ImageDraw.Draw(shape).rounded_rectangle((0, 0, big - 1, big - 1), radius=round(big * 0.22), fill=255)
    mark = square.resize((round(big * fill),) * 2, Image.Resampling.LANCZOS)
    layer = Image.new("L", (big, big), 0)
    layer.paste(mark, ((big - mark.width) // 2, (big - mark.height) // 2))
    base.paste(Image.new("RGB", (big, big), (255, 255, 255)), mask=layer)
    result = base.convert("RGBA")
    result.putalpha(shape)
    return result.resize((px, px), Image.Resampling.LANCZOS)

web = ROOT / "website/assets"
fills = {16: 0.80, 24: 0.78, 32: 0.76, 48: 0.72, 64: 0.70, 128: 0.68, 256: 0.66}
plate(256, fills[256]).save(
    web / "favicon.ico",
    sizes=[(n, n) for n in fills],
    append_images=[plate(n, f) for n, f in fills.items() if n != 256],
)
plate(192, 0.68).save(web / "favicon-192.png", optimize=True)
# Home-screen icons are not rounded by the page; the system rounds them.
touch = plate(180, 0.68)
flat = Image.new("RGB", touch.size, (44, 55, 184))
flat.paste(touch, mask=touch.getchannel("A"))
flat.save(web / "apple-touch-icon.png", optimize=True)
print("wrote website tab icons")

# App icons for every desktop (macOS, Windows, Linux): the same plate and white mark,
# so the Dock, taskbar and launcher icon is as clear as the tab icon.
import subprocess, tempfile
brand = ROOT / "assets/brand"
plate(512, 0.66).save(brand / "filewirl-512.png", optimize=True)
plate(256, 0.66).save(
    brand / "filewirl.ico",
    sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)],
    append_images=[plate(n, f) for n, f in fills.items() if n != 256],
)
with tempfile.TemporaryDirectory() as temporary:
    iconset = Path(temporary) / "filewirl.iconset"
    iconset.mkdir()
    for edge in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            name = f"icon_{edge}x{edge}" + ("@2x" if scale == 2 else "") + ".png"
            plate(edge * scale, 0.66 if edge * scale >= 64 else 0.78).save(iconset / name)
    subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(brand / "filewirl.icns")], check=True)
print("wrote app icons")
