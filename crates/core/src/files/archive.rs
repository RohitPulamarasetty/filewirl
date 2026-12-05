//! ZIP, TAR, TAR.GZ and GZ archives: create, extract, repack and list.
//!
//! Extraction treats every archive as untrusted. Entry paths are rebuilt from
//! their normal components only, so absolute paths and `..` can never escape
//! the new folder; links and device entries are skipped; total size, entry
//! count and compression ratio are bounded against archive bombs. Everything
//! is written into a private staging folder and published as a whole.
use super::{Context, FileReport, FileToolCompleted, detect_format, display_name, stem};
use crate::{Cancellation, Error};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Read, Seek, Write},
    path::{Component, Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_TOTAL: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 1_000_000;
const MAX_RATIO: u64 = 1000;

pub(crate) const READS: &[&str] = &["zip", "tar", "tar.gz", "gz"];
pub(crate) const WRITES: &[&str] = &["zip", "tar", "tar.gz"];

/// A safe relative path from an archive entry name, or None to skip it.
fn safe_path(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in name.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if p.contains(':') && out.as_os_str().is_empty() && p.len() == 2 => continue,
            p => {
                let clean: String = p
                    .chars()
                    .map(|c| if c.is_control() { '_' } else { c })
                    .collect();
                out.push(clean);
            }
        }
    }
    if out.as_os_str().is_empty() || out.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(out)
}

struct Budget {
    total: u64,
    entries: usize,
}
impl Budget {
    fn entry(&mut self) -> Result<(), Error> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(Error::InvalidInput(
                "This archive has more than a million entries.".into(),
            ));
        }
        Ok(())
    }
}

/// Copy at most `limit` bytes, counting against the budget.
fn copy_bounded(
    reader: &mut dyn Read,
    writer: &mut dyn Write,
    budget: &mut Budget,
    cancel: &Cancellation,
) -> Result<u64, Error> {
    let mut buffer = vec![0u8; 256 * 1024];
    let mut written = 0u64;
    loop {
        cancel.check()?;
        let n = reader
            .read(&mut buffer)
            .map_err(|e| Error::InvalidInput(format!("The archive is damaged: {e}")))?;
        if n == 0 {
            return Ok(written);
        }
        written += n as u64;
        budget.total += n as u64;
        if budget.total > MAX_TOTAL {
            return Err(Error::InvalidInput(
                "This archive expands to more than 64 GB.".into(),
            ));
        }
        writer.write_all(&buffer[..n])?;
    }
}

/// Create the file for an entry inside `root`, never replacing anything.
fn create_entry(
    root: &Path,
    relative: &Path,
    executable: bool,
    used: &mut HashSet<String>,
) -> Result<(File, PathBuf), Error> {
    let mut target = root.join(relative);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
        // A parent must be a real folder inside the stage, not a planted link.
        if fs::symlink_metadata(parent)?.file_type().is_symlink() {
            return Err(Error::InvalidInput(
                "The archive contains an unsafe path.".into(),
            ));
        }
    }
    let mut n = 1;
    let original = target.clone();
    while !used.insert(target.to_string_lossy().to_lowercase()) || target.exists() {
        n += 1;
        let stem = original
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = match original.extension() {
            Some(e) => format!("{stem} ({n}).{}", e.to_string_lossy()),
            None => format!("{stem} ({n})"),
        };
        target = original.with_file_name(name);
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if executable { 0o755 } else { 0o644 });
    }
    let _ = executable;
    Ok((options.open(&target)?, target))
}

