# Signing checklist

What the owner has to apply for, buy or configure. Facts were checked on
7 December 2026 against the linked pages; re-check before paying or applying.
**Unconfirmed** marks anything not established. Never commit a private key,
certificate, password or token.

## In-app update key

Done: the Ed25519 key pair exists, `apps/studio/src-tauri/updater/filewirl-update.pub` is committed, and `UPDATE_SIGNING_KEY` and `UPDATE_SIGNING_PASSWORD` are Actions secrets. Keep an offline backup of the key and password. A build without the public key can never update itself. `scripts/setup-update-key.sh` documents how a key is made; never regenerate it, because installed apps trust this one.

## Release sequence

1. Owner (done): generate the key and set the two secrets (above); commit the `.pub`.
2. Merge to main. Run **Desktop packages** on main with `profile=open` (Windows, Linux; creates draft `candidate-<sha>`).
3. Run **Release (draft)** on the same commit with `release=<version>` and `media_engine` ticked, plus `unnotarized` while there is no Developer ID (macOS DMG and update archive; creates draft `v<version>`).
4. Run **Release (add Windows and Linux)** with `release=<version>` and `candidate=candidate-<sha>`. It refuses mismatched commits, signs the Windows installer and Linux AppImage, writes one `latest.json` and one `SHA256SUMS.txt`, and uploads them to the draft.
Run the joining workflow from the commit that was built: if main has moved (bot commits update the website counters), dispatch it from a temporary branch at that commit. Write `docs/release-notes-<version>.md` first; it becomes the release notes and the update feed notes.
5. Install each platform from the draft, then publish it and run `scripts/make-downloads-json.py v<version>` for the website.

Without the key, steps 3 and 4 still work: no feed is written and the notes say updates are by hand.

## Where things stand

- Release 0.8.0 is a full public release with the same signing status: ad-hoc signed and not notarized on macOS, unsigned on Windows and Linux.
- Release 0.7.0 is a public pre-release with the same signing status as 0.6.0 (checked on the published DMG on 14 December 2026: `codesign` reports `Signature=adhoc`, `TeamIdentifier=not set`, and `spctl --assess` says `rejected`, which is what an unnotarized app does). Windows is an unsigned NSIS installer and Linux is unsigned.
- Release 0.6.0 was a public pre-release for macOS (universal DMG, ad-hoc signed, not notarized), Windows (unsigned NSIS installer) and Linux (unsigned AppImage, DEB, RPM).
- The update signing key exists; its public half is committed and the private key and password are Actions secrets. Feeds are signed with it and checked against the committed key before publishing.
- No Apple, SignPath or Linux GPG credentials exist yet.

## Budget decision (14 December 2026)

The owner has no budget for an Apple Developer Program membership, a Windows
certificate or any other paid signing service, so downloads stay
unsigned. On 23 December 2026 the owner chose to publish 0.8.0 as a full release
with that stated on the download page, in the notes and in the disk image. Nothing here may be bought, and nothing is allowed to
weaken or work around an operating system's protection. What is in place
instead, all free:

| What | Where | What it gives people | What it does not do |
| --- | --- | --- | --- |
| SHA-256 list (`SHA256SUMS.txt`) | every release | Detects a damaged or swapped download | Does not prove who made it |
| minisign signature on update archives, checked inside Studio against the key compiled into the app | releases, `latest.json` | Updates only install if they come from the project's key | Does not change Gatekeeper or SmartScreen |
| GitHub build-provenance attestation of every release file (`release-desktop.yml`, `actions/attest-build-provenance`) | from the next release | `gh attestation verify <file> -R RohitPulamarasetty/filewirl` proves this repository's workflow released those exact bytes at a given commit | Not a code signature; the macOS and Windows warnings stay |
| Key rotation and revocation path | `docs/updates.md` | A way to move to a new update key | Cannot rescue installs that only trust a leaked key |
| Honest download page, README and release notes (installers carry no Read me) | website, repository | Say plainly that the app is ad-hoc signed or unsigned and how the system will react | |

Free routes that are not available yet, and what is prepared:

* **Windows:** SignPath Foundation signs open-source projects for free when it
  accepts the application, which the owner sent on 22 December 2026. The draft
  `docs/code-signing-policy.md` and section 4 below are ready. Until it is
  accepted SmartScreen will warn, and Filewirl says so.
* **macOS:** there is no free way to get a Developer ID or notarization.
  A free Apple ID can sign apps only for the owner's own devices. The ad-hoc
  signature gives the bundle a consistent identity and nothing more. The
  installer script downloads with `curl`, which does not add the quarantine
  attribute, and macOS treats the result as it treats any command-line
  download; Filewirl does not remove, edit or bypass the quarantine attribute
  or any Gatekeeper setting anywhere (searched: no `xattr` use in the
  repository). Anyone who downloads the DMG with a browser sees Gatekeeper's
  prompt and has to choose Open Anyway, as the download page and the text on
  the disk image window explain.
