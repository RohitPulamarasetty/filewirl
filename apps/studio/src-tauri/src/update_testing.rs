//! Drives a packaged build through a real upgrade, for CI only.
//!
//! Compiled only with the `update-testing` feature, which `build.rs` refuses
//! unless the build's version says it is an update test. The feed, public key
//! and trace folder are fixed when such a build is compiled; nothing here is
//! ever read from the environment of a running app.
use crate::updates::current_version;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub const RELEASES_API: &str = env!("FILEWIRL_TEST_FEED");
pub const PUBLIC_KEY: &str = include_str!(env!("FILEWIRL_TEST_PUBKEY_FILE"));
const TRACE_DIR: &str = env!("FILEWIRL_TEST_TRACE_DIR");

/// Downloads may also come from the loopback server that serves the feed.
pub fn allowed_url(url: &str) -> bool {
    let origin = RELEASES_API
        .rsplit_once('/')
        .map_or("", |(origin, _)| origin);
    origin.starts_with("http://127.0.0.1:")
        && url
            .strip_prefix(origin)
            .is_some_and(|rest| rest.starts_with('/') && !rest.contains(".."))
}

fn trace_file() -> PathBuf {
    PathBuf::from(TRACE_DIR).join("trace.log")
}

pub fn trace(line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(trace_file())
    {
        let _ = writeln!(file, "{} {line}", current_version());
    }
}

fn eval(app: &AppHandle, script: &str) -> Option<String> {
    let window = app.get_webview_window("studio")?;
    let (send, receive) = mpsc::channel();
    window
        .eval_with_callback(script, move |value| {
            let _ = send.send(value);
        })
        .ok()?;
    receive.recv_timeout(Duration::from_secs(20)).ok()
}

/// Waits for the native update commands to report how the run ended.
fn outcome(from: usize) {
    let end = Instant::now() + Duration::from_secs(120);
    while Instant::now() < end {
        let text = std::fs::read_to_string(trace_file()).unwrap_or_default();
        if text.get(from..).is_some_and(|t| t.contains(" outcome ")) {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    trace("timeout");
}

/// The old build turns on automatic updates and lets the real interface do the
/// rest; the new build reports what survived. Both then quit or restart.
pub fn start(app: AppHandle, failed_before: bool) {
    trace("start");
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        let action =
            std::fs::read_to_string(PathBuf::from(TRACE_DIR).join("action")).unwrap_or_default();
        if failed_before {
            trace("failed-install-reported");
        } else if current_version().ends_with("updatetest.1") {
            let from = std::fs::metadata(trace_file()).map_or(0, |m| m.len() as usize);
            eval(
                &app,
                "localStorage.setItem('filewirl-welcomed-v1','yes');\
                 localStorage.setItem('filewirl-update-mode','auto');\
                 localStorage.setItem('filewirl-update-test','kept');\
                 localStorage.removeItem('filewirl-update-last');\
                 setTimeout(() => location.reload(), 100); 'seeded'",
            );
            outcome(from);
            // Let the webview write its storage before the process ends.
            std::thread::sleep(Duration::from_secs(5));
            if action.trim() == "restart" {
                eval(
                    &app,
                    "window.__TAURI_INTERNALS__.invoke('install_update'); 'asked'",
                );
                return;
            }
        } else {
            let kept = eval(
                &app,
                "[localStorage.getItem('filewirl-update-test'), localStorage.getItem('filewirl-update-mode')].join(',')",
            );
            trace(&format!("settings {}", kept.unwrap_or_default()));
        }
        // Quit, as the tray menu does: closing the window would only hide it
        // where there is a tray.
        app.exit(0);
    });
}
