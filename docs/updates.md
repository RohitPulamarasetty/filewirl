# Updates

Filewirl is offline by design, so updating is something a person chooses and
the app can prove. This page records the mechanism we chose and why, how the
pieces fit, what the owner must supply before the first signed release, and
what has and has not been verified.

## Decision

| | `tauri-plugin-updater` | Sparkle | Custom GitHub-releases checker (chosen) |
|---|---|---|---|
| Platforms | macOS, Windows, Linux | macOS only | macOS, Windows, Linux |
| Signatures | minisign | EdDSA (its own format) | minisign (same format as the plugin) |
| Fits our packaging | Needs the Tauri bundler's updater artifacts; Studio sets `bundle.active = false` and is assembled by `scripts/build-*-macos.sh` | Needs the framework embedded in the Swift menu-bar host (`apps/macos`) | Works on whatever archive our scripts produce |
| What gets replaced | The running Studio app. In a release the running process is `Filewirl.app/Contents/Resources/Filewirl Studio.app`, nested inside the menu-bar host app | The app that embeds it | The outermost `.app`, so host and Studio update together |
| Renderer network and permissions | JavaScript API with `updater:*` permissions; the check and download run from the webview | Native, outside Tauri | Native only. The CSP stays `connect-src ipc:` and the renderer calls fixed commands that take no URLs |
| New dependencies | HTTP client and TLS stack, async runtime pieces | A binary framework to ship and keep notices for | `minisign-verify` (MIT, no dependencies) |
| Draft and pre-release handling | Static `latest.json` URL, so a pre-release channel needs custom endpoints | Appcast per channel | Reads the GitHub release list, so channels follow the release flags |
| Delta updates, progress UI | Progress events | Yes | No |

**Chosen: a small native updater in Studio's host, using minisign signatures
and a Tauri-compatible `latest.json` feed.**

1. The plugin's value is its installer. We cannot use that part: our macOS
   app is not produced by the Tauri bundler, and the bundle that must be
   replaced is the *outer* app, not the Tauri one. Using the plugin would
   still have meant writing our own swap logic plus a feed layer.
2. A webview-driven updater widens the renderer's reach. Today the renderer
   cannot name a URL or a path; the updater keeps that property.
3. Sparkle is the best macOS experience and may suit Developer ID builds
   later, but it is macOS-only and would leave Windows and Linux with a second
   system. Nothing here blocks adopting it for macOS later: the minisign key,
   release naming and `VERSION` handling are independent of the installer.
4. Keeping the minisign format and the `latest.json` shape means the plugin
   remains a drop-in alternative if the bundler is adopted.

What we give up: delta downloads, a download progress bar, and ownership of a
~60-line shell swap script (tested, see below).

## How an update happens

1. **Check** (`check_for_updates`). One anonymous HTTPS request lists the
   repository's published releases (drafts are invisible to it). A stable build
   follows stable releases; a pre-release build follows both. The newest
   release must be strictly newer than the running version.
