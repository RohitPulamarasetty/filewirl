# Installation

Download Filewirl 0.8.0 from the [download page](https://filewirl.app/download) or the [releases](https://github.com/RohitPulamarasetty/filewirl/releases).

| System | Steps |
| --- | --- |
| macOS 13 or later | Open the DMG and drag Filewirl into Applications. |
| Windows 11 (64-bit) | Run the installer. It installs for your account only. |
| Linux (64-bit x86) | DEB: `sudo apt install ./file.deb`. RPM: `sudo dnf install ./file.rpm`. AppImage: make it executable and run it. |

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
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows** (PowerShell)

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.8.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.8.0/Filewirl.Studio_0.8.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "c96905867fc9d64fef2ab24aed3e8a437b81a1cf3725157aec5a32c4818cb551") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux** (uses apt, dnf or zypper if you have one, otherwise the AppImage)

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "46eaff0d335bffbe9fc0bd9381d5f7d57b15637f85d6244b8c409c351b0d3e01  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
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
## Download sizes (0.8.0)

| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |
| --- | --- | --- | --- |
| `Filewirl-0.8.0-macos-universal.dmg` | 68,393,472 | 68.4 | 65.2 |
| `Filewirl.Studio_0.8.0_x64-setup.exe` | 24,785,896 | 24.8 | 23.6 |
| `Filewirl.Studio_0.8.0_amd64.AppImage` | 108,435,960 | 108.4 | 103.4 |
| `Filewirl.Studio_0.8.0_amd64.deb` | 32,723,510 | 32.7 | 31.2 |
| `Filewirl.Studio-0.8.0-1.x86_64.rpm` | 32,715,217 | 32.7 | 31.2 |
<!-- /sizes -->