fn extract_zip(
    input: &Path,
    root: &Path,
    cancel: &Cancellation,
    notices: &mut Vec<String>,
) -> Result<usize, Error> {
    let file = crate::open_regular(input)?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(super::office::zip_error)?;
    let mut budget = Budget {
        total: 0,
        entries: 0,
    };
    let (mut files, mut skipped) = (0, 0);
    let mut used = HashSet::new();
    for i in 0..zip.len() {
        cancel.check()?;
        budget.entry()?;
        let mut entry = zip.by_index(i).map_err(super::office::zip_error)?;
        if entry.encrypted() {
            return Err(Error::PasswordRequired(
                "This ZIP is password-protected; Filewirl can't open encrypted ZIP entries yet."
                    .into(),
            ));
        }
        let entry_name = entry.name().map_err(super::office::zip_error)?.into_owned();
        let Some(relative) = safe_path(&entry_name) else {
            skipped += 1;
            continue;
        };
        if entry.is_dir() {
            fs::create_dir_all(root.join(&relative))?;
            continue;
        }
        if entry.is_symlink() || !entry.is_file() {
            skipped += 1;
            continue;
        }
        let (size, packed) = (entry.size(), entry.compressed_size().max(1));
        if size > 1024 * 1024 * 1024 && size / packed > MAX_RATIO {
            return Err(Error::InvalidInput(
                "This archive looks like a compression bomb and wasn't extracted.".into(),
            ));
        }
        let executable = entry.unix_mode().is_some_and(|m| m & 0o111 != 0);
        let (out, _) = create_entry(root, &relative, executable, &mut used)?;
        let mut out = BufWriter::new(out);
        let written = copy_bounded(&mut entry, &mut out, &mut budget, cancel)?;
        out.flush()?;
        if written != size {
            return Err(Error::InvalidInput(
                "The archive is damaged: an entry's size doesn't match.".into(),
            ));
        }
        files += 1;
    }
    if skipped > 0 {
        notices.push(format!(
            "{skipped} links or unsafe paths in {} were skipped.",
            display_name(input)
        ));
    }
    Ok(files)
}

fn extract_tar(
    reader: impl Read,
    input: &Path,
    root: &Path,
    cancel: &Cancellation,
    notices: &mut Vec<String>,
) -> Result<usize, Error> {
    let mut archive = tar::Archive::new(reader);
    let mut budget = Budget {
        total: 0,
        entries: 0,
    };
    let (mut files, mut skipped) = (0, 0);
    let mut used = HashSet::new();
    for entry in archive
        .entries()
        .map_err(|e| Error::InvalidInput(format!("This archive can't be read: {e}")))?
    {
        cancel.check()?;
        budget.entry()?;
        let mut entry =
            entry.map_err(|e| Error::InvalidInput(format!("The archive is damaged: {e}")))?;
        let kind = entry.header().entry_type();
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let Some(relative) = safe_path(&name) else {
            skipped += 1;
            continue;
        };
        if kind.is_dir() {
            fs::create_dir_all(root.join(&relative))?;
            continue;
        }
        if !(kind.is_file() || kind == tar::EntryType::Continuous) {
            if !matches!(
                kind,
                tar::EntryType::XGlobalHeader
                    | tar::EntryType::XHeader
                    | tar::EntryType::GNULongName
                    | tar::EntryType::GNULongLink
            ) {
                skipped += 1;
            }
            continue;
        }
        let executable = entry.header().mode().is_ok_and(|m| m & 0o111 != 0);
        let (out, _) = create_entry(root, &relative, executable, &mut used)?;
        let mut out = BufWriter::new(out);
        copy_bounded(&mut entry, &mut out, &mut budget, cancel)?;
        out.flush()?;
        files += 1;
    }
    if skipped > 0 {
        notices.push(format!(
            "{skipped} links, devices or unsafe paths in {} were skipped.",
            display_name(input)
        ));
    }
    Ok(files)
}

