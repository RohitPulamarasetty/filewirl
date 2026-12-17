# Security, privacy and licensing audit

Audit of Filewirl 0.7.0 (commit `2c55e17` on `main`, with the fixes listed
below), 13 December 2026. It is a technical review by the project's own
tooling and a code read. It is not a penetration test, not a third-party
audit and not legal advice. No lawyer has reviewed anything here.

Status values: **fixed** (changed in this audit, with a test or a check),
**accepted** (understood, left as it is, reason given), **open** (needs an
owner decision or work outside this repository), **verified** (looked for a
problem and did not find one).

Severity is the author's judgement of impact on a person using Filewirl on
their own computer: High (code execution or data loss by a hostile file or
server), Medium, Low, Info.

## What was and was not tested

Tested: dependency advisories and licence policy for both Rust workspaces and
both npm trees, workflow files, a secret scan of every tracked file and every
commit on every ref, and a read of the update, install, IPC, archive,
output-writing and media-engine code, the website headers (repository and the
live site) and the installer script.

Not tested: runtime behaviour under packet capture, an external penetration
test, fuzzing of the decoders, Windows and Linux updater paths on real
machines (they are covered only by the project's own CI), the code-signing
and notarization pipeline (it needs the owner's secrets), the live GitHub
repository settings (branch protection, secret scanning, Actions policy), and
anything inside the operating systems' own components (WebKit, WebView2,
Apple's media converter).

## Summary

| ID | Area | Severity | Finding | Status |
| --- | --- | --- | --- | --- |
| S-01 | Supply chain | Medium | Nothing in CI checked advisories, yanked crates or licences | fixed |
| S-02 | Supply chain | Low | `owned_ttf_parser` 0.25.1 was yanked | fixed |
| S-03 | Supply chain | Info | Nine `heapless` 0.8.0 soundness advisories, via `flacenc` | accepted |
| S-04 | Supply chain | Low | Unmaintained crates (`paste`, `ttf-parser`, `rustybuzz`, `unsafe-libyaml`, and some inside Tauri) | accepted |
| S-05 | CI | Low | Checkouts kept the job token on disk | fixed |
| S-06 | CI | Low | Nothing stopped a new unpinned action or a `${{ }}` injection | fixed |
| S-07 | CI | Low | Release packaging installs `pillow` unpinned, and tools from brew, apt and choco unpinned | accepted |
| S-08 | Install script | Low | Redirects were not limited to HTTPS | fixed |
| S-09 | Updater | Low | The folder holding downloads and the install helper used the default mode | fixed |
| S-10 | Updater | Low | On Linux `curl` was found through `PATH` | fixed |
| S-11 | Updater | Info | One signing key, no revocation or rotation path | fixed (keyring; procedure in docs/updates.md) |
| S-12 | Updater | Info | The update feed is unsigned; its only trusted part is each archive's signature | accepted |
| S-13 | Archives | Medium | A hostile archive can expand to 64 GiB before it is refused | fixed (free-space check) |
| S-14 | Parsers | Low | YAML parsing uses an unmaintained C-derived library in the worker | accepted |
| S-15 | Website | Low | CSP allows inline styles | accepted |
| S-16 | Secrets | Info | No credential found in the tree or in history | verified |
| S-17 | Offline claim | Info | No network code in the engine or CLI; Studio's only network use is the update check | verified |
| L-01 | Licensing | Info | Documented position, and what needs a lawyer | open |

Everything else the brief asked about was checked and held; the evidence is in
the sections that follow.

## Fixes made in this audit

### S-01 Advisories and licence policy now gate CI

New `.github/workflows/security.yml` runs on dependency, policy and workflow
changes, on every push to `main`, and weekly (advisories appear without any
change here). It runs:

* `cargo audit --deny warnings` for both lockfiles, using `.cargo/audit.toml`
  and `apps/studio/src-tauri/.cargo/audit.toml`. Each ignored advisory has a
  reason and is described in S-03 and S-04, so a new advisory, yanked crate or
  unmaintained notice fails the run.
* `cargo deny check` for both lockfiles, using `deny.toml` and
  `apps/studio/src-tauri/deny.toml`: licence allow list (the same list as
  `scripts/make-sbom.py`), registry-only sources, and a ban on HTTP and TLS
  client crates (`reqwest`, `hyper`, `ureq`, `isahc`, `curl`, `attohttpc`,
  `openssl`, `native-tls`, `rustls`, `h2`). That ban is what keeps the
  offline claim true as dependencies change (S-17).
* `npm audit --package-lock-only` for `apps/studio` and `website` (reads the
  lockfile; installs and runs nothing).
* `scripts/check-security-config.py` and its tests (S-05, S-06).

Studio's policy lists the four desktop targets Filewirl ships. Tauri also
pulls `reqwest` and `hyper` for Android and iOS; those targets are not built.

Evidence:

```
cargo audit --deny warnings                                   # engine and CLI: exit 0
(cd apps/studio/src-tauri && cargo audit --deny warnings)     # Studio: exit 0
cargo deny check                                              # advisories ok, bans ok, licenses ok, sources ok
(cd apps/studio/src-tauri && cargo deny check)                # same
(cd apps/studio && npm audit)                                 # found 0 vulnerabilities
(cd website && npm audit)                                     # found 0 vulnerabilities
```

Before this change `cargo audit` reported 14 warnings for the engine and 18
for Studio, and `cargo deny` reported a yanked crate (S-02).

### S-02 Yanked `owned_ttf_parser`

`ab_glyph` 0.2.32 locked `owned_ttf_parser` 0.25.1, which was yanked. The
patched 0.25.3 does not build with 0.2.32 (a field became private), so
`ab_glyph` moved to 0.2.33, which does. Both lockfiles, the SBOM
(`scripts/make-sbom.py`) and the Rust notices were regenerated. `ab_glyph`
draws the watermark text; the core and Studio test suites cover it.

### S-05 Checkouts no longer keep the token

Fifteen `actions/checkout` steps now set `persist-credentials: false`. The two
workflows that commit and push (`website-release-sync.yml`,
`website-stats.yml`) keep it on purpose. Nothing else in the repository's
workflows uses `git` with the token.

### S-06 Workflow rules are now enforced

`scripts/check-security-config.py` fails when a workflow:

* uses an action that is not pinned to a full commit SHA (all 27 uses
  already are);
* has no top-level `permissions:` (all do; `contents: write` appears only in the
  workflows that publish drafts or commit);
* uses `pull_request_target` or `workflow_run` (none do);
* expands `${{ }}` inside a `run:` step with anything other than `matrix.*`,
  `runner.*`, `env.*`, `steps.*.outputs.*` or fixed values. Every
  `workflow_dispatch` input (`release`, `candidate`, `tag`) already reaches the
  shell through `env:`, and the check keeps it that way;
* has a checkout that keeps the token (S-05).

The same script scans every tracked file for private key blocks, cloud and Git
host tokens and minisign secret keys, and `--history` scans every commit on
every ref. Tests are in `scripts/test-release-scripts.py`
(`SecurityConfigTests`).

### S-08 `install.sh` redirects

`curl` was given `--proto '=https'` but not `--proto-redir`, so a redirect
could leave HTTPS. The download is checked against a SHA-256 written in the
script, so this was not exploitable on its own; it is now
`--proto-redir '=https'` as well. The script's own digest, which the download
page, the README and `docs/installation.md` check before running it, was
regenerated with `scripts/make-downloads-json.py --sync`.

Reviewed and unchanged: checksum comparison happens before any use of the
file and uses `sha256sum` or `shasum -a 256`; the work folder is `mktemp -d`
(mode 0700) and removed on exit, including on Ctrl+C; every expansion is
quoted; `set -eu`; the main body runs only after the whole script has
arrived; architecture is checked on Linux (x86-64 only, a clear refusal
otherwise); macOS installs the universal image; the old app is moved aside and
put back if the new one cannot be placed. The live `https://filewirl.vercel.app/install.sh`
hashes to the value published in `website/downloads.json` and the README.
Residual: the file is hashed and then used from a folder only the same user
can write, so a process running as that user could still swap it in between.
That user can already run anything the installer could.

### S-09 Update folder permissions

Downloaded updates, the staged record and the install helper script
(`swap.sh` or `install.ps1`, run after Studio quits) live in
`<app data>/updates`. It was created with the default mode. On Unix it is now
created and corrected to 0700 each time an update is staged. Test:
`updater::tests::the_update_folder_is_private_to_this_account`.

### S-10 `curl` location on Linux

macOS (`/usr/bin/curl`) and Windows (`System32\curl.exe`) already named the
program. Linux now prefers `/usr/bin/curl` or `/bin/curl` and falls back to
the search path only where neither exists.

## Accepted and open findings

### S-03 `heapless` 0.8.0 (nine advisories)

RUSTSEC-2026-0574 to 0582 are soundness problems in `heapless` collection
types (`Deque`, `IndexMap`, `Spsc`, `SortedLinkedList`, a Treiber stack,
`FindMutView`). The only user is `flacenc` 0.5.1, the latest release, which
uses `heapless::Vec` and nothing else
(`grep -rn heapless ~/.cargo/registry/src/*/flacenc-0.5.1/src`). The affected
types are not compiled into any code path Filewirl reaches. Revisit when
`flacenc` moves to `heapless` 0.9.4 or later. Accepted, listed in both
`audit.toml` files.

### S-04 Unmaintained crates

`paste` (build-time macro of `rav1d` and `rav1e`), `ttf-parser` and
`rustybuzz` (shape watermark text; the fonts are bundled, not user supplied),
`unsafe-libyaml` (S-14), and, only in Studio, `chrono`, `zvariant`,
`zvariant_derive`, `zbus_names` (inside Tauri and its Linux dialog stack).
None has a known vulnerability, and none has a patched release to move to. They
are listed with reasons in the `audit.toml` files and will keep failing CI if
a real advisory is filed against them. Accepted.

### S-07 Unpinned installs during release packaging

Cargo and npm dependencies are locked and pinned with `=`; tool installs are
pinned (`tauri-cli@2.13.0`, `tauri-driver 2.0.6`, `rsign2 0.6.7`,
`dmgbuild==2.0.0`, `playwright==1.55.0`). Not pinned: `pillow` in
`release.yml` (`pip install ... dmgbuild==2.0.0 pillow || true`, used only to
lay out the disk-image window), and packages from Homebrew, apt and Chocolatey
(`nasm`, `minisign`, `pkg-config`, `yasm`, the WebKit and GTK development
packages). Those come from the runner's package managers over TLS, with the
managers' own signatures. A compromise there could affect the artifacts built
in that job. Mitigations that exist: Windows, Linux and macOS installers are
built from locked sources; the update archives are signed outside the build
steps; and published SHA-256 values come from GitHub's own record of the
uploaded assets. Pinning `pillow` with a hash would need a requirements file;
left to the owner. Accepted.

### S-11 One update key, no revocation or rotation (fixed)

Fixed 14 December 2026: Studio now reads a keyring (current key, successor slot, revocation list) and the procedure is in `docs/updates.md`, "Key rotation and revocation". The text below is the finding as first written.

`apps/studio/src-tauri/updater/filewirl-update.pub` is compiled into every
build. If the private key (the `UPDATE_SIGNING_KEY` secret) leaks, an attacker
who can also publish a GitHub release could ship updates that installed
builds accept, and there is no way to tell installed copies to distrust the
key or to move to a new one except by shipping a manual download that
contains the new public key. Needs an owner decision: write down a rotation
procedure (generate a new pair, ship one release signed with the old key that
contains both public keys, then switch) and keep the private key's passphrase
and backup outside GitHub. Studio could later accept two keys. Not changed
here because the key format is shared with the release workflows and cannot be
tested without the owner's secrets.

### S-12 Update trust model (verified, with one stated limit)

What protects a user, read from `updates.rs`, `updater.rs` and the workflows:

* The check is one anonymous HTTPS request to the GitHub Releases API
  (`curl`, `--proto =https --proto-redir =https`, 20 s, 5 MB cap) and only when
  asked for or after the user turns on automatic checks.
* A release is considered only if it is not a draft and its tag is a safe
  string (`[A-Za-z0-9._-]`, at most 64 characters). A stable build never
  follows a pre-release; a pre-release build follows both. The feed's
  `version` must equal the tag, be strictly newer than the running version
  (equal or older is refused: `NotNewer`), and a pre-release feed is refused
  for a stable build (`Channel`).
* The feed asset URL and every platform URL must be `https://github.com/` plus
  this repository's `/releases/download/` path, at most 300 ASCII characters,
  with no query, fragment, backslash, percent sign, `@`, space or `..`.
* The archive must verify against the minisign public key compiled into the
  build (`minisign-verify`, streamed over the whole file), and the signed
  trusted comment must read exactly
  `filewirl-update version=<v> platform=<p>`. That binds each archive to one
  version and one platform, so a validly signed old archive cannot be replayed
  as a new version and a Windows build cannot be served to a Mac. Tests cover
  a wrong key, a replayed older signature and a signature for another version
  (`updater::tests`, fixtures in `apps/studio/src-tauri/tests/fixtures/update`).
* Downloads are limited to 600 MB, stalls are given up after 60 s, and the
  size announced in the feed must match. macOS archives are unpacked into a
  fresh private folder, must contain exactly one `.app` with the announced
  version and the running app's bundle identifier, and must pass
  `codesign --verify --deep --strict`. Windows and Linux installers are
  re-verified against the signature immediately before they run. Installing
  waits for Studio to exit, never runs during a job, keeps the old app until
  the new one is in place, and restores it on failure.
* The `update-testing` feature (local feed over HTTP, throwaway key) is
  refused by `build.rs` unless the version contains `-updatetest.`, and CI
  fails if any release build enables it (`desktop-packages.yml`,
  `scripts/test-release-scripts.py::UpdateTestingStaysOutOfReleases`).

Stated limits (accepted): the feed (`latest.json`) is not itself signed, so
whoever can edit a release's assets can withhold or delay an update, or point
at another asset of the same release; they cannot make Studio install
anything the key did not sign for that version and platform. GitHub's asset
URLs redirect to its CDN, so redirect targets are not pinned to a host; the
signature covers the bytes. On macOS the unpacked bundle is verified when
staged and not again at swap time; the staging folder is now 0700 (S-09).
Windows code signing and macOS notarization are separate from update
signatures and depend on the owner's certificates (see `docs/signing.md`).

### S-13 Archive expansion limit (fixed, Medium)

Extraction (`crates/core/src/files/archive.rs`) is careful about paths: names
are normalised by `safe_path`, absolute paths, `..`, drive letters and
Windows reserved names are renamed or skipped, symlink and device entries are
skipped, a parent that turned into a symlink is refused, files are created
with `create_new` (nothing is overwritten; clashes get ` (2)`), the result is
staged and committed with a no-clobber rename, and tests cover zip-slip and
link entries (`unsafe_names_never_escape`, the `add_symlink("link",
"/etc/passwd")` test). Resource limits: 1,000,000 entries, 64 GiB of expanded
output in total, a compression-ratio check of 1000:1 for any single zip entry
larger than 1 GiB, 2 GiB for anything held in memory, and cancellation is
checked between 256 KiB blocks.

The gap: a hostile archive of zeros can write up to 64 GiB into the output
folder's volume before it is refused, and there is no free-space check. On a
small disk that can fill it. It is not memory exhaustion and it stops when the
user cancels, and the staging folder is removed on failure, but the disk can
fill first. A cumulative ratio rule would reject legitimate sparse images
(a mostly empty disk image compresses far beyond 1000:1 with xz), so it was
not added.

Fix (14 December 2026): extraction now measures the free space of the output
volume (`statvfs` on macOS and Linux, `GetDiskFreeSpaceExW` on Windows, in
`resources::free_space`) before writing and again after every 64 MiB written,
and stops with a plain message when less than 512 MiB would be left. The staging
folder is removed as for any failure. Evidence: unit tests, and a run on a real
700 MiB APFS disk image on macOS where a 400 MB-of-zeros ZIP (388 KB packed) was
refused after about 190 MB with free space back at 697 MiB afterwards, while a
50 MB archive on the same volume extracted normally. Windows and Linux use the
same code path; only the system call differs, and it has been compiled but not
run on those systems by hand (CI runs the unit tests there).

### S-14 YAML parsing

The convert tool parses user YAML with `serde_yaml_ng`, which uses the
unmaintained, C-derived `unsafe-libyaml`. A malformed file could in principle
reach a memory-safety bug there. The parse runs in the worker process
(`filewirl worker`), which is started with a cleared environment and its own
temporary folder, but it is not sandboxed by the operating system. Accepted;
a safe-Rust YAML parser would be the fix and would change output behaviour.

### S-15 Website CSP

The site and Studio use `style-src 'self' 'unsafe-inline'`. Scripts are
`'self'` only (plus `www.googletagmanager.com`, loaded only after consent),
`object-src 'none'`, `base-uri` and `form-action` are locked, and
`frame-ancestors 'none'`. Inline styles can only change appearance. Accepted.

**chrono (17 December 2026, RUSTSEC-2026-0543, unmaintained).** Comes from `rxing` 0.9.4, used by the barcode
tools, and from Tauri. It is an informational notice with no patched release, not a vulnerability. `rxing`
uses it for result timestamps and for calendar values in decoded text. Accepted and listed in both
`audit.toml` files; revisit when `rxing` or Tauri drops it.

## Checked and held (verified)

### Tauri capabilities, CSP and IPC

* `capabilities/studio.json` applies to the `studio` window only and lists the
  application's own commands plus `core:window:allow-is-focused`,
  `allow-set-theme` and `core:webview:allow-set-webview-zoom`.
  `capabilities/wirl.json` applies to the `wirl` window and allows six
  commands. No shell, filesystem, HTTP, opener or dialog plugin permission is
  granted to the web content (`tauri-plugin-fs` is linked only as a
  dependency of the dialog plugin). Every command is declared in `build.rs`,
  so an undeclared one is refused.
* Content security policy: `default-src 'none'; script-src 'self';
  img-src 'self' data: filewirl-media:; connect-src ipc:` and no frames, base
  URI or form targets. The page cannot make a network request.
* The interface never sends a path. Commands take opaque ids that Studio
  created when the person chose files in the native dialog, dropped them, or
  launched Filewirl with them. Output folders are chosen the same way. The
  `filewirl-media:` preview scheme answers only the `studio` webview, only for
  ids of files already chosen, only for a fixed list of media types, with
  range and size limits (4 MiB per range, 64 MiB without one).
* "Open" and "reveal" take a result id. Web addresses opened from the app are
  fixed strings or `release:<safe tag>`; the page cannot ask for another
  address (`only_filewirl_pages_open`).
* Process spawning uses `Command` with separate arguments, never a shell,
  except the update helper (`/bin/sh swap.sh`, a fixed script that receives
  paths as positional arguments). Programs are fixed system paths or the
  worker and media engine next to the executable. The release media engine
  cannot be overridden from the environment (`FILEWIRL_MEDIA_ENGINE` exists in
  debug builds only). The worker runs with `env_clear()` and its own `TMPDIR`.
* Command-line input (`--wirl`, `--open`, bare paths, forwarded by the
  single-instance plugin) is parsed by `handoff::parse`; `--` ends options so
  a file named `--x` is a path; Linux and Windows menu entries pass
  `-- %F` / `-- "%1"`. The Linux user entries quote the program path
  (`shell_quote`, `exec_quote`) and refuse control characters.
* Jobs reach the worker as JSON over its standard input, capped at 4 MiB
  (`MAX_WORKER_REQUEST`), not as command-line arguments.

### Writing files

Outputs are staged with `tempfile` (mode 0600, created exclusively next to the
destination), validated, and committed with `persist_noclobber` or an
exclusive directory rename, retrying ` -1`, ` -2`... for up to 10,000 names.
An existing file, directory or symlink is never replaced, and original files
are never opened for writing. Inputs are canonicalised before use. History,
settings and notification preferences are written through temporary files
(history through `NamedTempFile`, mode 0600) in the app data folder, and
history holds only names, sizes and paths on the computer.

### Media engine

`filewirl-media` is an FFmpeg build configured with `--disable-everything
--disable-network`, protocols `file` and `pipe` only
(`scripts/build-media-engine.sh`, checked by `scripts/check-media-engine.py`).
The calls read in this audit pass `-protocol_whitelist file` (or `file,pipe`),
`-nostdin` and the path as the single argument of `-i` with a `file:` prefix,
so a playlist or `concat` file inside an untrusted input cannot open a URL,
and a file name beginning with `-` is not read as an option. The AVIF decoder
runs in a child process.

### Limits on hostile files

Images: 1 GiB input, 150 megapixels, 30,000 pixels an edge, 2 GiB decode;
animated GIF 40 megapixels. SVG: 32 MiB, 20,000 nodes, depth 32, 100,000
expanded nodes, 100 megapixels. PDF: 1 GiB each, 4 GiB total, 50,000 pages,
1,000 inputs, nesting depth 256. Office and similar zip parts: 256 MiB each.
The number of files processed at once is derived from the computer's memory
(`resources.rs`). Not fuzzed in this audit; the repository has a
`libfuzzer-sys` dependency, but no fuzzing run was done.

### Website privacy and headers

Live headers at `https://filewirl.vercel.app/` match `website/vercel.json`:
CSP, HSTS (two years, `includeSubDomains`), `X-Content-Type-Options`,
`X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`,
`Permissions-Policy`, `Cross-Origin-Opener-Policy: same-origin`.
(`access-control-allow-origin: *` is Vercel's default for static files and
the site has no private data.) Analytics (`website/analytics.js`) is off
unless the build sets a measurement ID; nothing is loaded from Google and
nothing is stored before the visitor accepts; Do Not Track and Global Privacy
Control count as no; only `page_view`, `download_click {os}` and
`install_command_copy {os}` are sent; ad personalisation and Google signals
are disabled. The site cannot see file names or paths because it has no code
that touches files, and the desktop app has no analytics code at all (S-17).
Not verifiable from the repository: whether the production build currently
has a measurement ID set.

### Secrets

No credential found. Methods: `scripts/check-security-config.py --history`
(patterns for private key blocks, AWS, GitHub, Slack, Google, npm and
minisign secret keys, over every added line on every ref, 580 commits),
a file-name search of history for key, certificate and `.env` files (only
`website/.env.example`, which holds no values), and a read of how workflows
use secrets (only `env:` on the step that needs them; the update key and the
Apple certificate are written with `umask 077` and removed in an
`if: always()` step). The two minisign signatures in test fixtures say their
private halves were discarded. This is a pattern scan, not a guarantee; a
secret in an unusual format would not match. Also check the repository's
GitHub secret-scanning and push-protection settings, which are outside the
code (open for the owner).

### Offline claim

By code inspection:

* `Cargo.lock` of the engine and CLI contains no HTTP or TLS client, socket
  or async runtime crate; `cargo deny` bans them (S-01).
* Studio's desktop dependency graph contains none either
  (`cargo tree --target {aarch64-apple-darwin,x86_64-pc-windows-msvc,
  x86_64-unknown-linux-gnu} -e normal -i reqwest` prints nothing). `tokio` is
  present as Tauri's runtime.
* The only network code is `src/updates.rs` and `src/updater.rs` (system
  `curl`, the GitHub API and this repository's release assets) and opening
  fixed pages in the user's browser. The macOS Swift host has no networking
  API calls; its URL scheme accepts only `filewirl://settings`.
* The webview's CSP forbids network requests; the media engine has network
  support compiled out.

Not verified: a packet capture of a running app, and the behaviour of the
operating system's own components. Documentation should keep saying "files
are never uploaded and processing needs no network"; "never contacts the
internet" would be wrong, because the update check exists.

## Licensing

Findings from reading `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`,
`assets/licenses/`, `docs/licensing.md`, `docs/media-redistribution-review.md`
and the three collection scripts. This is what is documented and checked by
tools; it is not a compliance claim.

What is in place and machine-checked:

* `LICENSE` is the Apache License 2.0; `NOTICE` names the copyright holder and
  excludes the Filewirl logo (`assets/BRANDING.md`).
* `scripts/make-sbom.py --check` (CI: `licences.yml`) writes a CycloneDX 1.5
  SBOM of 779 components from both Cargo resolutions and the npm lockfile and
  fails if a licence is outside an allow list (permissive licences and
  MPL-2.0; GPL, AGPL, LGPL and unknown terms fail until someone looks).
  `cargo deny` now applies the same list. `r-efi` (two versions) lists an LGPL option
  but is triple licensed (MIT or Apache-2.0 or LGPL) and are used
  under MIT.
* `scripts/collect-notices.py` and `collect-web-notices.py` gather licence,
  copyright and NOTICE texts for the exact resolutions; their `--check` modes
  fail when the committed notices are stale. The notices were regenerated for
  the `ab_glyph` change (S-02).
* MPL-2.0 components (`symphonia`, `avif-parse`) are unmodified and their
  source locations are in the notices.
* The media engine (FFmpeg 8.1.4 and LAME 3.100 under LGPL, Opus and libvpx
  under BSD) is a separate executable that can be replaced, built from pinned
  sources with GPL and non-free parts refused at configure time, and the
  release carries the licence texts, the configure line and the source
  tarballs (`docs/media-redistribution-review.md`).

Needs a lawyer or a person with authority (open, L-01); none of this is
decided by the repository:

1. **Patents.** Decoding and encoding VP8/VP9, MP3 and Opus in a free tool:
   the review lists the grants and the residual VP9 pool risk and says it
   cannot settle them. H.264, HEVC and AAC are deliberately absent from the
   open profile.
2. **LGPL replaceability on signed installers.** The engine is a separate,
   replaceable file, but on macOS and Windows a replaced file can invalidate
   the code signature or notarization of the bundle that contains it. Whether
   that satisfies the LGPL's relinking intent for the way Filewirl ships
   needs a legal view.
3. **Source offer duration.** The review asks for source to stay available at
   least three years; confirm the release process uploads
   `media-engine-sources.tar.gz` for every release that ships the engine.
4. **Fonts.** Checked technically on 14 December 2026 (see `docs/licensing.md`,
   "Font naming check"): the upstream font declares the Reserved Font Name
   "Mona"; no family, full, PostScript or instance name in the modified font
   uses it, and it survives only in the copyright and licence text. Only a
   trademark or upstream-agreement question remains, with no action needed
   unless a claim arrives.
5. **Trademark and name.** `NOTICE` and `BRANDING.md` reserve the logo. Whether
   "Filewirl" collides with an existing mark was not examined.
6. **Local rules.** Rules on cryptographic or codec distribution in the
   countries where people download Filewirl (GitHub releases are worldwide)
   were not examined.
7. **Apple and Microsoft terms.** Use of Apple's system converter on macOS and
   the system web views is covered by their licences, not by this repository.

## How to repeat this audit

```
# advisories and policy (installs: cargo install --locked cargo-audit cargo-deny)
cargo audit --deny warnings
cargo deny check
(cd apps/studio/src-tauri && cargo audit --deny warnings && cargo deny check)
npm audit --package-lock-only --prefix apps/studio
npm audit --package-lock-only --prefix website

# workflows and secrets, including every commit
python3 scripts/check-security-config.py --history

# notices and SBOM
python3 scripts/make-sbom.py --check
python3 scripts/collect-notices.py --check
python3 scripts/collect-notices.py --check --manifest-path apps/studio/src-tauri/Cargo.toml --output assets/licenses/STUDIO-RUST-NOTICES.txt
python3 scripts/collect-web-notices.py --check

# the offline claim in the desktop dependency graph (prints nothing)
(cd apps/studio/src-tauri && cargo tree --target aarch64-apple-darwin -e normal -i reqwest)

# the published installer script still matches its published digest
curl -fsS https://filewirl.vercel.app/install.sh | shasum -a 256
```

## GitHub repository settings (14 December 2026)

Read and changed through the GitHub API with the owner's account, within a
public repository's free features. Before: secret scanning and push protection
on; dependency alerts, Dependabot security updates, private vulnerability
reporting, non-provider secret patterns and validity checks off; no branch
protection or rulesets; Actions allowed all actions, default token read-only.

Now enabled: dependency (vulnerability) alerts, Dependabot security updates,
private vulnerability reporting (SECURITY.md points to it), secret scanning
non-provider patterns and validity checks, and the Actions setting that
requires every action to be pinned to a full commit SHA (all 27 uses already
are, enforced by `scripts/check-security-config.py`). Two rulesets, both with
the repository admin role allowed to bypass so the owner cannot be locked out:
`main: no force-push or deletion` and `release tags are immutable` (blocks
moving or deleting `v*` tags; creating new tags is allowed, so releases and the
release-sync bot are unaffected). Not enabled on purpose: required pull
requests or required status checks on `main`, because the release-sync and
statistics workflows commit to `main` with the workflow token and would stop
working; two-factor authentication and the account's own settings are outside
what this audit can see.
