//! Opening files and revealing them in the platform's file manager.
//!
//! macOS is runtime verified. The Windows and Linux branches use the
//! documented system entry points but still need runtime acceptance there.
use std::path::Path;
use std::process::Command;

fn spawn(command: &mut Command) -> Result<(), String> {
    command
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("The file manager could not be opened: {e}"))
}

pub fn open(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("This file was moved or deleted.".into());
    }
    #[cfg(target_os = "macos")]
    {
        spawn(Command::new("/usr/bin/open").arg(path))
    }
    #[cfg(target_os = "windows")]
    {
        spawn(Command::new("explorer.exe").arg(path))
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
        select.push(path.as_os_str());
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
