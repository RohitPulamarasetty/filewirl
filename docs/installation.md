# Installing Filewirl

Download the file for your system from the [download page](https://filewirl.vercel.app/download) or the [latest release](https://github.com/RohitPulamarasetty/filewirl/releases). Check it against `SHA256SUMS.txt` if you like.

| System | Steps |
| --- | --- |
| macOS 13 or later | Open the DMG and drag Filewirl into Applications. |
| Windows 11 (64-bit) | Run the installer and follow the steps. It installs for your account. |
| Linux (64-bit x86) | Choose the package for your distribution: AppImage (make it executable and run it), DEB (`sudo apt install ./file.deb`) or RPM (`sudo dnf install ./file.rpm`). |

## Why your system may ask for approval

Preview builds are not notarized by Apple or signed with a Microsoft certificate, because those need paid developer accounts. The first time you open the app, macOS or Windows may therefore say it cannot verify the publisher. This is the system doing its job; it does not mean the file is damaged. Use the system's own approval route:

- **macOS:** the disk image window shows the steps. In short, open System Settings, Privacy & Security and approve Filewirl under Security (macOS 14 or earlier: Control-click the app and choose Open). You do this once.
- **Windows:** SmartScreen offers More info, then a button to continue.

Do not turn off Gatekeeper, SmartScreen or your antivirus for Filewirl. If you would rather not approve an unsigned app, build from source ([development guide](development.md)).

## Install from a terminal

Each command downloads the same package as the download page and refuses it unless it matches the published SHA-256. Running it again upgrades or repairs the installation.

**macOS 13 or later** (Terminal):

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.vercel.app/install.sh && echo "f29e1011fc3cbd91e38a3d849c3715ebd17bc6242d69c1a0bde61366265b6df1  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows 11, 64-bit** (PowerShell):

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.7.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.7.0/Filewirl.Studio_0.7.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "a28ec7e4cc174e7a5365e95b1fe4e9edcd3032d04af7fe1da3f661b8a12af6e2") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux, 64-bit x86** (DEB with apt, RPM with dnf or zypper, otherwise the AppImage):

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.vercel.app/install.sh && echo "f29e1011fc3cbd91e38a3d849c3715ebd17bc6242d69c1a0bde61366265b6df1  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

The macOS and Linux commands check [the installer script](../website/install.sh) before running it; read it first if you like. A file fetched from a terminal carries no download mark, so macOS and SmartScreen do not show their first-open prompt for it. The checksum proves the file is the one published here; it is not a review by Apple or Microsoft. Use the download page if you want your system's own prompt.

## Updates

Studio can check GitHub for a new version (off until you turn it on). Updates for macOS, the Windows installer and the Linux AppImage are downloaded, checked against Filewirl's own signing key and installed by the app. DEB and RPM installs are told about new versions and update through your package manager. See [updates](updates.md).

## Uninstalling

macOS: drag Filewirl from Applications to the Bin. Windows: Settings, Apps. Linux: delete the AppImage, or `sudo apt remove filewirl-studio` (`sudo dnf remove filewirl-studio` on Fedora). Settings and History live in your user data folder and can be removed separately.
