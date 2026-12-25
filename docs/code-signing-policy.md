# Code signing policy

Filewirl has applied to [SignPath Foundation](https://signpath.org) for a free code signing certificate. **Windows installers are not signed yet.** This policy applies from the first signed release.

Once approved: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What gets signed

The Windows installer, `Filewirl.Studio_<version>_x64-setup.exe`, built by this repository's GitHub Actions from its public source. Nothing built elsewhere is submitted. macOS and Linux downloads are not signed through SignPath.

## Roles

- Author, reviewer and approver: Rohit Kumar Pulamarasetty ([@RohitPulamarasetty](https://github.com/RohitPulamarasetty))

Every signing request is approved by hand.

## Privacy

Files are processed on your computer and never sent anywhere. Filewirl uses the network only for updates: a daily check for new versions and the download of one. Both go to GitHub and carry no identifier. The daily check is on by default and can be turned off. See [updates](updates.md) and [GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).

## Reporting a problem

See the [security policy](../SECURITY.md), or open an issue.
