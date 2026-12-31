//! The Windows and Linux Wirl window and the hand-off into Studio. Action
//! selection is `filewirl_core::wirl`; every action runs the same worker calls
//! as Studio, with the page holding positions, never paths.
use super::*;
use crate::handoff::{self, Launch, Mode};
use filewirl_core::wirl::{self as rules, WirlCapabilities, WirlFile, WirlOperation, WirlSlot};
use tauri::{AppHandle, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "wirl";
/// Logical size of the square window.
const SIDE: f64 = 420.;
/// Explorer starts one process per file; wait this long for the rest.
const GATHER: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct Hub {
    arriving: Mutex<(u64, Vec<Launch>)>,
    /// Waiting for the Studio page to take it.
    waiting: Mutex<std::collections::VecDeque<Launch>>,
    updates: Mutex<Option<Channel<()>>>,
    session: Mutex<Session>,
    /// The wheel's page, once it is listening.
    page: Mutex<Option<Channel<PageEvent>>>,
    drag: Mutex<DragStage>,
    /// One wheel window is made at a time.
    making: Mutex<()>,
}

/// What the wheel's page is told. Positions are fractions of the window.
#[derive(Clone, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub(super) enum PageEvent {
    /// A new selection: read it and show its actions. `held` while the files
    /// are still being dragged.
    Open {
        held: bool,
    },
    Over {
        x: f64,
        y: f64,
    },
    Leave,
    Drop {
        x: f64,
        y: f64,
    },
    /// Show nothing.
    Rest,
}

/// How far a Shift-and-drag has come.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum DragStage {
    #[default]
    Idle,
    /// The window is under the pointer, still blank: what is being dragged is
    /// known only when it arrives. The number tells one drag from the next.
    Armed(u64),
    /// Files are over the wheel, or were.
    Held(u64),
}

impl DragStage {
    /// Which drag it belongs to, while there is one.
    fn ticket(self) -> Option<u64> {
        match self {
            Self::Idle => None,
            Self::Armed(ticket) | Self::Held(ticket) => Some(ticket),
        }
    }
}

#[derive(Default)]
struct Session {
    files: Vec<PathBuf>,
    facts: Vec<WirlFile>,
    /// Page counts, in file order, when every file is an open PDF.
    pages: Vec<u32>,
    slots: Vec<WirlSlot>,
    job: Option<Arc<ActiveJob>>,
    made: Vec<PathBuf>,
    /// A selection that arrived while an action was running.
    next: Option<Vec<PathBuf>>,
}

impl Session {
    /// Takes a new selection now, or after the running action.
    fn offer(&mut self, files: Vec<PathBuf>) {
        if self.job.is_some() {
            self.next = Some(files);
        } else {
            *self = Self {
                files,
                ..Self::default()
            };
        }
    }

    /// Ends the running action. True when a waiting selection replaced this one.
    fn finish(&mut self, made: Vec<PathBuf>) -> bool {
        self.job = None;
        self.made = made;
        let Some(files) = self.next.take() else {
            return false;
        };
        self.offer(files);
        true
    }
}

/// Queues a launch; launches that arrive together are handled as one.
pub(super) fn receive(app: &AppHandle, launch: Launch) {
    let state = app.state::<Workspace>();
    let ticket = {
        let mut arriving = state.wirl.arriving.lock().unwrap();
        arriving.0 += 1;
        arriving.1.push(launch);
        arriving.0
    };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(GATHER);
        let state = app.state::<Workspace>();
        let ready = {
            let mut arriving = state.wirl.arriving.lock().unwrap();
            if arriving.0 != ticket {
                return;
            }
            std::mem::take(&mut arriving.1)
        };
        for launch in handoff::merge(ready) {
            dispatch(&app, launch);
        }
    });
}

/// A second instance started. With nothing to open it only brings Studio up.
pub(super) fn second_instance(app: &AppHandle, args: Vec<String>, cwd: String) {
    if args.iter().any(|arg| arg == crate::startup::BACKGROUND) {
        return; // Already waiting.
    }
    match handoff::parse(args.get(1..).unwrap_or_default(), cwd.as_ref()) {
        Some(launch) => receive(app, launch),
        // Through the queue: this callback may be on the UI thread, where
        // creating a window would deadlock on Windows.
        None => receive(
            app,
            Launch {
                mode: Mode::Studio,
                tool: None,
                files: Vec::new(),
            },
        ),
    }
}

/// Brings Studio forward, opening it again if it was closed while the wheel
/// kept the app running. macOS creates its own window at launch.
pub(crate) fn show_studio(app: &AppHandle) {
    let window = app.get_webview_window("studio").or_else(|| {
        let config = app.config().app.windows.first()?;
        (!cfg!(target_os = "macos")).then(|| {
            WebviewWindowBuilder::from_config(app, config)
                .ok()?
                .build()
                .ok()
        })?
    });
    if let Some(window) = window {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(super) fn dispatch(app: &AppHandle, launch: Launch) {
    if launch.mode == Mode::Wirl && !launch.files.is_empty() {
        if let Err(error) = open_wheel(app, launch.files.clone()) {
            eprintln!("Wirl could not open: {error}");
            to_studio(app, launch);
        }
    } else {
        to_studio(app, launch);
    }
}

fn to_studio(app: &AppHandle, launch: Launch) {
    show_studio(app);
    if launch.files.is_empty() && launch.tool.is_none() {
        return;
    }
    let state = app.state::<Workspace>();
    let updates = state.wirl.updates.lock().unwrap();
    state.wirl.waiting.lock().unwrap().push_back(launch);
    if let Some(updates) = &*updates {
        let _ = updates.send(());
    }
}

/// Where the window goes, in physical pixels: centred on the cursor and kept
/// inside the work area of the monitor that holds it.
fn place(cursor: (f64, f64), area: (f64, f64, f64, f64), scale: f64) -> (i32, i32, u32) {
    let (left, top, width, height) = area;
    let side = (SIDE * scale).round().min(width).min(height);
    let at = |cursor: f64, start: f64, length: f64| {
        (cursor - side / 2.).clamp(start, start + length - side)
    };
    (
        at(cursor.0, left, width).round() as i32,
        at(cursor.1, top, height).round() as i32,
        side as u32,
    )
}

/// Wayland reports no cursor and ignores positions; the compositor places it.
fn position(app: &AppHandle, window: &tauri::WebviewWindow) {
    let cursor = app.cursor_position().ok();
    let monitor = cursor
        .and_then(|c| app.monitor_from_point(c.x, c.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        let _ = window.center();
        return;
    };
    let area = monitor.work_area();
    let area = (
        f64::from(area.position.x),
        f64::from(area.position.y),
        f64::from(area.size.width),
        f64::from(area.size.height),
    );
    let centre = (area.0 + area.2 / 2., area.1 + area.3 / 2.);
    let (x, y, side) = place(
        cursor.map_or(centre, |c| (c.x, c.y)),
        area,
        monitor.scale_factor(),
    );
    // Move first so the size is applied at the destination monitor's scale.
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.set_size(PhysicalSize::new(side, side));
}

/// The wheel's window, made hidden the first time. Never call this on the UI
/// thread: making a window there deadlocks on Windows.
fn wheel_window(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    let state = app.state::<Workspace>();
    let _one = state.wirl.making.lock().unwrap();
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    *state.wirl.page.lock().unwrap() = None;
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("wirl.html".into()))
        .title("Filewirl Wirl")
        .inner_size(SIDE, SIDE)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.transparent(true);
    let window = builder.build()?;
    // Starting WebKit's graphics path took 0.8 s before the first wheel was
    // drawn, on a computer without a graphics card; drawing it plainly, 20 ms.
    // On Wayland a wheel drawn plainly stays invisible, and no drag waits for it.
    #[cfg(target_os = "linux")]
    let _ = window.with_webview(|view| {
        use gtk::{glib::object::ObjectExt, prelude::WidgetExt};
        use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebViewExt};
        if view.inner().display().is::<gdkx11::X11Display>()
            && let Some(settings) = WebViewExt::settings(&view.inner())
        {
            settings.set_hardware_acceleration_policy(HardwareAccelerationPolicy::Never);
        }
    });
    Ok(window)
}

/// Makes the wheel ahead of the first drag.
pub(crate) fn prepare(app: &AppHandle) {
    if let Err(error) = wheel_window(app) {
        eprintln!("Wirl could not get ready: {error}");
    }
    capabilities();
}

/// The gesture was turned off or Studio closed for good, so an unused wheel
/// need not be kept.
pub(crate) fn rest(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL)
        && !window.is_visible().unwrap_or(true)
        && !wirl_is_working(&app.state::<Workspace>())
    {
        let _ = window.destroy();
    }
}