* **Linux:** no signing is needed to run. A GPG signature per file is optional
  and needs a key the owner generates; the attestation and checksums cover
  verification in the meantime.

The notarization and Windows workflows in sections 2 and 4 stay in the
repository and run only when their secrets exist, so nothing else waits for
them.

### Decision for 0.8.0 (22 December 2026)

The owner chose to release 0.8.0 without Apple notarization and to apply to
SignPath Foundation for Windows. Until SignPath approves, the Windows installer
is unsigned too. Every download page, the disk image and the release notes say
so, and no installer changes a security setting.

## Order of work

| # | Action | Cost | Unlocks |
| --- | --- | --- | --- |
| 1 | Generate the update key and add two secrets | Free | Verifiable updates; `release.yml` can run |
| 2 | Decide on Apple Developer Program enrolment | USD 99 a year | Notarized macOS builds |
| 3 | Fix the release workflow gaps listed below | Free | A draft that is safe to publish |
| 4 | Publish a Windows build, then apply to SignPath Foundation | Free if accepted | Signed Windows installer |
| 5 | Choose a Linux GPG key and publishing format | Free | Signed Linux downloads |

## 1. Update signing (minisign)

How it works is in [updates](updates.md). It is independent of Apple and
Microsoft signing and does not remove their warnings.

Generate an **Ed25519** key pair, outside the repository:

```bash
brew install minisign
minisign -G -E -p apps/studio/src-tauri/updater/filewirl-update.pub -s ~/filewirl-update.key
```

