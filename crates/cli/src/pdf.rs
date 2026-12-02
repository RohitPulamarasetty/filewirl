//! Optional PDF engine adapter. Paths and commands never come from a renderer.
use filewirl_core::{
    Cancellation, PdfBox, PdfInfo, PdfPageGeometry, PdfPageRef, PdfRequest, PdfResult,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::SystemTime,
};

#[cfg(unix)]
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const MAX_FILE: u64 = 128 * 1024 * 1024;
const MAX_TOTAL: u64 = 256 * 1024 * 1024;
const MAX_PAGES: usize = 1000;
#[cfg(unix)]
const MAX_JSON: usize = 4 * 1024 * 1024;
const SOURCE_REGISTRY: &str = include_str!("../../../assets/engines/qpdf-sources.json");

#[derive(Debug)]
struct Failure {
    code: &'static str,
    message: &'static str,
}
type Result<T> = std::result::Result<T, Failure>;
fn fail(code: &'static str, message: &'static str) -> Failure {
    Failure { code, message }
}
fn io_error(_: std::io::Error) -> Failure {
    fail("file_access", "A required file could not be accessed.")
}
fn check(cancel: &Cancellation) -> Result<()> {
    cancel
        .check()
        .map_err(|_| fail("cancelled", "This operation was cancelled."))
}
fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut file = open_regular(path)?;
    if file.metadata().map_err(io_error)?.len() > limit {
        return Err(fail("resource_limit", "The file exceeds its read limit."));
    }
    let mut result = Vec::new();
    std::io::Read::by_ref(&mut file)
        .take(limit + 1)
        .read_to_end(&mut result)
        .map_err(io_error)?;
    if result.len() as u64 > limit {
        return Err(fail("resource_limit", "The file exceeds its read limit."));
    }
    Ok(result)
}
fn open_regular(path: &Path) -> Result<File> {
    if !path.symlink_metadata().map_err(io_error)?.is_file() {
        return Err(fail("invalid_input", "Choose a regular file."));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    let file = options.open(path).map_err(io_error)?;
    if !file.metadata().map_err(io_error)?.is_file() {
        return Err(fail("invalid_input", "Choose a regular file."));
    }
    Ok(file)
}

struct Engine {
    qpdf: PathBuf,
    validator: PathBuf,
}
impl Engine {
    fn installed(cancel: &Cancellation) -> Result<Self> {
        if !cfg!(target_os = "macos") {
            return Err(fail(
                "engine_unavailable",
                "PDF tools are not available in this platform build.",
            ));
        }
        let expected = option_env!("FILEWIRL_PDF_MANIFEST_SHA").ok_or_else(|| {
            fail(
                "engine_unavailable",
                "Build with the optional PDF engine to use these tools.",
            )
        })?;
        let executable = std::env::current_exe().map_err(io_error)?;
        let directory = executable.parent().ok_or_else(|| {
            fail(
                "engine_unavailable",
                "The bundled PDF engine is unavailable.",
            )
        })?;
        let root = directory.join("../Resources/Engines/qpdf");
        if root
            .symlink_metadata()
            .map_err(io_error)?
            .file_type()
            .is_symlink()
        {
            return Err(fail(
                "engine_integrity",
                "The PDF engine location is invalid.",
            ));
        }
        let manifest_path = root.join("pack.json");
        let manifest_bytes = read_regular(&manifest_path, 65_536)?;
        let actual: String = Sha256::digest(&manifest_bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual != expected {
            return Err(fail("engine_integrity", "The PDF engine manifest changed."));
        }
        let manifest: Value = serde_json::from_slice(&manifest_bytes)
            .map_err(|_| fail("engine_integrity", "The PDF engine manifest is invalid."))?;
        let sources: Value = serde_json::from_str(SOURCE_REGISTRY).unwrap();
        if manifest["sources"] != sources
            || manifest["schema"] != 1
            || manifest["engine"] != "qpdf"
            || manifest["version"] != "12.4.2"
        {
            return Err(fail(
                "engine_integrity",
                "The PDF engine inventory changed.",
            ));
        }
        let files = manifest["files"]
            .as_object()
            .ok_or_else(|| fail("engine_integrity", "The PDF engine inventory is missing."))?;
        if files.len() > 16 {
            return Err(fail(
                "engine_integrity",
                "The PDF engine inventory is invalid.",
            ));
        }
        for (name, expected) in files {
            check(cancel)?;
            let allowed = name == "bin/qpdf"
                || name == "lib/libqpdf.30.dylib"
                || name.strip_prefix("notices/").is_some_and(|p| {
                    !p.is_empty() && !p.contains(['/', '\\']) && p != "." && p != ".."
                });
            if !allowed {
                return Err(fail(
                    "engine_integrity",
                    "The PDF engine inventory is invalid.",
                ));
            }
            let path = root.join(name);
            if !path.symlink_metadata().map_err(io_error)?.is_file()
                || path.metadata().map_err(io_error)?.len() > 16 * 1024 * 1024
            {
                return Err(fail("engine_integrity", "A PDF engine file is invalid."));
            }
            if expected.as_str()
                != Some(&filewirl_core::checksum(&path, cancel).map_err(|_| {
                    fail("engine_integrity", "The PDF engine could not be verified.")
                })?)
            {
                return Err(fail("engine_integrity", "A PDF engine file changed."));
            }
        }
        let validator = directory.join("filewirl-pdf-check");
        if !validator.symlink_metadata().map_err(io_error)?.is_file() {
            return Err(fail(
                "engine_unavailable",
                "The native PDF validator is missing.",
            ));
        }
        Ok(Self {
            qpdf: root.join("bin/qpdf"),
            validator,
        })
    }
}

#[cfg(unix)]
struct Running(Child);
#[cfg(unix)]
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn nonblocking(pipe: &impl std::os::fd::AsRawFd) -> Result<()> {
    let fd = pipe.as_raw_fd();
    // This is our newly created pipe; no other reader can change its flags.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
            return Err(io_error(std::io::Error::last_os_error()));
        }
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn resident_bytes(pid: u32) -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    let length = std::mem::size_of::<libc::proc_taskinfo>();
    // The child is unreaped while this is called, so this PID cannot be reused.
    let read = unsafe {
        libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            length as i32,
        )
    };
    (read as usize == length).then(|| unsafe { info.assume_init().pti_resident_size })
}
#[cfg(all(unix, not(target_os = "macos")))]
fn resident_bytes(_: u32) -> Option<u64> {
    None
}

