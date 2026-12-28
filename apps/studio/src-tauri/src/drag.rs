//! Windows and Linux: hold Shift while dragging files and Wirl opens under the
//! pointer, as on the Mac.
//!
//! No system lets a program read what another one is dragging. This only
//! notices that a drag is going on: is the main button down, is Shift down,
//! has a drag begun? The wheel is then placed under the pointer, and the
//! system hands it the files the ordinary way, as a drop target. Nothing is
//! intercepted, no key other than Shift is looked at and nothing is recorded.
//!
//! On the Mac the menu bar app does this, so here only the tests use most of it.
#![cfg_attr(target_os = "macos", allow(dead_code))]
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    #[default]
    Shift,
    Automatic,
}

impl Mode {
    fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::Shift,
            2 => Self::Automatic,
            _ => Self::Off,
        }
    }
    fn accepts(self, shift: bool) -> bool {
        self == Self::Automatic || (self == Self::Shift && shift)
    }
}

/// What the input devices are doing right now.
#[derive(Debug, Clone, Copy, Default)]
struct Moment {
    pressed: bool,
    shift: bool,
    /// Something is being dragged, as far as can be told from outside.
    dragging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    Begin,
    /// True when the button was let go, which may also be a drop on the wheel.
    End(bool),
}

/// One press of the button, from outside. The same rules as the Mac's
/// `DragMonitor`: Shift may come before or after the drag starts, and letting
/// go of it puts the wheel away.
#[derive(Default)]
struct Gesture {
    active: bool,
}

impl Gesture {
    fn step(&mut self, mode: Mode, now: Moment) -> Option<Signal> {
        if !now.pressed || !mode.accepts(now.shift) {
            return std::mem::take(&mut self.active).then_some(Signal::End(!now.pressed));
        }
        let begins = now.dragging && !self.active;
        self.active |= begins;
        begins.then_some(Signal::Begin)
    }
}

/// Finds a pointer that rests while the wheel waits for its files, and says
/// which way to move it by one pixel. A pointer in motion is left alone.
#[cfg(any(target_os = "linux", test))]
#[derive(Default)]
struct Rest {
    at: (i32, i32),
    looks: u32,
    /// How far it was moved and not yet put back.
    away: i32,
}

#[cfg(any(target_os = "linux", test))]
impl Rest {
    /// Looks at the same place before the pointer counts as resting.
    const LOOKS: u32 = 3;

    fn nudge(&mut self, at: (i32, i32), waiting: bool) -> Option<i32> {
        if at != self.at {
            // Moved by the hand, so there is nothing to put back.
            *self = Self {
                at,
                ..Self::default()
            };
            return None;
        }
        self.looks += 1;
        // Once the files are there, one more move puts the pointer back.
        if self.looks < Self::LOOKS || !(waiting || self.away != 0) {
            return None;
        }
        self.looks = 0;
        let by = match self.away {
            // At the left edge there is no room on the left.
            0 if at.0 > 0 => -1,
            0 => 1,
            away => -away,
        };
        self.away += by;
        self.at.0 += by;
        Some(by)
    }
}

/// The person's choice, kept in `wirl.json`.
pub struct Drag {
    file: Option<PathBuf>,
    mode: AtomicU8,
    watcher: OnceLock<std::thread::Thread>,
    saving: Mutex<()>,
}

impl Drag {
    /// A missing or damaged file means Hold Shift.
    pub fn load(file: PathBuf) -> Self {
        let mode = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|value| serde_json::from_value(value.get("drag")?.clone()).ok())
            .unwrap_or_default();
        Self::new(Some(file), mode)
    }
    /// For smoke runs, which never read or write the person's settings.
    pub fn disabled() -> Self {
        Self::new(None, Mode::Off)
    }
    fn new(file: Option<PathBuf>, mode: Mode) -> Self {
        Self {
            file,
            mode: AtomicU8::new(mode as u8),
            watcher: OnceLock::new(),
            saving: Mutex::new(()),
        }
    }
    pub fn mode(&self) -> Mode {
        Mode::from_byte(self.mode.load(Ordering::Acquire))
    }
    fn save(&self, mode: Mode) -> Result<(), String> {
        let _one = self.saving.lock().unwrap();
        if let Some(file) = &self.file {
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let temporary = file.with_extension("json.tmp");
            std::fs::write(&temporary, serde_json::json!({ "drag": mode }).to_string())
                .and_then(|()| std::fs::rename(&temporary, file))
                .map_err(|e| e.to_string())?;
        }
        self.mode.store(mode as u8, Ordering::Release);
        Ok(())
    }
}

