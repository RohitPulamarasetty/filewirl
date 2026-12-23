#!/usr/bin/env python3
"""One version for Filewirl: the VERSION file is the source of truth.

    scripts/version.py check [--release TAG]   fail if any file disagrees
    scripts/version.py set X.Y.Z               rewrite every file to X.Y.Z

VERSION holds the numeric core (0.2.0). Pre-release builds add a suffix at
build time through FILEWIRL_RELEASE (0.2.0-preview.1); `--release` checks that
such a tag or string has the same core as VERSION.
"""
import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORE = re.compile(r"^\d+\.\d+\.\d+$")
RELEASE = re.compile(r"^v?(\d+\.\d+\.\d+)(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$")


def toml_version(section):
    """Edits `version = "…"` inside one TOML section."""
    def read(text):
        m = re.search(rf'(?ms)^\[{re.escape(section)}\]\n(.*?)(?=^\[|\Z)', text)
        v = m and re.search(r'(?m)^version = "([^"]+)"', m.group(1))
        return v.group(1) if v else None

    def write(text, new):
        def fix(m):
            return re.sub(r'(?m)^version = "[^"]+"', f'version = "{new}"', m.group(0), count=1)
        return re.sub(rf'(?ms)^\[{re.escape(section)}\]\n(.*?)(?=^\[|\Z)', fix, text, count=1)
    return read, write


def lock_version(package):
    """Edits one workspace package's version in a Cargo.lock."""
    pattern = rf'(name = "{re.escape(package)}"\nversion = ")([^"]+)(")'

    def read(text):
        m = re.search(pattern, text)
        return m and m.group(2)

    def write(text, new):
        return re.sub(pattern, rf'\g<1>{new}\g<3>', text, count=1)
    return read, write


def json_versions(paths):
    """`version` at each key path of a JSON file, edited in place by text."""
    def read(text):
        data = json.loads(text)
        found = set()
        for path in paths:
            node = data
            for key in path:
                node = node[key]
            found.add(node)
        return found.pop() if len(found) == 1 else "/".join(sorted(found))

    def write(text, new):
        # Replace by text so the file's formatting is untouched; the leading
        # occurrences are the file's own version, then the root package's.
        return text.replace(f'"version": "{read(text)}"', f'"version": "{new}"', len(paths))
    return read, write


def plist_version(key):
    pattern = rf'(<key>{key}</key><string>)([^<]+)(</string>)'
    return (lambda t: (m := re.search(pattern, t)) and m.group(2),
            lambda t, new: re.sub(pattern, rf'\g<1>{new}\g<3>', t, count=1))


def plain():
    return (lambda t: t.strip(), lambda t, new: new + "\n")


TARGETS = {
    "VERSION": plain(),
    "Cargo.toml": toml_version("workspace.package"),
    "Cargo.lock#core": lock_version("filewirl-core"),
    "Cargo.lock#cli": lock_version("filewirl-cli"),
    "apps/studio/src-tauri/Cargo.toml": toml_version("package"),
    "apps/studio/src-tauri/Cargo.lock#studio": lock_version("filewirl-studio"),
    "apps/studio/src-tauri/Cargo.lock#core": lock_version("filewirl-core"),
    "apps/studio/src-tauri/tauri.conf.json": json_versions([["version"]]),
    "apps/studio/package.json": json_versions([["version"]]),
    "apps/studio/package-lock.json": json_versions([["version"], ["packages", "", "version"]]),
    "apps/macos/Info.plist#short": plist_version("CFBundleShortVersionString"),
    "apps/macos/Info.plist#build": plist_version("CFBundleVersion"),
}


def current(root=ROOT):
    return {key: read((root / key.split("#")[0]).read_text()) for key, (read, _) in TARGETS.items()}


def check(root=ROOT, release=None):
    expected = (root / "VERSION").read_text().strip()
    problems = []
    if not CORE.match(expected):
        problems.append(f"VERSION must look like 1.2.3, not {expected!r}")
    for key, found in current(root).items():
        if found != expected:
            problems.append(f"{key.split('#')[0]}: {found!r}, expected {expected!r}")
    if release is not None:
        m = RELEASE.match(release)
        if not m:
            problems.append(f"release {release!r} is not a version such as v1.2.3 or v1.2.3-preview.1")
        elif m.group(1) != expected:
            problems.append(f"release {release!r} has core {m.group(1)}, VERSION is {expected}")
    return problems


def set_version(new, root=ROOT):
    if not CORE.match(new):
        raise SystemExit(f"{new!r} is not a version such as 1.2.3")
    edits = {}
    for key, (read, write) in TARGETS.items():
        path = key.split("#")[0]
        edits[path] = write(edits.get(path) or (root / path).read_text(), new)
    for path, text in edits.items():
        (root / path).write_text(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    c = sub.add_parser("check")
    c.add_argument("--release")
    s = sub.add_parser("set")
    s.add_argument("version")
    args = parser.parse_args()
    if args.command == "set":
        set_version(args.version)
    problems = check(release=getattr(args, "release", None))
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"Version {(ROOT / 'VERSION').read_text().strip()} is consistent.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
