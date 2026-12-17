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
    waiting: Mutex<Option<Launch>>,
    updates: Mutex<Option<Channel<()>>>,
    session: Mutex<Session>,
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

/// Whether Studio's page is ready to be handed files.
pub(super) fn listening(app: &AppHandle) -> bool {
    app.state::<Workspace>()
        .wirl
        .updates
        .lock()
        .unwrap()
        .is_some()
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
    *state.wirl.waiting.lock().unwrap() = Some(launch);
    if let Some(updates) = &*state.wirl.updates.lock().unwrap() {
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

fn open_wheel(app: &AppHandle, files: Vec<PathBuf>) -> tauri::Result<()> {
    let state = app.state::<Workspace>();
    // A running action keeps its wheel; the new selection follows it.
    state.wirl.session.lock().unwrap().offer(files);
    let window = match app.get_webview_window(LABEL) {
        Some(window) => {
            window.eval("location.reload()")?;
            window
        }
        None => {
            let builder =
                WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("wirl.html".into()))
                    .title("Filewirl Wirl")
                    .inner_size(SIDE, SIDE)
                    .decorations(false)
                    .resizable(false)
                    .maximizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .shadow(false)
                    .disable_drag_drop_handler()
                    .visible(false);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.transparent(true);
            builder.build()?
        }
    };
    position(app, &window);
    window.show()?;
    window.set_focus()?;
    Ok(())
}

/// Closes the wheel. A running action continues unseen; with nothing running
/// and Studio never shown, the app quits.
pub(super) fn dismiss(app: &AppHandle) {
    let state = app.state::<Workspace>();
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    {
        let mut session = state.wirl.session.lock().unwrap();
        if session.job.is_some() {
            // Closing also gives up a selection that was waiting its turn.
            session.next = None;
            drop(session);
            let _ = window.hide();
            return;
        }
    }
    let studio = app
        .get_webview_window("studio")
        .is_some_and(|w| w.is_visible().unwrap_or(true));
    let waiting = state.wirl.waiting.lock().unwrap().is_some();
    if studio || waiting || crate::tray::holds_studio(app) {
        let _ = window.destroy();
    } else {
        app.exit(0);
    }
}

/// Closing Studio while Wirl works only hides Studio.
pub(super) fn wirl_is_working(state: &Workspace) -> bool {
    state.wirl.session.lock().unwrap().job.is_some()
}

fn capabilities() -> WirlCapabilities {
    let engine = runner::media_engine();
    WirlCapabilities {
        audio_outputs: filewirl_core::files::audio_outputs_with(engine.as_deref()),
        video_outputs: filewirl_core::files::video_outputs_with(engine.as_deref()),
        media_engine: engine.is_some(),
    }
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
                    let fact = WirlFile::new(&format);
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
        let names = files.iter().take(5).map(|p| display_name(p)).collect();
        let (facts, pages) = if files.len() > rules::MAX_FILES {
            (Vec::new(), Vec::new())
        } else {
            recognise(&files)?
        };
        let slots = rules::wirl_slots(&facts, &capabilities()).to_vec();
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
    cancelled: bool,
}

struct Run {
    made: Vec<PathBuf>,
    failures: Vec<Failure>,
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
    };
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
                    Ok(done) => run.made.push(done.output),
                    // Stopping on request is not a failure of the file.
                    Err(_) if job.cancelled() => break,
                    Err(message) => run.failures.push(Failure {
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
        .map(|done| vec![done.output]),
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
        .map(|done| vec![done.output]),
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
                request.pages = pages
                    .iter()
                    .enumerate()
                    .map(|(source, &last)| filewirl_core::PdfPageRun(source as u16, 1, last, 0))
                    .collect();
            }
            runner::edit_pdfs(&request, job, |_, _, _| {}).map(|done| vec![done.output])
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
        .map(|done| done.outputs.into_iter().map(|o| o.path).collect()),
        WirlOperation::Studio { .. } | WirlOperation::MoreTools => {
            Err("This action opens Studio.".into())
        }
    };
    match result {
        Ok(made) => run.made = made,
        Err(_) if job.cancelled() => {}
        Err(message) => run.failures.push(Failure {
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
    if next && let Some(window) = &window {
        let _ = window.eval("location.reload()");
    }
    let run = run.map_err(|_| "The task ended unexpectedly.".to_owned())?;
    let cancelled = job.cancelled();
    crate::notify::finished(&app, run.made.len(), run.failures.len(), cancelled);
    let done = WirlDone {
        names: run.made.iter().take(3).map(|p| display_name(p)).collect(),
        made: run.made.len(),
        failures: run.failures,
        cancelled,
    };
    if hidden {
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
    if state.wirl.waiting.lock().unwrap().is_some() {
        let _ = updates.send(());
    }
    *state.wirl.updates.lock().unwrap() = Some(updates);
}

#[derive(Serialize)]
pub(super) struct Handoff {
    tool: Option<String>,
    /// Images now selected, in order; absent when none were handed over.
    files: Option<Vec<Selected>>,
    /// PDFs and other files waiting for their workspace.
    pdfs: usize,
    others: usize,
    skipped: Vec<String>,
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

/// Loads the waiting files as a new selection. `None` when nothing waits; an
/// error leaves them waiting for the page to try again.
#[tauri::command]
pub(super) async fn accept_handoff(app: AppHandle) -> Result<Option<Handoff>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Workspace>();
        let Some(launch) = state.wirl.waiting.lock().unwrap().clone() else {
            return Ok(None);
        };
        if state.inner.lock().unwrap().active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Busy.".to_owned());
        }
        state.wirl.waiting.lock().unwrap().take();
        let mut sorted = route(launch.tool.as_deref(), &launch.files);
        let mut images = Vec::new();
        for path in &sorted.images {
            // One unreadable image is named; the rest still open.
            match selected(path.clone()) {
                Ok(file) => images.push(file),
                Err(_) => sorted.skipped.push(display_name(path)),
            }
        }
        let (pdfs, others) = (sorted.pdfs.len(), sorted.others.len());
        let mut inner = state.inner.lock().unwrap();
        let files = (!images.is_empty()).then(|| {
            inner.files = images;
            inner.files.clone()
        });
        if pdfs > 0 {
            inner.pdfs.clear();
            inner.pdf_locked.clear();
            *state.pending_pdf_paths.lock().unwrap() = Some(sorted.pdfs);
        }
        if others > 0 {
            inner.documents.clear();
            *state.pending_file_paths.lock().unwrap() = Some(sorted.others);
        }
        Ok(Some(Handoff {
            tool: launch.tool,
            files,
            pdfs,
            others,
            skipped: sorted.skipped,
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

    /// Every quick action Wirl offers, through the real worker. Needs the
    /// engine: FILEWIRL_TEST_ENGINE=target/debug/filewirl cargo test -- --ignored
    #[test]
    #[ignore = "needs a built engine"]
    fn every_offered_quick_action_runs_in_the_worker() {
        let engine = std::env::var_os("FILEWIRL_TEST_ENGINE").expect("FILEWIRL_TEST_ENGINE");
        let beside = std::env::current_exe()
            .unwrap()
            .with_file_name("filewirl-engine");
        std::fs::copy(engine, &beside).unwrap();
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
        let selections: Vec<Vec<PathBuf>> = vec![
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
            for slot in rules::wirl_slots(&facts, &capabilities()) {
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