/// Whether the window may take the focus. It must not while files are being
/// dragged over it: that would end the drag.
fn focusable(window: &tauri::WebviewWindow, may: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE,
        };
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(handle) = target.hwnd() {
                unsafe {
                    let style = GetWindowLongPtrW(handle.0, GWL_EXSTYLE);
                    let quiet = WS_EX_NOACTIVATE as isize;
                    let style = if may { style & !quiet } else { style | quiet };
                    SetWindowLongPtrW(handle.0, GWL_EXSTYLE, style);
                }
            }
        });
    }
    #[cfg(not(windows))]
    let _ = window.set_focusable(may);
}

/// Shows the window. The toolkit cannot show one on Windows without focusing
/// it, so there Windows itself is asked, for every showing and hiding: the
/// toolkit then never thinks it shown, and must not be used for only one.
fn reveal(window: &tauri::WebviewWindow, focus: bool) {
    focusable(window, focus);
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SetWindowPos, ShowWindow,
        };
        let shown = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(handle) = shown.hwnd() {
                let how = if focus { SW_SHOW } else { SW_SHOWNOACTIVATE };
                let quiet = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
                unsafe {
                    ShowWindow(handle.0, how);
                    SetWindowPos(handle.0, HWND_TOPMOST, 0, 0, 0, 0, quiet);
                }
            }
        });
    }
    #[cfg(not(windows))]
    let _ = window.show();
    if focus {
        take_focus(window);
    }
}

/// Gives the window the keyboard. The toolkit does nothing for a window it
/// thinks hidden, as it does this one on Windows, and names no time on Linux,
/// so each system is asked directly.
fn take_focus(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            System::Threading::{AttachThreadInput, GetCurrentThreadId},
            UI::WindowsAndMessaging::{
                BringWindowToTop, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
                GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, WS_EX_NOACTIVATE,
            },
        };
        /// Asks once. `false` when Windows said no and it is worth asking again:
        /// the wheel is still up, no new drag began, and nobody went to another
        /// window meanwhile.
        fn ask(target: &tauri::WebviewWindow, before: &std::sync::atomic::AtomicIsize) -> bool {
            use std::sync::atomic::Ordering::Relaxed;
            let Ok(handle) = target.hwnd() else {
                return true;
            };
            unsafe {
                let front = GetForegroundWindow();
                let first = before.load(Relaxed);
                if front == handle.0
                    || IsWindowVisible(handle.0) == 0
                    || GetWindowLongPtrW(handle.0, GWL_EXSTYLE) & WS_EX_NOACTIVATE as isize != 0
                    || (first != 0 && !front.is_null() && front as isize != first)
                {
                    return true;
                }
                if first == 0 {
                    before.store(front as isize, Relaxed);
                }
                // Only the program that had the last input may do this. After
                // a drop that is the file manager, so its input is joined for
                // a moment. No key is made up: Shift may still be held.
                let ours = GetCurrentThreadId();
                let theirs = GetWindowThreadProcessId(front, std::ptr::null_mut());
                let joined =
                    theirs != 0 && theirs != ours && AttachThreadInput(ours, theirs, 1) != 0;
                BringWindowToTop(handle.0);
                SetForegroundWindow(handle.0);
                if joined {
                    AttachThreadInput(ours, theirs, 0);
                }
                GetForegroundWindow() == handle.0
            }
        }
        let target = window.clone();
        // Windows can say no while the file manager is still ending the drag.
        // Then Escape and Enter would go there instead of to the wheel.
        std::thread::spawn(move || {
            let before = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(0));
            for pause in [0, 50, 100, 200, 400, 800] {
                std::thread::sleep(std::time::Duration::from_millis(pause));
                let (answer, asked) = std::sync::mpsc::sync_channel(1);
                let (wheel, before) = (target.clone(), before.clone());
                let sent = target.run_on_main_thread(move || {
                    let _ = answer.send(ask(&wheel, &before));
                });
                if sent.is_err() || asked.recv().unwrap_or(true) {
                    return;
                }
            }
        });
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::{gdk, glib::object::Cast, prelude::*};
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            let Ok(shown) = target.gtk_window() else {
                return;
            };
            // Without a time, window managers may take this for a window
            // pushing itself forward, and leave the keyboard where it was.
            let time = shown
                .window()
                .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
                .map_or(gdk::ffi::GDK_CURRENT_TIME as u32, |w| {
                    gdkx11::x11_get_server_time(&w)
                });
            shown.present_with_time(time);
        });
    }
    #[cfg(target_os = "macos")]
    let _ = window.set_focus();
}

fn conceal(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
        let hidden = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(handle) = hidden.hwnd() {
                unsafe { ShowWindow(handle.0, SW_HIDE) };
            }
        });
    }
    #[cfg(not(windows))]
    let _ = window.hide();
}

