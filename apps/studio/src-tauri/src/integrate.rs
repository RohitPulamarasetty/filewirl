//! Per-user Linux file-manager entries that Studio can add and remove: needed
//! for the AppImage, which installs nothing, and for Nautilus, whose scripts
//! live only in the person's folder. Only files carrying our marker are ever
//! replaced or removed. Windows entries belong to the installer.
use serde::Serialize;
use std::path::{Path, PathBuf};

const MARKER: &str = "Added by Filewirl Studio settings";
const NAME: &str = "Quick actions with Filewirl";

/// A single-quoted shell word.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// A quoted program path in a desktop entry's Exec line.
fn exec_quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '`' | '$' => out.push_str(r"\\"),
            // The key's string escaping applies before the quoting rule.
            '\\' => out.push_str(r"\\\"),
            '%' => out.push('%'),
            _ => {}
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The files to write below the XDG data folder, with their contents.
fn entries(program: &str, appimage: bool) -> Vec<(PathBuf, String)> {
    let exec = exec_quote(program);
    let mut entries = vec![
        (
            Path::new("nautilus/scripts").join(NAME),
            format!(
                "#!/bin/sh\n# {MARKER}\nexec {} --wirl -- \"$@\"\n",
                shell_quote(program)
            ),
        ),
        (
            PathBuf::from("kio/servicemenus/filewirl-user.desktop"),
            format!(
                "# {MARKER}\n[Desktop Entry]\nType=Service\nMimeType=all/allfiles;\nActions=wirl;\nX-KDE-Priority=TopLevel\n\n[Desktop Action wirl]\nName={NAME}\nIcon=filewirl-studio\nExec={exec} --wirl -- %F\n"
            ),
        ),
    ];
    if appimage {
        entries.push((
            PathBuf::from("applications/filewirl-user.desktop"),
            format!(
                "# {MARKER}\n[Desktop Entry]\nType=Application\nName=Filewirl Studio\nExec={exec} %F\nTerminal=false\nCategories=Utility;\nActions=wirl;\n\n[Desktop Action wirl]\nName={NAME}\nExec={exec} --wirl -- %F\n"
            ),
        ));
    }
    entries
}

fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|text| text.contains(MARKER))
}

fn enabled(data: &Path) -> bool {
    ours(&data.join("nautilus/scripts").join(NAME))
}

fn apply(data: &Path, program: &str, appimage: bool, on: bool) -> Result<(), String> {
    if program.chars().any(char::is_control) {
        return Err("Filewirl's location cannot be written into a menu entry.".into());
    }
    let entries = entries(program, appimage);
    // Check everything first, so a refusal changes nothing.
    for (relative, _) in &entries {
        let path = data.join(relative);
        if on && path.symlink_metadata().is_ok() && !ours(&path) {
            return Err(format!(
                "A file Filewirl did not create is in the way: {}",
                relative.display()
            ));
        }
    }
    for (relative, text) in entries {
        let path = data.join(relative);
        if !on {
            if ours(&path) {
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let folder = path.parent().ok_or("No folder for the menu entry.")?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| e.to_string())?;
        // File managers run only executable scripts and trusted menus.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn data_folder() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share")))
}

#[derive(Serialize)]
pub struct Integration {
    supported: bool,
    enabled: bool,
}

#[tauri::command]
pub fn integration_status() -> Integration {
    let supported = cfg!(target_os = "linux");
    Integration {
        supported,
        enabled: supported && data_folder().is_some_and(|d| enabled(&d)),
    }
}

#[tauri::command]
pub fn integration_set(enabled: bool) -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Err("File-manager entries are added by the installer on this system.".into());
    }
    let data = data_folder().ok_or("Your home folder is unavailable.")?;
    // Inside an AppImage the running program is a temporary mount.
    let appimage = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty());
    let program = match &appimage {
        Some(path) => path.clone(),
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .into_os_string()
            .into_string()
            .map_err(|_| "Filewirl's location is not valid Unicode.")?,
    };
    apply(&data, &program, appimage.is_some(), enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_and_removes_only_its_own_files() {
        let data = tempfile::tempdir().unwrap();
        let program = "/home/me/My Apps/Filewirl's $1.AppImage";
        apply(data.path(), program, true, true).unwrap();
        assert!(enabled(data.path()));
        let script = std::fs::read_to_string(data.path().join("nautilus/scripts").join(NAME));
        assert!(
            script
                .unwrap()
                .contains(r"exec '/home/me/My Apps/Filewirl'\''s $1.AppImage' --wirl --")
        );
        apply(data.path(), program, true, false).unwrap();
        assert!(!enabled(data.path()));
        for (relative, _) in entries(program, true) {
            assert!(!data.path().join(relative).exists());
        }
        // Someone else's file is neither replaced nor removed.
        let theirs = data.path().join("nautilus/scripts").join(NAME);
        std::fs::write(&theirs, "mine").unwrap();
        assert!(apply(data.path(), program, false, true).is_err());
        assert!(
            !data
                .path()
                .join("kio/servicemenus/filewirl-user.desktop")
                .exists()
        );
        apply(data.path(), program, false, false).unwrap();
        assert_eq!(std::fs::read_to_string(theirs).unwrap(), "mine");
    }
    #[cfg(unix)]
    #[test]
    fn the_script_forwards_awkward_names_unchanged() {
        let data = tempfile::tempdir().unwrap();
        apply(data.path(), "/bin/echo", false, true).unwrap();
        let out = std::process::Command::new(data.path().join("nautilus/scripts").join(NAME))
            .args(["a b", "$(x)", "ü"])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "--wirl -- a b $(x) ü\n"
        );
    }
    #[test]
    fn desktop_exec_escapes_reserved_characters() {
        assert_eq!(exec_quote("/a b/c%d"), "\"/a b/c%%d\"");
        assert_eq!(exec_quote("/a$b"), "\"/a\\\\$b\"");
    }
}
