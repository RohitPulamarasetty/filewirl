# Code signing policy (draft, do not publish until SignPath approves)

Free code signing provided by [SignPath.io](https://signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

This applies to the Windows installer (`Filewirl.Studio_<version>_x64-setup.exe`).
macOS and Linux downloads are not signed by SignPath.

## What is signed

Only builds made by this project's GitHub Actions workflow from the public source at
<https://github.com/RohitPulamarasetty/filewirl>. Nothing built elsewhere is submitted.

## Team and roles

- **Author, reviewer and approver:** Rohit Kumar Pulamarasetty
  ([@RohitPulamarasetty](https://github.com/RohitPulamarasetty)). Every signing request is
  approved by hand before the installer is published. Multi-factor authentication is on
  for the GitHub and SignPath accounts.

(Update this list if more maintainers join; reviewers must not approve their own
changes once there is more than one.)

## Privacy

Filewirl does not collect or send any information about you or your files. Files are
processed on your computer. The only network use is optional: if you press *Check for
updates* (or enable update notifications), Filewirl asks GitHub's public releases API
for the newest version, without any identifier. See the
[GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)
for how GitHub handles that request.

## Reporting a problem

Security issues: see [SECURITY.md](../SECURITY.md). Anything else: GitHub Issues.
