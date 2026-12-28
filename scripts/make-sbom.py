#!/usr/bin/env python3
"""Write the software bill of materials (CycloneDX 1.5) and enforce licences.

    make-sbom.py            rewrite assets/licenses/sbom.cdx.json
    make-sbom.py --check    fail if it is stale or a licence needs review

It reads the two Cargo resolutions and Studio's npm lockfile, and adds the
parts no lockfile names: the media engine and the bundled fonts. It needs no
network beyond what `cargo metadata` does. The licence texts themselves are
collected by collect-notices.py and collect-web-notices.py.
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "assets/licenses/sbom.cdx.json"

# Licences Filewirl may ship. A choice (OR) needs one of these; a conjunction
# (AND) needs all of them. GPL, AGPL, LGPL, SSPL and unknown terms are not
# listed, so they fail until a person has looked at them.
ALLOWED = {
    "0BSD", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause",
    "BSD-3-Clause", "BSL-1.0", "bzip2-1.0.6", "CC0-1.0", "ISC", "MIT", "MIT-0",
    "MPL-2.0", "NCSA", "OFL-1.1", "Unicode-3.0", "Unlicense", "Zlib",
}
# Linked into the separate filewirl-media program only, whose LGPL terms are met
# by publishing its source with each release (see build-media-engine.sh).
ENGINE = [
    ("FFmpeg", "8.1.4", "LGPL-2.1-or-later", "https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz"),
    ("LAME", "3.100", "LGPL-2.0-or-later", "https://lame.sourceforge.io/"),
    ("Opus", "1.5.2", "BSD-3-Clause", "https://opus-codec.org/"),
    ("libvpx", "1.15.2", "BSD-3-Clause", "https://github.com/webmproject/libvpx"),
    # The separate filewirl-ocr program and its model, in the Linux packages.
    ("Tesseract", "5.5.6", "Apache-2.0", "https://github.com/tesseract-ocr/tesseract"),
    ("Leptonica", "1.87.0", "BSD-2-Clause", "https://github.com/DanBloomberg/leptonica"),
    ("tessdata_fast English", "87416418657359cb625c412a48b6e1d6d41c29bd", "Apache-2.0", "https://github.com/tesseract-ocr/tessdata_fast"),
]
FONTS = [
    ("Filewirl Sans", "1.0", "OFL-1.1", "https://github.com/github/mona-sans"),
    ("Mona Sans", "2.027", "OFL-1.1", "https://github.com/github/mona-sans"),
]


def acceptable(expression):
    """Whether an SPDX expression can be satisfied with ALLOWED licences."""
    # Cargo's old "A/B" form means "A OR B".
    tokens = re.findall(r"\(|\)|[^\s()]+", expression.replace("/", " OR "))

    def either(i):
        ok, i = both(i)
        while i < len(tokens) and tokens[i] == "OR":
            more, i = both(i + 1)
            ok = ok or more
        return ok, i

    def both(i):
        ok, i = single(i)
        while i < len(tokens) and tokens[i] == "AND":
            more, i = single(i + 1)
            ok = ok and more
        return ok, i

    def single(i):
        if tokens[i] == "(":
            ok, i = either(i + 1)
            return ok, i + 1
        name = tokens[i]
        if i + 2 < len(tokens) and tokens[i + 1] == "WITH":
            return f"{name} WITH {tokens[i + 2]}" in ALLOWED, i + 3
        return name in ALLOWED, i + 1

    return bool(tokens) and either(0)[0]


def component(kind, name, version, licence, url, scope="required"):
    return {
        "type": kind,
        "name": name,
        "version": version,
        "purl": url if url.startswith("pkg:") else None,
        "licenses": [{"expression": licence}],
        "externalReferences": [] if url.startswith("pkg:") else [{"type": "distribution", "url": url}],
        "scope": scope,
    }


def cargo_components():
    found = {}
    for manifest in ["Cargo.toml", "apps/studio/src-tauri/Cargo.toml"]:
        metadata = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--manifest-path", manifest], cwd=ROOT))
        for package in metadata["packages"]:
            if not package["source"]:
                continue
            name, version = package["name"], package["version"]
            licence = (package.get("license") or "NOASSERTION").replace("/", " OR ")
            found[(name, version)] = component("library", name, version, licence, f"pkg:cargo/{name}@{version}")
    return [found[key] for key in sorted(found)]


def npm_components():
    lock = json.loads((ROOT / "apps/studio/package-lock.json").read_text())
    found = {}
    for path, package in lock["packages"].items():
        # Svelte is a build dependency whose runtime is compiled into the app.
        name = path.split("node_modules/")[-1]
        if not path or (package.get("dev") and name != "svelte"):
            continue
        version = package["version"]
        found[(name, version)] = component("library", name, version, package.get("license", "NOASSERTION"), f"pkg:npm/{name}@{version}")
    return [found[key] for key in sorted(found)]


def stale_notices():
    """Crates whose shipped licence text is for another version than the lockfile has."""
    stale = []
    for lock, notices in [("Cargo.lock", "RUST-NOTICES.txt"), ("apps/studio/src-tauri/Cargo.lock", "STUDIO-RUST-NOTICES.txt")]:
        locked = {}
        for name, version in re.findall(r'^name = "(.+)"\nversion = "(.+)"$', (ROOT / lock).read_text(), re.M):
            locked.setdefault(name, set()).add(version)
        shipped = re.findall(r"^=+\n(\S+) (\S+)\nDeclared license:", (ROOT / "assets/licenses" / notices).read_text(), re.M)
        assert shipped, f"{notices} lists nothing"
        stale += [f"{notices}: {name} {version}" for name, version in shipped if version not in locked.get(name, ())]
    return stale


def build():
    components = cargo_components() + npm_components()
    problems = [f"{c['name']} {c['version']}: {c['licenses'][0]['expression']}"
                for c in components if not acceptable(c["licenses"][0]["expression"])]
    components += [component("application", *entry) for entry in ENGINE]
    components += [component("file", *entry) for entry in FONTS]
    for entry in components:
        if entry["purl"] is None:
            del entry["purl"]
    document = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {"component": {
            "type": "application", "name": "Filewirl",
            "version": (ROOT / "VERSION").read_text().strip(),
            "licenses": [{"expression": "Apache-2.0"}],
        }},
        "components": components,
    }
    return json.dumps(document, indent=1) + "\n", problems


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    text, problems = build()
    if problems:
        sys.exit("These licences need review before they can ship:\n  " + "\n  ".join(problems))
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text() != text:
            sys.exit("The SBOM is stale. Run scripts/make-sbom.py and regenerate the notices.")
        if stale := stale_notices():
            sys.exit("These notices are stale. Run scripts/collect-notices.py for both workspaces:\n  " + "\n  ".join(stale))
    else:
        OUTPUT.write_text(text)
    print(f"{len(json.loads(text)['components'])} components; every licence is on the allowed list.")


if __name__ == "__main__":
    main()
