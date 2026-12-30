//! Studio's file tools: documents, spreadsheets, presentations, data,
//! archives, audio and video. As with PDFs, the renderer refers to files by
//! opaque ids; paths stay native, and every read and write runs in the engine
//! worker.
use super::folders::MAX_FILES;
use super::pdf::ChooserReset;
use super::*;
use filewirl_core::files::{FileReport, FileToolOptions, FileToolRequest, OPEN_EXTENSIONS};

#[derive(Clone, Serialize)]
pub(super) struct OpenFile {
    pub(super) id: String,
    name: String,
    report: FileReport,
    #[serde(skip)]
    pub(super) path: PathBuf,
    /// The chosen folder this file came with, so an archive keeps its layout.
    #[serde(skip)]
    root: Option<PathBuf>,
}
#[derive(Clone, Serialize)]
pub(super) struct FileRejected {
    name: String,
    message: String,
}
#[derive(Clone, Serialize)]
pub(super) struct FileChoice {
    files: Vec<OpenFile>,
    rejected: Vec<FileRejected>,
}
#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(super) enum FileDropUpdate {
    Hover { count: usize },
    Leave,
    Loading,
    Accepted { choice: FileChoice },
    Failed { message: String },
}
#[derive(Serialize)]
pub(super) struct SavedOutput {
    id: String,
    name: String,
    bytes: u64,
    directory: bool,
}
#[derive(Serialize)]
pub(super) struct FileToolSaved {
    outputs: Vec<SavedOutput>,
    source_bytes: u64,
    notices: Vec<String>,
    preview: Vec<(String, String)>,
    groups: Vec<filewirl_core::files::FileGroup>,
    /// Files of a batch that could not be processed; the others were.
    failures: Vec<filewirl_core::files::FileFailure>,
    /// Stopped part way: the results listed were finished before that.
    stopped: bool,
}

/// A file the Files workspace opens, judged by its extension. Images and
/// PDFs have their own workspaces.
pub(super) fn is_other_file(path: &std::path::Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".tar.gz") {
        return true;
    }
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| OPEN_EXTENSIONS.contains(&e.as_str()))
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[tauri::command]
pub(super) fn file_selection(state: State<'_, Workspace>) -> Vec<OpenFile> {
    state.inner.lock().unwrap().documents.clone()
}

/// Inspects each new file in the worker and adds it to the set.
pub(super) async fn add_files(
    state: &Workspace,
    paths: Vec<PathBuf>,
    append: bool,
) -> Result<FileChoice, String> {
    let current = state.inner.lock().unwrap().documents.clone();
    let mut files = if append { current } else { Vec::new() };
    let mut rejected = Vec::new();
    let mut pending = Vec::new();
    let mut listed: HashSet<PathBuf> = files.iter().map(|d| d.path.clone()).collect();
    // Files that arrived in a folder before this workspace opened.
    let mut roots = std::mem::take(&mut *state.folder_roots.lock().unwrap());
    for path in paths {
        let Ok(path) = path.canonicalize() else {
            rejected.push(FileRejected {
                name: file_name(&path),
                message: "Its location is unavailable.".into(),
            });
            continue;
        };
        if path.is_dir() {
            let opened = folders::open(vec![path.clone()], |_| true).unwrap_or_default();
            rejected.extend(opened.problems.into_iter().map(|message| FileRejected {
                name: file_name(&path),
                message,
            }));
            for file in opened.files {
                if listed.insert(file.clone()) {
                    roots.insert(file.clone(), path.clone());
                    pending.push(file);
                }
            }
            continue;
        }
        if !path.is_file() {
            rejected.push(FileRejected {
                name: file_name(&path),
                message: "Only regular files and folders can be opened.".into(),
            });
            continue;
        }
        if !listed.insert(path.clone()) {
            continue;
        }
        pending.push(path);
    }
    if files.len() + pending.len() > MAX_FILES {
        return Err(format!("Choose up to {MAX_FILES} files at a time."));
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
                let result = runner::inspect_file(&path, &worker);
                (path, result)
            })
            .collect::<Vec<_>>()
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let inspected = inspected.map_err(|_| "The files could not be read.")?;
    if job.cancelled() {
        return Err("Cancelled.".into());
    }
    for (path, result) in inspected {
        match result {
            Ok(report) => files.push(OpenFile {
                id: Uuid::new_v4().to_string(),
                name: file_name(&path),
                report,
                root: roots.remove(&path),
                path,
            }),
            Err(message) => rejected.push(FileRejected {
                name: file_name(&path),
                message,
            }),
        }
    }
    inner.documents = files.clone();
    Ok(FileChoice { files, rejected })
}

