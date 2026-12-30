use crate::handoff;
use crate::history::{History, HistoryView, StoredEntry, StoredOutput};
use crate::runner::{self, ActiveJob};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use filewirl_core::{Cancellation, Crop, Format, ImageInfo, Options};
#[cfg(test)]
use image::{DynamicImage, ImageDecoder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{Manager, State, ipc::Channel};
#[cfg(not(feature = "ui-driver"))]
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

mod files;
mod folders;
use crate::updater::{self, Updater};
use crate::updates::*;
mod pdf;
mod settings;
// Not on Windows, where a test program that starts Tauri's mock runtime may not
// load; the payloads and the commands reading them are the same everywhere.
#[cfg(test)]
mod test_engine;
#[cfg(all(test, not(windows)))]
mod ui_contract;
mod wirl;
#[cfg(target_os = "linux")]
pub(crate) use wirl::awaits_files as wirl_awaits_files;
#[cfg(not(target_os = "macos"))]
pub(crate) use wirl::{choose as choose_for_wirl, show_studio};
pub(crate) use wirl::{
    drag_began as wirl_drag_began, drag_ended as wirl_drag_ended, prepare as wirl_prepare,
    rest as wirl_rest,
};

#[derive(Clone, Serialize)]
struct Selected {
    id: String,
    name: String,
    info: Summary,
    preview: Option<String>,
    #[serde(skip)]
    path: PathBuf,
}
#[derive(Clone, Serialize)]
struct Summary {
    icon_images: Vec<filewirl_core::IconImage>,
    format: Format,
    width: u32,
    height: u32,
    bytes: u64,
    alpha: bool,
    icc: bool,
    editable: bool,
}
impl From<ImageInfo> for Summary {
    fn from(i: ImageInfo) -> Self {
        Self {
            icon_images: i.icon_images,
            format: i.format,
            width: i.width,
            height: i.height,
            bytes: i.bytes,
            alpha: i.has_alpha,
            icc: i.has_icc_profile,
            editable: i.colour_editable,
        }
    }
}
#[derive(Clone, Serialize)]
struct Destination {
    id: String,
    name: String,
    #[serde(skip)]
    directory: PathBuf,
}
fn destination(directory: PathBuf) -> Result<Destination, String> {
    let directory = directory
        .canonicalize()
        .map_err(|_| "The selected output folder is unavailable.")?;
    if !directory.is_dir() {
        return Err("Choose an existing output folder.".into());
    }
    Ok(Destination {
        id: Uuid::new_v4().to_string(),
        name: directory
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Selected folder".into()),
        directory,
    })
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JobAttachments {
    watermark_id: Option<String>,
    output_directory_id: Option<String>,
    /// Areas to hide, per input id, in that image's own pixels.
    #[serde(default)]
    redactions: HashMap<String, Vec<filewirl_core::Redaction>>,
}
#[derive(Clone, Serialize)]
struct UtilityFile {
    id: String,
    name: String,
    bytes: u64,
    #[serde(skip)]
    path: PathBuf,
}
fn utility_file(path: PathBuf) -> Result<UtilityFile, String> {
    let path = path
        .canonicalize()
        .map_err(|_| "The selected file is unavailable.")?;
    let metadata = path
        .metadata()
        .map_err(|_| "The selected file is unavailable.")?;
    if !metadata.is_file() {
        return Err("Choose a regular file, not a folder or device.".into());
    }
    Ok(UtilityFile {
        id: Uuid::new_v4().to_string(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        bytes: metadata.len(),
        path,
    })
}
#[derive(Serialize)]
struct HashResult {
    input_id: String,
    name: String,
    sha256: String,
    bytes: u64,
}
#[derive(Serialize)]
struct HashResults {
    results: Vec<HashResult>,
    failures: Vec<Failure>,
    cancelled: bool,
}
#[derive(Clone, Serialize)]
struct HashProgress {
    input_id: String,
    stage: String,
    completed_bytes: Option<u64>,
    total_bytes: Option<u64>,
}
#[derive(Clone, Serialize)]
struct AnimationSelection {
    #[serde(flatten)]
    file: UtilityFile,
    info: filewirl_core::AnimationInfo,
}
#[derive(Serialize)]
struct AnimationSaved {
    id: String,
    name: String,
    index: u16,
    width: u32,
    height: u32,
    bytes: u64,
    delay_ms: u32,
}
#[derive(Serialize)]
struct AnimationGroupSaved {
    id: String,
    name: String,
    frames: u16,
    width: u32,
    height: u32,
    bytes: u64,
}
#[derive(Clone, Serialize)]
struct FrameExportProgress {
    stage: String,
    completed_frames: Option<u16>,
    total_frames: Option<u16>,
}
/// The last edit preview's file, deleted with its folder when another replaces it.
struct Trial {
    id: String,
    path: PathBuf,
    _folder: tempfile::TempDir,
}
#[derive(Default)]
struct Inner {
    trial: Option<Trial>,
    animation: Option<AnimationSelection>,
    output_order: VecDeque<String>,
    files: Vec<Selected>,
    watermark: Option<Selected>,
    destination: Option<Destination>,
    /// Tokens issued for the default output folder.
    granted: Vec<Destination>,
    utility_files: Vec<UtilityFile>,
    pdfs: Vec<pdf::PdfDocument>,
    pdf_locked: Vec<pdf::LockedPdf>,
    documents: Vec<files::OpenFile>,
    outputs: HashMap<String, PathBuf>,
    active: Option<Arc<ActiveJob>>,
    /// A look at files that writes nothing, such as the new names of a rename.
    /// It holds nothing up: work the person starts goes ahead beside it.
    looking: Option<Arc<ActiveJob>>,
}
const MAX_REMEMBERED_OUTPUTS: usize = 20_000;
impl Inner {
    /// Saved results stay openable for the whole session, whatever is chosen
    /// afterwards. Only the oldest are forgotten, to bound memory.
    fn remember_output(&mut self, id: String, path: PathBuf) {
        self.outputs.insert(id.clone(), path);
        self.output_order.push_back(id);
        while self.output_order.len() > MAX_REMEMBERED_OUTPUTS {
            if let Some(expired) = self.output_order.pop_front() {
                self.outputs.remove(&expired);
            }
        }
    }

    fn output_directory(&self, id: Option<&str>) -> Result<Option<PathBuf>, String> {
        id.map(|id| {
            self.destination
                .iter()
                .chain(&self.granted)
                .find(|folder| folder.id == id)
                .map(|folder| folder.directory.clone())
                .ok_or_else(|| "This output folder selection expired. Choose it again.".into())
        })
        .transpose()
    }

    fn watermark_path(&self, id: Option<&str>, enabled: bool) -> Result<Option<PathBuf>, String> {
        match (id, enabled) {
            (None, false) => Ok(None),
            (Some(id), true) => self
                .watermark
                .as_ref()
                .filter(|file| file.id == id)
                .map(|file| Some(file.path.clone()))
                .ok_or_else(|| "This image watermark expired. Choose it again.".into()),
            _ => Err("Choose an image watermark and enable its settings together.".into()),
        }
    }

    fn preview_path(&self, id: &str) -> Result<PathBuf, String> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| file.path.clone())
            // Pictures chosen in the file tools, such as a photo of a page to read.
            .or_else(|| {
                let document = self.documents.iter().find(|file| file.id == id)?;
                Some(document.path.clone())
            })
            .or_else(|| self.outputs.get(id).cloned())
            .or_else(|| {
                let trial = self.trial.as_ref().filter(|t| t.id == id)?;
                Some(trial.path.clone())
            })
            .ok_or_else(|| "This image token expired.".to_owned())
    }
    fn utility_selection(&self, ids: &[String]) -> Result<Vec<UtilityFile>, String> {
        if ids.is_empty() {
            return Err("Choose at least one file.".into());
        }
        let mut files: Vec<UtilityFile> = Vec::new();
        for id in ids {
            let file = self
                .utility_files
                .iter()
                .find(|file| &file.id == id)
                .ok_or("This selection expired. Choose the file again.")?;
            if files.iter().any(|file| &file.id == id) {
                return Err("Duplicate input token.".into());
            }
            files.push(file.clone());
        }
        Ok(files)
    }
    fn input_selection(&self, ids: &[String]) -> Result<Vec<Selected>, String> {
        if ids.is_empty() {
            return Err("Choose at least one image.".into());
        }
        let mut files = Vec::new();
        for id in ids {
            let item = self
                .files
                .iter()
                .find(|file| &file.id == id)
                .ok_or("This selection expired. Choose the file again.")?;
            if files.iter().any(|file: &Selected| &file.id == id) {
                return Err("Duplicate input token.".into());
            }
            files.push(item.clone());
        }
        Ok(files)
    }
}
#[derive(Default)]
struct Workspace {
    inner: Mutex<Inner>,
    choosing: AtomicBool,
    smoke_receipt: Option<PathBuf>,
    closing: AtomicBool,
    previewing: Arc<AtomicBool>,
    smoke_mode: SmokeMode,
    smoke_animation: bool,
    smoke_all_frames: bool,
    smoke_checksum: bool,
    smoke_palette: bool,
    smoke_metadata: bool,
    smoke_preview: bool,
    smoke_edit_preview: bool,
    smoke_crop: Option<Crop>,
    pending_open_paths: Mutex<Option<Vec<PathBuf>>>,
    wirl: wirl::Hub,
    laid_out: files::LaidOut,
    /// PDFs dropped or opened outside the PDF workspace, waiting for it to open.
    pending_pdf_paths: Mutex<Option<Vec<PathBuf>>>,
    /// Documents, sheets, audio and other files waiting for the Files workspace.
    pending_file_paths: Mutex<Option<Vec<PathBuf>>>,
    /// The opened folder each waiting file came from, so results keep its layout.
    folder_roots: Mutex<HashMap<PathBuf, PathBuf>>,
    /// Set to stop reading a folder that was opened.
    folder_cancel: AtomicBool,
    /// The page with its own file list that takes drops now: Verify a file, or Extract GIF frames.
    page_drop: Mutex<Option<(DropPage, Channel<PageDropUpdate>)>>,
    file_drop_enabled: AtomicBool,
    /// On a section page, the extensions that belong there; `None` takes any file.
    file_drop_takes: Mutex<Option<Vec<String>>>,
    file_drop_updates: Mutex<Option<Channel<files::FileDropUpdate>>>,
    drop_enabled: AtomicBool,
    /// Multi-image tools add dropped images to the selection instead of replacing it.
    drop_append: AtomicBool,
    /// Home and All tools route a drop to the tool chooser, like Wirl's More tools.
    drop_catalog: AtomicBool,
    drop_updates: Mutex<Option<Channel<ImageDropUpdate>>>,
    drop_cancel: Mutex<Option<Arc<Cancellation>>>,
    pdf_drop_enabled: AtomicBool,
    /// The PDF page is open without a tool, so other files go to their own tools.
    pdf_drop_landing: AtomicBool,
    pdf_drop_updates: Mutex<Option<Channel<pdf::PdfDropUpdate>>>,
    /// View menu zoom commands: 1 larger, -1 smaller, 0 actual size.
    zoom_updates: Mutex<Option<Channel<i8>>>,
    smoke_resize: Option<Options>,
    smoke_image_pdf: bool,
    smoke_format: Option<Format>,
}
#[derive(PartialEq, Clone, Copy, Default)]
enum SmokeMode {
    #[default]
    Convert,
    Cancel,
    Close,
}
struct PreviewPermit(Arc<AtomicBool>);
impl PreviewPermit {
    fn acquire(flag: &Arc<AtomicBool>) -> Result<Self, String> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Another preview is loading.".to_owned())?;
        Ok(Self(flag.clone()))
    }
}
impl Drop for PreviewPermit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
#[derive(Serialize)]
struct Bootstrap {
    host_settings: bool,
    /// The most pixels a picture may have on this computer.
    max_pixels: u64,
    image_pdf: bool,
    all_frames: bool,
    animation: bool,
    format: Option<Format>,
    destination: Option<Destination>,
    files: Vec<Selected>,
    watermark: Option<Selected>,
    smoke: bool,
    checksum: bool,
    palette: bool,
    metadata: bool,
    preview: bool,
    edit_preview: bool,
    crop: Option<Crop>,
    drop_smoke: bool,
    resize: Option<Options>,
}
#[derive(Serialize)]
struct EditPreview {
    /// Names the kept file for `preview_detail`.
    detail_id: Option<String>,
    webp_compression: Option<filewirl_core::WebpCompression>,
    quality: Option<u8>,
    gif_transparency: Option<filewirl_core::GifTransparency>,
    icon_images: Vec<filewirl_core::IconImage>,
    png_compression: Option<filewirl_core::PngCompression>,
    input_id: String,
    width: u32,
    height: u32,
    bytes: u64,
    image: Option<String>,
    metadata_retained: Vec<String>,
    notices: Vec<String>,
}
#[derive(Clone, Serialize)]
struct Progress {
    input_id: String,
    stage: String,
}
#[derive(Serialize)]
struct ResultFile {
    webp_compression: Option<filewirl_core::WebpCompression>,
    quality: Option<u8>,
    gif_transparency: Option<filewirl_core::GifTransparency>,
    icon_images: Vec<filewirl_core::IconImage>,
    png_compression: Option<filewirl_core::PngCompression>,
    metadata_retained: Vec<String>,
    notices: Vec<String>,
    id: String,
    name: String,
    input_name: String,
    input_id: String,
    bytes: u64,
    width: u32,
    height: u32,
    preview: Option<String>,
}
#[derive(Serialize)]
struct Failure {
    input_id: String,
    name: String,
    message: String,
}
#[derive(Serialize)]
struct JobResults {
    results: Vec<ResultFile>,
    failures: Vec<Failure>,
    cancelled: bool,
}

fn preview(path: &std::path::Path, width: u32, height: u32) -> Option<String> {
    if filewirl_core::decodes_out_of_process(path) {
        let png = runner::preview(
            path,
            width.try_into().ok()?,
            height.try_into().ok()?,
            None,
            &ActiveJob::default(),
        )
        .ok()?;
        return Some(format!("data:image/png;base64,{png}"));
    }
    let result = filewirl_core::make_preview(path, width, height, &Cancellation::default()).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(result.png)
    ))
}
fn selected(path: PathBuf) -> Result<Selected, String> {
    selected_with_cancel(path, &Cancellation::default())
}
fn selected_with_cancel(path: PathBuf, cancel: &Cancellation) -> Result<Selected, String> {
    // One unreadable file refuses a selection, so say which one it is.
    let named = |message: String| format!("{}: {message}", display_name(&path));
    let info = filewirl_core::inspect(&path, cancel).map_err(|e| named(e.to_string()))?;
    let path = path.canonicalize().map_err(|e| named(e.to_string()))?;
    Ok(Selected {
        id: Uuid::new_v4().to_string(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        preview: None,
        info: info.into(),
        path,
    })
}
#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum ImageDropUpdate {
    Hover {
        count: usize,
    },
    Leave,
    Loading,
    Accepted {
        files: Vec<Selected>,
        /// PDFs from the same drop, waiting for the PDF workspace.
        pdfs: usize,
        /// Other files from the same drop, waiting for the Files workspace.
        others: usize,
        /// Names of dropped files Filewirl cannot open yet.
        skipped: Vec<String>,
    },
    /// Only PDFs arrived: the page opens the PDF workspace, which takes them.
    Pdfs {
        count: usize,
        others: usize,
        skipped: Vec<String>,
    },
    /// Only documents, sheets, audio and other files arrived: the page opens
    /// the Files workspace, which takes them.
    Files {
        count: usize,
        skipped: Vec<String>,
    },
    Cancelled,
    Failed {
        message: String,
    },
}
#[tauri::command]
fn subscribe_interface_zoom(state: State<'_, Workspace>, updates: Channel<i8>) {
    *state.zoom_updates.lock().unwrap() = Some(updates);
}

/// macOS keeps zoom commands in the View menu, which also makes the
/// shortcuts discoverable. Other platforms rely on the page's own shortcuts.
#[cfg(target_os = "macos")]
fn add_zoom_menu(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
    let menu = Menu::default(app.handle())?;
    for item in menu.items()? {
        if let MenuItemKind::Submenu(view) = item
            && view.text()? == "View"
        {
            view.prepend_items(&[
                &MenuItem::with_id(app, "zoom-reset", "Actual Size", true, Some("CmdOrCtrl+0"))?,
                &MenuItem::with_id(app, "zoom-in", "Zoom In", true, Some("CmdOrCtrl+="))?,
                &MenuItem::with_id(app, "zoom-out", "Zoom Out", true, Some("CmdOrCtrl+-"))?,
                &PredefinedMenuItem::separator(app)?,
            ])?;
        }
    }
    app.set_menu(menu)?;
    Ok(())
}

