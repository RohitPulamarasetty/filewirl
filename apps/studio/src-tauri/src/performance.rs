//! The person's performance preference and the limits it produces.

use filewirl_core::resources::{PerformanceMode, ProcessingPlan, SystemResources, plan};
use serde::Serialize;
use std::{path::PathBuf, sync::Mutex};
use tauri::State;

const MIB: u64 = 1024 * 1024;

pub struct Performance {
    file: Option<PathBuf>,
    mode: Mutex<PerformanceMode>,
}

impl Performance {
    /// Reads `performance.json`; a missing or damaged file means Automatic.
    pub fn load(file: PathBuf) -> Self {
        let mode = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|value| value.get("mode").cloned())
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default();
        Self {
            file: Some(file),
            mode: Mutex::new(mode),
        }
    }
    /// For smoke runs, which never read or write the person's settings.
    pub fn disabled() -> Self {
        Self {
            file: None,
            mode: Mutex::new(PerformanceMode::Automatic),
        }
    }
    pub fn mode(&self) -> PerformanceMode {
        *self.mode.lock().unwrap()
    }
    pub fn plan(&self, per_job_memory: u64) -> ProcessingPlan {
        plan(self.mode(), SystemResources::detect(), per_job_memory)
    }
    fn save(&self, mode: PerformanceMode) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let temporary = file.with_extension("json.tmp");
        std::fs::write(&temporary, serde_json::json!({ "mode": mode }).to_string())
            .and_then(|()| std::fs::rename(&temporary, file))
            .map_err(|e| e.to_string())
    }
}

/// Peak memory one worker may need for an image of this size: the decoded
/// pixels, one working copy and the encoder's buffers, plus a fixed overhead.
pub fn image_memory_estimate(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height) * 4 * 3 + 64 * MIB
}

#[derive(Serialize)]
pub struct PerformanceView {
    mode: PerformanceMode,
    workers: usize,
    preview_edge: u32,
    cpus: usize,
    total_memory: Option<u64>,
    available_memory: Option<u64>,
}

fn view(state: &Performance) -> PerformanceView {
    let system = SystemResources::detect();
    let mode = state.mode();
    // Shown for a typical 12-megapixel photograph.
    let shown = plan(mode, system, image_memory_estimate(4000, 3000));
    PerformanceView {
        mode,
        workers: shown.workers,
        preview_edge: shown.preview_edge,
        cpus: system.cpus,
        total_memory: system.total_memory,
        available_memory: system.available_memory,
    }
}

#[tauri::command]
pub fn performance_get(state: State<'_, Performance>) -> PerformanceView {
    view(&state)
}

#[tauri::command]
pub fn performance_set(
    state: State<'_, Performance>,
    mode: PerformanceMode,
) -> Result<PerformanceView, String> {
    state.save(mode)?;
    *state.mode.lock().unwrap() = mode;
    Ok(view(&state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_round_trips_and_damaged_files_fall_back_to_automatic() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data").join("performance.json");
        let stored = Performance::load(file.clone());
        assert_eq!(stored.mode(), PerformanceMode::Automatic);
        stored.save(PerformanceMode::ResourceSaver).unwrap();
        assert_eq!(
            Performance::load(file.clone()).mode(),
            PerformanceMode::ResourceSaver
        );
        std::fs::write(&file, b"{ not json").unwrap();
        assert_eq!(Performance::load(file).mode(), PerformanceMode::Automatic);
    }

    #[test]
    fn disabled_preferences_never_touch_disk() {
        let off = Performance::disabled();
        off.save(PerformanceMode::MaxPerformance).unwrap();
        assert!(off.file.is_none());
    }

    #[test]
    fn estimate_grows_with_pixels() {
        assert!(image_memory_estimate(8000, 6000) > image_memory_estimate(1000, 1000));
        assert!(image_memory_estimate(1, 1) >= 64 * MIB);
    }
}
