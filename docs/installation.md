# Installation

Download Filewirl 1.0.0 from the [download page](https://filewirl.app/download) or the [releases](https://github.com/RohitPulamarasetty/filewirl/releases).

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
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "95f938b973bdccee6b285972828cab833352f35d431f77bda6cde67d62851507  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows** (PowerShell)

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-1.0.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v1.0.0/Filewirl.Studio_1.0.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "8098b8f12c2c45a262bef7e05f6ce3b6eb8f8600cfab24862a4d3e75f5a2d169") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux** (uses apt, dnf or zypper if you have one, otherwise the AppImage)

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "95f938b973bdccee6b285972828cab833352f35d431f77bda6cde67d62851507  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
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
## Download sizes (1.0.0)

| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |
| --- | --- | --- | --- |
| `Filewirl-1.0.0-macos-universal.dmg` | 68,534,784 | 68.5 | 65.4 |
| `Filewirl.Studio_1.0.0_x64-setup.exe` | 24,838,693 | 24.8 | 23.7 |
| `Filewirl.Studio_1.0.0_amd64.AppImage` | 108,509,688 | 108.5 | 103.5 |
| `Filewirl.Studio_1.0.0_amd64.deb` | 32,791,174 | 32.8 | 31.3 |
| `Filewirl.Studio-1.0.0-1.x86_64.rpm` | 32,784,161 | 32.8 | 31.3 |
<!-- /sizes -->
