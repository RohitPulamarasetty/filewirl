//! Studio's PDF page tools. The renderer refers to documents by opaque ids;
//! paths and passwords stay native, and every read, drawing or write runs in
//! the engine worker.
use super::*;
use filewirl_core::{
    MAX_PDF_INPUTS, PdfDocumentInfo, PdfPagePicture, PdfPageRun, PdfSplit, PdfToolOperation,
    PdfToolRequest, PdfWriteOptions,
};
use std::sync::atomic::AtomicUsize;

pub(super) mod edit;

#[derive(Clone, Serialize)]
pub(super) struct PdfDocument {
    pub(super) id: String,
    name: String,
    info: PdfDocumentInfo,
    #[serde(skip)]
    pub(super) path: PathBuf,
    /// The password that opened a protected file; never sent to the renderer.
    #[serde(skip)]
    pub(super) password: Option<String>,
}
/// A protected file waiting for its password.
#[derive(Clone)]
pub(super) struct LockedPdf {
    id: String,
    path: PathBuf,
}
#[derive(Clone, Serialize)]
pub(super) struct PdfChoice {
    documents: Vec<PdfDocument>,
    /// Files that could not be opened, with a reason for each.
    rejected: Vec<PdfRejected>,
}
#[derive(Clone, Serialize)]
pub(super) struct PdfRejected {
    name: String,
    message: String,
    /// Set when the file opens with a password; pass it to `unlock_pdf`.
    locked: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PdfRun {
    document: String,
    first: u32,
    last: u32,
    #[serde(default)]
    rotate: u16,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum PdfSaveMode {
    Organize,
    Split,
    Images,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PdfSaveRequest {
    mode: PdfSaveMode,
    #[serde(default)]
    pages: Vec<PdfRun>,
    #[serde(default)]
    blanks: Vec<filewirl_core::PdfBlankPage>,
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    split: Option<PdfSplit>,
    #[serde(default)]
    options: PdfWriteOptions,
    #[serde(default)]
    output_directory_id: Option<String>,
    #[serde(default)]
    export: Option<filewirl_core::PdfImageExport>,
}
#[derive(Serialize)]
pub(super) struct PdfToolSaved {
    id: String,
    name: String,
    pages: u32,
    files: u32,
    bytes: u64,
    source_bytes: u64,
    images: u32,
    directory: bool,
    protected: bool,
    /// What a merge, split or extract renamed or could not carry over.
    notes: Vec<String>,
}
#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum PdfDropUpdate {
    Hover { count: usize },
    Leave,
    Loading,
    Accepted { choice: PdfChoice },
    Failed { message: String },
}

pub(super) struct ChooserReset<'a>(pub(super) &'a AtomicBool);
impl Drop for ChooserReset<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) fn is_pdf(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

#[tauri::command]
pub(super) fn pdf_selection(state: State<'_, Workspace>) -> Vec<PdfDocument> {
    state.inner.lock().unwrap().pdfs.clone()
}

/// Reads each new file's pages in the worker and adds it to the set. Protected
/// files are kept aside until their password is entered.
pub(super) async fn add_pdfs(
    state: &Workspace,
    paths: Vec<PathBuf>,
    append: bool,
) -> Result<PdfChoice, String> {
    let current = state.inner.lock().unwrap().pdfs.clone();
    let mut documents = if append { current } else { Vec::new() };
    let mut rejected = Vec::new();
    let mut pending = Vec::new();
    for path in paths {
        let Ok(path) = path.canonicalize() else {
            rejected.push(PdfRejected {
                name: file_name(&path),
                message: "Its location is unavailable.".into(),
                locked: None,
            });
            continue;
        };
        if !is_pdf(&path)
            && !filewirl_core::files::detect_format(&path).is_ok_and(|format| format == "pdf")
        {
            rejected.push(PdfRejected {
                name: file_name(&path),
                message: "Only PDF files open here.".into(),
                locked: None,
            });
            continue;
        }
        if documents.iter().any(|d| d.path == path) || pending.contains(&path) {
            continue;
        }
        pending.push(path);
    }
    if documents.len() + pending.len() > MAX_PDF_INPUTS {
        return Err(format!("Choose up to {MAX_PDF_INPUTS} PDFs at a time."));
    }
    let job = Arc::new(ActiveJob::default());
    {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() {
            return Err("Finish the current operation first.".into());
        }
        inner.active = Some(job.clone());
    }
    let worker = job.clone();
    let inspected = tauri::async_runtime::spawn_blocking(move || {
        pending
            .into_iter()
            .map(|path| {
                let result = runner::inspect_pdf(&path, None, &worker);
                (path, result)
            })
            .collect::<Vec<_>>()
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let inspected = inspected.map_err(|_| "The PDFs could not be read.")?;
    if job.cancelled() {
        return Err("Cancelled.".into());
    }
    if !append {
        inner.pdf_locked.clear();
    }
    for (path, result) in inspected {
        match result {
            Ok(info) => documents.push(PdfDocument {
                id: Uuid::new_v4().to_string(),
                name: file_name(&path),
                info,
                path,
                password: None,
            }),
            Err(error) => {
                let locked = (error.code.as_deref() == Some("password_required")).then(|| {
                    let id = Uuid::new_v4().to_string();
                    inner.pdf_locked.push(LockedPdf {
                        id: id.clone(),
                        path: path.clone(),
                    });
                    id
                });
                rejected.push(PdfRejected {
                    name: file_name(&path),
                    message: error.message,
                    locked,
                });
            }
        }
    }
    inner.pdfs = documents.clone();
    Ok(PdfChoice {
        documents,
        rejected,
    })
}

/// Opens the system chooser and reads each chosen PDF's pages. With `append`,
/// new documents join the current set; already chosen files are skipped.
#[tauri::command]
pub(super) async fn choose_pdfs(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    append: bool,
) -> Result<PdfChoice, String> {
    if state.choosing.swap(true, Ordering::AcqRel) {
        return Err("A chooser is already open.".into());
    }
    let _reset = ChooserReset(&state.choosing);
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let picker = app.clone();
    let paths = tauri::async_runtime::spawn_blocking(move || {
        studio_picker(&picker)
            .add_filter("PDF documents", &["pdf"])
            .blocking_pick_files()
    })
    .await
    .map_err(|_| "The chooser could not open.")?;
    let Some(paths) = paths else {
        return Ok(PdfChoice {
            documents: state.inner.lock().unwrap().pdfs.clone(),
            rejected: Vec::new(),
        });
    };
    let paths = paths
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    add_pdfs(&state, paths, append).await
}

/// Opens a protected file with the password the user typed. A wrong password
/// keeps the file waiting.
#[tauri::command]
pub(super) async fn unlock_pdf(
    state: State<'_, Workspace>,
    id: String,
    password: String,
) -> Result<Vec<PdfDocument>, String> {
    if password.is_empty() || password.len() > 1024 {
        return Err("Enter the PDF's password.".into());
    }
    let job = Arc::new(ActiveJob::default());
    let path = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() {
            return Err("Finish the current operation first.".into());
        }
        if inner.pdfs.len() >= MAX_PDF_INPUTS {
            return Err(format!("Choose up to {MAX_PDF_INPUTS} PDFs at a time."));
        }
        let path = inner
            .pdf_locked
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.path.clone())
            .ok_or("Choose the file again.")?;
        inner.active = Some(job.clone());
        path
    };
    let (worker, key, target) = (job.clone(), password.clone(), path.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::inspect_pdf(&target, Some(&key), &worker)
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let info = result
        .map_err(|_| "The PDF could not be read.".to_owned())?
        .map_err(String::from)?;
    inner.pdf_locked.retain(|l| l.id != id);
    if !inner.pdfs.iter().any(|d| d.path == path) {
        inner.pdfs.push(PdfDocument {
            id: Uuid::new_v4().to_string(),
            name: file_name(&path),
            info,
            path,
            password: Some(password),
        });
    }
    Ok(inner.pdfs.clone())
}

#[tauri::command]
pub(super) fn remove_pdf(
    state: State<'_, Workspace>,
    id: String,
) -> Result<Vec<PdfDocument>, String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("Finish the current operation first.".into());
    }
    inner.pdfs.retain(|d| d.id != id);
    Ok(inner.pdfs.clone())
}

