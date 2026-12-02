#[path = "pdf_workspace.rs"]
mod pdf_workspace;
use crate::runner::{self, ActiveJob};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use filewirl_core::{Cancellation, Format, ImageInfo, Options};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::OpenOptions,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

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
    format: Format,
    width: u32,
    height: u32,
    bytes: u64,
    alpha: bool,
    icc: bool,
}
impl From<ImageInfo> for Summary {
    fn from(i: ImageInfo) -> Self {
        Self {
            format: i.format,
            width: i.width,
            height: i.height,
            bytes: i.bytes,
            alpha: i.has_alpha,
            icc: i.has_icc_profile,
        }
    }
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
#[derive(Default)]
struct Inner {
    files: Vec<Selected>,
    utility_files: Vec<UtilityFile>,
    pdfs: Vec<pdf_workspace::SelectedPdf>,
    pdf_outputs: HashMap<String, PathBuf>,
    outputs: HashMap<String, PathBuf>,
    active: Option<Arc<ActiveJob>>,
}
impl Inner {
    fn preview_path(&self, id: &str) -> Result<PathBuf, String> {
        self.files
            .iter()
            .find(|file| file.id == id)
            .map(|file| file.path.clone())
            .or_else(|| self.outputs.get(id).cloned())
            .ok_or_else(|| "This image token expired.".to_owned())
    }
    fn utility_selection(&self, ids: &[String]) -> Result<Vec<UtilityFile>, String> {
        if ids.is_empty() || ids.len() > 100 {
            return Err("Choose between 1 and 100 files.".into());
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
        if ids.is_empty() || ids.len() > 100 {
            return Err("Choose between 1 and 100 images.".into());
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
    smoke_checksum: bool,
    smoke_pdf: bool,
    pdf_smoke: Option<pdf_workspace::Smoke>,
}
#[derive(Clone, Copy, Default)]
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
    files: Vec<Selected>,
    smoke: bool,
    checksum: bool,
    pdf: bool,
    pdf_smoke: Option<pdf_workspace::Smoke>,
}
#[derive(Clone, Serialize)]
struct Progress {
    input_id: String,
    stage: String,
}
#[derive(Serialize)]
struct ResultFile {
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
    name: String,
    message: String,
}
#[derive(Serialize)]
struct JobResults {
    results: Vec<ResultFile>,
    failures: Vec<Failure>,
    cancelled: bool,
}

fn preview_bytes(path: &Path) -> Option<Vec<u8>> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > filewirl_core::MAX_INPUT_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(filewirl_core::MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= filewirl_core::MAX_INPUT_BYTES).then_some(bytes)
}
fn preview(path: &Path, icc: bool) -> Option<String> {
    // A preview is not a colour proof. Profiled images await colour-managed previews.
    if icc {
        return None;
    }
    let bytes = preview_bytes(path)?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(filewirl_core::MAX_DIMENSION);
    limits.max_image_height = Some(filewirl_core::MAX_DIMENSION);
    limits.max_alloc = Some(filewirl_core::MAX_DECODE_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    if u64::from(decoder.dimensions().0) * u64::from(decoder.dimensions().1)
        > filewirl_core::MAX_PIXELS
    {
        return None;
    }
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    let mut output = Cursor::new(Vec::new());
    image
        .thumbnail(640, 480)
        .write_to(&mut output, ImageFormat::Png)
        .ok()?;
    let output = output.into_inner();
    if output.len() > 1_500_000 {
        return None;
    }
    Some(format!("data:image/png;base64,{}", STANDARD.encode(output)))
}
fn selected(path: PathBuf) -> Result<Selected, String> {
    let info =
        filewirl_core::inspect(&path, &Cancellation::default()).map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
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
#[tauri::command]
fn selection(state: State<'_, Workspace>) -> Bootstrap {
    Bootstrap {
        files: state.inner.lock().unwrap().files.clone(),
        smoke: state.smoke_receipt.is_some(),
        checksum: state.smoke_checksum,
        pdf: state.smoke_pdf,
        pdf_smoke: state.pdf_smoke.clone(),
    }
}
#[tauri::command]
async fn choose_images(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<Vec<Selected>, String> {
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
        app.dialog()
            .file()
            .add_filter("Static images", &["jpg", "jpeg", "png", "webp"])
            .blocking_pick_files()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(paths) = paths else {
        return Ok(state.inner.lock().unwrap().files.clone());
    };
    if paths.len() > 100 {
        return Err("Choose up to 100 images at a time.".into());
    }
    let files = tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| selected(p.into_path().map_err(|e| e.to_string())?))
            .collect::<Result<Vec<_>, String>>()
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() {
        return Err("An operation started while the chooser was open.".into());
    }
    inner.files = files;
    inner.outputs.clear();
    Ok(inner.files.clone())
}
#[tauri::command]
fn utility_selection(state: State<'_, Workspace>) -> Vec<UtilityFile> {
    state.inner.lock().unwrap().utility_files.clone()
}
#[tauri::command]
async fn choose_files(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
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
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_files())
            .await
            .map_err(|_| "The chooser could not open.")?;
    let Some(paths) = paths else {
        return Ok(state.inner.lock().unwrap().utility_files.clone());
    };
    if paths.len() > 100 {
        return Err("Choose up to 100 files at a time.".into());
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
    inner.utility_files = files;
    Ok(inner.utility_files.clone())
}
#[tauri::command]
fn clear_files(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.utility_files.clear();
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
                    name: file.name,
                    message: "The engine returned an invalid checksum.".into(),
                }),
                Err(message) => {
                    if worker.cancelled() {
                        result.cancelled = true;
                        break;
                    }
                    result.failures.push(Failure {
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
async fn preview_image(state: State<'_, Workspace>, id: String) -> Result<Option<String>, String> {
    let path = state.inner.lock().unwrap().preview_path(&id)?;
    let permit = PreviewPermit::acquire(&state.previewing)?;
    tauri::async_runtime::spawn_blocking(move || {
        // Owned by the blocking operation: dropping its async waiter must not
        // release admission while the decoder is still running.
        let _permit = permit;
        let info =
            filewirl_core::inspect(&path, &Cancellation::default()).map_err(|e| e.to_string())?;
        Ok(preview(&path, info.has_icc_profile))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn clear_selection(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.files.clear();
    inner.outputs.clear();
    Ok(())
}
#[tauri::command]
fn cancel_job(state: State<'_, Workspace>) {
    if let Some(active) = &state.inner.lock().unwrap().active {
        active.cancel();
    }
}
#[tauri::command]
async fn run_job(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    ids: Vec<String>,
    format: Format,
    options: Options,
    progress: Channel<Progress>,
) -> Result<JobResults, String> {
    options.validate(format).map_err(|e| e.to_string())?;
    let job = Arc::new(ActiveJob::default());
    let files = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let files = inner.input_selection(&ids)?;
        inner.outputs.clear();
        inner.active = Some(job.clone());
        files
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
    let computation = tauri::async_runtime::spawn_blocking(move || {
        let mut result = JobResults {
            results: Vec::new(),
            failures: Vec::new(),
            cancelled: false,
        };
        let mut outputs = Vec::new();
        for file in files {
            if worker.cancelled() {
                result.cancelled = true;
                break;
            }
            match runner::convert(&file.path, format, &options, &worker, |stage| {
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
            }) {
                Ok(done) => {
                    if done.output.parent() != file.path.parent()
                        || done.output == file.path
                        || !done.output.is_file()
                    {
                        result.failures.push(Failure {
                            name: file.name,
                            message: "The output location could not be validated.".into(),
                        });
                        continue;
                    }
                    let id = Uuid::new_v4().to_string();
                    let name = done
                        .output
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into();
                    result.results.push(ResultFile {
                        id: id.clone(),
                        name,
                        input_name: file.name,
                        input_id: file.id,
                        bytes: done.output_bytes,
                        width: done.width,
                        height: done.height,
                        preview: None,
                    });
                    outputs.push((id, done.output));
                }
                Err(message) => {
                    if worker.cancelled() {
                        result.cancelled = true;
                        break;
                    }
                    result.failures.push(Failure {
                        name: file.name,
                        message,
                    });
                }
            }
        }
        (result, outputs)
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let (result, outputs) =
        computation.map_err(|_| "The processing task ended unexpectedly.".to_owned())?;
    inner.outputs.extend(outputs);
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
    let inner = state.inner.lock().unwrap();
    let path = inner
        .outputs
        .get(&id)
        .or_else(|| inner.pdf_outputs.get(&id))
        .cloned()
        .ok_or("This result expired.")?;
    drop(inner);
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("Reveal is not implemented on this platform yet.".into())
    }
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
        if let Ok(pdf) = std::fs::read_to_string(root.join("PDF-NOTICES.txt")) {
            text.push_str(&pdf);
        }
        return Ok(text);
    }
    Ok(format!(
        "Filewirl\nCopyright © 2026 Rohit Kumar Pulamarasetty.\nSoftware: Apache-2.0. Branding has separate terms.\n\n{}",
        include_str!("../../../../LICENSE")
    ))
}

pub fn start() {
    let mut workspace = Workspace::default();
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|s| s == "--smoke")
        && let (Some(input), Some(receipt)) = (args.get(index + 1), args.get(index + 2))
    {
        if args.iter().any(|arg| arg == "--pdf") {
            workspace.smoke_pdf = true;
            let job = ActiveJob::default();
            for path in std::iter::once(input)
                .chain(args.windows(2).filter(|p| p[0] == "--also").map(|p| &p[1]))
            {
                match pdf_workspace::selected_pdf(PathBuf::from(path), &job) {
                    Ok(file) => workspace.inner.get_mut().unwrap().pdfs.push(file),
                    Err(message) => {
                        eprintln!("{message}");
                        std::process::exit(1);
                    }
                }
            }
            let option = |key: &str| args.windows(2).find(|p| p[0] == key).map(|p| p[1].clone());
            workspace.pdf_smoke = Some(pdf_workspace::Smoke {
                mode: option("--pdf-mode").unwrap_or_else(|| {
                    if workspace.inner.get_mut().unwrap().pdfs.len() > 1 {
                        "merge".into()
                    } else {
                        "select".into()
                    }
                }),
                range: option("--pdf-pages").unwrap_or_default(),
                degrees: option("--pdf-degrees")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(90),
            });
            workspace.smoke_receipt = Some(PathBuf::from(receipt));
            workspace.smoke_mode = if args.iter().any(|s| s == "--close-on-pdf") {
                SmokeMode::Close
            } else if args.iter().any(|s| s == "--cancel-on-pdf") {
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
                    Ok(file) if workspace.inner.get_mut().unwrap().utility_files.len() < 100 => {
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
                            Ok(file) if workspace.inner.get_mut().unwrap().files.len() < 100 => {
                                workspace.inner.get_mut().unwrap().files.push(file);
                            }
                            Ok(_) => {
                                eprintln!("Choose up to 100 images.");
                                std::process::exit(1);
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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(workspace)
        .invoke_handler(tauri::generate_handler![
            selection,
            pdf_workspace::pdf_status,
            pdf_workspace::pdf_selection,
            pdf_workspace::choose_pdfs,
            pdf_workspace::clear_pdfs,
            pdf_workspace::edit_pdf,
            utility_selection,
            choose_files,
            clear_files,
            hash_files,
            preview_image,
            choose_images,
            clear_selection,
            run_job,
            cancel_job,
            reveal_result,
            license_text
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Workspace>();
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
        .build(tauri::generate_context!())
        .expect("Filewirl Studio could not start")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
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
    use super::*;

    fn file() -> Selected {
        Selected {
            id: Uuid::new_v4().to_string(),
            name: "photo.png".into(),
            path: PathBuf::from("private-input/photo.png"),
            preview: None,
            info: Summary {
                format: Format::Png,
                width: 10,
                height: 10,
                bytes: 100,
                alpha: false,
                icc: false,
            },
        }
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
        inner.outputs.clear();
        assert!(inner.preview_path(&id).is_err());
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
    fn previews_reject_special_files_and_oversized_inputs() {
        let fixture = Fixture::new();
        assert!(preview_bytes(&fixture.0).is_none());
        let large = fixture.0.join("large.png");
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&large)
            .unwrap();
        file.set_len(filewirl_core::MAX_INPUT_BYTES + 1).unwrap();
        assert!(preview_bytes(&large).is_none());
        let small = fixture.0.join("small.txt");
        std::fs::write(&small, b"not an image").unwrap();
        assert!(preview(&small, false).is_none());
        assert!(preview(&small, true).is_none());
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
            sender.send(preview_bytes(&path)).unwrap();
        });
        assert!(
            receiver
                .recv_timeout(Duration::from_secs(2))
                .unwrap()
                .is_none()
        );
    }
}
