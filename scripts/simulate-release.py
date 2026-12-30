#!/usr/bin/env python3
"""Rehearse publishing the version in VERSION on a throwaway copy of the repo.

    scripts/simulate-release.py [--keep DIR]

Runs what website-release-sync.yml runs (with made-up asset records in place of
the GitHub release), tags the copy, then runs every website and claims check.
Nothing outside the copy is changed and nothing touches the network.
"""
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKS = [
    "scripts/check-website.mjs", "scripts/check-site-discovery.mjs", "scripts/check-seo.mjs",
    "scripts/check-site-domain.mjs", "website/scripts/seo-validate.mjs", "website/scripts/claims-check.mjs",
    "scripts/check-release-claims.mjs",
]


def fake_release(version):
    names = [
        f"Filewirl-{version}-macos-universal.dmg", f"Filewirl.Studio_{version}_x64-setup.exe",
        f"Filewirl.Studio_{version}_amd64.AppImage", f"Filewirl.Studio_{version}_amd64.deb",
        f"Filewirl.Studio-{version}-1.x86_64.rpm",
    ]
    url = f"https://github.com/RohitPulamarasetty/filewirl/releases/download/v{version}/"
    return {
        "tag_name": f"v{version}", "html_url": f"https://github.com/RohitPulamarasetty/filewirl/releases/tag/v{version}",
        "draft": False, "prerelease": False, "published_at": "2026-12-20T12:00:00Z",
        "assets": [{"name": n, "browser_download_url": url + n, "digest": f"sha256:{i + 1:064x}", "size": 30_000_000 + i}
                   for i, n in enumerate(names)],
    }


def main():
    version = (ROOT / "VERSION").read_text().strip()
    published = json.loads((ROOT / "website/downloads.json").read_text())["platforms"][0]["artifacts"][0]["version"]
    if version == published:
        print(f"{version} is already published; nothing to rehearse.")
        return
    keep = sys.argv[2] if sys.argv[1:2] == ["--keep"] else None
    copy = Path(keep or tempfile.mkdtemp(prefix="filewirl-release-")).resolve()

    def run(*command):
        subprocess.run(command, cwd=copy, check=True)

    try:
        subprocess.run(["git", "clone", "-q", "--no-hardlinks", str(ROOT), str(copy)], check=True)
        # Include what is not committed yet, so a change can be rehearsed before committing.
        changed = subprocess.run(["git", "ls-files", "-m", "-o", "-d", "--exclude-standard"], cwd=ROOT,
                                 check=True, capture_output=True, text=True).stdout.split("\n")
        for name in filter(None, changed):
            source, target = ROOT / name, copy / name
            if source.is_file():
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(source, target)
            else:
                target.unlink(missing_ok=True)
        run("git", "add", "-A")
        identity = ["-c", "user.name=rehearsal", "-c", "user.email=rehearsal@localhost"]
        run("git", *identity, "commit", "-q", "--allow-empty", "-m", "state to publish")
        run("git", "tag", "-f", f"v{version}")
        release = json.dumps(fake_release(version))
        # The published version becomes the first of the older ones.
        every = json.dumps([[fake_release(version), fake_release(published)]])
        run(sys.executable, "-c", (
            "import runpy, subprocess, types\n"
            "real = subprocess.run\n"
            f"subprocess.run = lambda c, **k: types.SimpleNamespace(stdout={every!r} if '--paginate' in c else {release!r}) if c[0] == 'gh' else real(c, **k)\n"
            "import sys; sys.argv = ['make-downloads-json.py', " + repr(f"v{version}") + "]\n"
            "runpy.run_path('scripts/make-downloads-json.py', run_name='__main__')\n"
        ))
        # The rehearsal's installer metadata is synthetic; its platform capability
        # data must likewise be a fixture, never published as verification.
        # Real release sync still requires an independently verified manifest entry.
        capabilities_path = copy / "website/release-capabilities.json"
        capabilities = json.loads(capabilities_path.read_text())
        if version not in capabilities:
            capabilities[version] = {"imageFormats": {"heic": ["macOS", "Windows", "Linux"]}}
            capabilities_path.write_text(json.dumps(capabilities, indent=2) + "\n")
            print(f"Before the real release: website/release-capabilities.json has no {version} entry, and the site sync stops "
                  "without one. Add the systems where the packaged app opened and saved HEIC. This rehearsal made one up.")
        run(sys.executable, "scripts/sync-website-tools.py")
        run("node", "website/scripts/prepare-site.mjs")
        for check in CHECKS:
            run("node", check)
        run("git", "add", "website", "README.md", "CHANGELOG.md", "docs", "assets/screenshots")
        left = [line for line in subprocess.run(["git", "status", "--porcelain"], cwd=copy, check=True, capture_output=True,
                                                text=True).stdout.splitlines() if line[:2] not in ("A ", "M ", "D ", "R ")]
        if left:
            sys.exit(f"The sync would not commit: {left}")
        run("git", "diff", "--cached", "--shortstat")
        print(f"Rehearsal of {version} passed" + (f"; the copy is in {copy}" if keep else ""))
    finally:
        if not keep:
            shutil.rmtree(copy, ignore_errors=True)


if __name__ == "__main__":
    main()
