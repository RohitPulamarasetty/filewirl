//! Replacing the installed app, the platform's own way.
//!
//! * macOS: the app bundle is swapped after Studio quits.
//! * Windows: the verified NSIS installer runs silently over an NSIS install.
//! * Linux: only an AppImage owned by this account replaces itself. A copy
//!   installed by the system's package manager is only ever told about updates.
//!
//! Every path waits for Studio to exit, keeps the old app until the new one is
//! in place, and puts it back (and reopens it) if installing fails.
use std::path::{Path, PathBuf};

/// How the running copy was installed, which decides how it may be updated.
#[derive(Debug, PartialEq)]
#[allow(dead_code)] // Each platform builds only its own kinds.
pub enum Kind {
    Bundle,
    Nsis(PathBuf),
    AppImage(PathBuf),
    /// Owned by dpkg, rpm or another package manager: notify only.
    PackageManaged,
    /// Anything else, such as a portable or source build.
    Manual,
}

impl Kind {
    pub fn replaces_itself(&self) -> bool {
        matches!(self, Self::Bundle | Self::Nsis(_) | Self::AppImage(_))
    }
    /// What to tell the person when this copy cannot update itself.
    pub fn blocker(&self) -> &'static str {
        match self {
            Self::PackageManaged => {
                "This copy was installed by your system’s package manager, so update it there."
            }
            Self::Manual => "This copy can’t replace itself.",
            _ => "",
        }
    }
}

pub fn detect() -> Kind {
    #[cfg(target_os = "macos")]
    {
        Kind::Bundle
    }
    #[cfg(target_os = "windows")]
    {
        std::env::current_exe()
            .ok()
            .and_then(|exe| nsis_kind(&exe))
            .unwrap_or(Kind::Manual)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let Ok(exe) = std::env::current_exe().and_then(|p| p.canonicalize()) else {
            return Kind::Manual;
        };
        let env = |name| std::env::var_os(name).map(PathBuf::from);
        // SAFETY: geteuid has no preconditions and cannot fail.
        let user = unsafe { libc::geteuid() };
        linux_kind(&exe, env("APPIMAGE"), env("APPDIR"), user)
    }
}

/// The NSIS installer leaves its uninstaller beside the app.
#[cfg(any(windows, test))]
fn nsis_kind(exe: &Path) -> Option<Kind> {
    let folder = exe.parent()?;
    folder
        .join("uninstall.exe")
        .is_file()
        .then(|| Kind::Nsis(folder.to_path_buf()))
}

#[cfg(any(all(unix, not(target_os = "macos")), all(unix, test)))]
fn linux_kind(exe: &Path, image: Option<PathBuf>, mount: Option<PathBuf>, user: u32) -> Kind {
    use std::os::unix::fs::MetadataExt;
    // APPIMAGE is inherited by child processes, so it only counts when this
    // executable really runs from that AppImage's mount.
    let inside = mount
        .and_then(|m| m.canonicalize().ok())
        .is_some_and(|m| m != Path::new("/") && exe.starts_with(m));
    if let Some(image) = image.filter(|_| inside).and_then(|p| p.canonicalize().ok()) {
        let owned = image
            .metadata()
            .is_ok_and(|m| m.is_file() && m.uid() == user);
        return if owned && image.parent().is_some_and(writable) {
            Kind::AppImage(image)
        } else {
            Kind::Manual
        };
    }
    let system = exe.starts_with("/usr") && !exe.starts_with("/usr/local");
    if system || exe.starts_with("/opt") {
        Kind::PackageManaged
    } else {
        Kind::Manual
    }
}

fn writable(folder: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".filewirl-write-test-")
        .tempfile_in(folder)
        .is_ok()
}

/// A package must look like the kind of file this platform installs. The
/// signature is what proves where it came from; this catches a wrong upload.
#[cfg(any(not(target_os = "macos"), test))]
pub fn check_package(path: &Path, name: &str, platform: &str) -> Result<(), &'static str> {
    use std::io::Read;
    let mut head = [0u8; 11];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map_err(|_| "the package is incomplete.")?;
    let right = if platform.starts_with("windows") {
        name.ends_with("-setup.exe") && head.starts_with(b"MZ")
    } else {
        name.ends_with(".AppImage") && head.starts_with(b"\x7fELF") && &head[8..] == b"AI\x02"
    };
    if right {
        Ok(())
    } else {
        Err("the package is not an installer for this computer.")
    }
}

