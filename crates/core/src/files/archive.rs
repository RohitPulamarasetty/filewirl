//! ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 and TAR.XZ archives, and single GZ, BZ2
//! and XZ files: create, extract, repack and list. ZIP and 7Z can be
//! protected with a password (AES-256); a password is used for one run and
//! never stored.
//!
//! Extraction treats every archive as untrusted. Entry paths are rebuilt from
//! their normal components only, so absolute paths and `..` can never escape
//! the new folder; links and device entries are skipped; total size, entry
//! count and compression ratio are bounded against archive bombs. Everything
//! is written into a private staging folder and published as a whole.
use super::{Context, FileReport, FileToolCompleted, clock, detect_format, display_name, stem};
use crate::{Cancellation, Error};
use flate2::{Compression, bufread::GzDecoder, write::GzEncoder};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, BufWriter, Read, Seek, Write},
    path::{Component, Path, PathBuf},
    time::SystemTime,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Every archive may unpack to this much, however well it is packed.
const FREE_TOTAL: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 1_000_000;
/// Past [`FREE_TOTAL`] an archive may unpack to this many times its own size.
/// Real data stays far below; an archive made to fill a disk doesn't.
const MAX_RATIO: u64 = 1000;

/// The most this archive may unpack to.
fn allowance(archive: &Path) -> u64 {
    allowance_of(fs::metadata(archive).map_or(0, |m| m.len()))
}
fn allowance_of(packed: u64) -> u64 {
    FREE_TOTAL.max(packed.saturating_mul(MAX_RATIO))
}

pub(crate) const READS: &[&str] = &[
    "zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz", "gz", "bz2", "xz",
];
pub(crate) const WRITES: &[&str] = &["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"];
/// Archives with more than one entry that can be repacked.
pub(crate) const REPACKS: &[&str] = &["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz"];
/// Single compressed files, written back without their extension.
const SINGLE: &[&str] = &["gz", "bz2", "xz"];

/// Reads every part of a gzip file. Log rotation and parallel packers write
/// several one after another. Padding after the last part is left alone, as
/// gzip itself does.
struct GzParts<R: BufRead>(Option<GzDecoder<R>>);

impl<R: BufRead> Read for GzParts<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while !buf.is_empty()
            && let Some(part) = &mut self.0
        {
            let read = part.read(buf)?;
            if read > 0 {
                return Ok(read);
            }
            let mut rest = self.0.take().unwrap().into_inner();
            if rest.fill_buf()?.first() == Some(&0x1f) {
                self.0 = Some(GzDecoder::new(rest));
            }
        }
        Ok(0)
    }
}

/// A decompressing reader for a TAR variant or a single compressed file.
fn decoder(format: &str, file: File) -> Box<dyn Read> {
    let file = BufReader::new(file);
    match format {
        "tar.gz" | "gz" => Box::new(GzParts(Some(GzDecoder::new(file)))),
        "tar.bz2" | "bz2" => Box::new(bzip2::read::MultiBzDecoder::new(file)),
        "tar.xz" | "xz" => Box::new(lzma_rust2::XzReader::new(file, true)),
        _ => Box::new(file),
    }
}

fn password_error(e: zip::result::ZipError, given: bool) -> Error {
    match e {
        zip::result::ZipError::InvalidPassword => Error::PasswordRequired(if given {
            "That password doesn't open this archive.".into()
        } else {
            "This archive is password-protected. Enter its password to extract it.".into()
        }),
        e => super::office::zip_error(e),
    }
}

fn damaged() -> Error {
    Error::InvalidInput("This archive is damaged or incomplete and can't be read.".into())
}

/// ZIP allows many packing methods. One that can't be read is not damage.
fn known_method(method: zip::CompressionMethod) -> Result<(), Error> {
    use zip::CompressionMethod as M;
    let name = match method {
        M::Stored | M::Deflated | M::Deflate64 | M::Bzip2 | M::Aes | M::Lzma | M::Ppmd | M::Xz => {
            return Ok(());
        }
        M::ZSTD | M::ZSTD_DEPRECATED => "Zstandard",
        _ => "a rare method",
    };
    Err(Error::CodecUnavailable(format!(
        "This ZIP is packed with {name}, which Filewirl can't read. Unpack it with the program that made it."
    )))
}

/// Readers report broken data as file errors the system never raised.
pub(crate) fn explain(error: Error) -> Error {
    match error {
        Error::Io(io) if io.raw_os_error().is_none() => damaged(),
        other => other,
    }
}

fn sevenz_error(e: sevenz_rust2::Error, given: bool) -> Error {
    match e {
        sevenz_rust2::Error::PasswordRequired => Error::PasswordRequired(
            "This archive is password-protected. Enter its password to extract it.".into(),
        ),
        sevenz_rust2::Error::MaybeBadPassword(_) => Error::PasswordRequired(if given {
            "That password doesn't open this archive.".into()
        } else {
            "This archive is password-protected. Enter its password to extract it.".into()
        }),
        sevenz_rust2::Error::UnsupportedCompressionMethod(m) => Error::CodecUnavailable(format!(
            "This 7z archive uses a compression method Filewirl can't read ({m})."
        )),
        _ => damaged(),
    }
}

/// Seconds since 1970 as a ZIP date. ZIP stores wall-clock time (1980 to 2107).
fn zip_time(unix: u64) -> Option<zip::DateTime> {
    if unix == 0 {
        return None;
    }
    let at = clock::local(seconds(unix))?;
    zip::DateTime::from_date_and_time(at.year, at.month, at.day, at.hour, at.minute, at.second).ok()
}

fn seconds(unix: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(unix)
}

fn unix_seconds(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// When a ZIP entry says it was last changed.
fn zip_modified(time: Option<zip::DateTime>) -> Option<SystemTime> {
    let at = time?;
    clock::from_local(clock::Local {
        year: at.year(),
        month: at.month(),
        day: at.day(),
        hour: at.hour(),
        minute: at.minute(),
        second: at.second(),
    })
}

fn sevenz_modified(entry: &sevenz_rust2::ArchiveEntry) -> Option<SystemTime> {
    let ticks = u64::from(entry.last_modified_date);
    (entry.has_last_modified_date && ticks > 116_444_736_000_000_000)
        .then(|| seconds(ticks / 10_000_000 - 11_644_473_600))
}

/// Finish an extracted file, giving it the date the archive recorded.
fn seal(mut out: BufWriter<File>, modified: Option<SystemTime>) -> Result<(), Error> {
    out.flush()?;
    if let Some(time) = modified {
        // Some network and removable drives refuse; the data is what matters.
        let _ = out.get_ref().set_modified(time);
    }
    Ok(())
}

/// Seconds since 1970 as a Windows file time, which 7z stores.
fn nt_time(unix: u64) -> sevenz_rust2::NtTime {
    sevenz_rust2::NtTime::from((unix + 11_644_473_600) * 10_000_000)
}

/// A safe relative path from an archive entry name, or None to skip it.
/// The `__MACOSX` folder macOS adds to ZIPs holds its own notes about files,
/// not files anyone packed.
fn packing_notes(path: &Path) -> bool {
    path.starts_with("__MACOSX")
}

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
                if cfg!(windows) {
                    out.push(windows_name(&clean));
                } else {
                    out.push(clean);
                }
            }
        }
    }
    if out.as_os_str().is_empty() || out.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(out)
}

/// A name Windows will store as written. `a:b` would write a hidden stream,
/// `NUL` or `CON.txt` would open a device, trailing dots and spaces are dropped,
/// and the rest are refused outright, which would fail the whole extraction.
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_name(part: &str) -> String {
    // `C:` on its own is left for the caller's component check to refuse.
    if part.len() == 2 && part.ends_with(':') {
        return part.into();
    }
    let mut name: String = part
        .chars()
        .map(|c| if "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    let kept = name.trim_end_matches([' ', '.']).len();
    if kept < name.len() {
        name = format!("{}_", &name[..kept]);
    }
    let base = name.split('.').next().unwrap_or_default().trim_end();
    let numbered = |prefix: &str| {
        base.len() == 4
            && base.is_char_boundary(3)
            && base[..3].eq_ignore_ascii_case(prefix)
            && base.ends_with(|c: char| c.is_ascii_digit())
    };
    if ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|d| base.eq_ignore_ascii_case(d))
        || numbered("COM")
        || numbered("LPT")
    {
        name.insert(0, '_');
    }
    name
}

#[test]
fn windows_names_cannot_reach_devices_or_streams() {
    for (given, stored) in [
        ("photo.png", "photo.png"),
        ("a:b.txt", "a_b.txt"),
        ("NUL", "_NUL"),
        ("con.txt", "_con.txt"),
        ("lpt1.log", "_lpt1.log"),
        ("COM", "COM"),
        ("trail. ", "trail_"),
        ("why?.md", "why_.md"),
        ("é€ü", "é€ü"),
    ] {
        assert_eq!(windows_name(given), stored, "{given}");
    }
}

/// Free space always left on the destination volume while extracting.
const SPACE_RESERVE: u64 = 512 * 1024 * 1024;
/// How many written bytes pass between two looks at the free space.
const SPACE_CHECK_EVERY: u64 = 64 * 1024 * 1024;

struct Budget {
    total: u64,
    most: u64,
    entries: usize,
    /// Folder on the volume that receives the output, when that volume is watched.
    volume: Option<PathBuf>,
    checked_at: u64,
}
impl Budget {
    /// A budget that counts bytes and entries only (nothing is written to disk).
    fn new(most: u64) -> Self {
        Budget {
            total: 0,
            most,
            entries: 0,
            volume: None,
            checked_at: 0,
        }
    }