#[cfg(unix)]
fn drain(pipe: &mut impl Read, bytes: &mut Vec<u8>, limit: usize) -> Result<bool> {
    let mut buffer = [0; 8192];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => return Ok(true),
            Ok(count) => {
                if bytes.len() + count > limit {
                    return Err(fail(
                        "resource_limit",
                        "The PDF engine response exceeded its limit.",
                    ));
                }
                bytes.extend_from_slice(&buffer[..count]);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(false),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(io_error(error)),
        }
    }
}

#[cfg(unix)]
fn run(program: &Path, arguments: &[std::ffi::OsString], cancel: &Cancellation) -> Result<Vec<u8>> {
    run_started(program, arguments, cancel, || {})
}
#[cfg(unix)]
fn run_started(
    program: &Path,
    arguments: &[std::ffi::OsString],
    cancel: &Cancellation,
    started: impl FnOnce(),
) -> Result<Vec<u8>> {
    use std::os::unix::process::CommandExt;
    check(cancel)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env_clear()
        .env("LANG", "en_US.UTF-8")
        .env("PATH", "/usr/bin:/bin")
        .env("OPENSSL_CONF", "/dev/null")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Only async-signal-safe resource syscalls run between fork and exec.
    unsafe {
        command.pre_exec(|| {
            for (resource, maximum) in [
                (libc::RLIMIT_CPU, 30),
                (libc::RLIMIT_FSIZE, MAX_FILE),
                (libc::RLIMIT_NOFILE, 128),
            ] {
                let limit = libc::rlimit {
                    rlim_cur: maximum,
                    rlim_max: maximum,
                };
                if libc::setrlimit(resource, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    let mut running = Running(
        command
            .spawn()
            .map_err(|_| fail("engine_start", "The bundled PDF engine could not start."))?,
    );
    started();
    let mut stdout = running.0.stdout.take().unwrap();
    let mut stderr = running.0.stderr.take().unwrap();
    nonblocking(&stdout)?;
    nonblocking(&stderr)?;
    let started = Instant::now();
    let mut output = Vec::new();
    let mut errors = Vec::new();
    let mut stdout_done = false;
    let mut stderr_done = false;
    let mut status = None;
    loop {
        check(cancel)?;
        if started.elapsed() > Duration::from_secs(45)
            || (status.is_none()
                && resident_bytes(running.0.id()).is_some_and(|bytes| bytes > 512 * 1024 * 1024))
        {
            return Err(fail(
                "resource_limit",
                "The PDF exceeded its processing limits.",
            ));
        }
        if !stdout_done {
            stdout_done = drain(&mut stdout, &mut output, MAX_JSON)?;
        }
        if !stderr_done {
            stderr_done = drain(&mut stderr, &mut errors, 65_536)?;
        }
        if status.is_none() {
            status = running.0.try_wait().map_err(io_error)?;
        }
        if let Some(status) = status
            && stdout_done
            && stderr_done
        {
            return if status.success() {
                Ok(output)
            } else {
                Err(fail(
                    "invalid_pdf",
                    "The PDF could not be processed without errors or warnings.",
                ))
            };
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
#[cfg(not(unix))]
fn run(_: &Path, _: &[std::ffi::OsString], _: &Cancellation) -> Result<Vec<u8>> {
    Err(fail(
        "engine_unavailable",
        "PDF processing is not available in this platform build.",
    ))
}

#[cfg(not(unix))]
fn run_started(
    program: &Path,
    arguments: &[std::ffi::OsString],
    cancel: &Cancellation,
    _: impl FnOnce(),
) -> Result<Vec<u8>> {
    run(program, arguments, cancel)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeInfo {
    schema: u8,
    pages: Vec<PdfPageGeometry>,
    metadata: std::collections::BTreeMap<String, String>,
}
fn native_info(engine: &Engine, path: &Path, cancel: &Cancellation) -> Result<NativeInfo> {
    let raw = run(
        &engine.validator,
        &["inspect".into(), path.as_os_str().to_owned()],
        cancel,
    )?;
    let info: NativeInfo = serde_json::from_slice(&raw).map_err(|_| {
        fail(
            "output_validation",
            "The native PDF validator returned an invalid result.",
        )
    })?;
    if info.schema != 1
        || info.pages.is_empty()
        || info.pages.len() > MAX_PAGES
        || info.pages.iter().any(|p| {
            !p.width.is_finite()
                || !p.height.is_finite()
                || !p.x.is_finite()
                || !p.y.is_finite()
                || p.width <= 0.0
                || p.height <= 0.0
                || p.width > 14400.0
                || p.height > 14400.0
                || [&p.crop, &p.bleed, &p.trim, &p.art]
                    .iter()
                    .any(|b| !valid_box(b))
                || p.rotation >= 360
                || p.rotation % 90 != 0
        })
    {
        return Err(fail(
            "output_validation",
            "The PDF page geometry could not be validated.",
        ));
    }
    Ok(info)
}

fn unsupported(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.iter().any(|(key, value)| {
            matches!(
                key.as_str(),
                "/AcroForm"
                    | "/XFA"
                    | "/ByteRange"
                    | "/OpenAction"
                    | "/AA"
                    | "/JavaScript"
                    | "/JS"
                    | "/EmbeddedFiles"
                    | "/RichMedia"
                    | "/Collection"
                    | "/StructTreeRoot"
                    | "/Outlines"
                    | "/OCProperties"
                    | "/OutputIntents"
                    | "/Threads"
                    | "/Ref"
                    | "/F"
                    | "/AF"
            ) || (key == "/Annots" && value.as_array().is_none_or(|items| !items.is_empty()))
                || unsupported(value)
        }),
        Value::Array(items) => items.iter().any(unsupported),
        Value::String(name) => matches!(
            name.as_str(),
            "/Sig"
                | "/JavaScript"
                | "/Launch"
                | "/SubmitForm"
                | "/ImportData"
                | "/URI"
                | "/GoToR"
                | "/GoToE"
        ),
        _ => false,
    }
}
fn qpdf_job(input: &Path) -> Result<Value> {
    let input = input.to_str().ok_or_else(|| {
        fail(
            "invalid_input",
            "The temporary file location cannot be represented by the PDF engine.",
        )
    })?;
    Ok(json!({"inputFile":input, "suppressRecovery":"", "global": {
        "parserMaxContainerSize":"100000", "parserMaxContainerSizeDamaged":"1000",
        "parserMaxErrors":"20", "parserMaxNesting":"100", "maxStreamFilters":"10"
    }}))
}
fn run_qpdf(
    engine: &Engine,
    job: &Value,
    directory: &Path,
    cancel: &Cancellation,
    started: Option<&dyn Fn()>,
) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(job)
        .map_err(|_| fail("invalid_options", "The PDF job could not be encoded."))?;
    if bytes.len() > 256 * 1024 {
        return Err(fail(
            "resource_limit",
            "The PDF selection exceeds its request limit.",
        ));
    }
    let mut job_file = tempfile::Builder::new()
        .prefix("job-")
        .suffix(".json")
        .tempfile_in(directory)
        .map_err(io_error)?;
    job_file.write_all(&bytes).map_err(io_error)?;
    let mut argument = std::ffi::OsString::from("--job-json-file=");
    argument.push(job_file.path());
    run_started(&engine.qpdf, &[argument], cancel, || {
        if let Some(started) = started {
            started();
        }
    })
}
fn inspect_copy(engine: &Engine, path: &Path, cancel: &Cancellation) -> Result<NativeInfo> {
    let directory = path
        .parent()
        .ok_or_else(|| fail("invalid_input", "The PDF workspace is unavailable."))?;
    let mut job = qpdf_job(path)?;
    job["check"] = json!("");
    run_qpdf(engine, &job, directory, cancel, None)?;
    job.as_object_mut().unwrap().remove("check");
    job["json"] = json!("2");
    job["jsonStreamData"] = json!("none");
    let raw = run_qpdf(engine, &job, directory, cancel, None)?;
    let document: Value = serde_json::from_slice(&raw)
        .map_err(|_| fail("invalid_pdf", "The PDF structure could not be read."))?;
    if document["version"] != 2
        || document["encrypt"]["encrypted"] != false
        || document["acroform"]["hasacroform"] != false
    {
        return Err(fail(
            "unsupported_pdf",
            "Encrypted PDFs and forms are not supported by these page tools yet.",
        ));
    }
    if unsupported(&document["qpdf"])
        || document["attachments"]
            .as_object()
            .is_none_or(|items| !items.is_empty())
        || document["outlines"]
            .as_array()
            .is_none_or(|items| !items.is_empty())
    {
        return Err(fail(
            "unsupported_pdf",
            "This PDF contains signatures, annotations, bookmarks, layers or advanced document structures these tools do not preserve yet.",
        ));
    }
    let info = native_info(engine, path, cancel)?;
    if document["pages"].as_array().map(Vec::len) != Some(info.pages.len()) {
        return Err(fail(
            "invalid_pdf",
            "The PDF page count could not be independently validated.",
        ));
    }
    Ok(info)
}

struct Source {
    path: PathBuf,
    file: File,
    bytes: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64),
}
impl Source {
    fn open(path: &Path) -> Result<Self> {
        let path = path.canonicalize().map_err(io_error)?;
        if path.to_str().is_none() {
            return Err(fail(
                "invalid_input",
                "This file location cannot be represented by the local protocol.",
            ));
        }
        let file = open_regular(&path)?;
        let metadata = file.metadata().map_err(io_error)?;
        if metadata.len() == 0 || metadata.len() > MAX_FILE {
            return Err(fail(
                "resource_limit",
                "Choose PDFs no larger than 128 MiB each.",
            ));
        }
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (metadata.dev(), metadata.ino())
        };
        Ok(Self {
            path,
            file,
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
            #[cfg(unix)]
            identity,
        })
    }
    fn verify(&self) -> Result<()> {
        for metadata in [
            self.file.metadata().map_err(io_error)?,
            fs::metadata(&self.path).map_err(io_error)?,
        ] {
            if metadata.len() != self.bytes || metadata.modified().ok() != self.modified {
                return Err(fail(
                    "input_changed",
                    "A source changed during processing. No PDF was saved.",
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if (metadata.dev(), metadata.ino()) != self.identity {
                    return Err(fail(
                        "input_changed",
                        "A source changed during processing. No PDF was saved.",
                    ));
                }
            }
        }
        Ok(())
    }
    fn copy_to(&mut self, path: &Path, cancel: &Cancellation) -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut out = options.open(path).map_err(io_error)?;
        let mut buffer = [0; 65_536];
        let mut total = 0;
        loop {
            check(cancel)?;
            let count = self.file.read(&mut buffer).map_err(io_error)?;
            if count == 0 {
                break;
            }
            total += count as u64;
            if total > self.bytes {
                return Err(fail(
                    "input_changed",
                    "A source changed while it was copied. No PDF was saved.",
                ));
            }
            out.write_all(&buffer[..count]).map_err(io_error)?;
        }
        if total != self.bytes {
            return Err(fail(
                "input_changed",
                "A source changed while it was copied. No PDF was saved.",
            ));
        }
        self.verify()
    }
}
fn valid_box(b: &PdfBox) -> bool {
    b.x.is_finite()
        && b.y.is_finite()
        && b.x.abs() <= 1_000_000.0
        && b.y.abs() <= 1_000_000.0
        && b.width.is_finite()
        && b.height.is_finite()
        && b.width > 0.0
        && b.height > 0.0
        && b.width <= 14400.0
        && b.height <= 14400.0
}
fn same_box(a: &PdfBox, b: &PdfBox) -> bool {
    (a.x - b.x).abs() < 0.01
        && (a.y - b.y).abs() < 0.01
        && (a.width - b.width).abs() < 0.01
        && (a.height - b.height).abs() < 0.01
}
fn same_geometry(a: &PdfPageGeometry, b: &PdfPageGeometry) -> bool {
    (a.x - b.x).abs() < 0.01
        && (a.y - b.y).abs() < 0.01
        && (a.width - b.width).abs() < 0.01
        && (a.height - b.height).abs() < 0.01
        && same_box(&a.crop, &b.crop)
        && same_box(&a.bleed, &b.bleed)
        && same_box(&a.trim, &b.trim)
        && same_box(&a.art, &b.art)
        && a.rotation == b.rotation
}
fn commit(
    mut stage: tempfile::NamedTempFile,
    original: &Path,
    cancel: &Cancellation,
) -> Result<PathBuf> {
    stage.as_file().sync_all().map_err(io_error)?;
    let directory = original
        .parent()
        .ok_or_else(|| fail("invalid_input", "The source location is invalid."))?;
    let stem = original
        .file_stem()
        .ok_or_else(|| fail("invalid_input", "The source needs a filename."))?;
    for attempt in 0..10_000 {
        check(cancel)?;
        let mut name = stem.to_os_string();
        if attempt > 0 {
            name.push(format!("-{attempt}"));
        }
        name.push(".pdf");
        let path = directory.join(name);
        match stage.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(error)
                if error.error.kind() == std::io::ErrorKind::AlreadyExists
                    || path.symlink_metadata().is_ok() =>
            {
                stage = error.file
            }
            Err(error) => return Err(io_error(error.error)),
        }
    }
    Err(fail(
        "output_collision",
        "No safe output name is available.",
    ))
}

fn validate_request(request: &PdfRequest) -> Result<()> {
    if request.protocol() != 1 {
        return Err(fail("protocol_version", "Unsupported worker protocol."));
    }
    match request {
        PdfRequest::PdfInspect { .. } | PdfRequest::PdfCapabilities { .. } => {}
        PdfRequest::PdfAssemble { inputs, pages, .. } => {
            if inputs.is_empty()
                || inputs.len() > 20
                || pages.as_ref().is_some_and(|pages| {
                    pages.is_empty()
                        || pages.len() > MAX_PAGES
                        || pages.iter().any(|p| {
                            p.input as usize >= inputs.len()
                                || p.page == 0
                                || p.page as usize > MAX_PAGES
                        })
                })
            {
                return Err(fail(
                    "invalid_options",
                    "Choose 1–20 PDFs and 1–1,000 valid page references.",
                ));
            }
        }
        PdfRequest::PdfRotate { pages, degrees, .. } => {
            if ![90, 180, 270].contains(degrees)
                || pages.as_ref().is_some_and(|pages| {
                    pages.is_empty()
                        || pages.len() > MAX_PAGES
                        || pages.iter().any(|p| *p == 0 || *p as usize > MAX_PAGES)
                        || pages.iter().collect::<std::collections::HashSet<_>>().len()
                            != pages.len()
                })
            {
                return Err(fail(
                    "invalid_options",
                    "Choose unique pages and a rotation of 90, 180 or 270 degrees.",
                ));
            }
        }
    }
    Ok(())
}
fn execute(request: &PdfRequest, cancel: &Cancellation, progress: impl Fn(&str)) -> Result<Value> {
    validate_request(request)?;
    if matches!(request, PdfRequest::PdfCapabilities { .. }) {
        return Ok(capabilities(cancel));
    }
    let engine = Engine::installed(cancel)?;
    let paths = match request {
        PdfRequest::PdfInspect { input, .. } | PdfRequest::PdfRotate { input, .. } => {
            vec![input.clone()]
        }
        PdfRequest::PdfAssemble { inputs, .. } => inputs.clone(),
        PdfRequest::PdfCapabilities { .. } => unreachable!(),
    };
    progress("reading");
    let mut sources = paths
        .iter()
        .map(|p| Source::open(p))
        .collect::<Result<Vec<_>>>()?;
    if sources.iter().map(|s| s.bytes).sum::<u64>() > MAX_TOTAL {
        return Err(fail(
            "resource_limit",
            "Choose no more than 256 MiB of PDFs per job.",
        ));
    }
    let primary = match request {
        PdfRequest::PdfAssemble {
            pages: Some(pages), ..
        } => pages[0].input as usize,
        _ => 0,
    };
    let directory = sources[primary]
        .path
        .parent()
        .ok_or_else(|| fail("invalid_input", "The source location is invalid."))?;
    // Inspection needs no write access to the source directory.
    let workspace = if matches!(request, PdfRequest::PdfInspect { .. }) {
        tempfile::Builder::new()
            .prefix("filewirl-pdf-")
            .tempdir()
            .map_err(io_error)?
    } else {
        tempfile::Builder::new()
            .prefix(".filewirl-pdf-")
            .tempdir_in(directory)
            .map_err(io_error)?
    };
    let mut copies = Vec::new();
    let mut infos = Vec::new();
    for (index, source) in sources.iter_mut().enumerate() {
        let copy = workspace.path().join(format!("input-{index}.pdf"));
        source.copy_to(&copy, cancel)?;
        let info = inspect_copy(&engine, &copy, cancel)?;
        copies.push(copy);
        infos.push(info);
    }
    if matches!(request, PdfRequest::PdfInspect { .. }) {
        sources[0].verify()?;
        let info = infos.remove(0);
        return Ok(serde_json::to_value(PdfInfo {
            pages: info.pages,
            metadata: info.metadata,
            bytes: sources[0].bytes,
        })
        .unwrap());
    }
    let mut expected: Vec<PdfPageGeometry>;
    let mut job = qpdf_job(&copies[primary])?;
    match request {
        PdfRequest::PdfAssemble { pages, .. } => {
            let all;
            let pages = if let Some(pages) = pages {
                pages
            } else {
                if infos.iter().map(|i| i.pages.len()).sum::<usize>() > MAX_PAGES {
                    return Err(fail(
                        "resource_limit",
                        "Choose no more than 1,000 output pages.",
                    ));
                }
                all = infos
                    .iter()
                    .enumerate()
                    .flat_map(|(input, info)| {
                        (1..=info.pages.len()).map(move |page| PdfPageRef {
                            input: input as u16,
                            page: page as u32,
                        })
                    })
                    .collect::<Vec<_>>();
                &all
            };
            expected = Vec::new();
            let mut selected = Vec::new();
            for page in pages {
                let input = page.input as usize;
                let geometry = infos[input]
                    .pages
                    .get(page.page as usize - 1)
                    .ok_or_else(|| fail("invalid_options", "A selected page does not exist."))?;
                expected.push(geometry.clone());
                selected.push(json!({"file":copies[input],"range":page.page.to_string()}));
            }
            job["pages"] = json!(selected);
        }
        PdfRequest::PdfRotate { pages, degrees, .. } => {
            expected = infos[0].pages.clone();
            let all;
            let pages = if let Some(pages) = pages {
                pages
            } else {
                all = (1..=expected.len() as u32).collect::<Vec<_>>();
                &all
            };
            for page in pages {
                let geometry = expected
                    .get_mut(*page as usize - 1)
                    .ok_or_else(|| fail("invalid_options", "A selected page does not exist."))?;
                geometry.rotation = (geometry.rotation + degrees) % 360;
            }
            job["rotate"] = json!([format!(
                "+{}:{}",
                degrees,
                pages
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )]);
        }
        PdfRequest::PdfInspect { .. } | PdfRequest::PdfCapabilities { .. } => unreachable!(),
    }
    check(cancel)?;
    let stage = tempfile::Builder::new()
        .prefix("output-")
        .suffix(".part")
        .tempfile_in(workspace.path())
        .map_err(io_error)?;
    job["outputFile"] = json!(stage.path());
    run_qpdf(
        &engine,
        &job,
        workspace.path(),
        cancel,
        Some(&|| progress("processing")),
    )?;
    progress("validating");
    let actual = inspect_copy(&engine, stage.path(), cancel)?;
    if expected.len() != actual.pages.len()
        || expected
            .iter()
            .zip(&actual.pages)
            .any(|(a, b)| !same_geometry(a, b))
        || infos[primary].metadata != actual.metadata
    {
        return Err(fail(
            "output_validation",
            "The completed PDF did not preserve its expected pages and metadata.",
        ));
    }
    for source in &sources {
        source.verify()?;
    }
    check(cancel)?;
    let output_bytes = stage.as_file().metadata().map_err(io_error)?.len();
    if output_bytes == 0 || output_bytes > MAX_FILE {
        return Err(fail(
            "resource_limit",
            "The PDF output exceeded its size limit.",
        ));
    }
    progress("committing");
    let output = commit(stage, &sources[primary].path, cancel)?;
    Ok(serde_json::to_value(PdfResult {
        output,
        output_bytes,
        pages: expected.len(),
    })
    .unwrap())
}

pub(crate) fn capabilities(cancel: &Cancellation) -> Value {
    json!({"installed": Engine::installed(cancel).is_ok(), "engine":"qpdf", "version":"12.4.2", "operations":["inspect","assemble","rotate"], "max_pages": MAX_PAGES, "max_file_bytes": MAX_FILE})
}
pub(crate) fn worker(bytes: &[u8], cancel: &Cancellation) -> ExitCode {
    let request: PdfRequest = match serde_json::from_slice(bytes) {
        Ok(request) => request,
        Err(_) => {
            crate::emit(
                &json!({"protocol":1,"event":"failed","error":"invalid_request","message":"Expected a typed PDF request."}),
            );
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = validate_request(&request) {
        crate::emit(
            &json!({"protocol":1,"event":"failed","error":error.code,"message":error.message}),
        );
        return ExitCode::FAILURE;
    }
    if matches!(request, PdfRequest::PdfCapabilities { .. }) {
        crate::emit(&json!({"protocol":1,"event":"completed","result":capabilities(cancel)}));
        return ExitCode::SUCCESS;
    }
    crate::emit(&json!({"protocol":1,"event":"stage","stage":"waiting"}));
    let _lease = match crate::worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => {
            crate::emit(
                &json!({"protocol":1,"event":"failed","error":error.code(),"message":crate::safe_message(error)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match execute(&request, cancel, |stage| {
        crate::emit(&json!({"protocol":1,"event":"stage","stage":stage}))
    }) {
        Ok(result) => {
            crate::emit(&json!({"protocol":1,"event":"completed","result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => {
            crate::emit(
                &json!({"protocol":1,"event":"failed","error":error.code,"message":error.message}),
            );
            ExitCode::FAILURE
        }
    }
}

#[derive(clap::Subcommand)]
pub(crate) enum Cli {
    /// Inspect a basic, unencrypted PDF with independent native validation.
    Inspect { input: PathBuf },
    /// Merge basic PDFs in the supplied order, preserving the first title/metadata.
    Merge {
        #[arg(required = true, num_args = 2..=20)]
        input: Vec<PathBuf>,
    },
    /// Extract or reorder pages; for example --pages 3,1-2.
    Select {
        input: PathBuf,
        #[arg(long)]
        pages: String,
    },
    /// Rotate selected pages clockwise in a separate copy.
    Rotate {
        input: PathBuf,
        #[arg(long)]
        degrees: u16,
        #[arg(long)]
        pages: Option<String>,
    },
}
fn page_range(text: &str) -> Result<Vec<u32>> {
    let mut pages = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        let (first, last) = if let Some((first, last)) = part.split_once('-') {
            (first.trim(), last.trim())
        } else {
            (part, part)
        };
        if first.is_empty()
            || last.is_empty()
            || !first
                .bytes()
                .chain(last.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return Err(fail(
                "invalid_options",
                "Use page numbers and ascending ranges, such as 3,1-2.",
            ));
        }
        let first: u32 = first
            .parse()
            .map_err(|_| fail("invalid_options", "The page selection is invalid."))?;
        let last: u32 = last
            .parse()
            .map_err(|_| fail("invalid_options", "The page selection is invalid."))?;
        if first == 0
            || first > last
            || last as usize > MAX_PAGES
            || pages.len() + (last - first + 1) as usize > MAX_PAGES
        {
            return Err(fail(
                "invalid_options",
                "Choose between 1 and 1,000 valid pages.",
            ));
        }
        pages.extend(first..=last);
    }
    Ok(pages)
}
pub(crate) fn command(command: Cli, cancel: &Cancellation) -> ExitCode {
    let request: Result<PdfRequest> = (|| {
        Ok(match command {
            Cli::Inspect { input } => PdfRequest::PdfInspect { protocol: 1, input },
            Cli::Merge { input } => PdfRequest::PdfAssemble {
                protocol: 1,
                inputs: input,
                pages: None,
            },
            Cli::Select { input, pages } => PdfRequest::PdfAssemble {
                protocol: 1,
                inputs: vec![input],
                pages: Some(
                    page_range(&pages)?
                        .into_iter()
                        .map(|page| PdfPageRef { input: 0, page })
                        .collect(),
                ),
            },
            Cli::Rotate {
                input,
                degrees,
                pages,
            } => PdfRequest::PdfRotate {
                protocol: 1,
                input,
                degrees,
                pages: pages.map(|text| page_range(&text)).transpose()?,
            },
        })
    })();
    let request = match request {
        Ok(request) => request,
        Err(error) => {
            crate::emit(&json!({"ok":false,"error":error.code,"message":error.message}));
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = validate_request(&request) {
        crate::emit(&json!({"ok":false,"error":error.code,"message":error.message}));
        return ExitCode::FAILURE;
    }
    let _lease = match crate::worker_gate::acquire(cancel) {
        Ok(lease) => lease,
        Err(error) => {
            crate::emit(
                &json!({"ok":false,"error":error.code(),"message":crate::safe_message(error)}),
            );
            return ExitCode::FAILURE;
        }
    };
    match execute(&request, cancel, |_| {}) {
        Ok(result) => {
            crate::emit(&json!({"ok":true,"result":result}));
            ExitCode::SUCCESS
        }
        Err(error) => {
            crate::emit(&json!({"ok":false,"error":error.code,"message":error.message}));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_ranges_preserve_order_and_bound_expansion() {
        assert_eq!(page_range("3, 1-2, 2").unwrap(), vec![3, 1, 2, 2]);
        for invalid in [
            "",
            "0",
            "-1",
            "2-1",
            "1-1000000000",
            "@response",
            "1;execute",
            "1,,2",
            "1-2-3",
        ] {
            assert!(page_range(invalid).is_err(), "{invalid}");
        }
    }
    #[test]
    fn requests_reject_invalid_options_before_file_access() {
        let input = PathBuf::from("missing.pdf");
        assert!(
            validate_request(&PdfRequest::PdfRotate {
                protocol: 1,
                input: input.clone(),
                degrees: 91,
                pages: None
            })
            .is_err()
        );
        assert!(
            validate_request(&PdfRequest::PdfRotate {
                protocol: 1,
                input,
                degrees: 90,
                pages: Some(vec![1, 1])
            })
            .is_err()
        );
        assert!(
            validate_request(&PdfRequest::PdfAssemble {
                protocol: 1,
                inputs: vec![PathBuf::from("missing.pdf")],
                pages: Some(vec![PdfPageRef { input: 1, page: 1 }])
            })
            .is_err()
        );
        assert!(
            serde_json::from_str::<PdfRequest>(
                r#"{"operation":"pdf_inspect","protocol":1,"input":"missing.pdf","shell":"no"}"#
            )
            .is_err()
        );
    }
    #[test]
    fn copies_and_collisions_never_change_existing_files() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("source.pdf");
        fs::write(&original, b"source content").unwrap();
        let mut source = Source::open(&original).unwrap();
        let copy = directory.path().join("copy.pdf");
        source.copy_to(&copy, &Cancellation::default()).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"source content");
        let mut staged = tempfile::NamedTempFile::new_in(directory.path()).unwrap();
        staged.write_all(b"validated result").unwrap();
        let output = commit(staged, &original, &Cancellation::default()).unwrap();
        assert_ne!(output, original);
        assert_eq!(fs::read(&original).unwrap(), b"source content");
        assert_eq!(fs::read(output).unwrap(), b"validated result");
        fs::write(&original, b"changed").unwrap();
        assert!(source.verify().is_err());
    }
    #[cfg(unix)]
    #[test]
    fn subprocess_output_is_bounded_and_cancelled_children_are_reaped() {
        assert!(matches!(
            run(Path::new("/usr/bin/yes"), &[], &Cancellation::default()),
            Err(Failure {
                code: "resource_limit",
                ..
            })
        ));
        let cancel = std::sync::Arc::new(Cancellation::default());
        let trigger = cancel.clone();
        let (ready, waiting) = std::sync::mpsc::channel();
        let stopper = std::thread::spawn(move || {
            waiting.recv_timeout(Duration::from_secs(3)).unwrap();
            trigger.cancel();
        });
        let started = Instant::now();
        assert!(matches!(
            run_started(Path::new("/bin/sleep"), &["10".into()], &cancel, || {
                ready.send(()).unwrap();
            }),
            Err(Failure {
                code: "cancelled",
                ..
            })
        ));
        assert!(started.elapsed() < Duration::from_secs(3));
        stopper.join().unwrap();
    }
    #[test]
    fn signed_interactive_and_external_objects_are_rejected() {
        for document in [
            json!({"/Type":"/Sig"}),
            json!({"/AA":{}}),
            json!({"/AcroForm":{}}),
            json!({"/StructTreeRoot":"1 0 R"}),
            json!({"/EmbeddedFiles":{}}),
        ] {
            assert!(unsupported(&document));
        }
        assert!(!unsupported(&json!({"/Type":"/Page","/Contents":"1 0 R"})));
    }
}
