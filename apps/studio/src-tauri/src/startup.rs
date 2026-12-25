//! Windows and Linux: starting in the background when the person signs in, so
//! Wirl is ready. Only for this user, only when asked. The Mac's menu bar app
//! has its own.

/// Starts Filewirl without a window.
pub const BACKGROUND: &str = "--background";

#[cfg(windows)]
mod host {
    use super::BACKGROUND;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW,
        RegGetValueW, RegSetKeyValueW,
    };

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Where Task Manager and Settings note that the person turned it off.
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const NAME: &str = "Filewirl";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }
    fn command() -> Result<String, String> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        let program = program
            .to_str()
            .ok_or("Filewirl's location is not valid Unicode.")?;
        Ok(format!("\"{program}\" {BACKGROUND}"))
    }
    fn delete(key: &str) {
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(NAME).as_ptr());
        }
    }
    pub fn enabled() -> bool {
        let mut size = 0u32;
        let present = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(NAME).as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        } == 0;
        let mut state = [0u8; 12];
        let mut size = state.len() as u32;
        let noted = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(APPROVED).as_ptr(),
                wide(NAME).as_ptr(),
                RRF_RT_REG_BINARY,
                std::ptr::null_mut(),
                state.as_mut_ptr().cast(),
                &mut size,
            )
        } == 0;
        // An odd first byte means turned off there.
        present && !(noted && state[0] & 1 == 1)
    }
    pub fn set(on: bool) -> Result<(), String> {
        if !on {
            delete(RUN);
            return Ok(());
        }
        let value = wide(&command()?);
        let code = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN).as_ptr(),
                wide(NAME).as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        };
        if code != 0 {
            return Err(std::io::Error::from_raw_os_error(code as i32).to_string());
        }
        delete(APPROVED);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod host {
    use super::BACKGROUND;
    use crate::integrate::{MARKER, exec_quote, ours, program};
    use std::path::{Path, PathBuf};

    fn file() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))
            .map(|folder| folder.join("autostart/filewirl.desktop"))
    }
    pub(super) fn entry(program: &str) -> String {
        format!(
            "# {MARKER}\n[Desktop Entry]\nType=Application\nName=Filewirl\nComment=Hold Shift and drag files to open Wirl\nExec={} {BACKGROUND}\nIcon=filewirl-studio\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exec_quote(program)
        )
    }
    /// Desktops turn an entry off by writing into it.
    pub(super) fn on(text: &str) -> bool {
        text.contains(BACKGROUND)
            && !text
                .lines()
                .any(|l| matches!(l, "Hidden=true" | "X-GNOME-Autostart-enabled=false"))
    }
    pub fn enabled() -> bool {
        file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .is_some_and(|text| on(&text))
    }
    pub fn set(wanted: bool) -> Result<(), String> {
        let file = file().ok_or("Your home folder is unavailable.")?;
        let exists = file.symlink_metadata().is_ok();
        if exists
            && !ours(&file)
            && !std::fs::read_to_string(&file).is_ok_and(|t| t.contains(BACKGROUND))
        {
            return Err(
                "A file Filewirl did not create is in the way: autostart/filewirl.desktop".into(),
            );
        }
        if !wanted {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        let (program, _) = program()?;
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        std::fs::write(&file, entry(&program)).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "macos")]
mod host {
    pub fn enabled() -> bool {
        false
    }
    pub fn set(_: bool) -> Result<(), String> {
        Err("Use the Filewirl menu bar app.".into())
    }
}

pub use host::{enabled, set};

/// An AppImage may have moved since it was set to start.
pub fn refresh() {
    if enabled() {
        let _ = set(true);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn the_entry_starts_in_the_background_and_can_be_turned_off_by_the_desktop() {
        let text = super::host::entry("/opt/My Apps/filewirl-studio");
        assert!(text.contains("Exec=\"/opt/My Apps/filewirl-studio\" --background\n"));
        assert!(super::host::on(&text));
        assert!(!super::host::on(&format!("{text}Hidden=true\n")));
        assert!(!super::host::on(
            &text.replace("enabled=true", "enabled=false")
        ));
    }
}
