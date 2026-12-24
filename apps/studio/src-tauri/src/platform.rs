//! Opening files and revealing them in the platform's file manager.
//!
//! macOS is runtime verified. The Windows and Linux branches use the
//! documented system entry points but still need testing on a real desktop.
use std::path::Path;
use std::process::Command;

fn spawn(command: &mut Command) -> Result<(), String> {
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("The file manager could not be opened: {e}"))
}

/// Explorer doesn't understand the `\\?\` form that saved paths take.
#[cfg(any(windows, test))]
fn for_explorer(path: &Path) -> std::path::PathBuf {
    let Some(text) = path.to_str() else {
        return path.into();
    };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}").into();
    }
    text.strip_prefix(r"\\?\").unwrap_or(text).into()
}

/// A folder macOS may treat as one item, such as an app: opening it would run
/// it, so it is shown in Finder instead.
#[cfg(any(target_os = "macos", test))]
fn is_bundle(path: &Path) -> bool {
    path.is_dir() && path.extension().is_some()
}

pub fn open(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("This file was moved or deleted.".into());
    }
    #[cfg(target_os = "macos")]
    if is_bundle(path) {
        return reveal(path);
    }
    #[cfg(target_os = "macos")]
    {
        spawn(Command::new("/usr/bin/open").arg(path))
    }
    #[cfg(target_os = "windows")]
    {
        spawn(Command::new("explorer.exe").arg(for_explorer(path)))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        spawn(Command::new("xdg-open").arg(path))
    }
}

pub fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return match path.parent().filter(|p| p.is_dir()) {
            Some(parent) => open(parent),
            None => Err("This file and its folder were moved or deleted.".into()),
        };
    }
    #[cfg(target_os = "macos")]
    {
        spawn(Command::new("/usr/bin/open").arg("-R").arg(path))
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut select = std::ffi::OsString::from("/select,\"");
        select.push(for_explorer(path).as_os_str());
        select.push("\"");
        spawn(Command::new("explorer.exe").raw_arg(select))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Selecting an item needs the FileManager1 D-Bus service, which not
        // every desktop provides; the containing folder always works.
        let parent = path.parent().unwrap_or(path);
        spawn(Command::new("xdg-open").arg(parent))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unpacked_app_is_shown_not_started() {
        let temp = tempfile::tempdir().unwrap();
        let made = |name: &str| {
            let path = temp.path().join(name);
            std::fs::create_dir(&path).unwrap();
            path
        };
        assert!(is_bundle(&made("Photos.app")));
        assert!(!is_bundle(&made("Photos")));
        let file = temp.path().join("notes.txt");
        std::fs::write(&file, b"x").unwrap();
        assert!(!is_bundle(&file));
    }

    #[test]
    fn explorer_gets_ordinary_paths() {
        let plain = |p: &str| for_explorer(Path::new(p)).to_string_lossy().into_owned();
        assert_eq!(plain(r"\\?\C:\Users\a b\out.pdf"), r"C:\Users\a b\out.pdf");
        assert_eq!(plain(r"\\?\UNC\server\share\x"), r"\\server\share\x");
        assert_eq!(plain(r"C:\x"), r"C:\x");
    }
}
