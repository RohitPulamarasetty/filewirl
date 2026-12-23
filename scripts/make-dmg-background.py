#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Draw the picture behind the icons in the Filewirl disk image.

It shows where to drag the app. With --unnotarized it also says what
macOS will ask. Usage: make-dmg-background.py OUTPUT.png [--unnotarized]
Everything sits in the top 352 points: people who show Finder's path and status
bars see less of the window. The window is 660x440 points; the image is drawn at 2x so it stays sharp.
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

WIDTH, HEIGHT, SCALE = 660, 440, 2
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


def main(output, unnotarized):
    image = Image.new("RGB", (WIDTH * SCALE, HEIGHT * SCALE), (244, 245, 250))
    draw = ImageDraw.Draw(image)

    def text(xy, content, size, fill, bold=False, anchor="la"):
        draw.text((xy[0] * SCALE, xy[1] * SCALE), content, font=font(size, bold), fill=fill, anchor=anchor)

    text((WIDTH / 2, 28), "Drag Filewirl into Applications", 21, (28, 30, 40), bold=True, anchor="ma")
    # An arrow between the two icons (icons sit at x=170 and x=490, y=150).
    y = 150 * SCALE
    draw.line((250 * SCALE, y, 400 * SCALE, y), fill=(92, 106, 220), width=5 * SCALE // 2)
    draw.polygon([(412 * SCALE, y), (392 * SCALE, y - 12 * SCALE), (392 * SCALE, y + 12 * SCALE)], fill=(92, 106, 220))
    if unnotarized:
        first_launch(draw, text)
    else:
        text((WIDTH / 2, 276), "Then open Filewirl from Applications. It lives in the menu bar.", 13, (70, 74, 92), anchor="ma")
    Path(output).parent.mkdir(parents=True, exist_ok=True)
    image.save(output, dpi=(72 * SCALE, 72 * SCALE), optimize=True)


def first_launch(draw, text):
    draw.rounded_rectangle((36 * SCALE, 240 * SCALE, (WIDTH - 36) * SCALE, 344 * SCALE), radius=14 * SCALE, fill=(255, 255, 255), outline=(214, 217, 232), width=2)
    text((54, 252), "Opening it the first time", 13, (28, 30, 40), bold=True)
    lines = [
        "macOS will say it can’t verify Filewirl, because the app isn’t notarized by Apple. Choose Done.",
        "If you trust where you got it, open System Settings → Privacy & Security, scroll to Security",
        "and choose Open Anyway next to Filewirl. You only do this once.",
    ]
    for i, line in enumerate(lines):
        text((54, 276 + i * 19), line, 12, (70, 74, 92))


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3) or sys.argv[2:] not in ([], ["--unnotarized"]):
        raise SystemExit(__doc__)
    main(sys.argv[1], len(sys.argv) == 3)