/// Opens the folder chooser; every visible file inside is added.
#[tauri::command]
pub(super) async fn choose_document_folder(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    append: bool,
) -> Result<FileChoice, String> {
    if state.choosing.swap(true, Ordering::AcqRel) {
        return Err("A chooser is already open.".into());
    }
    let _reset = ChooserReset(&state.choosing);
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let picker = app.clone();
    let folder =
        tauri::async_runtime::spawn_blocking(move || studio_picker(&picker).blocking_pick_folder())
            .await
            .map_err(|_| "The chooser could not open.")?;
    let Some(folder) = folder.and_then(|f| f.into_path().ok()) else {
        return Ok(FileChoice {
            files: state.inner.lock().unwrap().documents.clone(),
            rejected: Vec::new(),
        });
    };
    add_files(&state, vec![folder], append).await
}

/// Extensions a file tool can read beyond `OPEN_EXTENSIONS`. Images, PDFs and
/// these archives have their own handling when dropped, but a tool that reads
/// them must still be able to choose them.
const TOOL_EXTENSIONS: &[&str] = &[
    "pdf", "gif", "png", "jpg", "jpeg", "webp", "heic", "heif", "avif", "tif", "tiff", "bmp", "7z",
    "rar", "bz2", "xz", "sha256", "sha512", "sha1", "md5",
];

/// The chooser filter for what the page asks for; empty means any file. Only
/// extensions Filewirl knows are offered, whatever the renderer asks.
fn chooser_filter(extensions: Option<&[String]>) -> Vec<&'static str> {
    match extensions {
        Some(list) if list.iter().any(|e| e == "*") => Vec::new(),
        Some(list) => OPEN_EXTENSIONS
            .iter()
            .chain(TOOL_EXTENSIONS)
            .copied()
            .filter(|e| list.iter().any(|l| l.eq_ignore_ascii_case(e)))
            .collect(),
        None => OPEN_EXTENSIONS.to_vec(),
    }
}

/// Opens the system chooser for the file tools. `kinds` narrows the filter to
/// one family's extensions, such as the audio formats.
#[tauri::command]
pub(super) async fn choose_documents(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    append: bool,
    extensions: Option<Vec<String>>,
) -> Result<FileChoice, String> {
    if state.choosing.swap(true, Ordering::AcqRel) {
        return Err("A chooser is already open.".into());
    }
    let _reset = ChooserReset(&state.choosing);
    if state.inner.lock().unwrap().active.is_some() {
        return Err("Finish or cancel the current operation first.".into());
    }
    let filter = chooser_filter(extensions.as_deref());
    let picker = app.clone();
    let paths = tauri::async_runtime::spawn_blocking(move || {
        let dialog = studio_picker(&picker);
        if filter.is_empty() {
            dialog.blocking_pick_files()
        } else {
            dialog
                .add_filter("Supported files", &filter)
                .blocking_pick_files()
        }
    })
    .await
    .map_err(|_| "The chooser could not open.")?;
    let Some(paths) = paths else {
        return Ok(FileChoice {
            files: state.inner.lock().unwrap().documents.clone(),
            rejected: Vec::new(),
        });
    };
    let paths = paths
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .collect();
    add_files(&state, paths, append).await
}

#[tauri::command]
pub(super) fn remove_document(
    state: State<'_, Workspace>,
    id: String,
) -> Result<Vec<OpenFile>, String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("Finish the current operation first.".into());
    }
    inner.documents.retain(|d| d.id != id);
    Ok(inner.documents.clone())
}

#[tauri::command]
pub(super) fn clear_documents(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.documents.clear();
    state.laid_out.forget();
    Ok(())
}

/// The first rows of one open table, read with the settings on screen, so the
/// person sees what a conversion will see before saving anything.
#[tauri::command]
pub(super) async fn preview_table(
    state: State<'_, Workspace>,
    id: String,
    options: FileToolOptions,
    view: Option<filewirl_core::files::TableView>,
) -> Result<filewirl_core::files::TablePreview, String> {
    let view = view.unwrap_or(filewirl_core::files::TableView {
        max_rows: 200,
        max_columns: 100,
        ..Default::default()
    });
    let path = chosen_or_result(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        runner::table_preview(&path, &options, &view, &ActiveJob::default())
    })
    .await
    .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}

/// Enough to recognise a file without loading it.
const TEXT_PREVIEW_BYTES: usize = 64 * 1024;

#[derive(Serialize)]
pub(super) struct TextPreview {
    text: String,
    /// Only the start of the file is shown.
    truncated: bool,
    /// Whether structured data reads correctly, checked over the whole file.
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<DataCheck>,
}

#[derive(Serialize)]
pub(super) struct DataCheck {
    valid: bool,
    problem: Option<filewirl_core::files::DataProblem>,
}

/// The largest file checked while a person waits for its preview.
const CHECKED_BYTES: u64 = 16 * 1024 * 1024;

fn check_data(path: &std::path::Path) -> Option<DataCheck> {
    if std::fs::metadata(path).ok()?.len() > CHECKED_BYTES {
        return None;
    }
    let problem = filewirl_core::files::data_problem(path).ok()?;
    Some(DataCheck {
        valid: problem.is_none(),
        problem,
    })
}

/// Formats whose bytes aren't readable as they stand: their words are extracted.
const DOCUMENT_PREVIEWS: &[&str] = &["docx", "docm", "odt", "rtf", "epub", "pptx", "pptm", "odp"];

