//! Private, local activity history.
//!
//! Entries live in one JSON file inside the app's data directory and never
//! leave the computer. Host paths stay in this native store: the renderer
//! receives names, sizes and availability, and acts on entries by id.
//! Removing an entry never touches the processed files themselves.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Upper bound that keeps the file small even with history enabled for years.
pub const LIMIT: usize = 500;
const VERSION: u32 = 1;
const DAY_MS: u64 = 86_400_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StoredOutput {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct StoredEntry {
    pub id: String,
    pub at_ms: u64,
    pub operation: String,
    pub title: String,
    pub files: u32,
    pub failed: u32,
    pub cancelled: bool,
    pub input_formats: Vec<String>,
    pub output_formats: Vec<String>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub outputs: Vec<StoredOutput>,
    #[serde(default)]
    pub settings: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Store {
    version: u32,
    enabled: bool,
    /// Zero keeps entries until the size limit.
    retention_days: u32,
    entries: Vec<StoredEntry>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: VERSION,
            enabled: true,
            retention_days: 90,
            entries: Vec::new(),
        }
    }
}

#[derive(Serialize, Debug)]
pub struct OutputView {
    pub name: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub available: bool,
}
#[derive(Serialize, Debug)]
pub struct EntryView {
    pub id: String,
    pub at_ms: u64,
    pub operation: String,
    pub title: String,
    pub files: u32,
    pub failed: u32,
    pub cancelled: bool,
    pub input_formats: Vec<String>,
    pub output_formats: Vec<String>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub folder: Option<String>,
    pub outputs: Vec<OutputView>,
    pub settings: Option<serde_json::Value>,
}
#[derive(Serialize, Debug)]
pub struct HistoryView {
    pub enabled: bool,
    pub retention_days: u32,
    pub available: bool,
    /// Older history files that could not be read and were kept. Clearing removes them.
    pub set_aside: usize,
    pub entries: Vec<EntryView>,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct History {
    /// `None` disables persistence (smoke runs, or no data directory).
    path: Option<PathBuf>,
    store: Mutex<Store>,
}

impl History {
    pub fn disabled() -> Self {
        Self {
            path: None,
            store: Mutex::new(Store {
                enabled: false,
                ..Store::default()
            }),
        }
    }

    pub fn load(path: PathBuf) -> Self {
        let store = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Store>(&bytes) {
                Ok(store) if store.version <= VERSION => store,
                _ => {
                    // Keep an unreadable file for inspection instead of
                    // silently replacing it.
                    let aside = path.with_extension(format!("unreadable-{}.json", now_ms()));
                    let _ = fs::rename(&path, aside);
                    Store::default()
                }
            },
            Err(_) => Store::default(),
        };
        let history = Self {
            path: Some(path),
            store: Mutex::new(store),
        };
        // Entries past their time leave the file as well as the list.
        let _ = history.change(|_| {});
        history
    }