/// Whether Wirl is waiting for drags, which needs Filewirl to keep running.
pub fn watching(app: &AppHandle) -> bool {
    supported()
        && app
            .try_state::<Drag>()
            .is_some_and(|drag| drag.mode() != Mode::Off)
}

/// Starts or stops watching to match the saved choice.
pub fn apply(app: &AppHandle) {
    if !watching(app) {
        crate::workspace::wirl_rest(app);
        return;
    }
    let drag = app.state::<Drag>();
    // Made ahead of time: a web view takes longer to start than a short drag.
    let ready = app.clone();
    std::thread::spawn(move || crate::workspace::wirl_prepare(&ready));
    let watcher = drag.watcher.get_or_init(|| {
        let app = app.clone();
        std::thread::Builder::new()
            .name("wirl-drag".into())
            .spawn(move || watch(&app))
            .map(|handle| handle.thread().clone())
            .unwrap_or_else(|_| std::thread::current())
    });
    watcher.unpark();
}

pub fn set_mode(app: &AppHandle, mode: Mode) -> Result<(), String> {
    app.state::<Drag>().save(mode)?;
    apply(app);
    crate::tray::show_mode(app, mode);
    Ok(())
}

fn signal(app: &AppHandle, signal: Option<Signal>) {
    match signal {
        Some(Signal::Begin) => crate::workspace::wirl_drag_began(app),
        Some(Signal::End(dropped)) => crate::workspace::wirl_drag_ended(app, dropped),
        None => {}
    }
}

/// Often enough to follow a hand, only while the button is down.
#[cfg(not(target_os = "macos"))]
const FOLLOW: std::time::Duration = std::time::Duration::from_millis(25);

#[cfg(windows)]
pub fn supported() -> bool {
    true
}

/// Windows has no event for "a drag began", so this looks ten times a second
/// whether the button is down, and faster only while it is.
#[cfg(windows)]
fn watch(app: &AppHandle) {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON, VK_SHIFT},
            WindowsAndMessaging::{
                FindWindowW, GA_PARENT, GetAncestor, GetClassNameW, GetCursorPos, GetSystemMetrics,
                IsWindowVisible, SM_CXDRAG, SM_SWAPBUTTON, WindowFromPoint,
            },
        },
    };
    const IDLE: std::time::Duration = std::time::Duration::from_millis(100);
    fn down(key: u16) -> bool {
        unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
    }
    fn cursor() -> POINT {
        let mut at = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut at) };
        at
    }
    /// The picture that follows the pointer while files are dragged.
    fn picture() -> bool {
        let class: Vec<u16> = "SysDragImage\0".encode_utf16().collect();
        unsafe {
            let window = FindWindowW(class.as_ptr(), std::ptr::null());
            !window.is_null() && IsWindowVisible(window) != 0
        }
    }
    /// Whether the press began in an Explorer window or on the desktop.
    fn in_explorer(at: POINT) -> bool {
        let mut window = unsafe { WindowFromPoint(at) };
        while !window.is_null() {
            let mut name = [0u16; 64];
            let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
            let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
            if ["CabinetWClass", "ExploreWClass", "Progman", "WorkerW"].contains(&name.as_str()) {
                return true;
            }
            window = unsafe { GetAncestor(window, GA_PARENT) };
        }
        false
    }
    let mut gesture = Gesture::default();
    let mut press: Option<(POINT, bool)> = None;
    loop {
        let mode = app.state::<Drag>().mode();
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let pressed = mode != Mode::Off && down(if swapped { VK_RBUTTON } else { VK_LBUTTON });
        let dragging = if pressed {
            let at = cursor();
            let (start, explorer) = *press.get_or_insert_with(|| (at, in_explorer(at)));
            let far = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(4);
            let moved = (at.x - start.x).abs().max((at.y - start.y).abs()) > far;
            moved && (explorer || picture())
        } else {
            press = None;
            false
        };
        let now = Moment {
            pressed,
            shift: down(VK_SHIFT),
            dragging,
        };
        signal(app, gesture.step(mode, now));
        if mode == Mode::Off {
            std::thread::park();
        } else {
            std::thread::sleep(if pressed { FOLLOW } else { IDLE });
        }
    }
}

/// Whether this desktop can really be asked: `DISPLAY` may name a server that
/// is gone, or one without the XFixes extension. Asked once.
#[cfg(target_os = "linux")]
pub fn supported() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| {
        let Some(server) = Server::open() else {
            return false;
        };
        unsafe { (server.x.XCloseDisplay)(server.display) };
        true
    })
}

