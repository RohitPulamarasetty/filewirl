#!/usr/bin/env python3
"""Fail unless the committed update public key is a real minisign public key.

Release builds must not go out with the placeholder note that ships until the
maintainer generates a key pair (see docs/updates.md).
"""
import base64
import sys
from pathlib import Path

KEY = Path(__file__).resolve().parent.parent / "apps/studio/src-tauri/updater/filewirl-update.pub"


def main():
    lines = [l for l in KEY.read_text().splitlines() if l.strip() and not l.startswith("#")]
    try:
        assert len(lines) == 2 and lines[0].startswith("untrusted comment:")
        raw = base64.b64decode(lines[1], validate=True)
        assert len(raw) == 42 and raw[:2] == b"Ed"
    except (AssertionError, ValueError):
        print(f"{KEY.relative_to(KEY.parents[4])} is not a minisign public key; generate one as described in docs/updates.md.", file=sys.stderr)
        return 1
    print("Update public key is present.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
