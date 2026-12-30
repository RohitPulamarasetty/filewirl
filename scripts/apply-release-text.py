#!/usr/bin/env python3
"""Change the website and documents from "not released" to released wording.

scripts/release_text/vX_Y_Z.py holds the changes that become true when X.Y.Z is
published: exact text replacements and new task pages. Files that change with it,
such as screenshots, wait in scripts/release_text/vX_Y_Z/ under the path they
will have.
make-downloads-json.py applies them during the release sync, so nothing about a
version appears before it is published.

    scripts/apply-release-text.py --check    every replacement still matches
    scripts/apply-release-text.py --edits    the pending replacements, as JSON

--check fails when a file has drifted from the text a pending version expects.
"""
import json
import runpy
import sys
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXTS = ROOT / "scripts/release_text"


def numbers(version):
    return tuple(int(n) for n in version.split("."))


def pending(previous, version=None):
    """Text files for versions after `previous`, up to `version` when given."""
    found = []
    for path in TEXTS.glob("v*.py"):
        v = tuple(int(n) for n in path.stem[1:].split("_"))
        if numbers(previous) < v and (version is None or v <= numbers(version)):
            found.append((v, path))
    return [path for _, path in sorted(found)]


def apply(root, previous, version, released, write=True):
    """Apply every pending text. `released` is the publication date."""
    words = {"{date}": f"{released.day} {released:%B %Y}", "{isodate}": released.isoformat()}

    def dated(text):
        for key, value in words.items():
            text = text.replace(key, value)
        return text

    files = {}

    def read(name):
        if name not in files:
            files[name] = (root / name).read_text(encoding="utf-8")
        return files[name]

    missing = []
    for path in pending(previous, version):
        text = runpy.run_path(str(path))
        for name, old, new in text["EDITS"]:
            if old not in read(name):
                missing.append(f"{path.name}: {name} no longer contains {old[:90]!r}")
                continue
            files[name] = read(name).replace(old, dated(new))
        guides = text.get("GUIDES", [])
        if guides:
            name = "website/guides.json"
            end = "\n  ]\n}"
            body = read(name).rstrip()
            if not body.endswith(end):
                missing.append(f"{path.name}: {name} does not end with the guide list")
            else:
                added = "".join(",\n    " + json.dumps(g, ensure_ascii=False) for g in guides)
                files[name] = body[: -len(end)] + added + end + "\n"
                json.loads(files[name])
        # A new guide is found from the guides people already read.
        for new, places in text.get("RELATED", {}).items():
            for place in places:
                body = read("website/guides.json")
                at = body.find(f'"slug": "{place}"')
                start = body.find('"related": [', at)
                stop = body.find("]", start)
                if min(at, start, stop) < 0 or '"slug": "' in body[at + 8 : start]:
                    missing.append(f"{path.name}: no guide named {place} to link {new} from")
                    continue
                files["website/guides.json"] = body[:stop] + f', "{new}"' + body[stop:]
        if text.get("RELATED"):
            json.loads(files["website/guides.json"])
    waiting = {}
    for path in pending(previous, version):
        folder = path.with_suffix("")
        for new in sorted(p for p in folder.rglob("*") if p.is_file()):
            name = new.relative_to(folder).as_posix()
            if not (root / name).is_file():
                missing.append(f"{folder.name}: {name} would replace a file that does not exist")
            waiting[name] = new
    if missing:
        sys.exit("\n".join(missing))
    if write:
        for name, body in files.items():
            (root / name).write_text(body, encoding="utf-8", newline="\n")
        for name, new in waiting.items():
            (root / name).write_bytes(new.read_bytes())
    return sorted(files | waiting)


if __name__ == "__main__":
    if sys.argv[1:] not in (["--check"], ["--edits"]):
        sys.exit(__doc__)
    published = json.loads((ROOT / "website/downloads.json").read_text())["platforms"][0]["artifacts"][0]["version"]
    if sys.argv[1] == "--edits":
        sys.exit(print(json.dumps([e for path in pending(published) for e in runpy.run_path(str(path))["EDITS"]])))
    changed = apply(ROOT, published, None, date.today(), write=False)
    print(f"Release text: {len(changed)} files are ready for the next release.")
