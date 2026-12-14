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

What we give up: delta downloads, and ownership of the small install helpers
(a shell swap script and a PowerShell wrapper around the NSIS installer).

## How an update happens

1. **Check** (`check_for_updates`). One anonymous HTTPS request lists the
   repository's published releases (drafts are invisible to it). A stable build
   follows stable releases; a pre-release build follows both. The newest
   release must be strictly newer than the running version. Offline, the check
   says it couldn't reach GitHub, changes nothing and is tried again later.
2. **Who may install.** macOS replaces its app bundle. On Windows only a copy
   installed by the NSIS installer updates itself. On Linux only an AppImage
   owned by this account, in a folder it can write, does. A deb, rpm or other
   copy under `/usr` or `/opt` belongs to the package manager: it is told a new
   version is out and nothing is downloaded.
3. **Feed.** The release's `latest.json` asset is fetched. It must be for the
   same version as the release tag and offer a package for this platform
   (`darwin-aarch64`, `darwin-x86_64`, `windows-x86_64`, `linux-x86_64`, …).
   If anything is missing or invalid, the update is shown as a manual download
   instead. A check never fails because of a broken feed.
4. **Download** (`download_update`). HTTPS only, from
   `github.com/RohitPulamarasetty/filewirl/releases/download/…`; redirects
   must also be HTTPS. Anything else, including query strings, `..`, other
   hosts, user-info or ports, is refused before curl runs. The interface shows
   how much has arrived (`update_progress`).
5. **Verify.** The size must match the feed and the package must check out
   against the public key compiled into the build
   (`apps/studio/src-tauri/updater/filewirl-update.pub`). The signature's
   *trusted comment* must read `filewirl-update version=<V> platform=<P>`, so a
   validly signed older package cannot be replayed as a newer version, and a
   build for another platform is rejected. A failed check discards the file.
6. **Stage.** Into a fresh folder under the app data directory. On macOS the
   archive is unpacked and the bundle must contain exactly one app, announce
   the expected version (`FilewirlRelease` in `Info.plist`), have the same
   bundle identifier and pass `codesign --verify --deep --strict`. On Windows
   the file must be a `-setup.exe` program, on Linux an AppImage. Only then is
   it marked ready (`staged.json`). Stale or older staged updates are deleted
   at launch.
7. **Install.** *Restart to update* installs and reopens Filewirl; it is
   refused while a task is running, and no new task can start once it is under
   way. *Install when I quit* (on by default after an automatic download) does
   the same at the next quit. Windows and Linux verify the signature again
   first. A helper waits for Studio to exit, then:
   - **macOS and AppImage:** copies the new app beside the old one, renames the
     old one to a hidden backup, renames the new one into place and removes the
     backup. Any failed step puts the original back. It never overwrites an
     existing backup.
   - **Windows:** copies the install folder, runs the installer silently
     (`/S /UPDATE`) over it and restores the copy if the installer fails. It
     does not run while anything else is running from that folder, because a
     silent install would end it.
   If an install does not finish, the previous version reopens (after
   *Restart to update*), says so, and does not retry by itself.

**Downgrade protection** applies at three points: the feed's version must be
newer than the running one (and equal to its release tag), `download_update`
re-checks that, and the signed trusted comment ties each archive to its exact
version. A stable build ignores pre-releases.

**Settings preservation.** Settings, history and the welcome flag live in the
webview profile and the app data directory, outside the app. Replacing the app
keeps them as long as the identifier is unchanged (checked on macOS, and fixed
by the build configuration elsewhere). Updating never edits those stores.

On macOS the swap also restarts the menu bar app if it is running, after any
conversion it is doing, and reopens Studio after Restart to update. On Windows
and Linux *Install when I quit* means quitting from the tray, since closing the
window leaves Filewirl running there.

## Preference

Settings → Updates has three choices, saved in the same local settings store
as the rest of Studio's preferences (`filewirl-update-mode`):

- **Off**: Filewirl never contacts GitHub unless *Check for updates* is
  pressed. A choice of Off made in an earlier version is kept.
- **Tell me** (default for new installs, offered on the welcome screen): at most one check a day, and a notice on Home when a version is
  out. Nothing is downloaded.
- **Download automatically**: also downloads and verifies the update and
  installs it at the next quit.

*What's new* shows the release notes from the release. About shows the same
status and actions.

## First launch