pub(crate) fn extract(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("extracting", i, total);
        let format = detect_format(input)?;
        if format == "gz" {
            // One compressed file: write it beside the archive without “.gz”.
            let mut decoder = GzDecoder::new(BufReader::new(crate::open_regular(input)?));
            let mut stage = ctx.stage(input)?;
            let mut budget = Budget {
                total: 0,
                entries: 0,
            };
            copy_bounded(&mut decoder, stage.as_file_mut(), &mut budget, ctx.cancel)?;
            let name = stem(input);
            let (base, ext) = match name.rsplit_once('.') {
                Some((b, e)) if !b.is_empty() => (b.to_string(), e.to_string()),
                _ => (name.clone(), "bin".to_string()),
            };
            ctx.publish_stage(done, stage, input, &ext, Some(&base))?;
            continue;
        }
        let stage = ctx.stage_directory(input)?;
        let files = match format.as_str() {
            "zip" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "epub" => {
                extract_zip(input, stage.path(), ctx.cancel, &mut done.notices)?
            }
            "tar" => extract_tar(
                BufReader::new(crate::open_regular(input)?),
                input,
                stage.path(),
                ctx.cancel,
                &mut done.notices,
            )?,
            "tar.gz" => extract_tar(
                GzDecoder::new(BufReader::new(crate::open_regular(input)?)),
                input,
                stage.path(),
                ctx.cancel,
                &mut done.notices,
            )?,
            "7z" | "rar" | "bz2" | "xz" | "tar.bz2" | "tar.xz" => {
                return Err(Error::CodecUnavailable(format!(
                    "{} is a {} archive. Filewirl extracts ZIP, TAR, TAR.GZ and GZ today.",
                    display_name(input),
                    format.to_uppercase()
                )));
            }
            _ => {
                return Err(Error::InvalidInput(format!(
                    "{} isn't an archive Filewirl can open.",
                    display_name(input)
                )));
            }
        };
        if files == 0 {
            done.notices
                .push(format!("{} contains no files.", display_name(input)));
        }
        ctx.publish_directory(done, stage, input, &stem(input))?;
    }
    ctx.step("extracting", total, total);
    Ok(())
}

fn unique_name(name: &str, used: &mut HashSet<String>) -> String {
    let mut candidate = name.to_string();
    let mut n = 1;
    while !used.insert(candidate.to_lowercase()) {
        n += 1;
        candidate = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => format!("{s} ({n}).{e}"),
            _ => format!("{name} ({n})"),
        };
    }
    candidate
}

enum Sink {
    Zip(Box<ZipWriter<BufWriter<File>>>, SimpleFileOptions),
    Tar(tar::Builder<BufWriter<File>>),
    TarGz(tar::Builder<GzEncoder<BufWriter<File>>>),
}
impl Sink {
    fn new(kind: &str, file: File, level: u8) -> Self {
        let out = BufWriter::new(file);
        match kind {
            "zip" => {
                let method = if level == 0 {
                    zip::CompressionMethod::Stored
                } else {
                    zip::CompressionMethod::Deflated
                };
                let mut options = SimpleFileOptions::default()
                    .compression_method(method)
                    .large_file(false)
                    .unix_permissions(0o644);
                if level > 0 {
                    options = options.compression_level(Some(level.into()));
                }
                Sink::Zip(Box::new(ZipWriter::new(out)), options)
            }
            "tar" => Sink::Tar(tar_builder(out)),
            _ => Sink::TarGz(tar_builder(GzEncoder::new(
                out,
                Compression::new(u32::from(level.min(9))),
            ))),
        }
    }
    fn add(
        &mut self,
        name: &str,
        size: u64,
        mtime: u64,
        reader: &mut dyn Read,
        cancel: &Cancellation,
    ) -> Result<(), Error> {
        let mut budget = Budget {
            total: 0,
            entries: 0,
        };
        match self {
            Sink::Zip(zip, options) => {
                let opts = if size >= 0xFFFF_FFFF {
                    options.large_file(true)
                } else {
                    *options
                };
                zip.start_file(name, opts)
                    .map_err(super::office::zip_error)?;
                copy_bounded(reader, zip, &mut budget, cancel)?;
            }
            Sink::Tar(b) => append_tar(b, name, size, mtime, reader)?,
            Sink::TarGz(b) => append_tar(b, name, size, mtime, reader)?,
        }
        Ok(())
    }
    fn add_dir(&mut self, name: &str) -> Result<(), Error> {
        match self {
            Sink::Zip(zip, options) => zip
                .add_directory(name, options.unix_permissions(0o755))
                .map_err(super::office::zip_error),
            Sink::Tar(b) => dir_tar(b, name),
            Sink::TarGz(b) => dir_tar(b, name),
        }
    }
    fn finish(self) -> Result<(), Error> {
        match self {
            Sink::Zip(zip, _) => {
                zip.finish().map_err(super::office::zip_error)?.flush()?;
            }
            Sink::Tar(b) => {
                b.into_inner()?.flush()?;
            }
            Sink::TarGz(b) => {
                b.into_inner()?.finish()?.flush()?;
            }
        }
        Ok(())
    }
}

