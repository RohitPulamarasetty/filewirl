#!/usr/bin/env python3
"""Write a release's notes with the signing status its files really have.

    release-notes.py VERSION --notarized yes|no|unknown [--windows-installer FILE] [--no-updates]

Prints docs/release-notes-VERSION.md without its "not published" line. The text
between the signing markers is replaced, so a signed build is never described
as unsigned, nor an unsigned one as signed. Without --windows-installer the
Windows state is left out (the macOS half of a release is built first).
"""
import argparse
import re
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MARKED = re.compile(r"<!-- signing -->.*?<!-- /signing -->", re.S)


def has_signature(path):
    """True when a Windows program carries an Authenticode signature block.

    Its trust is checked where it is signed, on Windows; here only an installer
    with no signature at all has to be told apart from a signed one."""
    data = Path(path).read_bytes()
    if data[:2] != b"MZ":
        raise SystemExit(f"{path} is not a Windows program")
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\0\0":
        raise SystemExit(f"{path} is not a Windows program")
    optional = pe + 24
    magic = struct.unpack_from("<H", data, optional)[0]
    directories = optional + {0x10B: 96, 0x20B: 112}[magic]
    offset, size = struct.unpack_from("<II", data, directories + 4 * 8)
    return size > 8 and offset + size <= len(data)


def sentence(notarized, windows):
    mac = {
        "yes": "The macOS app is signed with a Developer ID and notarized by Apple.",
        "no": "The macOS app is not notarized by Apple, so macOS asks for your approval on first launch.",
        "unknown": "",
    }[notarized]
    win = {
        True: "The Windows installer is signed; SmartScreen may still ask about a new publisher.",
        False: "The Windows installer is not signed, so Windows asks for your approval on first launch.",
        None: "",
    }[windows]
    parts = [p for p in (mac, win) if p]
    if notarized == "no" or windows is False:
        parts.append("See the [install guide](https://github.com/RohitPulamarasetty/filewirl/blob/main/docs/installation.md).")
    return " ".join(parts)


def render(text, notarized, windows, updates=True):
    if not MARKED.search(text):
        raise SystemExit("The release notes have no signing markers.")
    text = MARKED.sub(lambda _: sentence(notarized, windows), text)
    text = "".join(l for l in text.splitlines(True) if not l.startswith("> **Status:**"))
    if not updates:
        text += "\nThis build cannot install updates itself; download new versions by hand.\n"
    return text


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("version")
    p.add_argument("--notarized", choices=["yes", "no", "unknown"], required=True)
    p.add_argument("--windows-installer")
    p.add_argument("--no-updates", action="store_true")
    a = p.parse_args()
    notes = ROOT / f"docs/release-notes-{a.version}.md"
    if not notes.is_file():
        notes = ROOT / f"docs/release-notes-{a.version.split('-')[0]}.md"
    if not notes.is_file():
        raise SystemExit(f"Write docs/release-notes-{a.version}.md first.")
    windows = has_signature(a.windows_installer) if a.windows_installer else None
    print(render(notes.read_text("utf-8"), a.notarized, windows, not a.no_updates), end="")


if __name__ == "__main__":
    main()
