#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Draw the picture behind the icons in the Filewirl disk image.

It shows where to drag the app and what to do if macOS says it cannot verify it
(the preview is not notarized yet). Usage: make-dmg-background.py OUTPUT.png
The window is 660x420 points; the image is drawn at 2x so it stays sharp.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

WIDTH, HEIGHT, SCALE = 660, 420, 2
FONTS = [
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/Helvetica.ttc",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
]


def font(size, bold=False):
    for path in FONTS:
        try:
            face = ImageFont.truetype(path, size * SCALE)
            if bold:
                try:
                    face.set_variation_by_name("Bold")
                except Exception:
                    pass
            return face
        except OSError:
            continue
    return ImageFont.load_default()


def main(output):
    image = Image.new("RGB", (WIDTH * SCALE, HEIGHT * SCALE), (244, 245, 250))
    draw = ImageDraw.Draw(image)

    def text(xy, content, size, fill, bold=False, anchor="la"):
        draw.text((xy[0] * SCALE, xy[1] * SCALE), content, font=font(size, bold), fill=fill, anchor=anchor)

    text((WIDTH / 2, 34), "Drag Filewirl into Applications", 21, (28, 30, 40), bold=True, anchor="ma")
    # An arrow between the two icons (icons sit at x=170 and x=490, y=180).
    y = 180 * SCALE
    draw.line((250 * SCALE, y, 400 * SCALE, y), fill=(92, 106, 220), width=5 * SCALE // 2)
    draw.polygon([(412 * SCALE, y), (392 * SCALE, y - 12 * SCALE), (392 * SCALE, y + 12 * SCALE)], fill=(92, 106, 220))
    # Panel for the first-launch note.
    draw.rounded_rectangle((36 * SCALE, 276 * SCALE, (WIDTH - 36) * SCALE, 392 * SCALE), radius=14 * SCALE, fill=(255, 255, 255), outline=(214, 217, 232), width=2)
    text((54, 288), "Opening it the first time", 13, (28, 30, 40), bold=True)
    lines = [
        "macOS may say it can’t verify Filewirl, because this preview isn’t",
        "notarized yet. Nothing is wrong. Choose Done, then open",
        "System Settings → Privacy & Security, scroll to Security and",
        "choose Open Anyway next to Filewirl. You only do this once.",
    ]
    for i, line in enumerate(lines):
        text((54, 312 + i * 18), line, 12, (70, 74, 92))
    Path(output).parent.mkdir(parents=True, exist_ok=True)
    image.save(output, dpi=(72 * SCALE, 72 * SCALE), optimize=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
