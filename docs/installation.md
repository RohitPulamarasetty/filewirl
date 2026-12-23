# Installing Filewirl

These steps are for the published release, Filewirl 0.8.0.

Download the file for your system from the [download page](https://filewirl.app/download) or the [latest release](https://github.com/RohitPulamarasetty/filewirl/releases). Check it against `SHA256SUMS.txt` if you like.

| System | Steps |
| --- | --- |
| macOS 13 or later | Open the DMG and drag Filewirl into Applications. |
| Windows 11 (64-bit) | Run the installer and follow the steps. It installs for your account. |
| Linux (64-bit x86) | Choose the package for your distribution: AppImage (make it executable and run it), DEB (`sudo apt install ./file.deb`) or RPM (`sudo dnf install ./file.rpm`). |

<!-- sizes:start -->
### Download sizes (v0.8.0)

The download page shows decimal megabytes (1 MB = 1,000,000 bytes), the unit macOS Finder and the GitHub asset list use, and the exact byte count appears when you hover or focus the size. Sizes are the byte counts of the published assets (`gh release view v0.8.0 --json assets`):

| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |
| --- | --- | --- | --- |
| `Filewirl-0.8.0-macos-universal.dmg` | 68,393,472 | 68.4 | 65.2 |
| `Filewirl.Studio_0.8.0_x64-setup.exe` | 24,785,896 | 24.8 | 23.6 |
| `Filewirl.Studio_0.8.0_amd64.AppImage` | 108,435,960 | 108.4 | 103.4 |
| `Filewirl.Studio_0.8.0_amd64.deb` | 32,723,510 | 32.7 | 31.2 |
| `Filewirl.Studio-0.8.0-1.x86_64.rpm` | 32,715,217 | 32.7 | 31.2 |
<!-- /sizes -->

`website/scripts/website-audit.mjs` checks that every size on the page matches `downloads.json`.

## Why your system may ask for approval

The installers are not notarized by Apple or signed with a Microsoft certificate, because those need paid developer accounts. The first time you open the app, macOS or Windows may therefore say it cannot verify the publisher. This is the system doing its job; it does not mean the file is damaged. Use the system's own approval route:

- **macOS:** the disk image window shows the steps. In short, open System Settings, Privacy & Security and approve Filewirl under Security (macOS 14 or earlier: Control-click the app and choose Open). You do this once.
- **Windows:** SmartScreen offers More info, then a button to continue.

Do not turn off Gatekeeper, SmartScreen or your antivirus for Filewirl. If you would rather not approve an unsigned app, build from source ([development guide](development.md)).

## Install from a terminal

Each command downloads the same package as the download page and refuses it unless it matches the published SHA-256. Running it again upgrades or repairs the installation.

**macOS 13 or later** (Terminal):

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows 11, 64-bit** (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.8.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "c96905867fc9d64fef2ab24aed3e8a437b81a1cf3725157aec5a32c4818cb551") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux, 64-bit x86** (DEB with apt, RPM with dnf or zypper, otherwise the AppImage):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

The macOS and Linux commands check [the installer script](../website/install.sh) before running it; read it first if you like. A file fetched from a terminal carries no download mark, so macOS and SmartScreen do not show their first-open prompt for it. The checksum proves the file is the one published here; it is not a review by Apple or Microsoft. Use the download page if you want your system's own prompt.

## Updates

Studio checks GitHub for a new version at most once a day, with one anonymous request that carries no file information. The welcome screen offers this with the box ticked; untick it, or choose Off in Settings, and Filewirl never contacts GitHub unless you press Check for updates. Updates for macOS, the Windows installer and the Linux AppImage are downloaded, checked against Filewirl's own signing key and installed by the app. DEB and RPM installs are told about new versions and update through your package manager. See [updates](updates.md).

## Uninstalling

macOS: drag Filewirl from Applications to the Bin. Windows: Settings, Apps. Linux: delete the AppImage, or `sudo apt remove filewirl-studio` (`sudo dnf remove filewirl-studio` on Fedora). Settings and History live in your user data folder and can be removed separately. On macOS, removing the app leaves about 1 MB in `~/Library/WebKit/io.github.rohitpulamarasetty.filewirl.studio.dev` and `~/Library/Caches/io.github.rohitpulamarasetty.filewirl.studio.dev` (Studio's settings, history and cache), plus `~/Library/Preferences/io.github.rohitpulamarasetty.filewirl.dev.plist` if the menu-bar app ran. If you turned on *Start Filewirl when I log in*, switch it off first (Wirl settings), or remove Filewirl in System Settings, General, Login Items. Delete those folders only if you want a clean slate.