#[tauri::command]
fn subscribe_image_drop(state: State<'_, Workspace>, updates: Channel<ImageDropUpdate>) {
    if let Some(cancel) = state.drop_cancel.lock().unwrap().take() {
        cancel.cancel();
    }
    state.drop_enabled.store(false, Ordering::Release);
    // A page reloaded with a tool open may have left that tool's drop target on.
    state.pdf_drop_enabled.store(false, Ordering::Release);
    state.file_drop_enabled.store(false, Ordering::Release);
    *state.drop_updates.lock().unwrap() = Some(updates);
}
#[tauri::command]
fn enable_image_drop(
    window: tauri::Window,
    state: State<'_, Workspace>,
    enabled: bool,
    append: Option<bool>,
    catalog: Option<bool>,
) {
    state
        .drop_catalog
        .store(catalog.unwrap_or(false), Ordering::Release);
    state
        .drop_append
        .store(append.unwrap_or(false), Ordering::Release);
    state.drop_enabled.store(enabled, Ordering::Release);
    if !enabled && let Some(cancel) = &*state.drop_cancel.lock().unwrap() {
        cancel.cancel();
    }
    if enabled {
        let paths = state.pending_open_paths.lock().unwrap().take();
        if let Some(paths) = paths {
            image_drop(
                &window,
                &tauri::DragDropEvent::Drop {
                    paths,
                    position: tauri::PhysicalPosition::new(0., 0.),
                },
            );
        }
    }
}
#[tauri::command]
fn cancel_image_drop(state: State<'_, Workspace>) {
    if let Some(cancel) = &*state.drop_cancel.lock().unwrap() {
        cancel.cancel();
    }
}
/// Opens images one by one. A damaged one is left out and named, so it doesn't
/// cost the others; only when none opens is the whole selection refused.
fn inspect_dropped_images(
    paths: Vec<PathBuf>,
    cancel: &Cancellation,
) -> Result<OpenedImages, String> {
    if paths.is_empty() {
        return Err("Drop at least one image.".into());
    }
    let mut seen = HashSet::new();
    let mut opened = OpenedImages::default();
    let mut first_problem = None;
    for path in paths {
        cancel.check().map_err(|e| e.to_string())?;
        let name = display_name(&path);
        let result = match std::fs::canonicalize(&path) {
            Ok(path) if !seen.insert(path.clone()) => continue,
            Ok(path) => selected_with_cancel(path, cancel),
            Err(e) => Err(format!("{name}: {e}")),
        };
        match result {
            Ok(file) => opened.files.push(file),
            Err(problem) => {
                first_problem.get_or_insert(problem);
                opened.skipped.push(name);
            }
        }
    }
    cancel.check().map_err(|e| e.to_string())?;
    match first_problem {
        Some(problem) if opened.files.is_empty() => Err(problem),
        _ => Ok(opened),
    }
}
/// Images that opened, and the names of those that did not.
#[derive(Default, Serialize)]
struct OpenedImages {
    files: Vec<Selected>,
    skipped: Vec<String>,
}
/// The existing selection followed by new files it does not already hold.
fn append_selection(existing: &[Selected], new: Vec<Selected>) -> Vec<Selected> {
    let mut all = existing.to_vec();
    for file in new {
        if !all.iter().any(|old| old.path == file.path) {
            all.push(file);
        }
    }
    all
}
fn finish_image_drop(
    inner: &mut Inner,
    result: Result<Vec<Selected>, String>,
    cancel: &Cancellation,
    enabled: bool,
) -> ImageDropUpdate {
    if cancel.check().is_err() || !enabled {
        return ImageDropUpdate::Cancelled;
    }
    match result {
        Ok(files) => {
            inner.files = files.clone();
            ImageDropUpdate::Accepted {
                files,
                pdfs: 0,
                others: 0,
                skipped: Vec::new(),
            }
        }
        Err(message) => ImageDropUpdate::Failed { message },
    }
}
/// Files waiting for a workspace, once it accepts them. Without a listener they
/// keep waiting: sent now, they would be lost.
fn take_waiting<T>(
    enabled: bool,
    listener: &Mutex<Option<T>>,
    waiting: &Mutex<Option<Vec<PathBuf>>>,
) -> Option<Vec<PathBuf>> {
    (enabled && listener.lock().unwrap().is_some())
        .then(|| waiting.lock().unwrap().take())
        .flatten()
}
/// Each open workspace takes the drops meant for it; Home and image tools the rest.
pub fn dropped(window: &tauri::Window, event: &tauri::DragDropEvent) {
    if window.label() != "studio"
        || (!page_drop(window, event)
            && !pdf::pdf_drop(window, event)
            && !files::file_drop(window, event))
    {
        image_drop(window, event);
    }
}
fn image_drop(window: &tauri::Window, event: &tauri::DragDropEvent) {
    if window.label() != "studio" {
        return;
    }
    let state = window.state::<Workspace>();
    if !state.drop_enabled.load(Ordering::Acquire) {
        return;
    }
    let Some(updates) = state.drop_updates.lock().unwrap().clone() else {
        return;
    };
    match event {
        tauri::DragDropEvent::Enter { paths, .. } => {
            if !state.choosing.load(Ordering::Acquire)
                && state.inner.lock().unwrap().active.is_none()
            {
                let _ = updates.send(ImageDropUpdate::Hover { count: paths.len() });
            }
        }
        tauri::DragDropEvent::Leave => {
            let _ = updates.send(ImageDropUpdate::Leave);
        }
        tauri::DragDropEvent::Drop { paths, .. } => {
            let inner = state.inner.lock().unwrap();
            if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
                return;
            }
            if paths.is_empty() {
                let _ = updates.send(ImageDropUpdate::Failed {
                    message: "Drop at least one image.".into(),
                });
                return;
            }
            // The installed-app smoke run checks native admission, so it stays here.
            if state.drop_catalog.load(Ordering::Acquire) && state.smoke_receipt.is_none() {
                drop(inner);
                open_catalog(window.app_handle(), paths.clone());
                let _ = updates.send(ImageDropUpdate::Leave);
                return;
            }
            // Mixed drops are grouped, not refused: images open here, PDFs
            // wait for the PDF workspace and other files are named.
            // A folder dropped on an open tool stands for the files inside it.
            let opened = folders::open(paths.clone(), |_| true).unwrap_or_default();
            let mut sorted = sort_paths(&opened.files);
            sorted.skipped.extend(opened.problems);
            let others = sorted.others.len();
            if others > 0 {
                *state.pending_file_paths.lock().unwrap() = Some(sorted.others.clone());
            }
            if sorted.images.is_empty() {
                let update = if !sorted.pdfs.is_empty() {
                    let count = sorted.pdfs.len();
                    *state.pending_pdf_paths.lock().unwrap() = Some(sorted.pdfs);
                    ImageDropUpdate::Pdfs {
                        count,
                        others,
                        skipped: sorted.skipped,
                    }
                } else if others > 0 {
                    ImageDropUpdate::Files {
                        count: others,
                        skipped: sorted.skipped,
                    }
                } else {
                    ImageDropUpdate::Failed {
                        message: unsupported_message(&sorted.skipped),
                    }
                };
                let _ = updates.send(update);
                return;
            }
            if state.choosing.swap(true, Ordering::AcqRel) {
                return;
            }
            let cancel = Arc::new(Cancellation::default());
            *state.drop_cancel.lock().unwrap() = Some(cancel.clone());
            if updates.send(ImageDropUpdate::Loading).is_err() {
                state.choosing.store(false, Ordering::Release);
                state.drop_cancel.lock().unwrap().take();
                return;
            }
            let pdf_count = sorted.pdfs.len();
            let mut skipped = sorted.skipped;
            let pending_pdfs = (!sorted.pdfs.is_empty()).then_some(sorted.pdfs);
            let paths = sorted.images;
            let window = window.clone();
            drop(inner);
            tauri::async_runtime::spawn_blocking(move || {
                let state = window.state::<Workspace>();
                struct Reset<'a>(&'a AtomicBool);
                impl Drop for Reset<'_> {
                    fn drop(&mut self) {
                        self.0.store(false, Ordering::Release);
                    }
                }
                let reset = Reset(&state.choosing);
                let result = inspect_dropped_images(paths, &cancel).map(|opened| {
                    skipped.extend(opened.skipped);
                    opened.files
                });
                let mut inner = state.inner.lock().unwrap();
                let result = if state.drop_append.load(Ordering::Acquire) {
                    result.map(|new| append_selection(&inner.files, new))
                } else {
                    result
                };
                let mut update = finish_image_drop(
                    &mut inner,
                    result,
                    &cancel,
                    state.drop_enabled.load(Ordering::Acquire),
                );
                if let ImageDropUpdate::Accepted {
                    pdfs,
                    others: o,
                    skipped: s,
                    ..
                } = &mut update
                {
                    *pdfs = pdf_count;
                    *o = others;
                    *s = skipped;
                    if let Some(paths) = pending_pdfs {
                        *state.pending_pdf_paths.lock().unwrap() = Some(paths);
                    }
                }
                state.drop_cancel.lock().unwrap().take();
                // Commit the whole selection before admitting another operation.
                drop(reset);
                let _ = updates.send(update);
            });
        }
        _ => {}
    }
}
/// Open-document events follow the same category handoff as a second launch.
/// The automated installed-app smoke path still exercises native drop admission.
#[cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(dead_code))]
fn open_paths(app: &tauri::AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<Workspace>();
    if state.smoke_receipt.is_none() {
        wirl::dispatch(
            app,
            handoff::Launch {
                mode: handoff::Mode::Studio,
                tool: None,
                files: paths,
            },
        );
        return;
    }
    let Some(webview) = app.get_webview_window("studio") else {
        *state.pending_open_paths.lock().unwrap() = Some(paths);
        return;
    };
    let _ = webview.show();
    let _ = webview.set_focus();
    if state.drop_enabled.load(Ordering::Acquire) {
        let window = webview.as_ref().window();
        image_drop(
            &window,
            &tauri::DragDropEvent::Drop {
                paths,
                position: tauri::PhysicalPosition::new(0., 0.),
            },
        );
    } else {
        *state.pending_open_paths.lock().unwrap() = Some(paths);
    }
}
#[tauri::command]
fn selection(state: State<'_, Workspace>) -> Bootstrap {
    bootstrap(&state)
}
fn bootstrap(state: &Workspace) -> Bootstrap {
    let opening = state.pending_open_paths.lock().unwrap().is_some();
    let drop_smoke = opening && state.smoke_receipt.is_some();
    let inner = state.inner.lock().unwrap();
    Bootstrap {
        host_settings: runner::desktop_host_bundle().is_some(),
        max_pixels: filewirl_core::max_pixels(),
        image_pdf: state.smoke_image_pdf,
        all_frames: state.smoke_all_frames,
        animation: state.smoke_animation,
        format: state.smoke_format,
        files: inner.files.clone(),
        watermark: inner.watermark.clone(),
        destination: inner.destination.clone(),
        smoke: state.smoke_receipt.is_some() && !opening,
        checksum: state.smoke_checksum,
        palette: state.smoke_palette,
        metadata: state.smoke_metadata,
        preview: state.smoke_preview,
        edit_preview: state.smoke_edit_preview,
        crop: state.smoke_crop,
        drop_smoke,
        resize: state.smoke_resize.clone(),
    }
}
// Parent OS dialogs to the live Studio window so focus, modality and accessible
// window ownership stay consistent, including when Studio was opened in background.
#[cfg(feature = "ui-driver")]
fn studio_picker(_: &tauri::AppHandle) -> crate::driver::Picker {
    crate::driver::Picker
}
#[cfg(not(feature = "ui-driver"))]
fn studio_picker(app: &tauri::AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("studio") {
        dialog.set_parent(&window)
    } else {
        dialog
    }
}
#[tauri::command]
async fn choose_output_directory(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<Option<Destination>, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let path =
        tauri::async_runtime::spawn_blocking(move || studio_picker(&app).blocking_pick_folder())
            .await
            .map_err(|e| e.to_string())?;
    let Some(path) = path else {
        return Ok(state.inner.lock().unwrap().destination.clone());
    };
    let folder = tauri::async_runtime::spawn_blocking(move || {
        destination(path.into_path().map_err(|e| e.to_string())?)
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("An operation started while the chooser was open.".into());
    }
    inner.destination = Some(folder);
    Ok(inner.destination.clone())
}
#[tauri::command]
async fn choose_watermark(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<Option<Selected>, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let path = tauri::async_runtime::spawn_blocking(move || {
        studio_picker(&app)
            .add_filter(
                "Image watermark",
                &[
                    "jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp", "ico", "gif", "svg",
                    "avif", "heic", "heif", "jxl", "jp2", "j2k",
                ],
            )
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = path else {
        return Ok(state.inner.lock().unwrap().watermark.clone());
    };
    let file = tauri::async_runtime::spawn_blocking(move || {
        selected(path.into_path().map_err(|e| e.to_string())?)
    })
    .await
    .map_err(|e| e.to_string())??;
    if !file.info.editable {
        return Err("This watermark's colour profile is unavailable for compositing. Choose an sRGB image or a supported RGB matrix profile.".into());
    }
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("An operation started while the chooser was open.".into());
    }
    inner.watermark = Some(file);
    Ok(inner.watermark.clone())
}
#[tauri::command]
async fn choose_images(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    append: Option<bool>,
) -> Result<OpenedImages, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let paths = tauri::async_runtime::spawn_blocking(move || {
        studio_picker(&app)
            .add_filter(
                "Static images",
                &[
                    "jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp", "ico", "gif", "svg",
                    "avif", "heic", "heif", "jxl", "jp2", "j2k",
                ],
            )
            .blocking_pick_files()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(paths) = paths else {
        return Ok(OpenedImages {
            files: state.inner.lock().unwrap().files.clone(),
            skipped: Vec::new(),
        });
    };
    let opened = tauri::async_runtime::spawn_blocking(move || {
        let paths = paths.into_iter().filter_map(|p| p.into_path().ok());
        inspect_dropped_images(paths.collect(), &Cancellation::default())
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(OpenedImages {
        files: store_images(&state, opened.files, append.unwrap_or(false))?,
        skipped: opened.skipped,
    })
}
/// Makes chosen images the selection, or adds the new ones with `append`.
fn store_images(
    state: &Workspace,
    files: Vec<Selected>,
    append: bool,
) -> Result<Vec<Selected>, String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("An operation started while the chooser was open.".into());
    }
    if append {
        for file in files {
            if !inner.files.iter().any(|old| old.path == file.path) {
                inner.files.push(file);
            }
        }
    } else {
        inner.files = files;
    }
    Ok(inner.files.clone())
}
/// What Home's universal chooser picked. PDFs wait for the PDF workspace, as
/// they do after a drop on Home.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum AnyChoice {
    /// The choice was handed to the tool chooser.
    Routed,
    Cancelled,
}
/// One chooser for every supported file.
#[tauri::command]
async fn choose_any_files(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<AnyChoice, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let picker = app.clone();
    let paths = tauri::async_runtime::spawn_blocking(move || {
        studio_picker(&picker)
            .add_filter("Supported files", &SUPPORTED_EXTENSIONS)
            .add_filter(
                "Images",
                &SUPPORTED_EXTENSIONS[..SUPPORTED_EXTENSIONS.len() - 1],
            )
            .add_filter("PDF documents", &["pdf"])
            .add_filter(
                "Documents, sheets, data, archives, audio and video",
                filewirl_core::files::OPEN_EXTENSIONS,
            )
            .blocking_pick_files()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(paths) = paths else {
        return Ok(AnyChoice::Cancelled);
    };
    let paths = paths
        .into_iter()
        .map(|p| p.into_path().map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, String>>()?;
    let sorted = sort_paths(&paths);
    if sorted.images.is_empty() && sorted.pdfs.is_empty() && sorted.others.is_empty() {
        return Err(unsupported_message(&sorted.skipped));
    }
    // The hand-off is refused while the chooser is marked open.
    drop(_reset);
    open_catalog(&app, paths);
    Ok(AnyChoice::Routed)
}
/// A whole folder, opened through the same route as files.
#[tauri::command]
async fn choose_any_folder(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<AnyChoice, String> {
    if state.choosing.swap(true, Ordering::AcqRel) {
        return Err("A chooser is already open.".into());
    }
    let reset = pdf::ChooserReset(&state.choosing);
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let picker = app.clone();
    let folder =
        tauri::async_runtime::spawn_blocking(move || studio_picker(&picker).blocking_pick_folder())
            .await
            .map_err(|_| "The chooser could not open.")?;
    let Some(folder) = folder.and_then(|f| f.into_path().ok()) else {
        return Ok(AnyChoice::Cancelled);
    };
    // The hand-off is refused while the chooser is marked open.
    drop(reset);
    open_catalog(&app, vec![folder]);
    Ok(AnyChoice::Routed)
}
/// The one route for files that arrive without a tool: each kind opens its
/// compatible tools, and a mixed selection asks instead of guessing.
fn open_catalog(app: &tauri::AppHandle, files: Vec<PathBuf>) {
    wirl::dispatch(
        app,
        handoff::Launch {
            mode: handoff::Mode::Studio,
            tool: None,
            files,
        },
    );
}
/// Whether everything dropped on a section page belongs there. If not, the whole
/// drop is sorted as on Home, so each file reaches the tools that open it.
fn all_belong(paths: &[PathBuf], takes: &[String]) -> bool {
    paths.iter().all(|path| {
        !path.is_dir()
            && path.extension().is_some_and(|e| {
                takes
                    .iter()
                    .any(|t| e.to_string_lossy().eq_ignore_ascii_case(t))
            })
    })
}
/// Dropped or chosen paths grouped by what can open them.
struct SortedPaths {
    images: Vec<PathBuf>,
    pdfs: Vec<PathBuf>,
    others: Vec<PathBuf>,
    skipped: Vec<String>,
}
/// Extensionless files are tried as images, as before; folders and other
/// known types are named rather than failing the whole selection.
fn sort_paths(paths: &[PathBuf]) -> SortedPaths {
    let mut sorted = SortedPaths {
        images: Vec::new(),
        pdfs: Vec::new(),
        others: Vec::new(),
        skipped: Vec::new(),
    };
    for path in paths {
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        if path.is_dir() {
            sorted.skipped.push(display_name(path));
        } else if pdf::is_pdf(path) {
            sorted.pdfs.push(path.clone());
        } else if files::is_other_file(path) {
            sorted.others.push(path.clone());
        } else if extension
            .as_deref()
            .is_none_or(|e| SUPPORTED_EXTENSIONS.contains(&e))
        {
            sorted.images.push(path.clone());
        } else {
            sorted.skipped.push(display_name(path));
        }
    }
    sorted
}
fn display_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
/// Explains files Filewirl cannot open yet, naming at most three.
fn unsupported_message(names: &[String]) -> String {
    match names {
        [] => "Drop at least one file.".into(),
        [one] => format!(
            "{one} can’t be opened yet. Filewirl opens images, PDFs, documents, spreadsheets, presentations, data, archives, audio and video."
        ),
        _ => {
            let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let more = names.len().saturating_sub(3);
            let rest = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            format!(
                "{shown}{rest} can’t be opened yet. Filewirl opens images, PDFs, documents, spreadsheets, presentations, data, archives, audio and video."
            )
        }
    }
}
/// Every extension Home's chooser offers; PDF stays last.
const SUPPORTED_EXTENSIONS: [&str; 17] = [
    "jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp", "ico", "gif", "svg", "avif", "heic",
    "heif", "jxl", "jp2", "j2k", "pdf",
];
#[tauri::command]
fn animation_selection(state: State<'_, Workspace>) -> Option<AnimationSelection> {
    state.inner.lock().unwrap().animation.clone()
}
#[tauri::command]
async fn choose_animation(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<Option<AnimationSelection>, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let picker = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        studio_picker(&picker)
            .add_filter("GIF animation", &["gif"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| "The chooser could not open.")?;
    let Some(path) = path else {
        return Ok(state.inner.lock().unwrap().animation.clone());
    };
    let file = utility_file(path.into_path().map_err(|_| "Choose a local GIF file.")?)?;
    open_animation(&app, &state, file).await.map(Some)
}
/// Reads a chosen or dropped GIF and makes it the open animation.
async fn open_animation(
    app: &tauri::AppHandle,
    state: &Workspace,
    file: UtilityFile,
) -> Result<AnimationSelection, String> {
    let job = Arc::new(ActiveJob::default());
    state.inner.lock().unwrap().active = Some(job.clone());
    let slot = JobSlot::new(app, &job);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _slot = slot;
        runner::animation_info(&file.path, &job).map(|info| AnimationSelection { file, info })
    })
    .await
    .map_err(|_| "Animation inspection ended unexpectedly.")?;
    let selected = result?;
    state.inner.lock().unwrap().animation = Some(selected.clone());
    Ok(selected)
}
/// Frees Studio's one job slot when dropped, so work that ends in a panic does
/// not leave Studio busy. A newer job in the slot is left alone.
struct JobSlot<R: tauri::Runtime> {
    app: tauri::AppHandle<R>,
    job: Arc<ActiveJob>,
}
impl<R: tauri::Runtime> JobSlot<R> {
    fn new(app: &tauri::AppHandle<R>, job: &Arc<ActiveJob>) -> Self {
        Self {
            app: app.clone(),
            job: job.clone(),
        }
    }
}
impl<R: tauri::Runtime> Drop for JobSlot<R> {
    fn drop(&mut self) {
        self.app.state::<Workspace>().release(&self.job);
    }
}
fn animation_path(inner: &Inner, id: &str) -> Result<PathBuf, String> {
    inner
        .animation
        .as_ref()
        .filter(|selection| selection.file.id == id)
        .map(|selection| selection.file.path.clone())
        .ok_or_else(|| "This animation selection expired. Choose it again.".into())
}
#[tauri::command]
async fn preview_animation(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    index: u16,
) -> Result<String, String> {
    let job = Arc::new(ActiveJob::default());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let path = animation_path(&inner, &id)?;
        inner.active = Some(job.clone());
        path
    };
    let slot = JobSlot::new(&app, &job);
    let permit = PreviewPermit::acquire(&state.previewing)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _slot = slot;
        let _permit = permit;
        filewirl_core::preview_animation_frame(&path, index, 2048, job.cancellation())
            .map(|preview| format!("data:image/png;base64,{}", STANDARD.encode(preview.png)))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "The frame preview ended unexpectedly.".to_owned())?
}
#[tauri::command]
async fn save_animation_frame(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    index: u16,
    progress: Channel<Progress>,
) -> Result<AnimationSaved, String> {
    let job = Arc::new(ActiveJob::saving());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let path = animation_path(&inner, &id)?;
        inner.active = Some(job.clone());
        path
    };
    let mode = state.smoke_mode;
    let receipt = if state.smoke_animation {
        state.smoke_receipt.clone()
    } else {
        None
    };
    let smoke = receipt.is_some();
    let slot = JobSlot::new(&app, &job);
    tauri::async_runtime::spawn_blocking(move|| {
        let slot = slot;
        let result=runner::extract_frame(&path,index,&job,|stage| {
            if smoke && stage=="decoding" {
                match mode {SmokeMode::Convert=>{},SmokeMode::Cancel=>job.cancel(),SmokeMode::Close=>{if let Some(window)=app.get_webview_window("studio"){let _=window.close();}}}
            }
            let _=progress.send(Progress{input_id:id.clone(),stage});
        });
        let output=result.as_ref().ok().map(|r|r.output.clone());
        let saved=result.and_then(|done| {
            if done.output.parent()!=path.parent()||done.output==path||!done.output.is_file()||done.index!=index {return Err("The extracted frame could not be validated.".into());}
            let token=Uuid::new_v4().to_string();
            let name=done.output.file_name().unwrap_or_default().to_string_lossy().into_owned();
            app.state::<Workspace>().inner.lock().unwrap().remember_output(token.clone(),done.output);
            Ok(AnimationSaved{id:token,name,index,width:done.width,height:done.height,bytes:done.bytes,delay_ms:done.delay_ms})
        });
        drop(slot);
        if let Some(receipt)=receipt {
            let record=serde_json::json!({"result":saved.as_ref().ok(),"error":saved.as_ref().err(),"output":output,"cancelled":job.cancelled()});
            let mut file=OpenOptions::new().write(true).create_new(true).open(receipt).map_err(|_|"The animation test receipt could not be created.")?;
            file.write_all(&serde_json::to_vec_pretty(&record).unwrap()).map_err(|_|"The animation test receipt could not be saved.")?;
            std::thread::spawn(move||{std::thread::sleep(Duration::from_millis(700));app.exit(0);});
        }
        saved
    }).await.map_err(|_|"Frame extraction ended unexpectedly.".to_owned())?
}
#[tauri::command]
async fn save_animation_frames(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    progress: Channel<FrameExportProgress>,
) -> Result<AnimationGroupSaved, String> {
    let job = Arc::new(ActiveJob::saving());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let path = animation_path(&inner, &id)?;
        inner.active = Some(job.clone());
        path
    };
    let mode = state.smoke_mode;
    let receipt = if state.smoke_all_frames {
        state.smoke_receipt.clone()
    } else {
        None
    };
    let smoke = receipt.is_some();
    let slot = JobSlot::new(&app, &job);
    tauri::async_runtime::spawn_blocking(move|| {
        let slot = slot;
        let result=runner::extract_frames(&path,&job,|stage,completed_frames,total_frames| {
            if smoke && completed_frames==Some(1) {
                match mode {SmokeMode::Convert=>{},SmokeMode::Cancel=>job.cancel(),SmokeMode::Close=>{if let Some(window)=app.get_webview_window("studio"){let _=window.close();}}}
            }
            let _=progress.send(FrameExportProgress{stage,completed_frames,total_frames});
        });
        let output=result.as_ref().ok().map(|r|r.output.clone());
        let saved=result.and_then(|done| {
            if done.output.parent()!=path.parent()||done.output==path||!done.output.is_dir()||done.frames==0 {return Err("The extracted folder could not be validated.".into());}
            let token=Uuid::new_v4().to_string();let name=done.output.file_name().unwrap_or_default().to_string_lossy().into_owned();
            app.state::<Workspace>().inner.lock().unwrap().remember_output(token.clone(),done.output);
            Ok(AnimationGroupSaved{id:token,name,frames:done.frames,width:done.width,height:done.height,bytes:done.bytes})
        });
        drop(slot);
        if let Some(receipt)=receipt {
            let record=serde_json::json!({"result":saved.as_ref().ok(),"error":saved.as_ref().err(),"output":output,"cancelled":job.cancelled()});
            let mut file=OpenOptions::new().write(true).create_new(true).open(receipt).map_err(|_|"The frame-folder test receipt could not be created.")?;
            file.write_all(&serde_json::to_vec_pretty(&record).unwrap()).map_err(|_|"The frame-folder test receipt could not be saved.")?;
            std::thread::spawn(move||{std::thread::sleep(Duration::from_millis(700));app.exit(0);});
        }
        saved
    }).await.map_err(|_|"Frame folder extraction ended unexpectedly.".to_owned())?
}
/// Adds files to Verify a file. One that is already listed stays listed once.
fn add_utility_files(inner: &mut Inner, files: Vec<UtilityFile>) -> Result<(), String> {
    let mut all = inner.utility_files.clone();
    let mut listed: HashSet<PathBuf> = all.iter().map(|have| have.path.clone()).collect();
    for file in files {
        if listed.insert(file.path.clone()) {
            all.push(file);
        }
    }
    if all.len() > folders::MAX_FILES {
        return Err(format!(
            "Up to {} files can be checked at a time.",
            folders::MAX_FILES
        ));
    }
    inner.utility_files = all;
    Ok(())
}
#[derive(Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum DropPage {
    Checksum,
    Animation,
}
#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum PageDropUpdate {
    Hover { count: usize },
    Leave,
    Loading,
    Files { files: Vec<UtilityFile> },
    Animation { animation: AnimationSelection },
    Failed { message: String },
}
/// Turns drops on or off for one page. A page that closes late does not turn off the next one.
#[tauri::command]
fn enable_page_drop(
    state: State<'_, Workspace>,
    page: DropPage,
    enabled: bool,
    updates: Channel<PageDropUpdate>,
) {
    let mut taker = state.page_drop.lock().unwrap();
    if enabled {
        *taker = Some((page, updates));
    } else if taker.as_ref().is_some_and(|(open, _)| *open == page) {
        *taker = None;
    }
}
/// Handles files dropped on a page that keeps its own list. Returns false when none is open.
fn page_drop(window: &tauri::Window, event: &tauri::DragDropEvent) -> bool {
    let state = window.state::<Workspace>();
    let Some((page, updates)) = state.page_drop.lock().unwrap().clone() else {
        return false;
    };
    match event {
        tauri::DragDropEvent::Enter { paths, .. } => {
            let _ = updates.send(PageDropUpdate::Hover { count: paths.len() });
        }
        tauri::DragDropEvent::Leave => {
            let _ = updates.send(PageDropUpdate::Leave);
        }
        tauri::DragDropEvent::Drop { paths, .. } => {
            if state.inner.lock().unwrap().active.is_some()
                || state.choosing.swap(true, Ordering::AcqRel)
            {
                let _ = updates.send(PageDropUpdate::Leave);
                return true;
            }
            let _ = updates.send(PageDropUpdate::Loading);
            let (paths, window) = (paths.clone(), window.clone());
            tauri::async_runtime::spawn(async move {
                let state = window.state::<Workspace>();
                let _reset = pdf::ChooserReset(&state.choosing);
                let update = match take_page_drop(&window, &state, page, paths).await {
                    Ok(update) => update,
                    Err(message) => PageDropUpdate::Failed { message },
                };
                let _ = updates.send(update);
            });
        }
        _ => {}
    }
    true
}
async fn take_page_drop(
    window: &tauri::Window,
    state: &Workspace,
    page: DropPage,
    mut paths: Vec<PathBuf>,
) -> Result<PageDropUpdate, String> {
    match page {
        DropPage::Checksum => {
            let files = tauri::async_runtime::spawn_blocking(move || {
                paths
                    .into_iter()
                    .map(utility_file)
                    .collect::<Result<Vec<_>, String>>()
            })
            .await
            .map_err(|_| "The dropped files could not be read.")??;
            let mut inner = state.inner.lock().unwrap();
            add_utility_files(&mut inner, files)?;
            Ok(PageDropUpdate::Files {
                files: inner.utility_files.clone(),
            })
        }
        DropPage::Animation => {
            let gif = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"));
            if paths.len() != 1 || !gif(&paths[0]) {
                return Err("Drop one GIF at a time.".into());
            }
            let file = utility_file(paths.remove(0))?;
            let animation = open_animation(window.app_handle(), state, file).await?;
            Ok(PageDropUpdate::Animation { animation })
        }
    }
}
#[tauri::command]
fn utility_selection(state: State<'_, Workspace>) -> Vec<UtilityFile> {
    state.inner.lock().unwrap().utility_files.clone()
}
#[tauri::command]
async fn choose_files(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    append: Option<bool>,
) -> Result<Vec<UtilityFile>, String> {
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
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let paths =
        tauri::async_runtime::spawn_blocking(move || studio_picker(&app).blocking_pick_files())
            .await
            .map_err(|_| "The chooser could not open.")?;
    let Some(paths) = paths else {
        return Ok(state.inner.lock().unwrap().utility_files.clone());
    };
    if paths.len() > folders::MAX_FILES {
        return Err(format!(
            "Choose up to {} files at a time.",
            folders::MAX_FILES
        ));
    }
    let files = tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| {
                utility_file(
                    p.into_path()
                        .map_err(|_| "The file location is unavailable.")?,
                )
            })
            .collect::<Result<Vec<_>, String>>()
    })
    .await
    .map_err(|_| "The selection could not load.")??;
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("An operation started while the chooser was open.".into());
    }
    if append == Some(true) {
        add_utility_files(&mut inner, files)?;
    } else {
        inner.utility_files = files;
    }
    Ok(inner.utility_files.clone())
}
/// Takes the named files off the list, or all of them. Nothing on disk is touched.
#[tauri::command]
fn clear_files(state: State<'_, Workspace>, ids: Option<Vec<String>>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    match ids {
        Some(ids) => inner.utility_files.retain(|file| !ids.contains(&file.id)),
        None => inner.utility_files.clear(),
    }
    Ok(())
}
#[tauri::command]
async fn hash_files(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    ids: Vec<String>,
    progress: Channel<HashProgress>,
) -> Result<HashResults, String> {
    let job = Arc::new(ActiveJob::default());
    let files = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let files = inner.utility_selection(&ids)?;
        inner.active = Some(job.clone());
        files
    };
    let worker = job.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    let computation = tauri::async_runtime::spawn_blocking(move || {
        let mut result = HashResults {
            results: Vec::new(),
            failures: Vec::new(),
            cancelled: false,
        };
        for file in files {
            if worker.cancelled() {
                result.cancelled = true;
                break;
            }
            match runner::checksum(
                &file.path,
                &worker,
                |stage, completed_bytes, total_bytes| {
                    if stage == "hashing" && completed_bytes.is_some_and(|done| done > 0) {
                        match smoke_mode {
                            SmokeMode::Convert => {}
                            SmokeMode::Cancel => worker.cancel(),
                            SmokeMode::Close => {
                                if let Some(window) = &smoke_window {
                                    let _ = window.close();
                                }
                            }
                        }
                    }
                    let _ = progress.send(HashProgress {
                        input_id: file.id.clone(),
                        stage,
                        completed_bytes,
                        total_bytes,
                    });
                },
            ) {
                Ok(done)
                    if done.sha256.len() == 64
                        && done.sha256.bytes().all(|b| b.is_ascii_hexdigit()) =>
                {
                    result.results.push(HashResult {
                        input_id: file.id,
                        name: file.name,
                        sha256: done.sha256,
                        bytes: done.bytes,
                    })
                }
                Ok(_) => result.failures.push(Failure {
                    input_id: file.id,
                    name: file.name,
                    message: "The engine returned an invalid checksum.".into(),
                }),
                Err(message) => {
                    if worker.cancelled() {
                        result.cancelled = true;
                        break;
                    }
                    result.failures.push(Failure {
                        input_id: file.id,
                        name: file.name,
                        message,
                    });
                }
            }
        }
        result
    })
    .await;
    state.inner.lock().unwrap().active = None;
    let result = computation.map_err(|_| "The checksum task ended unexpectedly.")?;
    if state.smoke_checksum
        && let Some(path) = &state.smoke_receipt
    {
        let mut receipt = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "The test receipt could not be created.")?;
        receipt
            .write_all(&serde_json::to_vec_pretty(&result).unwrap())
            .map_err(|_| "The test receipt could not be saved.")?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    Ok(result)
}
#[tauri::command]
async fn preview_image(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    max_edge: Option<u32>,
) -> Result<Option<String>, String> {
    if max_edge.is_some_and(|edge| !(1..=2048).contains(&edge)) {
        return Err("Preview size must be between 1 and 2048 pixels.".into());
    }
    let (width, height) = max_edge.map_or((640, 480), |edge| (edge, edge));
    let path = state.inner.lock().unwrap().preview_path(&id)?;
    let permit = PreviewPermit::acquire(&state.previewing)?;
    let result: Result<Option<String>, String> = tauri::async_runtime::spawn_blocking(move || {
        // Owned by the blocking operation: dropping its async waiter must not
        // release admission while the decoder is still running.
        let _permit = permit;
        Ok(preview(&path, width, height))
    })
    .await
    .map_err(|e| e.to_string())?;
    if state.smoke_preview
        && max_edge == Some(2048)
        && let Some(path) = &state.smoke_receipt
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "The preview test receipt could not be created.")?;
        let receipt =
            serde_json::json!({"preview":result.as_ref().ok(),"error":result.as_ref().err()});
        file.write_all(&serde_json::to_vec(&receipt).unwrap())
            .map_err(|_| "The preview test receipt could not be saved.")?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    result
}
/// Actual pixels of a picture from a point on, for comparing fine detail.
#[tauri::command]
async fn preview_detail(
    state: State<'_, Workspace>,
    id: String,
    from: filewirl_core::DetailPoint,
    width: u16,
    height: u16,
) -> Result<String, String> {
    let path = state.inner.lock().unwrap().preview_path(&id)?;
    let permit = PreviewPermit::acquire(&state.previewing)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let png = if filewirl_core::decodes_out_of_process(&path) {
            runner::preview(&path, width, height, Some(from), &ActiveJob::default())?
        } else {
            filewirl_core::make_detail(
                &path,
                from,
                width.into(),
                height.into(),
                &Cancellation::default(),
            )
            .map(|p| STANDARD.encode(p.png))
            .map_err(|e| e.to_string())?
        };
        Ok(format!("data:image/png;base64,{png}"))
    })
    .await
    .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}
