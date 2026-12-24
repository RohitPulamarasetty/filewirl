# Releasing

For maintainers. Nothing is published automatically: the workflows build drafts, and a person publishes them.

## Steps

1. Set the version with `python3 scripts/version.py set X.Y.Z`. Update `CHANGELOG.md` and write `docs/release-notes-X.Y.Z.md`.
2. Put wording that only becomes true on release day in `scripts/release_text/vX_Y_Z.py`, and list new tools in `website/upcoming-tools.json`. `python3 scripts/simulate-release.py` rehearses the publication on a copy.
3. Merge to `main` and wait for the checks. Once the packages have opened and saved HEIC, add the version and those systems to `website/release-capabilities.json`. The website sync in step 8 stops without that entry.
4. On that commit, run **Desktop packages** with the `open` profile. It creates the draft `candidate-<sha>` with the Windows and Linux packages.
5. On the same commit, run **Release (draft)** with the version and `media_engine` ticked. Tick `unnotarized` while there is no Apple certificate. It creates the draft `vX.Y.Z` with the DMG.
6. Run **Release (add Windows and Linux)** with the version and the candidate tag. It signs the update packages, writes `latest.json` and `SHA256SUMS.txt`, and attests the files.
7. Install from the draft on each system you can, then publish it.
8. **Website release sync** then updates the download page, the install commands and the documents. Check the site and the published downloads.
9. Delete the `candidate-` draft.

If `main` has moved since the build, run step 6 from a temporary branch at the built commit.

## Secrets

| Secret | Used for |
| --- | --- |
| `UPDATE_SIGNING_KEY`, `UPDATE_SIGNING_PASSWORD` | Signing in-app updates. Without them no feed is written |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | Developer ID signing and notarization. All six or none |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Signing Windows programs with your own certificate |
| `SIGNPATH_API_TOKEN` | Signing through SignPath, with the variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_SIGNING_POLICY_SLUG` |

`UPDATE_SIGNING_KEY` must never be replaced on its own, because installed apps only trust the matching public key. See [changing the key](updates.md#signing-keys).

## Signing status

| | Now | Planned |
| --- | --- | --- |
| macOS | Ad-hoc signed, not notarized | Developer ID, when there is a paid account |
| Windows | Unsigned | SignPath Foundation. The application is in; see the [policy](code-signing-policy.md) |
| Linux | Unsigned packages | |
| All | SHA-256 list, GitHub build attestation, minisign signature on update packages | |

The signing steps for Apple certificates and SignPath are in the workflows but have never run with real credentials.

The release notes take their signing sentence from the files that were built, so they can't claim more than is true. Never publish instructions that turn off Gatekeeper, SmartScreen or quarantine.
