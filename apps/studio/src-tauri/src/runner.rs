use filewirl_core::{Cancellation, Format, Options};
use serde::Deserialize;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Default)]
pub struct ActiveJob {
    cancelled: Cancellation,
    /// The running workers by process id. A batch runs several at once, and
    /// each removes only its own.
    workers: Mutex<HashMap<u32, Worker>>,
    /// How many worker processes the job may run at once (0 means one).
    slots: AtomicUsize,
    /// The job is writing files the person asked for.
    saving: bool,
}
struct Worker {
    child: Child,
    /// Windows only: the worker cancels when this file appears.
    #[cfg_attr(unix, allow(dead_code))]
    cancel_file: Option<PathBuf>,
}

/// A name nothing else uses, for one worker's cancellation request.
#[cfg(any(windows, test))]
fn new_cancel_file(temporary: &Path) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    temporary.join(format!(
        "filewirl-cancel-{}-{}-{since}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

impl ActiveJob {
    /// A job that writes files, as opposed to a preview or an inspection.
    /// Closing the window lets it finish.
    pub fn saving() -> Self {
        let mut job = Self::default();
        job.saving = true;
        job
    }
    pub fn is_saving(&self) -> bool {
        self.saving
    }
    pub fn set_slots(&self, slots: usize) {
        self.slots.store(slots, Ordering::Release);
    }
    fn slots(&self) -> usize {
        self.slots.load(Ordering::Acquire).max(1)
    }
    pub fn cancelled(&self) -> bool {
        self.cancelled.check().is_err()
    }
    pub fn cancellation(&self) -> &Cancellation {
        &self.cancelled
    }
    pub fn cancel(&self) {
        self.cancelled.cancel();
        for worker in self.workers.lock().unwrap().values_mut() {
            #[cfg(unix)]
            // Our unreaped child owns this PID, so it cannot have been reused.
            unsafe {
                libc::kill(worker.child.id() as libc::pid_t, libc::SIGINT);
            }
            // Killing the worker would leave its media engine running and
            // its staging files behind, so ask it to stop instead.
            #[cfg(not(unix))]
            {
                let asked = worker
                    .cancel_file
                    .as_ref()
                    .is_some_and(|path| std::fs::File::create(path).is_ok());
                if !asked {
                    let _ = worker.child.kill();
                }
            }
        }
    }
    /// Takes one worker out before it is reaped, so `cancel` never signals it
    /// afterwards.
    fn take(&self, id: u32) -> Option<Worker> {
        self.workers.lock().unwrap().remove(&id)
    }
}
impl Drop for ActiveJob {
    fn drop(&mut self) {
        for (_, mut worker) in self.workers.get_mut().unwrap().drain() {
            let _ = worker.child.kill();
            let _ = worker.child.wait();
        }
    }
}
#[derive(Deserialize)]
pub struct Completed {
    #[serde(default)]
    pub webp_compression: Option<filewirl_core::WebpCompression>,
    #[serde(default)]
    pub quality: Option<u8>,
    #[serde(default)]
    pub gif_transparency: Option<filewirl_core::GifTransparency>,
    #[serde(default)]
    pub icon_images: Vec<filewirl_core::IconImage>,
    #[serde(default)]
    pub png_compression: Option<filewirl_core::PngCompression>,
    #[serde(default)]
    pub metadata_retained: Vec<String>,
    /// What the copy leaves out or changes, such as later frames.
    #[serde(default)]
    pub notices: Vec<String>,
    pub output: PathBuf,
    pub output_bytes: u64,
    pub width: u32,
    pub height: u32,
}
#[derive(Deserialize)]
struct Event<T> {
    event: String,
    stage: Option<String>,
    #[serde(default)]
    error: Option<String>,
    message: Option<String>,
    result: Option<T>,
    #[serde(alias = "completed_items")]
    completed_bytes: Option<u64>,
    #[serde(alias = "total_items")]
    total_bytes: Option<u64>,
    completed_frames: Option<u16>,
    total_frames: Option<u16>,
}

/// One reply line holds at most a 20 MiB preview as base64. Progress lines add
/// up without limit on long jobs, so only the line is bounded.
const MAX_REPLY_LINE: u64 = 32 * 1024 * 1024;

fn engine_candidates(executable: &Path) -> Vec<PathBuf> {
    let paths = vec![executable.with_file_name(if cfg!(windows) {
        "filewirl-engine.exe"
    } else {
        "filewirl-engine"
    })];
    #[cfg(target_os = "macos")]
    let paths = {
        let mut paths = paths;
        // Embedded Studio shares the outer app's signed worker. Never accept
        // an engine path from renderer arguments, PATH or an environment var.
        let macos = executable.parent();
        let contents = macos.and_then(Path::parent);
        let studio = contents.and_then(Path::parent);
        let resources = studio.and_then(Path::parent);
        let outer_contents = resources.and_then(Path::parent);
        if macos
            .and_then(Path::file_name)
            .is_some_and(|s| s == "MacOS")
            && contents
                .and_then(Path::file_name)
                .is_some_and(|s| s == "Contents")
            && resources
                .and_then(Path::file_name)
                .is_some_and(|s| s == "Resources")
            && outer_contents
                .and_then(Path::file_name)
                .is_some_and(|s| s == "Contents")
        {
            paths.push(outer_contents.unwrap().join("MacOS/filewirl-engine"));
        }
        paths
    };
    paths
}

/// The media engine ships beside the worker that runs the conversions.
pub fn media_engine() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "filewirl-media.exe"
    } else {
        "filewirl-media"
    };
    engine_candidates(&std::env::current_exe().ok()?)
        .iter()
        .filter(|worker| worker.is_file())
        .map(|worker| worker.with_file_name(name))
        .find(|engine| engine.is_file())
}