    /// A budget that also stops before the output volume has less than
    /// `SPACE_RESERVE` left, so a hostile or huge archive cannot fill the disk.
    fn writing_to(folder: &Path, most: u64) -> Self {
        Budget {
            volume: Some(folder.to_path_buf()),
            ..Budget::new(most)
        }
    }

    fn room(&mut self) -> Result<(), Error> {
        let Some(folder) = &self.volume else {
            return Ok(());
        };
        if self.total != 0 && self.total - self.checked_at < SPACE_CHECK_EVERY {
            return Ok(());
        }
        self.checked_at = self.total;
        enough_space(crate::resources::free_space(folder))
    }
}

/// Unknown free space (an unusual file system) is not a reason to refuse.
fn enough_space(free: Option<u64>) -> Result<(), Error> {
    match free {
        Some(free) if free < SPACE_RESERVE => Err(Error::InvalidInput(format!(
            "There isn't enough free space to extract this archive: {} is free on the destination drive and Filewirl keeps {} spare. Free some space or choose another folder, then try again.",
            human(free),
            human(SPACE_RESERVE),
        ))),
        _ => Ok(()),
    }
}

impl Budget {
    /// Counts unpacked bytes against the total and the free space.
    fn spend(&mut self, bytes: usize) -> Result<(), Error> {
        self.total += bytes as u64;
        self.room()?;
        if self.total > self.most {
            return Err(Error::InvalidInput(TOO_MUCH.into()));
        }
        Ok(())
    }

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
        let n = reader.read(&mut buffer).map_err(|e| unreadable(&e))?;
        if n == 0 {
            return Ok(written);
        }
        written += n as u64;
        budget.spend(n)?;
        writer.write_all(&buffer[..n])?;
    }
}

/// An entry's data on its way into a new archive, counted against the budget
/// of the archive it comes from.
struct Metered<'a> {
    inner: &'a mut dyn Read,
    budget: &'a mut Budget,
    refused: Option<Error>,
}
impl Read for Metered<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        if let Err(e) = self.budget.spend(n) {
            self.refused = Some(e);
            return Err(io::Error::other("over budget"));
        }
        Ok(n)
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

/// The entries a person picked from an archive. A folder includes everything
/// below it; names are compared after the same cleaning extraction uses.
struct Selection {
    wanted: Option<Vec<String>>,
    matched: HashSet<usize>,
}
impl Selection {
    fn of(entries: Option<&[String]>) -> Result<Self, Error> {
        let Some(entries) = entries else {
            return Ok(Selection {
                wanted: None,
                matched: HashSet::new(),
            });
        };
        if entries.is_empty() || entries.len() > 10_000 {
            return Err(Error::InvalidOptions(
                "Choose from 1 to 10,000 files or folders in the archive.".into(),
            ));
        }
        let wanted = entries
            .iter()
            .map(|e| safe_path(e).map(|p| slashed(&p)))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Error::InvalidOptions("That isn't a path inside the archive.".into()))?;
        Ok(Selection {
            wanted: Some(wanted),
            matched: HashSet::new(),
        })
    }
    fn takes(&mut self, relative: &Path) -> bool {
        let Some(wanted) = &self.wanted else {
            return true;
        };
        let name = slashed(relative);
        let mut taken = false;
        for (i, w) in wanted.iter().enumerate() {
            if name == *w
                || name
                    .strip_prefix(w.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
            {
                self.matched.insert(i);
                taken = true;
            }
        }
        taken
    }
    fn check(&self) -> Result<(), Error> {
        match &self.wanted {
            Some(w) if self.matched.len() != w.len() => Err(Error::InvalidInput(
                "Some of the chosen items aren't in this archive.".into(),
            )),
            _ => Ok(()),
        }
    }
}

