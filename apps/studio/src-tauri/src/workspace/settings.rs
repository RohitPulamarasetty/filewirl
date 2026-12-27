//! The default output folder and the clean-up of temporary files. The page
//! holds a token for the folder, never its path.
use super::*;
use std::time::SystemTime;

/// Remembers the folder in `output.json`. A missing or damaged file means new
/// files go beside the originals, as before.
#[derive(Default)]
pub struct OutputPreference {
    file: Option<PathBuf>,
}

impl OutputPreference {
    pub fn load(file: PathBuf) -> Self {
        Self { file: Some(file) }
    }
    fn folder(&self) -> Option<PathBuf> {
        let bytes = std::fs::read(self.file.as_ref()?).ok()?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        value.get("folder")?.as_str().map(PathBuf::from)
    }
    fn save(&self, folder: Option<&std::path::Path>) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let parent = file.parent().ok_or("No settings folder.")?;
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        staged
            .write_all(
                serde_json::json!({ "folder": folder })
                    .to_string()
                    .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        staged.persist(file).map_err(|e| e.error.to_string())?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct DefaultFolder {
    folder: Option<Destination>,
    /// Name of a saved folder that is no longer there.
    missing: Option<String>,
}

impl Inner {
    /// The token for `directory`, issuing one the first time. Earlier tokens
    /// stay valid, so a tool that already shows a folder can still use it.
    fn grant_default(&mut self, directory: PathBuf) -> Result<Destination, String> {
        let folder = destination(directory)?;
        self.granted.retain(|g| g.directory.is_dir());
        if let Some(known) = self
            .granted
            .iter()
            .find(|g| g.directory == folder.directory)
        {
            return Ok(known.clone());
        }
        self.granted.push(folder.clone());
        Ok(folder)
    }
}

fn current(state: &Workspace, preference: &OutputPreference) -> DefaultFolder {
    let Some(path) = preference.folder() else {
        return DefaultFolder {
            folder: None,
            missing: None,
        };
    };
    match state.inner.lock().unwrap().grant_default(path.clone()) {
        Ok(folder) => DefaultFolder {
            folder: Some(folder),
            missing: None,
        },
        Err(_) => DefaultFolder {
            folder: None,
            missing: Some(
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Selected folder".into()),
            ),
        },
    }
}

#[tauri::command]
pub(super) fn default_folder_get(
    state: State<'_, Workspace>,
    preference: State<'_, OutputPreference>,
) -> DefaultFolder {
    current(&state, &preference)
}

#[tauri::command]
pub(super) async fn default_folder_choose(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    preference: State<'_, OutputPreference>,
) -> Result<DefaultFolder, String> {
    if state.choosing.swap(true, Ordering::AcqRel) {
        return Err("A chooser is already open.".into());
    }
    struct Reset<'a>(&'a AtomicBool);
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let _reset = Reset(&state.choosing);
    let picked =
        tauri::async_runtime::spawn_blocking(move || studio_picker(&app).blocking_pick_folder())
            .await
            .map_err(|e| e.to_string())?;
    if let Some(path) = picked {
        let folder = destination(path.into_path().map_err(|e| e.to_string())?)?;
        preference.save(Some(&folder.directory))?;
    }
    Ok(current(&state, &preference))
}

#[tauri::command]
pub(super) fn default_folder_clear(preference: State<'_, OutputPreference>) -> Result<(), String> {
    preference.save(None)
}

/// Prefixes Filewirl gives what it puts in the system temporary folder.
const TEMPORARY: [&str; 12] = [
    "filewirl-edit-preview-",
    "filewirl-document-pages-",
    "filewirl-audio-",
    "filewirl-subs-",
    "filewirl-cancel-",
    "filewirl-video-",
    "filewirl-sound-",
    "filewirl-open-",
    "filewirl-check-",
    "filewirl-still-",
    "filewirl-speed-",
    "filewirl-mix-",
];
/// Names from before owners were recorded are left alone until they are this old.
const IN_USE: Duration = Duration::from_secs(60 * 60);

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Cleared {
    items: usize,
    bytes: u64,
}

/// Size and newest change of a file or folder. Links are not followed.
fn measure(path: &std::path::Path, depth: u8) -> Option<(u64, SystemTime)> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let mut bytes = if meta.is_file() { meta.len() } else { 0 };
    let mut newest = meta.modified().ok()?;
    if meta.is_dir() && depth < 4 {
        for entry in std::fs::read_dir(path).ok()?.flatten() {
            if let Some((size, changed)) = measure(&entry.path(), depth + 1) {
                bytes += size;
                newest = newest.max(changed);
            }
        }
    }
    Some((bytes, newest))
}

