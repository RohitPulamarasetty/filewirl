#!/usr/bin/env python3
"""Install a verified local Filewirl bundle; optionally prune duplicate build apps.

Only recognized Filewirl development bundles are eligible for replacement or
pruning. Build caches, source checkouts and user documents are left alone.
"""
import argparse
import ctypes
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import uuid

BUNDLES = {
    "io.github.rohitpulamarasetty.filewirl.dev": "Filewirl",
    "io.github.rohitpulamarasetty.filewirl.studio.dev": "filewirl-studio",
}


def identity(path):
    if path.is_symlink() or not path.is_dir():
        raise ValueError(f"Not a regular app bundle: {path}")
    with (path / "Contents/Info.plist").open("rb") as stream:
        info = plistlib.load(stream)
    identifier = info.get("CFBundleIdentifier")
    executable = BUNDLES.get(identifier)
    if executable is None or info.get("CFBundleExecutable") != executable:
        raise ValueError(f"Not a recognized Filewirl development bundle: {path}")
    binary = path / "Contents/MacOS" / executable
    if not binary.is_file() or binary.is_symlink():
        raise ValueError(f"Missing Filewirl executable: {path}")
    return identifier


def verify(path):
    identifier = identity(path)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", str(path)], check=True)
    return identifier


def running_bundles():
    result = subprocess.run(["ps", "-axo", "command="], check=True, capture_output=True, text=True)
    return result.stdout.splitlines()


def assert_stopped(path):
    prefix = str(path) + "/Contents/"
    if any(line.startswith(prefix) for line in running_bundles()):
        raise ValueError(f"Quit this Filewirl copy before replacing or removing it: {path}")


def duplicates(root, protected):
    # Do not follow symlinks or descend into a bundle after finding its parent.
    found = []
    for parent, directories, _ in os.walk(root, followlinks=False):
        directories[:] = [name for name in directories if name not in {
            "node_modules", "rust-target", "target", ".git", "toolchains"
        } and not (Path(parent) / name).is_symlink()]
        for name in list(directories):
            if not name.endswith(".app"):
                continue
            directories.remove(name)
            path = Path(parent) / name
            if path.resolve() in protected:
                continue
            try:
                identity(path)
            except (ValueError, OSError, plistlib.InvalidFileException):
                continue
            found.append(path)
    return found


def move_exclusive(source, destination):
    # macOS RENAME_EXCL atomically rejects any destination created after preflight.
    libc = ctypes.CDLL(None, use_errno=True)
    rename = libc.renamex_np
    rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(os.fsencode(source), os.fsencode(destination), 0x00000004):
        code = ctypes.get_errno()
        raise OSError(code, os.strerror(code), str(destination))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--destination", type=Path, default=Path.home() / "Applications/Filewirl.app")
    parser.add_argument("--prune-builds", type=Path, help="Explicit build directory to scan for old Filewirl apps")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--start-at-login", action="store_true", help="Launch the installed host and request macOS Login Items registration")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("This installer requires macOS.")
    # Inspect the unresolved path too, so a symlink cannot authorize a different bundle.
    if args.bundle.is_symlink() or args.destination.is_symlink():
        parser.error("App bundle paths must not be symlinks.")
    source, destination = args.bundle.resolve(), args.destination.resolve()
    if verify(source) != "io.github.rohitpulamarasetty.filewirl.dev":
        parser.error("Choose the combined Filewirl.app containing the menu-bar host.")
    verify(source / "Contents/Resources/Filewirl Studio.app")
    if source == destination or source in destination.parents or destination in source.parents:
        parser.error("Source and destination must be separate bundles.")
    if destination.exists():
        verify(destination)
        assert_stopped(destination)
    old = []
    if args.prune_builds:
        root = args.prune_builds.resolve(strict=True)
        if not root.is_dir() or root in {Path("/"), Path.home(), Path.home() / "Documents", Path.home() / "Applications", Path("/Applications")}:
            parser.error("Choose a dedicated build directory for pruning.")
        old = duplicates(root, {source, destination})
        for path in old:
            assert_stopped(path)
    print(f"Install: {source} → {destination}")
    print(f"Old Filewirl build bundles: {len(old)}")
    for path in old:
        print(f"Remove: {path}")
    if args.dry_run:
        return
    destination.parent.mkdir(parents=True, exist_ok=True)
    # Stage on the destination volume and validate before touching the installed copy.
    with tempfile.TemporaryDirectory(prefix=".filewirl-install-", dir=destination.parent) as temporary:
        stage = Path(temporary) / "Filewirl.app"
        backup = destination.parent / (".filewirl-previous-" + uuid.uuid4().hex + ".app")
        subprocess.run(["ditto", str(source), str(stage)], check=True)
        verify(stage)
        had_previous = destination.exists()
        if had_previous:
            move_exclusive(destination, backup)
        installed = False
        try:
            move_exclusive(stage, destination)
            installed = True
            verify(destination)
        except BaseException as error:
            try:
                if installed:
                    move_exclusive(destination, stage)
                if had_previous:
                    move_exclusive(backup, destination)
            except OSError as rollback_error:
                # Keep the prior valid bundle outside TemporaryDirectory cleanup.
                raise RuntimeError(f"Installation failed; previous app retained at {backup}. {rollback_error}") from error
            raise
        if had_previous:
            shutil.rmtree(backup)
        # Only remove old builds after the installed bundle passes verification.
        for path in old:
            identity(path)
            assert_stopped(path)
            shutil.rmtree(path)
    print(f"Installed and verified {destination}; removed {len(old)} old build bundles.")
    if args.start_at_login:
        subprocess.run(["open", "-a", str(destination), "--args", "--enable-login"], check=True)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, RuntimeError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