fn read_preview(path: &std::path::Path) -> Result<TextPreview, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !extension.is_some_and(|e| DOCUMENT_PREVIEWS.contains(&e.as_str())) {
        return read_text_head(path).map(|head| TextPreview {
            check: check_data(path),
            ..head
        });
    }
    let (text, truncated) = filewirl_core::files::document_preview(path, TEXT_PREVIEW_BYTES)
        .map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        return Err("There are no words to show in this file.".into());
    }
    Ok(TextPreview {
        text,
        truncated,
        check: None,
    })
}

fn read_text_head(path: &std::path::Path) -> Result<TextPreview, String> {
    use std::io::Read;
    let unreadable = |_| "This file can't be read any more.".to_owned();
    // Checked before opening: opening a pipe would wait forever.
    if !std::fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err("Only files can be previewed.".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(unreadable)?
        .take(TEXT_PREVIEW_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    let truncated = bytes.len() > TEXT_PREVIEW_BYTES;
    bytes.truncate(TEXT_PREVIEW_BYTES);
    let not_text = || "This file isn't UTF-8 text, so there is nothing to show.".to_owned();
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // The cut can land inside a character.
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).map_err(|_| not_text())?
        }
        Err(_) => return Err(not_text()),
    };
    if text.contains('\0') {
        return Err(not_text());
    }
    Ok(TextPreview {
        text: text.trim_start_matches('\u{feff}').to_owned(),
        truncated,
        check: None,
    })
}

/// Word and PowerPoint packages the window lays out itself.
const LAYOUT_PREVIEWS: &[&str] = &["docx", "docm", "pptx", "pptm"];
/// Beyond this, laying a package out would stall the window.
const LAYOUT_PREVIEW_BYTES: u64 = 40 * 1024 * 1024;
fn extension_of(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// A chosen file or a result of this session; the page never names a path.
fn chosen_or_result(state: &Workspace, id: &str) -> Result<PathBuf, String> {
    let inner = state.inner.lock().unwrap();
    inner
        .documents
        .iter()
        .find(|d| d.id == id)
        .map(|d| d.path.clone())
        .or_else(|| inner.outputs.get(id).cloned())
        .ok_or_else(|| "This file selection expired. Choose the files again.".into())
}

fn read_package(path: &std::path::Path) -> Result<Vec<u8>, String> {
    if !LAYOUT_PREVIEWS.contains(&extension_of(path).as_str()) {
        return Err("This kind of file has no layout preview.".into());
    }
    let unreadable = |_| "This file can't be read any more.".to_owned();
    let meta = std::fs::metadata(path).map_err(unreadable)?;
    if !meta.is_file() || meta.len() > LAYOUT_PREVIEW_BYTES {
        return Err("This file is too large to preview. It is still processed in full.".into());
    }
    std::fs::read(path).map_err(unreadable)
}

/// The bytes of one Word or PowerPoint file, to lay out in the window.
#[tauri::command]
pub(super) async fn preview_bytes(
    state: State<'_, Workspace>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    let path = chosen_or_result(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || read_package(&path))
        .await
        .map_err(|_| "The preview ended unexpectedly.".to_owned())?
        .map(tauri::ipc::Response::new)
}

/// The documents laid out as a PDF for their preview, newest last. Each lives in
/// a private temporary folder that goes when the entry does.
#[derive(Default)]
pub(super) struct LaidOut(Mutex<Vec<LaidOutPdf>>);
struct LaidOutPdf {
    source: PathBuf,
    stamp: Option<(u64, std::time::SystemTime)>,
    pdf: PathBuf,
    /// Shared with a drawing in progress, so the file outlives its entry.
    folder: Arc<tempfile::TempDir>,
}
impl LaidOut {
    #[cfg(test)]
    pub(super) fn keep(&self, folder: tempfile::TempDir) {
        self.0.lock().unwrap().push(LaidOutPdf {
            source: PathBuf::new(),
            stamp: None,
            pdf: PathBuf::new(),
            folder: Arc::new(folder),
        });
    }
    pub(super) fn forget(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
/// Layouts kept, so going back to a document doesn't convert it again.
const LAID_OUT: usize = 3;

/// The PDF whose pages stand for this file: the file itself, or its layout.
/// The second value keeps a layout's folder while its pages are read.
fn pages_pdf(
    laid_out: &LaidOut,
    path: &std::path::Path,
    job: &ActiveJob,
) -> Result<(PathBuf, Option<Arc<tempfile::TempDir>>), String> {
    let tool = match extension_of(path).as_str() {
        "pdf" => return Ok((path.to_owned(), None)),
        "odp" => "slides-convert",
        "epub" => "ebook-convert",
        "odt" | "rtf" | "md" | "markdown" | "txt" | "text" | "html" | "htm" => "document-convert",
        _ => return Err("This kind of file has no page preview.".into()),
    };
    let stamp = std::fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.len(), m.modified().ok()?)));
    // Held while converting: a second request for the same file waits for it.
    let mut kept = laid_out.0.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|k| k.source != path || (k.stamp == stamp && stamp.is_some()));
    if let Some(at) = kept.iter().position(|k| k.source == path) {
        let entry = kept.remove(at);
        let found = (entry.pdf.clone(), Some(entry.folder.clone()));
        kept.push(entry);
        return Ok(found);
    }
    let folder = tempfile::Builder::new()
        .prefix(&filewirl_core::scratch::temporary_prefix("document-pages"))
        .tempdir()
        .map_err(|_| "The preview could not start.".to_owned())?;
    let request = FileToolRequest {
        protocol: 1,
        operation: "file_tool".into(),
        tool: tool.into(),
        inputs: vec![path.to_owned()],
        output_dir: Some(folder.path().to_owned()),
        options: serde_json::from_value(serde_json::json!({ "to": "pdf" }))
            .map_err(|e| e.to_string())?,
        roots: Vec::new(),
    };
    let pdf = runner::run_file_tool(&request, job, |_, _, _| {})?
        .outputs
        .pop()
        .ok_or("There is nothing to preview in this file.")?
        .path;
    let folder = Arc::new(folder);
    if kept.len() >= LAID_OUT {
        kept.remove(0);
    }
    kept.push(LaidOutPdf {
        source: path.to_owned(),
        stamp,
        pdf: pdf.clone(),
        folder: folder.clone(),
    });
    Ok((pdf, Some(folder)))
}