/// Tells the page, if it is listening. A page still loading reads the
/// selection by itself.
fn tell(app: &AppHandle, event: PageEvent) {
    let state = app.state::<Workspace>();
    let page = state.wirl.page.lock().unwrap();
    if let Some(page) = &*page {
        let _ = page.send(event);
    }
}

fn open_wheel(app: &AppHandle, files: Vec<PathBuf>) -> tauri::Result<()> {
    let state = app.state::<Workspace>();
    // A running action keeps its wheel; the new selection follows it.
    state.wirl.session.lock().unwrap().offer(files);
    *state.wirl.drag.lock().unwrap() = DragStage::Idle;
    let window = wheel_window(app)?;
    tell(app, PageEvent::Open { held: false });
    position(app, &window);
    reveal(&window, true);
    Ok(())
}

/// "Quick actions…" in the tray.
#[cfg(not(target_os = "macos"))]
pub(crate) fn choose(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let picked = super::studio_picker(&app)
            .blocking_pick_files()
            .unwrap_or_default();
        let files: Vec<PathBuf> = picked
            .into_iter()
            .filter_map(|p| p.into_path().ok())
            .collect();
        if !files.is_empty() {
            dispatch(
                &app,
                Launch {
                    mode: Mode::Wirl,
                    tool: None,
                    files,
                },
            );
        }
    });
}

/// Files must reach the window this soon after it is put under the pointer.
/// Otherwise something else is being dragged, and it goes away unseen.
const ARRIVE: Duration = Duration::from_millis(1500);
/// A drop reaches the window a moment after the button is let go.
const DROP: Duration = Duration::from_millis(400);

/// Shift is held during a drag: puts the wheel, still blank, under the pointer.
pub(crate) fn drag_began(app: &AppHandle) {
    let state = app.state::<Workspace>();
    // A drag is over long before a running action, so it does not wait.
    if wirl_is_working(&state) {
        return;
    }
    let ticket = {
        static DRAGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let ticket = DRAGS.fetch_add(1, Ordering::Relaxed);
        *state.wirl.drag.lock().unwrap() = DragStage::Armed(ticket);
        ticket
    };
    state.wirl.session.lock().unwrap().offer(Vec::new());
    let Ok(window) = wheel_window(app) else {
        return;
    };
    tell(app, PageEvent::Rest);
    position(app, &window);
    reveal(&window, false);
    let app = app.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        wake_drag(&app, ticket);
        #[cfg(not(windows))]
        std::thread::sleep(ARRIVE);
        put_away(&app, |stage| stage == DragStage::Armed(ticket));
    });
}

/// Windows looks at what is under a dragged file only when the pointer moves.
/// If the hand rests just as the wheel appears, most often in the first drag
/// after starting the computer, the files never reach it. So while they are
/// awaited, a resting pointer is put where it already is, which counts as a
/// move. A pointer that is moving is left alone.
#[cfg(windows)]
fn wake_drag(app: &AppHandle, ticket: u64) {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos},
    };
    let state = app.state::<Workspace>();
    let end = std::time::Instant::now() + ARRIVE;
    let mut last = None;
    while std::time::Instant::now() < end
        && *state.wirl.drag.lock().unwrap() == DragStage::Armed(ticket)
    {
        let mut at = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut at) } != 0 {
            if last == Some((at.x, at.y)) {
                unsafe { SetCursorPos(at.x, at.y) };
            }
            last = Some((at.x, at.y));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// The wheel is up for a drag whose files have not reached it yet.
#[cfg(target_os = "linux")]
pub(crate) fn awaits_files(app: &AppHandle) -> bool {
    matches!(
        *app.state::<Workspace>().wirl.drag.lock().unwrap(),
        DragStage::Armed(_)
    )
}

/// The button or Shift was let go.
pub(crate) fn drag_ended(app: &AppHandle, button: bool) {
    let ended = app.state::<Workspace>().wirl.drag.lock().unwrap().ticket();
    let Some(ended) = ended else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        if button {
            std::thread::sleep(DROP);
        }
        // A drop has already made it Idle, and the wheel stays. So does the
        // wheel of another drag that began in the meantime.
        put_away(&app, |stage| stage.ticket() == Some(ended));
    });
}

/// Hides a wheel nothing was dropped on, if the drag is still the one meant.
fn put_away(app: &AppHandle, meant: impl Fn(DragStage) -> bool) {
    let state = app.state::<Workspace>();
    // Held to the end, so a drag that begins now shows its wheel afterwards.
    let mut stage = state.wirl.drag.lock().unwrap();
    if !meant(*stage) {
        return;
    }
    *stage = DragStage::Idle;
    if let Some(window) = app.get_webview_window(LABEL) {
        conceal(&window);
    }
    state.wirl.session.lock().unwrap().offer(Vec::new());
    tell(app, PageEvent::Rest);
}

/// Files over the wheel's window. Only a drag that opened it counts: dropping
/// on a wheel opened from a menu does nothing.
pub(super) fn drag_event(window: &tauri::Window, event: &tauri::DragDropEvent) {
    use tauri::DragDropEvent as Drag;
    let app = window.app_handle();
    let state = app.state::<Workspace>();
    let mut stage = state.wirl.drag.lock().unwrap();
    let Some(ticket) = stage.ticket() else {
        return;
    };
    let size = window.inner_size().unwrap_or_default();
    // Windows counts physical pixels here and GTK logical ones.
    let scale = if cfg!(windows) {
        1.
    } else {
        window.scale_factor().unwrap_or(1.)
    };
    let at = |p: &PhysicalPosition<f64>| {
        (
            p.x * scale / f64::from(size.width.max(1)),
            p.y * scale / f64::from(size.height.max(1)),
        )
    };
    match event {
        Drag::Enter { paths, position } => {
            if paths.is_empty() {
                return;
            }
            let fresh = {
                let mut session = state.wirl.session.lock().unwrap();
                let fresh = *stage != DragStage::Held(ticket) || session.files != *paths;
                if fresh {
                    session.offer(paths.clone());
                }
                fresh
            };
            *stage = DragStage::Held(ticket);
            if fresh {
                tell(app, PageEvent::Open { held: true });
            }
            let (x, y) = at(position);
            tell(app, PageEvent::Over { x, y });
        }
        Drag::Over { position } => {
            let (x, y) = at(position);
            tell(app, PageEvent::Over { x, y });
        }
        Drag::Leave => tell(app, PageEvent::Leave),
        Drag::Drop { position, .. } => {
            if *stage != DragStage::Held(ticket) {
                return;
            }
            *stage = DragStage::Idle;
            let (x, y) = at(position);
            tell(app, PageEvent::Drop { x, y });
            // From here it is an ordinary window that shows progress.
            if let Some(window) = app.get_webview_window(LABEL) {
                focusable(&window, true);
                take_focus(&window);
            }
        }
        _ => {}
    }
}