fn tar_builder<W: Write>(w: W) -> tar::Builder<W> {
    let mut b = tar::Builder::new(w);
    b.mode(tar::HeaderMode::Deterministic);
    b.follow_symlinks(false);
    b
}

fn append_tar<W: Write>(
    b: &mut tar::Builder<W>,
    name: &str,
    size: u64,
    mtime: u64,
    reader: &mut dyn Read,
) -> Result<(), Error> {
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(0o644);
    header.set_mtime(mtime);
    header.set_entry_type(tar::EntryType::Regular);
    b.append_data(&mut header, name, reader.take(size))?;
    Ok(())
}

fn dir_tar<W: Write>(b: &mut tar::Builder<W>, name: &str) -> Result<(), Error> {
    let mut header = tar::Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o755);
    header.set_entry_type(tar::EntryType::Directory);
    b.append_data(&mut header, name, io::empty())?;
    Ok(())
}

fn level(ctx: &Context) -> Result<u8, Error> {
    let level = ctx.options().level.unwrap_or(6);
    if level > 9 {
        return Err(Error::InvalidOptions(
            "Choose a compression level from 0 to 9.".into(),
        ));
    }
    Ok(level)
}

/// Put the chosen files into one new archive.
pub(crate) fn create(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.target().unwrap_or_else(|| "zip".into());
    let to = if to == "tgz" {
        "tar.gz".to_string()
    } else {
        to
    };
    if !WRITES.contains(&to.as_str()) {
        return Err(Error::InvalidOptions("Choose ZIP, TAR or TAR.GZ.".into()));
    }
    let first = &ctx.inputs()[0];
    let stage = ctx.stage(first)?;
    let mut sink = Sink::new(&to, stage.reopen()?, level(ctx)?);
    let mut used = HashSet::new();
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("compressing", i, total);
        let mut file = crate::open_regular(input)?;
        let meta = file.metadata()?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let name = unique_name(&display_name(input), &mut used);
        sink.add(&name, meta.len(), mtime, &mut file, ctx.cancel)?;
    }
    sink.finish()?;
    let count = list(stage.path(), &to, &mut Vec::new(), ctx.cancel)?;
    if count != total {
        return Err(Error::InvalidOutput);
    }
    let name = ctx.options().name.clone().unwrap_or_else(|| {
        if total == 1 {
            stem(first)
        } else {
            "Archive".into()
        }
    });
    ctx.publish_stage(done, stage, first, &to, Some(&name))?;
    ctx.step("compressing", total, total);
    Ok(())
}

