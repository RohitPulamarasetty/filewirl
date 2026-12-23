#!/usr/bin/env python3
"""Tests for the release tooling: version.py and make-update-feed.py."""
import importlib.util
import json
import shutil
import tempfile
import os
import subprocess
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
security = load("check_security_config", "check-security-config.py")
notes = load("release_notes", "release-notes.py")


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

    def test_long_notes_are_cut_at_a_line_and_link_to_the_rest(self):
        notes = "- a line of release notes\n" * 400
        short = feed.build("v0.2.0", notes, [self.entry()], now=WHEN)["notes"]
        self.assertLessEqual(len(short), 4000)
        self.assertIn("- a line of release notes\n\nFull notes: ", short)
        self.assertTrue(short.endswith("/releases/tag/v0.2.0"))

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
            self.assertNotIn("ui-driver", path.read_text(), path.name)
        manifest = (ROOT / "apps/studio/src-tauri/Cargo.toml").read_text()
        self.assertIn("\nupdate-testing = []\n", manifest)
        self.assertNotIn("default = [", manifest)


class PackagedNoticeTests(unittest.TestCase):
    def test_every_installer_ships_the_notices_studio_reads(self):
        source = (ROOT / "apps/studio/src-tauri/src/workspace.rs").read_text()
        names = source.split("fn license_text", 1)[1].split("return Ok(text)", 1)[0]
        wanted = [n for n in ("RUST-NOTICES.txt", "STUDIO-RUST-NOTICES.txt", "STUDIO-WEB-NOTICES.txt") if f'"{n}"' in names]
        self.assertEqual(len(wanted), 3)
        windows_linux = (ROOT / "apps/studio/src-tauri/tauri.bundle.conf.json").read_text()
        macos = (ROOT / "scripts/build-studio-macos.sh").read_text()
        for name in wanted:
            self.assertIn(f'"{name}"', windows_linux, f"Windows and Linux installers omit {name}")
            self.assertIn(name, macos, f"The macOS app omits {name}")


class InstallerTests(unittest.TestCase):
    def test_installers_carry_no_readme(self):
        bundle = (ROOT / "apps/studio/src-tauri/tauri.bundle.conf.json").read_text()
        self.assertNotIn("readme", bundle.lower())
        self.assertNotIn("Read me", (ROOT / "scripts/package-macos.py").read_text())

    def test_packaging_does_not_override_the_declared_dependencies(self):
        # Tauri merges configs by replacing lists, which once dropped curl from the DEB.
        base = json.loads((ROOT / "apps/studio/src-tauri/tauri.conf.json").read_text())["bundle"]
        extra = json.loads((ROOT / "apps/studio/src-tauri/tauri.bundle.conf.json").read_text())["bundle"]
        self.assertIn("curl", base["linux"]["deb"]["depends"])
        self.assertIn("curl", base["linux"]["rpm"]["depends"])
        self.assertNotIn("linux", extra)
        self.assertEqual(base["publisher"], "Rohit Kumar Pulamarasetty")

    def test_a_final_macos_release_needs_apple_credentials(self):
        text = (ROOT / ".github/workflows/release.yml").read_text()
        script = text.split("id: apple\n", 1)[1].split("run: |\n", 1)[1].split("      - name:", 1)[0]
        names = ["CERTIFICATE", "CERTIFICATE_PASSWORD", "SIGNING_IDENTITY", "ID", "TEAM_ID", "APP_PASSWORD"]

        def outcome(release, count, unnotarized="false"):
            with tempfile.TemporaryDirectory() as folder:
                out = Path(folder) / "out"
                env = {"PATH": os.environ["PATH"], "RELEASE": release, "UNNOTARIZED": unnotarized, "GITHUB_OUTPUT": str(out)}
                env.update({f"APPLE_{n}": "x" if i < count else "" for i, n in enumerate(names)})
                code = subprocess.run(["bash", "-e", "-c", script], env=env, capture_output=True).returncode
                return code, out.read_text().strip() if out.exists() else ""

        self.assertEqual(outcome("0.8.0", 6), (0, "notarized=true"))
        self.assertEqual(outcome("0.8.0-rc.1", 0), (0, "notarized=false"))
        self.assertEqual(outcome("0.8.0", 0)[0], 1)
        self.assertEqual(outcome("0.8.0-rc.1", 3)[0], 1)
        # Only the owner's explicit choice lets a final version through, and it is still recorded as not notarized.
        self.assertEqual(outcome("0.8.0", 0, "true"), (0, "notarized=false"))
        self.assertEqual(outcome("0.8.0", 3, "true")[0], 1)


