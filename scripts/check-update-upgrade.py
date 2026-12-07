#!/usr/bin/env python3
"""Upgrade real packaged Filewirl builds from a local feed (CI only).

    check-update-upgrade.py --old OLD --new NEW --key KEY --trace DIR [--deb DEB]

OLD and NEW are NSIS installers on Windows or AppImages on Linux, both built
with the `update-testing` feature for http://127.0.0.1:8765/releases, the
public half of KEY and the trace folder DIR (see docs/updates.md). KEY is a
throwaway rsign/minisign key without a password. The script installs and
removes Filewirl for the current account, so run it only on a disposable
machine.
"""
import argparse
import functools
import hashlib
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import threading
import time
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

WINDOWS = sys.platform == "win32"
PORT = 8765
BASE = f"http://127.0.0.1:{PORT}"
OLD, NEW = "0.1.0-updatetest.1", "0.1.0-updatetest.2"
IDENTIFIER = "io.github.rohitpulamarasetty.filewirl.studio.dev"
PLATFORM = "windows-x86_64" if WINDOWS else "linux-x86_64"
PACKAGE = "Filewirl-setup.exe" if WINDOWS else "Filewirl.AppImage"
SETTINGS = '{"mode":"low"}'

spec = importlib.util.spec_from_file_location("feed", Path(__file__).with_name("make-update-feed.py"))
feed_tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(feed_tool)

if WINDOWS:
    DATA = Path(os.environ["APPDATA"]) / IDENTIFIER
    INSTALL = Path(os.environ["LOCALAPPDATA"]) / "Filewirl Studio"
    APP = INSTALL / "filewirl-studio.exe"
    BACKUP = Path(f"{INSTALL}.previous")
else:
    DATA = Path.home() / ".local/share" / IDENTIFIER
    INSTALL = Path.home() / "Applications"
    APP = INSTALL / PACKAGE
    BACKUP = INSTALL / f".{PACKAGE}.previous"


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def until(what, done, seconds=240):
    end = time.time() + seconds
    while time.time() < end:
        if done():
            return
        time.sleep(1)
    raise AssertionError(f"timed out waiting for {what}")


