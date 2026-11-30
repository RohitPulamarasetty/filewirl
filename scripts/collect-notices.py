#!/usr/bin/env python3
"""Collect required license texts for the exact Cargo resolution, without local paths."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent.parent


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Filewirl-notice-builder"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return response.read().decode("utf-8")


def license_texts(package):
    directory = Path(package["manifest_path"]).parent
    files = sorted(p for p in directory.iterdir() if p.is_file() and p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
    texts = [(file.name, file.read_text(errors="replace")) for file in files]
    # These archives omit their monorepo's MIT text. Pin to their recorded VCS revision.
    if not texts and package["name"] in {"objc2", "objc2-encode", "block2", "dispatch2"}:
        sha = json.loads((directory / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        texts = [("LICENSE.md", fetch(f"https://raw.githubusercontent.com/madsmtm/objc2/{sha}/LICENSE.md"))]
    if not texts and package["name"] == "r-efi":
        authors = (directory / "AUTHORS").read_text()
        mit = authors.split("AUTHORS-MIT:\n", 1)[1].split("AUTHORS-ASL:", 1)[0]
        copyright = authors.split("COPYRIGHT:", 1)[1].split("AUTHORS:", 1)[0]
        texts = [("AUTHORS — MIT option and copyright", copyright.strip() + "\n\n" + mit.strip())]
    if not texts:
        raise RuntimeError(f"Missing license text: {package['name']} {package['version']}")
    return texts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT))
    packages = sorted((p for p in metadata["packages"] if p["source"]), key=lambda p: (p["name"], p["version"]))
    chunks = ["Filewirl — third-party Rust license inventory\n\nThis inventory covers the exact Cargo resolution, including platform-specific and build dependencies. A listed crate may not be present in every platform binary. Original Filewirl software remains Apache-2.0.\n\nLicense alternatives retain their upstream text. MIT is selected where offered; otherwise Apache-2.0 or the stated permissive license applies. Unicode terms remain additional where required.\n"]
    for package in packages:
        license = package.get("license")
        approved={"0BSD OR MIT OR Apache-2.0", "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT", "Zlib OR Apache-2.0 OR MIT", "Unlicense OR MIT", "MIT/Apache-2.0", "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", "MIT OR Zlib OR Apache-2.0", "BSD-3-Clause OR Apache-2.0", "MIT OR Apache-2.0 OR LGPL-2.1-or-later", "(MIT OR Apache-2.0) AND Unicode-3.0", "Zlib", "MIT OR Apache-2.0 OR Zlib"}
        if license not in approved:
            raise RuntimeError(f"License needs review: {package['name']} {license}")
        chunks.append(f"\n{'=' * 72}\n{package['name']} {package['version']}\nDeclared license: {license}\nSource: {package.get('repository') or 'https://crates.io/crates/' + package['name']}\n")
        for name, text in license_texts(package):
            chunks.append(f"\n--- {name} ---\n{text.rstrip()}\n")
    version = subprocess.check_output(["rustc", "--version"], text=True).split()[1]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise RuntimeError("Use the pinned stable Rust toolchain for a release inventory.")
    for filename in ("LICENSE-MIT", "LICENSE-APACHE", "COPYRIGHT"):
        url = f"https://raw.githubusercontent.com/rust-lang/rust/{version}/{filename}"
        chunks.append(f"\n{'=' * 72}\nRust standard/runtime distribution {version} — {filename}\nSource: {url}\n\n{fetch(url).rstrip()}\n")
    output = ROOT / "assets" / "licenses" / "RUST-NOTICES.txt"
    data = "\n".join(line.rstrip() for line in "\n".join(chunks).splitlines()) + "\n"
    if args.check:
        if not output.exists() or output.read_text() != data:
            raise SystemExit("Rust notices are stale; regenerate and review them.")
    else:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(data)
    print(f"Collected {len(packages)} exact dependency records and Rust {version} notices.")


if __name__ == "__main__":
    main()
