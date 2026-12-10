#!/usr/bin/env python3
"""Tests for the release tooling: version.py and make-update-feed.py."""
import importlib.util
import json
import shutil
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "apps/studio/src-tauri/tests/fixtures/update"
WHEN = datetime(2026, 12, 6, tzinfo=timezone.utc)


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


version = load("version", "version.py")
feed = load("make_update_feed", "make-update-feed.py")


class VersionTests(unittest.TestCase):
    def copy(self):
        tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, tmp)
        for key in version.TARGETS:
            path = key.split("#")[0]
            (tmp / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, tmp / path)
        return tmp

    def test_repository_is_consistent(self):
        self.assertEqual(version.check(), [])

    def test_set_rewrites_every_file_and_keeps_json_valid(self):
        tmp = self.copy()
        version.set_version("7.8.9", tmp)
        self.assertEqual(version.check(tmp), [])
        self.assertEqual(set(version.current(tmp).values()), {"7.8.9"})
        for path in ["apps/studio/package.json", "apps/studio/package-lock.json", "apps/studio/src-tauri/tauri.conf.json"]:
            json.loads((tmp / path).read_text())

    def test_a_single_stale_file_is_reported(self):
        tmp = self.copy()
        conf = tmp / "apps/studio/src-tauri/tauri.conf.json"
        core = (ROOT / "VERSION").read_text().strip()
        conf.write_text(conf.read_text().replace(f'"version": "{core}"', '"version": "0.0.9"'))
        problems = version.check(tmp)
        self.assertEqual(len(problems), 1)
        self.assertIn("tauri.conf.json", problems[0])

    def test_release_strings_must_share_the_core(self):
        core = (ROOT / "VERSION").read_text().strip()
        self.assertEqual(version.check(release=f"v{core}-preview.3"), [])
        self.assertEqual(version.check(release=core), [])
        self.assertEqual(len(version.check(release="v9.9.9")), 1)
        self.assertEqual(len(version.check(release="latest")), 1)

    def test_set_rejects_non_versions(self):
        with self.assertRaises(SystemExit):
            version.set_version("1.2")


class FeedTests(unittest.TestCase):
    def entry(self, signature="payload-0.2.0.sig", platform="darwin-aarch64"):
        return (platform, FIXTURES / "payload.bin", FIXTURES / signature)

    def test_matches_the_golden_feed_studio_parses(self):
        built = feed.build("v0.2.0", "Fixes.", [self.entry()], now=WHEN)
        golden = json.loads((FIXTURES / "latest.json").read_text())
        self.assertEqual(built, golden)

    def test_rejects_a_signature_for_another_version_or_platform(self):
        with self.assertRaisesRegex(ValueError, "signed as"):
            feed.build("v0.2.0", "", [self.entry("payload-0.1.5.sig")])
        with self.assertRaisesRegex(ValueError, "signed as"):
            feed.build("v0.2.0", "", [self.entry(platform="linux-x86_64")])

    def test_rejects_bad_input(self):
        for tag in ["0.2.0", "v1.2", "v1.2.3/../x", ""]:
            with self.assertRaises(ValueError, msg=tag):
                feed.build(tag, "", [self.entry()])
        with self.assertRaises(ValueError):
            feed.build("v0.2.0", "", [])
        with self.assertRaises(ValueError):
            feed.build("v0.2.0", "", [self.entry(), self.entry()])
        with self.assertRaises(ValueError):
            feed.build("v0.2.0", "", [self.entry(platform="plan9-mips")])

    def test_rejects_a_garbled_signature(self):
        tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, tmp)
        bad = tmp / "bad.sig"
        bad.write_text("untrusted comment: x\nAAAA\ntrusted comment: y\nAAAA\n")
        with self.assertRaises(Exception):
            feed.build("v0.2.0", "", [("darwin-aarch64", FIXTURES / "payload.bin", bad)])


class UpdateTestingStaysOutOfReleases(unittest.TestCase):
    def test_nothing_that_builds_a_release_enables_it(self):
        for path in [ROOT / ".github/workflows/release.yml", *(ROOT / "scripts").glob("*.sh")]:
            self.assertNotIn("update-testing", path.read_text(), path.name)
        manifest = (ROOT / "apps/studio/src-tauri/Cargo.toml").read_text()
        self.assertIn("\nupdate-testing = []\n", manifest)
        self.assertNotIn("default = [", manifest)


class PackagedNoticeTests(unittest.TestCase):
    def test_every_installer_ships_the_notices_studio_reads(self):
        source = (ROOT / "apps/studio/src-tauri/src/workspace.rs").read_text()
        names = source.split("fn license_text", 1)[1].split("return Ok(text)", 1)[0]
        wanted = [n for n in ("RUST-NOTICES.txt", "STUDIO-RUST-NOTICES.txt", "STUDIO-WEB-NOTICES.txt") if f'"{n}"' in names]
        self.assertEqual(len(wanted), 3)
        windows_linux = (ROOT / ".github/workflows/desktop-packages.yml").read_text()
        macos = (ROOT / "scripts/build-studio-macos.sh").read_text()
        for name in wanted:
            self.assertIn(f'"{name}"', windows_linux, f"Windows and Linux installers omit {name}")
            self.assertIn(name, macos, f"The macOS app omits {name}")


if __name__ == "__main__":
    unittest.main()