pub fn desktop_host_bundle() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let executable = std::env::current_exe().ok()?;
        let worker = engine_candidates(&executable).into_iter().nth(1)?;
        let host = worker.with_file_name("Filewirl");
        if !host.is_file() {
            return None;
        }
        Some(host.parent()?.parent()?.parent()?.to_path_buf())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn worker_command(executable: &Path, temporary: &Path) -> Command {
    let mut command = Command::new(executable);
    command
        .arg("worker")
        .env_clear()
        .env("TMPDIR", temporary)
        .env("TMP", temporary)
        .env("TEMP", temporary)
        .env("LANG", "en_US.UTF-8");
    #[cfg(not(windows))]
    command.env("PATH", "/usr/bin:/bin");
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        command
            .env("PATH", PathBuf::from(&root).join("System32"))
            .env("SystemRoot", root);
    }
    // The worker is a console program; without this each job flashes a window.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub fn images_to_pdf(
    request: &filewirl_core::ImagePdfRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::ImagePdfCompleted, String> {
    execute(request, job, progress)
}

pub fn combine_images(
    request: &filewirl_core::CombineRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::CombineCompleted, String> {
    execute(request, job, progress)
}

pub fn split_image(
    request: &filewirl_core::SplitRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::SplitCompleted, String> {
    execute(request, job, progress)
}

pub fn run_file_tool(
    request: &filewirl_core::files::FileToolRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::files::FileToolCompleted, String> {
    execute(request, job, progress)
}

/// Describes a document, sheet, archive, audio or video file in the worker.
pub fn inspect_file(
    input: &Path,
    job: &ActiveJob,
) -> Result<filewirl_core::files::FileReport, String> {
    execute(
        &serde_json::json!({"protocol": 1, "operation": "file_inspect", "path": input}),
        job,
        |_, _, _| {},
    )
}

/// Part of a table, read in the worker with the chosen settings.
pub fn table_preview(
    input: &Path,
    options: &filewirl_core::files::FileToolOptions,
    view: &filewirl_core::files::TableView,
    job: &ActiveJob,
) -> Result<filewirl_core::files::TablePreview, String> {
    execute(
        &serde_json::json!({
            "protocol": 1, "operation": "table_preview", "path": input, "options": options,
            "first_row": view.first_row, "max_rows": view.max_rows,
            "max_columns": view.max_columns, "find": view.find,
            "column": view.column, "header": view.header,
        }),
        job,
        |_, _, _| {},
    )
}

/// A still picture, waveform and facts for one audio or video file.
pub fn media_preview(
    input: &Path,
    at: Option<f64>,
    waveform: bool,
    job: &ActiveJob,
) -> Result<filewirl_core::files::MediaPreview, String> {
    execute(
        &serde_json::json!({
            "protocol": 1, "operation": "media_preview", "path": input,
            "at": at, "waveform": waveform,
        }),
        job,
        |_, _, _| {},
    )
}

/// A worker failure with its machine-readable code, such as `password_required`.
pub struct WorkerError {
    pub code: Option<String>,
    pub message: String,
}
impl From<WorkerError> for String {
    fn from(error: WorkerError) -> Self {
        error.message
    }
}

pub fn inspect_pdf(
    input: &Path,
    password: Option<&str>,
    job: &ActiveJob,
) -> Result<filewirl_core::PdfDocumentInfo, WorkerError> {
    let mut request = filewirl_core::PdfToolRequest::new(
        filewirl_core::PdfToolOperation::PdfInspect,
        vec![input.to_owned()],
    );
    request.passwords = password.map(|p| vec![p.to_owned()]).unwrap_or_default();
    let mut result: filewirl_core::PdfInspection =
        execute_coded(&request, job, |_, _, _, _, _| {})?;
    result.documents.pop().ok_or_else(|| WorkerError {
        code: None,
        message: "The engine returned no PDF details.".into(),
    })
}

/// Draws page pictures of one PDF for previews.
pub fn render_pdf(
    input: &Path,
    password: Option<&str>,
    pages: Vec<u32>,
    max_edge: u32,
    job: &ActiveJob,
) -> Result<filewirl_core::PdfRendered, String> {
    let mut request = filewirl_core::PdfToolRequest::new(
        filewirl_core::PdfToolOperation::PdfRender,
        vec![input.to_owned()],
    );
    request.passwords = password.map(|p| vec![p.to_owned()]).unwrap_or_default();
    request.render = Some(filewirl_core::PdfRenderPages { pages, max_edge });
    execute(&request, job, |_, _, _| {})
}

pub fn edit_pdfs(
    request: &filewirl_core::PdfToolRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::PdfToolCompleted, String> {
    execute(request, job, progress)
}

pub fn inspect_pdf_edit(
    input: &Path,
    password: Option<&str>,
    job: &ActiveJob,
) -> Result<filewirl_core::PdfEditInfo, String> {
    let request = filewirl_core::PdfEditInspectRequest {
        protocol: 1,
        operation: filewirl_core::PdfEditOperation::PdfEditInspect,
        input: input.to_path_buf(),
        password: password.map(str::to_owned),
    };
    execute(&request, job, |_, _, _| {})
}

pub fn read_pdf_text(
    input: &Path,
    password: Option<&str>,
    page: Option<u32>,
    find: Option<filewirl_core::PdfTextFind>,
    job: &ActiveJob,
) -> Result<filewirl_core::PdfTextFound, String> {
    let request = filewirl_core::PdfEditTextRequest {
        protocol: 1,
        operation: filewirl_core::PdfEditOperation::PdfEditText,
        input: input.to_path_buf(),
        password: password.map(str::to_owned),
        page,
        find,
    };
    execute(&request, job, |_, _, _| {})
}

pub fn edit_pdf(
    request: &filewirl_core::PdfEditRequest,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::PdfEditCompleted, String> {
    execute(request, job, progress)
}

pub fn convert(
    input: &Path,
    format: Format,
    options: &Options,
    watermark_input: Option<&Path>,
    output_dir: Option<&Path>,
    job: &ActiveJob,
    progress: impl Fn(String),
) -> Result<Completed, String> {
    let request = filewirl_core::Request {
        protocol: 1,
        input: input.to_owned(),
        to: format,
        options: options.clone(),
        output_dir: output_dir.map(Path::to_owned),
        watermark_input: watermark_input.map(Path::to_owned),
    };
    execute(&request, job, |stage, _, _| progress(stage))
}

pub fn extract_frames(
    input: &Path,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u16>, Option<u16>),
) -> Result<filewirl_core::ExportedAnimationFrames, String> {
    execute_with_frames(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::ExtractFrames,
            input: input.to_owned(),
        },
        job,
        |stage, _, _, completed, total| progress(stage, completed, total),
    )
}

pub fn animation_info(
    input: &Path,
    job: &ActiveJob,
) -> Result<filewirl_core::AnimationInfo, String> {
    execute(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::AnimationInfo,
            input: input.to_owned(),
        },
        job,
        |_, _, _| {},
    )
}
pub fn extract_frame(
    input: &Path,
    index: u16,
    job: &ActiveJob,
    progress: impl Fn(String),
) -> Result<filewirl_core::ExtractedFrame, String> {
    execute(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::ExtractFrame { index },
            input: input.to_owned(),
        },
        job,
        |stage, _, _| progress(stage),
    )
}

pub fn metadata(
    input: &Path,
    job: &ActiveJob,
    progress: impl Fn(String),
) -> Result<filewirl_core::MetadataReport, String> {
    execute(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::Metadata,
            input: input.to_owned(),
        },
        job,
        |stage, _, _| progress(stage),
    )
}

