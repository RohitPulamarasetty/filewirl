//! Desktop notifications on Windows and Linux: finished, failed and update
//! available, each switchable, and only while no Filewirl window is in front.
//! They never contain file names or paths. The macOS Wirl host has its own.
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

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
        std::fs::write(path, serde_json::to_vec(stored).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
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
    !cfg!(target_os = "macos")
}

fn in_front(app: &AppHandle) -> bool {
    app.webview_windows()
        .values()
        .any(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

fn show(app: &AppHandle, title: &str, body: &str) {
    if supported() && !in_front(app) {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

pub fn finished(app: &AppHandle, made: usize, failed: usize, cancelled: bool) {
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
    preferences: Preferences,
}

#[tauri::command]
pub fn notification_get(state: State<'_, Notifications>) -> NotificationSettings {
    NotificationSettings {
        supported: supported(),
        preferences: state.stored.lock().unwrap().preferences,
    }
}

#[tauri::command]
pub fn notification_set(
    state: State<'_, Notifications>,
    preferences: Preferences,
) -> Result<(), String> {
    let mut stored = state.stored.lock().unwrap();
    stored.preferences = preferences;
    state.save(&stored)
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