/// Whether a process still runs. Anything uncertain counts as running.
#[cfg(unix)]
fn running(process: u32) -> bool {
    let Ok(id) = libc::pid_t::try_from(process) else {
        return true;
    };
    // SAFETY: signal 0 delivers nothing; it only asks whether the process exists.
    id <= 0
        || unsafe { libc::kill(id, 0) } == 0
        || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}
#[cfg(windows)]
fn running(process: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the handle is only closed, and only when one was returned.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return GetLastError() != ERROR_INVALID_PARAMETER;
        }
        CloseHandle(handle);
    }
    true
}

/// Removes what an interrupted job left in `folder`. Only Filewirl's own
/// names, untouched for an hour and whose process has ended; never a link or
/// anything beside your files.
fn sweep(folder: &std::path::Path, now: SystemTime) -> Cleared {
    let mut cleared = Cleared::default();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return cleared;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() || !TEMPORARY.iter().any(|p| name.starts_with(p)) {
            continue;
        }
        if filewirl_core::scratch::temporary_owner(&name).is_some_and(running) {
            continue;
        }
        let path = entry.path();
        let Some((bytes, newest)) = measure(&path, 0) else {
            continue;
        };
        if now.duration_since(newest).is_ok_and(|age| age >= IN_USE) {
            let removed = if kind.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            if removed.is_ok() {
                cleared.items += 1;
                cleared.bytes += bytes;
            }
        }
    }
    cleared
}

#[tauri::command]
pub(super) async fn temporary_clear(state: State<'_, Workspace>) -> Result<Cleared, String> {
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    tauri::async_runtime::spawn_blocking(|| sweep(&std::env::temp_dir(), SystemTime::now()))
        .await
        .map_err(|_| "Temporary files could not be cleared.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_folder_persists_and_its_earlier_tokens_stay_valid() {
        let data = tempfile::tempdir().unwrap();
        let chosen = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let file = data.path().join("new").join("output.json");
        assert!(OutputPreference::load(file.clone()).folder().is_none());
        let stored = OutputPreference::load(file.clone());
        stored.save(Some(chosen.path())).unwrap();
        assert_eq!(
            OutputPreference::load(file.clone()).folder().as_deref(),
            Some(chosen.path())
        );
        let mut inner = Inner::default();
        let first = inner.grant_default(chosen.path().into()).unwrap();
        assert_eq!(
            inner.grant_default(chosen.path().into()).unwrap().id,
            first.id
        );
        let second = inner.grant_default(other.path().into()).unwrap();
        for token in [&first, &second] {
            assert_eq!(
                inner.output_directory(Some(&token.id)).unwrap(),
                Some(token.directory.clone())
            );
        }
        stored.save(None).unwrap();
        assert!(OutputPreference::load(file.clone()).folder().is_none());
        std::fs::write(&file, b"not json").unwrap();
        assert!(OutputPreference::load(file).folder().is_none());
    }

    /// A name the engine or Studio starts using has to be cleaned up as well.
    #[test]
    fn every_temporary_name_is_cleaned_up() {
        fn walk(folder: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    // A name without its owner could be removed under a running job.
                    let bare = concat!(".prefix(\"", "filewirl-");
                    assert!(!text.contains(bare), "{}", path.display());
                    let names = text.split(concat!("temporary_", "prefix(\"")).skip(1);
                    found.extend(
                        names
                            .filter_map(|rest| rest.split('"').next())
                            .map(|name| format!("filewirl-{name}-")),
                    );
                }
            }
        }
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = Vec::new();
        walk(&here.join("src"), &mut found);
        walk(&here.join("../../../crates/core/src"), &mut found);
        assert!(found.len() > 8, "{found:?}");
        found.retain(|name| !TEMPORARY.contains(&name.as_str()));
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn clearing_takes_only_old_filewirl_entries() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path();
        std::fs::create_dir(path.join("filewirl-audio-old")).unwrap();
        std::fs::write(path.join("filewirl-audio-old/a.wav"), [0; 10]).unwrap();
        std::fs::write(path.join("filewirl-cancel-1"), b"x").unwrap();
        std::fs::write(path.join("someone-else"), b"keep").unwrap();
        std::fs::write(path.join("filewirl-photo.jpg"), b"keep").unwrap();
        // A job of a running process keeps its files, however old they are.
        let mine = format!("{}x.caf", filewirl_core::scratch::temporary_prefix("audio"));
        std::fs::write(path.join(&mine), b"in use").unwrap();
        let now = SystemTime::now();
        assert_eq!(sweep(path, now), Cleared::default());
        assert_eq!(
            sweep(path, now + IN_USE + Duration::from_secs(5)),
            Cleared {
                items: 2,
                bytes: 11
            }
        );
        assert!(path.join(&mine).exists());
        assert!(path.join("someone-else").exists());
        assert!(path.join("filewirl-photo.jpg").exists());
        assert!(!path.join("filewirl-audio-old").exists());
    }
}