#[tauri::command]
fn clear_selection(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.files.clear();
    inner.trial = None;
    Ok(())
}
/// The page removed or reordered images; later additions start from this list.
#[tauri::command]
fn keep_images(state: State<'_, Workspace>, ids: Vec<String>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    keep(&mut inner.files, &ids);
    Ok(())
}
fn keep(files: &mut Vec<Selected>, ids: &[String]) {
    let mut old = std::mem::take(files);
    *files = ids
        .iter()
        .filter_map(|id| {
            let at = old.iter().position(|file| &file.id == id)?;
            Some(old.remove(at))
        })
        .collect();
}
#[tauri::command]
fn cancel_job(state: State<'_, Workspace>) {
    if let Some(active) = &state.inner.lock().unwrap().active {
        active.cancel();
    }
}
#[tauri::command]
async fn extract_palette(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    colours: u8,
    progress: Channel<Progress>,
) -> Result<filewirl_core::Palette, String> {
    if !(1..=16).contains(&colours) {
        return Err("Choose between 1 and 16 palette colours.".into());
    }
    let job = Arc::new(ActiveJob::default());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let path = inner.preview_path(&id)?;
        inner.active = Some(job.clone());
        path
    };
    let worker = job.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::palette(&path, colours, &worker, |stage| {
            if stage == "analysing" {
                match smoke_mode {
                    SmokeMode::Convert => {}
                    SmokeMode::Cancel => worker.cancel(),
                    SmokeMode::Close => {
                        if let Some(window) = &smoke_window {
                            let _ = window.close();
                        }
                    }
                }
            }
            let _ = progress.send(Progress {
                input_id: id.clone(),
                stage,
            });
        })
    })
    .await;
    state.inner.lock().unwrap().active = None;
    let result = result.map_err(|_| "The colour analysis ended unexpectedly.".to_owned())?;
    if state.smoke_palette
        && let Some(path) = &state.smoke_receipt
    {
        let receipt = serde_json::json!({"palette":result.as_ref().ok(),"error":result.as_ref().err(),"cancelled":job.cancelled()});
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&receipt).unwrap())
            .map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    result
}
#[tauri::command]
async fn inspect_image_metadata(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    progress: Channel<Progress>,
) -> Result<filewirl_core::MetadataReport, String> {
    let job = Arc::new(ActiveJob::default());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let path = inner.preview_path(&id)?;
        inner.active = Some(job.clone());
        path
    };
    let worker = job.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::metadata(&path, &worker, |stage| {
            if stage == "analysing" {
                match smoke_mode {
                    SmokeMode::Convert => {}
                    SmokeMode::Cancel => worker.cancel(),
                    SmokeMode::Close => {
                        if let Some(window) = &smoke_window {
                            let _ = window.close();
                        }
                    }
                }
            }
            let _ = progress.send(Progress {
                input_id: id.clone(),
                stage,
            });
        })
    })
    .await;
    state.inner.lock().unwrap().active = None;
    let result = result.map_err(|_| "The metadata inspection ended unexpectedly.".to_owned())?;
    if state.smoke_metadata
        && let Some(path) = &state.smoke_receipt
    {
        let receipt = serde_json::json!({"metadata":result.as_ref().ok(),"error":result.as_ref().err(),"cancelled":job.cancelled()});
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&receipt).unwrap())
            .map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    result
}
#[tauri::command]
async fn preview_edits(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    format: Format,
    options: Options,
    attachments: Option<JobAttachments>,
    progress: Channel<Progress>,
) -> Result<EditPreview, String> {
    options.validate(format).map_err(|e| e.to_string())?;
    // Smaller previews in Resource saver; the saved file is never affected.
    let edge = app
        .state::<crate::performance::Performance>()
        .plan(0)
        .preview_edge;
    let attachments = attachments.unwrap_or_default();
    if attachments.output_directory_id.is_some() {
        return Err("Edit previews do not use an export folder.".into());
    }
    let permit = PreviewPermit::acquire(&state.previewing)?;
    let job = Arc::new(ActiveJob::default());
    let (file, watermark) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let file = inner.input_selection(std::slice::from_ref(&id))?.remove(0);
        let watermark = inner.watermark_path(
            attachments.watermark_id.as_deref(),
            options.image_watermark.is_some(),
        )?;
        inner.active = Some(job.clone());
        (file, watermark)
    };
    let worker = job.clone();
    let cleanup = Arc::new(AtomicBool::new(false));
    let observed_cleanup = cleanup.clone();
    let verify = state.smoke_edit_preview;
    let observed_hash = Arc::new(Mutex::new(None::<String>));
    let hash = observed_hash.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    let computation = tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let cache = tempfile::Builder::new()
            .prefix(&filewirl_core::scratch::temporary_prefix("edit-preview"))
            .tempdir()
            .map_err(|_| "The temporary preview folder could not be created.".to_owned())?;
        let result = (|| {
            // The worker returns canonical paths (e.g. /private/var on macOS).
            let directory = cache
                .path()
                .canonicalize()
                .map_err(|_| "The temporary preview folder is unavailable.".to_owned())?;
            let done = runner::convert(
                &file.path,
                format,
                &options,
                watermark.as_deref(),
                Some(&directory),
                &worker,
                |stage| {
                    if verify && stage == "encoding" {
                        match smoke_mode {
                            SmokeMode::Convert => {}
                            SmokeMode::Cancel => worker.cancel(),
                            SmokeMode::Close => {
                                if let Some(window) = &smoke_window {
                                    let _ = window.close();
                                }
                            }
                        }
                    }
                    let _ = progress.send(Progress {
                        input_id: file.id.clone(),
                        stage,
                    });
                },
            )?;
            if done.output.parent() != Some(directory.as_path())
                || done.output == file.path
                || !done.output.is_file()
            {
                return Err("The temporary preview result could not be validated.".into());
            }
            worker.cancellation().check().map_err(|e| e.to_string())?;
            let image = if filewirl_core::decodes_out_of_process(&done.output) {
                let job = ActiveJob::default();
                Some(format!(
                    "data:image/png;base64,{}",
                    runner::preview(&done.output, edge as u16, edge as u16, None, &job)?
                ))
            } else {
                match filewirl_core::make_preview(&done.output, edge, edge, worker.cancellation()) {
                    Ok(preview) => Some(format!(
                        "data:image/png;base64,{}",
                        STANDARD.encode(preview.png)
                    )),
                    Err(filewirl_core::Error::Colour) => None,
                    Err(error) => return Err(error.to_string()),
                }
            };
            if verify {
                *hash.lock().unwrap() = Some(
                    filewirl_core::checksum(&done.output, worker.cancellation())
                        .map_err(|e| e.to_string())?,
                );
            }
            worker.cancellation().check().map_err(|e| e.to_string())?;
            let preview = EditPreview {
                detail_id: None,
                webp_compression: done.webp_compression,
                quality: done.quality,
                gif_transparency: done.gif_transparency,
                icon_images: done.icon_images,
                png_compression: done.png_compression,
                input_id: file.id,
                width: done.width,
                height: done.height,
                bytes: done.output_bytes,
                image,
                metadata_retained: done.metadata_retained,
                notices: done.notices,
            };
            Ok((preview, done.output))
        })();
        // The trial's file is kept until the next one, so its detail can be looked at.
        // Without a trial to keep, deletion completes before returning to the renderer, and
        // an explicit close makes a cleanup failure observable.
        match result {
            Ok((preview, output)) if !verify => Ok((preview, Some((cache, output)))),
            other => {
                cache
                    .close()
                    .map_err(|_| "The temporary preview could not be cleaned up.".to_owned())?;
                observed_cleanup.store(true, Ordering::Release);
                other.map(|(preview, _)| (preview, None))
            }
        }
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let result = computation
        .map_err(|_| "The edit preview ended unexpectedly.".to_owned())?
        .map(|(mut preview, kept)| {
            inner.trial = kept.map(|(folder, path)| Trial {
                id: Uuid::new_v4().to_string(),
                path,
                _folder: folder,
            });
            preview.detail_id = inner.trial.as_ref().map(|t| t.id.clone());
            preview
        });
    if state.smoke_edit_preview
        && let Some(path) = &state.smoke_receipt
    {
        let receipt = serde_json::json!({"preview":result.as_ref().ok(),"error":result.as_ref().err(),"cancelled":job.cancelled(),"cache_removed":cleanup.load(Ordering::Acquire),"sha256":*observed_hash.lock().unwrap()});
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "The edit preview test receipt could not be created.")?;
        file.write_all(&serde_json::to_vec(&receipt).unwrap())
            .map_err(|_| "The edit preview test receipt could not be saved.")?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    result
}
#[tauri::command]
fn compatible_image_tools(
    state: State<'_, Workspace>,
    ids: Vec<String>,
) -> Result<Vec<String>, String> {
    let inner = state.inner.lock().unwrap();
    let files = inner.input_selection(&ids)?;
    let infos = files
        .into_iter()
        .map(|f| ImageInfo {
            icon_images: f.info.icon_images,
            format: f.info.format,
            width: f.info.width,
            height: f.info.height,
            bytes: f.info.bytes,
            has_alpha: f.info.alpha,
            has_icc_profile: f.info.icc,
            colour_editable: f.info.editable,
            orientation_normalized: false,
            // A moving picture is taken as its first frame, so neither decides a tool.
            animated: false,
            pictures: 1,
        })
        .collect::<Vec<_>>();
    Ok(filewirl_core::compatible_tools(&infos)
        .into_iter()
        .map(|t| t.id.to_owned())
        .collect())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PdfSelection {
    id: String,
    rotate: u16,
}
#[derive(Clone, Serialize)]
struct PdfProgress {
    stage: String,
    completed: Option<u64>,
    total: Option<u64>,
}
#[derive(Serialize)]
struct PdfSaved {
    id: String,
    name: String,
    pages: u32,
    images: u32,
    bytes: u64,
    files: u32,
    directory: bool,
    notices: Vec<String>,
}
#[tauri::command]
fn image_pdf_layout(
    state: State<'_, Workspace>,
    items: Vec<PdfSelection>,
    options: filewirl_core::ImagePdfOptions,
) -> Result<Vec<filewirl_core::PdfPageLayout>, String> {
    let inner = state.inner.lock().unwrap();
    let files = inner.input_selection(&items.iter().map(|i| i.id.clone()).collect::<Vec<_>>())?;
    let mut dimensions = Vec::new();
    for (file, item) in files.iter().zip(&items) {
        if ![0, 90, 180, 270].contains(&item.rotate) {
            return Err("Use quarter-turn rotations.".into());
        }
        if !file.info.editable {
            return Err("This image's colour profile cannot be converted to PDF safely.".into());
        }
        dimensions.push(if item.rotate % 180 == 0 {
            (file.info.width, file.info.height)
        } else {
            (file.info.height, file.info.width)
        });
    }
    filewirl_core::image_pdf_layout(&dimensions, &options).map_err(|e| e.to_string())
}
#[tauri::command]
async fn create_image_pdf(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    items: Vec<PdfSelection>,
    options: filewirl_core::ImagePdfOptions,
    output_directory_id: Option<String>,
    progress: Channel<PdfProgress>,
) -> Result<PdfSaved, String> {
    options.validate().map_err(|e| e.to_string())?;
    let job = Arc::new(ActiveJob::saving());
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let files =
            inner.input_selection(&items.iter().map(|i| i.id.clone()).collect::<Vec<_>>())?;
        let directory = inner
            .output_directory(output_directory_id.as_deref())?
            .unwrap_or_else(|| files[0].path.parent().unwrap().into());
        let inputs = files
            .iter()
            .zip(&items)
            .map(|(file, item)| filewirl_core::PdfImageInput {
                input: file.path.clone(),
                rotate: item.rotate,
            })
            .collect();
        let request = filewirl_core::ImagePdfRequest {
            protocol: 1,
            operation: filewirl_core::ImagePdfOperation::ImagesToPdf,
            inputs,
            options,
            output_dir: Some(directory.clone()),
        };
        if serde_json::to_vec(&request)
            .map_err(|e| e.to_string())?
            .len()
            > filewirl_core::MAX_WORKER_REQUEST
        {
            return Err("These file paths exceed the worker request budget of 4 MiB. Choose fewer images or shorter paths.".into());
        }
        inner.active = Some(job.clone());
        (request, directory)
    };
    let worker = job.clone();
    let smoke = state.smoke_receipt.is_some();
    let smoke_mode = state.smoke_mode;
    let window = app.get_webview_window("studio");
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::images_to_pdf(&request, &worker, |stage, completed, total| {
            if smoke && stage == "validating" {
                match smoke_mode {
                    SmokeMode::Convert => {}
                    SmokeMode::Cancel => worker.cancel(),
                    SmokeMode::Close => {
                        if let Some(w) = &window {
                            let _ = w.close();
                        }
                    }
                }
            }
            let _ = progress.send(PdfProgress {
                stage,
                completed,
                total,
            });
        })
    })
    .await;
    let ok = matches!(&result, Ok(Ok(_)));
    crate::notify::finished(&app, ok.into(), (!ok).into(), job.cancelled());
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let result = result.map_err(|_| "The PDF task ended unexpectedly.".to_owned())?;
    if smoke && let Some(path) = &state.smoke_receipt {
        let value = serde_json::json!({"pdf":result.as_ref().ok(),"error":result.as_ref().err(),"cancelled":job.cancelled()});
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&value).unwrap())
            .map_err(|e| e.to_string())?;
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            handle.exit(0);
        });
    }
    let done = result?;
    if done.output.parent() != Some(directory.as_path())
        || (done.directory && !done.output.is_dir())
        || (!done.directory && !done.output.is_file())
    {
        return Err("The PDF output location could not be verified.".into());
    }
    let id = Uuid::new_v4().to_string();
    let name = done
        .output
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into();
    inner.remember_output(id.clone(), done.output);
    Ok(PdfSaved {
        id,
        name,
        pages: done.pages,
        images: done.images,
        bytes: done.bytes,
        files: done.files,
        directory: done.directory,
        notices: done.notices,
    })
}
#[derive(Serialize)]
struct CombineSaved {
    id: String,
    name: String,
    width: u32,
    height: u32,
    images: u32,
    bytes: u64,
    notices: Vec<String>,
}
#[tauri::command]
fn combine_layout(
    state: State<'_, Workspace>,
    ids: Vec<String>,
    options: filewirl_core::CombineOptions,
) -> Result<filewirl_core::CombineSheet, String> {
    options.validate().map_err(|e| e.to_string())?;
    let inner = state.inner.lock().unwrap();
    let files = inner.input_selection(&ids)?;
    let dimensions: Vec<_> = files
        .iter()
        .map(|f| (f.info.width, f.info.height))
        .collect();
    filewirl_core::combine_layout(&dimensions, &options).map_err(|e| e.to_string())
}
#[tauri::command]
async fn combine_images(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    ids: Vec<String>,
    options: filewirl_core::CombineOptions,
    output_directory_id: Option<String>,
    progress: Channel<PdfProgress>,
) -> Result<CombineSaved, String> {
    options.validate().map_err(|e| e.to_string())?;
    let job = Arc::new(ActiveJob::saving());
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let files = inner.input_selection(&ids)?;
        if files.iter().any(|f| !f.info.editable) {
            return Err(
                "One of these images uses a colour profile that cannot be combined safely.".into(),
            );
        }
        let directory = inner
            .output_directory(output_directory_id.as_deref())?
            .unwrap_or_else(|| files[0].path.parent().unwrap().into());
        let request = filewirl_core::CombineRequest {
            protocol: 1,
            operation: filewirl_core::CombineOperation::CombineImages,
            inputs: files.iter().map(|f| f.path.clone()).collect(),
            options,
            output_dir: Some(directory.clone()),
        };
        if serde_json::to_vec(&request)
            .map_err(|e| e.to_string())?
            .len()
            > filewirl_core::MAX_WORKER_REQUEST
        {
            return Err("These file paths exceed the worker request budget of 4 MiB. Choose fewer images or shorter paths.".into());
        }
        inner.active = Some(job.clone());
        (request, directory)
    };
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::combine_images(&request, &worker, |stage, completed, total| {
            let _ = progress.send(PdfProgress {
                stage,
                completed,
                total,
            });
        })
    })
    .await;
    let ok = matches!(&result, Ok(Ok(_)));
    crate::notify::finished(&app, ok.into(), (!ok).into(), job.cancelled());
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let done = result.map_err(|_| "The combine task ended unexpectedly.".to_owned())??;
    if done.output.parent() != Some(directory.as_path()) || !done.output.is_file() {
        return Err("The combined image's location could not be verified.".into());
    }
    let id = Uuid::new_v4().to_string();
    let name = done
        .output
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into();
    inner.remember_output(id.clone(), done.output);
    Ok(CombineSaved {
        id,
        name,
        width: done.width,
        height: done.height,
        images: done.images,
        bytes: done.bytes,
        notices: done.notices,
    })
}
#[derive(Serialize)]
struct SplitSaved {
    id: String,
    name: String,
    tiles: u32,
    columns: u32,
    rows: u32,
    bytes: u64,
    notices: Vec<String>,
}
#[tauri::command]
fn split_layout(
    state: State<'_, Workspace>,
    id: String,
    options: filewirl_core::SplitOptions,
) -> Result<filewirl_core::SplitPlan, String> {
    let inner = state.inner.lock().unwrap();
    let file = inner.input_selection(&[id])?.remove(0);
    filewirl_core::split_layout(file.info.width, file.info.height, &options)
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn split_image(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    id: String,
    options: filewirl_core::SplitOptions,
    output_directory_id: Option<String>,
    progress: Channel<PdfProgress>,
) -> Result<SplitSaved, String> {
    options.validate().map_err(|e| e.to_string())?;
    let job = Arc::new(ActiveJob::saving());
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let file = inner.input_selection(&[id])?.remove(0);
        if !file.info.editable {
            return Err("This image uses a colour profile that cannot be split safely.".into());
        }
        let directory = inner
            .output_directory(output_directory_id.as_deref())?
            .unwrap_or_else(|| file.path.parent().unwrap().into());
        let request = filewirl_core::SplitRequest {
            protocol: 1,
            operation: filewirl_core::SplitOperation::SplitImage,
            input: file.path.clone(),
            options,
            output_dir: Some(directory.clone()),
        };
        inner.active = Some(job.clone());
        (request, directory)
    };
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::split_image(&request, &worker, |stage, completed, total| {
            let _ = progress.send(PdfProgress {
                stage,
                completed,
                total,
            });
        })
    })
    .await;
    let ok = matches!(&result, Ok(Ok(_)));
    crate::notify::finished(&app, ok.into(), (!ok).into(), job.cancelled());
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let done = result.map_err(|_| "The split task ended unexpectedly.".to_owned())??;
    if done.output.parent() != Some(directory.as_path()) || !done.output.is_dir() || done.tiles == 0
    {
        return Err("The tile folder's location could not be verified.".into());
    }
    let id = Uuid::new_v4().to_string();
    let name = done
        .output
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into();
    inner.remember_output(id.clone(), done.output);
    Ok(SplitSaved {
        id,
        name,
        tiles: done.tiles,
        columns: done.columns,
        rows: done.rows,
        bytes: done.bytes,
        notices: done.notices,
    })
}
/// The author's page. A fixed address, so the page can never ask Studio to open
/// an arbitrary link.
const AUTHOR_PAGE: &str = "https://filewirl.app/about#creator";
#[tauri::command]
async fn open_author_page() -> Result<(), String> {
    open_fixed_page(AUTHOR_PAGE.into()).await
}
/// The website's guide to a tool, by the name its screen shows. The address is
/// built from the app's own list, so the page can't ask for any other.
fn guide_page(name: &str) -> Option<String> {
    let tool = filewirl_core::tool_capabilities()
        .into_iter()
        .find(|t| t.title == name)?;
    let words: Vec<String> = tool
        .title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    Some(format!("https://filewirl.app/tools/{}", words.join("-")))
}
#[tauri::command]
async fn open_tool_guide(name: String) -> Result<(), String> {
    open_fixed_page(guide_page(&name).ok_or("There is no guide for this tool.")?).await
}
const COFFEE_PAGE: &str = "https://www.buymeacoffee.com/rohitpulamarasetty";
const SPONSORS_PAGE: &str = "https://github.com/sponsors/RohitPulamarasetty/";
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum SupportPlace {
    Coffee,
    Sponsors,
}
#[tauri::command]
async fn open_support_page(place: SupportPlace) -> Result<(), String> {
    open_fixed_page(
        match place {
            SupportPlace::Coffee => COFFEE_PAGE,
            SupportPlace::Sponsors => SPONSORS_PAGE,
        }
        .into(),
    )
    .await
}
/// Opens one of the addresses written here; the page never supplies one.
async fn open_fixed_page(page: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let program = "/usr/bin/open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    let address = page.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(program).arg(address).status()
    })
    .await
    .map_err(|_| "The browser task ended unexpectedly.".to_owned())?
    .map_err(|e| e.to_string())?;
    // explorer.exe reports failure even when it opens the page.
    if status.success() || cfg!(target_os = "windows") {
        Ok(())
    } else {
        Err(format!("Your browser could not open. Visit {page}"))
    }
}
#[tauri::command]
async fn open_wirl_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let host = runner::desktop_host_bundle()
            .ok_or("Open Studio from the combined Filewirl application to configure Wirl.")?;
        let status = tauri::async_runtime::spawn_blocking(move || {
            std::process::Command::new("/usr/bin/open")
                .arg("-a")
                .arg(host)
                .arg("filewirl://settings")
                .status()
        })
        .await
        .map_err(|_| "The native settings task ended unexpectedly.".to_owned())?
        .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("The native settings window could not open. Use the Filewirl menu-bar icon.".into())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Native Wirl settings are not yet available on this platform.".into())
    }
}
#[tauri::command]
fn open_result(state: State<'_, Workspace>, id: String) -> Result<(), String> {
    let path = state
        .inner
        .lock()
        .unwrap()
        .outputs
        .get(&id)
        .cloned()
        .ok_or("This result expired.")?;
    crate::platform::open(&path)
}

