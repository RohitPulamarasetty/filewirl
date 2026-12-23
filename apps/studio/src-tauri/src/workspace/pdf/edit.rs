//! Sign, fill, redact, watermark and resize, plus the signatures a person asked
//! to keep. The renderer names a document by id and sends pictures as data;
//! it never sends a path.
use super::*;
use base64::engine::general_purpose::STANDARD;
use filewirl_core::{
    PdfEditAction, PdfEditInfo, PdfEditRequest, PdfImageSource, PdfItem, PdfProtection,
    PdfTextFind, PdfTextFound,
};
use std::io::Write;

const MAX_PICTURES: usize = 50;
const MAX_PICTURE_DATA: usize = 4 * 1024 * 1024;
const MAX_SIGNATURES: usize = 8;
const MAX_SIGNATURE_DATA: usize = 700 * 1024;

fn document(inner: &Inner, id: &str) -> Result<PdfDocument, String> {
    inner
        .pdfs
        .iter()
        .find(|d| d.id == id)
        .cloned()
        .ok_or_else(|| "This PDF selection expired. Choose the file again.".into())
}

#[tauri::command]
pub(in crate::workspace) async fn pdf_edit_info(
    state: State<'_, Workspace>,
    id: String,
) -> Result<PdfEditInfo, String> {
    let doc = document(&state.inner.lock().unwrap(), &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        runner::inspect_pdf_edit(&doc.path, doc.password.as_deref(), &ActiveJob::default())
    })
    .await
    .map_err(|_| "The PDF could not be read.".to_owned())?
}

/// Words on one page, or matches on every page, with their positions.
#[tauri::command]
pub(in crate::workspace) async fn pdf_edit_text(
    state: State<'_, Workspace>,
    id: String,
    page: Option<u32>,
    find: Option<PdfTextFind>,
) -> Result<PdfTextFound, String> {
    let doc = document(&state.inner.lock().unwrap(), &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        runner::read_pdf_text(
            &doc.path,
            doc.password.as_deref(),
            page,
            find,
            &ActiveJob::default(),
        )
    })
    .await
    .map_err(|_| "The PDF could not be read.".to_owned())?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workspace) struct PdfEditSave {
    document: String,
    /// Picture sources are `{"path": "<index into pictures>"}`.
    action: PdfEditAction,
    /// Base64 PNG or JPEG.
    #[serde(default)]
    pictures: Vec<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    output_directory_id: Option<String>,
    #[serde(default)]
    protect: Option<PdfProtection>,
}

#[derive(Serialize)]
pub(in crate::workspace) struct PdfEditSaved {
    saved: PdfToolSaved,
    warnings: Vec<String>,
}

/// Writes each picture to a private temporary file and points the action's
/// sources at them, so one picture used on many pages is sent only once.
/// Any other path is refused.
fn attach_pictures(
    action: &mut PdfEditAction,
    pictures: &[String],
    folder: &std::path::Path,
) -> Result<(), String> {
    if pictures.len() > MAX_PICTURES || pictures.iter().any(|p| p.len() > MAX_PICTURE_DATA) {
        return Err("The pictures are too large. Use smaller ones, or fewer at once.".into());
    }
    let mut paths = Vec::with_capacity(pictures.len());
    for (index, data) in pictures.iter().enumerate() {
        let bytes = STANDARD
            .decode(data)
            .map_err(|_| "A picture could not be read.")?;
        let path = folder.join(format!("picture-{index}"));
        std::fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(&bytes))
            .map_err(|_| "A picture could not be prepared.")?;
        paths.push(path);
    }
    let resolve = |source: &mut PdfImageSource| -> Result<(), String> {
        let PdfImageSource::Path(given) = source else {
            return Ok(());
        };
        let path = given
            .to_str()
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|i| paths.get(i))
            .ok_or("A picture is missing. Add it again.")?;
        *given = path.clone();
        Ok(())
    };
    match action {
        PdfEditAction::Place { items } => {
            for item in items {
                if let PdfItem::Image { source, .. } = item {
                    resolve(source)?;
                }
            }
        }
        PdfEditAction::ImageWatermark(mark) => resolve(&mut mark.source)?,
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub(in crate::workspace) async fn save_pdf_edit<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Workspace>,
    request: PdfEditSave,
    progress: Channel<PdfProgress>,
) -> Result<PdfEditSaved, String> {
    let job = Arc::new(ActiveJob::saving());
    let temporary = tempfile::tempdir().map_err(|_| "A temporary folder is unavailable.")?;
    let mut action = request.action;
    attach_pictures(&mut action, &request.pictures, temporary.path())?;
    let (worker_request, directory, source_bytes) = {
        let mut inner = state.inner.lock().unwrap();
        if inner.active.is_some() || state.choosing.load(Ordering::Acquire) {
            return Err("Finish or cancel the current operation first.".into());
        }
        let doc = document(&inner, &request.document)?;
        let directory = inner
            .output_directory(request.output_directory_id.as_deref())?
            .unwrap_or_else(|| doc.path.parent().unwrap_or(&doc.path).to_path_buf());
        let mut worker = PdfEditRequest::new(doc.path.clone(), action);
        worker.password = doc.password.clone();
        worker.output_dir = Some(directory.clone());
        worker.name = request.name.filter(|n| !n.trim().is_empty());
        worker.protect = request.protect;
        if serde_json::to_vec(&worker)
            .map_err(|e| e.to_string())?
            .len()
            > filewirl_core::MAX_WORKER_REQUEST
        {
            return Err("There is too much to add at once. Save it in smaller parts.".into());
        }
        inner.active = Some(job.clone());
        (worker, directory, doc.info.bytes)
    };
    let protected = worker_request.protect.is_some();
    let worker = job.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _pictures = temporary;
        runner::edit_pdf(&worker_request, &worker, |stage, completed, total| {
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
    if done.output.parent() != Some(directory.as_path()) || !done.output.is_file() {
        return Err("The PDF output location could not be verified.".into());
    }
    let id = Uuid::new_v4().to_string();
    let name = file_name(&done.output);
    inner.remember_output(id.clone(), done.output);
    Ok(PdfEditSaved {
        saved: PdfToolSaved {
            id,
            name,
            pages: done.pages,
            files: 1,
            bytes: done.bytes,
            source_bytes,
            images: 0,
            directory: false,
            protected,
            notes: Vec::new(),
        },
        warnings: done.warnings,
    })
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workspace) struct Signature {
    id: String,
    /// `signature` or `initials`.
    kind: String,
    /// Base64 PNG.
    data: String,
}

fn store<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|folder| folder.join("signatures.json"))
        .map_err(|_| "Saved signatures are unavailable.".into())
}