#[tauri::command]
pub(super) fn wirl_subscribe(state: State<'_, Workspace>, updates: Channel<PageEvent>) {
    *state.wirl.page.lock().unwrap() = Some(updates);
}

/// Closes the wheel. A running action continues unseen; with nothing running
/// and Studio never shown, the app quits.
pub(super) fn dismiss(app: &AppHandle) {
    let state = app.state::<Workspace>();
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    {
        let session = state.wirl.session.lock().unwrap();
        if session.job.is_some() {
            // A selection waiting its turn is kept: the wheel comes back for it.
            drop(session);
            conceal(&window);
            return;
        }
    }
    *state.wirl.drag.lock().unwrap() = DragStage::Idle;
    let studio = app
        .get_webview_window("studio")
        .is_some_and(|w| w.is_visible().unwrap_or(true));
    let waiting = !state.wirl.waiting.lock().unwrap().is_empty();
    if studio || waiting || crate::tray::holds_studio(app) {
        if crate::drag::watching(app) {
            // Kept for the next drag.
            put_away(app, |_| true);
        } else {
            let _ = window.destroy();
        }
    } else {
        app.exit(0);
    }
}

/// Closing Studio while Wirl works only hides Studio.
pub(super) fn wirl_is_working(state: &Workspace) -> bool {
    state.wirl.session.lock().unwrap().job.is_some()
}

/// Asked once: the engine that comes with Filewirl does not change while it
/// runs, and a drag should not wait for the answer.
fn capabilities() -> &'static WirlCapabilities {
    static FOUND: std::sync::OnceLock<WirlCapabilities> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        let engine = runner::media_engine();
        WirlCapabilities {
            audio_outputs: filewirl_core::files::audio_outputs_with(engine.as_deref()),
            video_outputs: filewirl_core::files::video_outputs_with(engine.as_deref()),
            media_engine: engine.is_some(),
        }
    })
}

/// What each file is, and the page count of each PDF.
fn recognise(paths: &[PathBuf]) -> Result<(Vec<WirlFile>, Vec<u32>), String> {
    let job = ActiveJob::default();
    let mut facts = Vec::new();
    let mut pages = Vec::new();
    for path in paths {
        if !path.is_file() {
            return Err("Wirl works on files. Open folders in Studio.".into());
        }
        let sorted = sort_paths(std::slice::from_ref(path));
        let numbered = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(rules::numbered_part);
        let fact = if numbered {
            // A first part carries the whole file's signature.
            WirlFile::part()
        } else if !sorted.pdfs.is_empty() {
            let mut fact = WirlFile::new("pdf");
            match runner::inspect_pdf(path, None, &job) {
                Ok(info) => pages.push(info.pages),
                Err(error) if error.code.as_deref() == Some("password_required") => {
                    fact.locked = true;
                }
                Err(_) => fact.damaged = true,
            }
            fact
        } else if !sorted.images.is_empty() {
            match filewirl_core::inspect(path, &Cancellation::default()) {
                Ok(info) => {
                    let format = serde_json::to_value(info.format)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default();
                    WirlFile {
                        editable: info.colour_editable,
                        alpha: info.has_alpha,
                        animated: info.animated,
                        family: filewirl_core::files::FileFamily::Image,
                        ..WirlFile::new(&format)
                    }
                }
                Err(_) => WirlFile::unreadable(),
            }
        } else {
            match filewirl_core::files::detect_format(path) {
                // An image or PDF under the wrong name has no safe quick action.
                Ok(format) if !matches!(format.as_str(), "pdf") => {
                    let mut fact = WirlFile::new(&format);
                    // Beyond a few files the wheel opens at once instead, and
                    // the action itself says which video has no sound.
                    fact.silent = fact.family == filewirl_core::files::FileFamily::Video
                        && paths.len() <= 20
                        && filewirl_core::files::silent(path);
                    if fact.family == filewirl_core::files::FileFamily::Image {
                        WirlFile::unreadable()
                    } else {
                        fact
                    }
                }
                _ => WirlFile::unreadable(),
            }
        };
        facts.push(fact);
    }
    Ok((facts, pages))
}

#[derive(Serialize)]
pub(super) struct Wheel {
    names: Vec<String>,
    count: usize,
    slots: Vec<WirlSlot>,
    /// An action started earlier is still running.
    working: bool,
}

#[tauri::command]
pub(super) async fn wirl_load(app: AppHandle) -> Result<Wheel, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Workspace>();
        let (files, working) = {
            let session = state.wirl.session.lock().unwrap();
            (session.files.clone(), session.job.is_some())
        };
        if files.is_empty() {
            return Ok(Wheel {
                names: Vec::new(),
                count: 0,
                slots: Vec::new(),
                working,
            });
        }
        let names = files.iter().take(5).map(|p| display_name(p)).collect();
        let (facts, pages) = if files.len() > rules::MAX_FILES {
            (Vec::new(), Vec::new())
        } else {
            recognise(&files)?
        };
        let slots = rules::wirl_slots(&facts, capabilities()).to_vec();
        let mut session = state.wirl.session.lock().unwrap();
        if session.files == files {
            session.facts = facts;
            session.pages = pages;
            session.slots = slots.clone();
        }
        Ok(Wheel {
            names,
            count: files.len(),
            slots,
            working,
        })
    })
    .await
    .map_err(|_| "The files could not be read.".to_owned())?
}

#[derive(Clone, Serialize)]
pub(super) struct WirlProgress {
    completed: usize,
    total: usize,
}

#[derive(Serialize)]
pub(super) struct WirlDone {
    names: Vec<String>,
    made: usize,
    failures: Vec<Failure>,
    /// What the engine left out or changed on the way.
    notices: Vec<String>,
    cancelled: bool,
}

struct Run {
    made: Vec<PathBuf>,
    failures: Vec<Failure>,
    notices: Vec<String>,
}

