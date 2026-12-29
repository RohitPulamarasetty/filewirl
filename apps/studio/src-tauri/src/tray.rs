//! Windows and Linux: closing the window leaves Filewirl in the tray. macOS has
//! the Filewirl menu bar app for this, so Studio simply quits there.
//!
//! Some Linux desktops show no tray, and a hidden window nobody can reach or
//! quit is worse than none. There, closing quits as usual, unless the person
//! asked for Filewirl to wait in the background from sign-in.
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// True once Studio was closed to the tray, or Filewirl started without it.
#[derive(Default)]
pub struct Tray {
    waiting: AtomicBool,
    icon: AtomicBool,
}

#[cfg(not(target_os = "macos"))]
struct DragItem(tauri::menu::CheckMenuItem<tauri::Wry>);

/// Keeps the tray's tick in step with Settings.
#[cfg(target_os = "macos")]
pub fn show_mode(_: &AppHandle, _: crate::drag::Mode) {}
#[cfg(not(target_os = "macos"))]
pub fn show_mode(app: &AppHandle, mode: crate::drag::Mode) {
    if let Some(item) = app.try_state::<DragItem>() {
        let _ = item.0.set_checked(mode != crate::drag::Mode::Off);
    }
}

#[cfg(target_os = "macos")]
pub fn setup(_: &AppHandle, _: bool) {}

#[cfg(not(target_os = "macos"))]
pub fn setup(app: &AppHandle, background: bool) {
    let tray = Tray::default();
    tray.waiting.store(background, Ordering::Release);
    app.manage(tray);
    if !shown_here() {
        return;
    }
    // The Linux indicator library is loaded on first use and panics when it is
    // missing, which must not take Studio down with it.
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(app)));
    if matches!(built, Ok(Ok(()))) {
        app.state::<Tray>().icon.store(true, Ordering::Release);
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
    use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "tray-open", "Open Filewirl", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", "Quit Filewirl", true, None::<&str>)?;
    let choose = MenuItem::with_id(app, "tray-wirl", "Quick actions…", true, None::<&str>)?;
    let mut entries: Vec<&dyn tauri::menu::IsMenuItem<_>> = vec![&open, &choose];
    let line = PredefinedMenuItem::separator(app)?;
    let drag = CheckMenuItem::with_id(
        app,
        "tray-drag",
        "Open Wirl when I drag files",
        true,
        crate::drag::watching(app),
        None::<&str>,
    )?;
    if crate::drag::supported() {
        entries.push(&drag);
    }
    entries.extend([&line as &dyn tauri::menu::IsMenuItem<_>, &quit]);
    let menu = Menu::with_items(app, &entries)?;
    app.manage(DragItem(drag.clone()));
    let mut tray = TrayIconBuilder::with_id("filewirl")
        .tooltip("Filewirl")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-open" => crate::workspace::show_studio(app),
            "tray-wirl" => crate::workspace::choose_for_wirl(app),
            "tray-drag" => {
                use crate::drag::Mode;
                let mode = if crate::drag::watching(app) {
                    Mode::Off
                } else {
                    Mode::Shift
                };
                if let Err(error) = crate::drag::set_mode(app, mode) {
                    eprintln!("The Wirl setting could not be saved: {error}");
                }
            }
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

/// Takes over closing the Studio window; false when it should quit.
pub fn close_to_tray(app: &AppHandle) -> bool {
    let Some(tray) = app.try_state::<Tray>() else {
        return false;
    };
    let stays = stays(
        tray.icon.load(Ordering::Acquire),
        crate::drag::watching(app),
        crate::startup::enabled,
    );
    tray.waiting.store(stays, Ordering::Release);
    stays
}

/// With an icon there is always a way back and a way to quit. Without one, only
/// *Start when I sign in* says that Filewirl may run unseen, and only for drags.
fn stays(icon: bool, watching: bool, starts_at_sign_in: impl Fn() -> bool) -> bool {
    icon || (watching && starts_at_sign_in())
}

/// Whether there is a tray icon or a drag to wait for.
pub fn reachable(app: &AppHandle) -> bool {
    crate::drag::watching(app)
        || app
            .try_state::<Tray>()
            .is_some_and(|tray| tray.icon.load(Ordering::Acquire))
}

/// Filewirl is waiting in the background, so nothing else may end the app.
pub fn holds_studio(app: &AppHandle) -> bool {
    app.try_state::<Tray>()
        .is_some_and(|tray| tray.waiting.load(Ordering::Acquire))
}

#[cfg(test)]
mod tests {
    use super::stays;

    #[test]
    fn without_a_tray_closing_quits_unless_a_background_start_was_asked_for() {
        assert!(stays(true, false, || false));
        assert!(!stays(false, true, || false));
        assert!(!stays(false, false, || true));
        assert!(stays(false, true, || true));
    }
}