/// A connection to the X server, with the extension that reports drags.
#[cfg(target_os = "linux")]
struct Server {
    x: x11_dl::xlib::Xlib,
    fixes: x11_dl::xfixes::Xlib,
    display: *mut x11_dl::xlib::Display,
    /// Added to the extension's event numbers.
    base: i32,
}

#[cfg(target_os = "linux")]
impl Server {
    fn open() -> Option<Self> {
        let x = x11_dl::xlib::Xlib::open().ok()?;
        let fixes = x11_dl::xfixes::Xlib::open().ok()?;
        unsafe {
            let display = (x.XOpenDisplay)(std::ptr::null());
            if display.is_null() {
                return None;
            }
            let (mut base, mut errors) = (0, 0);
            if (fixes.XFixesQueryExtension)(display, &mut base, &mut errors) == 0 {
                (x.XCloseDisplay)(display);
                return None;
            }
            Some(Self {
                x,
                fixes,
                display,
                base,
            })
        }
    }
}

/// X11 names the program that is dragging as the owner of the `XdndSelection`.
/// This sleeps until that changes hands, then follows the pointer until the
/// button is let go.
#[cfg(target_os = "linux")]
fn watch(app: &AppHandle) {
    use x11_dl::{xfixes, xlib};
    // From X11/extensions/xfixeswire.h; the binding leaves them out.
    const SELECTION_NOTIFY: i32 = 0;
    const SET_OWNER_MASK: std::ffi::c_ulong = 1;
    let Some(Server {
        x,
        fixes,
        display,
        base,
    }) = Server::open()
    else {
        eprintln!("Wirl cannot watch for drags: the X server did not answer.");
        return;
    };
    unsafe {
        let root = (x.XDefaultRootWindow)(display);
        let selection = (x.XInternAtom)(display, c"XdndSelection".as_ptr(), xlib::False);
        (fixes.XFixesSelectSelectionInput)(display, root, selection, SET_OWNER_MASK);
        let moment = || {
            let (mut a, mut b) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0);
            (x.XQueryPointer)(
                display, root, &mut a, &mut b, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask,
            );
            let now = Moment {
                pressed: mask & xlib::Button1Mask != 0,
                shift: mask & xlib::ShiftMask != 0,
                dragging: true,
            };
            (now, (rx, ry))
        };
        loop {
            let mut event = std::mem::zeroed::<xlib::XEvent>();
            (x.XNextEvent)(display, &mut event);
            if event.get_type() != base + SELECTION_NOTIFY {
                continue;
            }
            let owner = (*(&raw const event).cast::<xfixes::XFixesSelectionNotifyEvent>()).owner;
            if owner == 0 {
                continue;
            }
            let mut gesture = Gesture::default();
            let mut rest = Rest::default();
            loop {
                let mode = app.state::<Drag>().mode();
                let (now, at) = moment();
                signal(app, gesture.step(mode, now));
                if !now.pressed || mode == Mode::Off {
                    break;
                }
                // File managers look at what is under a drag only when the
                // pointer moves. If the hand rests as the wheel appears, the
                // files never reach it, so the pointer is moved for them: one
                // pixel, and back.
                if let Some(by) = rest.nudge(at, crate::workspace::wirl_awaits_files(app)) {
                    (x.XWarpPointer)(display, 0, 0, 0, 0, 0, 0, by, 0);
                    (x.XFlush)(display);
                }
                std::thread::sleep(FOLLOW);
            }
        }
    }
}

/// The Mac's gesture belongs to the menu bar app, not to Studio.
#[cfg(target_os = "macos")]
pub fn supported() -> bool {
    false
}

/// A Wayland desktop keeps a drag between the two programs it concerns. Only
/// programs that still run through XWayland can be noticed there.
fn limited() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}
#[cfg(target_os = "macos")]
fn watch(_: &AppHandle) {}

#[derive(Serialize)]
pub struct WirlSettings {
    /// False on the Mac, whose menu bar app has these settings.
    supported: bool,
    /// Most drags cannot be noticed on this desktop.
    limited: bool,
    drag: Mode,
    login: bool,
}

#[tauri::command]
pub fn wirl_settings_get(drag: State<'_, Drag>) -> WirlSettings {
    WirlSettings {
        supported: supported(),
        limited: limited(),
        drag: drag.mode(),
        login: crate::startup::enabled(),
    }
}

