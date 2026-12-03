#!/usr/bin/env python3
"""Package and validate a universal macOS developer-preview disk image.

The input bundle is read-only. The final DMG is committed exclusively only after
image verification and a read-only mount verify its app, architectures and notices.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile


def run(*args):
    return subprocess.run(list(map(str, args)), check=True, capture_output=True)


def verify(app):
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    if info.get("CFBundleIdentifier") != "io.github.rohitpulamarasetty.filewirl.dev":
        raise ValueError("Choose the combined Filewirl development app.")
    studio = app / "Contents/Resources/Filewirl Studio.app"
    for binary in [app / "Contents/MacOS/Filewirl", app / "Contents/MacOS/filewirl-engine", studio / "Contents/MacOS/filewirl-studio"]:
        architectures = run("lipo", "-archs", binary).stdout.decode().split()
        if set(architectures) != {"arm64", "x86_64"}:
            raise ValueError("The DMG requires Apple silicon and Intel slices in all three executables.")
    for folder in [app / "Contents/Resources", studio / "Contents/Resources"]:
        for name in ["LICENSE", "NOTICE", "BRANDING.md", "RUST-NOTICES.txt"]:
            if not (folder / name).is_file():
                raise ValueError("Required bundled license notices are missing.")
    for name in ["STUDIO-RUST-NOTICES.txt", "STUDIO-WEB-NOTICES.txt"]:
        if not (studio / "Contents/Resources" / name).is_file():
            raise ValueError("Required Studio notices are missing.")
    run("codesign", "--verify", "--deep", "--strict", app)
    return info


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--development", action="store_true", required=True, help="Explicitly package the ad-hoc-signed, unnotarized development app")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("macOS is required.")
    if args.app.is_symlink() or args.output.is_symlink() or args.output.exists():
        parser.error("Choose a regular input bundle and a new output file.")
    app, output = args.app.resolve(), args.output.resolve()
    if output.suffix.lower() != ".dmg" or app in output.parents:
        parser.error("Choose a .dmg output outside the input app.")
    info = verify(app)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".filewirl-dmg-", dir=output.parent) as temporary:
        stage = Path(temporary)
        payload = stage / "payload"
        payload.mkdir()
        run("ditto", app, payload / "Filewirl.app")
        (payload / "Applications").symlink_to("/Applications", target_is_directory=True)
        (payload / "Read me.txt").write_text(
            "Filewirl developer preview\n\n"
            "Drag Filewirl.app into Applications, then open it from there.\n"
            "Filewirl stays in the menu bar; choose Open Studio for the workspace.\n"
            "Enable Start Filewirl when I log in in Settings if desired.\n\n"
            "This preview is ad-hoc signed, not Developer ID signed or notarized.\n"
            "macOS may require approval in Privacy & Security before opening it.\n"
            "Requires macOS 13 or later. Supports Apple silicon and Intel.\n"
            "Experimental Shift-drag is opt-in. Windows/Linux installers are pending.\n\n"
            "All processing is offline. Originals remain untouched.\n"
            "License and third-party notices are included inside the app.\n"
            "Source: https://github.com/RohitPulamarasetty/filewirl\n"
        )
        image = stage / "Filewirl.dmg"
        run("hdiutil", "create", "-volname", "Filewirl", "-srcfolder", payload, "-format", "UDZO", image)
        run("hdiutil", "verify", image)
        mount = stage / "mounted"
        mount.mkdir()
        attached = False
        try:
            run("hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, image)
            attached = True
            verify(mount / "Filewirl.app")
            if os.readlink(mount / "Applications") != "/Applications":
                raise ValueError("The installer Applications shortcut is invalid.")
            if not (mount / "Read me.txt").is_file():
                raise ValueError("The developer-preview notice is missing.")
        finally:
            if attached:
                run("hdiutil", "detach", mount)
        with image.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        size = image.stat().st_size
        os.link(image, output)  # atomic no-clobber commit on the same volume
    print(json.dumps({"file": output.name, "sha256": digest, "bytes": size, "app_version": info["CFBundleShortVersionString"], "architecture": "Apple silicon & Intel", "development": True, "notarized": False}))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        if isinstance(error, subprocess.CalledProcessError):
            print(error.stderr.decode(errors="replace"), file=sys.stderr)
        raise SystemExit(str(error)) from error