#[tauri::command]
pub(super) fn clear_pdfs(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.pdfs.clear();
    inner.pdf_locked.clear();
    Ok(())
}

static DRAWING: AtomicUsize = AtomicUsize::new(0);
pub(super) struct DrawPermit;
impl DrawPermit {
    pub(super) fn acquire() -> Option<Self> {
        DRAWING
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < 2).then_some(n + 1)
            })
            .ok()
            .map(|_| Self)
    }
}
impl Drop for DrawPermit {
    fn drop(&mut self) {
        DRAWING.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Draws page pictures of one chosen PDF. Drawing runs beside other work
/// and may return fewer pages than asked; ask again for the rest.
#[tauri::command]
pub(super) async fn pdf_pages(
    state: State<'_, Workspace>,
    id: String,
    pages: Vec<u32>,
    max_edge: u32,
) -> Result<Vec<PdfPagePicture>, String> {
    if pages.is_empty() || pages.len() > 64 || !(32..=2048).contains(&max_edge) {
        return Err("Ask for 1 to 64 pages of 32 to 2048 pixels.".into());
    }
    let (path, password) = {
        let inner = state.inner.lock().unwrap();
        let doc = inner
            .pdfs
            .iter()
            .find(|d| d.id == id)
            .ok_or("This PDF is no longer open.")?;
        (doc.path.clone(), doc.password.clone())
    };
    let permit = DrawPermit::acquire().ok_or("Pages are still drawing.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let job = ActiveJob::default();
        runner::render_pdf(&path, password.as_deref(), pages, max_edge, &job).map(|r| r.pages)
    })
    .await
    .map_err(|_| "The pages could not be drawn.".to_owned())?
}

/// Resolves document ids to the worker request; inputs are listed in the
/// order their pages first appear.
fn worker_request(
    inner: &Inner,
    request: PdfSaveRequest,
) -> Result<(PdfToolRequest, PathBuf), String> {
    let find = |id: &str| {
        inner
            .pdfs
            .iter()
            .find(|d| d.id == id)
            .ok_or("This PDF selection expired. Choose the file again.")
    };
    let mut inputs: Vec<&PdfDocument> = Vec::new();
    let mut pages = Vec::new();
    let operation = match request.mode {
        PdfSaveMode::Organize => {
            for run in &request.pages {
                let doc = find(&run.document)?;
                let index = match inputs.iter().position(|d| d.path == doc.path) {
                    Some(index) => index,
                    None => {
                        inputs.push(doc);
                        inputs.len() - 1
                    }
                };
                pages.push(PdfPageRun(index as u16, run.first, run.last, run.rotate));
            }
            PdfToolOperation::PdfOrganize
        }
        PdfSaveMode::Split => {
            let id = request
                .document
                .as_deref()
                .ok_or("Choose the PDF to split.")?;
            inputs.push(find(id)?);
            PdfToolOperation::PdfSplit
        }
        PdfSaveMode::Images => {
            let id = request
                .document
                .as_deref()
                .ok_or("Choose the PDF to save as images.")?;
            inputs.push(find(id)?);
            PdfToolOperation::PdfToImages
        }
    };
    let first = inputs.first().ok_or("Keep at least one page.")?;
    let directory = inner
        .output_directory(request.output_directory_id.as_deref())?
        .unwrap_or_else(|| first.path.parent().unwrap_or(&first.path).to_path_buf());
    let mut worker =
        PdfToolRequest::new(operation, inputs.iter().map(|d| d.path.clone()).collect());
    worker.passwords = inputs
        .iter()
        .map(|d| d.password.clone().unwrap_or_default())
        .collect();
    if worker.passwords.iter().all(String::is_empty) {
        worker.passwords.clear();
    }
    worker.pages = pages;
    worker.blanks = request.blanks;
    worker.split = request.split;
    worker.export = request.export;
    worker.options = request.options;
    worker.output_dir = Some(directory.clone());
    Ok((worker, directory))
}

#[tauri::command]
pub(super) async fn save_pdf<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Workspace>,
    request: PdfSaveRequest,
    progress: Channel<PdfProgress>,
) -> Result<PdfToolSaved, String> {
    let job = Arc::new(ActiveJob::saving());
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let (request, directory) = worker_request(&inner, request)?;
        if serde_json::to_vec(&request)
            .map_err(|e| e.to_string())?
            .len()
            > filewirl_core::MAX_WORKER_REQUEST
        {
            return Err(
                "This page order is too long to save at once. Save it in smaller parts.".into(),
            );
        }
        inner.active = Some(job.clone());
        (request, directory)
    };
    let protected = request.options.protect.is_some();
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::edit_pdfs(&request, &worker, |stage, completed, total| {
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
    let done = result.map_err(|_| "The PDF task ended unexpectedly.".to_owned())??;
    if done.output.parent() != Some(directory.as_path())
        || (done.directory && !done.output.is_dir())
        || (!done.directory && !done.output.is_file())
    {
        return Err("The PDF output location could not be verified.".into());
    }
    let id = Uuid::new_v4().to_string();
    let name = file_name(&done.output);
    inner.remember_output(id.clone(), done.output);
    Ok(PdfToolSaved {
        id,
        name,
        pages: done.pages,
        files: done.files,
        bytes: done.bytes,
        source_bytes: done.source_bytes,
        images: done.images_recompressed,
        directory: done.directory,
        protected,
        notes: done.notes,
    })
}

#[tauri::command]
pub(super) fn subscribe_pdf_drop(state: State<'_, Workspace>, updates: Channel<PdfDropUpdate>) {
    state.pdf_drop_enabled.store(false, Ordering::Release);
    *state.pdf_drop_updates.lock().unwrap() = Some(updates);
}
#[tauri::command]
pub(super) fn enable_pdf_drop(
    window: tauri::Window,
    state: State<'_, Workspace>,
    enabled: bool,
    landing: Option<bool>,
) {
    // Files already sorted and waiting for this page are not sorted again.
    state.pdf_drop_landing.store(false, Ordering::Release);
    state.pdf_drop_enabled.store(enabled, Ordering::Release);
    // PDFs dropped on Home arrive here once the PDF workspace is ready for them.
    let pending = take_waiting(enabled, &state.pdf_drop_updates, &state.pending_pdf_paths);
    if let Some(paths) = pending {
        pdf_drop(
            &window,
            &tauri::DragDropEvent::Drop {
                paths,
                position: tauri::PhysicalPosition::new(0., 0.),
            },
        );
    }
    state
        .pdf_drop_landing
        .store(landing.unwrap_or(false), Ordering::Release);
}

/// Handles files dropped onto the window while the PDF workspace is open.
/// Returns false when the PDF workspace isn't accepting drops.
pub(super) fn pdf_drop(window: &tauri::Window, event: &tauri::DragDropEvent) -> bool {
    let state = window.state::<Workspace>();
    if !state.pdf_drop_enabled.load(Ordering::Acquire) {
        return false;
    }
    let Some(updates) = state.pdf_drop_updates.lock().unwrap().clone() else {
        return false;
    };
    match event {
        tauri::DragDropEvent::Enter { paths, .. } => {
            let count = paths.iter().filter(|p| is_pdf(p)).count();
            if !state.choosing.load(Ordering::Acquire)
                && state.inner.lock().unwrap().active.is_none()
            {
                let _ = updates.send(PdfDropUpdate::Hover { count });
            }
        }
        tauri::DragDropEvent::Leave => {
            let _ = updates.send(PdfDropUpdate::Leave);
        }
        tauri::DragDropEvent::Drop { paths, .. } => {
            if state.inner.lock().unwrap().active.is_some()
                || state.choosing.swap(true, Ordering::AcqRel)
            {
                return true;
            }
            if state.pdf_drop_landing.load(Ordering::Acquire)
                && !super::all_belong(paths, &["pdf".to_owned()])
            {
                state.choosing.store(false, Ordering::Release);
                let _ = updates.send(PdfDropUpdate::Leave);
                super::open_catalog(window.app_handle(), paths.clone());
                return true;
            }
            if updates.send(PdfDropUpdate::Loading).is_err() {
                state.choosing.store(false, Ordering::Release);
                return true;
            }
            let paths = paths.clone();
            let window = window.clone();
            tauri::async_runtime::spawn(async move {
                let state = window.state::<Workspace>();
                let _reset = ChooserReset(&state.choosing);
                let update = match add_pdfs(&state, paths, true).await {
                    Ok(choice) => PdfDropUpdate::Accepted { choice },
                    Err(message) => PdfDropUpdate::Failed { message },
                };
                let _ = updates.send(update);
            });
        }
        _ => {}
    }
    true
}