#[tauri::command]
async fn run_job(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    ids: Vec<String>,
    format: Format,
    options: Options,
    attachments: Option<JobAttachments>,
    progress: Channel<Progress>,
) -> Result<JobResults, String> {
    options.validate(format).map_err(|e| e.to_string())?;
    let mut attachments = attachments.unwrap_or_default();
    let redactions = std::mem::take(&mut attachments.redactions);
    let job = Arc::new(ActiveJob::saving());
    let (files, watermark, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let files = inner.input_selection(&ids)?;
        let watermark = inner.watermark_path(
            attachments.watermark_id.as_deref(),
            options.image_watermark.is_some(),
        )?;
        let directory = inner.output_directory(attachments.output_directory_id.as_deref())?;
        if options
            .name_index
            .checked_add(files.len() as u32 - 1)
            .is_none_or(|n| n > 1_000_000)
        {
            return Err("Filename sequence exceeds its supported range.".into());
        }
        inner.active = Some(job.clone());
        (files, watermark, directory)
    };
    let worker = job.clone();
    let smoke_stages = state
        .smoke_receipt
        .as_ref()
        .map(|_| Arc::new(Mutex::new(Vec::new())));
    let observed = smoke_stages.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    // Files processed at once follow the person's performance preference and
    // the largest image in the batch. Smoke runs stay strictly sequential so
    // their staged cancel and close hooks keep their meaning.
    let largest = files
        .iter()
        .map(|file| crate::performance::image_memory_estimate(file.info.width, file.info.height))
        .max()
        .unwrap_or(0);
    let workers = if smoke_mode == SmokeMode::Convert && observed.is_none() {
        app.state::<crate::performance::Performance>()
            .plan(largest)
            .workers
            .min(files.len())
            .max(1)
    } else {
        1
    };
    worker.set_slots(workers);
    let computation = tauri::async_runtime::spawn_blocking(move || {
        enum Outcome {
            Done(ResultFile, PathBuf),
            Failed(Failure),
            Cancelled,
        }
        let total = files.len();
        let queue = Mutex::new(files.into_iter().enumerate());
        let finished: Mutex<Vec<(usize, Outcome)>> = Mutex::new(Vec::new());
        let process = |index: usize, file: Selected| -> Outcome {
            let mut options = options.clone();
            options.name_index += index as u32;
            if let Some(areas) = redactions.get(&file.id) {
                options.redactions.clone_from(areas);
            }
            match runner::convert(
                &file.path,
                format,
                &options,
                watermark.as_deref(),
                directory.as_deref(),
                &worker,
                |stage| {
                    if let Some(stages) = &observed {
                        stages.lock().unwrap().push(stage.clone());
                        if stage == "encoding" {
                            match smoke_mode {
                                SmokeMode::Convert => {}
                                SmokeMode::Cancel => worker.cancel(),
                                SmokeMode::Close => {
                                    if let Some(window) = &smoke_window {
                                        let _ = window.close();
                                    }
                                }
                            }
                        }
                    }
                    let _ = progress.send(Progress {
                        input_id: file.id.clone(),
                        stage,
                    });
                },
            ) {
                Ok(done) => {
                    if done.output.parent() != directory.as_deref().or_else(|| file.path.parent())
                        || done.output == file.path
                        || !done.output.is_file()
                    {
                        return Outcome::Failed(Failure {
                            input_id: file.id,
                            name: file.name,
                            message: "The output location could not be validated.".into(),
                        });
                    }
                    let id = Uuid::new_v4().to_string();
                    let name = done
                        .output
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into();
                    Outcome::Done(
                        ResultFile {
                            webp_compression: done.webp_compression,
                            quality: done.quality,
                            gif_transparency: done.gif_transparency,
                            icon_images: done.icon_images,
                            png_compression: done.png_compression,
                            metadata_retained: done.metadata_retained,
                            notices: done.notices,
                            id,
                            name,
                            input_name: file.name,
                            input_id: file.id,
                            bytes: done.output_bytes,
                            width: done.width,
                            height: done.height,
                            preview: None,
                        },
                        done.output,
                    )
                }
                Err(message) => {
                    if worker.cancelled() {
                        Outcome::Cancelled
                    } else {
                        Outcome::Failed(Failure {
                            input_id: file.id,
                            name: file.name,
                            message,
                        })
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        if worker.cancelled() {
                            break;
                        }
                        let Some((index, file)) = queue.lock().unwrap().next() else {
                            break;
                        };
                        let outcome = process(index, file);
                        finished.lock().unwrap().push((index, outcome));
                    }
                });
            }
        });
        // Results keep the order the files were chosen in, whichever finished first.
        let mut finished = finished.into_inner().unwrap();
        finished.sort_by_key(|(index, _)| *index);
        let mut result = JobResults {
            results: Vec::new(),
            failures: Vec::new(),
            cancelled: finished.len() < total && worker.cancelled(),
        };
        let mut outputs = Vec::new();
        for (_, outcome) in finished {
            match outcome {
                Outcome::Done(file, output) => {
                    outputs.push((file.id.clone(), output));
                    result.results.push(file);
                }
                Outcome::Failed(failure) => result.failures.push(failure),
                Outcome::Cancelled => result.cancelled = true,
            }
        }
        (result, outputs)
    })
    .await;
    if let Ok((done, _)) = &computation {
        let (made, failed) = (done.results.len(), done.failures.len());
        crate::notify::finished(&app, made, failed, done.cancelled);
    }
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let (result, outputs) =
        computation.map_err(|_| "The processing task ended unexpectedly.".to_owned())?;
    for (id, path) in outputs {
        inner.remember_output(id, path);
    }
    if let Some(path) = &state.smoke_receipt {
        let receipt = serde_json::json!({"result": &result, "outputs": inner.outputs.values().collect::<Vec<_>>(), "stages": smoke_stages.map(|stages| stages.lock().unwrap().clone())});
        let mut receipt_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        receipt_file
            .write_all(&serde_json::to_vec_pretty(&receipt).unwrap())
            .map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    Ok(result)
}
#[tauri::command]
fn reveal_result(state: State<'_, Workspace>, id: String) -> Result<(), String> {
    let path = state
        .inner
        .lock()
        .unwrap()
        .outputs
        .get(&id)
        .cloned()
        .ok_or("This result expired.")?;
    crate::platform::reveal(&path)
}