/// Swaps one app (a bundle folder or an AppImage file) for another after the
/// running process has exited.
///
/// Arguments: pid, current app, new app, backup path, relaunch (0/1).
/// The new app is first copied next to the current one so the swap is two
/// renames on one volume; any failure puts the original back and reopens it.
#[cfg(unix)]
pub const SWAP_SCRIPT: &str = r#"#!/bin/sh
pid=$1; cur=$2; new=$3; bak=$4; relaunch=$5
opener=${FILEWIRL_OPEN:-open}
studio="$cur/Contents/Resources/Filewirl Studio.app"
reopen() {
  [ "$relaunch" = 1 ] || return 0
  if [ -d "$cur" ]; then
    command -v "$opener" >/dev/null 2>&1 || return 0
    "$opener" "$cur"
    [ -d "$studio" ] && "$opener" "$studio"
  else
    nohup "$cur" >/dev/null 2>&1 &
  fi
}
fail() { reopen; exit "$1"; }
n=0
while kill -0 "$pid" 2>/dev/null; do
  n=$((n+1)); [ "$n" -gt 600 ] && exit 3
  sleep 0.1
done
tmp="$cur.update"
[ -e "$bak" ] || [ -e "$tmp" ] && fail 4
if command -v ditto >/dev/null 2>&1; then ditto "$new" "$tmp"; else cp -Rp "$new" "$tmp"; fi || { rm -rf "$tmp"; fail 5; }
mv "$cur" "$bak" || { rm -rf "$tmp"; fail 6; }
# The macOS menu bar app keeps running the old version until it is restarted.
# It is left to finish a conversion first, and not reopened if it was quit.
restart_host() {
  host="$cur/Contents/MacOS/Filewirl"
  [ -f "$host" ] || return 0
  old=$(ps -axo pid=,comm= | want="$host" awk '{p=$1; sub(/^ *[0-9]+ +/, ""); if ($0 == ENVIRON["want"]) {print p; exit}}')
  [ -n "$old" ] || return 0
  sleep 2
  n=0
  while pgrep -P "$old" >/dev/null 2>&1; do
    n=$((n+1)); [ "$n" -gt 600 ] && return 0
    sleep 1
  done
  kill "$old" 2>/dev/null || return 0
  n=0
  while kill -0 "$old" 2>/dev/null; do
    n=$((n+1)); [ "$n" -gt 100 ] && return 0
    sleep 0.1
  done
  [ "$relaunch" = 1 ] || "$opener" -g "$cur"
}
if mv "$tmp" "$cur"; then
  rm -rf "$bak"
  restart_host
  reopen
  exit 0
fi
mv "$bak" "$cur"
rm -rf "$tmp"
fail 7
"#;

/// Arguments: pid, installer, install folder, relaunch (0/1). The installed
/// folder is copied first and restored if the installer does not succeed. It
/// never runs while anything is still running from that folder, because a
/// silent NSIS install would end it, along with whatever it was processing.
#[cfg(windows)]
const NSIS_SCRIPT: &str = r#"param([int]$App, [string]$Installer, [string]$Dir, [int]$Relaunch)
$ErrorActionPreference = 'Stop'
function Reopen { if ($Relaunch -eq 1) { Start-Process -FilePath (Join-Path $Dir 'filewirl-studio.exe') } }
function Busy { @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$Dir\", [StringComparison]::OrdinalIgnoreCase) }).Count -gt 0 }
$n = 0
while (Get-Process -Id $App -ErrorAction SilentlyContinue) {
  $n++; if ($n -gt 600) { exit 3 }
  Start-Sleep -Milliseconds 100
}
if (Busy) { Start-Sleep -Seconds 3 }
if (Busy) { exit 4 }
$backup = "$Dir.previous"
if (Test-Path -LiteralPath $backup) { Reopen; exit 5 }
try { Copy-Item -LiteralPath $Dir -Destination $backup -Recurse } catch { Reopen; exit 6 }
$code = 1
try {
  # /D must be last and is never quoted.
  $p = Start-Process -FilePath $Installer -ArgumentList "/S /UPDATE /D=$Dir" -PassThru
  $null = $p.Handle
  $p.WaitForExit()
  $code = $p.ExitCode
} catch { }
if ($code -ne 0) { Copy-Item -Path (Join-Path $backup '*') -Destination $Dir -Recurse -Force }
Remove-Item -LiteralPath $backup -Recurse -Force
Reopen
exit $code
"#;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn powershell() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe")
}

