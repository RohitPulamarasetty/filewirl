use super::*;
use filewirl_core::{PdfInfo, PdfPageRef, PdfRequest, PdfResult};
use serde::Deserialize;

#[derive(Clone, Serialize)]
pub(super) struct SelectedPdf {
    id: String,
    name: String,
    bytes: u64,
    pages: usize,
    #[serde(skip)]
    path: PathBuf,
}
#[derive(Deserialize, Serialize)]
pub(super) struct Status {
    installed: bool,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Edit {
    Merge,
    Select {
        pages: Vec<u32>,
    },
    Rotate {
        pages: Option<Vec<u32>>,
        degrees: u16,
    },
}
#[derive(Serialize)]
pub(super) struct Output {
    id: String,
    name: String,
    bytes: u64,
    pages: usize,
}

#[derive(Clone, Serialize)]
pub(super) struct Smoke {
    pub(super) mode: String,
    pub(super) range: String,
    pub(super) degrees: u16,
}
pub(super) fn selected_pdf(path: PathBuf, job: &ActiveJob) -> Result<SelectedPdf, String> {
    let path = path.canonicalize().map_err(|_| "The PDF is unavailable.")?;
    let info: PdfInfo = runner::pdf(
        &PdfRequest::PdfInspect {
            protocol: 1,
            input: path.clone(),
        },
        job,
        |_| {},
    )?;
    Ok(SelectedPdf {
        id: Uuid::new_v4().to_string(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        bytes: info.bytes,
        pages: info.pages.len(),
        path,
    })
}
#[tauri::command]
pub(super) async fn pdf_status() -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(|| {
        runner::pdf(
            &PdfRequest::PdfCapabilities { protocol: 1 },
            &ActiveJob::default(),
            |_| {},
        )
    })
    .await
    .map_err(|_| "PDF availability could not be checked.".to_owned())?
}
#[tauri::command]
pub(super) fn pdf_selection(state: State<'_, Workspace>) -> Vec<SelectedPdf> {
    state.inner.lock().unwrap().pdfs.clone()
}
#[tauri::command]
pub(super) fn clear_pdfs(state: State<'_, Workspace>) -> Result<(), String> {
    let mut inner = state.inner.lock().unwrap();
    if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
        return Err("Finish the current operation first.".into());
    }
    inner.pdfs.clear();
    inner.pdf_outputs.clear();
    Ok(())
}
#[tauri::command]
pub(super) async fn choose_pdfs(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
) -> Result<Vec<SelectedPdf>, String> {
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
        return Err("Finish the current operation first.".into());
    }
    let paths = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("PDF documents", &["pdf"])
            .blocking_pick_files()
    })
    .await
    .map_err(|_| "The chooser could not open.")?;
    let Some(paths) = paths else {
        return Ok(state.inner.lock().unwrap().pdfs.clone());
    };
    if paths.is_empty() || paths.len() > 20 {
        return Err("Choose between 1 and 20 PDFs.".into());
    }
    let job = Arc::new(ActiveJob::default());
    {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() {
            return Err("Another operation started while the chooser was open.".into());
        }
        inner.active = Some(job.clone());
    }
    let computation = tauri::async_runtime::spawn_blocking(move || {
        let mut files = Vec::new();
        for path in paths {
            let path = path
                .into_path()
                .map_err(|_| "The file location is unavailable.")?
                .canonicalize()
                .map_err(|_| "The file is unavailable.")?;
            let info: PdfInfo = runner::pdf(
                &PdfRequest::PdfInspect {
                    protocol: 1,
                    input: path.clone(),
                },
                &job,
                |_| {},
            )?;
            files.push(SelectedPdf {
                id: Uuid::new_v4().to_string(),
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                bytes: info.bytes,
                pages: info.pages.len(),
                path,
            });
        }
        Ok::<_, String>(files)
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let files = computation.map_err(|_| "PDF selection ended unexpectedly.")??;
    inner.pdfs = files;
    inner.pdf_outputs.clear();
    Ok(inner.pdfs.clone())
}
fn inputs(inner: &Inner, ids: &[String]) -> Result<Vec<SelectedPdf>, String> {
    if ids.is_empty() || ids.len() > 20 {
        return Err("Choose between 1 and 20 PDFs.".into());
    }
    let mut selected: Vec<SelectedPdf> = Vec::new();
    for id in ids {
        let file = inner
            .pdfs
            .iter()
            .find(|p| &p.id == id)
            .ok_or("This selection expired. Choose the PDF again.")?;
        if selected.iter().any(|p| &p.id == id) {
            return Err("Duplicate input token.".into());
        }
        selected.push(file.clone());
    }
    Ok(selected)
}
#[tauri::command]
pub(super) async fn edit_pdf(
    app: tauri::AppHandle,
    state: State<'_, Workspace>,
    ids: Vec<String>,
    edit: Edit,
    progress: Channel<Progress>,
) -> Result<Output, String> {
    let job = Arc::new(ActiveJob::default());
    let files = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Another operation is active.".into());
        }
        let files = inputs(&inner, &ids)?;
        if !matches!(edit, Edit::Merge) && files.len() != 1 {
            return Err("Choose one PDF for page selection or rotation.".into());
        }
        if matches!(edit, Edit::Merge) && files.len() < 2 {
            return Err("Choose at least two PDFs to merge.".into());
        }
        inner.active = Some(job.clone());
        files
    };
    let request = match edit {
        Edit::Merge => PdfRequest::PdfAssemble {
            protocol: 1,
            inputs: files.iter().map(|p| p.path.clone()).collect(),
            pages: None,
        },
        Edit::Select { pages } => PdfRequest::PdfAssemble {
            protocol: 1,
            inputs: vec![files[0].path.clone()],
            pages: Some(
                pages
                    .into_iter()
                    .map(|page| PdfPageRef { input: 0, page })
                    .collect(),
            ),
        },
        Edit::Rotate { pages, degrees } => PdfRequest::PdfRotate {
            protocol: 1,
            input: files[0].path.clone(),
            pages,
            degrees,
        },
    };
    let observed = files[0].id.clone();
    let smoke_mode = state.smoke_mode;
    let smoke_window = state
        .smoke_receipt
        .as_ref()
        .and_then(|_| app.get_webview_window("studio"));
    let active = job.clone();
    let outcome = job.clone();
    let computation = tauri::async_runtime::spawn_blocking(move || {
        let done: PdfResult = runner::pdf(&request, &job, |stage| {
            if stage == "processing" {
                match smoke_mode {
                    SmokeMode::Convert => {}
                    SmokeMode::Cancel => active.cancel(),
                    SmokeMode::Close => {
                        if let Some(window) = &smoke_window {
                            let _ = window.close();
                        }
                    }
                }
            }
            let _ = progress.send(Progress {
                input_id: observed.clone(),
                stage,
            });
        })?;
        if done.output.parent() != files[0].path.parent()
            || files.iter().any(|p| p.path == done.output)
            || !done.output.is_file()
        {
            return Err("The output location could not be validated.".to_owned());
        }
        Ok(done)
    })
    .await;
    let mut inner = state.inner.lock().unwrap();
    inner.active = None;
    let computation = computation.map_err(|_| "The PDF job ended unexpectedly.")?;
    if state.smoke_pdf
        && let Some(path) = &state.smoke_receipt
    {
        let payload = match &computation {
            Ok(done) => serde_json::json!({"result":done,"cancelled":false}),
            Err(message) => serde_json::json!({"error":message,"cancelled":outcome.cancelled()}),
        };
        let mut receipt = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "The test receipt could not be created.")?;
        receipt
            .write_all(&serde_json::to_vec_pretty(&payload).unwrap())
            .map_err(|_| "The test receipt could not be saved.")?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            app.exit(0);
        });
    }
    let done = computation?;
    let id = Uuid::new_v4().to_string();
    let output = Output {
        id: id.clone(),
        name: done
            .output
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        bytes: done.output_bytes,
        pages: done.pages,
    };
    inner.pdf_outputs.insert(id, done.output);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pdf_tokens_cannot_be_paths_images_or_results() {
        let mut inner = Inner::default();
        inner.pdfs.push(SelectedPdf {
            id: "pdf-input".into(),
            name: "document.pdf".into(),
            bytes: 10,
            pages: 1,
            path: PathBuf::from("private-document.pdf"),
        });
        assert!(inputs(&inner, &["private-document.pdf".into()]).is_err());
        assert!(inputs(&inner, &["pdf-input".into(), "pdf-input".into()]).is_err());
        assert!(inner.input_selection(&["pdf-input".into()]).is_err());
        assert!(inner.utility_selection(&["pdf-input".into()]).is_err());
        assert!(
            serde_json::to_value(&inner.pdfs[0])
                .unwrap()
                .get("path")
                .is_none()
        );
        inner.pdfs.clear();
        assert!(inputs(&inner, &["pdf-input".into()]).is_err());
    }
}
