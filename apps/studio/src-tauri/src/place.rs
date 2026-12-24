//! Where the Studio window was and how large, kept for the next start.

use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};
use tauri::{LogicalPosition, LogicalSize, WebviewWindow, Window};

/// In logical pixels, so a move to another display keeps the apparent size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    #[serde(default)]
    maximized: bool,
}

/// A display's usable area in the same pixels.
#[derive(Clone, Copy, Debug)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

const SMALLEST: (f64, f64) = (360.0, 480.0);

/// The remembered frame made to fit a display that is connected now, or nothing
/// when its title bar would be out of reach: the usual place is better then.
fn fitted(frame: Frame, areas: &[Area]) -> Option<Frame> {
    let numbers = [frame.x, frame.y, frame.width, frame.height];
    if numbers.iter().any(|n| !n.is_finite()) {
        return None;
    }
    let area = areas.iter().find(|a| {
        let across = (frame.x + frame.width).min(a.x + a.width) - frame.x.max(a.x);
        across >= 120.0 && frame.y >= a.y - 1.0 && frame.y <= a.y + a.height - 60.0
    })?;
    Some(Frame {
        width: frame.width.clamp(SMALLEST.0, area.width.max(SMALLEST.0)),
        height: frame.height.clamp(SMALLEST.1, area.height.max(SMALLEST.1)),
        ..frame
    })
}

pub struct Place {
    file: PathBuf,
    frame: Mutex<Option<Frame>>,
}

impl Place {
    /// Reads `window.json`; a missing or damaged file means the usual place.
    pub fn new(file: PathBuf) -> Self {
        let frame = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            frame: Mutex::new(frame),
        }
    }

    pub fn restore(&self, window: &WebviewWindow) {
        let Some(frame) = *self.frame.lock().unwrap() else {
            return;
        };
        let areas: Vec<Area> = window
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(|m| {
                let scale = m.scale_factor();
                let (at, size) = (m.position(), m.size());
                Area {
                    x: f64::from(at.x) / scale,
                    y: f64::from(at.y) / scale,
                    width: f64::from(size.width) / scale,
                    height: f64::from(size.height) / scale,
                }
            })
            .collect();
        if let Some(frame) = fitted(frame, &areas) {
            let _ = window.set_size(LogicalSize::new(frame.width, frame.height));
            let _ = window.set_position(LogicalPosition::new(frame.x, frame.y));
            if frame.maximized {
                let _ = window.maximize();
            }
        }
    }

    /// Called while the window moves; only written when it closes.
    pub fn note(&self, window: &Window) {
        // A minimised or full-screen window has a size nobody chose.
        if window.is_minimized().unwrap_or(false)
            || window.is_fullscreen().unwrap_or(false)
            || !window.is_visible().unwrap_or(false)
        {
            return;
        }
        let mut kept = self.frame.lock().unwrap();
        if window.is_maximized().unwrap_or(false) {
            // The size to go back to stays known.
            if let Some(frame) = kept.as_mut() {
                frame.maximized = true;
            }
            return;
        }
        let (Ok(at), Ok(size), Ok(scale)) = (
            window.outer_position(),
            window.inner_size(),
            window.scale_factor(),
        ) else {
            return;
        };
        let (at, size) = (at.to_logical::<f64>(scale), size.to_logical::<f64>(scale));
        *kept = Some(Frame {
            x: at.x,
            y: at.y,
            width: size.width,
            height: size.height,
            maximized: false,
        });
    }

    pub fn save(&self) {
        let Some(frame) = *self.frame.lock().unwrap() else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec(&frame) else {
            return;
        };
        // Losing this file costs nothing but the place, so a failure stays quiet.
        let temporary = self.file.with_extension("json.tmp");
        if let Some(parent) = self.file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&temporary, bytes)
            .and_then(|()| std::fs::rename(&temporary, &self.file));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1470.0,
        height: 956.0,
    };
    const BESIDE: Area = Area {
        x: 1470.0,
        y: -200.0,
        width: 2560.0,
        height: 1440.0,
    };
    fn at(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn a_place_on_a_connected_display_is_kept() {
        assert_eq!(
            fitted(at(40.0, 60.0, 1200.0, 800.0), &[LAPTOP]),
            Some(at(40.0, 60.0, 1200.0, 800.0))
        );
        assert_eq!(
            fitted(at(2000.0, -100.0, 1800.0, 1200.0), &[LAPTOP, BESIDE]),
            Some(at(2000.0, -100.0, 1800.0, 1200.0))
        );
    }

    #[test]
    fn a_place_on_a_display_that_is_gone_is_not_used() {
        assert_eq!(fitted(at(2000.0, 100.0, 1200.0, 800.0), &[LAPTOP]), None);
        assert_eq!(fitted(at(-1190.0, 100.0, 1200.0, 800.0), &[LAPTOP]), None);
        assert_eq!(fitted(at(100.0, 940.0, 1200.0, 800.0), &[LAPTOP]), None);
        assert_eq!(fitted(at(100.0, -50.0, 1200.0, 800.0), &[LAPTOP]), None);
        assert_eq!(fitted(at(100.0, 50.0, 1200.0, 800.0), &[]), None);
    }

    #[test]
    fn a_size_larger_than_the_display_or_unusably_small_is_corrected() {
        assert_eq!(
            fitted(at(0.0, 0.0, 3000.0, 2000.0), &[LAPTOP]),
            Some(at(0.0, 0.0, 1470.0, 956.0))
        );
        assert_eq!(
            fitted(at(0.0, 0.0, 200.0, 10.0), &[LAPTOP]),
            Some(at(0.0, 0.0, 360.0, 480.0))
        );
        assert_eq!(fitted(at(f64::NAN, 0.0, 800.0, 600.0), &[LAPTOP]), None);
    }

    #[test]
    fn a_damaged_file_means_the_usual_place() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("window.json");
        std::fs::write(&file, b"{not json").unwrap();
        assert_eq!(*Place::new(file.clone()).frame.lock().unwrap(), None);
        let place = Place::new(file.clone());
        *place.frame.lock().unwrap() = Some(at(1.0, 2.0, 900.0, 700.0));
        place.save();
        assert_eq!(
            *Place::new(file).frame.lock().unwrap(),
            Some(at(1.0, 2.0, 900.0, 700.0))
        );
    }
}
