//! Studio's PDF page tools. The renderer refers to documents by opaque ids;
//! paths stay native and every read or write runs in the engine worker.
use super::*;
use filewirl_core::{
    MAX_PDF_INPUTS, PdfDocumentInfo, PdfPageRun, PdfSplit, PdfToolOperation, PdfToolRequest,
    PdfWriteOptions,
};

#[derive(Clone, Serialize)]
pub(super) struct PdfDocument {
    id: String,
    name: String,
    info: PdfDocumentInfo,
    #[serde(skip)]
    path: PathBuf,
}
#[derive(Serialize)]
pub(super) struct PdfChoice {
    documents: Vec<PdfDocument>,
    /// Files that could not be opened, with a reason for each.
    rejected: Vec<PdfRejected>,
}
#[derive(Serialize)]
pub(super) struct PdfRejected {
    name: String,
    message: String,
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
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PdfSaveRequest {
    mode: PdfSaveMode,
    #[serde(default)]
    pages: Vec<PdfRun>,
    #[serde(default)]
    document: Option<String>,
    #[serde(default)]
    split: Option<PdfSplit>,
    #[serde(default)]
    options: PdfWriteOptions,
    #[serde(default)]
    output_directory_id: Option<String>,
}
#[derive(Serialize)]
pub(super) struct PdfToolSaved {
    id: String,
    name: String,
    pages: u32,
    files: u32,
    bytes: u64,
    directory: bool,
}

struct ChooserReset<'a>(&'a AtomicBool);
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

#[tauri::command]
pub(super) fn pdf_selection(state: State<'_, Workspace>) -> Vec<PdfDocument> {
    state.inner.lock().unwrap().pdfs.clone()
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
    let current = state.inner.lock().unwrap().pdfs.clone();
    let Some(paths) = paths else {
        return Ok(PdfChoice {
            documents: current,
            rejected: Vec::new(),
        });
    };
    let mut documents = if append { current } else { Vec::new() };
    let mut rejected = Vec::new();
    let mut pending = Vec::new();
    for path in paths {
        let Ok(path) = path.into_path().and_then(|p| Ok(p.canonicalize()?)) else {
            rejected.push(PdfRejected {
                name: "A file".into(),
                message: "Its location is unavailable.".into(),
            });
            continue;
        };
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
            return Err("An operation started while the chooser was open.".into());
        }
        inner.active = Some(job.clone());
    }
    let worker = job.clone();
    let inspected = tauri::async_runtime::spawn_blocking(move || {
        pending
            .into_iter()
            .map(|path| {
                let result = runner::inspect_pdf(&path, &worker);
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
    for (path, result) in inspected {
        match result {
            Ok(info) => documents.push(PdfDocument {
                id: Uuid::new_v4().to_string(),
                name: file_name(&path),
                info,
                path,
            }),
            Err(message) => rejected.push(PdfRejected {
                name: file_name(&path),
                message,
            }),
        }
    }
    inner.pdfs = documents.clone();
    Ok(PdfChoice {
        documents,
        rejected,
    })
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
    Ok(())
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
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut pages = Vec::new();
    let operation = match request.mode {
        PdfSaveMode::Organize => {
            for run in &request.pages {
                let path = &find(&run.document)?.path;
                let index = match inputs.iter().position(|p| p == path) {
                    Some(index) => index,
                    None => {
                        inputs.push(path.clone());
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
            inputs.push(find(id)?.path.clone());
            PdfToolOperation::PdfSplit
        }
    };
    if inputs.is_empty() {
        return Err("Keep at least one page.".into());
    }
    let directory = inner
        .output_directory(request.output_directory_id.as_deref())?
        .unwrap_or_else(|| inputs[0].parent().unwrap_or(&inputs[0]).to_path_buf());
    Ok((
        PdfToolRequest {
            protocol: 1,
            operation,
            inputs,
            pages,
            split: request.split,
            options: request.options,
            output_dir: Some(directory.clone()),
        },
        directory,
    ))
}

#[tauri::command]
pub(super) async fn save_pdf(
    state: State<'_, Workspace>,
    request: PdfSaveRequest,
    progress: Channel<PdfProgress>,
) -> Result<PdfToolSaved, String> {
    let job = Arc::new(ActiveJob::default());
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let (request, directory) = worker_request(&inner, request)?;
        if serde_json::to_vec(&request)
            .map_err(|e| e.to_string())?
            .len()
            > 65536
        {
            return Err(
                "This page order is too long to save at once. Save it in smaller parts.".into(),
            );
        }
        inner.active = Some(job.clone());
        (request, directory)
    };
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
    inner.outputs.insert(id.clone(), done.output);
    Ok(PdfToolSaved {
        id,
        name,
        pages: done.pages,
        files: done.files,
        bytes: done.bytes,
        directory: done.directory,
    })
}