#[derive(Deserialize)]
struct HistoryOutputRequest {
    id: String,
    bytes: u64,
    width: u32,
    height: u32,
}
#[derive(Deserialize)]
struct HistoryRequest {
    operation: String,
    title: String,
    files: u32,
    failed: u32,
    cancelled: bool,
    input_formats: Vec<String>,
    input_bytes: u64,
    outputs: Vec<HistoryOutputRequest>,
    settings: Option<serde_json::Value>,
}
#[tauri::command]
fn history_list(history: State<'_, History>) -> HistoryView {
    history.view()
}
/// Removes passwords and similar secrets from settings before they reach
/// History on disk, whatever the page sends.
fn strip_secrets(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|key, _| {
                let key = key.to_ascii_lowercase();
                !["password", "passphrase", "secret", "token"]
                    .iter()
                    .any(|s| key.contains(s))
            });
            map.values_mut().for_each(strip_secrets);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip_secrets),
        _ => {}
    }
}
#[cfg(test)]
mod secret_tests {
    #[test]
    fn history_settings_never_keep_passwords() {
        let mut v = serde_json::json!({"to":"zip","password":"pw","nested":[{"ownerPassword":"x","level":6}]});
        super::strip_secrets(&mut v);
        assert_eq!(v, serde_json::json!({"to":"zip","nested":[{"level":6}]}));
    }
}
/// Records a finished operation. Output paths are resolved natively from the
/// session's result tokens; the renderer never supplies a path.
#[tauri::command]
fn history_record(
    state: State<'_, Workspace>,
    history: State<'_, History>,
    record: HistoryRequest,
) -> Result<bool, String> {
    let settings_size = record
        .settings
        .as_ref()
        .map(|v| v.to_string().len())
        .unwrap_or(0);
    if record.operation.len() > 40
        || record.title.len() > 120
        || record.input_formats.len() > 32
        || record.outputs.len() > 100_000
        || settings_size > 64 * 1024
    {
        return Err("This history record is too large.".into());
    }
    let mut record = record;
    if let Some(settings) = record.settings.as_mut() {
        strip_secrets(settings);
    }
    let outputs: Vec<StoredOutput> = {
        let inner = state.inner.lock().unwrap();
        record
            .outputs
            .iter()
            .filter_map(|o| {
                inner.outputs.get(&o.id).map(|path| StoredOutput {
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    path: path.clone(),
                    bytes: o.bytes,
                    width: o.width,
                    height: o.height,
                })
            })
            .collect()
    };
    let mut output_formats: Vec<String> = Vec::new();
    for output in &outputs {
        let ext = output
            .path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| "folder".into());
        if !output_formats.contains(&ext) {
            output_formats.push(ext);
        }
    }
    history.record(StoredEntry {
        id: uuid::Uuid::new_v4().to_string(),
        at_ms: crate::history::now_ms(),
        operation: record.operation,
        title: record.title,
        files: record.files,
        failed: record.failed,
        cancelled: record.cancelled,
        input_formats: record.input_formats,
        output_formats,
        input_bytes: record.input_bytes,
        output_bytes: outputs.iter().map(|o| o.bytes).sum(),
        outputs,
        settings: record.settings,
    })
}
#[tauri::command]
fn history_remove(history: State<'_, History>, id: String) -> Result<(), String> {
    history.remove(&id)
}
#[tauri::command]
fn history_clear(history: State<'_, History>) -> Result<(), String> {
    history.clear()
}
#[tauri::command]
fn history_configure(
    history: State<'_, History>,
    enabled: bool,
    retention_days: u32,
) -> Result<(), String> {
    history.configure(enabled, retention_days)
}
#[tauri::command]
fn history_open(history: State<'_, History>, id: String, index: usize) -> Result<(), String> {
    crate::platform::open(&history.output_path(&id, index)?)
}
#[tauri::command]
fn history_reveal(history: State<'_, History>, id: String, index: usize) -> Result<(), String> {
    crate::platform::reveal(&history.output_path(&id, index)?)
}
/// Whether this computer's own codec can open and save HEIC photos.
#[derive(serde::Serialize)]
struct HeicSupport {
    open: bool,
    save: bool,
}
#[tauri::command(async)]
fn heic_support() -> HeicSupport {
    let has = |formats: Vec<filewirl_core::Format>| formats.contains(&filewirl_core::Format::Heif);
    HeicSupport {
        open: has(filewirl_core::Format::inputs()),
        save: has(filewirl_core::Format::outputs()),
    }
}