/// Another program is running from the install folder, so installing now
/// would end it.
#[cfg(windows)]
fn others_running(folder: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    let script = "$d = $env:FILEWIRL_DIR + '\\'; $n = @(Get-Process | Where-Object { $_.Id -ne [int]$env:FILEWIRL_PID -and $_.Path -and $_.Path.StartsWith($d, [StringComparison]::OrdinalIgnoreCase) }).Count; if ($n -gt 0) { exit 4 }";
    std::process::Command::new(powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("FILEWIRL_DIR", folder)
        .env("FILEWIRL_PID", std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.code() == Some(4))
}

/// Why installing cannot start now, checked before Studio quits.
pub fn ready(kind: &Kind) -> Result<(), String> {
    let folder = match kind {
        Kind::Bundle => return Ok(()),
        Kind::Nsis(folder) => folder.as_path(),
        Kind::AppImage(image) => image.parent().unwrap_or(image),
        Kind::PackageManaged | Kind::Manual => return Err(kind.blocker().into()),
    };
    if !writable(folder) {
        return Err(
            "Filewirl can’t replace itself in this folder. Download the new version instead."
                .into(),
        );
    }
    #[cfg(windows)]
    if others_running(folder) {
        return Err(
            "Filewirl is still running in another window. Close it, then try again.".into(),
        );
    }
    Ok(())
}

/// The environment for processes that outlive an AppImage: nothing that points
/// into its mount, which disappears when Studio exits.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn leave_appimage(command: &mut std::process::Command) {
    let Some(mount) = std::env::var_os("APPDIR").and_then(|m| m.into_string().ok()) else {
        return;
    };
    if mount.len() < 2 {
        return;
    }
    for (name, value) in std::env::vars_os() {
        let Ok(value) = value.into_string() else {
            continue;
        };
        if ["APPDIR", "APPIMAGE", "ARGV0", "OWD"]
            .iter()
            .any(|n| name == *n)
        {
            command.env_remove(&name);
        } else if value.contains(&mount) {
            match outside(&value, &mount) {
                Some(rest) => command.env(&name, rest),
                None => command.env_remove(&name),
            };
        }
    }
}

/// A `:`-separated list without the entries inside `mount`.
#[cfg(any(all(unix, not(target_os = "macos")), all(unix, test)))]
fn outside(list: &str, mount: &str) -> Option<String> {
    let kept: Vec<&str> = list
        .split(':')
        .filter(|part| !part.is_empty() && !part.starts_with(mount))
        .collect();
    (!kept.is_empty()).then(|| kept.join(":"))
}

