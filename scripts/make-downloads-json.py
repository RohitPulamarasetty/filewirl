#!/usr/bin/env python3
"""Rewrite website/downloads.json from a published GitHub release.

    scripts/make-downloads-json.py v0.7.0
    scripts/make-downloads-json.py --sync    # only rewrite the install commands
    scripts/make-downloads-json.py --older   # only list the older versions again

Sizes and SHA-256 values come from the release's own asset records (GitHub
computes the digest at upload), so the download page cannot drift from what is
actually published. install.sh and the commands in the README and install guide
are rewritten from the same values. Wording that becomes true with the release
(scripts/release_text) is applied too. The release must be public: drafts have
no stable URLs.
"""
import hashlib
import json
import re
import runpy
import subprocess
import sys
from datetime import date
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


SITE = "https://filewirl.app"
# Pages that repeat the commands, between <!-- install:ID --> markers.
GUIDES = ["README.md", "docs/installation.md"]
# Variable in website/install.sh for each package it can install.
SCRIPT_PACKAGES = {".dmg": "DMG", ".deb": "DEB", ".rpm": "RPM", ".AppImage": "APPIMAGE"}


def commands(data, script):
    """The one command per system, with checksums written into it."""
    digest = hashlib.sha256(script.encode()).hexdigest()
    fetch = f"curl -fsSL -o filewirl-install.sh {SITE}/install.sh"
    run = "sh filewirl-install.sh"
    windows = next(p for p in data["platforms"] if p["id"] == "windows")["artifacts"][0]
    return {
        "macos": f'{fetch} && echo "{digest}  filewirl-install.sh" | shasum -a 256 -c - && {run}',
        "windows": (
            f'$f="$env:TEMP\\Filewirl-{windows["version"]}-setup.exe"; curl.exe -fsSL -o $f {windows["url"]}; '
            f'if ((Get-FileHash $f).Hash -eq "{windows["sha256"]}") {{ Start-Process $f }} '
            'else { Write-Error "The download did not match its checksum. Nothing was installed." }'
        ),
        "linux": f'{fetch} && echo "{digest}  filewirl-install.sh" | sha256sum -c - && {run}',
    }


def sync(root=ROOT):
    """Bring install.sh, the page's commands and the guides in line with downloads.json."""
    path = root / "website/downloads.json"
    data = json.loads(path.read_text(encoding="utf-8"))
    script_path = root / "website/install.sh"
    script = script_path.read_text(encoding="utf-8")
    values = {}
    for platform in data["platforms"]:
        for artifact in platform["artifacts"]:
            name = artifact["url"].rsplit("/", 1)[1]
            for suffix, key in SCRIPT_PACKAGES.items():
                if name.endswith(suffix):
                    values["VERSION"] = artifact["version"]
                    values[key] = name
                    values[f"{key}_SHA256"] = artifact["sha256"]
    for key, value in values.items():
        script, count = re.subn(rf'^{key}="[^"]*"$', f'{key}="{value}"', script, flags=re.M)
        if count != 1:
            sys.exit(f"website/install.sh has no single {key} line.")
    script_path.write_text(script, encoding="utf-8", newline="\n")
    command = commands(data, script)
    for platform in data["platforms"]:
        platform["quick"]["command"] = command[platform["id"]]
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    size_table(root, data)
    fences = {"macos": "bash", "windows": "powershell", "linux": "bash"}
    for guide in GUIDES:
        file = root / guide
        text = file.read_text(encoding="utf-8")
        for system, language in fences.items():
            block = f"<!-- install:{system} -->\n```{language}\n{command[system]}\n```\n<!-- /install -->"
            text, count = re.subn(
                rf"<!-- install:{system} -->.*?<!-- /install -->", lambda _: block, text, flags=re.S
            )
            if count != 1:
                sys.exit(f"{guide} needs one install:{system} block.")
        file.write_text(text, encoding="utf-8")


def size_table(root, data):
    """The install guide's table of download sizes, between its sizes markers."""
    file = root / "docs/installation.md"
    text = file.read_text(encoding="utf-8")
    artifacts = [a for p in data["platforms"] for a in p["artifacts"]]
    version = artifacts[0]["version"]
    rows = "\n".join(
        f"| `{a['url'].rsplit('/', 1)[1]}` | {a['bytes']:,} | {a['bytes'] / 1e6:.1f} | {a['bytes'] / 2**20:.1f} |"
        for a in artifacts
    )
    block = (
        f"<!-- sizes:start -->\n## Download sizes ({version})\n\n"
        "| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |\n| --- | --- | --- | --- |\n"
        f"{rows}\n<!-- /sizes -->"
    )
    text, count = re.subn(r"<!-- sizes:start -->.*?<!-- /sizes -->", lambda _: block, text, flags=re.S)
    if count != 1:
        sys.exit("docs/installation.md needs one sizes block.")
    file.write_text(text, encoding="utf-8")