PINNED = "actions/checkout@11d5960a326750d5838078e36cf38b85af677262"


class ReleaseNotesTests(unittest.TestCase):
    """The notes say how the files are signed, read from the files themselves."""

    def program(self, folder, signed):
        import struct
        data = bytearray(1024)
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 0x3C, 128)
        data[128:132] = b"PE\0\0"
        struct.pack_into("<H", data, 152, 0x20B)
        if signed:
            struct.pack_into("<II", data, 152 + 112 + 32, 512, 256)
        path = Path(folder) / f"setup-{signed}.exe"
        path.write_bytes(data)
        return path

    def test_the_signature_block_is_read_from_the_installer(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertTrue(notes.has_signature(self.program(folder, True)))
            self.assertFalse(notes.has_signature(self.program(folder, False)))

    def test_every_combination_is_described_as_it_is(self):
        text = "a\n> **Status:** not published.\n<!-- signing -->x<!-- /signing --> b\n"
        for notarized in ("yes", "no"):
            for signed in (True, False, None):
                out = notes.render(text, notarized, signed)
                self.assertNotIn("Status:", out)
                self.assertNotIn("<!--", out)
                self.assertEqual("not notarized by Apple" in out, notarized == "no")
                self.assertEqual("installer is not signed" in out, signed is False)
                self.assertEqual("installer is signed" in out, signed is True)
        with self.assertRaises(SystemExit):
            notes.render("no markers", "yes", True)

    def test_the_next_release_has_the_markers(self):
        version = (ROOT / "VERSION").read_text().strip()
        notes.render((ROOT / f"docs/release-notes-{version}.md").read_text("utf-8"), "no", False)


class SecurityConfigTests(unittest.TestCase):
    def problems(self, text, name="x.yml"):
        return security.workflow_problems(name, text)

    def test_the_repository_passes(self):
        found = []
        for path in sorted(security.WORKFLOWS.glob("*.yml")):
            found += security.workflow_problems(path.name, path.read_text())
        self.assertEqual(found, [])

    def test_an_unpinned_action_is_reported(self):
        text = "permissions:\n  contents: read\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n"
        self.assertTrue(any("not pinned" in p for p in self.problems(text)))
        ok = f"permissions:\n  contents: read\njobs:\n  a:\n    steps:\n      - uses: {PINNED} # v4\n        with:\n          persist-credentials: false\n"
        self.assertEqual(self.problems(ok), [])

    def test_a_checkout_that_keeps_the_token_is_reported(self):
        text = f"permissions:\n  contents: read\njobs:\n  a:\n    steps:\n      - uses: {PINNED}\n      - run: true\n"
        self.assertTrue(any("keeps the token" in p for p in self.problems(text)))
        self.assertEqual(self.problems(text, "website-stats.yml"), [])

    def test_missing_permissions_and_privileged_triggers_are_reported(self):
        self.assertTrue(any("permissions" in p for p in self.problems("on: push\njobs: {}\n")))
        text = "permissions: {}\non:\n  pull_request_target:\n    branches: [main]\n"
        self.assertTrue(any("privileged trigger" in p for p in self.problems(text)))

    def test_outsider_values_must_not_reach_a_shell(self):
        head = "permissions:\n  contents: read\njobs:\n  a:\n    steps:\n"
        bad = head + "      - run: echo ${{ github.event.pull_request.title }}\n"
        self.assertTrue(any("untrusted" in p for p in self.problems(bad)))
        block = head + "      - run: |\n          echo ok\n          echo ${{ inputs.release }}\n"
        self.assertTrue(any("inputs.release" in p for p in self.problems(block)))
        good = head + "      - env:\n          RELEASE: ${{ inputs.release }}\n        run: |\n          echo \"$RELEASE\" ${{ matrix.triple }}\n"
        self.assertEqual(self.problems(good), [])

    def test_secrets_are_recognised(self):
        self.assertTrue(security.secret_problems("f", "-----BEGIN " + "PRIVATE KEY-----"))
        self.assertTrue(security.secret_problems("f", "token ghp_" + "a" * 36))
        self.assertTrue(security.secret_problems("f", "AKIA" + "A" * 16))
        self.assertTrue(security.secret_problems("f", "untrusted comment: minisign encrypted sec" + "ret key"))
        self.assertEqual(security.secret_problems("f", "untrusted comment: Filewirl TEST key A (private half discarded)"), [])
        self.assertEqual(security.secret_problems("f", "sha512-" + "A" * 80), [])


if __name__ == "__main__":
    unittest.main()