class Run:
    def __init__(self, args):
        self.args = args
        self.trace = Path(args.trace)
        self.trace.mkdir(parents=True, exist_ok=True)
        self.work = self.trace / "work"
        self.work.mkdir(exist_ok=True)
        self.served = self.work / "served"
        self.served.mkdir(exist_ok=True)
        self.server = None

    # ---- the feed

    def sign(self, package, version):
        signature = self.work / f"{version}.minisig"
        subprocess.run(
            ["rsign", "sign", "-W", "-s", self.args.key, "-x", str(signature),
             "-t", f"filewirl-update version={version} platform={PLATFORM}", str(package)],
            check=True,
        )
        return signature

    def publish(self, tamper=False, replay=False):
        package = self.served / PACKAGE
        shutil.copyfile(self.args.new, package)
        feed = feed_tool.build(f"v{NEW}", "Update test.", [(PLATFORM, package, self.sign(package, NEW))])
        entry = feed["platforms"][PLATFORM]
        entry["url"] = f"{BASE}/{PACKAGE}"
        if replay:
            # A genuine signature, but for another version of the same bytes.
            entry["signature"] = self.sign(package, OLD).read_text()
        if tamper:
            data = bytearray(package.read_bytes())
            data[len(data) // 2] ^= 1
            package.write_bytes(data)
        (self.served / "latest.json").write_text(json.dumps(feed))
        (self.served / "releases").write_text(json.dumps([{
            "tag_name": f"v{NEW}", "name": "Update test", "draft": False, "prerelease": True,
            "assets": [{"name": "latest.json", "browser_download_url": f"{BASE}/latest.json"}],
        }]))
        if not self.server:
            handler = functools.partial(SimpleHTTPRequestHandler, directory=str(self.served))
            self.server = ThreadingHTTPServer(("127.0.0.1", PORT), handler)
            threading.Thread(target=self.server.serve_forever, daemon=True).start()

    # ---- the installed app

    def lines(self):
        log = self.trace / "trace.log"
        return log.read_text(encoding="utf-8", errors="replace").splitlines() if log.exists() else []

    def seen(self, version, text):
        return any(line.startswith(f"{version} {text}") for line in self.lines())

    def stop(self):
        if WINDOWS:
            for name in ("filewirl-studio.exe", "filewirl-engine.exe"):
                subprocess.run(["taskkill", "/F", "/IM", name], capture_output=True)
        else:
            subprocess.run(["pkill", "-9", "-f", "filewirl-studio|Filewirl.AppImage"], capture_output=True)
        time.sleep(2)

    def fresh_install(self, action="quit"):
        """The old version, with a settings file an upgrade must not touch."""
        self.stop()
        shutil.rmtree(DATA / "updates", ignore_errors=True)
        if BACKUP.is_dir():
            shutil.rmtree(BACKUP)
        else:
            BACKUP.unlink(missing_ok=True)
        if WINDOWS:
            uninstall = INSTALL / "uninstall.exe"
            if uninstall.exists():
                subprocess.run([str(uninstall), "/S"], check=True)
                until("the uninstaller", lambda: not APP.exists())
            subprocess.run([self.args.old, "/S"], check=True, timeout=300)
            until("the old install", APP.exists)
            self.stop()
        else:
            INSTALL.mkdir(exist_ok=True)
            shutil.copyfile(self.args.old, APP)
            APP.chmod(0o755)
        DATA.mkdir(parents=True, exist_ok=True)
        (DATA / "performance.json").write_text(SETTINGS)
        (self.trace / "action").write_text(action)
        (self.trace / "trace.log").unlink(missing_ok=True)

    def launch(self, app=None):
        with open(self.trace / "app.log", "ab") as log:
            process = subprocess.Popen([str(app or APP)], stdout=log, stderr=log)
            try:
                process.wait(timeout=240)
            except subprocess.TimeoutExpired:
                process.kill()
                raise AssertionError("Studio did not close") from None

    def installed(self):
        if not WINDOWS:
            digest_now = digest(APP) if APP.exists() else ""
            return {digest(self.args.old): OLD, digest(self.args.new): NEW}.get(digest_now, "unknown")
        import winreg
        key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Filewirl Studio"
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as handle:
            return winreg.QueryValueEx(handle, "DisplayVersion")[0]

    def staged(self):
        folder = DATA / "updates"
        return [p.name for p in folder.iterdir() if p.is_dir()] if folder.exists() else []

    def settings_kept(self):
        assert (DATA / "performance.json").read_text() == SETTINGS, "the settings file changed"
        assert any(line.startswith(f"{NEW} settings") and "kept,auto" in line for line in self.lines()), \
            "the webview preferences did not survive"

    # ---- scenarios

    def rejected(self, name, why):
        self.launch()
        assert any(why in line for line in self.lines()), f"{name}: expected {why!r}"
        time.sleep(5)
        assert self.installed() == OLD, f"{name}: the app changed"
        assert not self.staged(), f"{name}: something was left staged"
        print(f"PASS {name}")

    def all(self):
        self.fresh_install()
        assert self.installed() == OLD
        self.rejected("offline check fails plainly and changes nothing", "outcome check error:")

        self.publish(tamper=True)
        self.rejected("a tampered package is rejected", "signature did not check out")

        self.publish(replay=True)
        (self.trace / "trace.log").unlink(missing_ok=True)
        self.rejected("a signature for another version is rejected", "signed for a different version")

        self.publish()
        self.fresh_install("quit")
        self.launch()
        assert self.seen(OLD, "outcome download ok"), "the update was not downloaded"
        until("the install at quit", lambda: self.installed() == NEW and not BACKUP.exists())
        time.sleep(5)
        self.stop()
        self.launch()
        assert self.seen(NEW, "start"), "the new version did not run"
        self.settings_kept()
        until("the stale download to be cleared", lambda: not self.staged(), 20)
        print("PASS automatic download, install at quit, settings preserved")

        self.fresh_install("restart")
        self.launch()
        until("the restarted new version", lambda: self.seen(NEW, "settings"))
        assert self.installed() == NEW
        self.settings_kept()
        print("PASS restart to update reopens the new version")

        self.fresh_install("restart")
        if WINDOWS:
            BACKUP.mkdir()
        else:
            BACKUP.write_text("in the way")
        self.launch()
        until("the old version to report the failure", lambda: self.seen(OLD, "failed-install-reported"))
        assert self.installed() == OLD
        print("PASS a failed install keeps and reopens the old version")

        if self.args.deb:
            self.package_managed()

    def package_managed(self):
        self.fresh_install()
        subprocess.run(["sudo", "apt-get", "install", "-y", str(Path(self.args.deb).resolve())], check=True)
        binary = Path("/usr/bin/filewirl-studio")
        before = digest(binary)
        self.launch(binary)
        assert self.seen(OLD, "outcome check newer=true managed=true"), "the deb install did not just notify"
        assert not any("download" in line for line in self.lines()), "a packaged install downloaded"
        assert not self.staged() and digest(binary) == before
        subprocess.run(["sudo", "apt-get", "remove", "-y", "filewirl-studio"], check=True)
        print("PASS a deb install only notifies")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--old", required=True)
    parser.add_argument("--new", required=True)
    parser.add_argument("--key", required=True)
    parser.add_argument("--trace", required=True)
    parser.add_argument("--deb")
    args = parser.parse_args()
    args.old, args.new = str(Path(args.old).resolve()), str(Path(args.new).resolve())
    run = Run(args)
    try:
        run.all()
    except BaseException:
        print("---- trace of the failing scenario")
        print("\n".join(run.lines()))
        log = run.trace / "app.log"
        if log.exists():
            print("---- app output (tail)")
            print(log.read_text(errors="replace")[-4000:])
        print("---- updates folder:", sorted(p.name for p in (DATA / "updates").glob("*")))
        raise
    finally:
        run.stop()


if __name__ == "__main__":
    main()
