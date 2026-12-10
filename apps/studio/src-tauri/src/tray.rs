//! Windows and Linux: closing the window leaves Filewirl in the tray. macOS has
//! the Filewirl menu bar app for this, so Studio simply quits there.
//!
//! Without a tray to come back from, closing quits as usual: some Linux
//! desktops show none, and a hidden window nobody can reach is worse.
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Present only when the icon was created. True once Studio was closed to it.
#[derive(Default)]
pub struct Tray(AtomicBool);

#[cfg(target_os = "macos")]
pub fn setup(_: &AppHandle) {}

#[cfg(not(target_os = "macos"))]
pub fn setup(app: &AppHandle) {
    if !shown_here() {
        return;
    }
    // The Linux indicator library is loaded on first use and panics when it is
    // missing, which must not take Studio down with it.
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(app)));
    if matches!(built, Ok(Ok(()))) {
        app.manage(Tray::default());
    }
}

/// Windows always has a tray. On Linux one exists only if the desktop runs a
/// status notifier host (GNOME needs an extension for it).
#[cfg(windows)]
fn shown_here() -> bool {
    true
}

#[cfg(all(unix, not(target_os = "macos")))]
fn shown_here() -> bool {
    std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout=2",
            "--dest=org.freedesktop.DBus",
            "--object-path=/org/freedesktop/DBus",
            "--method=org.freedesktop.DBus.NameHasOwner",
            "org.kde.StatusNotifierWatcher",
        ])
        .output()
        .is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"(true"))
}

#[cfg(not(target_os = "macos"))]
fn build(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "tray-open", "Open Filewirl", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Quit Filewirl", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id("filewirl")
        .tooltip("Filewirl")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-open" => crate::workspace::show_studio(app),
            // Quitting stops a running job cleanly before the app ends.
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::workspace::show_studio(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Takes over closing the Studio window; false when there is no tray.
pub fn close_to_tray(app: &AppHandle) -> bool {
    let Some(tray) = app.try_state::<Tray>() else {
        return false;
    };
    tray.0.store(true, Ordering::Release);
    true
}

/// Studio is waiting in the tray, so nothing else may end the app.
pub fn holds_studio(app: &AppHandle) -> bool {
    app.try_state::<Tray>()
        .is_some_and(|tray| tray.0.load(Ordering::Acquire))
}
