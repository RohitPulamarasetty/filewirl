//! The real engine for tests that run jobs. `FILEWIRL_TEST_ENGINE_DIR` is a
//! folder holding `filewirl-engine` and `filewirl-media`.
use std::path::PathBuf;

/// The engine and media engine go beside this test program, the only place the
/// host looks for them. Tests run side by side in one process, so the first one
/// installs them and the others wait for it.
pub(super) fn install_engine() -> bool {
    static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INSTALLED.get_or_init(copy_engine)
}

fn copy_engine() -> bool {
    let Some(from) = std::env::var_os("FILEWIRL_TEST_ENGINE_DIR").map(PathBuf::from) else {
        eprintln!("FILEWIRL_TEST_ENGINE_DIR is not set: no jobs were run.");
        return false;
    };
    let beside = std::env::current_exe().unwrap();
    for name in ["filewirl-engine", "filewirl-media"] {
        let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let to = beside.with_file_name(&name);
        let staged = beside.with_file_name(format!("{name}.{}", std::process::id()));
        std::fs::copy(from.join(&name), &staged).unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::rename(staged, to).unwrap();
    }
    true
}

/// Whether a job was refused for a format the published Linux package leaves
/// to an installed FFmpeg. With FFmpeg there, no refusal counts.
pub(super) fn asks_for_ffmpeg(message: &str) -> bool {
    let installed = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join("ffmpeg").is_file()));
    cfg!(target_os = "linux") && !installed && message.to_lowercase().contains("install ffmpeg")
}