2. **Feed.** The release's `latest.json` asset is fetched. It must be for the
   same version as the release tag and offer a package for this platform
   (`darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `linux-x86_64`, …).
   If anything is missing or invalid, the update is shown as a manual download
   instead. A check never fails because of a broken feed.
3. **Download** (`download_update`). HTTPS only, from
   `github.com/RohitPulamarasetty/filewirl/releases/download/…`; redirects
   must also be HTTPS. Anything else, including query strings, `..`, other
   hosts, user-info or ports, is refused before curl runs.
4. **Verify.** The archive is checked against the public key compiled into the
   build (`apps/studio/src-tauri/updater/filewirl-update.pub`). The signature's
   *trusted comment* must read `filewirl-update version=<V> platform=<P>`, so a
   validly signed older archive cannot be replayed as a newer version, and a
   build for another platform is rejected. A failed check discards the file.
5. **Stage.** The archive is unpacked into a fresh folder under the app data
   directory. On macOS the bundle must contain exactly one app, announce the
   expected version (`FilewirlRelease` in `Info.plist`), have the same bundle
   identifier as the running app, and pass `codesign --verify --deep --strict`.
   Only then is it marked ready (`staged.json`). Stale or older staged updates
   are deleted at launch.
6. **Install** (macOS). *Restart to update* quits Studio and reopens it;
   *Install when I quit* (on by default after an automatic download) does the
   same swap at the next quit. After Studio exits, a detached script waits for
   the process to end, copies the new bundle next to the old one, renames the
   old to a hidden backup, renames the new into place, removes the backup, and
   puts the original back if any step fails. It never overwrites an existing
   backup. If the app's folder is not writable the person is told to move the
   app or download manually.
   On Windows and Linux the verified installer is opened for the person to run;
   in-place replacement there is not implemented.

**Downgrade protection** applies at three points: the feed's version must be
newer than the running one (and equal to its release tag), `download_update`
re-checks that, and the signed trusted comment ties each archive to its exact
version. A stable build ignores pre-releases.

**Settings preservation.** Settings, history and the welcome flag live in the
webview profile and the app data directory, outside the bundle. Replacing the
bundle keeps them as long as the bundle identifier is unchanged, which step 5
enforces. Updating never edits those stores.

## Preference

Settings → Updates has three choices, saved in the same local settings store
as the rest of Studio's preferences (`filewirl-update-mode`):

- **Off** (default): Filewirl never contacts GitHub unless *Check for updates*
  is pressed. The earlier "check automatically" switch maps to *Tell me*.
- **Tell me**: at most one check a day, and a notice on Home when a version is
  out. Nothing is downloaded.
- **Download automatically**: also downloads and verifies the update and
  installs it at the next quit.

*What's new* shows the release notes from the release. About shows the same
status and actions.

## First launch

A skippable welcome (what Filewirl does, the privacy promise, where results
are saved, how to open files) appears once, with an optional "tell me when a
new version is out" box that is off unless ticked. *Settings → Advanced →
Show welcome* reopens it. It reuses the old welcome flag, so people who
already dismissed the earlier card are not welcomed again.

## Version management

`VERSION` is the single source of truth (the numeric core, `0.1.0`).

```bash
python3 scripts/version.py check                  # every file agrees with VERSION
python3 scripts/version.py check --release v0.2.0-preview.1   # …and the tag has the same core
python3 scripts/version.py set 0.2.0              # rewrite every file
```

It covers the workspace and Studio `Cargo.toml`, both `Cargo.lock` entries,
`tauri.conf.json`, `package.json`, `package-lock.json` and the menu-bar app's
`Info.plist`; `build-studio-macos.sh` reads `VERSION`. Pre-release builds
append their suffix through `FILEWIRL_RELEASE` (for example
`0.2.0-preview.1`), which is what the running app reports and compares.
CI runs `check` and `scripts/test-release-scripts.py`.

## Releasing

`.github/workflows/release.yml` is run by hand (*Run workflow*, with the
release such as `0.1.0-preview.3`). It builds the macOS bundle, optionally
signs and notarizes it, signs the update archive, writes `latest.json` with
`scripts/make-update-feed.py`, and creates a **draft pre-release**. It never
publishes and never marks a release "latest": the owner reviews the draft and
publishes it in the GitHub UI. Until then no installed app can see it.

### What the owner must supply

Nothing here is, or may ever be, committed.

1. **Update signing key pair** (required for any installable update). Until it
   exists the repository holds a placeholder at
   `apps/studio/src-tauri/updater/filewirl-update.pub`, builds report "can't
   verify updates yet", and updates stay manual downloads.
   ```bash
   brew install minisign
   minisign -G -E -p apps/studio/src-tauri/updater/filewirl-update.pub -s ~/filewirl-update.key
   ```
   Commit the `.pub` file. Store the secret key file's *contents* as the
   repository secret `UPDATE_SIGNING_KEY` and its password as
   `UPDATE_SIGNING_PASSWORD`. Keep an offline backup of the key; losing it
   means shipping a new build with a new public key by hand.
2. **Apple Developer ID and notarization** (optional; without them the draft
   is ad-hoc signed and its notes say it is not notarized). Secrets:
   `APPLE_CERTIFICATE` (base64 `.p12`), `APPLE_CERTIFICATE_PASSWORD`,
   `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`
   (an app-specific password).

Rotating the signing key requires a release signed with the old key that
carries the new public key.

## Verified, and not yet verified

Verified by automated tests: version ordering and channels; feed parsing and
every rejection path (older or equal versions, tag mismatch, missing platform,
oversized or malformed feeds, non-HTTPS or foreign URLs); signature
verification (valid, tampered file, wrong key, garbage, replayed older
signature, wrong platform, Tauri-style wrapped signatures) against test-only
fixtures; the feed generator's output is parsed by Studio's own parser; the
swap script on throwaway bundles (success, missing new bundle, existing backup
untouched); version tooling; the welcome and update UI in Chromium and WebKit
with accessibility checks; command registration and permissions.

Not verified, because no signing keys exist yet: a real signed, notarized
release downloaded and installed over a running app; the workflow end to end
(its steps were written against the documented tools but have not run); Studio
and the menu-bar host replacing together on a notarized build. Download
progress is not shown. Windows and Linux open the verified installer instead
of replacing the app. Test signatures in
`apps/studio/src-tauri/tests/fixtures/update/` use throwaway keys whose private
halves were discarded; they say nothing about the real key.
