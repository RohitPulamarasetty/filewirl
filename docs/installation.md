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

## Command-line install on macOS

`curl -fsSL https://filewirl.vercel.app/install.sh | sh` downloads the release DMG, checks it against the published checksum, copies Filewirl into Applications and opens it. [Read the script](../website/install.sh) before running it; it only does what the steps above do.

## Updates

Studio can check GitHub for a new version (off until you turn it on). Updates for macOS, the Windows installer and the Linux AppImage are downloaded, checked against Filewirl's own signing key and installed by the app. DEB and RPM installs are told about new versions and update through your package manager. See [updates](updates.md).

## Uninstalling

macOS: drag Filewirl from Applications to the Bin. Windows: Settings, Apps. Linux: delete the AppImage, or `sudo apt remove` / `sudo dnf remove` the package. Settings and History live in your user data folder and can be removed separately.
