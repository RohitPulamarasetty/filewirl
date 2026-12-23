#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Rohit Kumar Pulamarasetty
# SPDX-License-Identifier: Apache-2.0
"""Make the Windows installer pictures and the smaller Linux icons from the official logo.

    make-installer-art.py    rewrite apps/studio/src-tauri/{windows/*.bmp,icons/*.png}

NSIS wants 24-bit BMP files: 164x314 beside the welcome and finish pages and
150x57 above the others. Needs Pillow; the results are committed.
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
TAURI = ROOT / "apps/studio/src-tauri"
LOGO = Image.open(ROOT / "assets/brand/filewirl-512.png").convert("RGBA")


def logo(size):
    return LOGO.resize((size, size), Image.LANCZOS)


def sidebar():
    top, bottom = (20, 24, 54), (74, 72, 190)  # navy to indigo
    column = Image.new("RGB", (1, 314))
    for y in range(314):
        k = (y / 313) ** 1.4
        column.putpixel((0, y), tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)))
    image = column.resize((164, 314))
    mark = logo(96)
    image.paste(mark, (34, 72), mark)
    return image


def header():
    image = Image.new("RGB", (150, 57), "white")
    mark = logo(43)
    image.paste(mark, (100, 7), mark)
    return image


def main():
    sidebar().save(TAURI / "windows/sidebar.bmp")
    header().save(TAURI / "windows/header.bmp")
    (TAURI / "icons").mkdir(exist_ok=True)
    for size in (32, 128, 256):
        logo(size).save(TAURI / f"icons/{size}x{size}.png", optimize=True)


if __name__ == "__main__":
    main()