/// The file behind an id with pages to show, and the password it opened with.
fn paged_file(state: &Workspace, id: &str) -> Result<(PathBuf, Option<String>), String> {
    let open = {
        let inner = state.inner.lock().unwrap();
        inner
            .pdfs
            .iter()
            .find(|d| d.id == id)
            .map(|d| (d.path.clone(), d.password.clone()))
    };
    open.map_or_else(|| chosen_or_result(state, id).map(|path| (path, None)), Ok)
}

/// Width and height in points of every page as it is shown.
#[tauri::command]
pub(super) async fn document_layout(
    app: tauri::AppHandle,
    id: String,
    password: Option<String>,
) -> Result<Vec<(f32, f32)>, String> {
    let (path, opened) = paged_file(&app.state::<Workspace>(), &id)?;
    let permit = super::pdf::DrawPermit::acquire().ok_or("Pages are still drawing.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let job = ActiveJob::default();
        let (pdf, _folder) = pages_pdf(&app.state::<Workspace>().laid_out, &path, &job)?;
        let password = password.filter(|p| !p.is_empty()).or(opened);
        let info = runner::inspect_pdf(&pdf, password.as_deref(), &job).map_err(|_| {
            "This file can't be previewed. A protected PDF needs its password.".to_owned()
        })?;
        Ok(info
            .sizes
            .into_iter()
            .map(|(w, h, turn)| if turn % 180 == 0 { (w, h) } else { (h, w) })
            .collect())
    })
    .await
    .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}

/// Pictures of the pages asked for, in that order. It may return fewer than
/// asked; ask again for the rest.
#[tauri::command]
pub(super) async fn document_pages(
    app: tauri::AppHandle,
    id: String,
    pages: Vec<u32>,
    max_edge: u32,
    password: Option<String>,
) -> Result<Vec<filewirl_core::PdfPagePicture>, String> {
    if pages.is_empty() || pages.len() > 16 || !(32..=2048).contains(&max_edge) {
        return Err("Ask for 1 to 16 pages of 32 to 2048 pixels.".into());
    }
    let (path, opened) = paged_file(&app.state::<Workspace>(), &id)?;
    let permit = super::pdf::DrawPermit::acquire().ok_or("Pages are still drawing.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let job = ActiveJob::default();
        let (pdf, _folder) = pages_pdf(&app.state::<Workspace>().laid_out, &path, &job)?;
        let password = password.filter(|p| !p.is_empty()).or(opened);
        runner::render_pdf(&pdf, password.as_deref(), pages, max_edge, &job).map(|r| r.pages)
    })
    .await
    .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}

/// The start of a chosen text file or of a result, to check before and after.
#[tauri::command]
pub(super) async fn preview_text(
    state: State<'_, Workspace>,
    id: String,
) -> Result<TextPreview, String> {
    let path = {
        let inner = state.inner.lock().unwrap();
        inner
            .documents
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.path.clone())
            .or_else(|| inner.outputs.get(&id).cloned())
            .ok_or("This file selection expired. Choose the files again.")?
    };
    tauri::async_runtime::spawn_blocking(move || read_preview(&path))
        .await
        .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}

/// Shows a file the person chose in its folder. The page never names a path.
#[tauri::command]
pub(super) fn reveal_chosen(state: State<'_, Workspace>, id: String) -> Result<(), String> {
    crate::platform::reveal(&chosen_or_result(&state, &id)?)
}

/// The path behind an id the page may preview: a chosen file or a result of
/// this session. The page never names a path.
pub(super) fn previewable(state: &Workspace, id: &str) -> Option<PathBuf> {
    let inner = state.inner.lock().unwrap();
    inner
        .documents
        .iter()
        .find(|d| d.id == id)
        .map(|d| &d.path)
        .or_else(|| inner.outputs.get(id))
        .filter(|path| media_type(path).is_some())
        .cloned()
}