/// Repack an archive in another format without unpacking it to disk.
pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let level = level(ctx)?;
    for input in ctx.inputs() {
        ctx.cancel.check()?;
        let format = detect_format(input)?;
        let stage = ctx.stage(input)?;
        let mut sink = Sink::new(&to, stage.reopen()?, level);
        let mut skipped = 0;
        let mut used = HashSet::new();
        match format.as_str() {
            "zip" => {
                let mut zip = ZipArchive::new(BufReader::new(crate::open_regular(input)?))
                    .map_err(super::office::zip_error)?;
                for i in 0..zip.len() {
                    ctx.cancel.check()?;
                    let mut entry = zip.by_index(i).map_err(super::office::zip_error)?;
                    let entry_name = entry.name().map_err(super::office::zip_error)?.into_owned();
                    let Some(path) = safe_path(&entry_name) else {
                        skipped += 1;
                        continue;
                    };
                    let name = path.to_string_lossy().replace('\\', "/");
                    if entry.is_dir() {
                        sink.add_dir(&format!("{name}/"))?;
                    } else if entry.is_file() && !entry.is_symlink() {
                        let size = entry.size();
                        let name = unique_name(&name, &mut used);
                        sink.add(&name, size, 0, &mut entry, ctx.cancel)?;
                    } else {
                        skipped += 1;
                    }
                }
            }
            "tar" | "tar.gz" => {
                let file = BufReader::new(crate::open_regular(input)?);
                let reader: Box<dyn Read> = if format == "tar" {
                    Box::new(file)
                } else {
                    Box::new(GzDecoder::new(file))
                };
                let mut archive = tar::Archive::new(reader);
                for entry in archive.entries()? {
                    ctx.cancel.check()?;
                    let mut entry = entry
                        .map_err(|e| Error::InvalidInput(format!("The archive is damaged: {e}")))?;
                    let kind = entry.header().entry_type();
                    let raw = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
                    let Some(path) = safe_path(&raw) else {
                        skipped += 1;
                        continue;
                    };
                    let name = path.to_string_lossy().replace('\\', "/");
                    if kind.is_dir() {
                        sink.add_dir(&format!("{name}/"))?;
                    } else if kind.is_file() {
                        let size = entry.size();
                        let mtime = entry.header().mtime().unwrap_or(0);
                        let name = unique_name(&name, &mut used);
                        sink.add(&name, size, mtime, &mut entry, ctx.cancel)?;
                    } else if !matches!(
                        kind,
                        tar::EntryType::XGlobalHeader
                            | tar::EntryType::XHeader
                            | tar::EntryType::GNULongName
                            | tar::EntryType::GNULongLink
                    ) {
                        skipped += 1;
                    }
                }
            }
            other => {
                return Err(Error::InvalidInput(format!(
                    "{} ({other}) can't be repacked; choose a ZIP, TAR or TAR.GZ.",
                    display_name(input)
                )));
            }
        }
        sink.finish()?;
        list(stage.path(), &to, &mut Vec::new(), ctx.cancel)?;
        if skipped > 0 {
            done.notices.push(format!(
                "{skipped} links or unsafe paths were left out of the new archive."
            ));
        }
        ctx.publish_stage(done, stage, input, &to, None)?;
    }
    Ok(())
}

/// Count entries and collect up to 1,000 descriptions.
fn list(
    path: &Path,
    format: &str,
    items: &mut Vec<String>,
    cancel: &Cancellation,
) -> Result<usize, Error> {
    let describe = |name: &str, size: u64, dir: bool| {
        if dir {
            format!("{name}/")
        } else {
            format!("{name} · {}", human(size))
        }
    };
    let mut count = 0;
    match format {
        "zip" => {
            let mut zip = ZipArchive::new(BufReader::new(File::open(path)?))
                .map_err(super::office::zip_error)?;
            for i in 0..zip.len() {
                cancel.check()?;
                let entry = zip.by_index_raw(i).map_err(super::office::zip_error)?;
                if !entry.is_dir() {
                    count += 1;
                }
                if items.len() < 1000 {
                    items.push(describe(
                        &entry.name().map_err(super::office::zip_error)?,
                        entry.size(),
                        entry.is_dir(),
                    ));
                }
            }
        }
        "tar" | "tar.gz" => {
            let file = BufReader::new(File::open(path)?);
            let reader: Box<dyn Read> = if format == "tar" {
                Box::new(file)
            } else {
                Box::new(GzDecoder::new(file))
            };
            let mut archive = tar::Archive::new(reader);
            for entry in archive.entries()? {
                cancel.check()?;
                let entry = entry
                    .map_err(|e| Error::InvalidInput(format!("The archive is damaged: {e}")))?;
                let kind = entry.header().entry_type();
                if kind.is_file() {
                    count += 1;
                }
                if items.len() < 1000 && (kind.is_file() || kind.is_dir()) {
                    items.push(describe(
                        &String::from_utf8_lossy(&entry.path_bytes()),
                        entry.size(),
                        kind.is_dir(),
                    ));
                }
            }
        }
        "gz" => {
            let mut d = GzDecoder::new(BufReader::new(File::open(path)?));
            let n = io::copy(&mut d.by_ref().take(MAX_TOTAL), &mut io::sink())?;
            items.push(format!("1 file · {}", human(n)));
            count = 1;
        }
        _ => {
            return Err(Error::InvalidInput(
                "This archive format can't be listed yet.".into(),
            ));
        }
    }
    Ok(count)
}

pub(crate) fn human(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{bytes} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else {
        format!("{:.2} GB", b / 1024.0 / 1024.0 / 1024.0)
    }
}