/// Runs one quick action with its safe defaults, writing beside the originals.
fn perform(
    operation: &WirlOperation,
    files: &[PathBuf],
    facts: &[WirlFile],
    pages: &[u32],
    job: &ActiveJob,
    progress: &dyn Fn(usize, usize),
) -> Run {
    let mut run = Run {
        made: Vec::new(),
        failures: Vec::new(),
        notices: Vec::new(),
    };
    let mut notices = Vec::new();
    let first = match files.first() {
        Some(first) => first,
        None => return run,
    };
    let beside = first.parent().map(std::path::Path::to_path_buf);
    let all = || files.to_vec();
    let result: Result<Vec<PathBuf>, String> = match operation {
        WirlOperation::Image { format, rotate } => {
            for (index, (file, fact)) in files.iter().zip(facts).enumerate() {
                if job.cancelled() {
                    break;
                }
                progress(index, files.len());
                let options = rules::image_options(*format, &fact.format, *rotate);
                match runner::convert(file, *format, &options, None, None, job, |_| {}) {
                    Ok(done) => {
                        run.made.push(done.output);
                        for notice in done.notices {
                            if !run.notices.contains(&notice) {
                                run.notices.push(notice);
                            }
                        }
                    }
                    // Stopping on request is not a failure of the file.
                    Err(_) if job.cancelled() => break,
                    Err(message) => run.failures.push(Failure {
                        input_id: String::new(),
                        name: display_name(file),
                        message,
                    }),
                }
            }
            return run;
        }
        WirlOperation::ImagesToPdf => runner::images_to_pdf(
            &filewirl_core::ImagePdfRequest {
                protocol: 1,
                operation: filewirl_core::ImagePdfOperation::ImagesToPdf,
                inputs: files
                    .iter()
                    .map(|input| filewirl_core::PdfImageInput {
                        input: input.clone(),
                        rotate: 0,
                    })
                    .collect(),
                options: Default::default(),
                output_dir: beside,
            },
            job,
            |_, _, _| {},
        )
        .map(|done| {
            notices = done.notices;
            vec![done.output]
        }),
        WirlOperation::Combine => runner::combine_images(
            &filewirl_core::CombineRequest {
                protocol: 1,
                operation: filewirl_core::CombineOperation::CombineImages,
                inputs: all(),
                options: Default::default(),
                output_dir: beside,
            },
            job,
            |_, _, _| {},
        )
        .map(|done| {
            notices = done.notices;
            vec![done.output]
        }),
        WirlOperation::PdfMerge | WirlOperation::PdfCompress | WirlOperation::PdfToImages => {
            let images = *operation == WirlOperation::PdfToImages;
            let mut request = filewirl_core::PdfToolRequest::new(
                if images {
                    filewirl_core::PdfToolOperation::PdfToImages
                } else {
                    filewirl_core::PdfToolOperation::PdfOrganize
                },
                all(),
            );
            request.output_dir = beside;
            if images {
                request.export = Some(filewirl_core::PdfImageExport {
                    format: "png".into(),
                    dpi: 150,
                    quality: 90,
                    pages: Vec::new(),
                });
            } else {
                if *operation == WirlOperation::PdfCompress {
                    request.options.repack = true;
                    request.options.smaller_only = true;
                }
                request.pages = pages
                    .iter()
                    .enumerate()
                    .map(|(source, &last)| filewirl_core::PdfPageRun(source as u16, 1, last, 0))
                    .collect();
            }
            runner::edit_pdfs(&request, job, |_, _, _| {}).map(|done| {
                notices = done.notes;
                vec![done.output]
            })
        }
        WirlOperation::FileTool { tool, to } => runner::run_file_tool(
            &filewirl_core::files::FileToolRequest {
                protocol: 1,
                operation: "file_tool".into(),
                tool: (*tool).into(),
                inputs: all(),
                output_dir: None,
                options: filewirl_core::files::FileToolOptions {
                    to: to.map(str::to_owned),
                    ..Default::default()
                },
                roots: Vec::new(),
            },
            job,
            |stage, completed, total| {
                if let (Some(completed), Some(total)) = (completed, total) {
                    // One long encode counts in thousandths; a total of
                    // zero tells the page that the number is a percentage.
                    if stage == "encoding" && total == 1000 {
                        progress(completed as usize / 10, 0);
                    } else {
                        progress(completed as usize, total as usize);
                    }
                }
            },
        )
        .map(|done| {
            notices = done.notices;
            run.failures
                .extend(done.failures.into_iter().map(|f| Failure {
                    input_id: String::new(),
                    name: f.name,
                    message: f.message,
                }));
            done.outputs.into_iter().map(|o| o.path).collect()
        }),
        WirlOperation::Studio { .. } | WirlOperation::MoreTools => {
            Err("This action opens Studio.".into())
        }
    };
    match result {
        Ok(made) => {
            run.made = made;
            run.notices = notices;
        }
        Err(_) if job.cancelled() => {}
        Err(message) => run.failures.push(Failure {
            input_id: String::new(),
            name: display_name(first),
            message,
        }),
    }
    run
}

#[tauri::command]
pub(super) async fn wirl_run(
    app: AppHandle,
    slot: usize,
    progress: Channel<WirlProgress>,
) -> Result<WirlDone, String> {
    let job = Arc::new(ActiveJob::default());
    let (operation, files, facts, pages) = {
        let state = app.state::<Workspace>();
        let mut session = state.wirl.session.lock().unwrap();
        let operation = session
            .slots
            .get(slot)
            .and_then(|s| s.operation.clone())
            .ok_or("This position is not available.")?;
        // One processing slot, shared with Studio.
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Studio is busy. Try again when it finishes.".into());
        }
        inner.active = Some(job.clone());
        session.job = Some(job.clone());
        (
            operation,
            session.files.clone(),
            session.facts.clone(),
            session.pages.clone(),
        )
    };
    let worker = job.clone();
    let run = tauri::async_runtime::spawn_blocking(move || {
        perform(
            &operation,
            &files,
            &facts,
            &pages,
            &worker,
            &|completed, total| {
                let _ = progress.send(WirlProgress { completed, total });
            },
        )
    })
    .await;
    let state = app.state::<Workspace>();
    state.inner.lock().unwrap().active = None;
    let next = state
        .wirl
        .session
        .lock()
        .unwrap()
        .finish(run.as_ref().map(|run| run.made.clone()).unwrap_or_default());
    let window = app.get_webview_window(LABEL);
    let hidden = !window
        .as_ref()
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    if next {
        tell(&app, PageEvent::Open { held: false });
        // Hidden while it worked: the files that waited still get their wheel.
        if hidden && let Some(window) = &window {
            position(&app, window);
            reveal(window, true);
        }
    }
    let run = run.map_err(|_| "The task ended unexpectedly.".to_owned())?;
    let cancelled = job.cancelled();
    crate::notify::finished(&app, run.made.len(), run.failures.len(), cancelled);
    let done = WirlDone {
        names: run.made.iter().take(3).map(|p| display_name(p)).collect(),
        made: run.made.len(),
        failures: run.failures,
        notices: run.notices,
        cancelled,
    };
    if hidden && !next {
        // Give the notification time to leave before the app may quit.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            let seen = app
                .get_webview_window(LABEL)
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            if !seen {
                dismiss(&app);
            }
        });
    }
    Ok(done)
}

#[tauri::command]
pub(super) fn wirl_cancel(state: State<'_, Workspace>) {
    if let Some(job) = &state.wirl.session.lock().unwrap().job {
        job.cancel();
    }
}

