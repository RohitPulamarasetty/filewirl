#!/usr/bin/env python3
"""Write website/github-stats.json: the GitHub star count and the all-time
number of installer downloads.

    scripts/make-website-stats.py            # needs the GitHub CLI, signed in
    GH_TOKEN=... scripts/make-website-stats.py

Downloads are summed over every published release (pre-releases included, drafts
never) and over installer files only: DMG, EXE, AppImage, DEB and RPM. Update
archives, signatures, checksums and source tarballs are not counted. Releases
are read page by page, so new ones are included automatically. If any request
fails the script exits without touching the file, and the site keeps showing
the last good numbers. Visitors never contact GitHub: the site reads this file
from its own origin, and no token reaches the browser.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = os.environ.get("GITHUB_REPOSITORY", "RohitPulamarasetty/filewirl")
INSTALLER = re.compile(r"\.(dmg|exe|AppImage|deb|rpm)$")
INTERNAL_TAG = re.compile(r"^(internal|candidate)-")


def gh(*args):
    done = subprocess.run(["gh", "api", *args], capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"GitHub request failed: {done.stderr.strip() or done.stdout.strip()}")
    return done.stdout


def pages(text):
    # `gh api --paginate` prints one JSON array per page, back to back.
    decoder, index, items = json.JSONDecoder(), 0, []
    text = text.strip()
    while index < len(text):
        value, end = decoder.raw_decode(text, index)
        items.extend(value)
        index = end
        while index < len(text) and text[index].isspace():
            index += 1
    return items


def main():
    stars = json.loads(gh(f"repos/{REPO}"))["stargazers_count"]
    releases = pages(gh("--paginate", f"repos/{REPO}/releases?per_page=100"))
    total, per_release = 0, {}
    for release in releases:
        if release.get("draft") or INTERNAL_TAG.match(release.get("tag_name", "")):
            continue
        count = sum(a["download_count"] for a in release["assets"] if INSTALLER.search(a["name"]))
        per_release[release["tag_name"]] = count
        total += count
    if not isinstance(stars, int) or stars < 0:
        sys.exit(f"Unexpected star count: {stars!r}")
    out = {"repository": REPO, "stars": stars, "downloads": total}
    (ROOT / "website/github-stats.json").write_text(json.dumps(out, indent=2) + "\n")
    print(f"stars={stars} downloads={total} " + " ".join(f"{t}={n}" for t, n in per_release.items()))


if __name__ == "__main__":
    main()