/// Facts, a still picture and a waveform, made by the engine for files the
/// window can't play and for the trim bar.
#[tauri::command]
pub(super) async fn media_preview(
    state: State<'_, Workspace>,
    id: String,
    at: Option<f64>,
    waveform: bool,
) -> Result<filewirl_core::files::MediaPreview, String> {
    let path = previewable(&state, &id).ok_or("This preview expired.")?;
    tauri::async_runtime::spawn_blocking(move || {
        runner::media_preview(&path, at, waveform, &ActiveJob::default())
    })
    .await
    .map_err(|_| "The preview ended unexpectedly.".to_owned())?
}

/// Content types the preview scheme serves; every other file is refused.
fn media_type(path: &std::path::Path) -> Option<&'static str> {
    Some(
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "mp4" => "video/mp4",
            "m4v" => "video/x-m4v",
            "mov" => "video/quicktime",
            "3gp" => "video/3gpp",
            "mkv" => "video/x-matroska",
            "webm" => "video/webm",
            "avi" => "video/x-msvideo",
            "mp3" => "audio/mpeg",
            "m4a" => "audio/mp4",
            "aac" => "audio/aac",
            "wav" => "audio/wav",
            "flac" => "audio/flac",
            "ogg" | "opus" => "audio/ogg",
            "aiff" | "aif" => "audio/aiff",
            "caf" => "audio/x-caf",
            "gif" => "image/gif",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            _ => return None,
        },
    )
}

/// The most bytes one ranged reply carries, so long videos stream in pieces.
const RANGE_BYTES: u64 = 4 * 1024 * 1024;
/// The most a request without a range may load, such as an animated GIF.
const WHOLE_BYTES: u64 = 64 * 1024 * 1024;

/// The first and last byte of a `Range: bytes=…` header within `length`.
fn byte_range(header: &str, length: u64) -> Option<(u64, u64)> {
    let (first, last) = header.strip_prefix("bytes=")?.split_once('-')?;
    let last_byte = length.checked_sub(1)?;
    let (start, end) = if first.is_empty() {
        let suffix: u64 = last.parse().ok().filter(|n| *n > 0)?;
        (length.saturating_sub(suffix), last_byte)
    } else {
        let start: u64 = first.parse().ok()?;
        let end = if last.is_empty() {
            last_byte
        } else {
            last.parse::<u64>().ok()?.min(last_byte)
        };
        (start, end)
    };
    (start <= end && start <= last_byte).then(|| (start, end.min(start + RANGE_BYTES - 1)))
}

/// One reply of the `filewirl-media:` scheme for an already authorised file.
pub(super) fn serve_media(
    path: &std::path::Path,
    range: Option<&str>,
) -> tauri::http::Response<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let status = |code: u16| {
        let mut response = tauri::http::Response::new(Vec::new());
        *response.status_mut() = tauri::http::StatusCode::from_u16(code).unwrap_or_default();
        response
    };
    let Some(kind) = media_type(path) else {
        return status(404);
    };
    let Ok(mut file) = std::fs::File::open(path) else {
        return status(404);
    };
    let Ok(length) = file.metadata().map(|m| m.len()) else {
        return status(404);
    };
    let part = match range {
        Some(header) => match byte_range(header, length) {
            Some(part) => Some(part),
            None => return status(416),
        },
        None if length > WHOLE_BYTES => return status(413),
        None => None,
    };
    let (start, size) = part.map_or((0, length), |(a, b)| (a, b - a + 1));
    let mut body = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err()
        || file.take(size).read_to_end(&mut body).is_err()
        || body.len() as u64 != size
    {
        return status(500);
    }
    let mut response = tauri::http::Response::builder()
        .status(if part.is_some() { 206 } else { 200 })
        .header("Content-Type", kind)
        .header("Content-Length", size)
        .header("Accept-Ranges", "bytes")
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store");
    if let Some((a, b)) = part {
        response = response.header("Content-Range", format!("bytes {a}-{b}/{length}"));
    }
    response.body(body).unwrap_or_else(|_| status(500))
}

/// The largest recording a window may hold in memory to play it.
const HELD_BYTES: u64 = 256 * 1024 * 1024;

/// The next piece of a recording from byte `from`; empty at its end.
fn media_piece(path: &std::path::Path, from: u64) -> Result<Vec<u8>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let unreadable = |_| "This file can't be read any more.".to_owned();
    let mut file = std::fs::File::open(path).map_err(unreadable)?;
    let meta = file.metadata().map_err(unreadable)?;
    if !meta.is_file() || meta.len() > HELD_BYTES {
        return Err(
            "This recording is too large to play here. It is still processed in full.".into(),
        );
    }
    let mut piece = Vec::new();
    file.seek(SeekFrom::Start(from)).map_err(unreadable)?;
    file.take(RANGE_BYTES)
        .read_to_end(&mut piece)
        .map_err(unreadable)?;
    Ok(piece)
}