Use `-E`. Homebrew now ships [minisign 2.0.0](https://formulae.brew.sh/formula/minisign),
whose default key type is SLH-DSA
([README](https://github.com/jedisct1/minisign#readme)). Studio's verifier and
`scripts/check-update-key.py` accept only Ed25519, so the plain `minisign -G`
shown in `updates.md` would produce a key they reject.

- [ ] Set a non-empty password (the workflow requires one).
- [ ] Commit the `.pub` file only.
- [ ] Secret `UPDATE_SIGNING_KEY`: the whole contents of the secret key file.
- [ ] Secret `UPDATE_SIGNING_PASSWORD`: its password.
- [ ] Keep an offline backup of the key and password.

**Unconfirmed:** that minisign 2.0.0 signing with an Ed25519 key produces the
pre-hashed signature `make-update-feed.py` expects. The first workflow run will
show it.

## 2. macOS: Developer ID and notarization

- Membership is [USD 99 a year](https://developer.apple.com/programs/enroll/),
  priced locally. Individuals need an Apple Account with two-factor
  authentication, to be of legal age, and to enrol under their legal name with
  a verifiable address.
- A [Developer ID certificate](https://developer.apple.com/developer-id/) is
  needed for distribution outside the App Store, and is created by the
  [Account Holder](https://developer.apple.com/help/account/certificates/create-developer-id-certificates).
  Apple's notary service then checks the signed build.
- **No fee waiver for an individual or student open-source developer.** The
  [waiver](https://developer.apple.com/help/account/membership/fee-waivers/) is
  only for legal entities that are nonprofits, accredited educational
  institutions or government bodies, and it excludes individuals and sole
  proprietors. Being open source does not qualify.
- The [GitHub Student Developer Pack offers](https://education.github.com/pack/offers)
  listed no Apple membership or code-signing certificate when checked. Its
  certificate offer is a website TLS certificate. **Unconfirmed:** whether a
  university can add a student to its own team for this project. A certificate
  would then name the university, so treat that as unsuitable unless it agrees
  in writing.

After enrolling, create a *Developer ID Application* certificate, export it
with its private key as a `.p12`, and create an app-specific password.

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE` | `base64 -i certificate.p12` output |
| `APPLE_CERTIFICATE_PASSWORD` | The `.p12` export password |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: <name> (<team id>)` |
| `APPLE_ID` | Apple Account email used for notarization |
| `APPLE_TEAM_ID` | Team ID from the membership page |
| `APPLE_APP_PASSWORD` | The app-specific password |

All six are needed together, and `release.yml` refuses a half-configured set.
With none set it builds test versions such as `0.8.0-rc.1`, and a final version
only when the owner ticks **unnotarized**. Either way the app is ad-hoc signed,
and the disk image and release notes say it is not notarized.

With the six secrets, the workflow uses `scripts/sign-macos.sh` to sign every
program inside out with the hardened runtime and a secure timestamp, notarize
and staple the app and the disk image, and check the result with `codesign`,
`stapler` and `spctl`. No program asks for an entitlement.
`scripts/package-macos.py --distribution` refuses an app that fails those
checks. Signing with a real Developer ID and notarization have **not run yet**:
there is no certificate. What has been tested is the hardened runtime with an
ad-hoc signature, and that the checks refuse such an app.

## 3. Release workflow

`release.yml` builds a universal app, signs its helpers inside out, packages a
DMG, and writes an update archive and feed only when the update key is
configured. It creates a draft. The open-formats media engine
is included only when its box is ticked, after the redistribution review in
[MEDIA-ENGINE.md](../assets/licenses/MEDIA-ENGINE.md). Windows and Linux
candidates come from the Desktop packages workflow with the `open` profile.

- [ ] Bundle identifiers still end in `.dev`. Choose final ones before the
  first signed release: the updater refuses an identifier change.

## 4. Windows

### With a certificate of your own

**Desktop packages** signs every program, the installer and the uninstaller
through `scripts/sign-windows.ps1` when it is started by hand and these secrets
exist. It then checks each signature, its timestamp, the publisher and the
version. A pull request build uses a throwaway certificate only to exercise the
same path; that build is never released.

| Secret | Value |
| --- | --- |
| `WINDOWS_CERTIFICATE` | The `.pfx` file, base64 encoded |
| `WINDOWS_CERTIFICATE_PASSWORD` | Its password |

Without them the installer is unsigned and must be described that way. A
signature names the publisher; it does not promise that SmartScreen stays quiet.

### SignPath Foundation

Free signing for open-source projects, at SignPath's discretion
([terms](https://signpath.org/terms.html), [apply](https://signpath.org/apply)).
The certificate names SignPath Foundation, not the maintainer.

Conditions and how Filewirl stands:

| Condition | Status |
| --- | --- |
| OSI licence, no commercial dual licensing, no proprietary code | Apache-2.0; bundled licences are in the repository |
| Actively maintained, with functionality described on the download page | Appears met |
| Already released in the form to be signed | Met: the Windows installer has been public since 0.6.0 |
| Maintainers own the repository and build scripts; builds are automated and verifiable | GitHub Actions builds the NSIS installer |
| Multi-factor authentication on GitHub and SignPath | Owner to confirm |
| Authors, Reviewers and Approvers roles named; every signing request approved by hand | To do |
| "Code signing policy" on the home and download pages, with the SignPath credit, roles and a privacy statement | To do |
| Uninstaller provided | The NSIS uninstall is smoke-tested in CI |
| Product name and version metadata consistent | Check: the product is named "Filewirl Studio" |

**Unconfirmed:** acceptance (SignPath also assesses project reputation), and
whether `filewirl-media.exe`, which this repository builds from unmodified
FFmpeg sources, may be signed or must ship unsigned inside the installer. Ask
in the application.

The owner applied on 22 December 2026. **There is no answer yet, so nothing is
signed.** The **Desktop packages** workflow already has the steps: started by
hand, with the settings below present, it uploads the unsigned installer, sends
it to SignPath through the pinned
[GitHub action](https://docs.signpath.io/trusted-build-systems/github), waits up
to 30 minutes for the owner's approval there, and refuses the result unless
Windows reports a valid, timestamped signature by SignPath Foundation. Without
the settings the steps are skipped. They have **not run yet**, because they
need a SignPath project.

They sign the installer. The programs inside it stay unsigned until a second
request before packaging is added, which depends on what SignPath allows for
`filewirl-media.exe`.

| Name | Kind |
| --- | --- |
| `SIGNPATH_API_TOKEN` | Secret |
| `SIGNPATH_ORGANIZATION_ID` | Variable |
| `SIGNPATH_PROJECT_SLUG` | Variable |
| `SIGNPATH_SIGNING_POLICY_SLUG` | Variable |

Paid fallback:
[Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)
offers public certificates to individuals only in the United States and Canada
(organizations in more countries). Price not checked here.

## 5. Linux

There is no single signing authority; users trust a key you publish. Nothing in
the workflows signs Linux packages today.

- **AppImage:** a GPG signature can be
  [embedded](https://docs.appimage.org/packaging-guide/optional/signatures.html),
  but it is not checked at launch; users need a separate validator.
  [Tauri](https://tauri.app/distribute/sign/linux/) reads `SIGN=1`, `SIGN_KEY`,
  `APPIMAGETOOL_SIGN_PASSPHRASE` and `APPIMAGETOOL_FORCE_SIGN=1`.
- **deb:** `apt` verifies a signed repository `Release` file, not individual
  [downloaded packages](https://wiki.debian.org/SecureApt). A direct download
  needs a published checksum file with a detached signature.
- **rpm:** [`rpmsign --addsign`](https://rpm.org/docs/4.20.x/man/rpmsign.8)
  signs the package; users import the public key before verifying.

Checklist:

- [ ] Create a dedicated release GPG key offline; publish its fingerprint in
  the README and on the download page.
- [ ] Sign `SHA256SUMS.txt`, and sign the rpm and AppImage.
- [ ] Proposed secrets (no workflow reads them yet): `LINUX_GPG_PRIVATE_KEY`,
  `LINUX_GPG_PASSPHRASE`.
- [ ] For the in-app update feed, Linux and Windows packages also need minisign
  signatures with the trusted comment described in [updates](updates.md);
  only the macOS packaging script writes them today.