A skippable welcome (what Filewirl does, the privacy promise, where results
are saved, how to open files) appears once, with a "tell me when a new version
is out" box. It starts ticked unless checks were turned off before; unticking it
and choosing *Get started* turns them off, and *Skip* leaves the setting as it
was. No check is made until the welcome is closed. *Settings → Advanced →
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

## Key rotation and revocation

Studio trusts the keys in three files compiled into every build, all under
`apps/studio/src-tauri/updater/`:

| File | Meaning |
| --- | --- |
| `filewirl-update.pub` | The current key. |
| `filewirl-update-next.pub` | Successor slot. Holds an explanatory note today; a valid public key placed here is trusted too. |
| `revoked-keys.txt` | Keys refused by this build, one per line, written as the base64 key line (second line of a `.pub` file). `#` starts a comment. Empty today. |

An archive is accepted if its signature verifies under any trusted key that is
not revoked, and its signed comment names exactly this version and platform.
With no usable key the update fails closed. Existing installs keep working
without change: they have the current key and ignore the empty slot.

Planned rotation (the old key is still safe, for example the owner wants a new
passphrase or a new storage place):

1. Generate a new pair (`scripts/setup-update-key.sh`) and keep the new
   private key outside GitHub with the same care as the first.
2. Release N: put the new public key in `filewirl-update-next.pub`, sign the
   release with the **old** key. Installs that update to N now trust both.
3. Wait until nearly everyone is on N or later (the download counts on the
   releases page show it).
4. Release N+1: move the new key into `filewirl-update.pub`, add the old key's
   line to `revoked-keys.txt`, clear the successor slot, and sign with the
   **new** key. N installs accept it (they trust the new key); N+1 installs
   refuse anything the old key signs.
5. Set the `UPDATE_SIGNING_KEY` secret to the new key only after N+1 is
   published and verified.

Emergency revocation (the private key may have leaked): installs trust the
leaked key until they update, so a revocation can only reach them through an
update that is signed by a key the attacker does not hold. If a successor key
was already in the slot, publish a release signed with it that revokes the
old key. If it was not, there is no safe in-app path for installs that have
only the compromised key, because an attacker with the key and the ability to
publish a release can sign the same thing. Then: delete the affected
releases, publish a notice on the releases page and the website, and ask
people to reinstall from a fresh download that contains the new key. This is
why the successor slot should be filled one release early whenever a release
is cut from a machine or workflow that might be exposed.

Evidence: `updater::tests::rotation_accepts_both_keys_and_revocation_removes_one`
covers one key, two keys, revoking the old key, revoking every key (fails
closed) and a wrong-version signature under rotation. A real rotation has not
been performed; no production key has been rotated or revoked.

## Packaged upgrade tests

The *Desktop packages* workflow builds an old and a new package with the
`update-testing` Cargo feature, signs the new one with a key generated in the
job and thrown away, and runs `scripts/check-update-upgrade.py`: offline check,
tampered package, signature for another version, automatic download and install
at quit, restart to update, a blocked install, and (Linux) a deb that only
notifies.

The feature points a build at a loopback feed and that key, and drives the app
by itself. All three values are fixed at compile time, never read when the app
runs, and `build.rs` refuses the feature unless the version is
`X.Y.Z-updatetest.N`. Release builds do not enable it.

## Verified, and not yet verified

Verified by automated tests: version ordering and channels; feed parsing and
every rejection path; signature verification against test-only fixtures; the
feed generator's output is parsed by Studio's own parser; install-kind
detection; the swap script on throwaway apps; a restart never interrupting a
job; version tooling; the update UI in Chromium and WebKit with accessibility
checks; command registration and permissions; and, on Windows and Linux CI
runners, the packaged upgrades above.

Not verified: any update with the real signing key, which does not exist yet; a
download from GitHub; a signed, notarized macOS release installed over a
running app; Authenticode-signed installers and SmartScreen; an install by a
person on a real desktop; an installer that fails part-way through writing
files; a new version that installs but will not start (nothing rolls that
back); rpm-based distributions. The update check needs `curl`, which some Linux
desktops do not install by default. The release workflow still builds and signs
only macOS, so no Windows or Linux update can be offered until it also publishes
their packages and `latest.json` entries. Test signatures in
`apps/studio/src-tauri/tests/fixtures/update/` use throwaway keys whose private
halves were discarded; they say nothing about the real key.