/// Audio formats this installation can actually write.
#[tauri::command]
fn audio_outputs() -> Vec<&'static str> {
    filewirl_core::files::audio_outputs_with(runner::media_engine().as_deref())
}

/// The only bitrates M4A and AAC can be saved at here, in mono and in stereo; empty when any can.
#[tauri::command(async)]
fn aac_bitrates() -> [Vec<u32>; 2] {
    filewirl_core::files::aac_bitrates_with(runner::media_engine().as_deref())
}

#[tauri::command]
fn video_outputs() -> Vec<&'static str> {
    filewirl_core::files::video_outputs_with(runner::media_engine().as_deref())
}
/// The languages this computer's own text recogniser reads, if it has one.
#[tauri::command(async)]
fn ocr_languages() -> Vec<String> {
    filewirl_core::ocr_languages()
}
/// HEVC and ProRes, where an encoder on this computer can save them.
#[tauri::command(async)]
fn video_codecs() -> Vec<&'static str> {
    filewirl_core::files::video_codecs_with(runner::media_engine().as_deref())
}

#[tauri::command]
fn system_video_outputs() -> Vec<&'static str> {
    filewirl_core::files::system_video_outputs_with(runner::media_engine().as_deref())
}
/// What this computer can do with H.264, HEVC and AAC, and by which route.
/// It asks other programs what they support, so it runs off the interface thread.
#[tauri::command]
async fn media_codecs() -> Result<Vec<filewirl_core::files::CodecSupport>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        filewirl_core::files::media_codecs(runner::media_engine().as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn license_text(app: tauri::AppHandle, third_party: Option<bool>) -> Result<String, String> {
    if third_party.unwrap_or(false) {
        let root = app.path().resource_dir().map_err(|e| e.to_string())?;
        let mut text = String::new();
        for name in [
            "RUST-NOTICES.txt",
            "STUDIO-RUST-NOTICES.txt",
            "STUDIO-WEB-NOTICES.txt",
        ] {
            let notice = std::fs::read_to_string(root.join(name)).map_err(|_| {
                "Third-party notices are missing from this development bundle.".to_owned()
            })?;
            text.push_str(&notice);
            text.push_str("\n\n");
        }
        return Ok(text);
    }
    Ok(format!(
        "Filewirl\nCopyright © 2026 Rohit Kumar Pulamarasetty.\nSoftware: Apache-2.0. Branding has separate terms.\n\n{}",
        include_str!("../../../../LICENSE")
    ))
}

fn unicode_arguments(
    args: impl IntoIterator<Item = std::ffi::OsString>,
) -> Result<Vec<String>, &'static str> {
    args.into_iter()
        .map(|value| {
            value
                .into_string()
                .map_err(|_| "Command-line paths must use valid Unicode.")
        })
        .collect()
}

/// Claims the job slot so a restart can never interrupt work, and no work can
/// start while Studio is on its way out. False if a task or chooser is busy.
pub fn hold_for_restart(app: &tauri::AppHandle) -> bool {
    app.state::<Workspace>().claim_idle()
}
pub fn release_restart(app: &tauri::AppHandle) {
    app.state::<Workspace>().inner.lock().unwrap().active = None;
}
impl Workspace {
    /// Deletes the copies kept for previews. Quitting ends the process without
    /// dropping its state, so it has to be asked for.
    fn forget_previews(&self) {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).trial = None;
        self.laid_out.forget();
    }
    /// Frees the job slot if `job` still holds it.
    fn release(&self, job: &Arc<ActiveJob>) {
        // This runs while a panic unwinds, so it must not panic on the lock.
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if inner.active.as_ref().is_some_and(|a| Arc::ptr_eq(a, job)) {
            inner.active = None;
        }
    }
    fn claim_idle(&self) -> bool {
        let mut inner = self.inner.lock().unwrap();
        if inner.active.is_some() || self.choosing.load(Ordering::Acquire) {
            return false;
        }
        inner.active = Some(Arc::new(ActiveJob::default()));
        true
    }
}

/// Closes a hidden Studio once its work is done, unless it was brought back.
fn close_when_idle(window: tauri::Window) {
    std::thread::spawn(move || {
        // The page may start the next job of a batch a moment later.
        let mut quiet = 0;
        while quiet < 25 {
            std::thread::sleep(Duration::from_millis(100));
            if window.is_visible().unwrap_or(true) {
                return;
            }
            let busy = window
                .state::<Workspace>()
                .inner
                .lock()
                .unwrap()
                .active
                .is_some();
            quiet = if busy { 0 } else { quiet + 1 };
        }
        let _ = window.close();
    });
}

