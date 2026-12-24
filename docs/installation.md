# Installation

Download Filewirl 0.9.0 from the [download page](https://filewirl.app/download) or the [releases](https://github.com/RohitPulamarasetty/filewirl/releases).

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
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "f0ab07de7d00b1c1eb9de744b1cd6abe8c9d88244125fd72dc4053908d19d839  filewirl-install.sh" | shasum -a 256 -c - && sh filewirl-install.sh
```
<!-- /install -->

**Windows** (PowerShell)

<!-- install:windows -->
```powershell
$f="$env:TEMP\Filewirl-0.9.0-setup.exe"; curl.exe -fsSL -o $f https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.9.0/Filewirl.Studio_0.9.0_x64-setup.exe; if ((Get-FileHash $f).Hash -eq "00ffbfda22b2fd8737f13672c0613215181f81562d0089701a685bd0394520dc") { Start-Process $f } else { Write-Error "The download did not match its checksum. Nothing was installed." }
```
<!-- /install -->

**Linux** (uses apt, dnf or zypper if you have one, otherwise the AppImage)

<!-- install:linux -->
```bash
curl -fsSL -o filewirl-install.sh https://filewirl.app/install.sh && echo "f0ab07de7d00b1c1eb9de744b1cd6abe8c9d88244125fd72dc4053908d19d839  filewirl-install.sh" | sha256sum -c - && sh filewirl-install.sh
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
## Download sizes (0.9.0)

| File | Bytes | MB (1,000,000 B) | MiB (1,048,576 B) |
| --- | --- | --- | --- |
| `Filewirl-0.9.0-macos-universal.dmg` | 68,517,888 | 68.5 | 65.3 |
| `Filewirl.Studio_0.9.0_x64-setup.exe` | 24,837,526 | 24.8 | 23.7 |
| `Filewirl.Studio_0.9.0_amd64.AppImage` | 108,513,784 | 108.5 | 103.5 |
| `Filewirl.Studio_0.9.0_amd64.deb` | 32,789,806 | 32.8 | 31.3 |
| `Filewirl.Studio-0.9.0-1.x86_64.rpm` | 32,784,369 | 32.8 | 31.3 |
<!-- /sizes -->