/// One piece of a previewed recording, for WebKitGTK: it passes a player's
/// address on to GStreamer, which knows nothing of an app's own scheme.
#[tauri::command]
pub(super) async fn media_bytes(
    state: State<'_, Workspace>,
    id: String,
    from: u64,
) -> Result<tauri::ipc::Response, String> {
    let path = previewable(&state, &id).ok_or("This preview expired.")?;
    tauri::async_runtime::spawn_blocking(move || media_piece(&path, from))
        .await
        .map_err(|_| "The preview ended unexpectedly.".to_owned())?
        .map(tauri::ipc::Response::new)
}

/// Runs one file tool on the chosen files, in the order given.
#[tauri::command]
pub(super) async fn run_file_tool<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Workspace>,
    tool: String,
    ids: Vec<String>,
    options: FileToolOptions,
    output_directory_id: Option<String>,
    progress: Channel<PdfProgress>,
) -> Result<FileToolSaved, String> {
    if filewirl_core::files::file_tool_formats(&tool).is_none() {
        return Err("This tool isn't available.".into());
    }
    // A preview writes nothing, so it is never announced and never in the way:
    // pressing the main button while one is still reading must simply work.
    let preview = options.preview == Some(true);
    let job = Arc::new(if preview {
        ActiveJob::default()
    } else {
        ActiveJob::saving()
    });
    let (request, directory) = {
        let mut inner = state.inner.lock().unwrap();
        if !preview && (inner.active.is_some() || state.choosing.load(Ordering::Acquire)) {
            return Err("Finish or cancel the current operation first.".into());
        }
        // A QR code or barcode from typed text has no input, only a chosen folder.
        let typed =
            matches!(tool.as_str(), "qr-create" | "barcode-create") && options.text.is_some();
        if ids.is_empty() && !typed {
            return Err("Choose at least one file.".into());
        }
        let mut inputs = Vec::with_capacity(ids.len());
        let mut roots: Vec<PathBuf> = Vec::new();
        for id in &ids {
            let file = inner
                .documents
                .iter()
                .find(|d| &d.id == id)
                .ok_or("This file selection expired. Choose the files again.")?;
            inputs.push(file.path.clone());
            if tool == "archive-create"
                && let Some(root) = &file.root
                && !roots.contains(root)
            {
                roots.push(root.clone());
            }
        }
        let chosen = inner.output_directory(output_directory_id.as_deref())?;
        let directory = match (&chosen, inputs.first()) {
            (Some(dir), _) => dir.clone(),
            (None, Some(first)) => roots
                .first()
                .filter(|root| first.starts_with(root))
                .unwrap_or(first)
                .parent()
                .unwrap()
                .into(),
            (None, None) => return Err("Choose a folder for the QR code.".into()),
        };
        let request = FileToolRequest {
            protocol: 1,
            operation: "file_tool".into(),
            tool,
            inputs,
            output_dir: chosen,
            options,
            roots,
        };
        if serde_json::to_vec(&request)
            .map_err(|e| e.to_string())?
            .len()
            > filewirl_core::MAX_WORKER_REQUEST
        {
            return Err("These file paths exceed the worker request budget of 4 MiB. Choose fewer files or shorter paths.".into());
        }
        if preview {
            // Only the latest look matters.
            if let Some(earlier) = inner.looking.replace(job.clone()) {
                earlier.cancel();
            }
        } else {
            inner.active = Some(job.clone());
        }
        (request, directory)
    };
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        runner::run_file_tool(&request, &worker, |stage, completed, total| {
            let _ = progress.send(PdfProgress {
                stage,
                completed,
                total,
            });
        })
        .map(|done| (done, request))
    })
    .await;
    match &result {
        _ if preview => {}
        Ok(Ok((done, _))) => crate::notify::finished(
            &app,
            done.outputs.len(),
            done.failures.len(),
            job.cancelled(),
        ),
        _ => crate::notify::finished(&app, 0, 1, job.cancelled()),
    }
    let mut inner = state.inner.lock().unwrap();
    if !preview {
        inner.active = None;
    } else if inner.looking.as_ref().is_some_and(|j| Arc::ptr_eq(j, &job)) {
        inner.looking = None;
    }
    let (done, request) = result.map_err(|_| "The task ended unexpectedly.".to_owned())??;
    let mut outputs = Vec::with_capacity(done.outputs.len());
    for output in done.outputs {
        // Results land in the chosen folder, or beside one of the inputs.
        let parent = output.path.parent();
        let allowed = match &request.output_dir {
            Some(dir) => parent == Some(dir.as_path()),
            None => {
                parent == Some(directory.as_path())
                    || request.inputs.iter().any(|i| i.parent() == parent)
            }
        };
        let exists = if output.directory {
            output.path.is_dir()
        } else {
            output.path.is_file()
        };
        if !allowed || !exists {
            return Err("A result's location could not be verified.".into());
        }
        let id = Uuid::new_v4().to_string();
        let name = file_name(&output.path);
        inner.remember_output(id.clone(), output.path);
        outputs.push(SavedOutput {
            id,
            name,
            bytes: output.bytes,
            directory: output.directory,
        });
    }
    Ok(FileToolSaved {
        outputs,
        source_bytes: done.source_bytes,
        notices: done.notices,
        preview: done.preview,
        groups: done.groups,
        failures: done.failures,
        stopped: done.stopped,
    })
}