    /// Files [`Self::load`] kept because it could not read them.
    fn set_aside(&self) -> Vec<PathBuf> {
        let Some(folder) = self.path.as_ref().and_then(|p| p.parent()) else {
            return Vec::new();
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_prefix("history.unreadable-")
                    .and_then(|rest| rest.strip_suffix(".json"))
                    .is_some_and(|ms| !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit()))
            })
            .map(|e| e.path())
            .collect()
    }

    /// Applies a change once it is saved. When saving fails, nothing changes.
    fn change(&self, edit: impl FnOnce(&mut Store)) -> Result<(), String> {
        let mut store = self.store.lock().unwrap();
        let mut next = store.clone();
        edit(&mut next);
        Self::prune(&mut next, now_ms());
        let same = next.entries == store.entries
            && (next.enabled, next.retention_days) == (store.enabled, store.retention_days);
        if !same {
            self.save(&next).map_err(|e| {
                format!("History could not be saved, so nothing was changed. ({e})")
            })?;
            *store = next;
        }
        Ok(())
    }

    fn save(&self, store: &Store) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let folder = path.parent().ok_or("History has no folder.")?;
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec(store).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.error.to_string())?;
        Ok(())
    }

    fn prune(store: &mut Store, now: u64) {
        if store.retention_days > 0 {
            let oldest = now.saturating_sub(store.retention_days as u64 * DAY_MS);
            store.entries.retain(|e| e.at_ms >= oldest);
        }
        store.entries.truncate(LIMIT);
    }

    pub fn view(&self) -> HistoryView {
        // If the file can't be written now, the next look tries again.
        let _ = self.change(|_| {});
        let mut store = self.store.lock().unwrap().clone();
        Self::prune(&mut store, now_ms());
        HistoryView {
            set_aside: self.set_aside().len(),
            enabled: store.enabled,
            retention_days: store.retention_days,
            available: self.path.is_some(),
            entries: store.entries.iter().map(entry_view).collect(),
        }
    }

    /// Records a finished operation at the front. Returns false when disabled.
    pub fn record(&self, mut entry: StoredEntry) -> Result<bool, String> {
        if self.path.is_none() || !self.store.lock().unwrap().enabled {
            return Ok(false);
        }
        entry.at_ms = entry.at_ms.max(1);
        self.change(|store| store.entries.insert(0, entry))
            .map(|_| true)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        self.change(|store| store.entries.retain(|e| e.id != id))
    }

    pub fn clear(&self) -> Result<(), String> {
        self.change(|store| store.entries.clear())?;
        for file in self.set_aside() {
            fs::remove_file(file)
                .map_err(|e| format!("An older history file could not be removed. ({e})"))?;
        }
        Ok(())
    }

    pub fn configure(&self, enabled: bool, retention_days: u32) -> Result<(), String> {
        if ![0, 7, 30, 90, 365].contains(&retention_days) {
            return Err("Choose a supported history period.".into());
        }
        if self.path.is_none() {
            return Err("History can’t be kept, because its folder isn’t available.".into());
        }
        self.change(|store| {
            store.enabled = enabled;
            store.retention_days = retention_days;
        })
    }

    pub fn output_path(&self, id: &str, index: usize) -> Result<PathBuf, String> {
        let store = self.store.lock().unwrap();
        let entry = store
            .entries
            .iter()
            .find(|e| e.id == id)
            .ok_or("This history entry was removed.")?;
        entry
            .outputs
            .get(index)
            .map(|o| o.path.clone())
            .ok_or_else(|| "This history entry has no saved file.".into())
    }
}

fn folder_name(path: &Path) -> Option<String> {
    path.parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
}