#[derive(serde::Deserialize)]
struct WorkerPreview {
    png: String,
}
/// A PNG preview decoded by the worker, as base64.
pub fn preview(
    input: &Path,
    width: u16,
    height: u16,
    from: Option<filewirl_core::DetailPoint>,
    job: &ActiveJob,
) -> Result<String, String> {
    execute::<WorkerPreview>(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::Preview {
                width,
                height,
                from,
            },
            input: input.to_owned(),
        },
        job,
        |_, _, _| {},
    )
    .map(|p| p.png)
}

pub fn palette(
    input: &Path,
    colours: u8,
    job: &ActiveJob,
    progress: impl Fn(String),
) -> Result<filewirl_core::Palette, String> {
    execute(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::Palette { colours },
            input: input.to_owned(),
        },
        job,
        |stage, _, _| progress(stage),
    )
}

pub fn checksum(
    input: &Path,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<filewirl_core::ChecksumInfo, String> {
    execute(
        &filewirl_core::FileRequest {
            protocol: 1,
            operation: filewirl_core::FileOperation::Checksum,
            input: input.to_owned(),
        },
        job,
        progress,
    )
}

fn execute<T: serde::de::DeserializeOwned>(
    request: &impl serde::Serialize,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>),
) -> Result<T, String> {
    execute_with_frames(request, job, |stage, completed, total, _, _| {
        progress(stage, completed, total)
    })
}
fn execute_with_frames<T: serde::de::DeserializeOwned>(
    request: &impl serde::Serialize,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>, Option<u16>, Option<u16>),
) -> Result<T, String> {
    execute_coded(request, job, progress).map_err(String::from)
}
fn execute_coded<T: serde::de::DeserializeOwned>(
    request: &impl serde::Serialize,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>, Option<u16>, Option<u16>),
) -> Result<T, WorkerError> {
    let plain = |message: String| WorkerError {
        code: None,
        message,
    };
    if job.cancelled() {
        return Err(plain("Cancelled.".into()));
    }
    let executable = engine_candidates(&std::env::current_exe().map_err(|e| plain(e.to_string()))?)
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| plain("The bundled processing engine is missing.".into()))?;
    run_worker(&executable, request, job, progress)
}
fn run_worker<T: serde::de::DeserializeOwned>(
    executable: &Path,
    request: &impl serde::Serialize,
    job: &ActiveJob,
    progress: impl Fn(String, Option<u64>, Option<u64>, Option<u16>, Option<u16>),
) -> Result<T, WorkerError> {
    let plain = |message: String| WorkerError {
        code: None,
        message,
    };
    let mut command = worker_command(executable, &std::env::temp_dir());
    #[cfg(windows)]
    let cancel_file = Some(new_cancel_file(&std::env::temp_dir()));
    #[cfg(not(windows))]
    let cancel_file: Option<PathBuf> = None;
    if let Some(flag) = &cancel_file {
        command.env("FILEWIRL_CANCEL_FILE", flag);
    }
    let mut child = command
        .env("FILEWIRL_WORKER_SLOTS", job.slots().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| plain("The bundled processing engine could not start.".into()))?;
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut stdin = child.stdin.take().unwrap();
    let id = child.id();
    let flag = cancel_file.clone();
    job.workers
        .lock()
        .unwrap()
        .insert(id, Worker { child, cancel_file });
    if job.cancelled() {
        job.cancel();
    }
    let operation = (|| -> Result<T, WorkerError> {
        serde_json::to_writer(&mut stdin, &request).map_err(|e| plain(e.to_string()))?;
        stdin.flush().map_err(|e| plain(e.to_string()))?;
        drop(stdin);
        let mut line = Vec::new();
        let mut completed = None;
        let mut failure = None;
        loop {
            line.clear();
            let count = (&mut stdout)
                .take(MAX_REPLY_LINE + 1)
                .read_until(b'\n', &mut line)
                .map_err(|e| plain(e.to_string()))?;
            if count == 0 {
                break;
            }
            if count as u64 > MAX_REPLY_LINE {
                return Err(plain("The engine response exceeded its limit.".into()));
            }
            // A line cut off by a dying worker is not a reply.
            if line.pop() != Some(b'\n') {
                break;
            }
            let event: Event<T> = serde_json::from_slice(&line)
                .map_err(|_| plain("The engine returned an invalid response.".into()))?;
            if let Some(stage) = event.stage {
                progress(
                    stage,
                    event.completed_bytes,
                    event.total_bytes,
                    event.completed_frames,
                    event.total_frames,
                );
            }
            if event.event == "completed" {
                completed = event.result;
            }
            if event.event == "failed" {
                failure = Some((event.error, event.message));
            }
        }
        let mut worker = job
            .take(id)
            .ok_or_else(|| plain("The processing engine stopped unexpectedly.".into()))?;
        let status = worker.child.wait().map_err(|e| plain(e.to_string()))?;
        if status.success() {
            completed.ok_or_else(|| plain("The engine returned no validated result.".into()))
        } else {
            Err(match failure {
                Some((code, Some(message))) => WorkerError { code, message },
                Some((code, None)) => WorkerError {
                    code,
                    message: "The file could not be processed.".into(),
                },
                None if job.cancelled() => plain("Cancelled.".into()),
                None if filewirl_core::ran_out_of_memory(status) => {
                    plain(filewirl_core::Error::OutOfMemory.to_string())
                }
                None => plain("The file could not be processed.".into()),
            })
        }
    })();
    // Protocol/I/O failures must not orphan a worker or retain its processing lease.
    if let Some(mut worker) = job.take(id) {
        let _ = worker.child.kill();
        let _ = worker.child.wait();
    }
    if let Some(flag) = flag {
        let _ = std::fs::remove_file(flag);
    }
    operation
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A batch runs several workers under one job; each must reap its own.
    #[cfg(unix)]
    #[test]
    fn cancelling_stops_every_running_worker() {
        // Shells start background jobs with SIGINT ignored, and children inherit
        // that. The real engine installs its own handler; this stand-in can't.
        unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) };
        let folder = tempfile::tempdir().unwrap();
        let engine = fake_engine(folder.path(), "exec sleep 30");
        let job = ActiveJob::default();
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| run_worker::<u8>(&engine, &1, &job, |_, _, _, _, _| {}));
            }
            while job.workers.lock().unwrap().len() < 3 {
                std::thread::yield_now();
            }
            job.cancel();
        });
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }
    #[cfg(unix)]
    fn fake_engine(folder: &Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let engine = folder.join("engine");
        std::fs::write(&engine, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o700)).unwrap();
        // Another test thread may fork while the file is still open for writing, and
        // Linux then refuses to execute it (ETXTBSY) until that child has exec'd.
        // Wait until the script can be started so the test never races on that.
        for _ in 0..200 {
            let probe = std::process::Command::new(&engine)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(|mut child| {
                    let _ = child.kill();
                    let _ = child.wait();
                });
            match probe {
                Err(error) if error.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                _ => break,
            }
        }
        engine
    }
    #[cfg(unix)]
    #[test]
    fn parallel_workers_each_finish_their_own_process() {
        let folder = tempfile::tempdir().unwrap();
        let engine = fake_engine(
            folder.path(),
            "cat >/dev/null\nsleep 0.3\necho '{\"event\":\"completed\",\"result\":1}'",
        );
        let job = ActiveJob::default();
        let results: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| run_worker::<u8>(&engine, &1, &job, |_, _, _, _, _| {})))
                .collect();
            workers.into_iter().map(|w| w.join()).collect()
        });
        for result in results {
            assert_eq!(
                result.expect("worker panicked").map_err(String::from),
                Ok(1)
            );
        }
    }
    #[cfg(unix)]
    #[test]
    fn large_previews_and_long_progress_are_not_refused() {
        let folder = tempfile::tempdir().unwrap();
        let engine = fake_engine(
            folder.path(),
            "cat >/dev/null\ni=0; while [ $i -lt 9000 ]; do echo '{\"event\":\"stage\",\"stage\":\"hashing\"}'; i=$((i+1)); done\nprintf '{\"event\":\"completed\",\"result\":\"'; head -c 3000000 /dev/zero | tr '\\0' a; echo '\"}'",
        );
        let job = ActiveJob::default();
        let result = run_worker::<String>(&engine, &1, &job, |_, _, _, _, _| {});
        assert_eq!(result.map(|s| s.len()).map_err(String::from), Ok(3_000_000));
    }
    #[test]
    fn worker_keeps_the_parent_temporary_directory_for_shared_admission() {
        let command = worker_command(Path::new("filewirl-engine"), Path::new("job-temp"));
        let values: std::collections::HashMap<_, _> = command.get_envs().collect();
        for key in ["TMPDIR", "TMP", "TEMP"] {
            assert_eq!(
                values[std::ffi::OsStr::new(key)],
                Some(std::ffi::OsStr::new("job-temp"))
            );
        }
        assert!(!values.contains_key(std::ffi::OsStr::new("HOME")));
    }
    #[test]
    fn adjacent_worker_uses_the_platform_executable_name() {
        let executable = Path::new("workspace").join("filewirl-studio");
        let paths = engine_candidates(&executable);
        let name = if cfg!(windows) {
            "filewirl-engine.exe"
        } else {
            "filewirl-engine"
        };
        assert_eq!(paths, vec![Path::new("workspace").join(name)]);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn embedded_studio_uses_only_its_outer_bundle_worker() {
        let paths = engine_candidates(Path::new(
            "/Applications/Filewirl.app/Contents/Resources/Filewirl Studio.app/Contents/MacOS/filewirl-studio",
        ));
        assert_eq!(paths.len(), 2);
        assert_eq!(
            paths[1],
            PathBuf::from("/Applications/Filewirl.app/Contents/MacOS/filewirl-engine")
        );
        assert_eq!(
            engine_candidates(Path::new("/tmp/unrelated/filewirl-studio")).len(),
            1
        );
    }
    #[test]
    fn every_worker_gets_its_own_cancellation_file() {
        let first = new_cancel_file(Path::new("job-temp"));
        assert_ne!(first, new_cancel_file(Path::new("job-temp")));
        assert_eq!(first.parent(), Some(Path::new("job-temp")));
    }
    #[test]
    fn cancellation_prevents_spawn() {
        let job = ActiveJob::default();
        job.cancel();
        assert!(
            convert(
                Path::new("missing.png"),
                Format::Png,
                &Options::default(),
                None,
                None,
                &job,
                |_| {}
            )
            .is_err()
        );
        assert!(job.workers.lock().unwrap().is_empty());
    }
}
