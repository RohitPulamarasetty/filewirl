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

# The page is the large dark region; the two lines are bright holes inside it.
dark = alpha & (lum < 85)
labels, count = ndi.label(dark)
sizes = ndi.sum(dark, labels, range(1, count + 1))
core = labels == (1 + int(np.argmax(sizes)))
page = ndi.binary_fill_holes(core)
holes = page & ~core & (lum >= 110)
hole_labels, hole_count = ndi.label(holes)
hole_sizes = ndi.sum(holes, hole_labels, range(1, hole_count + 1))
lines = np.isin(hole_labels, [i + 1 for i, s in enumerate(hole_sizes) if s > 1500])

# Redraw the lines as clean rounded bars.
bars = Image.new("L", lines.shape[::-1], 0)
draw = ImageDraw.Draw(bars)
for box in ndi.find_objects(ndi.label(lines)[0]):
    y0, y1, x0, x1 = box[0].start, box[0].stop, box[1].start, box[1].stop
    draw.rounded_rectangle((x0, y0, x1, y1), radius=(y1 - y0) // 2, fill=255)
lines = np.array(bars) > 0

page = ndi.binary_closing(page, structure=np.ones((3, 3)), iterations=10)
edge = ndi.binary_dilation(page, iterations=11) & ~ndi.binary_dilation(page, iterations=2)
glyph = alpha & ~edge & ~ndi.binary_dilation(lines, iterations=1)
glyph = ndi.binary_opening(glyph, iterations=3)
coverage = np.clip(ndi.gaussian_filter(glyph.astype(float), 1.3) * 1.7 - 0.35, 0, 1)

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