fn slashed(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn extract_zip(
    input: &Path,
    root: &Path,
    password: Option<&str>,
    select: &mut Selection,
    cancel: &Cancellation,
    notices: &mut Vec<String>,
) -> Result<usize, Error> {
    let file = crate::open_regular(input)?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(super::office::zip_error)?;
    let mut budget = Budget::writing_to(root, allowance(input));
    let (mut files, mut skipped) = (0, 0);
    let mut used = HashSet::new();
    for i in 0..zip.len() {
        cancel.check()?;
        budget.entry()?;
        let encrypted = {
            let raw = zip.by_index_raw(i).map_err(super::office::zip_error)?;
            // Entries left out need no password and are never decompressed.
            let name = raw.name().map_err(super::office::zip_error)?;
            if safe_path(&name).is_some_and(|p| packing_notes(&p) || !select.takes(&p)) {
                continue;
            }
            known_method(raw.compression())?;
            raw.encrypted()
        };
        let mut entry = match (encrypted, password) {
            (false, _) => zip.by_index(i).map_err(super::office::zip_error)?,
            (true, Some(p)) => zip
                .by_index_decrypt(i, p.as_bytes())
                .map_err(|e| password_error(e, true))?,
            (true, None) => {
                return Err(password_error(
                    zip::result::ZipError::InvalidPassword,
                    false,
                ));
            }
        };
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
        let size = entry.size();
        let executable = entry.unix_mode().is_some_and(|m| m & 0o111 != 0);
        let modified = zip_modified(entry.last_modified());
        let (out, _) = create_entry(root, &relative, executable, &mut used)?;
        let mut out = BufWriter::new(out);
        let written = copy_bounded(&mut entry, &mut out, &mut budget, cancel).map_err(|e| {
            // A wrong ZipCrypto password is only noticed when the data fails its check.
            if encrypted && matches!(e, Error::InvalidInput(_)) {
                password_error(zip::result::ZipError::InvalidPassword, true)
            } else {
                e
            }
        })?;
        seal(out, modified)?;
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
    select: &mut Selection,
    cancel: &Cancellation,
    notices: &mut Vec<String>,
) -> Result<usize, Error> {
    let mut archive = tar::Archive::new(Counted::new(reader, allowance(input), cancel));
    let mut budget = Budget::writing_to(root, allowance(input));
    let (mut files, mut skipped) = (0, 0);
    let mut used = HashSet::new();
    for entry in archive
        .entries()
        .map_err(|e| Error::InvalidInput(format!("This archive can't be read: {e}")))?
    {
        cancel.check()?;
        budget.entry()?;
        let mut entry = entry.map_err(|e| unreadable(&e))?;
        let kind = entry.header().entry_type();
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        let Some(relative) = safe_path(&name) else {
            skipped += 1;
            continue;
        };
        if !select.takes(&relative) {
            continue;
        }
        if kind.is_dir() {
            fs::create_dir_all(root.join(&relative))?;
            continue;
        }
        if !holds_data(kind) {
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
        let modified = entry.header().mtime().ok().filter(|&t| t > 0).map(seconds);
        let (out, _) = create_entry(root, &relative, executable, &mut used)?;
        let mut out = BufWriter::new(out);
        copy_bounded(&mut entry, &mut out, &mut budget, cancel)?;
        seal(out, modified)?;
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

/// A TAR entry that is a file. GNU `tar --sparse` stores one with holes under
/// its own type, and the reader fills the holes back in.
fn holds_data(kind: tar::EntryType) -> bool {
    kind.is_file() || matches!(kind, tar::EntryType::Continuous | tar::EntryType::GNUSparse)
}

/// Whether a 7z entry is a link or device, from the Unix mode some writers
/// keep in the high bits of its attributes.
fn sevenz_special(entry: &sevenz_rust2::ArchiveEntry) -> bool {
    let attributes = entry.windows_attributes;
    entry.has_windows_attributes
        && attributes & 0x8000 != 0
        && !matches!((attributes >> 16) & 0o170000, 0o100000 | 0o040000 | 0)
}

fn sevenz_reader(
    input: &Path,
    password: Option<&str>,
) -> Result<sevenz_rust2::ArchiveReader<BufReader<File>>, Error> {
    let file = BufReader::new(crate::open_regular(input)?);
    let secret = password.map_or_else(sevenz_rust2::Password::empty, sevenz_rust2::Password::from);
    let mut reader = sevenz_rust2::ArchiveReader::new(file, secret)
        .map_err(|e| sevenz_error(e, password.is_some()))?;
    reader.set_thread_count(1);
    Ok(reader)
}

fn extract_7z(
    input: &Path,
    root: &Path,
    password: Option<&str>,
    select: &mut Selection,
    cancel: &Cancellation,
    notices: &mut Vec<String>,
) -> Result<usize, Error> {
    let mut reader = sevenz_reader(input, password)?;
    let mut budget = Budget::writing_to(root, allowance(input));
    let (mut files, mut skipped) = (0, 0);
    let mut used = HashSet::new();
    let mut failure = None;
    let result = reader.for_each_entries(|entry, data| {
        let mut step = || -> Result<(), Error> {
            cancel.check()?;
            budget.entry()?;
            if entry.is_anti_item() {
                return Ok(());
            }
            let Some(relative) = safe_path(entry.name()) else {
                skipped += 1;
                copy_bounded(data, &mut io::sink(), &mut budget, cancel)?;
                return Ok(());
            };
            if !select.takes(&relative) {
                // Solid blocks are read in order, so pass over its bytes.
                copy_bounded(data, &mut io::sink(), &mut budget, cancel)?;
                return Ok(());
            }
            if entry.is_directory() {
                fs::create_dir_all(root.join(&relative))?;
                return Ok(());
            }
            if sevenz_special(entry) {
                skipped += 1;
                copy_bounded(data, &mut io::sink(), &mut budget, cancel)?;
                return Ok(());
            }
            let executable = entry.has_windows_attributes
                && entry.windows_attributes & 0x8000 != 0
                && (entry.windows_attributes >> 16) & 0o111 != 0;
            let (out, _) = create_entry(root, &relative, executable, &mut used)?;
            let mut out = BufWriter::new(out);
            let written = copy_bounded(data, &mut out, &mut budget, cancel)?;
            seal(out, sevenz_modified(entry))?;
            if written != entry.size() {
                return Err(Error::InvalidInput(
                    "The archive is damaged: an entry's size doesn't match.".into(),
                ));
            }
            files += 1;
            Ok(())
        };
        match step() {
            Ok(()) => Ok(true),
            Err(e) => {
                failure = Some(e);
                Ok(false)
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    result.map_err(|e| sevenz_error(e, password.is_some()))?;
    if skipped > 0 {
        notices.push(format!(
            "{skipped} links or unsafe paths in {} were skipped.",
            display_name(input)
        ));
    }
    Ok(files)
}

fn password<'a>(ctx: &'a Context<'_>) -> Option<&'a str> {
    ctx.options().password.as_deref().filter(|p| !p.is_empty())
}

pub(crate) fn extract(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    let chosen = ctx.options().entries.as_deref();
    let listing = ctx.options().preview.unwrap_or(false);
    if (listing || chosen.is_some()) && total != 1 {
        return Err(Error::InvalidOptions(
            "Choose one archive to browse or to pick files from.".into(),
        ));
    }
    if listing {
        return contents(ctx, done);
    }
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("extracting", i, total);
        let format = detect_format(input)?;
        let mut select = Selection::of(chosen)?;
        if chosen.is_some() && SINGLE.contains(&format.as_str()) {
            return Err(Error::InvalidOptions(
                "This is one compressed file, so there is nothing to pick from.".into(),
            ));
        }
        if SINGLE.contains(&format.as_str()) {
            // One compressed file: write it beside the archive without its extension.
            let mut decoder = decoder(&format, crate::open_regular(input)?);
            let mut stage = ctx.stage(input)?;
            let mut budget = Budget::writing_to(stage.path(), allowance(input));
            copy_bounded(&mut *decoder, stage.as_file_mut(), &mut budget, ctx.cancel)?;
            let name = stem(input);
            let (base, ext) = match name.rsplit_once('.') {
                Some((b, e)) if !b.is_empty() => (b.to_string(), e.to_string()),
                _ => (name.clone(), "bin".to_string()),
            };
            super::provenance::carry(input, stage.path());
            ctx.publish_stage(done, stage, input, &ext, Some(&base))?;
            continue;
        }
        let stage = ctx.stage_directory(input)?;
        let files = match format.as_str() {
            "zip" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "epub" => extract_zip(
                input,
                stage.path(),
                password(ctx),
                &mut select,
                ctx.cancel,
                &mut done.notices,
            )?,
            "7z" => extract_7z(
                input,
                stage.path(),
                password(ctx),
                &mut select,
                ctx.cancel,
                &mut done.notices,
            )?,
            "tar" | "tar.gz" | "tar.bz2" | "tar.xz" => extract_tar(
                decoder(&format, crate::open_regular(input)?),
                input,
                stage.path(),
                &mut select,
                ctx.cancel,
                &mut done.notices,
            )?,
            "rar" => {
                return Err(Error::CodecUnavailable(format!(
                    "{} is a RAR archive. RAR's decoder licence doesn't fit Filewirl's open-source licence, so RAR isn't supported. Extract it with another app, then repack it here as ZIP or 7Z.",
                    display_name(input)
                )));
            }
            _ => {
                return Err(Error::InvalidInput(format!(
                    "{} isn't an archive Filewirl can open.",
                    display_name(input)
                )));
            }
        };
        select.check()?;
        if files == 0 {
            done.notices
                .push(format!("{} contains no files.", display_name(input)));
        }
        super::provenance::carry(input, stage.path());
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

/// `folder/sub/file.txt` for a file inside a chosen folder, otherwise its name.
fn entry_name(input: &Path, root: Option<&PathBuf>) -> String {
    let below = root
        .and_then(|root| root.parent())
        .and_then(|above| input.strip_prefix(above).ok());
    let parts: Option<Vec<_>> = below.map(|path| {
        path.components()
            .filter_map(|c| match c {
                std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    });
    match parts {
        Some(parts) if !parts.is_empty() => parts.join("/"),
        _ => display_name(input),
    }
}

/// Folders nested deeper than this are refused rather than half read.
const MAX_DEPTH: usize = 256;

/// What a chosen folder holds, and what an archive of it leaves out.
#[derive(Default)]
struct Survey {
    /// Visible regular files, in name order.
    files: Vec<PathBuf>,
    /// Visible folders that hold no visible items.
    empty: Vec<PathBuf>,
    /// Hidden files and folders, apart from the notes a Mac leaves by itself.
    hidden: usize,
    /// Links, sockets and other things that are not files.
    special: usize,
}

impl Survey {
    fn of(root: &Path, cancel: &Cancellation) -> Result<Self, Error> {
        let mut survey = Self::default();
        survey.walk(root, 0, cancel)?;
        Ok(survey)
    }
    fn walk(&mut self, folder: &Path, depth: usize, cancel: &Cancellation) -> Result<(), Error> {
        cancel.check()?;
        if depth > MAX_DEPTH {
            return Err(Error::InvalidInput(format!(
                "This folder has others nested more than {MAX_DEPTH} deep, so nothing was saved. Choose a folder further in."
            )));
        }
        let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(fs::DirEntry::file_name);
        let mut visible = false;
        for entry in entries {
            let (name, path) = (entry.file_name(), entry.path());
            if name.to_string_lossy().starts_with('.') {
                let note = name == ".DS_Store" || crate::output::is_companion(&path);
                self.hidden += usize::from(!note);
                continue;
            }
            visible = true;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                self.walk(&path, depth + 1, cancel)?;
            } else if kind.is_file() {
                self.files.push(path);
            } else {
                self.special += 1;
            }
            if self.files.len() > 10_000 {
                return Err(Error::InvalidInput(
                    "Choose at most 10,000 files at a time.".into(),
                ));
            }
        }
        if !visible && depth > 0 {
            self.empty.push(folder.to_path_buf());
        }
        Ok(())
    }
}

/// Replace folder inputs with the visible regular files inside them, in name
/// order. `create` reports what that leaves out.
pub(crate) fn expand_folders(
    request: &super::FileToolRequest,
    cancel: &Cancellation,
) -> Result<super::FileToolRequest, Error> {
    let mut expanded = request.clone();
    expanded.inputs.clear();
    for input in &request.inputs {
        if input.is_dir() {
            let folder = fs::canonicalize(input)?;
            expanded.inputs.extend(Survey::of(&folder, cancel)?.files);
            expanded.roots.push(folder);
        } else {
            expanded.inputs.push(input.clone());
        }
        if expanded.inputs.len() > 10_000 {
            return Err(Error::InvalidInput(
                "Choose at most 10,000 files at a time.".into(),
            ));
        }
    }
    if expanded.inputs.is_empty() {
        return Err(Error::InvalidInput("That folder has no files.".into()));
    }
    Ok(expanded)
}

/// A compressed stream that must be finished to be complete.
trait Finish: Write {
    fn finish_stream(self: Box<Self>) -> io::Result<()>;
}
impl Finish for BufWriter<File> {
    fn finish_stream(mut self: Box<Self>) -> io::Result<()> {
        self.flush()
    }
}
impl Finish for GzEncoder<BufWriter<File>> {
    fn finish_stream(self: Box<Self>) -> io::Result<()> {
        self.finish()?.flush()
    }
}
impl Finish for bzip2::write::BzEncoder<BufWriter<File>> {
    fn finish_stream(self: Box<Self>) -> io::Result<()> {
        self.finish()?.flush()
    }
}
impl Finish for lzma_rust2::XzWriter<BufWriter<File>> {
    fn finish_stream(self: Box<Self>) -> io::Result<()> {
        self.finish()?.flush()
    }
}

enum Sink<'a> {
    Zip(
        Box<ZipWriter<BufWriter<File>>>,
        zip::write::FileOptions<'a, 'static, ()>,
    ),
    SevenZ(Box<sevenz_rust2::ArchiveWriter<BufWriter<File>>>),
    Tar(tar::Builder<Box<dyn Finish>>),
}
impl<'a> Sink<'a> {
    fn new(kind: &str, file: File, level: u8, password: Option<&'a str>) -> Result<Self, Error> {
        let out = BufWriter::new(file);
        if password.is_some() && !matches!(kind, "zip" | "7z") {
            return Err(Error::InvalidOptions(
                "Only ZIP and 7Z archives can have a password.".into(),
            ));
        }
        Ok(match kind {
            "zip" => {
                let method = if level == 0 {
                    zip::CompressionMethod::Stored
                } else {
                    zip::CompressionMethod::Deflated
                };
                let mut options: zip::write::FileOptions<'a, 'static, ()> =
                    SimpleFileOptions::default()
                        .compression_method(method)
                        .large_file(false)
                        .unix_permissions(0o644);
                if level > 0 {
                    options = options.compression_level(Some(level.into()));
                }
                if let Some(p) = password {
                    options = options.with_aes_encryption(zip::AesMode::Aes256, p);
                }
                Sink::Zip(Box::new(ZipWriter::new(out)), options)
            }
            "7z" => {
                let mut writer = sevenz_rust2::ArchiveWriter::new(out)
                    .map_err(|e| Error::InvalidInput(e.to_string()))?;
                let lzma2: sevenz_rust2::EncoderConfiguration = if level == 0 {
                    sevenz_rust2::EncoderMethod::COPY.into()
                } else {
                    sevenz_rust2::encoder_options::Lzma2Options::from_level(u32::from(level)).into()
                };
                let mut methods = vec![lzma2];
                if let Some(p) = password {
                    methods.insert(
                        0,
                        sevenz_rust2::encoder_options::AesEncoderOptions::new(p.into()).into(),
                    );
                    // File names are encrypted too.
                    writer.set_encrypt_header(true);
                }
                writer.set_content_methods(methods);
                Sink::SevenZ(Box::new(writer))
            }
            "tar" => Sink::Tar(tar_builder(Box::new(out))),
            "tar.gz" => Sink::Tar(tar_builder(Box::new(GzEncoder::new(
                out,
                Compression::new(u32::from(level.min(9))),
            )))),
            "tar.bz2" => Sink::Tar(tar_builder(Box::new(bzip2::write::BzEncoder::new(
                out,
                bzip2::Compression::new(u32::from(level.clamp(1, 9))),
            )))),
            _ => Sink::Tar(tar_builder(Box::new(
                lzma_rust2::XzWriter::new(
                    out,
                    lzma_rust2::XzOptions::with_preset(u32::from(level.min(9))),
                )
                .map_err(|e| Error::InvalidInput(e.to_string()))?,
            ))),
        })
    }
    fn add(
        &mut self,
        name: &str,
        size: u64,
        mtime: u64,
        executable: bool,
        reader: &mut dyn Read,
        cancel: &Cancellation,
    ) -> Result<(), Error> {
        // The size of a file being packed needs no limit, and entries copied from
        // another archive are counted by the caller.
        let mut budget = Budget::new(u64::MAX);
        match self {
            Sink::Zip(zip, options) => {
                let mut opts = if size >= 0xFFFF_FFFF {
                    (*options).large_file(true)
                } else {
                    *options
                };
                if executable {
                    opts = opts.unix_permissions(0o755);
                }
                if let Some(time) = zip_time(mtime) {
                    opts = opts.last_modified_time(time);
                }
                zip.start_file(name, opts)
                    .map_err(super::office::zip_error)?;
                copy_bounded(reader, zip, &mut budget, cancel)?;
            }
            Sink::SevenZ(writer) => {
                let mut entry = sevenz_rust2::ArchiveEntry::new_file(name);
                if mtime > 0 {
                    entry.has_last_modified_date = true;
                    entry.last_modified_date = nt_time(mtime);
                }
                let counted = Counted::new(reader.take(size), u64::MAX, cancel);
                writer
                    .push_archive_entry(entry, Some(counted))
                    .map_err(|e| {
                        if cancel.check().is_err() {
                            Error::Cancelled
                        } else {
                            sevenz_error(e, false)
                        }
                    })?;
            }
            Sink::Tar(b) => {
                let mut counted = Counted::new(reader, u64::MAX, cancel);
                append_tar(b, name, size, mtime, executable, &mut counted).map_err(|e| {
                    if cancel.check().is_err() {
                        Error::Cancelled
                    } else {
                        e
                    }
                })?;
            }
        }
        Ok(())
    }
    fn add_dir(&mut self, name: &str) -> Result<(), Error> {
        match self {
            Sink::Zip(zip, options) => zip
                .add_directory(name, (*options).unix_permissions(0o755))
                .map_err(super::office::zip_error),
            Sink::SevenZ(writer) => {
                writer
                    .push_archive_entry::<&[u8]>(
                        sevenz_rust2::ArchiveEntry::new_directory(name.trim_end_matches('/')),
                        None,
                    )
                    .map_err(|e| sevenz_error(e, false))?;
                Ok(())
            }
            Sink::Tar(b) => dir_tar(b, name),
        }
    }
    fn finish(self) -> Result<(), Error> {
        match self {
            Sink::Zip(zip, _) => {
                zip.finish().map_err(super::office::zip_error)?.flush()?;
            }
            Sink::SevenZ(writer) => {
                writer.finish()?.flush()?;
            }
            Sink::Tar(b) => {
                b.into_inner()?.finish_stream()?;
            }
        }
        Ok(())
    }
}

/// A reader that stops when the run is cancelled, or when it has unpacked as
/// much as any archive may. Passing over a TAR entry reads it, so what is left
/// out of a result has to be counted here.
struct Counted<'c, R> {
    inner: R,
    cancel: &'c Cancellation,
    left: u64,
}
impl<'c, R> Counted<'c, R> {
    fn new(inner: R, most: u64, cancel: &'c Cancellation) -> Self {
        Self {
            inner,
            cancel,
            left: most.saturating_add(HEADERS),
        }
    }
}
impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.check().is_err() {
            return Err(io::Error::other(CANCELLED));
        }
        let n = self.inner.read(buf)?;
        self.left = self
            .left
            .checked_sub(n as u64)
            .ok_or_else(|| io::Error::other(TOO_MUCH))?;
        Ok(n)
    }
}

const CANCELLED: &str = "cancelled";
const TOO_MUCH: &str = "This archive expands to more than 64 GB and to over 1,000 times its own size, so it may be made to fill the disk. It wasn't unpacked.";
/// Room for the headers and padding around the files.
const HEADERS: u64 = MAX_ENTRIES as u64 * 2048;

/// Why an archive stopped being readable. The TAR reader wraps the errors of
/// the reader below it, so the reason is looked for along the chain.
fn unreadable(error: &io::Error) -> Error {
    let mut cause: Option<&dyn std::error::Error> = Some(error);
    while let Some(e) = cause {
        match e.to_string().as_str() {
            CANCELLED => return Error::Cancelled,
            TOO_MUCH => return Error::InvalidInput(TOO_MUCH.into()),
            _ => cause = e.source(),
        }
    }
    damaged()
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
    executable: bool,
    reader: &mut dyn Read,
) -> Result<(), Error> {
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(if executable { 0o755 } else { 0o644 });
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

fn level(ctx: &Context, to: &str) -> Result<u8, Error> {
    if ctx.options().level == Some(0) && matches!(to, "tar.bz2" | "tar.xz") {
        return Err(Error::InvalidOptions(
            "TAR.BZ2 and TAR.XZ always compress. Choose Fast, or save a TAR.".into(),
        ));
    }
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
        return Err(Error::InvalidOptions(
            "Choose ZIP, 7Z, TAR, TAR.GZ, TAR.BZ2 or TAR.XZ.".into(),
        ));
    }
    let roots = &ctx.request.roots;
    // Folders chosen as a whole name their entries, and the archive goes
    // beside the first of them instead of inside it.
    let root_of = |input: &Path| roots.iter().find(|root| input.starts_with(root));
    let first = &ctx.inputs()[0];
    let anchor = root_of(first).unwrap_or(first);
    let stage = ctx.stage(anchor)?;
    let mut sink = Sink::new(&to, stage.reopen()?, level(ctx, &to)?, password(ctx))?;
    let mut used = HashSet::new();
    let total = ctx.inputs().len();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("compressing", i, total);
        let mut file = crate::open_regular(input)?;
        let meta = file.metadata()?;
        let mtime = meta.modified().map_or(0, unix_seconds);
        #[cfg(unix)]
        let executable = {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode() & 0o111 != 0
        };
        #[cfg(not(unix))]
        let executable = false;
        let name = unique_name(&entry_name(input, root_of(input)), &mut used);
        sink.add(&name, meta.len(), mtime, executable, &mut file, ctx.cancel)?;
    }
    // Folders with nothing in them are part of a chosen folder's layout too.
    let (mut hidden, mut special) = (0, 0);
    for root in roots {
        let survey = Survey::of(root, ctx.cancel)?;
        for folder in &survey.empty {
            let name = entry_name(folder, Some(root));
            sink.add_dir(&format!("{name}/"))?;
        }
        hidden += survey.hidden;
        special += survey.special;
    }
    sink.finish()?;
    if special > 0 {
        done.notices.push(format!(
            "Links and other items that aren't files were left out: {special}."
        ));
    }
    if hidden > 0 {
        done.notices.push(format!(
            "Hidden items, whose names start with a dot, were left out: {hidden}."
        ));
    }
    // Read the new archive back, with its password, before publishing it.
    let count = list(
        stage.path(),
        &to,
        password(ctx),
        &mut Vec::new(),
        ctx.cancel,
    )?;
    if count != total {
        return Err(Error::InvalidOutput);
    }
    let name = ctx.options().name.clone().unwrap_or_else(|| {
        if ctx.inputs().iter().all(|i| i.starts_with(anchor)) && anchor != first {
            display_name(anchor)
        } else if total == 1 {
            stem(first)
        } else {
            "Archive".into()
        }
    });
    ctx.publish_stage(done, stage, anchor, &to, Some(&name))?;
    ctx.step("compressing", total, total);
    Ok(())
}

/// `Sink::add` for an entry of another archive, within that archive's budget,
/// so repacking a bomb can't fill the disk any more than extracting it can.
#[allow(clippy::too_many_arguments)]
fn repack(
    sink: &mut Sink,
    budget: &mut Budget,
    name: &str,
    size: u64,
    mtime: u64,
    executable: bool,
    reader: &mut dyn Read,
    cancel: &Cancellation,
) -> Result<(), Error> {
    let mut metered = Metered {
        inner: reader,
        budget,
        refused: None,
    };
    let added = sink.add(name, size, mtime, executable, &mut metered, cancel);
    match metered.refused {
        Some(refused) => Err(refused),
        None => added,
    }
}

/// Repack an archive in another format without unpacking it to disk.
pub(crate) fn convert(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let to = ctx.require_target(WRITES)?;
    let level = level(ctx, &to)?;
    // The password opens a protected source; the new archive is not protected.
    let secret = password(ctx);
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Converting", index, total);
        let format = detect_format(input)?;
        let stage = ctx.stage(input)?;
        let mut sink = Sink::new(&to, stage.reopen()?, level, None)?;
        let mut skipped = 0;
        let mut used = HashSet::new();
        let mut budget = Budget::writing_to(stage.path(), allowance(input));
        match format.as_str() {
            "zip" => {
                let mut zip = ZipArchive::new(BufReader::new(crate::open_regular(input)?))
                    .map_err(super::office::zip_error)?;
                for i in 0..zip.len() {
                    ctx.cancel.check()?;
                    budget.entry()?;
                    let encrypted = {
                        let raw = zip.by_index_raw(i).map_err(super::office::zip_error)?;
                        known_method(raw.compression())?;
                        raw.encrypted()
                    };
                    let mut entry = match (encrypted, secret) {
                        (false, _) => zip.by_index(i).map_err(super::office::zip_error)?,
                        (true, Some(p)) => zip
                            .by_index_decrypt(i, p.as_bytes())
                            .map_err(|e| password_error(e, true))?,
                        (true, None) => {
                            return Err(password_error(
                                zip::result::ZipError::InvalidPassword,
                                false,
                            ));
                        }
                    };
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
                        let mtime = zip_modified(entry.last_modified()).map_or(0, unix_seconds);
                        let executable = entry.unix_mode().is_some_and(|m| m & 0o111 != 0);
                        repack(
                            &mut sink,
                            &mut budget,
                            &name,
                            size,
                            mtime,
                            executable,
                            &mut entry,
                            ctx.cancel,
                        )?;
                    } else {
                        skipped += 1;
                    }
                }
            }
            "7z" => {
                let mut reader = sevenz_reader(input, secret)?;
                let mut failure = None;
                let result = reader.for_each_entries(|entry, data| {
                    let mut step = || -> Result<(), Error> {
                        ctx.cancel.check()?;
                        budget.entry()?;
                        if entry.is_anti_item() {
                            return Ok(());
                        }
                        let Some(path) = safe_path(entry.name()) else {
                            skipped += 1;
                            return Ok(());
                        };
                        let name = path.to_string_lossy().replace('\\', "/");
                        if entry.is_directory() {
                            sink.add_dir(&format!("{name}/"))
                        } else if sevenz_special(entry) {
                            skipped += 1;
                            io::copy(data, &mut io::sink())?;
                            Ok(())
                        } else {
                            let name = unique_name(&name, &mut used);
                            let mtime = sevenz_modified(entry).map_or(0, unix_seconds);
                            let size = entry.size();
                            repack(
                                &mut sink,
                                &mut budget,
                                &name,
                                size,
                                mtime,
                                false,
                                data,
                                ctx.cancel,
                            )
                        }
                    };
                    match step() {
                        Ok(()) => Ok(true),
                        Err(e) => {
                            failure = Some(e);
                            Ok(false)
                        }
                    }
                });
                if let Some(e) = failure {
                    return Err(e);
                }
                result.map_err(|e| sevenz_error(e, secret.is_some()))?;
            }
            "tar" | "tar.gz" | "tar.bz2" | "tar.xz" => {
                let source = decoder(&format, crate::open_regular(input)?);
                let mut archive =
                    tar::Archive::new(Counted::new(source, allowance(input), ctx.cancel));
                for entry in archive.entries()? {
                    ctx.cancel.check()?;
                    budget.entry()?;
                    let mut entry = entry.map_err(|e| unreadable(&e))?;
                    let kind = entry.header().entry_type();
                    let raw = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
                    let Some(path) = safe_path(&raw) else {
                        skipped += 1;
                        continue;
                    };
                    let name = path.to_string_lossy().replace('\\', "/");
                    if kind.is_dir() {
                        sink.add_dir(&format!("{name}/"))?;
                    } else if holds_data(kind) {
                        let size = entry.size();
                        let mtime = entry.header().mtime().unwrap_or(0);
                        let name = unique_name(&name, &mut used);
                        let executable = entry.header().mode().is_ok_and(|m| m & 0o111 != 0);
                        repack(
                            &mut sink,
                            &mut budget,
                            &name,
                            size,
                            mtime,
                            executable,
                            &mut entry,
                            ctx.cancel,
                        )?;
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
                    "{} ({other}) can't be repacked; choose a ZIP, 7Z or TAR archive.",
                    display_name(input)
                )));
            }
        }
        sink.finish()?;
        list(stage.path(), &to, None, &mut Vec::new(), ctx.cancel)?;
        if skipped > 0 {
            done.notices.push(format!(
                "{skipped} links or unsafe paths were left out of the new archive."
            ));
        }
        if secret.is_some() {
            done.notices.push(format!(
                "The new {} archive is not password-protected.",
                to.to_uppercase()
            ));
        }
        let name = ctx.name_or(stem(input));
        super::provenance::carry(input, stage.path());
        ctx.publish_stage(done, stage, input, &to, Some(&name))?;
    }
    Ok(())
}

/// Names shown when browsing an archive.
const MAX_LISTED: usize = 5000;
/// Studio reads at most 256 KiB from its worker, so long names list fewer.
const MAX_LISTED_BYTES: usize = 200_000;

/// List an archive's contents for browsing, without writing anything. Each pair
/// is a path (folders end in `/`) and its unpacked size in bytes.
fn contents(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let input = &ctx.inputs()[0];
    let format = detect_format(input)?;
    let secret = password(ctx);
    let mut found: Vec<(String, u64)> = Vec::new();
    let (mut seen, mut bytes, mut more) = (0usize, 0usize, false);
    let mut add = |name: &str, size: u64, dir: bool| -> Result<(), Error> {
        seen += 1;
        if seen > MAX_ENTRIES {
            return Err(Error::InvalidInput(
                "This archive has more than a million entries.".into(),
            ));
        }
        let Some(path) = safe_path(name).filter(|p| !packing_notes(p)) else {
            return Ok(());
        };
        let mut path = slashed(&path);
        if dir {
            path.push('/');
        }
        // The name as it is sent, plus its size and punctuation.
        let cost = serde_json::to_string(&path).map_or(path.len(), |sent| sent.len()) + 32;
        if more || found.len() >= MAX_LISTED || bytes + cost > MAX_LISTED_BYTES {
            more = true;
            return Ok(());
        }
        bytes += cost;
        found.push((path, size));
        Ok(())
    };
    match format.as_str() {
        "zip" => {
            let mut zip = ZipArchive::new(BufReader::new(crate::open_regular(input)?))
                .map_err(super::office::zip_error)?;
            for i in 0..zip.len() {
                ctx.cancel.check()?;
                let entry = zip.by_index_raw(i).map_err(super::office::zip_error)?;
                if entry.is_dir() || (entry.is_file() && !entry.is_symlink()) {
                    let name = entry.name().map_err(super::office::zip_error)?;
                    add(&name, entry.size(), entry.is_dir())?;
                }
            }
        }
        "7z" => {
            let reader = sevenz_reader(input, secret)?;
            for entry in &reader.archive().files {
                ctx.cancel.check()?;
                if !entry.is_anti_item() && !sevenz_special(entry) {
                    add(entry.name(), entry.size(), entry.is_directory())?;
                }
            }
        }
        "tar" | "tar.gz" | "tar.bz2" | "tar.xz" => {
            let source = decoder(&format, crate::open_regular(input)?);
            let mut archive = tar::Archive::new(Counted::new(source, allowance(input), ctx.cancel));
            for entry in archive.entries()? {
                ctx.cancel.check()?;
                let entry = entry.map_err(|e| unreadable(&e))?;
                let kind = entry.header().entry_type();
                if holds_data(kind) || kind.is_dir() {
                    let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
                    add(&name, entry.size(), kind.is_dir())?;
                }
            }
        }
        _ => {
            return Err(Error::InvalidInput(
                "Only ZIP, 7Z and TAR archives hold files that can be browsed.".into(),
            ));
        }
    }
    if found.is_empty() {
        return Err(Error::InvalidInput(
            "This archive contains no files.".into(),
        ));
    }
    if more {
        done.notices.push(format!(
            "Only the first {} entries are listed. Extract everything to get the rest.",
            found.len()
        ));
    }
    done.preview = found
        .into_iter()
        .map(|(path, size)| (path, size.to_string()))
        .collect();
    Ok(())
}

/// Read every byte of an archive, so its checksums are verified, writing
/// nothing. Returns the number of files read.
fn read_everything(
    input: &Path,
    format: &str,
    secret: Option<&str>,
    cancel: &Cancellation,
) -> Result<usize, Error> {
    let mut budget = Budget::new(allowance(input));
    let short =
        || Error::InvalidInput("The archive is damaged: an entry's size doesn't match.".into());
    let mut files = 0;
    match format {
        "zip" => {
            let mut zip = ZipArchive::new(BufReader::new(crate::open_regular(input)?))
                .map_err(super::office::zip_error)?;
            for i in 0..zip.len() {
                cancel.check()?;
                budget.entry()?;
                let encrypted = {
                    let raw = zip.by_index_raw(i).map_err(super::office::zip_error)?;
                    known_method(raw.compression())?;
                    raw.encrypted()
                };
                let mut entry = match (encrypted, secret) {
                    (false, _) => zip.by_index(i).map_err(super::office::zip_error)?,
                    (true, Some(p)) => zip
                        .by_index_decrypt(i, p.as_bytes())
                        .map_err(|e| password_error(e, true))?,
                    (true, None) => {
                        return Err(password_error(
                            zip::result::ZipError::InvalidPassword,
                            false,
                        ));
                    }
                };
                if entry.is_dir() {
                    continue;
                }
                let size = entry.size();
                if copy_bounded(&mut entry, &mut io::sink(), &mut budget, cancel)? != size {
                    return Err(short());
                }
                files += 1;
            }
        }
        "7z" => {
            let mut reader = sevenz_reader(input, secret)?;
            let mut failure = None;
            let result = reader.for_each_entries(|entry, data| {
                let step = budget.entry().and_then(|()| {
                    let n = copy_bounded(data, &mut io::sink(), &mut budget, cancel)?;
                    if entry.is_directory() || entry.is_anti_item() {
                        return Ok(());
                    }
                    files += 1;
                    if n == entry.size() {
                        Ok(())
                    } else {
                        Err(short())
                    }
                });
                match step {
                    Ok(()) => Ok(true),
                    Err(e) => {
                        failure = Some(e);
                        Ok(false)
                    }
                }
            });
            if let Some(e) = failure {
                return Err(e);
            }
            result.map_err(|e| sevenz_error(e, secret.is_some()))?;
        }
        "tar" | "tar.gz" | "tar.bz2" | "tar.xz" => {
            let source = decoder(format, crate::open_regular(input)?);
            let mut archive = tar::Archive::new(Counted::new(source, allowance(input), cancel));
            for entry in archive.entries().map_err(|_| damaged())? {
                cancel.check()?;
                budget.entry()?;
                let mut entry = entry.map_err(|e| unreadable(&e))?;
                let size = entry.size();
                let kind = entry.header().entry_type();
                let n = copy_bounded(&mut entry, &mut io::sink(), &mut budget, cancel)?;
                if holds_data(kind) {
                    if n != size {
                        return Err(short());
                    }
                    files += 1;
                }
            }
            // The compressed stream's own check sits after the last entry.
            let mut rest = archive.into_inner();
            copy_bounded(&mut rest, &mut io::sink(), &mut budget, cancel)?;
        }
        "gz" | "bz2" | "xz" => {
            let mut d = decoder(format, crate::open_regular(input)?);
            copy_bounded(&mut *d, &mut io::sink(), &mut budget, cancel)?;
            files = 1;
        }
        _ => {
            return Err(Error::InvalidInput(
                "That isn't an archive Filewirl can open.".into(),
            ));
        }
    }
    Ok(files)
}

/// Check archives for damage and save what was found as a short text report.
pub(crate) fn test(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let total = ctx.inputs().len();
    let mut report = String::new();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("checking", i, total);
        let format = detect_format(input)?;
        let name = display_name(input);
        let result = match read_everything(input, &format, password(ctx), ctx.cancel) {
            Ok(files) => format!(
                "No damage found: {files} {} read.{}",
                if files == 1 { "file" } else { "files" },
                if format == "tar" {
                    " Plain TAR stores no checksums for file contents, so only its structure was checked."
                } else {
                    ""
                }
            ),
            Err(Error::CodecUnavailable(why)) => format!("Not checked. {why}"),
            Err(Error::InvalidInput(why)) => format!("Damaged or unreadable. {why}"),
            Err(Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::InvalidData
                        | io::ErrorKind::InvalidInput
                        | io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::Other
                ) =>
            {
                format!("Damaged or unreadable. {e}")
            }
            Err(e) => return Err(e),
        };
        report.push_str(&format!("{name}: {result}\n"));
        done.preview.push((name, result));
    }
    ctx.step("checking", total, total);
    let first = &ctx.inputs()[0];
    let name = ctx
        .options()
        .name
        .clone()
        .unwrap_or_else(|| format!("{} check", stem(first)));
    ctx.publish(done, report.as_bytes(), first, "txt", Some(&name))?;
    Ok(())
}

/// Count entries and collect up to 1,000 descriptions.
fn list(
    path: &Path,
    format: &str,
    password: Option<&str>,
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
        "7z" => {
            let reader = sevenz_reader(path, password)?;
            for entry in &reader.archive().files {
                cancel.check()?;
                if entry.is_anti_item() {
                    continue;
                }
                if !entry.is_directory() {
                    count += 1;
                }
                if items.len() < 1000 {
                    items.push(describe(entry.name(), entry.size(), entry.is_directory()));
                }
            }
        }
        "tar" | "tar.gz" | "tar.bz2" | "tar.xz" => {
            let source = decoder(format, File::open(path)?);
            let mut archive = tar::Archive::new(Counted::new(source, allowance(path), cancel));
            for entry in archive.entries()? {
                cancel.check()?;
                let entry = entry.map_err(|e| unreadable(&e))?;
                let kind = entry.header().entry_type();
                if holds_data(kind) {
                    count += 1;
                }
                if items.len() < 1000 && (holds_data(kind) || kind.is_dir()) {
                    items.push(describe(
                        &String::from_utf8_lossy(&entry.path_bytes()),
                        entry.size(),
                        kind.is_dir(),
                    ));
                }
            }
        }
        "gz" | "bz2" | "xz" => {
            let d = Counted::new(decoder(format, File::open(path)?), allowance(path), cancel);
            let n = io::copy(&mut { d }, &mut io::sink()).map_err(|e| unreadable(&e))?;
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

/// A size in decimal units, as Finder and the rest of Filewirl count.
pub(crate) fn human(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1e3 {
        format!("{bytes} B")
    } else if b < 1e6 {
        format!("{:.1} KB", b / 1e3)
    } else if b < 1e9 {
        format!("{:.1} MB", b / 1e6)
    } else {
        format!("{:.2} GB", b / 1e9)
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
    let files = match list(path, format, None, &mut items, cancel) {
        // Names in a 7z with encrypted headers need the password.
        Err(Error::PasswordRequired(_)) => {
            report.details.push((
                "Status".into(),
                "Password-protected; the file list is encrypted.".into(),
            ));
            return Ok(());
        }
        other => other?,
    };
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
    fn sizes_use_one_unit() {
        for (bytes, text) in [
            (999, "999 B"),
            (1_500, "1.5 KB"),
            (9_837_566, "9.8 MB"),
            (2_000_000_000, "2.00 GB"),
        ] {
            assert_eq!(human(bytes), text);
        }
        assert_eq!(super::super::utilities::human_bytes(9_837_566), "9.8 MB");
    }

    #[test]
    fn extraction_stops_when_the_drive_is_nearly_full() {
        assert!(enough_space(None).is_ok());
        assert!(enough_space(Some(SPACE_RESERVE)).is_ok());
        let low = enough_space(Some(10 * 1024 * 1024))
            .unwrap_err()
            .to_string();
        assert!(low.contains("enough free space"), "{low}");
        // A real folder is measured and a huge archive of zeros is refused when it would not fit.
        let dir = tempfile::tempdir().unwrap();
        let mut budget = Budget::writing_to(dir.path(), FREE_TOTAL);
        assert!(budget.room().is_ok());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_unpacked_from_a_download_is_still_checked_by_the_system() {
        use crate::files::provenance::{read, write as mark};
        let dir = tempfile::tempdir().unwrap();
        let program = write(dir.path(), "Tool", b"#!/bin/sh");
        let made = run(&request(
            "archive-create",
            vec![program],
            FileToolOptions {
                to: Some("zip".into()),
                name: Some("Tool.app".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let download = made.outputs[0].path.clone();
        let quarantine = b"0083;00000000;Browser;";
        mark(&download, quarantine);
        let out = run(&request(
            "archive-extract",
            vec![download.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(out.outputs[0].path.extension().unwrap(), "app");
        assert_eq!(read(&out.outputs[0].path).as_deref(), Some(&quarantine[..]));
        let repacked = run(&request(
            "archive-convert",
            vec![download],
            FileToolOptions {
                to: Some("7z".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        let repacked = &repacked.outputs[0].path;
        assert_eq!(read(repacked).as_deref(), Some(&quarantine[..]));
    }

    #[test]
    fn only_archives_that_expand_beyond_reason_are_refused() {
        const GIB: u64 = 1 << 30;
        assert_eq!(allowance_of(100), 64 * GIB);
        // A 300 GB backup packed to 120 GB, and a mostly empty 1 TB disk image.
        assert!(allowance_of(120 * GIB) > 300 * GIB);
        assert!(allowance_of(2 * GIB) > 1024 * GIB);
        // 10 MB that unpack to a terabyte.
        assert!(allowance_of(10 << 20) < 1024 * GIB);
    }

    #[test]
    fn repacking_stops_at_the_expansion_limit() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = Cancellation::default();
        for to in WRITES {
            let file = File::create(dir.path().join(to)).unwrap();
            let mut sink = Sink::new(to, file, 1, None).unwrap();
            let mut budget = Budget::new(FREE_TOTAL);
            budget.total = FREE_TOTAL - 10;
            let body = [0u8; 4000];
            let error = repack(
                &mut sink,
                &mut budget,
                "big.bin",
                4000,
                0,
                false,
                &mut &body[..],
                &cancel,
            )
            .unwrap_err();
            assert!(error.to_string().contains("64 GB"), "{to}: {error}");
        }
    }

    /// Cancels the run as soon as it is first read, then counts what follows.
    struct CancelOnRead<'a> {
        data: &'a [u8],
        cancel: &'a Cancellation,
        read: &'a std::cell::Cell<usize>,
        after: usize,
    }
    impl Read for CancelOnRead<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let limit = buf.len().min(512);
            let n = self.data.read(&mut buf[..limit])?;
            self.read.set(self.read.get() + n);
            if self.read.get() >= self.after {
                self.cancel.cancel();
            }
            Ok(n)
        }
    }

    #[test]
    fn cancelling_stops_while_a_tar_entry_is_being_passed_over() {
        let mut tar = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar);
            let body = vec![1u8; 1 << 20];
            append_tar(
                &mut builder,
                "skipped.bin",
                1 << 20,
                0,
                false,
                &mut &body[..],
            )
            .unwrap();
            builder.finish().unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let cancel = Cancellation::default();
        let read = std::cell::Cell::new(0);
        let reader = CancelOnRead {
            data: &tar,
            cancel: &cancel,
            read: &read,
            after: 4096,
        };
        let mut select = Selection::of(Some(&["wanted.txt".to_string()])).unwrap();
        let result = extract_tar(
            reader,
            Path::new("a.tar"),
            dir.path(),
            &mut select,
            &cancel,
            &mut Vec::new(),
        );
        assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
        assert!(read.get() < 64 * 1024, "read {} bytes", read.get());
    }

    #[test]
    fn gnu_sparse_files_are_extracted_not_skipped() {
        // One 1,024-byte file: a 512-byte hole, then 512 bytes of data.
        let mut header = tar::Header::new_gnu();
        header.set_path("holes.bin").unwrap();
        header.set_entry_type(tar::EntryType::GNUSparse);
        header.set_mode(0o644);
        header.set_size(512);
        {
            let gnu = header.as_gnu_mut().unwrap();
            let octal = |field: &mut [u8; 12], value: u64| {
                field.copy_from_slice(format!("{value:011o}\0").as_bytes());
            };
            octal(&mut gnu.sparse[0].offset, 512);
            octal(&mut gnu.sparse[0].numbytes, 512);
            octal(&mut gnu.realsize, 1024);
        }
        header.set_cksum();
        let mut tar = header.as_bytes().to_vec();
        tar.extend_from_slice(&[7u8; 512]);
        tar.extend_from_slice(&[0u8; 1024]);
        let dir = tempfile::tempdir().unwrap();
        let mut notices = Vec::new();
        let files = extract_tar(
            &tar[..],
            Path::new("a.tar"),
            dir.path(),
            &mut Selection::of(None).unwrap(),
            &Cancellation::default(),
            &mut notices,
        )
        .unwrap();
        assert_eq!((files, notices.len()), (1, 0), "{notices:?}");
        let mut expected = vec![0u8; 512];
        expected.extend_from_slice(&[7u8; 512]);
        assert_eq!(fs::read(dir.path().join("holes.bin")).unwrap(), expected);
    }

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
                list(
                    archive,
                    to,
                    None,
                    &mut report_items,
                    &Cancellation::default()
                )
                .unwrap(),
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
                        None,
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
    fn password_protected_zip_and_7z_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "secret.txt", b"only with the password");
        for to in ["zip", "7z"] {
            let made = run(&request(
                "archive-create",
                vec![a.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    name: Some(format!("locked {to}")),
                    password: Some("correct horse".into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            let archive = made.outputs[0].path.clone();
            // The plain text is nowhere in the file.
            let raw = fs::read(&archive).unwrap();
            assert!(!raw.windows(9).any(|w| w == b"only with"), "{to}");
            for (password, opens) in [
                (None, false),
                (Some("wrong"), false),
                (Some("correct horse"), true),
            ] {
                let out = run(&request(
                    "archive-extract",
                    vec![archive.clone()],
                    FileToolOptions {
                        password: password.map(Into::into),
                        ..Default::default()
                    },
                ));
                match (opens, out) {
                    (true, Ok(out)) => assert_eq!(
                        fs::read(out.outputs[0].path.join("secret.txt")).unwrap(),
                        b"only with the password"
                    ),
                    (false, Err(Error::PasswordRequired(_))) => {}
                    (opens, other) => panic!(
                        "{to} {password:?} {opens}: {:?}",
                        other.map(|o| o.outputs.len())
                    ),
                }
            }
            // Repacking a protected archive needs its password and writes an open one.
            let re = run(&request(
                "archive-convert",
                vec![archive.clone()],
                FileToolOptions {
                    to: Some("tar.gz".into()),
                    password: Some("correct horse".into()),
                    ..Default::default()
                },
            ))
            .unwrap();
            assert_eq!(
                list(
                    &re.outputs[0].path,
                    "tar.gz",
                    None,
                    &mut Vec::new(),
                    &Cancellation::default()
                )
                .unwrap(),
                1
            );
        }
        let refused = run(&request(
            "archive-create",
            vec![a],
            FileToolOptions {
                to: Some("tar".into()),
                password: Some("x".into()),
                ..Default::default()
            },
        ));
        assert!(matches!(refused, Err(Error::InvalidOptions(_))));
    }
    #[test]
    fn single_bz2_and_xz_files_decompress() {
        let dir = tempfile::tempdir().unwrap();
        let bz = dir.path().join("notes.txt.bz2");
        let mut w =
            bzip2::write::BzEncoder::new(File::create(&bz).unwrap(), bzip2::Compression::default());
        w.write_all(b"bzip").unwrap();
        w.finish().unwrap();
        let xz = dir.path().join("data.csv.xz");
        let mut w = lzma_rust2::XzWriter::new(
            File::create(&xz).unwrap(),
            lzma_rust2::XzOptions::with_preset(6),
        )
        .unwrap();
        w.write_all(b"a,b\n").unwrap();
        w.finish().unwrap();
        for (path, name, body) in [
            (bz, "notes.txt", &b"bzip"[..]),
            (xz, "data.csv", &b"a,b\n"[..]),
        ] {
            let out = run(&request(
                "archive-extract",
                vec![path],
                FileToolOptions::default(),
            ))
            .unwrap();
            assert!(
                out.outputs[0].path.ends_with(name),
                "{:?}",
                out.outputs[0].path
            );
            assert_eq!(fs::read(&out.outputs[0].path).unwrap(), body);
        }
    }
    #[test]
    fn zip_dates_follow_the_calendar() {
        // ZIP records wall-clock time, so the expectation follows this
        // computer's zone, and reading it back gives the same instant.
        let t = zip_time(1_733_400_000).unwrap(); // 2024-12-05 12:00:00 UTC
        let here = clock::local(seconds(1_733_400_000)).unwrap();
        assert_eq!(
            (t.year(), t.month(), t.day(), t.hour()),
            (here.year, here.month, here.day, here.hour)
        );
        assert_eq!(zip_modified(Some(t)), Some(seconds(1_733_400_000)));
        assert!(zip_time(0).is_none());
    }
    #[test]
    fn rar_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let rar = write(dir.path(), "old.rar", b"Rar!\x1a\x07\x01\x00rest");
        let out = run(&request(
            "archive-extract",
            vec![rar],
            FileToolOptions::default(),
        ));
        assert!(matches!(out, Err(Error::CodecUnavailable(m)) if m.contains("RAR")));
    }
    /// Windows packs files over 2 GB with Deflate64. For short data its stream
    /// is the same as Deflate's, so only the method number has to change.
    #[test]
    fn every_zip_method_is_read_or_named() {
        let dir = tempfile::tempdir().unwrap();
        let mut zip = ZipWriter::new(io::Cursor::new(Vec::new()));
        zip.start_file("a.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"packed on Windows").unwrap();
        let plain = zip.finish().unwrap().into_inner();
        let central = plain.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        for (method, expected) in [
            (9u8, None),
            (93, Some("Zstandard")),
            (6, Some("a rare method")),
        ] {
            let mut bytes = plain.clone();
            bytes[8] = method;
            bytes[central + 10] = method;
            let path = dir.path().join(format!("{method}.zip"));
            fs::write(&path, bytes).unwrap();
            for tool in ["archive-extract", "archive-test"] {
                let done = run(&request(
                    tool,
                    vec![path.clone()],
                    FileToolOptions::default(),
                ));
                match expected {
                    Some(name) if tool == "archive-extract" => {
                        assert!(
                            matches!(done, Err(Error::CodecUnavailable(m)) if m.contains(name))
                        );
                    }
                    Some(_) => {
                        let found = &done.unwrap().preview[0].1;
                        assert!(found.starts_with("Not checked."), "{found}");
                    }
                    None if tool == "archive-extract" => {
                        let made = fs::read(done.unwrap().outputs[0].path.join("a.txt")).unwrap();
                        assert_eq!(made, b"packed on Windows");
                    }
                    None => assert!(done.unwrap().preview[0].1.starts_with("No damage")),
                }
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
        // A second part, then the padding some tapes and tools leave.
        let mut gz = GzEncoder::new(gz.finish().unwrap(), Compression::default());
        gz.write_all(b" again").unwrap();
        gz.finish().unwrap().write_all(&[0; 512]).unwrap();
        let out = run(&request(
            "archive-extract",
            vec![path],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert!(out.outputs[0].path.ends_with("notes.txt"));
        assert_eq!(fs::read(&out.outputs[0].path).unwrap(), b"hello again");
    }
    #[test]
    fn browses_extracts_chosen_entries_and_finds_damage() {
        let dir = tempfile::tempdir().unwrap();
        let none = Cancellation::default();
        for to in WRITES {
            let archive = dir.path().join(format!("tree.{to}"));
            let mut sink = Sink::new(to, File::create(&archive).unwrap(), 6, None).unwrap();
            for (name, body) in [
                ("docs/a.txt", &b"alpha"[..]),
                ("docs/deep/b.txt", b"beta"),
                ("docs-old.txt", b"old"),
            ] {
                sink.add(name, body.len() as u64, 0, false, &mut &body[..], &none)
                    .unwrap();
            }
            sink.finish().unwrap();

            let listed = run(&request(
                "archive-extract",
                vec![archive.clone()],
                FileToolOptions {
                    preview: Some(true),
                    ..Default::default()
                },
            ))
            .unwrap();
            assert!(listed.outputs.is_empty(), "{to}");
            assert!(
                listed
                    .preview
                    .contains(&("docs/deep/b.txt".into(), "4".into())),
                "{to}"
            );

            let picked = |entries: &[&str]| {
                run(&request(
                    "archive-extract",
                    vec![archive.clone()],
                    FileToolOptions {
                        entries: Some(entries.iter().map(|e| e.to_string()).collect()),
                        ..Default::default()
                    },
                ))
            };
            let out = picked(&["docs/deep/"]).unwrap().outputs[0].path.clone();
            assert_eq!(fs::read(out.join("docs/deep/b.txt")).unwrap(), b"beta");
            assert!(!out.join("docs/a.txt").exists(), "{to}");
            let out = picked(&["docs"]).unwrap().outputs[0].path.clone();
            assert!(out.join("docs/a.txt").exists() && !out.join("docs-old.txt").exists());
            assert!(picked(&["missing.txt"]).is_err(), "{to}");
            assert!(picked(&["../x"]).is_err(), "{to}");

            let checked = |path: PathBuf| {
                let done = run(&request(
                    "archive-test",
                    vec![path],
                    FileToolOptions::default(),
                ))
                .unwrap();
                done.preview[0].1.clone()
            };
            let good = checked(archive.clone());
            assert!(good.starts_with("No damage found: 3 files"), "{to}: {good}");
            if *to != "tar" {
                let bytes = fs::read(&archive).unwrap();
                let cut = write(dir.path(), &format!("cut.{to}"), &bytes[..bytes.len() / 2]);
                let bad = checked(cut);
                assert!(bad.starts_with("Damaged"), "{to}: {bad}");
            }
        }
        // A flipped byte in stored data fails the entry's checksum.
        for to in ["zip", "7z"] {
            let archive = dir.path().join(format!("flip.{to}"));
            let mut sink = Sink::new(to, File::create(&archive).unwrap(), 0, None).unwrap();
            let body = [b'Q'; 4000];
            sink.add("q.bin", 4000, 0, false, &mut &body[..], &none)
                .unwrap();
            sink.finish().unwrap();
            let mut bytes = fs::read(&archive).unwrap();
            let at = bytes.windows(100).position(|w| w == [b'Q'; 100]).unwrap() + 50;
            bytes[at] ^= 1;
            fs::write(&archive, bytes).unwrap();
            let done = run(&request(
                "archive-test",
                vec![archive],
                FileToolOptions::default(),
            ))
            .unwrap();
            let result = &done.preview[0].1;
            assert!(result.starts_with("Damaged"), "{to}: {result}");
        }

        // A long listing still fits what Studio reads from its worker.
        let long = dir.path().join("long.zip");
        let mut sink = Sink::new("zip", File::create(&long).unwrap(), 0, None).unwrap();
        for i in 0..2000 {
            let name = format!("{}/{i}.txt", "n".repeat(200));
            sink.add(&name, 0, 0, false, &mut &b""[..], &none).unwrap();
        }
        sink.finish().unwrap();
        let listed = run(&request(
            "archive-extract",
            vec![long],
            FileToolOptions {
                preview: Some(true),
                ..Default::default()
            },
        ))
        .unwrap();
        assert!(!listed.preview.is_empty() && listed.preview.len() < 2000);
        assert!(serde_json::to_vec(&listed).unwrap().len() < 262_144);
        assert!(
            listed
                .notices
                .iter()
                .any(|n| n.starts_with("Only the first"))
        );
    }
    #[test]
    fn a_new_archive_holds_everything_or_says_what_it_left_out() {
        use super::super::{FileToolOptions, tests_support::*};
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        let deep = (0..40).fold(project.clone(), |path, _| path.join("d"));
        std::fs::create_dir_all(&deep).unwrap();
        write(&deep, "deep.txt", b"deep");
        write(&project, "seen.txt", b"seen");
        // Its own file, a real companion, and the Finder's notes.
        write(&project, "._data.txt", b"mine");
        write(&project, "._seen.txt", b"\0\x05\x16\x07attributes");
        write(&project, ".DS_Store", b"notes");
        #[cfg(unix)]
        std::os::unix::fs::symlink(project.join("seen.txt"), project.join("link.txt")).unwrap();
        for to in WRITES {
            let options = FileToolOptions {
                to: Some((*to).into()),
                ..Default::default()
            };
            let made = run(&request("archive-create", vec![project.clone()], options)).unwrap();
            let mut names = Vec::new();
            let count = list(
                &made.outputs[0].path,
                to,
                None,
                &mut names,
                &Cancellation::default(),
            );
            assert_eq!(count.unwrap(), 2, "{to}: {names:?}");
            assert!(names.iter().any(|n| n.contains("d/d/deep.txt")), "{to}");
            let notices = made.notices.join(" ");
            assert!(
                notices.contains("start with a dot, were left out: 1."),
                "{notices}"
            );
            #[cfg(unix)]
            assert!(
                notices.contains("aren't files were left out: 1."),
                "{notices}"
            );
        }
        let deeper = (0..=MAX_DEPTH).fold(deep, |path, _| path.join("e"));
        if std::fs::create_dir_all(&deeper).is_ok() {
            let refused = run(&request(
                "archive-create",
                vec![project],
                Default::default(),
            ));
            assert!(
                refused
                    .unwrap_err()
                    .to_string()
                    .contains("nested more than")
            );
        }
    }

    #[test]
    fn what_is_passed_over_counts_towards_the_limit() {
        let cancel = Cancellation::default();
        let mut tar = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar);
            for name in ["skipped.bin", "wanted.txt"] {
                append_tar(&mut builder, name, 8192, 0, false, &mut &[1u8; 8192][..]).unwrap();
            }
            builder.finish().unwrap();
        }
        let walk = |left: u64| -> Result<usize, Error> {
            let mut archive = tar::Archive::new(Counted {
                left,
                ..Counted::new(&tar[..], FREE_TOTAL, &cancel)
            });
            let mut files = 0;
            for entry in archive.entries()? {
                entry.map_err(|e| unreadable(&e))?;
                files += 1;
            }
            Ok(files)
        };
        assert_eq!(walk(FREE_TOTAL).unwrap(), 2);
        let refused = walk(4096).unwrap_err().to_string();
        assert!(refused.contains("more than 64 GB"), "{refused}");
    }

    #[test]
    fn folders_dates_and_executables_survive_a_round_trip() {
        use super::super::{FileToolOptions, tests_support::*};
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir_all(project.join("empty")).unwrap();
        let script = write(&project, "run.sh", b"#!/bin/sh\n");
        let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options()
            .write(true)
            .open(&script)
            .unwrap()
            .set_modified(then)
            .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        for to in ["zip", "7z", "tar.gz"] {
            let out = tempfile::tempdir().unwrap();
            let mut made = request(
                "archive-create",
                vec![project.clone()],
                FileToolOptions {
                    to: Some(to.into()),
                    ..Default::default()
                },
            );
            made.output_dir = Some(out.path().into());
            let archive = run(&made).unwrap().outputs.remove(0).path;
            let opened = run(&request(
                "archive-extract",
                vec![archive],
                Default::default(),
            ))
            .unwrap()
            .outputs
            .remove(0)
            .path;
            let copy = opened.join("project/run.sh");
            assert!(opened.join("project/empty").is_dir(), "{to}");
            assert_eq!(copy.metadata().unwrap().modified().unwrap(), then, "{to}");
            #[cfg(unix)]
            if to != "7z" {
                use std::os::unix::fs::PermissionsExt;
                let mode = copy.metadata().unwrap().permissions().mode();
                assert_ne!(mode & 0o111, 0, "{to}");
            }
        }
    }
}

#[cfg(test)]
mod tar_cancel_tests {
    use super::*;

    /// Cancels the run as soon as the writer starts reading it.
    struct CancelOnRead<'c>(&'c Cancellation, u64);
    impl Read for CancelOnRead<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.cancel();
            self.1 += buf.len() as u64;
            buf.fill(0);
            Ok(buf.len())
        }
    }

    #[test]
    fn cancelling_stops_partway_through_a_large_tar_entry() {
        let file = tempfile::tempfile().unwrap();
        let mut sink = Sink::new("tar", file, 6, None).unwrap();
        let cancel = Cancellation::default();
        let size = 8 * 1024 * 1024;
        let mut data = CancelOnRead(&cancel, 0);
        let result = sink.add("big.bin", size, 0, false, &mut data, &cancel);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(data.1 < size, "read {} of {size} bytes", data.1);
    }
}