fn read_signatures(path: &std::path::Path) -> Vec<Signature> {
    let large = |m: std::fs::Metadata| m.len() > (2 * MAX_SIGNATURES * MAX_SIGNATURE_DATA) as u64;
    if std::fs::metadata(path).is_ok_and(large) {
        return Vec::new();
    }
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Replaces the list; with nothing left, the file is removed. Only this
/// account can read it.
fn write_signatures(path: &std::path::Path, list: &[Signature]) -> Result<(), String> {
    let failed = |_| "The signature list could not be updated.".to_owned();
    if list.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(e)),
            _ => Ok(()),
        };
    }
    let folder = path.parent().ok_or("Saved signatures are unavailable.")?;
    std::fs::create_dir_all(folder).map_err(failed)?;
    // A new temporary file is readable only by its owner on macOS and Linux.
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(failed)?;
    let json = serde_json::to_vec(list).map_err(|e| e.to_string())?;
    file.write_all(&json).map_err(failed)?;
    file.persist(path).map_err(|e| failed(e.error))?;
    Ok(())
}

fn add_signature(
    mut list: Vec<Signature>,
    kind: String,
    data: String,
) -> Result<Vec<Signature>, String> {
    if !["signature", "initials"].contains(&kind.as_str())
        || data.len() > MAX_SIGNATURE_DATA
        || !STANDARD
            .decode(&data)
            .is_ok_and(|b| b.starts_with(b"\x89PNG"))
    {
        return Err("This signature can't be saved. Use a smaller picture.".into());
    }
    if list.iter().any(|s| s.kind == kind && s.data == data) {
        return Ok(list);
    }
    if list.len() >= MAX_SIGNATURES {
        return Err("Delete a saved signature first; up to 8 are kept.".into());
    }
    list.push(Signature {
        id: Uuid::new_v4().to_string(),
        kind,
        data,
    });
    Ok(list)
}

#[tauri::command]
pub(in crate::workspace) fn signature_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<Signature>, String> {
    Ok(read_signatures(&store(&app)?))
}

#[tauri::command]
pub(in crate::workspace) fn signature_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    kind: String,
    data: String,
) -> Result<Vec<Signature>, String> {
    let path = store(&app)?;
    let list = add_signature(read_signatures(&path), kind, data)?;
    write_signatures(&path, &list)?;
    Ok(list)
}

#[tauri::command]
pub(in crate::workspace) fn signature_delete<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
) -> Result<Vec<Signature>, String> {
    let path = store(&app)?;
    let mut list = read_signatures(&path);
    list.retain(|s| s.id != id);
    write_signatures(&path, &list)?;
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png() -> String {
        STANDARD.encode(b"\x89PNG\r\n\x1a\n")
    }
    fn action(path: &str) -> PdfEditAction {
        serde_json::from_value(serde_json::json!({"kind": "place", "items": [
            {"kind": "image", "page": 1, "rect": {"x": 0.1, "y": 0.1, "width": 0.2, "height": 0.1},
             "source": {"path": path}}
        ]}))
        .unwrap()
    }

    #[test]
    fn pictures_become_private_files_and_other_paths_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let mut good = action("0");
        attach_pictures(&mut good, &[png()], folder.path()).unwrap();
        let PdfEditAction::Place { items } = good else {
            unreachable!()
        };
        let PdfItem::Image { source, .. } = &items[0] else {
            unreachable!()
        };
        assert_eq!(
            source,
            &PdfImageSource::Path(folder.path().join("picture-0"))
        );
        let other = tempfile::tempdir().unwrap();
        for path in ["/etc/passwd", "1", "../0"] {
            assert!(attach_pictures(&mut action(path), &[png()], other.path()).is_err());
            std::fs::remove_file(other.path().join("picture-0")).unwrap();
        }
    }

    #[test]
    fn signatures_are_kept_only_until_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data/signatures.json");
        assert!(read_signatures(&path).is_empty());
        let list = add_signature(Vec::new(), "signature".into(), png()).unwrap();
        let list = add_signature(list, "signature".into(), png()).unwrap();
        assert_eq!(list.len(), 1, "the same picture is kept once");
        write_signatures(&path, &list).unwrap();
        assert_eq!(read_signatures(&path).len(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(add_signature(Vec::new(), "other".into(), png()).is_err());
        assert!(add_signature(Vec::new(), "initials".into(), "bm90IGEgcG5n".into()).is_err());
        write_signatures(&path, &[]).unwrap();
        assert!(!path.exists());
    }
}