fn entry_view(entry: &StoredEntry) -> EntryView {
    EntryView {
        id: entry.id.clone(),
        at_ms: entry.at_ms,
        operation: entry.operation.clone(),
        title: entry.title.clone(),
        files: entry.files,
        failed: entry.failed,
        cancelled: entry.cancelled,
        input_formats: entry.input_formats.clone(),
        output_formats: entry.output_formats.clone(),
        input_bytes: entry.input_bytes,
        output_bytes: entry.output_bytes,
        folder: entry.outputs.first().and_then(|o| folder_name(&o.path)),
        outputs: entry
            .outputs
            .iter()
            .map(|o| OutputView {
                name: o.name.clone(),
                bytes: o.bytes,
                width: o.width,
                height: o.height,
                available: o.path.exists(),
            })
            .collect(),
        settings: entry.settings.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, at_ms: u64, path: PathBuf) -> StoredEntry {
        StoredEntry {
            id: id.into(),
            at_ms,
            operation: "compress".into(),
            title: "Compress images".into(),
            files: 1,
            failed: 0,
            cancelled: false,
            input_formats: vec!["png".into()],
            output_formats: vec!["webp".into()],
            input_bytes: 2000,
            output_bytes: 500,
            outputs: vec![StoredOutput {
                name: "a.webp".into(),
                path,
                bytes: 500,
                width: 4,
                height: 4,
            }],
            settings: None,
        }
    }

    #[test]
    fn records_persist_without_exposing_paths_and_removal_keeps_files() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path().join("out").join("a.webp");
        fs::create_dir_all(output.parent().unwrap()).unwrap();
        fs::write(&output, b"x").unwrap();
        let file = dir.path().join("data").join("history.json");
        let history = History::load(file.clone());
        assert!(
            history
                .record(entry("one", now_ms(), output.clone()))
                .unwrap()
        );
        let reloaded = History::load(file.clone());
        let view = reloaded.view();
        assert_eq!(view.entries.len(), 1);
        assert_eq!(view.entries[0].folder.as_deref(), Some("out"));
        assert!(view.entries[0].outputs[0].available);
        let json = serde_json::to_string(&view).unwrap();
        assert!(
            !json.contains(dir.path().to_str().unwrap()),
            "view leaks a host path"
        );
        assert_eq!(reloaded.output_path("one", 0).unwrap(), output);
        reloaded.remove("one").unwrap();
        assert!(output.exists(), "removing history must not delete outputs");
        assert!(History::load(file).view().entries.is_empty());
    }

    #[test]
    fn disabled_history_records_nothing_and_clear_is_persisted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.json");
        let history = History::load(file.clone());
        history
            .record(entry("a", now_ms(), dir.path().join("missing")))
            .unwrap();
        history.configure(false, 30).unwrap();
        assert!(
            !history
                .record(entry("b", now_ms(), dir.path().join("x")))
                .unwrap()
        );
        let view = History::load(file.clone()).view();
        assert!(!view.enabled);
        assert_eq!(view.retention_days, 30);
        assert_eq!(view.entries.len(), 1);
        assert!(!view.entries[0].outputs[0].available);
        history.clear().unwrap();
        assert!(History::load(file).view().entries.is_empty());
        assert!(history.configure(true, 12).is_err());
    }

    #[test]
    fn retention_and_limit_prune_old_entries() {
        let dir = tempfile::tempdir().unwrap();
        let history = History::load(dir.path().join("history.json"));
        history.configure(true, 7).unwrap();
        history
            .record(entry("old", now_ms() - 8 * DAY_MS, dir.path().into()))
            .unwrap();
        assert!(history.view().entries.is_empty());
        history.configure(true, 0).unwrap();
        for i in 0..LIMIT + 5 {
            history
                .record(entry(&i.to_string(), now_ms(), dir.path().into()))
                .unwrap();
        }
        let view = history.view();
        assert_eq!(view.entries.len(), LIMIT);
        assert_eq!(view.entries[0].id, (LIMIT + 4).to_string());
    }

    #[test]
    fn unreadable_store_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.json");
        fs::write(&file, b"{not json").unwrap();
        let history = History::load(file.clone());
        assert!(history.view().entries.is_empty());
        assert!(!file.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        // It can hold names and paths, so it is mentioned and Clear removes it.
        assert_eq!(history.view().set_aside, 1);
        fs::write(dir.path().join("history.unreadable-mine.json"), b"keep").unwrap();
        history.clear().unwrap();
        assert_eq!(history.view().set_aside, 0);
        assert!(dir.path().join("history.unreadable-mine.json").exists());
    }

    #[test]
    fn expired_entries_leave_the_file_without_another_change() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.json");
        let store = Store {
            retention_days: 7,
            entries: vec![
                entry("new", now_ms(), "x".into()),
                entry("expired", now_ms() - 8 * DAY_MS, "x".into()),
            ],
            ..Store::default()
        };
        fs::write(&file, serde_json::to_vec(&store).unwrap()).unwrap();
        let history = History::load(file.clone());
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"new\"") && !text.contains("expired"));
        assert_eq!(history.view().entries.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_change_that_cannot_be_saved_does_not_look_done() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let history = History::load(dir.path().join("history.json"));
        history.record(entry("a", now_ms(), "x".into())).unwrap();
        let lock =
            |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
        lock(0o500);
        // Root ignores the permission, and then there is nothing to test.
        if tempfile::NamedTempFile::new_in(dir.path()).is_ok() {
            lock(0o700);
            return;
        }
        let failed = [
            history.remove("a").is_err(),
            history.clear().is_err(),
            history.configure(false, 7).is_err(),
            history.record(entry("b", now_ms(), "x".into())).is_err(),
        ];
        let view = history.view();
        lock(0o700);
        assert_eq!(failed, [true; 4]);
        assert!(view.enabled);
        assert_eq!((view.retention_days, view.entries.len()), (90, 1));
    }

    #[test]
    fn smoke_history_is_never_persisted() {
        let history = History::disabled();
        assert!(
            !history
                .record(entry("a", now_ms(), PathBuf::from("x")))
                .unwrap()
        );
        assert!(!history.view().available);
        assert!(history.configure(true, 30).is_err());
    }
}