/// Starts the helper that installs `payload` once this process has exited.
/// `folder` holds the helper script.
pub fn spawn(kind: &Kind, folder: &Path, payload: &Path, relaunch: bool) -> Result<(), String> {
    ready(kind)?;
    let relaunch = if relaunch { "1" } else { "0" };
    let pid = std::process::id().to_string();
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let current = match kind {
            #[cfg(target_os = "macos")]
            Kind::Bundle => running_bundle().ok_or("The running app could not be located.")?,
            Kind::AppImage(image) => image.clone(),
            _ => return Err(kind.blocker().into()),
        };
        let parent = current.parent().ok_or("The running app has no folder.")?;
        if !writable(parent) {
            return Err("Filewirl can’t replace itself in this folder. Move it to Applications, or download the new version.".into());
        }
        let script = folder.join("swap.sh");
        std::fs::write(&script, SWAP_SCRIPT).map_err(|e| e.to_string())?;
        let backup = parent.join(format!(
            ".{}.previous",
            current.file_name().unwrap_or_default().to_string_lossy()
        ));
        let mut command = std::process::Command::new("/bin/sh");
        command
            .arg(&script)
            .arg(pid)
            .arg(&current)
            .arg(payload)
            .arg(backup)
            .arg(relaunch)
            .current_dir("/")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .process_group(0);
        #[cfg(not(target_os = "macos"))]
        leave_appimage(&mut command);
        command.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        let Kind::Nsis(installed) = kind else {
            return Err(kind.blocker().into());
        };
        let script = folder.join("install.ps1");
        std::fs::write(&script, NSIS_SCRIPT).map_err(|e| e.to_string())?;
        std::process::Command::new(powershell())
            .args(["-NoProfile", "-NonInteractive"])
            .args(["-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .arg(pid)
            .arg(payload)
            .arg(installed)
            .arg(relaunch)
            .current_dir(folder)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// The outermost `.app` that contains this process: the bundle to replace.
#[cfg(target_os = "macos")]
pub fn running_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors()
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        .last()
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_an_nsis_install_runs_the_installer() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("filewirl-studio.exe");
        assert_eq!(nsis_kind(&exe), None);
        fs::write(dir.path().join("uninstall.exe"), "x").unwrap();
        assert_eq!(nsis_kind(&exe), Some(Kind::Nsis(dir.path().to_path_buf())));
    }

    #[test]
    fn packages_must_be_this_platforms_installer() {
        let dir = tempfile::tempdir().unwrap();
        let file = |bytes: &[u8]| {
            let path = dir.path().join("p");
            fs::write(&path, bytes).unwrap();
            path
        };
        let image: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02rest";
        let plain: &[u8] = b"\x7fELF\x02\x01\x01\x00\0\0\0rest";
        let setup: &[u8] = b"MZ\x90\0rest of it";
        let check = |bytes, name, platform| check_package(&file(bytes), name, platform);
        assert!(check(image, "F.AppImage", "linux-x86_64").is_ok());
        assert!(check(plain, "F.AppImage", "linux-x86_64").is_err());
        assert!(check(setup, "F_x64-setup.exe", "windows-x86_64").is_ok());
        assert!(check(setup, "F.msi", "windows-x86_64").is_err());
        assert!(check(image, "F_x64-setup.exe", "windows-x86_64").is_err());
        assert!(check(b"MZ", "F_x64-setup.exe", "windows-x86_64").is_err());
    }

    #[cfg(unix)]
    mod linux {
        use super::*;
        use std::os::unix::fs::MetadataExt;

        #[test]
        fn only_a_user_owned_appimage_replaces_itself() {
            let root = tempfile::tempdir().unwrap();
            let base = root.path().canonicalize().unwrap();
            let image = base.join("Filewirl.AppImage");
            fs::write(&image, "x").unwrap();
            let mount = base.join("mount");
            fs::create_dir_all(mount.join("usr/bin")).unwrap();
            let exe = mount.join("usr/bin/filewirl-studio");
            let me = image.metadata().unwrap().uid();
            let kind = |exe: &Path, mount: &Path, user| {
                linux_kind(exe, Some(image.clone()), Some(mount.to_path_buf()), user)
            };
            assert_eq!(kind(&exe, &mount, me), Kind::AppImage(image.clone()));
            // Someone else's file is theirs to update.
            assert_eq!(kind(&exe, &mount, me + 1), Kind::Manual);
            // A packaged install that merely inherited APPIMAGE from a parent.
            let packaged = Path::new("/usr/bin/filewirl-studio");
            assert_eq!(kind(packaged, &mount, me), Kind::PackageManaged);
            assert_eq!(kind(packaged, Path::new("/"), me), Kind::PackageManaged);
        }

        #[test]
        fn system_installs_are_notify_only() {
            for exe in ["/usr/bin/filewirl-studio", "/opt/filewirl/filewirl-studio"] {
                let kind = linux_kind(Path::new(exe), None, None, 1000);
                assert_eq!(kind, Kind::PackageManaged, "{exe}");
                assert!(!kind.replaces_itself());
                assert!(ready(&kind).unwrap_err().contains("package manager"));
            }
            for exe in ["/usr/local/bin/filewirl-studio", "/home/a/filewirl-studio"] {
                assert_eq!(linux_kind(Path::new(exe), None, None, 1000), Kind::Manual);
            }
        }

        #[test]
        fn nothing_from_the_old_mount_follows_the_new_app() {
            assert_eq!(
                outside("/tmp/.mount_a/usr/bin:/usr/bin", "/tmp/.mount_a").as_deref(),
                Some("/usr/bin")
            );
            assert_eq!(outside("/tmp/.mount_a/usr/lib:", "/tmp/.mount_a"), None);
        }
    }

    #[cfg(unix)]
    mod swap {
        use super::*;
        use std::process::Command;

        fn bundle(root: &Path, name: &str, marker: &str) -> PathBuf {
            let app = root.join(name);
            fs::create_dir_all(app.join("Contents")).unwrap();
            fs::write(app.join("Contents/marker"), marker).unwrap();
            app
        }
        fn run(cur: &Path, new: &Path, bak: &Path, pid: &str) -> i32 {
            let root = cur.parent().unwrap();
            let script = root.join("swap.sh");
            fs::write(&script, SWAP_SCRIPT).unwrap();
            Command::new("/bin/sh")
                .arg(&script)
                .args([pid])
                .args([cur, new, bak])
                .arg("0")
                .status()
                .unwrap()
                .code()
                .unwrap()
        }
        /// A process id that is not running.
        fn dead_pid() -> String {
            let mut child = Command::new("true").spawn().unwrap();
            let pid = child.id();
            child.wait().unwrap();
            pid.to_string()
        }

        #[test]
        fn swap_replaces_the_app_and_removes_the_backup() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let new = bundle(&root.path().join("stage-parent"), "Filewirl.app", "new");
            let bak = root.path().join(".Filewirl.app.previous");
            assert_eq!(run(&cur, &new, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "new"
            );
            assert!(!bak.exists());
            assert!(!root.path().join("Filewirl.app.update").exists());
        }

        #[test]
        fn swap_replaces_a_single_file_and_keeps_it_executable() {
            use std::os::unix::fs::PermissionsExt;
            let root = tempfile::tempdir().unwrap();
            let cur = root.path().join("Filewirl.AppImage");
            let new = root.path().join("new.AppImage");
            fs::write(&cur, "old").unwrap();
            fs::write(&new, "new").unwrap();
            fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).unwrap();
            let bak = root.path().join(".Filewirl.AppImage.previous");
            assert_eq!(run(&cur, &new, &bak, &dead_pid()), 0);
            assert_eq!(fs::read_to_string(&cur).unwrap(), "new");
            assert_ne!(cur.metadata().unwrap().permissions().mode() & 0o111, 0);
            assert!(!bak.exists());
        }

        #[cfg(target_os = "macos")]
        #[test]
        fn swap_restarts_a_running_menu_bar_app_and_reopens_studio() {
            use std::os::unix::fs::PermissionsExt;
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().canonicalize().unwrap();
            let cur = bundle(&root, "Filewirl.app", "old");
            let new = bundle(&root.join("s"), "Filewirl.app", "new");
            fs::create_dir_all(new.join("Contents/Resources/Filewirl Studio.app")).unwrap();
            for app in [&cur, &new] {
                fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
                std::os::unix::fs::symlink("/bin/sleep", app.join("Contents/MacOS/Filewirl"))
                    .unwrap();
            }
            let mut host = Command::new(cur.join("Contents/MacOS/Filewirl"))
                .arg("60")
                .spawn()
                .unwrap();
            let opened = root.join("opened");
            let opener = root.join("opener.sh");
            fs::write(
                &opener,
                "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/opened\"\n",
            )
            .unwrap();
            fs::set_permissions(&opener, fs::Permissions::from_mode(0o755)).unwrap();
            let script = root.join("swap.sh");
            fs::write(&script, SWAP_SCRIPT).unwrap();
            // Reaps the stand-in as soon as it is stopped, as launchd would.
            let stopped = std::thread::spawn(move || host.wait().unwrap());
            let status = Command::new("/bin/sh")
                .arg(&script)
                .arg(dead_pid())
                .args([&cur, &new, &root.join(".bak")])
                .arg("1")
                .env("FILEWIRL_OPEN", &opener)
                .status()
                .unwrap();
            assert!(status.success());
            assert!(
                !stopped.join().unwrap().success(),
                "the old app was stopped"
            );
            let cur = cur.display();
            assert_eq!(
                fs::read_to_string(opened).unwrap(),
                format!("{cur}\n{cur}/Contents/Resources/Filewirl Studio.app\n")
            );
        }

        #[test]
        fn swap_with_a_missing_new_app_keeps_the_original() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let missing = root.path().join("nowhere/Filewirl.app");
            let bak = root.path().join(".Filewirl.app.previous");
            assert_ne!(run(&cur, &missing, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "old"
            );
            assert!(!bak.exists());
        }

        #[test]
        fn swap_never_overwrites_an_existing_backup() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let new = bundle(&root.path().join("s"), "Filewirl.app", "new");
            let bak = bundle(root.path(), ".Filewirl.app.previous", "keep");
            assert_ne!(run(&cur, &new, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "old"
            );
            assert_eq!(
                fs::read_to_string(bak.join("Contents/marker")).unwrap(),
                "keep"
            );
        }
    }
}
