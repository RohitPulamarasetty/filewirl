#!/usr/bin/env python3
"""Write latest.json, the update feed Filewirl Studio reads from a GitHub release.

    make-update-feed.py --tag v0.2.0-preview.1 --notes notes.md --output latest.json \\
        --entry darwin-aarch64 Filewirl-0.2.0-preview.1-universal.app.tar.gz archive.darwin-aarch64.minisig \\
        --entry darwin-x86_64  Filewirl-0.2.0-preview.1-universal.app.tar.gz archive.darwin-x86_64.minisig

Each entry is a platform, the archive file and its minisign signature. The
signature's trusted comment must read `filewirl-update version=V platform=P`
(scripts/package-update-macos.sh writes it), so a feed can never point at an
archive that was signed for another version or platform. The rules here match
the ones Studio enforces when it reads the feed (apps/studio/src-tauri/src/updater.rs).
"""
import argparse
import base64
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

REPO = "RohitPulamarasetty/filewirl"
PLATFORMS = {"darwin-aarch64", "darwin-x86_64", "windows-x86_64", "windows-aarch64", "linux-x86_64", "linux-aarch64"}
TAG = re.compile(r"^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$")
NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,150}$")


def trusted_comment(signature_text):
    lines = signature_text.strip().splitlines()
    if len(lines) != 4 or not lines[0].startswith("untrusted comment:") or not lines[2].startswith("trusted comment: "):
        raise ValueError("not a minisign signature file")
    if len(base64.b64decode(lines[1])) != 74 or len(base64.b64decode(lines[3])) != 64:
        raise ValueError("signature has the wrong length")
    if base64.b64decode(lines[1])[:2] != b"ED":
        raise ValueError("signature is not pre-hashed; sign with a current minisign")
    return lines[2][len("trusted comment: "):]


def shorten(notes, tag, limit=4000):
    """Studio's notes field is short: cut at a whole line and say where the rest is."""
    if len(notes) <= limit:
        return notes
    more = f"\n\nFull notes: https://github.com/{REPO}/releases/tag/{tag}"
    return notes[: limit - len(more)].rsplit("\n", 1)[0].rstrip() + more


def build(tag, notes, entries, now=None):
    m = TAG.match(tag)
    if not m:
        raise ValueError(f"tag {tag!r} must look like v1.2.3 or v1.2.3-preview.1")
    version = m.group(1)
    platforms = {}
    for platform, archive, signature in entries:
        if platform not in PLATFORMS:
            raise ValueError(f"unknown platform {platform!r}")
        if platform in platforms:
            raise ValueError(f"platform {platform} listed twice")
        archive = Path(archive)
        if not NAME.match(archive.name) or not archive.is_file():
            raise ValueError(f"archive {archive} is missing or has an unsafe name")
        text = Path(signature).read_text()
        expected = f"filewirl-update version={version} platform={platform}"
        found = trusted_comment(text)
        if found != expected:
            raise ValueError(f"{signature}: signed as {found!r}, expected {expected!r}")
        platforms[platform] = {
            "url": f"https://github.com/{REPO}/releases/download/{tag}/{archive.name}",
            "signature": text.strip() + "\n",
            "size": archive.stat().st_size,
        }
    if not platforms:
        raise ValueError("at least one --entry is required")
    when = (now or datetime.now(timezone.utc)).strftime("%Y-%m-%dT%H:%M:%SZ")
    return {"version": version, "notes": shorten(notes.strip(), tag), "pub_date": when, "platforms": platforms}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--notes", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--entry", nargs=3, action="append", default=[], metavar=("PLATFORM", "ARCHIVE", "SIGNATURE"))
    args = parser.parse_args()
    try:
        feed = build(args.tag, args.notes.read_text() if args.notes else "", args.entry)
    except (ValueError, OSError) as error:
        print(f"make-update-feed: {error}", file=sys.stderr)
        return 1
    args.output.write_text(json.dumps(feed, indent=2) + "\n")
    print(f"Wrote {args.output} for {feed['version']} ({', '.join(feed['platforms'])}).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