#[tauri::command]
pub(super) fn subscribe_file_drop(state: State<'_, Workspace>, updates: Channel<FileDropUpdate>) {
    state.file_drop_enabled.store(false, Ordering::Release);
    *state.file_drop_updates.lock().unwrap() = Some(updates);
}
#[tauri::command]
pub(super) fn enable_file_drop(
    window: tauri::Window,
    state: State<'_, Workspace>,
    enabled: bool,
    takes: Option<Vec<String>>,
) {
    // Files already sorted and waiting for this page are not sorted again.
    *state.file_drop_takes.lock().unwrap() = None;
    state.file_drop_enabled.store(enabled, Ordering::Release);
    // Files dropped on Home arrive here once the Files workspace is ready.
    let pending = take_waiting(enabled, &state.file_drop_updates, &state.pending_file_paths);
    if let Some(paths) = pending {
        file_drop(
            &window,
            &tauri::DragDropEvent::Drop {
                paths,
                position: tauri::PhysicalPosition::new(0., 0.),
            },
        );
    }
    *state.file_drop_takes.lock().unwrap() = takes;
}

/// Handles files dropped while the Files workspace is open. Returns false
/// when it isn't accepting drops.
pub(super) fn file_drop(window: &tauri::Window, event: &tauri::DragDropEvent) -> bool {
    let state = window.state::<Workspace>();
    if !state.file_drop_enabled.load(Ordering::Acquire) {
        return false;
    }
    let Some(updates) = state.file_drop_updates.lock().unwrap().clone() else {
        return false;
    };
    match event {
        tauri::DragDropEvent::Enter { paths, .. } => {
            if !state.choosing.load(Ordering::Acquire)
                && state.inner.lock().unwrap().active.is_none()
            {
                let _ = updates.send(FileDropUpdate::Hover { count: paths.len() });
            }
        }
        tauri::DragDropEvent::Leave => {
            let _ = updates.send(FileDropUpdate::Leave);
        }
        tauri::DragDropEvent::Drop { paths, .. } => {
            if state.inner.lock().unwrap().active.is_some()
                || state.choosing.swap(true, Ordering::AcqRel)
            {
                return true;
            }
            let takes = state.file_drop_takes.lock().unwrap().clone();
            if takes.is_some_and(|takes| !super::all_belong(paths, &takes)) {
                state.choosing.store(false, Ordering::Release);
                let _ = updates.send(FileDropUpdate::Leave);
                super::open_catalog(window.app_handle(), paths.clone());
                return true;
            }
            if updates.send(FileDropUpdate::Loading).is_err() {
                state.choosing.store(false, Ordering::Release);
                return true;
            }
            let paths = paths.clone();
            let window = window.clone();
            tauri::async_runtime::spawn(async move {
                let state = window.state::<Workspace>();
                let _reset = ChooserReset(&state.choosing);
                let update = match add_files(&state, paths, true).await {
                    Ok(choice) => FileDropUpdate::Accepted { choice },
                    Err(message) => FileDropUpdate::Failed { message },
                };
                let _ = updates.send(update);
            });
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn other_files_are_recognised_by_extension() {
        for name in [
            "a.docx", "b.CSV", "c.tar.gz", "d.mp3", "e.mov", "f.yml", "g.epub",
        ] {
            assert!(is_other_file(std::path::Path::new(name)), "{name}");
        }
        for name in ["a.png", "b.pdf", "c", "d.exe"] {
            assert!(!is_other_file(std::path::Path::new(name)), "{name}");
        }
    }
    #[test]
    fn preview_ranges_stay_inside_the_file() {
        assert_eq!(byte_range("bytes=0-1", 10), Some((0, 1)));
        assert_eq!(byte_range("bytes=4-", 10), Some((4, 9)));
        assert_eq!(byte_range("bytes=-3", 10), Some((7, 9)));
        assert_eq!(byte_range("bytes=8-99", 10), Some((8, 9)));
        for bad in [
            "bytes=10-",
            "bytes=5-4",
            "bytes=-0",
            "items=0-1",
            "bytes=a-",
        ] {
            assert_eq!(byte_range(bad, 10), None, "{bad}");
        }
        assert_eq!(byte_range("bytes=0-", 0), None);
        assert_eq!(byte_range("bytes=0-", 1 << 30), Some((0, RANGE_BYTES - 1)));
    }
    #[test]
    fn a_recording_is_read_in_pieces_up_to_a_limit() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("a.webm");
        let whole: Vec<u8> = (0..RANGE_BYTES + 5).map(|n| (n % 251) as u8).collect();
        std::fs::write(&clip, &whole).unwrap();
        let mut read = Vec::new();
        loop {
            let piece = media_piece(&clip, read.len() as u64).unwrap();
            assert!(piece.len() as u64 <= RANGE_BYTES);
            if piece.is_empty() {
                break;
            }
            read.extend(piece);
        }
        assert_eq!(read, whole);
        std::fs::File::options()
            .write(true)
            .open(&clip)
            .unwrap()
            .set_len(HELD_BYTES + 1)
            .unwrap();
        assert!(media_piece(&clip, 0).unwrap_err().contains("too large"));
        assert!(media_piece(dir.path(), 0).is_err());
    }
    #[test]
    fn preview_serves_only_media() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("a.mp4");
        let notes = dir.path().join("a.txt");
        std::fs::write(&clip, b"0123456789").unwrap();
        std::fs::write(&notes, b"private").unwrap();
        let part = serve_media(&clip, Some("bytes=2-4"));
        assert_eq!(part.status(), 206);
        assert_eq!(part.body(), b"234");
        assert_eq!(part.headers()["Content-Range"], "bytes 2-4/10");
        assert_eq!(serve_media(&clip, None).body().len(), 10);
        assert_eq!(serve_media(&notes, None).status(), 404);
    }
    #[test]
    fn data_files_say_where_they_stop_being_valid() {
        let dir = tempfile::tempdir().unwrap();
        let read = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            read_preview(&path).unwrap().check
        };
        assert!(read("a.json", "{\"a\": 1}").unwrap().valid);
        let wrong = read("b.json", "{\n\"a\": 1,\n}").unwrap();
        let problem = wrong.problem.unwrap();
        assert!(!wrong.valid && problem.line == 3);
        // The fault can be past the part that is shown.
        let long = format!("[{}\n1,,2]", "1,\n".repeat(60_000));
        let problem = read("c.json", &long).unwrap().problem.unwrap();
        assert_eq!(problem.line, 60_002);
        assert!(read("d.txt", "{").is_none());
    }
    #[test]
    fn saved_results_hide_paths() {
        let saved = FileToolSaved {
            outputs: vec![SavedOutput {
                id: "x".into(),
                name: "a.pdf".into(),
                bytes: 3,
                directory: false,
            }],
            groups: vec![],
            failures: vec![],
            stopped: false,
            source_bytes: 1,
            notices: Vec::new(),
            preview: Vec::new(),
        };
        let json = serde_json::to_string(&saved).unwrap();
        assert!(!json.contains('/'));
    }
}

