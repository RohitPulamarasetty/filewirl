# Installation

Download Filewirl 1.1.0 from the [download page](https://filewirl.app/download) or the [releases](https://github.com/RohitPulamarasetty/filewirl/releases).

| System | Steps |
| --- | --- |
| macOS 13 or later | Open the DMG and drag Filewirl into Applications. |
| Windows 11 (64-bit) | Run the installer. It installs for your account only. |
| Linux (64-bit x86), Ubuntu 22.04, Debian 12 or newer | DEB: `sudo apt install ./file.deb`. RPM: `sudo dnf install ./file.rpm`. AppImage: make it executable and run it. |

## The first time you open it

The installers are not notarized by Apple or signed with a Microsoft certificate, because both cost money every year. Your system therefore asks before it opens Filewirl for the first time.

- **macOS:** try to open the app once, then go to System Settings, Privacy & Security, and approve Filewirl under Security. On macOS 14 or earlier you can also Control-click the app and choose Open.
- **Windows:** SmartScreen shows a blue window. More info shows the file name and the option to continue.

You don't need to turn off Gatekeeper, SmartScreen or your antivirus. To make sure the file is the one we published, compare it with `SHA256SUMS.txt` in the release, or run `gh attestation verify <file> -R RohitPulamarasetty/filewirl`. You can also [build it yourself](development.md).

## From a terminal

These commands download the same package and stop if its checksum is wrong. Running one again upgrades or repairs the installation.

**macOS**

<!-- install:macos -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "ba3cc2f5d613272b0c4de0ea751d78a38f8d25c26799e543c46d6b6ae9d6d891  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows** (PowerShell)

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-1.1.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.1.0/Filewirl.Studio_1.1.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "aca8cb20ec5fa404c4572b6bf52c1763a182415895c8eafb7bfc149dcc39380f") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux** (uses apt, dnf or zypper if you have one, otherwise the AppImage)

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "ba3cc2f5d613272b0c4de0ea751d78a38f8d25c26799e543c46d6b6ae9d6d891  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
```
<!-- /install -->

The macOS and Linux commands run [this script](../website/install.sh). Files downloaded in a terminal aren't marked as coming from the internet, so your system may not ask before the first launch.

## Updating

Studio tells you when there is a new version. On macOS, Windows and with the AppImage it can install it too. For the DEB and RPM, install the new package. See [updates](updates.md).

## Uninstalling

- **macOS:** turn off "Start Filewirl when I log in" if you used it, then move the app to the Bin.
- **Windows:** Settings, Apps.
- **Linux:** `sudo apt remove filewirl-studio` or `sudo dnf remove filewirl-studio`, or delete the AppImage.

Settings and history stay in your user data folder. On macOS they are in these places, if you want to remove them too:

```text
~/Library/Application Support/io.github.rohitpulamarasetty.filewirl.studio.dev
~/Library/WebKit/io.github.rohitpulamarasetty.filewirl.studio.dev
~/Library/Caches/io.github.rohitpulamarasetty.filewirl.studio.dev
~/Library/Preferences/io.github.rohitpulamarasetty.filewirl.dev.plist
```

<!-- sizes:start -->
## Download sizes (1.1.0)

| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |
| --- | --- | --- | --- |
| `Filewirl-1.1.0-macos-universal.dmg` | 69,195,264 | 69.2 | 66.0 |
| `Filewirl.Studio_1.1.0_x64-setup.exe` | 25,035,785 | 25.0 | 23.9 |
| `Filewirl.Studio_1.1.0_amd64.AppImage` | 113,031,672 | 113.0 | 107.8 |
| `Filewirl.Studio_1.1.0_amd64.deb` | 37,600,280 | 37.6 | 35.9 |
| `Filewirl.Studio-1.1.0-1.x86_64.rpm` | 37,598,517 | 37.6 | 35.9 |
<!-- /sizes -->