/// A position that needs settings, or More tools: Studio with the same files.
#[tauri::command]
pub(super) async fn wirl_open_studio(app: AppHandle, slot: usize) -> Result<(), String> {
    let state = app.state::<Workspace>();
    let launch = {
        let session = state.wirl.session.lock().unwrap();
        let tool = match session.slots.get(slot).and_then(|s| s.operation.as_ref()) {
            Some(WirlOperation::Studio { tool }) => Some((*tool).to_owned()),
            // The sixth position works even before the files are recognised.
            Some(WirlOperation::MoreTools) => None,
            _ if slot == rules::SLOTS - 1 => None,
            _ => return Err("This position does not open Studio.".into()),
        };
        Launch {
            mode: Mode::Studio,
            tool,
            files: session.files.clone(),
        }
    };
    to_studio(&app, launch);
    dismiss(&app);
    Ok(())
}

#[tauri::command]
pub(super) fn wirl_reveal(state: State<'_, Workspace>) -> Result<(), String> {
    let path = state.wirl.session.lock().unwrap().made.first().cloned();
    crate::platform::reveal(&path.ok_or("Nothing to show.")?)
}

#[tauri::command]
pub(super) fn wirl_close(app: AppHandle) {
    dismiss(&app);
}

#[tauri::command]
pub(super) fn subscribe_handoff(state: State<'_, Workspace>, updates: Channel<()>) {
    let mut channel = state.wirl.updates.lock().unwrap();
    if !state.wirl.waiting.lock().unwrap().is_empty() {
        let _ = updates.send(());
    }
    *channel = Some(updates);
}

#[derive(Serialize)]
struct HandoffInput {
    name: String,
    format: String,
    category: &'static str,
}

fn catalog_input(path: &std::path::Path, format: String) -> HandoffInput {
    use filewirl_core::files::FileFamily;
    let category = match filewirl_core::files::family(&format) {
        FileFamily::Image => "images",
        FileFamily::Pdf => "pdf",
        FileFamily::Document => "documents",
        FileFamily::Presentation => "presentations",
        FileFamily::Spreadsheet => "spreadsheets",
        FileFamily::Data => "data",
        FileFamily::Archive => "archives",
        FileFamily::Audio => "audio",
        FileFamily::Video => "video",
        FileFamily::Other if matches!(format.as_str(), "srt" | "vtt" | "ass" | "ssa") => "video",
        FileFamily::Other => "utilities",
    };
    HandoffInput {
        name: display_name(path),
        format,
        category,
    }
}

#[derive(Serialize)]
pub(super) struct Handoff {
    tool: Option<String>,
    files: Option<Vec<Selected>>,
    pdfs: usize,
    others: usize,
    skipped: Vec<String>,
    /// Ordered inputs for tool discovery. Raw paths stay in the host.
    inputs: Vec<HandoffInput>,
    /// Folders that were opened, and what kept others from opening.
    folders: Vec<folders::FolderFound>,
    problems: Vec<String>,
    /// Another launch arrived while this one was waiting.
    more: bool,
}

/// How far opening a selection has come. A total of zero means still counting.
#[derive(Clone, Serialize)]
pub(super) struct Opening {
    completed: usize,
    total: usize,
}

/// Stops opening a selection. Nothing from it is kept.
#[tauri::command]
pub(super) fn cancel_handoff(state: State<'_, Workspace>) {
    state.folder_cancel.store(true, Ordering::Release);
}

/// Which workspace receives the files: the tool decides, else each file's kind.
fn route(tool: Option<&str>, files: &[PathBuf]) -> SortedPaths {
    let mut sorted = sort_paths(files);
    let Some(tool) = tool else {
        return sorted;
    };
    if filewirl_core::files::file_tool_formats(tool).is_some() {
        sorted = SortedPaths {
            images: Vec::new(),
            pdfs: Vec::new(),
            others: files.to_vec(),
            skipped: Vec::new(),
        };
    }
    sorted
}

/// Classify the files using the engine's format detection, retaining order for
/// both the catalogue and each native workspace.
struct CatalogSelection {
    images: Vec<Selected>,
    pdfs: Vec<PathBuf>,
    generic: Vec<PathBuf>,
    inputs: Vec<HandoffInput>,
    skipped: Vec<String>,
}

