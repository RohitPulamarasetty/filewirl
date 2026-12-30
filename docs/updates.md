# Updates

Studio can tell you about new versions and install them. This page describes what it sends, how it checks a download, and how the signing key is managed.

## What is sent

One anonymous HTTPS request to GitHub's releases API, at most once a day. It contains no identifier and nothing about your files. Settings › Updates has three choices:

- **Off**: nothing is sent unless you press Check for updates.
- **Tell me**: a daily check and a notice. This is the default, and the welcome screen lets you turn it off before the first check.
- **Download automatically**: also downloads the update and installs it when you quit.

## Where updates install themselves

macOS, the Windows installer and the AppImage. A DEB or RPM belongs to your package manager, so Studio only tells you about the new version.

## How an update is checked

1. Studio lists the published releases. A stable version follows stable releases; a pre-release follows both. Anything that isn't newer is ignored, so Studio never moves you to an older version by itself.
2. It reads `latest.json` from that release. If it is missing or invalid, you get a link to the download page instead.
3. It downloads the package over HTTPS from this repository's releases. Other addresses are refused.
4. The size has to match, and the minisign signature has to verify against the key built into the app. The signed comment names the version and platform, so a package can't be swapped for an older one or one for another system.
5. On macOS the app inside must have the right version and bundle identifier and pass `codesign --verify`.

Installing waits for running jobs. The old version is kept until the new one is in place, and it is restored if a step fails. Settings and history live outside the app and aren't touched.

Studio uses `curl` for this. Linux desktops without it can't check for updates.

## Why not the Tauri updater or Sparkle

On macOS Studio sits inside the menu bar app, and the outer app is what has to be replaced. The Tauri plugin replaces the app it runs in, and Sparkle only covers macOS. The feed and signature formats match the Tauri plugin's, so switching later is possible.

## Signing keys

Studio trusts the keys in `apps/studio/src-tauri/updater/`:

| File | Purpose |
| --- | --- |
| `filewirl-update.pub` | The current key |
| `filewirl-update-next.pub` | The next key, when a change is planned |
| `revoked-keys.txt` | Keys this version refuses |

To change the key:

1. Create a new pair with `scripts/setup-update-key.sh`. Keep the private half offline.
2. Publish a release, signed with the old key, that has the new public key in `filewirl-update-next.pub`.
3. Give people time to install it.
4. Move the new key to `filewirl-update.pub`, add the old one to `revoked-keys.txt`, and sign with the new key from then on.

If a private key leaks and no next key has been shipped, installed copies can't be moved safely. The affected releases have to be withdrawn, and people have to install again from a fresh download.

## Testing

`scripts/check-update-upgrade.py` upgrades one packaged build to another on the Windows and Linux CI runners. It covers damaged packages, wrong versions and blocked installs. It uses the `update-testing` feature, which points a build at a local feed with a throwaway key. `build.rs` refuses that feature for any version that isn't marked `-updatetest.N`.
