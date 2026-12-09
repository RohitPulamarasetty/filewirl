# Free Windows code signing from SignPath Foundation: application notes

Status: **not applied yet.** The owner submits the application (it creates an account
and sends project details, so it is theirs to do). Everything below is prepared so the
form takes ten minutes. Conditions are from <https://signpath.org/terms>, read
2026-12-09; the application form itself (<https://signpath.org/apply>) could not be read
automatically, so check its fields when you open it.

## What it would change

The Windows installer would be signed with a certificate issued to SignPath Foundation, so
Windows shows a named publisher instead of "Unknown publisher". SmartScreen reputation
still builds up with downloads, but a signed installer gets there faster than an unsigned
one. It does not touch macOS (that needs Apple's program) or Linux (no warning).

## Eligibility, checked against Filewirl

| Condition | Filewirl |
| --- | --- |
| OSI-approved licence, no commercial dual licensing | Apache-2.0 |
| No proprietary code | None. The media engine is a separate FFmpeg-based program under LGPL/BSD, built from sources we publish |
| No malware or unwanted programs | Offline tools, no ads, no telemetry |
| Actively maintained | Releases and commits through Dec 2026 |
| Already released in the form to be signed | 0.3.0 Windows NSIS installer is published (pre-release) |
| Functionality documented on the download page | Yes, filewirl.vercel.app/download and the README |
| Built from source in a verifiable way, by CI | `.github/workflows/desktop-packages.yml` builds the NSIS installer on a GitHub-hosted runner |
| Installer provides uninstall | NSIS installer registers an uninstaller (current-user install) |
| Product name and version consistent | Product name "Filewirl Studio"; version from the single `VERSION` file |
| Privacy: no data sent to unspecified systems | Update checks are off by default and only contact GitHub's public releases API when the person presses *Check for updates* or turns a notification option on. No analytics |
| Sign only own code | Yes |

## Gaps to decide before applying

1. **Team roles.** SignPath expects Authors, Reviewers and Approvers, each with
   multi-factor authentication. Filewirl has one maintainer, so one person would hold all
   three. The terms don't say whether that is accepted: ask `support@signpath.io` or put
   it in the application.
2. **Product name.** The installer says "Filewirl Studio"; SignPath wants the product
   name to equal the project name ("Filewirl"). Either apply with the project named
   "Filewirl Studio" or set the installer's product name to "Filewirl" in the next
   release.
3. **Release approval.** Every release needs a manual approval click in SignPath. That
   fits our draft-then-publish flow (`release-desktop.yml`) but adds one step.
4. **Their decision.** SignPath may decline any project and has no appeal process.
   Until a certificate is issued, publish nothing that claims signing.

## Website page, to publish only once approved

`docs/code-signing-policy.md` is the text for a "Code signing policy" page linked from
the home and download pages, as SignPath requires. Do not publish it before approval.

## After approval

- Create the SignPath project and connect the GitHub repository (their GitHub Actions
  integration signs the artifact from CI; follow their current docs).
- Store the SignPath API token only as a GitHub Actions secret, never in the repo.
- Add a signing step for the NSIS `-setup.exe` to the Windows job, then rebuild the
  update signature (the minisign update signature in `latest.json` is separate and must
  be made over the signed file).
- Remove the SmartScreen "More info, Run anyway" step from the Windows install steps only
  after a signed release is verified on a clean Windows machine.