#[cfg(test)]
mod text_preview_tests {
    use super::{TEXT_PREVIEW_BYTES, read_text_head};

    fn head(name: &str, bytes: &[u8]) -> Result<(String, bool), String> {
        let path =
            std::env::temp_dir().join(format!("filewirl-text-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let out = read_text_head(&path).map(|p| (p.text, p.truncated));
        std::fs::remove_file(&path).unwrap();
        out
    }

    #[test]
    fn reads_only_a_bounded_head_of_utf8_text() {
        assert_eq!(
            head("a", "\u{feff}héllo".as_bytes()).unwrap(),
            ("héllo".into(), false)
        );
        // A two-byte character straddling the limit is left out whole.
        let long = format!("{}é tail", "a".repeat(TEXT_PREVIEW_BYTES - 1));
        let (text, truncated) = head("b", long.as_bytes()).unwrap();
        assert!(truncated);
        assert_eq!(text.len(), TEXT_PREVIEW_BYTES - 1);
    }

    #[test]
    fn refuses_binary_and_folders() {
        assert!(head("c", b"PK\x03\x04\0\0").is_err());
        assert!(head("d", &[0xff, 0xfe, 0x41]).is_err());
        assert!(read_text_head(&std::env::temp_dir()).is_err());
    }
}

#[cfg(test)]
mod chooser_tests {
    use super::*;

    #[test]
    fn every_format_a_tool_reads_can_be_chosen() {
        let registry: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../src/toolRegistry.json")).unwrap();
        let mut blocked = Vec::new();
        for tool in &registry {
            let id = tool["id"].as_str().unwrap();
            let Some((reads, _)) = filewirl_core::files::file_tool_formats(id) else {
                continue;
            };
            for format in reads.into_iter().filter(|f| *f != "any_regular_file") {
                let extension = if format.starts_with("tar.") {
                    format.rsplit('.').next().unwrap()
                } else {
                    format
                };
                if chooser_filter(Some(&[extension.to_owned()])).is_empty() {
                    blocked.push(format!("{id}: {format}"));
                }
            }
        }
        assert!(blocked.is_empty(), "the chooser refuses {blocked:?}");
    }

    #[test]
    fn layout_previews_open_only_word_and_powerpoint_files() {
        let folder = tempfile::tempdir().unwrap();
        let secret = folder.path().join("secret.txt");
        std::fs::write(&secret, "private").unwrap();
        assert!(read_package(&secret).is_err());
        let doc = folder.path().join("a.docx");
        std::fs::write(&doc, b"PK").unwrap();
        assert_eq!(read_package(&doc).unwrap(), b"PK");
    }
}
