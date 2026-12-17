//! Studio's desktop notifications: finished, failed and update available, each
//! switchable, and only while no Filewirl window is in front. They never
//! contain file names or paths. The macOS menu-bar Wirl runs its own jobs and
//! reports them in its own panel, so none of them pass through here.
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, Runtime, State};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_notification::NotificationExt;

/// macOS goes through UserNotifications, which asks the person first and
/// follows what they chose in System Settings. It needs a real app bundle: the
/// nested Filewirl Studio.app is one, a bare `cargo run` binary is not.
#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotificationRequest, UNNotificationSettings, UNUserNotificationCenter,
    };
    use std::{ptr::NonNull, sync::mpsc, time::Duration};

    /// Asking for the notification centre outside a bundle ends the process.
    pub fn bundled() -> bool {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
    }

    /// Asks only the first time; afterwards macOS answers from the saved choice.
    fn authorise(then: impl Fn() + 'static) {
        if !bundled() {
            return;
        }
        let answer = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            if granted.as_bool() {
                then();
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &answer,
            );
    }

    pub fn ask() {
        authorise(|| {});
    }

    pub fn show(title: &str, body: &str) {
        let (title, body) = (title.to_owned(), body.to_owned());
        authorise(move || {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&body));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &NSString::from_str(&uuid::Uuid::new_v4().to_string()),
                &content,
                None,
            );
            UNUserNotificationCenter::currentNotificationCenter()
                .addNotificationRequest_withCompletionHandler(&request, None);
        });
    }

    /// Whether the person has refused notifications. Never prompts; waits a
    /// moment for the system, so call it off the main thread.
    pub fn blocked() -> bool {
        if !bundled() {
            return false;
        }
        let (send, receive) = mpsc::channel();
        let answer = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes a valid object for the handler's duration.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let _ = send.send(status == UNAuthorizationStatus::Denied);
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&answer);
        receive
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or(false)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub completed: bool,
    pub batch: bool,
    pub failed: bool,
    pub update: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            completed: true,
            batch: true,
            failed: true,
            update: true,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    preferences: Preferences,
    /// The release already announced, so each is mentioned once.
    announced: Option<String>,
}

#[derive(Default)]
pub struct Notifications {
    path: Option<PathBuf>,
    stored: Mutex<Stored>,
}