#[tauri::command]
pub fn wirl_settings_set(
    app: AppHandle,
    drag: Option<Mode>,
    login: Option<bool>,
) -> Result<WirlSettings, String> {
    if !supported() {
        return Err("Wirl's settings are in the Filewirl menu bar app.".into());
    }
    let before = crate::startup::enabled();
    if let Some(login) = login {
        crate::startup::set(login)?;
    }
    if let Some(mode) = drag
        && let Err(error) = set_mode(&app, mode)
    {
        // Both or neither.
        if login.is_some_and(|login| login != before) {
            let _ = crate::startup::set(before);
        }
        return Err(error);
    }
    Ok(wirl_settings_get(app.state()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(pressed: bool, shift: bool, dragging: bool) -> Moment {
        Moment {
            pressed,
            shift,
            dragging,
        }
    }

    #[test]
    fn shift_may_come_before_or_after_the_drag() {
        for order in [
            [moment(true, true, false), moment(true, true, true)],
            [moment(true, false, true), moment(true, true, true)],
        ] {
            let mut gesture = Gesture::default();
            assert_eq!(gesture.step(Mode::Shift, order[0]), None);
            assert_eq!(gesture.step(Mode::Shift, order[1]), Some(Signal::Begin));
            assert_eq!(gesture.step(Mode::Shift, order[1]), None, "only once");
            assert_eq!(
                gesture.step(Mode::Shift, moment(false, true, false)),
                Some(Signal::End(true))
            );
        }
    }

    #[test]
    fn letting_go_of_shift_ends_it_and_pressing_again_starts_it() {
        let mut gesture = Gesture::default();
        let held = moment(true, true, true);
        assert_eq!(gesture.step(Mode::Shift, held), Some(Signal::Begin));
        assert_eq!(
            gesture.step(Mode::Shift, moment(true, false, true)),
            Some(Signal::End(false))
        );
        assert_eq!(gesture.step(Mode::Shift, held), Some(Signal::Begin));
    }

    #[test]
    fn a_resting_pointer_is_moved_while_files_are_awaited_and_put_back() {
        for start in [(300, 200), (0, 200)] {
            let (mut rest, mut at, mut moves) = (Rest::default(), start, 0);
            let mut look = |at: &mut (i32, i32), waiting| {
                if let Some(by) = rest.nudge(*at, waiting) {
                    at.0 += by;
                    moves += 1;
                }
            };
            for _ in 0..=Rest::LOOKS {
                look(&mut at, true);
            }
            assert_eq!((at.0 - start.0).abs(), 1, "one pixel away");
            assert!(at.0 >= 0);
            for _ in 0..20 {
                look(&mut at, false);
            }
            assert_eq!(at, start, "back where the hand left it");
            assert_eq!(moves, 2);
        }
    }

    #[test]
    fn a_moving_pointer_is_left_alone() {
        let mut rest = Rest::default();
        for x in 0..50 {
            assert_eq!(rest.nudge((10 + x, 10), true), None);
        }
    }

    #[test]
    fn nothing_happens_without_shift_or_when_off() {
        let mut gesture = Gesture::default();
        assert_eq!(gesture.step(Mode::Shift, moment(true, false, true)), None);
        assert_eq!(gesture.step(Mode::Off, moment(true, true, true)), None);
        assert_eq!(gesture.step(Mode::Shift, moment(true, true, false)), None);
        assert_eq!(gesture.step(Mode::Shift, moment(false, true, false)), None);
    }

    #[test]
    fn automatic_needs_no_key_and_turning_off_ends_a_drag() {
        let mut gesture = Gesture::default();
        let plain = moment(true, false, true);
        assert_eq!(gesture.step(Mode::Automatic, plain), Some(Signal::Begin));
        assert_eq!(gesture.step(Mode::Off, plain), Some(Signal::End(false)));
    }

    #[test]
    fn the_choice_is_kept_and_a_damaged_file_means_hold_shift() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("wirl.json");
        assert_eq!(Drag::load(file.clone()).mode(), Mode::Shift);
        for mode in [Mode::Off, Mode::Automatic, Mode::Shift] {
            Drag::load(file.clone()).save(mode).unwrap();
            assert_eq!(Drag::load(file.clone()).mode(), mode);
        }
        std::fs::write(&file, "{").unwrap();
        assert_eq!(Drag::load(file).mode(), Mode::Shift);
        assert_eq!(Drag::disabled().mode(), Mode::Off);
    }
}