# Files that state the current version in prose or structured data.
VERSION_FILES = ["README.md", "docs/installation.md", "website/features.json", "website/llms.txt"]


def stamp_version(root, version):
    """Replace the previously published version everywhere the site and README name it."""
    index = (root / "website/index.html").read_text(encoding="utf-8")
    found = re.search(r'"softwareVersion":"(\d+\.\d+\.\d+)"', index)
    if not found or found.group(1) == version:
        return
    old = found.group(1)
    pattern = re.compile(rf"(?<![\d.]){re.escape(old)}(?![\d])")
    for file in [root / f for f in VERSION_FILES] + sorted((root / "website").glob("*.html")):
        text = file.read_text(encoding="utf-8")
        updated = pattern.sub(version, text)
        if updated != text:
            file.write_text(updated, encoding="utf-8", newline="\n")
    for file in [root / "CHANGELOG.md", root / "docs/capability-matrix.md"]:
        text = file.read_text(encoding="utf-8")
        file.write_text(text.replace(f"published release is {old}", f"published release is {version}"), encoding="utf-8", newline="\n")


def release_text(root, previous, version, released):
    """Wording that waited for this release (scripts/release_text)."""
    runpy.run_path(str(Path(__file__).with_name("apply-release-text.py")))["apply"](root, previous, version, released)


def installers(release):
    """The installers a release really has, by system, from its own asset records."""
    found = {}
    for platform, pattern, fmt, arch, hints in INSTALLERS:
        for asset in release["assets"]:
            if re.search(pattern, asset["name"]):
                digest = asset.get("digest") or ""
                if not digest.startswith("sha256:"):
                    sys.exit(f"{asset['name']} has no SHA-256 digest recorded.")
                found.setdefault(platform, []).append({
                    "verified": True,
                    "version": release["tag_name"].removeprefix("v"),
                    "url": asset["browser_download_url"],
                    "sha256": digest.removeprefix("sha256:"),
                    "bytes": asset["size"],
                    "format": fmt,
                    "architecture": arch,
                    "arch": hints,
                })
    return found


def older_versions(releases, version):
    """Full releases before `version`, newest first. Previews and drafts are not offered."""
    number = lambda v: tuple(int(n) for n in v.split("."))
    listed = []
    for release in releases:
        name = release["tag_name"].removeprefix("v")
        if release["draft"] or release["prerelease"] or not re.fullmatch(r"\d+\.\d+\.\d+", name):
            continue
        found = installers(release)
        if number(name) < number(version) and found:
            listed.append({"version": name, "published": release["published_at"][:10], "notes": release["html_url"], "platforms": found})
    return sorted(listed, key=lambda r: number(r["version"]), reverse=True)


def every_release():
    pages = subprocess.run(
        ["gh", "api", "--paginate", "--slurp", f"repos/{REPO}/releases?per_page=100"],
        check=True, capture_output=True, text=True,
    ).stdout
    return [release for page in json.loads(pages) for release in page]


def list_older():
    """A release that was deleted must leave the page too, without a new release."""
    path = ROOT / "website/downloads.json"
    data = json.loads(path.read_text(encoding="utf-8"))
    data["older"] = older_versions(every_release(), data["platforms"][0]["artifacts"][0]["version"])
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("Older versions:", ", ".join(r["version"] for r in data["older"]) or "none")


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
    previous = data["platforms"][0]["artifacts"][0]["version"]
    found = installers(release)
    for platform in data["platforms"]:
        platform["artifacts"] = [
            {**a, "development": release["prerelease"], "notarized": False} for a in found.get(platform["id"], [])
        ]
    data["older"] = older_versions(every_release(), version)
    missing = [p["id"] for p in data["platforms"] if not p["artifacts"]]
    if missing:
        sys.exit(f"No installer found for: {', '.join(missing)}")
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    sync()
    released = date.fromisoformat(release["published_at"][:10])
    release_text(ROOT, previous, version, released)
    stamp_version(ROOT, version)
    for p in data["platforms"]:
        for a in p["artifacts"]:
            print(f"{p['id']:8} {a['format']:24} {a['bytes']:>11,} {a['sha256'][:12]}… {a['url']}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    if sys.argv[1] == "--sync":
        sync()
    elif sys.argv[1] == "--older":
        list_older()
    else:
        main(sys.argv[1])