impl Notifications {
    pub fn load(path: PathBuf) -> Self {
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            stored: Mutex::new(stored),
        }
    }
    fn save(&self, stored: &Stored) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let folder = path.parent().ok_or("No settings folder.")?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        // Written aside and renamed, so a crash can't leave half a file.
        let mut staged = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
        std::io::Write::write_all(
            &mut staged,
            &serde_json::to_vec(stored).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        staged.persist(path).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// What one finished run says, if the person wants to hear it. A run the
/// person stopped says nothing.
pub fn message(
    made: usize,
    failed: usize,
    cancelled: bool,
    preferences: Preferences,
) -> Option<(&'static str, String)> {
    let count = |n: usize| {
        if n == 1 {
            "1 file".to_owned()
        } else {
            format!("{n} files")
        }
    };
    if cancelled {
        None
    } else if failed > 0 {
        let body = if made == 0 {
            format!(
                "{} could not be processed. Originals are unchanged.",
                count(failed)
            )
        } else {
            format!("{made} ready, {failed} failed. Originals are unchanged.")
        };
        preferences.failed.then_some(("Processing failed", body))
    } else if made > 1 {
        preferences
            .batch
            .then(|| ("Batch completed", format!("{} are ready.", count(made))))
    } else if made == 1 {
        preferences
            .completed
            .then(|| ("Processing completed", "Your file is ready.".to_owned()))
    } else {
        None
    }
}

fn supported() -> bool {
    #[cfg(target_os = "macos")]
    return mac::bundled();
    #[cfg(not(target_os = "macos"))]
    true
}

fn in_front<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.webview_windows()
        .values()
        .any(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

fn show<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str) {
    if in_front(app) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::show(title, body);
    #[cfg(not(target_os = "macos"))]
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn finished<R: Runtime>(app: &AppHandle<R>, made: usize, failed: usize, cancelled: bool) {
    let Some(state) = app.try_state::<Notifications>() else {
        return;
    };
    // A state without a file belongs to an automated run: stay silent.
    if state.path.is_none() {
        return;
    }
    let preferences = state.stored.lock().unwrap().preferences;
    if let Some((title, body)) = message(made, failed, cancelled, preferences) {
        show(app, title, &body);
    }
}

#[derive(Serialize)]
pub struct NotificationSettings {
    supported: bool,
    /// Refused in the system's own settings; only known on macOS.
    blocked: bool,
    preferences: Preferences,
}

#[tauri::command]
pub async fn notification_get(app: AppHandle) -> Result<NotificationSettings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Notifications>();
        let preferences = state.stored.lock().unwrap().preferences;
        #[cfg(target_os = "macos")]
        let blocked = state.path.is_some() && mac::blocked();
        #[cfg(not(target_os = "macos"))]
        let blocked = false;
        NotificationSettings {
            supported: supported(),
            blocked,
            preferences,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Whether a change switched something on that was off.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn turns_on(before: Preferences, after: Preferences) -> bool {
    (after.completed && !before.completed)
        || (after.batch && !before.batch)
        || (after.failed && !before.failed)
        || (after.update && !before.update)
}

#[tauri::command]
pub fn notification_set(
    state: State<'_, Notifications>,
    preferences: Preferences,
) -> Result<(), String> {
    let mut stored = state.stored.lock().unwrap();
    #[cfg(target_os = "macos")]
    let wanted = turns_on(stored.preferences, preferences);
    stored.preferences = preferences;
    state.save(&stored)?;
    // Switching one on is the natural moment for macOS to ask.
    #[cfg(target_os = "macos")]
    if wanted && state.path.is_some() {
        mac::ask();
    }
    Ok(())
}

#[tauri::command]
pub fn notify_update(app: AppHandle, state: State<'_, Notifications>, tag: String) {
    if !supported() || tag.is_empty() || tag.len() > 64 || state.path.is_none() {
        return;
    }
    {
        let mut stored = state.stored.lock().unwrap();
        if !stored.preferences.update || stored.announced.as_ref() == Some(&tag) {
            return;
        }
        stored.announced = Some(tag);
        let _ = state.save(&stored);
    }
    show(
        &app,
        "Update available",
        "A newer Filewirl is ready. See Settings, Updates.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_message_per_run_following_preferences() {
        let all = Preferences::default();
        assert_eq!(message(1, 0, false, all).unwrap().0, "Processing completed");
        assert_eq!(message(4, 0, false, all).unwrap().0, "Batch completed");
        assert_eq!(message(3, 1, false, all).unwrap().0, "Processing failed");
        assert!(
            message(0, 1, false, all)
                .unwrap()
                .1
                .starts_with("1 file could")
        );
        assert_eq!(message(2, 0, true, all), None);
        assert_eq!(message(0, 0, false, all), None);
        let quiet = Preferences {
            completed: false,
            batch: false,
            failed: false,
            update: false,
        };
        for (made, failed) in [(1, 0), (5, 0), (0, 2)] {
            assert_eq!(message(made, failed, false, quiet), None);
        }
    }
    #[test]
    fn only_switching_something_on_asks_for_permission() {
        let all = Preferences::default();
        let fewer = Preferences {
            batch: false,
            ..all
        };
        assert!(turns_on(fewer, all));
        assert!(!turns_on(all, fewer));
        assert!(!turns_on(all, all));
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn a_binary_outside_a_bundle_stays_silent() {
        assert!(!mac::bundled());
        assert!(!mac::blocked());
        mac::show("Filewirl", "Not delivered.");
    }
    #[test]
    fn preferences_persist() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notifications.json");
        let state = Notifications::load(path.clone());
        let mut stored = state.stored.lock().unwrap();
        stored.preferences.batch = false;
        state.save(&stored).unwrap();
        assert!(
            !Notifications::load(path)
                .stored
                .lock()
                .unwrap()
                .preferences
                .batch
        );
    }
}