pub fn start() {
    let mut workspace = Workspace::default();
    let args = unicode_arguments(std::env::args_os()).unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(1);
    });
    if let Some(index) = args.iter().position(|s| s == "--smoke")
        && let (Some(input), Some(receipt)) = (args.get(index + 1), args.get(index + 2))
    {
        if args.iter().any(|arg| arg == "--drop-selection") {
            *workspace.pending_open_paths.get_mut().unwrap() = Some(
                std::iter::once(input)
                    .chain(
                        args.windows(2)
                            .filter(|pair| pair[0] == "--also")
                            .map(|pair| &pair[1]),
                    )
                    .map(PathBuf::from)
                    .collect(),
            );
            workspace.smoke_receipt = Some(PathBuf::from(receipt));
        } else if args.iter().any(|arg| arg == "--animation") {
            let file = utility_file(PathBuf::from(input)).unwrap_or_else(|message| {
                eprintln!("{message}");
                std::process::exit(1)
            });
            let info = filewirl_core::inspect_animation(&file.path, &Cancellation::default())
                .unwrap_or_else(|error| {
                    eprintln!("{error}");
                    std::process::exit(1)
                });
            workspace.inner.get_mut().unwrap().animation = Some(AnimationSelection { file, info });
            workspace.smoke_animation = true;
            workspace.smoke_all_frames = args.iter().any(|arg| arg == "--all-frames");
            workspace.smoke_receipt = Some(PathBuf::from(receipt));
            workspace.smoke_mode = if args
                .iter()
                .any(|arg| arg == "--close-on-frame" || arg == "--close-on-frames")
            {
                SmokeMode::Close
            } else if args
                .iter()
                .any(|arg| arg == "--cancel-on-frame" || arg == "--cancel-on-frames")
            {
                SmokeMode::Cancel
            } else {
                SmokeMode::Convert
            };
        } else if args.iter().any(|arg| arg == "--checksum") {
            workspace.smoke_checksum = true;
            workspace.smoke_mode = if args.iter().any(|arg| arg == "--close-on-hash") {
                SmokeMode::Close
            } else if args.iter().any(|arg| arg == "--cancel-on-hash") {
                SmokeMode::Cancel
            } else {
                SmokeMode::Convert
            };
            for path in std::iter::once(input).chain(
                args.windows(2)
                    .filter(|pair| pair[0] == "--also")
                    .map(|pair| &pair[1]),
            ) {
                match utility_file(PathBuf::from(path)) {
                    Ok(file)
                        if workspace.inner.get_mut().unwrap().utility_files.len()
                            < folders::MAX_FILES =>
                    {
                        workspace.inner.get_mut().unwrap().utility_files.push(file)
                    }
                    _ => {
                        eprintln!("The checksum test selection is invalid.");
                        std::process::exit(1);
                    }
                }
            }
            workspace.smoke_receipt = Some(PathBuf::from(receipt));
        } else {
            match selected(PathBuf::from(input)) {
                Ok(file) => {
                    workspace.inner.get_mut().unwrap().files.push(file);
                    for pair in args.windows(2).filter(|pair| pair[0] == "--also") {
                        match selected(PathBuf::from(&pair[1])) {
                            Ok(file) => {
                                workspace.inner.get_mut().unwrap().files.push(file);
                            }
                            Err(error) => {
                                eprintln!("{error}");
                                std::process::exit(1);
                            }
                        }
                    }
                    workspace.smoke_receipt = Some(PathBuf::from(receipt));
                    workspace.smoke_mode = if args.iter().any(|arg| arg == "--close-on-encode") {
                        SmokeMode::Close
                    } else if args.iter().any(|arg| arg == "--cancel-on-encode") {
                        SmokeMode::Cancel
                    } else {
                        SmokeMode::Convert
                    };
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            }
        }
    }
    if workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && let Some(index) = args.iter().position(|arg| arg == "--to")
    {
        match args
            .get(index + 1)
            .and_then(|value| value.parse::<Format>().ok())
        {
            Some(format) => workspace.smoke_format = Some(format),
            None => {
                eprintln!("The output test format is invalid.");
                std::process::exit(1);
            }
        }
    }
    if workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && let Some(index) = args.iter().position(|arg| arg == "--crop")
    {
        let crop = args
            .get(index + 1)
            .and_then(|value| serde_json::from_str::<Crop>(value).ok());
        let options = Options {
            crop,
            ..Options::default()
        };
        if crop.is_none() || options.validate(Format::Png).is_err() {
            eprintln!("The crop test rectangle is invalid.");
            std::process::exit(1);
        }
        workspace.smoke_crop = crop;
    }
    if workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && let Some(index) = args
            .iter()
            .position(|arg| arg == "--resize" || arg == "--settings")
    {
        let options = args
            .get(index + 1)
            .and_then(|value| serde_json::from_str::<Options>(value).ok());
        if options.as_ref().is_none_or(|options| {
            options
                .validate(workspace.smoke_format.unwrap_or(Format::Webp))
                .is_err()
        }) {
            eprintln!("The resize test settings are invalid.");
            std::process::exit(1);
        }
        workspace.smoke_resize = options;
    }
    if workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && let Some(index) = args.iter().position(|arg| arg == "--watermark")
    {
        let file = args
            .get(index + 1)
            .ok_or("Choose a watermark test image.")
            .and_then(|path| {
                selected(PathBuf::from(path)).map_err(|_| "The watermark test image is invalid.")
            });
        match file {
            Ok(file) => workspace.inner.get_mut().unwrap().watermark = Some(file),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        }
    }
    if workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && let Some(index) = args.iter().position(|arg| arg == "--output-directory")
    {
        let folder = args
            .get(index + 1)
            .ok_or("Choose an output test folder.")
            .and_then(|path| {
                destination(PathBuf::from(path)).map_err(|_| "The output test folder is invalid.")
            });
        match folder {
            Ok(folder) => workspace.inner.get_mut().unwrap().destination = Some(folder),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        }
    }
    workspace.smoke_palette = workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && args.iter().any(|arg| arg == "--palette");
    if workspace.smoke_palette {
        if args.iter().any(|arg| arg == "--close-on-palette") {
            workspace.smoke_mode = SmokeMode::Close;
        } else if args.iter().any(|arg| arg == "--cancel-on-palette") {
            workspace.smoke_mode = SmokeMode::Cancel;
        }
    }
    workspace.smoke_edit_preview =
        workspace.smoke_receipt.is_some() && args.iter().any(|arg| arg == "--edit-preview");
    if workspace.smoke_edit_preview {
        if args.iter().any(|arg| arg == "--close-on-preview") {
            workspace.smoke_mode = SmokeMode::Close;
        } else if args.iter().any(|arg| arg == "--cancel-on-preview") {
            workspace.smoke_mode = SmokeMode::Cancel;
        }
    }
    workspace.smoke_preview =
        workspace.smoke_receipt.is_some() && args.iter().any(|arg| arg == "--preview");
    workspace.smoke_metadata = workspace.smoke_receipt.is_some()
        && !workspace.smoke_checksum
        && args.iter().any(|arg| arg == "--metadata");
    if workspace.smoke_metadata {
        if args.iter().any(|arg| arg == "--close-on-metadata") {
            workspace.smoke_mode = SmokeMode::Close;
        } else if args.iter().any(|arg| arg == "--cancel-on-metadata") {
            workspace.smoke_mode = SmokeMode::Cancel;
        }
    }
    // Native command-line paths follow the same asynchronous admission as OS drops.
    // Renderer commands still accept opaque tokens only.
    let launch = match (&workspace.smoke_receipt, std::env::current_dir()) {
        (None, Ok(cwd)) => handoff::parse(args.get(1..).unwrap_or_default(), &cwd),
        _ => None,
    };
    workspace.smoke_image_pdf = args.iter().any(|arg| arg == "--image-pdf");
    let smoke = workspace.smoke_receipt.is_some();
    let background = !smoke && args.iter().any(|arg| arg == crate::startup::BACKGROUND);
    let mut context = tauri::generate_context!();
    // Started at sign-in for Wirl: Studio is made when it is first opened.
    if background {
        for window in &mut context.config_mut().app.windows {
            window.create = false;
        }
    }
    // Started for Wirl: Studio waits hidden until it is asked for.
    if launch
        .as_ref()
        .is_some_and(|l| l.mode == handoff::Mode::Wirl && !l.files.is_empty())
    {
        for window in &mut context.config_mut().app.windows {
            window.visible = false;
        }
    }
    let mut builder = tauri::Builder::default();
    // Registered first, so a second launch hands over before anything else
    // starts. macOS delivers files to the running app by itself.
    if !smoke && !cfg!(target_os = "macos") {
        builder = builder.plugin(tauri_plugin_single_instance::init(wirl::second_instance));
    }
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .on_menu_event(|app, event| {
            let action = match event.id().as_ref() {
                "zoom-in" => 1,
                "zoom-out" => -1,
                "zoom-reset" => 0,
                _ => return,
            };
            let updates = app
                .state::<Workspace>()
                .zoom_updates
                .lock()
                .unwrap()
                .clone();
            if let Some(updates) = updates {
                let _ = updates.send(action);
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            add_zoom_menu(app)?;
            // Smoke runs never read or write the person's real history.
            let history = match app.path().app_data_dir() {
                Ok(folder) if !smoke => History::load(folder.join("history.json")),
                _ => History::disabled(),
            };
            app.manage(history);
            let performance = match app.path().app_data_dir() {
                Ok(folder) if !smoke => {
                    crate::performance::Performance::load(folder.join("performance.json"))
                }
                _ => crate::performance::Performance::disabled(),
            };
            app.manage(performance);
            app.manage(match app.path().app_data_dir() {
                Ok(folder) if !smoke => {
                    settings::OutputPreference::load(folder.join("output.json"))
                }
                _ => settings::OutputPreference::default(),
            });
            // A smoke run neither reads nor writes the person's staged updates.
            let staged = match app.path().app_data_dir() {
                Ok(folder) if !smoke => Updater::load(&folder.join("updates")),
                _ => Updater::default(),
            };
            #[cfg(feature = "update-testing")]
            crate::update_testing::start(app.handle().clone(), staged.failed_install());
            app.manage(staged);
            app.manage(match app.path().app_data_dir() {
                Ok(folder) if !smoke => {
                    crate::notify::Notifications::load(folder.join("notifications.json"))
                }
                _ => crate::notify::Notifications::default(),
            });
            if let (false, Ok(folder)) = (smoke, app.path().app_data_dir()) {
                let place = crate::place::Place::new(folder.join("window.json"));
                if let Some(window) = app.get_webview_window("studio") {
                    place.restore(&window);
                }
                app.manage(place);
            }
            #[cfg(feature = "ui-driver")]
            crate::driver::start(app.handle().clone());
            app.manage(match app.path().app_data_dir() {
                Ok(folder) if !smoke => crate::drag::Drag::load(folder.join("wirl.json")),
                _ => crate::drag::Drag::disabled(),
            });
            if !smoke {
                crate::tray::setup(app.handle(), background);
                crate::startup::refresh();
                crate::drag::apply(app.handle());
                if background && !crate::tray::reachable(app.handle()) {
                    // Nothing to wait for and nowhere to show it.
                    app.handle().exit(0);
                }
            }
            if let Some(launch) = launch.clone() {
                wirl::receive(app.handle(), launch);
            }
            Ok(())
        })
        .manage(workspace)
        .invoke_handler(tauri::generate_handler![
            selection,
            crate::performance::performance_get,
            crate::performance::performance_set,
            updater::download_update,
            updater::update_progress,
            updater::cancel_download,
            updater::update_status,
            updater::set_install_on_quit,
            updater::install_update,
            updater::discard_update,
            animation_selection,
            choose_animation,
            preview_animation,
            save_animation_frame,
            save_animation_frames,
            subscribe_image_drop,
            enable_image_drop,
            cancel_image_drop,
            utility_selection,
            choose_files,
            clear_files,
            enable_page_drop,
            hash_files,
            preview_image,
            preview_detail,
            choose_images,
            choose_any_files,
            choose_any_folder,
            wirl::cancel_handoff,
            choose_watermark,
            choose_output_directory,
            settings::default_folder_get,
            settings::default_folder_choose,
            settings::default_folder_clear,
            settings::temporary_clear,
            clear_selection,
            keep_images,
            run_job,
            image_pdf_layout,
            create_image_pdf,
            combine_layout,
            combine_images,
            split_layout,
            split_image,
            compatible_image_tools,
            open_result,
            open_wirl_settings,
            open_author_page,
            open_tool_guide,
            open_support_page,
            app_version,
            audio_outputs,
            aac_bitrates,
            heic_support,
            video_outputs,
            system_video_outputs,
            ocr_languages,
            video_codecs,
            media_codecs,
            check_for_updates,
            open_filewirl_page,
            preview_edits,
            extract_palette,
            inspect_image_metadata,
            cancel_job,
            reveal_result,
            files::reveal_chosen,
            license_text,
            history_list,
            history_record,
            history_remove,
            history_clear,
            history_configure,
            history_open,
            history_reveal,
            pdf::pdf_selection,
            pdf::choose_pdfs,
            pdf::remove_pdf,
            pdf::clear_pdfs,
            pdf::save_pdf,
            pdf::unlock_pdf,
            pdf::pdf_pages,
            pdf::edit::pdf_edit_info,
            pdf::edit::pdf_edit_text,
            pdf::edit::save_pdf_edit,
            pdf::edit::signature_list,
            pdf::edit::signature_save,
            pdf::edit::signature_delete,
            pdf::subscribe_pdf_drop,
            pdf::enable_pdf_drop,
            files::file_selection,
            files::choose_documents,
            files::choose_document_folder,
            files::remove_document,
            files::clear_documents,
            files::run_file_tool,
            files::preview_table,
            files::preview_text,
            files::preview_bytes,
            files::document_layout,
            files::document_pages,
            files::media_bytes,
            files::media_preview,
            files::subscribe_file_drop,
            files::enable_file_drop,
            subscribe_interface_zoom,
            wirl::wirl_load,
            wirl::wirl_run,
            wirl::wirl_cancel,
            wirl::wirl_open_studio,
            wirl::wirl_reveal,
            wirl::wirl_close,
            wirl::subscribe_handoff,
            wirl::accept_handoff,
            crate::notify::notification_get,
            crate::notify::notification_set,
            crate::notify::notify_update,
            crate::integrate::integration_status,
            crate::integrate::integration_set,
            wirl::wirl_subscribe,
            crate::drag::wirl_settings_get,
            crate::drag::wirl_settings_set
        ])
        // Local previews only: the page asks by id, never by path, and only
        // the Studio window is answered.
        .register_asynchronous_uri_scheme_protocol("filewirl-media", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let allowed = ctx.webview_label() == "studio";
            tauri::async_runtime::spawn_blocking(move || {
                let id = request.uri().path().trim_start_matches('/');
                let path = allowed
                    .then(|| files::previewable(&app.state::<Workspace>(), id))
                    .flatten()
                    .unwrap_or_default();
                let range = request.headers().get("range").and_then(|v| v.to_str().ok());
                responder.respond(files::serve_media(&path, range));
            });
        })
        .on_window_event(|window, event| {
            if window.label() == "wirl" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    wirl::dismiss(window.app_handle());
                }
                if let tauri::WindowEvent::DragDrop(event) = event {
                    wirl::drag_event(window, event);
                }
                return;
            }
            if let tauri::WindowEvent::DragDrop(event) = event {
                dropped(window, event);
            }
            if window.label() == "studio"
                && let Some(place) = window.try_state::<crate::place::Place>()
            {
                match event {
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
                        place.note(window)
                    }
                    tauri::WindowEvent::CloseRequested { .. } => place.save(),
                    _ => {}
                }
            }
            // The wheel kept ready for a drag is a window too, and would hold a
            // closed Filewirl open without anyone seeing it.
            if window.label() == "studio"
                && matches!(event, tauri::WindowEvent::Destroyed)
                && !crate::tray::holds_studio(window.app_handle())
            {
                wirl::rest(window.app_handle());
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Workspace>();
                if wirl::wirl_is_working(&state) || crate::tray::close_to_tray(window.app_handle())
                {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
                // Closing is not cancelling: a job that is writing files
                // finishes unseen, then Studio closes. Quit still cancels.
                // Automated runs check the cancelling path instead.
                let saving = state
                    .inner
                    .lock()
                    .unwrap()
                    .active
                    .as_ref()
                    .is_some_and(|job| job.is_saving());
                if saving && state.smoke_receipt.is_none() {
                    api.prevent_close();
                    let _ = window.hide();
                    close_when_idle(window.clone());
                    return;
                }
                if let Some(cancel) = &*state.drop_cancel.lock().unwrap() {
                    cancel.cancel();
                }
                if let Some(job) = state.inner.lock().unwrap().active.clone() {
                    api.prevent_close();
                    job.cancel();
                    if state.closing.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    let window = window.clone();
                    std::thread::spawn(move || {
                        while window
                            .state::<Workspace>()
                            .inner
                            .lock()
                            .unwrap()
                            .active
                            .is_some()
                        {
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        let _ = window.close();
                    });
                }
            }
        })
        .build(context)
        .expect("Filewirl Studio could not start")
        .run(|app, event| {
            // Finder "Open With" and `open -a` deliver files to a running Studio
            // as an open-documents event; admit them like a drop.
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = &event {
                let paths: Vec<PathBuf> =
                    urls.iter().filter_map(|u| u.to_file_path().ok()).collect();
                if !paths.is_empty() {
                    // The macOS Wirl host may have asked for a particular tool.
                    let tool = app
                        .path()
                        .app_data_dir()
                        .ok()
                        .and_then(|d| handoff::take_note(&d, std::time::SystemTime::now()));
                    match tool {
                        Some(tool) => wirl::dispatch(
                            app,
                            handoff::Launch {
                                mode: handoff::Mode::Studio,
                                tool: Some(tool),
                                files: paths,
                            },
                        ),
                        None => open_paths(app, paths),
                    }
                }
            }
            // Open Studio or the Dock icon while it finishes work unseen.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                wirl::show_studio(app);
            }
            if let tauri::RunEvent::Exit = event {
                if let Some(place) = app.try_state::<crate::place::Place>() {
                    place.save();
                }
                app.state::<Workspace>().forget_previews();
                updater::apply_on_exit(app);
                return;
            }
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                // The last window closed while Filewirl waits in the background.
                if code.is_none() && crate::tray::holds_studio(app) {
                    api.prevent_exit();
                    return;
                }
                // A restart-to-update already holds the job slot.
                if app.state::<Updater>().restarting() {
                    return;
                }
                let state = app.state::<Workspace>();
                if let Some(job) = state.inner.lock().unwrap().active.clone() {
                    api.prevent_exit();
                    job.cancel();
                    if state.closing.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    let app = app.clone();
                    std::thread::spawn(move || {
                        while app
                            .state::<Workspace>()
                            .inner
                            .lock()
                            .unwrap()
                            .active
                            .is_some()
                        {
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        app.exit(0);
                    });
                }
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_restart_to_update_never_interrupts_a_running_job() {
        let workspace = super::Workspace::default();
        let job = std::sync::Arc::new(crate::runner::ActiveJob::default());
        workspace.inner.lock().unwrap().active = Some(job.clone());
        assert!(!workspace.claim_idle());
        assert!(!job.cancelled(), "the job is left running");
        workspace.inner.lock().unwrap().active = None;
        assert!(workspace.claim_idle());
        // The slot is now taken, so no new job can start.
        assert!(workspace.inner.lock().unwrap().active.is_some());
    }

    use super::*;

    #[test]
    fn quitting_leaves_no_copy_of_a_previewed_file() {
        let workspace = Workspace::default();
        let [picture, pages] = [0, 1].map(|_| tempfile::tempdir().unwrap());
        let folders = [picture.path().to_owned(), pages.path().to_owned()];
        std::fs::write(folders[0].join("photo.png"), b"x").unwrap();
        workspace.inner.lock().unwrap().trial = Some(Trial {
            id: "a".into(),
            path: folders[0].join("photo.png"),
            _folder: picture,
        });
        workspace.laid_out.keep(pages);
        assert!(folders.iter().all(|f| f.is_dir()));
        workspace.forget_previews();
        assert!(folders.iter().all(|f| !f.exists()));
    }

    #[test]
    fn every_tool_opens_its_own_guide() {
        let site: serde_json::Value =
            serde_json::from_str(include_str!("../../../../website/features.json")).unwrap();
        let pages: Vec<(String, String)> = site["categories"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c["tools"].as_array().unwrap())
            .map(|t| {
                let text = |key: &str| t[key].as_str().unwrap().to_owned();
                (
                    text("name"),
                    format!("https://filewirl.app/{}", text("page")),
                )
            })
            .collect();
        for tool in filewirl_core::tool_capabilities() {
            let page = guide_page(tool.title).unwrap();
            assert!(pages.contains(&(tool.title.into(), page)), "{}", tool.id);
        }
        assert_eq!(guide_page("https://example.org"), None);
    }

    #[test]
    fn work_that_panics_frees_the_job_slot_and_leaves_a_newer_job() {
        let app = tauri::test::mock_builder()
            .manage(Workspace::default())
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let state = app.state::<Workspace>();
        let job = Arc::new(ActiveJob::default());
        state.inner.lock().unwrap().active = Some(job.clone());
        let slot = JobSlot::new(app.handle(), &job);
        let work = std::thread::spawn(move || {
            let _slot = slot;
            panic!("a damaged animation");
        });
        assert!(work.join().is_err());
        assert!(state.inner.lock().unwrap().active.is_none());
        let newer = Arc::new(ActiveJob::default());
        state.inner.lock().unwrap().active = Some(newer);
        drop(JobSlot::new(app.handle(), &job));
        assert!(state.inner.lock().unwrap().active.is_some());
    }

    fn file() -> Selected {
        Selected {
            id: Uuid::new_v4().to_string(),
            name: "photo.png".into(),
            path: PathBuf::from("private-input/photo.png"),
            preview: None,
            info: Summary {
                icon_images: vec![],
                format: Format::Png,
                width: 10,
                height: 10,
                bytes: 100,
                alpha: false,
                icc: false,
                editable: true,
            },
        }
    }
    #[test]
    fn saved_results_stay_openable_until_the_oldest_are_dropped() {
        let mut inner = Inner::default();
        for n in 0..=MAX_REMEMBERED_OUTPUTS {
            inner.remember_output(format!("r{n}"), PathBuf::from("result.png"));
        }
        assert_eq!(inner.outputs.len(), MAX_REMEMBERED_OUTPUTS);
        assert!(!inner.outputs.contains_key("r0"));
        assert!(inner.outputs.contains_key("r1"));
    }
    #[test]
    fn animation_tokens_are_isolated_and_serialization_omits_paths() {
        let file = UtilityFile {
            id: "animation-token".into(),
            name: "motion.gif".into(),
            bytes: 12,
            path: PathBuf::from("private-motion.gif"),
        };
        let selection = AnimationSelection {
            file,
            info: filewirl_core::AnimationInfo {
                width: 1,
                height: 1,
                bytes: 12,
                loop_count: None,
                duration_ms: 0,
                frames: vec![],
            },
        };
        let json = serde_json::to_string(&selection).unwrap();
        assert!(!json.contains("path"));
        assert!(!json.contains("private-motion"));
        let inner = Inner {
            animation: Some(selection),
            ..Default::default()
        };
        assert_eq!(
            animation_path(&inner, "animation-token").unwrap(),
            PathBuf::from("private-motion.gif")
        );
        assert!(animation_path(&inner, "private-motion.gif").is_err());
        assert!(inner.preview_path("animation-token").is_err());
        assert!(
            inner
                .utility_selection(&["animation-token".into()])
                .is_err()
        );
    }
    #[test]
    fn a_section_page_keeps_only_a_drop_that_belongs_there() {
        let takes = ["mp3".to_owned(), "wav".to_owned()];
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        assert!(all_belong(&paths(&["a.mp3", "b.WAV"]), &takes));
        assert!(!all_belong(&paths(&["a.mp3", "b.png"]), &takes));
        assert!(!all_belong(&paths(&["no-extension"]), &takes));
        let folder = tempfile::Builder::new().suffix(".mp3").tempdir().unwrap();
        assert!(!all_belong(&[folder.path().to_owned()], &takes));
    }
    #[test]
    fn added_checksum_files_are_listed_once_and_stay_within_the_limit() {
        let file = |n: usize| UtilityFile {
            id: format!("id-{n}"),
            name: format!("{n}.bin"),
            bytes: 1,
            path: PathBuf::from(format!("{n}.bin")),
        };
        let mut inner = Inner::default();
        add_utility_files(&mut inner, vec![file(1), file(2)]).unwrap();
        let again = UtilityFile {
            id: "other".into(),
            ..file(2)
        };
        add_utility_files(&mut inner, vec![again, file(3)]).unwrap();
        let ids: Vec<_> = inner.utility_files.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["id-1", "id-2", "id-3"]);
        assert!(
            add_utility_files(&mut inner, (4..=folders::MAX_FILES + 1).map(file).collect())
                .is_err()
        );
        assert_eq!(inner.utility_files.len(), 3);
    }
    #[test]
    fn checksum_tokens_are_separate_and_paths_stay_native() {
        let file = UtilityFile {
            id: "file-token".into(),
            name: "document.pdf".into(),
            bytes: 3,
            path: PathBuf::from("private-document.pdf"),
        };
        let mut inner = Inner::default();
        inner.utility_files.push(file.clone());
        assert!(serde_json::to_value(&file).unwrap().get("path").is_none());
        assert_eq!(
            inner
                .utility_selection(std::slice::from_ref(&file.id))
                .unwrap()[0]
                .path,
            file.path
        );
        assert!(
            inner
                .utility_selection(&[file.id.clone(), file.id.clone()])
                .is_err()
        );
        assert!(
            inner
                .utility_selection(&["private-document.pdf".into()])
                .is_err()
        );
        assert!(
            inner
                .input_selection(std::slice::from_ref(&file.id))
                .is_err()
        );
        assert!(inner.preview_path(&file.id).is_err());
        inner.utility_files.clear();
        assert!(inner.utility_selection(&[file.id]).is_err());
    }
    #[test]
    fn renderer_cannot_supply_paths_or_reuse_expired_tokens() {
        let selected = file();
        let id = selected.id.clone();
        let mut inner = Inner {
            files: vec![selected],
            ..Inner::default()
        };
        assert!(inner.preview_path("../../private-input/photo.png").is_err());
        assert!(
            inner
                .input_selection(&["private-input/photo.png".into()])
                .is_err()
        );
        assert!(inner.input_selection(&[]).is_err());
        assert!(inner.input_selection(&vec![id.clone(); 101]).is_err());
        assert!(inner.input_selection(&[id.clone(), id.clone()]).is_err());
        assert_eq!(
            inner
                .input_selection(std::slice::from_ref(&id))
                .unwrap()
                .len(),
            1
        );
        inner.files.clear();
        assert!(inner.preview_path(&id).is_err());
        assert!(inner.input_selection(&[id]).is_err());
    }
    #[test]
    fn result_tokens_allow_preview_but_cannot_become_inputs() {
        let mut inner = Inner::default();
        let id = Uuid::new_v4().to_string();
        inner
            .outputs
            .insert(id.clone(), PathBuf::from("result.webp"));
        assert_eq!(
            inner.preview_path(&id).unwrap(),
            PathBuf::from("result.webp")
        );
        assert!(inner.input_selection(std::slice::from_ref(&id)).is_err());
    }
    #[test]
    fn output_directory_tokens_hide_paths_and_reject_files_and_expired_selections() {
        let directory = std::env::temp_dir().join(format!("filewirl-output-{}", Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let folder = destination(directory.clone()).unwrap();
        let id = folder.id.clone();
        let value = serde_json::to_value(&folder).unwrap();
        assert!(value.get("directory").is_none());
        assert!(
            !value
                .to_string()
                .contains(&directory.parent().unwrap().to_string_lossy().to_string())
        );
        let mut inner = Inner {
            destination: Some(folder),
            ..Inner::default()
        };
        assert_eq!(
            inner.output_directory(Some(&id)).unwrap(),
            Some(directory.canonicalize().unwrap())
        );
        assert!(
            inner
                .output_directory(Some("../../private-folder"))
                .is_err()
        );
        assert!(inner.output_directory(None).unwrap().is_none());
        inner.destination = None;
        assert!(inner.output_directory(Some(&id)).is_err());
        let file = directory.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(destination(file).is_err());
        assert!(
            serde_json::from_value::<JobAttachments>(
                serde_json::json!({"output_directory":"private-folder"})
            )
            .is_err()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn image_selections_have_no_arbitrary_hundred_file_quota() {
        let files: Vec<_> = (0..151)
            .map(|n| {
                let mut f = file();
                f.id = format!("image-{n}");
                f
            })
            .collect();
        let ids = files.iter().map(|f| f.id.clone()).collect::<Vec<_>>();
        let inner = Inner {
            files,
            ..Inner::default()
        };
        assert_eq!(inner.input_selection(&ids).unwrap().len(), 151);
    }
    #[test]
    fn watermark_tokens_cannot_be_paths_or_other_selections() {
        let file = file();
        let id = file.id.clone();
        let path = file.path.clone();
        let mut inner = Inner {
            files: vec![file.clone()],
            watermark: Some(file),
            ..Inner::default()
        };
        assert_eq!(inner.watermark_path(Some(&id), true).unwrap(), Some(path));
        assert!(
            inner
                .watermark_path(Some("../../private-input/photo.png"), true)
                .is_err()
        );
        assert!(inner.watermark_path(None, true).is_err());
        assert!(inner.watermark_path(Some(&id), false).is_err());
        assert!(inner.watermark_path(None, false).unwrap().is_none());
        inner.watermark = None;
        assert!(inner.watermark_path(Some(&id), true).is_err());
        assert!(
            serde_json::from_value::<Options>(
                serde_json::json!({"watermark_input":"private-input/photo.png"})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<Options>(serde_json::json!({"image_watermark":{"path":"photo.png","width_percent":20,"opacity":80,"anchor":"center","margin":4,"allow_upscale":false}})).is_err());
    }
    #[test]
    fn selection_serialization_omits_host_paths() {
        let selected = file();
        let value = serde_json::to_value(selected).unwrap();
        assert!(value.get("path").is_none());
        assert!(!value.to_string().contains("private-input"));
    }
    #[test]
    fn preview_admission_survives_waiter_cancellation() {
        let flag = Arc::new(AtomicBool::new(false));
        let permit = PreviewPermit::acquire(&flag).unwrap();
        let (ready, waiting) = std::sync::mpsc::channel();
        let (release, stop) = std::sync::mpsc::channel();
        let (finished, completion) = std::sync::mpsc::channel();
        let waiter = tauri::async_runtime::spawn(async move {
            tauri::async_runtime::spawn_blocking(move || {
                ready.send(()).unwrap();
                stop.recv().unwrap();
                drop(permit);
                finished.send(()).unwrap();
            })
            .await
            .unwrap();
        });
        waiting.recv_timeout(Duration::from_secs(2)).unwrap();
        waiter.abort();
        assert!(tauri::async_runtime::block_on(waiter).is_err());
        // The async caller is gone, but its blocking decoder still owns the
        // admission permit. A second request must remain rejected.
        assert!(PreviewPermit::acquire(&flag).is_err());
        release.send(()).unwrap();
        completion.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(PreviewPermit::acquire(&flag).is_ok());
    }
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("filewirl-preview-{}", Uuid::new_v4()));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn profiled_preview_is_srgb_oriented_and_preserves_the_source() {
        use image::ImageEncoder;
        let fixture = Fixture::new();
        let path = fixture.0.join("profiled.png");
        let profile = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let image = image::RgbaImage::from_pixel(20, 10, image::Rgba([180, 130, 90, 127]));
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        encoder.set_icc_profile(profile).unwrap();
        encoder
            .set_exif_metadata(vec![
                b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0,
                0, 0,
            ])
            .unwrap();
        encoder
            .write_image(image.as_raw(), 20, 10, image::ExtendedColorType::Rgba8)
            .unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let result = preview(&path, 640, 480).unwrap();
        let png = STANDARD
            .decode(result.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let mut decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(&png)).unwrap();
        assert!(decoder.icc_profile().unwrap().is_none());
        let output = DynamicImage::from_decoder(decoder).unwrap().into_rgba8();
        assert_eq!(output.dimensions(), (10, 20));
        let pixel = output.get_pixel(0, 0);
        for (actual, expected) in pixel.0[..3].iter().zip([189u8, 127, 83]) {
            assert!(actual.abs_diff(expected) <= 2);
        }
        assert_eq!(pixel[3], 127);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        // Native rendering re-reads the file instead of trusting old selection metadata.
        image::RgbaImage::from_pixel(20, 10, image::Rgba([20, 40, 60, 80]))
            .save(&path)
            .unwrap();
        let changed = preview(&path, 640, 480).unwrap();
        assert_ne!(changed, result);
    }
    #[test]
    fn previews_reject_special_files_and_oversized_inputs() {
        let fixture = Fixture::new();
        assert!(preview(&fixture.0, 640, 480).is_none());
        let large = fixture.0.join("large.png");
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&large)
            .unwrap();
        file.set_len(filewirl_core::max_input_bytes() + 1).unwrap();
        assert!(preview(&large, 640, 480).is_none());
        let small = fixture.0.join("small.txt");
        std::fs::write(&small, b"not an image").unwrap();
        assert!(preview(&small, 640, 480).is_none());
    }
    #[cfg(unix)]
    #[test]
    fn fifo_preview_returns_without_waiting_for_a_writer() {
        use std::os::unix::ffi::OsStrExt;
        let fixture = Fixture::new();
        let path = fixture.0.join("fifo.png");
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            sender.send(preview(&path, 640, 480)).unwrap();
        });
        assert!(
            receiver
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn svg_selection_and_preview_use_real_bounded_native_rasterization() {
        let fixture = Fixture::new();
        let path = fixture.0.join("vector.svg");
        let bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#2468ac"/></svg>"##;
        std::fs::write(&path, bytes).unwrap();
        let files = inspect_dropped_images(vec![path.clone()], &Cancellation::default())
            .unwrap()
            .files;
        assert_eq!(files[0].info.format, Format::Svg);
        assert_eq!((files[0].info.width, files[0].info.height), (20, 10));
        let encoded = preview(&path, 640, 480).unwrap();
        let png = STANDARD
            .decode(encoded.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let raster = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(raster.get_pixel(5, 5).0, [0x24, 0x68, 0xac, 255]);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let message = serde_json::to_value(&files).unwrap().to_string();
        assert!(
            !message.contains("path")
                && !message.contains(&fixture.0.to_string_lossy().to_string())
        );
    }
    #[test]
    fn image_drop_inspects_actual_files_deduplicates_and_hides_paths() {
        let fixture = Fixture::new();
        let path = fixture.0.join("写真.png");
        image::RgbaImage::from_pixel(19, 13, image::Rgba([22, 33, 44, 55]))
            .save(&path)
            .unwrap();
        let before = std::fs::read(&path).unwrap();
        let files =
            inspect_dropped_images(vec![path.clone(), path.clone()], &Cancellation::default())
                .unwrap()
                .files;
        assert_eq!(files.len(), 1);
        assert_eq!((files[0].info.width, files[0].info.height), (19, 13));
        let message = serde_json::to_value(ImageDropUpdate::Accepted {
            files: files.clone(),
            pdfs: 0,
            others: 0,
            skipped: Vec::new(),
        })
        .unwrap();
        assert_eq!(message["state"], "accepted");
        assert!(message["files"][0].get("path").is_none());
        assert!(
            message["files"][0]["id"]
                .as_str()
                .unwrap()
                .parse::<Uuid>()
                .is_ok()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let damaged = fixture.0.join("broken.png");
        std::fs::write(&damaged, b"not a picture").unwrap();
        // One damaged picture is left out and named; alone it says what is wrong.
        let mixed =
            inspect_dropped_images(vec![damaged.clone(), path], &Cancellation::default()).unwrap();
        assert_eq!(
            (mixed.files.len(), mixed.skipped),
            (1, vec!["broken.png".to_owned()])
        );
        let refused = inspect_dropped_images(vec![damaged], &Cancellation::default());
        assert!(refused.err().unwrap().starts_with("broken.png: "));
        // Removing and reordering stick, so a later addition cannot undo them.
        let other = Selected {
            id: "second".into(),
            ..files[0].clone()
        };
        let mut list = vec![files[0].clone(), other];
        keep(
            &mut list,
            &["second".into(), "gone".into(), files[0].id.clone()],
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "second");
        keep(&mut list, &["second".into()]);
        assert_eq!(list.len(), 1);
        // Appending keeps the existing order and skips files already chosen.
        let appended = append_selection(&files, files.clone());
        assert_eq!(appended.len(), 1);
        let mut inner = Inner::default();
        assert!(matches!(
            finish_image_drop(&mut inner, Ok(files), &Cancellation::default(), true),
            ImageDropUpdate::Accepted { .. }
        ));
        assert!(inner.input_selection(&[inner.files[0].id.clone()]).is_ok());
    }
    #[test]
    fn mixed_selections_are_grouped_by_type_instead_of_refused() {
        let fixture = Fixture::new();
        let folder = fixture.0.join("album");
        std::fs::create_dir(&folder).unwrap();
        let paths = [
            fixture.0.join("a.JPG"),
            fixture.0.join("scan.pdf"),
            fixture.0.join("notes.exe"),
            fixture.0.join("raw-export"),
            folder,
            fixture.0.join("b.heic"),
        ];
        let sorted = sort_paths(&paths);
        assert_eq!(
            sorted.images,
            vec![paths[0].clone(), paths[3].clone(), paths[5].clone()]
        );
        assert_eq!(sorted.pdfs, vec![paths[1].clone()]);
        assert_eq!(
            sorted.skipped,
            vec!["notes.exe".to_string(), "album".to_string()]
        );
        assert!(
            unsupported_message(&sorted.skipped)
                .starts_with("notes.exe, album can’t be opened yet")
        );
        let many: Vec<String> = (1..=5).map(|n| format!("{n}.exe")).collect();
        assert!(unsupported_message(&many).starts_with("1.exe, 2.exe, 3.exe and 2 more"));
        let other = sort_paths(&[fixture.0.join("song.mp3"), fixture.0.join("data.csv")]);
        assert_eq!(other.others.len(), 2);
        assert!(other.images.is_empty() && other.skipped.is_empty());
        let message = serde_json::to_value(ImageDropUpdate::Pdfs {
            count: 1,
            others: 0,
            skipped: sorted.skipped,
        })
        .unwrap();
        assert_eq!(message["state"], "pdfs");
        assert!(
            !message
                .to_string()
                .contains(&fixture.0.to_string_lossy().to_string())
        );
    }
    #[test]
    fn invalid_or_cancelled_drops_preserve_the_previous_selection_and_results() {
        let fixture = Fixture::new();
        let good = fixture.0.join("good.png");
        let bad = fixture.0.join("broken.png");
        image::RgbaImage::new(3, 4).save(&good).unwrap();
        std::fs::write(&bad, b"not an image").unwrap();
        let previous = file();
        let mut inner = Inner {
            files: vec![previous.clone()],
            ..Inner::default()
        };
        inner
            .outputs
            .insert("existing-result".into(), PathBuf::from("existing.png"));
        let cancel = Cancellation::default();
        for paths in [vec![], vec![bad], vec![fixture.0.clone()]] {
            let result = inspect_dropped_images(paths, &cancel).map(|opened| opened.files);
            assert!(result.is_err());
            assert!(matches!(
                finish_image_drop(&mut inner, result, &cancel, true),
                ImageDropUpdate::Failed { .. }
            ));
            assert_eq!(inner.files[0].id, previous.id);
            assert!(inner.outputs.contains_key("existing-result"));
        }
        cancel.cancel();
        assert!(inspect_dropped_images(vec![good], &cancel).is_err());
        assert!(matches!(
            finish_image_drop(&mut inner, Ok(vec![file()]), &cancel, true),
            ImageDropUpdate::Cancelled
        ));
        assert!(matches!(
            finish_image_drop(
                &mut inner,
                Ok(vec![file()]),
                &Cancellation::default(),
                false
            ),
            ImageDropUpdate::Cancelled
        ));
        assert_eq!(inner.files[0].id, previous.id);
        assert!(inner.outputs.contains_key("existing-result"));
    }
    #[test]
    fn native_command_line_keeps_unicode_and_rejects_unrepresentable_paths() {
        let values = ["filewirl-studio", "--open", "写真 image.png"].map(std::ffi::OsString::from);
        assert_eq!(unicode_arguments(values).unwrap()[2], "写真 image.png");
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            assert!(unicode_arguments([std::ffi::OsString::from_vec(vec![b'x', 0xff])]).is_err());
        }
    }
    #[cfg(windows)]
    #[test]
    fn native_command_line_rejects_unpaired_utf16() {
        use std::os::windows::ffi::OsStringExt;
        assert!(unicode_arguments([std::ffi::OsString::from_wide(&[0xd800])]).is_err());
    }
    #[test]
    fn handed_files_wait_until_a_workspace_is_listening() {
        let paths = vec![PathBuf::from("a.pdf")];
        let (listener, waiting) = (Mutex::new(None), Mutex::new(Some(paths.clone())));
        assert_eq!(take_waiting(true, &listener, &waiting), None);
        *listener.lock().unwrap() = Some(());
        assert_eq!(take_waiting(false, &listener, &waiting), None);
        assert_eq!(take_waiting(true, &listener, &waiting), Some(paths));
        assert_eq!(take_waiting(true, &listener, &waiting), None);
    }
    #[test]
    fn drop_bootstrap_is_live_and_does_not_run_before_selection_arrives() {
        use std::sync::mpsc;
        let (done, waiting) = mpsc::channel();
        std::thread::spawn(move || {
            let mut state = Workspace {
                smoke_receipt: Some(PathBuf::from("receipt.json")),
                ..Workspace::default()
            };
            *state.pending_open_paths.get_mut().unwrap() = Some(vec![PathBuf::from("image.png")]);
            let initial = bootstrap(&state);
            assert!(initial.drop_smoke && !initial.smoke && initial.files.is_empty());
            state.pending_open_paths.get_mut().unwrap().take();
            assert!(!bootstrap(&state).drop_smoke);
            state.smoke_receipt = None;
            *state.pending_open_paths.get_mut().unwrap() = Some(vec![PathBuf::from("image.png")]);
            let opened = bootstrap(&state);
            assert!(
                !opened.smoke && !opened.drop_smoke,
                "Opening normal images must never start processing automatically"
            );
            done.send(()).unwrap();
        });
        waiting
            .recv_timeout(Duration::from_secs(2))
            .expect("Bootstrap must not retain the drop mutex across fields");
    }
}