pub(crate) fn inspect(
    path: &Path,
    format: &str,
    report: &mut FileReport,
    cancel: &Cancellation,
) -> Result<(), Error> {
    if !READS.contains(&format) {
        report.details.push((
            "Status".into(),
            "Listing this format isn't available yet.".into(),
        ));
        return Ok(());
    }
    let mut items = Vec::new();
    let files = list(path, format, &mut items, cancel)?;
    report.details.push(("Files".into(), files.to_string()));
    report.items = items;
    let _ = File::open(path)?.stream_position();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    #[test]
    fn unsafe_names_never_escape() {
        assert_eq!(safe_path("a/b.txt"), Some(PathBuf::from("a/b.txt")));
        assert_eq!(safe_path("/etc/passwd"), Some(PathBuf::from("etc/passwd")));
        assert_eq!(safe_path("C:\\x\\y.txt"), Some(PathBuf::from("x/y.txt")));
        assert_eq!(safe_path("../../x"), None);
        assert_eq!(safe_path("a/../../x"), None);
        assert_eq!(safe_path("./"), None);
    }
    #[test]
    fn create_extract_and_repack_every_format() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.txt", b"alpha");
        let b = write(dir.path(), "b.bin", &[7u8; 100_000]);
        for to in WRITES {
            let made = run(&request(
                "archive-create",
                vec![a.clone(), b.clone()],
                FileToolOptions {
                    to: Some((*to).into()),
                    name: Some(format!("pack {to}")),
                    ..Default::default()
                },
            ))
            .unwrap();
            let archive = &made.outputs[0].path;
            let mut report_items = Vec::new();
            assert_eq!(
                list(archive, to, &mut report_items, &Cancellation::default()).unwrap(),
                2
            );
            let out = run(&request(
                "archive-extract",
                vec![archive.clone()],
                FileToolOptions::default(),
            ))
            .unwrap();
            let folder = &out.outputs[0].path;
            assert!(out.outputs[0].directory);
            assert_eq!(fs::read(folder.join("a.txt")).unwrap(), b"alpha");
            assert_eq!(fs::read(folder.join("b.bin")).unwrap().len(), 100_000);
            for other in WRITES.iter().filter(|o| *o != to) {
                let re = run(&request(
                    "archive-convert",
                    vec![archive.clone()],
                    FileToolOptions {
                        to: Some((*other).into()),
                        ..Default::default()
                    },
                ))
                .unwrap();
                assert_eq!(
                    list(
                        &re.outputs[0].path,
                        other,
                        &mut Vec::new(),
                        &Cancellation::default()
                    )
                    .unwrap(),
                    2
                );
            }
        }
    }
    #[test]
    fn hostile_zip_entries_are_contained() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("evil.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let o = SimpleFileOptions::default();
        for name in [
            "../escape.txt",
            "/abs.txt",
            "ok/inner.txt",
            "./ok/inner.txt",
        ] {
            zip.start_file(name, o).unwrap();
            zip.write_all(b"x").unwrap();
        }
        zip.add_symlink("link", "/etc/passwd", o).unwrap();
        zip.finish().unwrap();
        let out = run(&request(
            "archive-extract",
            vec![path.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        let folder = &out.outputs[0].path;
        assert!(!dir.path().join("escape.txt").exists());
        assert!(folder.join("abs.txt").exists());
        assert!(folder.join("ok/inner.txt").exists() && folder.join("ok/inner (2).txt").exists());
        assert!(!folder.join("link").exists());
        assert!(
            out.notices
                .iter()
                .any(|n| n.contains("2 links or unsafe paths"))
        );
    }
    #[test]
    fn single_gz_files_decompress_beside_the_archive() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt.gz");
        let mut gz = GzEncoder::new(File::create(&path).unwrap(), Compression::default());
        gz.write_all(b"hello").unwrap();
        gz.finish().unwrap();
        let out = run(&request(
            "archive-extract",
            vec![path],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert!(out.outputs[0].path.ends_with("notes.txt"));
        assert_eq!(fs::read(&out.outputs[0].path).unwrap(), b"hello");
    }
}