/// `None` when `going`, told how many files are done, asks to stop.
fn catalog_selection(
    paths: &[PathBuf],
    mut going: impl FnMut(usize) -> bool,
) -> Option<CatalogSelection> {
    use filewirl_core::files::{FileFamily, detect_format, family};

    let mut selection = CatalogSelection {
        images: Vec::new(),
        pdfs: Vec::new(),
        generic: Vec::new(),
        inputs: Vec::new(),
        skipped: Vec::new(),
    };
    let mut seen = HashSet::new();
    for (done, path) in paths.iter().enumerate() {
        if !going(done) {
            return None;
        }
        let admitted = path.canonicalize().ok().filter(|p| p.is_file());
        let Some(path) = admitted else {
            selection.skipped.push(display_name(path));
            continue;
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        // A numbered part can contain the original file's signature.
        let numbered = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(rules::numbered_part);
        let format = if numbered {
            "file".into()
        } else {
            match detect_format(&path) {
                Ok(format) => format,
                Err(_) => {
                    selection.skipped.push(display_name(&path));
                    continue;
                }
            }
        };
        match family(&format) {
            FileFamily::Pdf => selection.pdfs.push(path.clone()),
            FileFamily::Image => match selected(path.clone()) {
                Ok(file) => selection.images.push(file),
                Err(_) => {
                    selection.skipped.push(display_name(&path));
                    continue;
                }
            },
            _ => {}
        }
        selection.inputs.push(catalog_input(&path, format));
        // Some PDF operations and all generic utilities use the Files workspace.
        selection.generic.push(path);
    }
    Some(selection)
}

/// Loads the waiting files as a new selection. `None` when nothing waits; an
/// error leaves them waiting for the page to try again.
#[tauri::command]
pub(super) async fn accept_handoff(
    app: AppHandle,
    progress: Channel<Opening>,
) -> Result<Option<Handoff>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Workspace>();
        if state.choosing.swap(true, Ordering::AcqRel) {
            return Err("Busy.".to_owned());
        }
        let _chooser = pdf::ChooserReset(&state.choosing);
        if state.inner.lock().unwrap().active.is_some() {
            return Err("Busy.".to_owned());
        }
        let Some(launch) = state.wirl.waiting.lock().unwrap().pop_front() else {
            return Ok(None);
        };
        let browse = launch.tool.is_none();
        state.folder_cancel.store(false, Ordering::Release);
        let mut told = std::time::Instant::now();
        let mut going = |completed: usize, total: usize| {
            if told.elapsed() > std::time::Duration::from_millis(80) {
                told = std::time::Instant::now();
                let _ = progress.send(Opening { completed, total });
            }
            !state.folder_cancel.load(Ordering::Acquire)
        };
        // An archive keeps its folders; every other tool works on the files.
        let opened = if launch.tool.as_deref() == Some("archive-create") {
            folders::Opened {
                files: launch.files,
                ..Default::default()
            }
        } else {
            match folders::open(launch.files, |found| going(found, 0)) {
                Some(opened) => opened,
                None => return Ok(None),
            }
        };
        let (admitted, others) = if browse {
            let total = opened.files.len();
            let Some(selection) = catalog_selection(&opened.files, |done| going(done, total))
            else {
                return Ok(None);
            };
            let others = selection
                .inputs
                .iter()
                .filter(|input| !matches!(input.category, "images" | "pdf"))
                .count();
            (selection, others)
        } else {
            let mut sorted = route(launch.tool.as_deref(), &opened.files);
            let mut images = Vec::new();
            for path in &sorted.images {
                match selected(path.clone()) {
                    Ok(file) => images.push(file),
                    Err(_) => sorted.skipped.push(display_name(path)),
                }
            }
            let others = sorted.others.len();
            (
                CatalogSelection {
                    images,
                    pdfs: sorted.pdfs,
                    generic: sorted.others,
                    inputs: Vec::new(),
                    skipped: sorted.skipped,
                },
                others,
            )
        };
        *state.folder_roots.lock().unwrap() = opened.roots;
        let pdfs = admitted.pdfs.len();
        let mut inner = state.inner.lock().unwrap();
        let files = (browse || !admitted.images.is_empty()).then(|| {
            inner.files = admitted.images;
            inner.files.clone()
        });
        if browse || pdfs > 0 {
            inner.pdfs.clear();
            inner.pdf_locked.clear();
            *state.pending_pdf_paths.lock().unwrap() = (pdfs > 0).then_some(admitted.pdfs);
        }
        if browse || others > 0 {
            inner.documents.clear();
            *state.pending_file_paths.lock().unwrap() =
                (!admitted.generic.is_empty()).then_some(admitted.generic);
        }
        Ok(Some(Handoff {
            tool: launch.tool,
            files,
            pdfs,
            others,
            skipped: admitted.skipped,
            inputs: admitted.inputs,
            folders: opened.folders,
            problems: opened.problems,
            more: !state.wirl.waiting.lock().unwrap().is_empty(),
        }))
    })
    .await
    .map_err(|_| "The files could not be opened.".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_made_during_an_action_waits_for_it() {
        let paths = |name: &str| vec![PathBuf::from(name)];
        let mut session = Session::default();
        session.offer(paths("/a.png"));
        session.job = Some(Arc::new(ActiveJob::default()));
        session.offer(paths("/b.png"));
        session.offer(paths("/c.png"));
        assert_eq!(session.files, paths("/a.png"));
        assert!(session.finish(paths("/a.webp")));
        assert_eq!(session.files, paths("/c.png"));
        assert!(session.job.is_none() && session.next.is_none() && session.made.is_empty());
        session.job = Some(Arc::new(ActiveJob::default()));
        assert!(!session.finish(paths("/c.webp")));
        assert_eq!(session.made, paths("/c.webp"));
    }

    #[test]
    fn a_drag_is_told_from_the_one_before_it() {
        assert_eq!(DragStage::Idle.ticket(), None);
        assert_eq!(DragStage::Armed(4).ticket(), Some(4));
        assert_eq!(DragStage::Held(4).ticket(), Some(4));
        assert_ne!(DragStage::Armed(5).ticket(), DragStage::Held(4).ticket());
    }

    #[test]
    fn the_wheel_stays_on_the_cursor_monitor_at_any_scale() {
        let screen = (0., 0., 1920., 1040.);
        assert_eq!(place((960., 520.), screen, 1.), (750, 310, 420));
        assert_eq!(place((0., 0.), screen, 1.), (0, 0, 420));
        assert_eq!(place((1919., 1039.), screen, 1.5), (1290, 410, 630));
        // A monitor left of the primary has negative coordinates.
        let left = (-2560., -200., 2560., 1400.);
        assert_eq!(place((-2559., -199.), left, 2.), (-2560, -200, 840));
        assert_eq!(place((10., 10.), (0., 0., 300., 200.), 1.), (0, 0, 200));
    }

    #[test]
    fn the_wheel_never_leaves_the_work_area() {
        // A taskbar at the top, a monitor to the right and one above, fractional scales.
        for area in [
            (0., 0., 1920., 1040.),
            (0., 40., 1920., 1040.),
            (1920., 0., 2560., 1400.),
            (-1280., -1024., 1280., 984.),
            (0., 0., 640., 360.),
            (0., 0., 420., 420.),
        ] {
            for scale in [1., 1.25, 1.5, 1.75, 2., 3.] {
                for fx in [-0.5, 0., 0.01, 0.5, 0.99, 1., 1.5] {
                    for fy in [-0.5, 0., 0.01, 0.5, 0.99, 1., 1.5] {
                        let cursor = (area.0 + area.2 * fx, area.1 + area.3 * fy);
                        let (x, y, side) = place(cursor, area, scale);
                        let (x, y, side) = (f64::from(x), f64::from(y), f64::from(side));
                        assert!(side <= area.2 && side <= area.3, "{area:?} {scale}");
                        assert!(
                            x >= area.0 && x + side <= area.0 + area.2,
                            "{area:?} {cursor:?} {scale}"
                        );
                        assert!(
                            y >= area.1 && y + side <= area.1 + area.3,
                            "{area:?} {cursor:?} {scale}"
                        );
                    }
                }
            }
        }
        // A cursor inside the screen, away from the edges, is centred under the wheel.
        assert_eq!(
            place((1000., 600.), (0., 0., 1920., 1080.), 1.25),
            (738, 338, 525)
        );
        // A cursor past the edge (the gap between two monitors) is pulled to the nearest one.
        assert_eq!(
            place((2500., 500.), (0., 0., 1920., 1080.), 1.),
            (1500, 290, 420)
        );
    }

    #[test]
    fn hand_off_routes_by_tool_and_keeps_order() {
        let paths: Vec<PathBuf> = ["/b.png", "/a.png", "/z.pdf", "/n.docx"]
            .map(PathBuf::from)
            .into();
        let plain = route(None, &paths);
        assert_eq!(plain.images, paths[..2]);
        assert_eq!(plain.pdfs, paths[2..3]);
        assert_eq!(plain.others, paths[3..]);
        let zip = route(Some("archive-create"), &paths);
        assert_eq!(zip.others, paths);
        assert!(zip.images.is_empty() && zip.pdfs.is_empty());
        assert_eq!(route(Some("resize"), &paths[..2]).images, paths[..2]);
    }

    #[test]
    fn handoff_catalog_keeps_input_order_and_detects_file_types() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, contents: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, contents).unwrap();
            path
        };
        let picture = folder.path().join("写真.png");
        image::RgbImage::from_pixel(4, 2, image::Rgb([25, 50, 100]))
            .save(&picture)
            .unwrap();
        let paths = vec![
            write("starts.csv", b"a,b\n"),
            picture,
            write("report.bin", b"%PDF-1.4\n"),
            write("speaker.wav", b"RIFF\0\0\0\0WAVE"),
            write("presentation.pptx", b"file"),
            write("doc.docx", b"file"),
            write("end.zip", b"PK\x03\x04"),
            write("movie.mp4", b"video"),
            write("movie.mp4.001", b"%PDF-1.4\n"),
            write("caption.srt", b"subtitle"),
            folder.path().join("removed.txt"),
        ];
        let mut with_duplicate = paths.clone();
        with_duplicate.push(paths[1].clone());
        let actual = catalog_selection(&with_duplicate, |_| true).unwrap();
        assert!(catalog_selection(&with_duplicate, |done| done < 3).is_none());
        assert_eq!(
            actual
                .inputs
                .iter()
                .map(|input| input.category)
                .collect::<Vec<_>>(),
            [
                "spreadsheets",
                "images",
                "pdf",
                "audio",
                "presentations",
                "documents",
                "archives",
                "video",
                "utilities",
                "video"
            ],
        );
        assert_eq!(actual.images[0].name, "写真.png");
        assert_eq!(actual.pdfs, [paths[2].canonicalize().unwrap()]);
        assert_eq!(
            actual.generic,
            paths[..10]
                .iter()
                .map(|p| p.canonicalize().unwrap())
                .collect::<Vec<_>>(),
        );
        assert_eq!(actual.skipped, ["removed.txt"]);
    }

    /// Every quick action Wirl offers, through the real worker.
    #[test]
    fn every_offered_quick_action_runs_in_the_worker() {
        if !super::super::test_engine::install_engine() {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().canonicalize().unwrap();
        let write = |name: &str, bytes: &[u8]| {
            let path = root.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let picture = |name: &str, shade: u8| {
            let path = root.join(name);
            image::RgbImage::from_pixel(48, 32, image::Rgb([shade, 90, 160]))
                .save(&path)
                .unwrap();
            path
        };
        let mut wave = Vec::new();
        wave.extend(b"RIFF");
        wave.extend((36u32 + 16000).to_le_bytes());
        wave.extend(b"WAVEfmt ");
        wave.extend(16u32.to_le_bytes());
        for value in [1u16, 1] {
            wave.extend(value.to_le_bytes());
        }
        wave.extend(44100u32.to_le_bytes());
        wave.extend(88200u32.to_le_bytes());
        for value in [2u16, 16] {
            wave.extend(value.to_le_bytes());
        }
        wave.extend(b"data");
        wave.extend(16000u32.to_le_bytes());
        wave.extend(vec![0u8; 16000]);

        let png = [picture("one é.png", 10), picture("two.png", 200)];
        let (facts, pages) = recognise(&png[..1]).unwrap();
        let job = ActiveJob::default();
        let run = perform(
            &WirlOperation::ImagesToPdf,
            &png[..1],
            &facts,
            &pages,
            &job,
            &|_, _| {},
        );
        let pdf = run.made.first().expect("a PDF").clone();
        let second = root.join("second.pdf");
        std::fs::copy(&pdf, &second).unwrap();
        // Cut off the end, as an interrupted download would.
        let whole = std::fs::read(&pdf).unwrap();
        let broken = write("broken.pdf", &whole[..whole.len() - 200]);
        assert!(recognise(std::slice::from_ref(&broken)).unwrap().0[0].damaged);
        let film = write(
            "screen.mp4",
            include_bytes!("../../../../../crates/core/tests/fixtures/codecs/h264-1080.mp4"),
        );
        assert!(recognise(std::slice::from_ref(&film)).unwrap().0[0].silent);
        let moving = root.join("moving.gif");
        let mut frames =
            image::codecs::gif::GifEncoder::new(std::fs::File::create(&moving).unwrap());
        for shade in [10, 200] {
            let still = image::RgbaImage::from_pixel(24, 16, image::Rgba([shade, 90, 160, 255]));
            frames.encode_frame(image::Frame::new(still)).unwrap();
        }
        drop(frames);
        assert!(recognise(std::slice::from_ref(&moving)).unwrap().0[0].animated);
        let selections: Vec<Vec<PathBuf>> = vec![
            vec![film],
            vec![moving.clone()],
            vec![moving, png[0].clone()],
            vec![broken],
            vec![write("s.srt", b"1\n00:00:01,000 --> 00:00:02,000\nHello\n")],
            vec![
                write("data.bin.001", b"first"),
                write("data.bin.002", b"second"),
            ],
            png.to_vec(),
            vec![picture("photo.jpg", 40)],
            vec![pdf.clone()],
            vec![pdf, second],
            vec![
                write("a.md", b"# Title\n\nText.\n"),
                write("b.md", b"More.\n"),
            ],
            vec![write("a.csv", b"a,b\n1,2\n"), write("b.csv", b"a,b\n3,4\n")],
            vec![write("a.json", br#"{"a":[1,2]}"#)],
            vec![write("a.wav", &wave), write("b.wav", &wave)],
            vec![png[0].clone(), root.join("a.md")],
        ];
        let mut ran = 0;
        for files in selections {
            let (facts, pages) = recognise(&files).unwrap();
            let before: Vec<_> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
            for slot in rules::wirl_slots(&facts, capabilities()) {
                let Some(operation) = slot.operation else {
                    continue;
                };
                if matches!(
                    operation,
                    WirlOperation::Studio { .. } | WirlOperation::MoreTools
                ) {
                    continue;
                }
                let run = perform(&operation, &files, &facts, &pages, &job, &|_, _| {});
                let problems: Vec<_> = run.failures.iter().map(|f| &f.message).collect();
                if !problems.is_empty()
                    && problems
                        .iter()
                        .all(|m| super::super::test_engine::asks_for_ffmpeg(m))
                {
                    assert!(run.made.is_empty(), "{} left {:?}", slot.id, run.made);
                    continue;
                }
                assert!(problems.is_empty(), "{} {files:?}: {problems:?}", slot.id);
                assert!(!run.made.is_empty(), "{} made nothing", slot.id);
                assert!(run.made.iter().all(|m| m.exists() && !files.contains(m)));
                ran += 1;
            }
            let after: Vec<_> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
            assert_eq!(before, after, "originals changed");
        }
        assert!(ran > 20, "only {ran} actions ran");
    }

    #[test]
    fn quick_actions_write_beside_originals_only_for_runnable_positions() {
        let job = ActiveJob::default();
        let run = perform(
            &WirlOperation::MoreTools,
            &[PathBuf::from("/x.png")],
            &[],
            &[],
            &job,
            &|_, _| {},
        );
        assert!(run.made.is_empty() && run.failures.len() == 1);
    }
}
