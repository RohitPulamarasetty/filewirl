#!/usr/bin/env python3
"""Rewrite website/downloads.json from a published GitHub release.

    scripts/make-downloads-json.py v0.3.1

Sizes and SHA-256 values come from the release's own asset records (GitHub
computes the digest at upload), so the download page cannot drift from what is
actually published. The release must be public: drafts have no stable URLs.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "RohitPulamarasetty/filewirl"

# (platform, asset-name pattern, format, architecture, arch hints, note)
INSTALLERS = [
    ("macos", r"^Filewirl-.*-macos-universal\.dmg$", "DMG", "Apple silicon & Intel", ["arm64", "x64"]),
    ("windows", r"_x64-setup\.exe$", "Installer (.exe)", "64-bit (x64)", ["x64"]),
    ("linux", r"_amd64\.AppImage$", "AppImage", "x86-64", ["x64"]),
    ("linux", r"_amd64\.deb$", "DEB (Debian, Ubuntu)", "x86-64", ["x64"]),
    ("linux", r"\.x86_64\.rpm$", "RPM (Fedora, openSUSE)", "x86-64", ["x64"]),
]


def main(tag):
    release = json.loads(
        subprocess.run(
            ["gh", "api", f"repos/{REPO}/releases/tags/{tag}"],
            check=True, capture_output=True, text=True,
        ).stdout
    )
    if release["draft"]:
        sys.exit("The release is still a draft; publish it first.")
    version = tag.removeprefix("v")
    path = ROOT / "website/downloads.json"
    data = json.loads(path.read_text())
    for platform in data["platforms"]:
        platform["artifacts"] = []
    by_id = {p["id"]: p for p in data["platforms"]}
    for platform, pattern, fmt, arch, hints in INSTALLERS:
        for asset in release["assets"]:
            if re.search(pattern, asset["name"]):
                digest = asset.get("digest") or ""
                if not digest.startswith("sha256:"):
                    sys.exit(f"{asset['name']} has no SHA-256 digest recorded.")
                by_id[platform]["artifacts"].append({
                    "verified": True,
                    "version": version,
                    "url": asset["browser_download_url"],
                    "sha256": digest.removeprefix("sha256:"),
                    "bytes": asset["size"],
                    "format": fmt,
                    "architecture": arch,
                    "arch": hints,
                    "development": release["prerelease"],
                    "notarized": False,
                })
    missing = [p["id"] for p in data["platforms"] if not p["artifacts"]]
    if missing:
        sys.exit(f"No installer found for: {', '.join(missing)}")
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    for p in data["platforms"]:
        for a in p["artifacts"]:
            print(f"{p['id']:8} {a['format']:24} {a['bytes']:>11,} {a['sha256'][:12]}… {a['url']}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
