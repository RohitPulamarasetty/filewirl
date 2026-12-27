//! General file utilities: reports, checksum manifests, duplicate finding,
//! comparison, batch renaming and splitting or joining large files. Nothing
//! here deletes a file. Renaming in place is the only route that changes an
//! original, and only its name: it is planned in full, checked for clashes
//! and applied with exclusive renames that are undone if any step fails.
use super::{Context, FileToolCompleted, display_name, stem};
use crate::{Cancellation, Error};
use sha2::Digest;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Write as _,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Hash algorithms offered for manifests. SHA-256 is the default; MD5 and
/// SHA-1 exist only to match checksums other tools publish.
pub(super) const ALGORITHMS: &[&str] = &["sha256", "sha512", "sha1", "md5"];
const BUFFER: usize = 1 << 20;

enum Hasher {
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
    Sha1(sha1::Sha1),
    Md5(md5::Md5),
}
impl Hasher {
    fn new(algorithm: &str) -> Result<Self, Error> {
        Ok(match algorithm {
            "sha256" => Self::Sha256(sha2::Sha256::new()),
            "sha512" => Self::Sha512(sha2::Sha512::new()),
            "sha1" => Self::Sha1(sha1::Sha1::new()),
            "md5" => Self::Md5(md5::Md5::new()),
            other => {
                return Err(Error::InvalidOptions(format!(
                    "{other} isn't a checksum Filewirl calculates. Choose SHA-256, SHA-512, SHA-1 or MD5."
                )));
            }
        })
    }
    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha256(h) => h.update(bytes),
            Self::Sha512(h) => h.update(bytes),
            Self::Sha1(h) => h.update(bytes),
            Self::Md5(h) => h.update(bytes),
        }
    }
    fn hex(self) -> String {
        let bytes: Vec<u8> = match self {
            Self::Sha256(h) => h.finalize().to_vec(),
            Self::Sha512(h) => h.finalize().to_vec(),
            Self::Sha1(h) => h.finalize().to_vec(),
            Self::Md5(h) => h.finalize().to_vec(),
        };
        bytes.iter().fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
    }
}

/// Stream a file through a hash, checking that it does not change meanwhile.
pub(super) fn hash_file(
    path: &Path,
    algorithm: &str,
    cancel: &Cancellation,
) -> Result<String, Error> {
    let before = fs::metadata(path)?;
    let mut file = crate::open_regular(path)?;
    let mut hasher = Hasher::new(algorithm)?;
    let mut buffer = vec![0; BUFFER];
    loop {
        cancel.check()?;
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    let after = fs::metadata(path)?;
    if after.len() != before.len() || after.modified().ok() != before.modified().ok() {
        return Err(Error::InputChanged);
    }
    Ok(hasher.hex())
}

fn algorithm(ctx: &Context) -> Result<String, Error> {
    let a = ctx
        .options()
        .algorithm
        .as_deref()
        .unwrap_or("sha256")
        .to_ascii_lowercase()
        .replace('-', "");
    if ALGORITHMS.contains(&a.as_str()) {
        Ok(a)
    } else {
        Hasher::new(&a).map(|_| a)
    }
}

fn label(algorithm: &str) -> &'static str {
    match algorithm {
        "sha512" => "SHA-512",
        "sha1" => "SHA-1",
        "md5" => "MD5",
        _ => "SHA-256",
    }
}

fn modified(path: &Path) -> String {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(date)
        .unwrap_or_default()
}

/// A UTC calendar date and time, without a time-zone database.
fn date(time: SystemTime) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60
    )
}

fn csv_line(fields: &[String]) -> String {
    let mut line = fields
        .iter()
        .map(|f| {
            // Leading formula characters are quoted so spreadsheets show text.
            let f = if f.starts_with(['=', '+', '-', '@']) {
                format!("'{f}")
            } else {
                f.clone()
            };
            if f.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", f.replace('"', "\"\""))
            } else {
                f
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    line.push_str("\r\n");
    line
}

/// How many files and folders the summary names.
const SHOWN: usize = 10;

/// A size in decimal units, as Finder shows it.
fn size_text(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < 4 {
        value /= 1000.0;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} bytes"),
        _ => format!("{value:.1} {}", ["KB", "MB", "GB", "TB"][unit - 1]),
    }
}

/// The largest files and the total of every folder among the chosen files.
/// A folder's total includes its subfolders, up to the folder they all share.
/// Only chosen files are counted; nothing else is read from disk.
fn size_summary(inputs: &[std::path::PathBuf], sizes: &[u64]) -> String {
    let parents: Vec<&Path> = inputs
        .iter()
        .map(|p| p.parent().unwrap_or(Path::new("")))
        .collect();
    let mut common = parents
        .first()
        .map_or_else(Default::default, |p| p.to_path_buf());
    while !parents.iter().all(|p| p.starts_with(&common)) && common.pop() {}
    let mut folders = std::collections::BTreeMap::<&Path, (u64, usize)>::new();
    for (parent, &bytes) in parents.iter().zip(sizes) {
        for folder in parent.ancestors().take_while(|a| a.starts_with(&common)) {
            let entry = folders.entry(folder).or_default();
            entry.0 += bytes;
            entry.1 += 1;
        }
    }
    let name = |path: &Path| match path.strip_prefix(&common) {
        Ok(rest) if !rest.as_os_str().is_empty() => rest.display().to_string(),
        _ => display_name(path),
    };
    let mut text = format!(
        "Total: {} files, {}\nLargest files:\n",
        inputs.len(),
        size_text(sizes.iter().sum())
    );
    let mut files: Vec<(&std::path::PathBuf, u64)> =
        inputs.iter().zip(sizes.iter().copied()).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.1));
    for (path, bytes) in files.into_iter().take(SHOWN) {
        let _ = writeln!(text, "  {}  {}", size_text(bytes), name(path));
    }
    text.push_str("Folder totals:\n");
    let mut folders: Vec<_> = folders.into_iter().collect();
    folders.sort_by_key(|f| std::cmp::Reverse(f.1.0));
    for (path, (bytes, count)) in folders.into_iter().take(SHOWN) {
        let _ = writeln!(
            text,
            "  {}  {} ({count} file{})",
            size_text(bytes),
            name(path),
            if count == 1 { "" } else { "s" }
        );
    }
    text
}

/// One row per file: name, type, size, dates and a checksum.
pub(super) fn report(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let algorithm = algorithm(ctx)?;
    let to = ctx.target().unwrap_or_else(|| "csv".into());
    if !matches!(to.as_str(), "csv" | "txt" | "json") {
        return Err(Error::InvalidOptions(
            "File reports are saved as CSV, text or JSON.".into(),
        ));
    }
    let total = ctx.inputs().len();
    let mut rows = Vec::with_capacity(total);
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.step("Reading files", i, total);
        let meta = fs::metadata(input)?;
        let format = super::detect_format(input)?;
        let ext = super::extension(input);
        let note = if !ext.is_empty() && format != ext && !equivalent(&format, &ext) {
            format!("Named .{ext} but contains {}", format.to_uppercase())
        } else {
            String::new()
        };
        rows.push(vec![
            display_name(input),
            format.to_uppercase(),
            meta.len().to_string(),
            meta.created().ok().map(date).unwrap_or_default(),
            modified(input),
            hash_file(input, &algorithm, ctx.cancel)?,
            note,
        ]);
    }
    ctx.step("Reading files", total, total);
    let columns = [
        "Name",
        "Type",
        "Bytes",
        "Created",
        "Modified",
        label(&algorithm),
        "Note",
    ];
    let mismatched = rows.iter().filter(|r| !r[6].is_empty()).count();
    if mismatched > 0 {
        done.notices.push(format!(
            "{mismatched} file{} named with an extension that doesn't match {} contents.",
            if mismatched == 1 { " is" } else { "s are" },
            if mismatched == 1 { "its" } else { "their" }
        ));
    }
    // The table stays one row per file; the summary is shown with the result
    // and closes the text report.
    let summary = (total > 1).then(|| {
        let sizes: Vec<u64> = rows.iter().map(|r| r[2].parse().unwrap_or(0)).collect();
        size_summary(ctx.inputs(), &sizes)
    });
    done.notices.extend(summary.clone());
    let bytes = match to.as_str() {
        "json" => {
            let list: Vec<_> = rows
                .iter()
                .map(|r| {
                    let mut map = serde_json::Map::new();
                    for (c, v) in columns.iter().zip(r) {
                        map.insert((*c).into(), v.clone().into());
                    }
                    serde_json::Value::Object(map)
                })
                .collect();
            serde_json::to_vec_pretty(&list).map_err(|e| Error::InvalidInput(e.to_string()))?
        }
        "txt" => {
            let mut text = String::new();
            for r in &rows {
                for (c, v) in columns.iter().zip(r) {
                    if !v.is_empty() {
                        let _ = writeln!(text, "{c}: {v}");
                    }
                }
                text.push('\n');
            }
            text.push_str(summary.as_deref().unwrap_or_default());
            text.into_bytes()
        }
        _ => {
            let mut text = String::from('\u{feff}');
            text.push_str(&csv_line(&columns.map(String::from)));
            for r in &rows {
                text.push_str(&csv_line(r));
            }
            text.into_bytes()
        }
    };
    let name = ctx.options().name.clone();
    ctx.publish(
        done,
        &bytes,
        &ctx.inputs()[0],
        &to,
        Some(name.as_deref().unwrap_or("File report")),
    )?;
    Ok(())
}

fn equivalent(format: &str, ext: &str) -> bool {
    matches!(
        (format, ext),
        ("jpeg", "jpg" | "jpe" | "jfif")
            | ("tiff", "tif")
            | ("txt", "text" | "log")
            | ("md", "markdown")
            | ("html", "htm")
            | ("yaml", "yml")
            | ("tar.gz", "tgz")
            | ("aiff", "aif")
            | ("mp4", "m4a" | "m4v" | "mov" | "3gp")
            | (
                "zip",
                "jar"
                    | "apk"
                    | "ipa"
                    | "xpi"
                    | "whl"
                    | "nupkg"
                    | "kmz"
                    | "pages"
                    | "numbers"
                    | "key"
            )
            | ("ole", "msg" | "msi")
    )
}

/// A manifest in the common `sha256sum` layout, readable by `shasum -c`.
pub(super) fn checksums(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let algorithm = algorithm(ctx)?;
    let total = ctx.inputs().len();
    let mut text = String::new();
    let mut names = HashSet::new();
    for (i, input) in ctx.inputs().iter().enumerate() {
        ctx.step("Calculating checksums", i, total);
        let name = display_name(input);
        if !names.insert(name.clone()) {
            return Err(Error::InvalidInput(format!(
                "Two files are named {name}. A manifest lists files by name, so choose files from one folder."
            )));
        }
        let _ = writeln!(
            text,
            "{}  {name}",
            hash_file(input, &algorithm, ctx.cancel)?
        );
    }
    ctx.step("Calculating checksums", total, total);
    let stem = match (&ctx.options().name, total) {
        (Some(n), _) => n.clone(),
        (None, 1) => display_name(&ctx.inputs()[0]),
        _ => "Checksums".into(),
    };
    ctx.publish(
        done,
        text.as_bytes(),
        &ctx.inputs()[0],
        &algorithm,
        Some(&stem),
    )?;
    Ok(())
}

/// Check files against a manifest: `HASH  name`, `HASH *name` or BSD
/// `SHA256 (name) = HASH`. Files are looked up beside the manifest; names
/// with folders or `..` are refused rather than followed.
pub(super) fn verify(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let manifest = ctx
        .inputs()
        .iter()
        .find(|p| {
            let e = super::extension(p);
            ["sha256", "sha512", "sha1", "md5", "txt", "sum"].contains(&e.as_str())
                || display_name(p).to_ascii_lowercase().contains("sums")
        })
        .ok_or_else(|| {
            Error::InvalidInput(
                "Choose a checksum manifest, such as a .sha256 or SHA256SUMS file.".into(),
            )
        })?;
    let text = super::decode_text(&super::read_bounded(manifest)?, None)?;
    let folder = manifest.parent().unwrap_or(Path::new("."));
    let mut entries = Vec::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        // BSD style starts with the algorithm; names such as `photo (1).jpg`
        // have brackets too.
        let bsd = line.split_once(" (").and_then(|(tag, rest)| {
            let alg = tag.to_ascii_lowercase().replace('-', "");
            ALGORITHMS.contains(&alg.as_str()).then_some((alg, rest))
        });
        let parsed = if let Some((alg, rest)) = bsd {
            rest.rsplit_once(") = ")
                .map(|(name, hash)| (hash.trim().to_ascii_lowercase(), name.to_owned(), Some(alg)))
        } else {
            line.split_once(char::is_whitespace).map(|(hash, name)| {
                (
                    hash.to_ascii_lowercase(),
                    name.trim_start()
                        .trim_start_matches('*')
                        .trim_start_matches("./")
                        .to_owned(),
                    None,
                )
            })
        };
        let Some((hash, name, alg)) = parsed else {
            return Err(Error::InvalidInput(format!(
                "This manifest line isn't a checksum: {line}"
            )));
        };
        let alg = alg.unwrap_or_else(|| {
            match hash.len() {
                32 => "md5",
                40 => "sha1",
                128 => "sha512",
                _ => "sha256",
            }
            .into()
        });
        if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::InvalidInput(format!(
                "{name} has a checksum that isn't hexadecimal."
            )));
        }
        entries.push((hash, name, alg));
    }
    if entries.is_empty() {
        return Err(Error::InvalidInput("This manifest lists no files.".into()));
    }
    let (mut ok, mut bad, mut missing) = (0, 0, 0);
    let mut lines = String::new();
    let total = entries.len();
    for (i, (hash, name, alg)) in entries.iter().enumerate() {
        ctx.step("Verifying files", i, total);
        let path = Path::new(name);
        let simple = path.components().count() == 1
            && matches!(
                path.components().next(),
                Some(std::path::Component::Normal(_))
            );
        let status = if !simple {
            missing += 1;
            "SKIPPED (the name includes a folder)".to_owned()
        } else {
            let file = folder.join(name);
            match fs::symlink_metadata(&file) {
                Ok(m) if m.is_file() => {
                    if &hash_file(&file, alg, ctx.cancel)? == hash {
                        ok += 1;
                        "OK".into()
                    } else {
                        bad += 1;
                        "DIFFERENT".into()
                    }
                }
                _ => {
                    missing += 1;
                    "MISSING".into()
                }
            }
        };
        let _ = writeln!(lines, "{name}: {status}");
    }
    ctx.step("Verifying files", total, total);
    let summary = format!(
        "{ok} of {total} file{} matched{}{}.",
        if total == 1 { "" } else { "s" },
        if bad > 0 {
            format!(", {bad} differ")
        } else {
            String::new()
        },
        if missing > 0 {
            format!(", {missing} not found")
        } else {
            String::new()
        }
    );
    done.notices.push(summary.clone());
    let report = format!("{summary}\n\n{lines}");
    ctx.publish(
        done,
        report.as_bytes(),
        manifest,
        "txt",
        Some(&ctx.name_or(format!("{} verification", stem(manifest)))),
    )?;
    Ok(())
}

/// Groups of identical files (same size, then same SHA-256), and optionally
/// images that look alike. Reports only: nothing is deleted or moved.
pub(super) fn duplicates(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    if ctx.inputs().len() < 2 {
        return Err(Error::InvalidInput(
            "Choose at least two files to compare.".into(),
        ));
    }
    let mut by_size: BTreeMap<u64, Vec<&PathBuf>> = BTreeMap::new();
    for input in ctx.inputs() {
        by_size
            .entry(fs::metadata(input)?.len())
            .or_default()
            .push(input);
    }
    let candidates: usize = by_size.values().filter(|v| v.len() > 1).map(Vec::len).sum();
    let mut hashed = 0;
    let mut exact: Vec<(u64, Vec<&PathBuf>)> = Vec::new();
    for (size, paths) in by_size.iter().filter(|(_, v)| v.len() > 1) {
        let mut by_hash: HashMap<String, Vec<&PathBuf>> = HashMap::new();
        for p in paths {
            ctx.step("Comparing contents", hashed, candidates);
            by_hash
                .entry(hash_file(p, "sha256", ctx.cancel)?)
                .or_default()
                .push(*p);
            hashed += 1;
        }
        exact.extend(
            by_hash
                .into_values()
                .filter(|v| v.len() > 1)
                .map(|v| (*size, v)),
        );
    }
    exact.sort_by(|a, b| a.1[0].cmp(b.1[0]));
    let in_exact: HashSet<&PathBuf> = exact.iter().flat_map(|(_, v)| v.iter().copied()).collect();
    let mut similar: Vec<Vec<(&PathBuf, u32)>> = Vec::new();
    if ctx.options().similar.unwrap_or(true) {
        let threshold = u32::from(ctx.options().threshold.unwrap_or(6).min(16));
        let images: Vec<&PathBuf> = ctx
            .inputs()
            .iter()
            .filter(|p| {
                super::family(&super::detect_format(p).unwrap_or_default())
                    == super::FileFamily::Image
            })
            .collect();
        let mut hashes: Vec<(&PathBuf, u64)> = Vec::new();
        for (i, p) in images.iter().enumerate() {
            ctx.step("Looking at pictures", i, images.len());
            // Pictures that can't be decoded are simply left out of the
            // similarity check; exact matching above still covers them.
            if let Ok(h) = picture_hash(p, ctx.cancel) {
                hashes.push((p, h));
            } else {
                ctx.cancel.check()?;
            }
        }
        // Single-linkage clusters by Hamming distance between hashes.
        let mut group_of: Vec<Option<usize>> = vec![None; hashes.len()];
        for i in 0..hashes.len() {
            for j in i + 1..hashes.len() {
                let d = (hashes[i].1 ^ hashes[j].1).count_ones();
                if d > threshold {
                    continue;
                }
                match (group_of[i], group_of[j]) {
                    (Some(a), Some(b)) if a != b => {
                        let moved = std::mem::take(&mut similar[b]);
                        for (p, _) in &moved {
                            let k = hashes.iter().position(|(q, _)| q == p).unwrap();
                            group_of[k] = Some(a);
                        }
                        similar[a].extend(moved);
                    }
                    (Some(a), None) => {
                        group_of[j] = Some(a);
                        similar[a].push((hashes[j].0, d));
                    }
                    (None, Some(b)) => {
                        group_of[i] = Some(b);
                        similar[b].push((hashes[i].0, d));
                    }
                    (None, None) => {
                        group_of[i] = Some(similar.len());
                        group_of[j] = Some(similar.len());
                        similar.push(vec![(hashes[i].0, 0), (hashes[j].0, d)]);
                    }
                    _ => {}
                }
            }
        }
        // A group made only of exact copies is already reported above.
        similar.retain(|g| g.len() > 1 && !g.iter().all(|(p, _)| in_exact.contains(p)));
    }
    let reclaim: u64 = exact.iter().map(|(s, v)| s * (v.len() as u64 - 1)).sum();
    let mut csv = String::from('\u{feff}');
    csv.push_str(&csv_line(
        &["Group", "Match", "Name", "Folder", "Bytes", "Note"].map(String::from),
    ));
    for (i, (size, paths)) in exact.iter().enumerate() {
        for (k, p) in paths.iter().enumerate() {
            csv.push_str(&csv_line(&[
                format!("{}", i + 1),
                "Identical".into(),
                display_name(p),
                p.parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default(),
                size.to_string(),
                if k == 0 {
                    "First copy".into()
                } else {
                    "Same bytes as the first copy".into()
                },
            ]));
        }
    }
    for (i, group) in similar.iter().enumerate() {
        for (p, d) in group {
            csv.push_str(&csv_line(&[
                format!("{}", exact.len() + i + 1),
                "Looks similar".into(),
                display_name(p),
                p.parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default(),
                fs::metadata(p).map(|m| m.len()).unwrap_or(0).to_string(),
                format!("Picture difference {d} of 64"),
            ]));
        }
    }
    done.notices.push(if exact.is_empty() {
        "No identical files were found.".into()
    } else {
        format!(
            "{} group{} of identical files; removing the extra copies would free {}. Nothing was deleted.",
            exact.len(),
            if exact.len() == 1 { "" } else { "s" },
            human_bytes(reclaim)
        )
    });
    if !similar.is_empty() {
        done.notices.push(format!(
            "{} group{} of pictures look alike but are not identical. Compare them before removing any.",
            similar.len(),
            if similar.len() == 1 { "" } else { "s" }
        ));
    }
    done.preview = exact
        .iter()
        .flat_map(|(_, v)| {
            v.iter()
                .skip(1)
                .map(|p| (display_name(p), format!("Same as {}", display_name(v[0]))))
        })
        .chain(similar.iter().flat_map(|g| {
            g.iter().skip(1).map(|(p, _)| {
                (
                    display_name(p),
                    format!("Looks like {}", display_name(g[0].0)),
                )
            })
        }))
        .take(500)
        .collect();
    let place: HashMap<&PathBuf, usize> = ctx.inputs().iter().zip(0..).collect();
    done.groups = exact
        .iter()
        .map(|(_, v)| (true, v.iter().map(|p| place[*p]).collect()))
        .chain(
            similar
                .iter()
                .map(|g| (false, g.iter().map(|(p, _)| place[*p]).collect())),
        )
        .map(|(identical, files): (bool, Vec<usize>)| super::FileGroup {
            identical,
            folders: files
                .iter()
                .map(|i| {
                    ctx.inputs()[*i]
                        .parent()
                        .and_then(Path::file_name)
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                })
                .collect(),
            files,
        })
        .take(500)
        .collect();
    let name = ctx.options().name.clone();
    ctx.publish(
        done,
        csv.as_bytes(),
        &ctx.inputs()[0],
        "csv",
        Some(name.as_deref().unwrap_or("Duplicate files")),
    )?;
    Ok(())
}

pub(super) fn human_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} bytes")
    }
}

/// A 64-bit difference hash of the picture's brightness: robust to
/// re-encoding and resizing, sensitive to content changes.
pub(super) fn picture_hash(path: &Path, cancel: &Cancellation) -> Result<u64, Error> {
    let source = crate::codec::read_srgb(path, cancel)?;
    let small = source
        .image
        .resize_exact(9, 8, image::imageops::FilterType::Triangle)
        .to_luma8();
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            hash <<= 1;
            if small.get_pixel(x, y)[0] < small.get_pixel(x + 1, y)[0] {
                hash |= 1;
            }
        }
    }
    Ok(hash)
}

/// The text of both files when they can be compared line by line, and whether
/// it was taken out of documents rather than being the files themselves.
fn comparable(a: &Path, b: &Path) -> Result<Option<(String, String, bool)>, Error> {
    let documents = [
        "docx", "docm", "odt", "rtf", "epub", "pptx", "pptm", "odp", "pdf",
    ];
    let is_document =
        |p: &Path| super::detect_format(p).is_ok_and(|f| documents.contains(&f.as_str()));
    if is_document(a) && is_document(b) {
        // A locked or damaged document still gets its byte comparison.
        let read = |p: &Path| super::document::read(p, false).map(|d| super::doc::to_text(&d));
        return Ok(match (read(a), read(b)) {
            (Ok(ta), Ok(tb)) if !(ta.trim().is_empty() && tb.trim().is_empty()) => {
                Some((ta, tb, true))
            }
            _ => None,
        });
    }
    let text = |p: &Path| -> Result<Option<String>, Error> {
        Ok(super::decode_text(&fs::read(p)?, None)
            .ok()
            .filter(|t| !t.contains('\0')))
    };
    Ok(match (text(a)?, text(b)?) {
        (Some(ta), Some(tb)) => Some((ta, tb, false)),
        _ => None,
    })
}

/// A unified diff with three lines of context, and how many lines came and went.
fn line_changes(a: &str, b: &str, space: bool, case: bool) -> (String, usize, usize) {
    let lines =
        |t: &'_ str| -> Vec<String> { t.split_inclusive('\n').map(str::to_owned).collect() };
    let key = |l: &String| {
        let l = if space {
            l.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            l.clone()
        };
        if case { l.to_lowercase() } else { l }
    };
    let (la, lb) = (lines(a), lines(b));
    let (ka, kb): (Vec<_>, Vec<_>) = (la.iter().map(key).collect(), lb.iter().map(key).collect());
    let ops = similar::capture_diff_slices_deadline(
        similar::Algorithm::Myers,
        &ka,
        &kb,
        Some(std::time::Instant::now() + std::time::Duration::from_secs(20)),
    );
    let (mut out, mut added, mut removed) = (String::new(), 0, 0);
    let put = |out: &mut String, sign: char, line: &str| {
        out.push(sign);
        out.push_str(line);
        if !line.ends_with('\n') {
            out.push_str("\n\\ No newline at end of file\n");
        }
    };
    let start = |r: &std::ops::Range<usize>| if r.is_empty() { r.start } else { r.start + 1 };
    for group in similar::group_diff_ops(ops, 3) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else {
            continue;
        };
        let old = first.old_range().start..last.old_range().end;
        let new = first.new_range().start..last.new_range().end;
        let _ = writeln!(
            out,
            "@@ -{},{} +{},{} @@",
            start(&old),
            old.len(),
            start(&new),
            new.len()
        );
        for op in &group {
            if op.tag() == similar::DiffTag::Equal {
                op.new_range().for_each(|i| put(&mut out, ' ', &lb[i]));
                continue;
            }
            removed += op.old_range().len();
            added += op.new_range().len();
            op.old_range().for_each(|i| put(&mut out, '-', &la[i]));
            op.new_range().for_each(|i| put(&mut out, '+', &lb[i]));
        }
    }
    (out, added, removed)
}

/// Compare two files byte for byte; text files also get a line diff.
pub(super) fn compare(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let [a, b] = ctx.inputs() else {
        return Err(Error::InvalidInput(
            "Choose exactly two files to compare.".into(),
        ));
    };
    let (ma, mb) = (fs::metadata(a)?, fs::metadata(b)?);
    let mut fa = crate::open_regular(a)?;
    let mut fb = crate::open_regular(b)?;
    let (mut ba, mut bb) = (vec![0; BUFFER], vec![0; BUFFER]);
    let mut offset = 0u64;
    let mut first_difference = None;
    loop {
        ctx.cancel.check()?;
        let na = read_full(&mut fa, &mut ba)?;
        let nb = read_full(&mut fb, &mut bb)?;
        if let Some(i) = ba[..na.min(nb)]
            .iter()
            .zip(&bb[..na.min(nb)])
            .position(|(x, y)| x != y)
        {
            first_difference = Some(offset + i as u64);
            break;
        }
        if na != nb {
            first_difference = Some(offset + na.min(nb) as u64);
            break;
        }
        if na == 0 {
            break;
        }
        offset += na as u64;
        ctx.step("Comparing", 0, 1);
    }
    let mut report = format!(
        "{}: {} bytes\n{}: {} bytes\n\n",
        display_name(a),
        ma.len(),
        display_name(b),
        mb.len()
    );
    let summary = match first_difference {
        None => "The two files are identical, byte for byte.".to_owned(),
        Some(at) => format!("The files differ, first at byte {}.", at + 1),
    };
    report.push_str(&summary);
    report.push('\n');
    done.notices.push(summary);
    let text_limit = 32 * 1024 * 1024;
    if first_difference.is_some()
        && ma.len() <= text_limit
        && mb.len() <= text_limit
        && let Some((ta, tb, words)) = comparable(a, b)?
    {
        let (diff, added, removed) = line_changes(
            &ta,
            &tb,
            ctx.options().ignore_space.unwrap_or(false),
            ctx.options().ignore_case.unwrap_or(false),
        );
        let line = if added + removed > 0 {
            format!(
                "{added} line{} added and {removed} removed{}.",
                if added == 1 { "" } else { "s" },
                if words { " in the text" } else { "" }
            )
        } else if words {
            "The text is the same; only the layout, pictures or file details differ.".into()
        } else {
            "The lines match; only what you chose to ignore differs.".into()
        };
        done.notices.push(line.clone());
        let _ = writeln!(report, "{line}\n");
        if added + removed > 0 {
            let _ = write!(
                report,
                "--- {}\n+++ {}\n{diff}",
                display_name(a),
                display_name(b)
            );
        }
    }
    ctx.publish(
        done,
        report.as_bytes(),
        a,
        "txt",
        Some(&format!("{} compared", stem(a))),
    )?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn read_full(file: &mut fs::File, buffer: &mut [u8]) -> Result<usize, Error> {
    let mut read = 0;
    while read < buffer.len() {
        let n = file.read(&mut buffer[read..])?;
        if n == 0 {
            break;
        }
        read += n;
    }
    Ok(read)
}

/// `text` with every `find` replaced, whatever its letter case.
fn replace_any_case(text: &str, find: &str, with: &str) -> String {
    let lower = |c: char| c.to_lowercase().collect::<String>();
    let needle: Vec<String> = find.chars().map(lower).collect();
    let hay: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < hay.len() {
        let end = i + needle.len();
        if end <= hay.len()
            && hay[i..end]
                .iter()
                .zip(&needle)
                .all(|(c, n)| lower(*c) == *n)
        {
            out.push_str(with);
            i = end;
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    out
}

/// Orders `photo 2` before `photo 10`, whatever the letter case.
fn natural_key(name: &str) -> Vec<(u8, usize, String)> {
    let mut parts: Vec<(u8, usize, String)> = Vec::new();
    for c in name.to_lowercase().chars() {
        let digit = c.is_ascii_digit();
        match parts.last_mut() {
            Some((kind, _, run)) if (*kind == 0) == digit => run.push(c),
            _ => parts.push((u8::from(!digit), 0, c.to_string())),
        }
    }
    for (kind, length, run) in &mut parts {
        if *kind == 0 {
            // Longer numbers are larger once their zeros are gone.
            *run = run.trim_start_matches('0').to_owned();
            *length = run.len();
        }
    }
    parts
}

/// The number each input gets, counted in the chosen order.
fn numbering(ctx: &Context) -> Result<Vec<u64>, Error> {
    let inputs = ctx.inputs();
    let mut order: Vec<usize> = (0..inputs.len()).collect();
    match ctx.options().order.as_deref().unwrap_or("list") {
        "list" => {}
        "name" => order.sort_by_cached_key(|i| natural_key(&display_name(&inputs[*i]))),
        "date" => order.sort_by_cached_key(|i| {
            (
                fs::metadata(&inputs[*i])
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH),
                natural_key(&display_name(&inputs[*i])),
            )
        }),
        other => {
            return Err(Error::InvalidOptions(format!(
                "{other} isn't an order files can be numbered in."
            )));
        }
    }
    let step = u64::from(ctx.options().number_step.unwrap_or(1).max(1));
    let mut numbers = vec![0; inputs.len()];
    for (n, i) in order.into_iter().enumerate() {
        numbers[i] = ctx
            .options()
            .start_number
            .unwrap_or(1)
            .saturating_add(n as u64 * step);
    }
    Ok(numbers)
}

/// The new name for each input, or why the plan can't be used.
pub(super) fn rename_plan(ctx: &Context) -> Result<Vec<(PathBuf, String)>, Error> {
    let o = ctx.options();
    let pattern = o.pattern.as_deref().unwrap_or("{name}");
    if pattern.trim().is_empty() {
        return Err(Error::InvalidOptions(
            "Enter a name pattern, such as {name}-{n}.".into(),
        ));
    }
    let numbers = numbering(ctx)?;
    let digits = usize::from(o.digits.unwrap_or(0).min(9));
    let mut plan = Vec::with_capacity(ctx.inputs().len());
    let mut seen = HashSet::new();
    for (i, input) in ctx.inputs().iter().enumerate() {
        let name = display_name(input);
        let (base, ext) = match name.rsplit_once('.') {
            Some((b, e)) if !b.is_empty() => (b.to_owned(), e.to_owned()),
            _ => (name.clone(), String::new()),
        };
        let mut base = base;
        if let Some(find) = o.find.as_deref().filter(|f| !f.is_empty()) {
            let with = o.replace.as_deref().unwrap_or("");
            base = if o.ignore_case.unwrap_or(false) {
                replace_any_case(&base, find, with)
            } else {
                base.replace(find, with)
            };
        }
        let (from, to) = (
            usize::from(o.drop_start.unwrap_or(0)),
            usize::from(o.drop_end.unwrap_or(0)),
        );
        if from + to > 0 {
            let letters = base.chars().count();
            if from + to >= letters && pattern.contains("{name}") {
                return Err(Error::InvalidOptions(format!(
                    "Nothing would be left of {name}. Remove fewer characters."
                )));
            }
            base = base
                .chars()
                .take(letters.saturating_sub(to))
                .skip(from)
                .collect();
        }
        let number = format!("{:0digits$}", numbers[i]);
        let parent = input
            .parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let date = fs::metadata(input)
            .and_then(|m| m.modified())
            .ok()
            .and_then(super::clock::local)
            .map(|d| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day))
            .unwrap_or_default();
        let mut new = pattern
            .replace("{name}", &base)
            .replace("{n}", &number)
            .replace("{date}", &date)
            .replace("{folder}", &parent)
            .replace("{ext}", &ext);
        new = match o.case.as_deref().unwrap_or("keep") {
            "lower" => new.to_lowercase(),
            "upper" => new.to_uppercase(),
            "title" => new
                .split(' ')
                .map(|w| {
                    let mut c = w.chars();
                    c.next()
                        .map(|f| {
                            f.to_uppercase()
                                .chain(c.flat_map(char::to_lowercase))
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect::<Vec<String>>()
                .join(" "),
            "keep" => new,
            other => {
                return Err(Error::InvalidOptions(format!(
                    "{other} isn't a letter case option."
                )));
            }
        };
        let new = new.trim();
        let new = match o.spaces.as_deref().unwrap_or("keep") {
            "keep" => new.to_owned(),
            "dash" => new.split_whitespace().collect::<Vec<_>>().join("-"),
            "underscore" => new.split_whitespace().collect::<Vec<_>>().join("_"),
            "remove" => new.split_whitespace().collect(),
            other => {
                return Err(Error::InvalidOptions(format!(
                    "{other} isn't a choice for spaces."
                )));
            }
        };
        let full = if ext.is_empty() || pattern.contains("{ext}") {
            new
        } else {
            format!(
                "{new}.{}",
                if o.case.as_deref() == Some("lower") {
                    ext.to_lowercase()
                } else {
                    ext.clone()
                }
            )
        };
        if let Err(e) = super::validate_name(Some(&full)) {
            return Err(Error::InvalidOptions(format!(
                "{name} would become “{full}”. {e}"
            )));
        }
        // Names are compared without case, as most Mac and Windows disks do.
        let key = (input.parent().map(Path::to_path_buf), full.to_lowercase());
        if !seen.insert(key) {
            return Err(Error::InvalidOptions(format!(
                "Two files would be named {full}. Add {{n}} to the pattern to number them."
            )));
        }
        plan.push((input.clone(), full));
    }
    Ok(plan)
}

/// Copies with new names in a new folder (default), or renames in place.
pub(super) fn rename(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let plan = rename_plan(ctx)?;
    done.preview = plan
        .iter()
        .map(|(p, n)| (display_name(p), n.clone()))
        .collect();
    if ctx.options().preview.unwrap_or(false) {
        return Ok(());
    }
    let total = plan.len();
    if !ctx.options().in_place.unwrap_or(false) {
        let stage = ctx.stage_directory(&plan[0].0)?;
        for (i, (input, name)) in plan.iter().enumerate() {
            ctx.step("Copying", i, total);
            ctx.cancel.check()?;
            let mut source = crate::open_regular(input)?;
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(stage.path().join(name))?;
            std::io::copy(&mut source, &mut out)?;
            // A renamed copy keeps the original's date, so photos stay in order.
            if let Ok(time) = source.metadata().and_then(|m| m.modified()) {
                let _ = out.set_modified(time);
            }
            out.sync_all()?;
        }
        ctx.step("Copying", total, total);
        let folder = ctx
            .options()
            .name
            .clone()
            .unwrap_or_else(|| "Renamed files".into());
        ctx.publish_directory(done, stage, &plan[0].0, &folder)?;
        return Ok(());
    }
    // In place: every target must be free, apart from names this batch
    // itself gives up.
    let folded = |path: &Path| path.to_string_lossy().to_lowercase();
    let sources: HashSet<String> = plan.iter().map(|(p, _)| folded(p)).collect();
    let targets: Vec<PathBuf> = plan.iter().map(|(p, n)| p.with_file_name(n)).collect();
    for ((_, name), target) in plan.iter().zip(&targets) {
        if target.exists() && !sources.contains(&folded(target)) {
            return Err(Error::InvalidOptions(format!(
                "{name} already exists in that folder. Nothing was renamed."
            )));
        }
    }
    // A name another file of the batch still has is taken in two steps, through
    // a temporary name, which makes swaps and case-only changes safe. All other
    // files change name in one step, so a crash can't leave them half renamed.
    let token = format!(
        "{:x}",
        u64::from(std::process::id())
            ^ SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0)
    );
    let temporary = |i: usize| {
        plan[i]
            .0
            .with_file_name(format!(".filewirl-rename-{token}-{i}"))
    };
    let waits: Vec<bool> = targets
        .iter()
        .map(|t| sources.contains(&folded(t)))
        .collect();
    // Where each file is now.
    let mut moved: Vec<PathBuf> = plan.iter().map(|(p, _)| p.clone()).collect();
    let result = (|| -> Result<(), Error> {
        for i in (0..total).filter(|&i| waits[i]) {
            ctx.cancel.check()?;
            crate::output::rename_exclusive(&moved[i], &temporary(i))?;
            moved[i] = temporary(i);
        }
        let order = (0..total).filter(|&i| !waits[i]);
        for (done, i) in order.chain((0..total).filter(|&i| waits[i])).enumerate() {
            ctx.step("Renaming", done, total);
            ctx.cancel.check()?;
            crate::output::rename_exclusive(&moved[i], &targets[i])?;
            moved[i] = targets[i].clone();
        }
        Ok(())
    })();
    if let Err(e) = result {
        // New names are given up first, because they may be the old name of
        // another file in the batch.
        for (i, now) in moved.iter_mut().enumerate() {
            let held = temporary(i);
            if *now == targets[i]
                && *now != plan[i].0
                && crate::output::rename_exclusive(now, &held).is_ok()
            {
                *now = held;
            }
        }
        let mut stranded = Vec::new();
        for ((original, _), now) in plan.iter().zip(&moved) {
            if now != original && crate::output::rename_exclusive(now, original).is_err() {
                stranded.push(format!(
                    "{} is now {}",
                    display_name(original),
                    display_name(now)
                ));
            }
        }
        if stranded.is_empty() {
            return Err(e);
        }
        let more = stranded.len().saturating_sub(5);
        stranded.truncate(5);
        return Err(Error::InvalidInput(format!(
            "The rename stopped ({e}) and some files couldn't get their old names back, because something else has taken them. No file was lost: {}{}.",
            stranded.join(", "),
            if more > 0 {
                format!(", and {more} more")
            } else {
                String::new()
            }
        )));
    }
    ctx.step("Renaming", total, total);
    for path in &moved {
        done.outputs.push(super::FileToolOutput {
            bytes: fs::metadata(path).map(|m| m.len()).unwrap_or(0),
            path: path.clone(),
            directory: false,
        });
    }
    done.notices.push(format!(
        "Renamed {total} file{} in place. Their contents are unchanged.",
        if total == 1 { "" } else { "s" }
    ));
    Ok(())
}

/// Split one file into numbered parts (`name.ext.001`, …) with a SHA-256
/// manifest, in a new folder.
pub(super) fn split(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let [input] = ctx.inputs() else {
        return Err(Error::InvalidInput("Choose one file to split.".into()));
    };
    let part = ctx.options().part_bytes.unwrap_or(100 * 1024 * 1024);
    if part < 1024 {
        return Err(Error::InvalidOptions("Parts must be at least 1 KB.".into()));
    }
    let len = fs::metadata(input)?.len();
    let parts = len.div_ceil(part).max(1);
    if parts > 9999 {
        return Err(Error::InvalidOptions(
            "That would make more than 9,999 parts. Choose a larger part size.".into(),
        ));
    }
    if parts == 1 {
        return Err(Error::InvalidOptions(format!(
            "{} is smaller than one part. Choose a smaller part size.",
            display_name(input)
        )));
    }
    let width = if parts > 999 { 4 } else { 3 };
    let name = display_name(input);
    let stage = ctx.stage_directory(input)?;
    let mut source = crate::open_regular(input)?;
    let mut manifest = String::new();
    let mut buffer = vec![0; BUFFER];
    for i in 0..parts {
        ctx.step("Writing parts", i as usize, parts as usize);
        let part_name = format!("{name}.{:0width$}", i + 1);
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(stage.path().join(&part_name))?;
        let mut hasher = sha2::Sha256::new();
        let mut left = part.min(len - i * part);
        while left > 0 {
            ctx.cancel.check()?;
            let n = source.read(&mut buffer[..left.min(BUFFER as u64) as usize])?;
            if n == 0 {
                return Err(Error::InputChanged);
            }
            out.write_all(&buffer[..n])?;
            hasher.update(&buffer[..n]);
            left -= n as u64;
        }
        out.sync_all()?;
        let _ = writeln!(manifest, "{}  {part_name}", hex(&hasher.finalize()));
    }
    if fs::metadata(input)?.len() != len {
        return Err(Error::InputChanged);
    }
    let _ = writeln!(
        manifest,
        "{}  {name}",
        hash_file(input, "sha256", ctx.cancel)?
    );
    fs::write(stage.path().join(format!("{name}.sha256")), manifest)?;
    ctx.step("Writing parts", parts as usize, parts as usize);
    done.notices.push(format!(
        "{parts} parts of up to {}. Join them with Join files, or check them with the .sha256 manifest.",
        human_bytes(part)
    ));
    let folder = ctx.name_or(format!("{} parts", stem(input)));
    ctx.publish_directory(done, stage, input, &folder)?;
    Ok(())
}

/// Join numbered parts back into one file, in part order.
pub(super) fn join(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let mut parts: Vec<&PathBuf> = ctx
        .inputs()
        .iter()
        .filter(|p| {
            super::extension(p).chars().all(|c| c.is_ascii_digit())
                && !crate::output::is_companion(p)
        })
        .collect();
    if parts.len() < 2 {
        return Err(Error::InvalidInput(
            "Choose the numbered parts to join, such as video.mp4.001 and video.mp4.002.".into(),
        ));
    }
    parts.sort_by_key(|p| super::extension(p).parse::<u64>().unwrap_or(u64::MAX));
    let base = |p: &Path| {
        let n = display_name(p);
        n.rsplit_once('.').map(|(b, _)| b.to_owned()).unwrap_or(n)
    };
    let joined = base(parts[0]);
    for (i, p) in parts.iter().enumerate() {
        if base(p) != joined {
            return Err(Error::InvalidInput(format!(
                "{} belongs to a different file than {}.",
                display_name(p),
                display_name(parts[0])
            )));
        }
        if super::extension(p).parse::<usize>().ok() != Some(i + 1) {
            return Err(Error::InvalidInput(format!(
                "Part {} is missing. Choose every numbered part.",
                i + 1
            )));
        }
    }
    let mut stage = ctx.stage(parts[0])?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = vec![0; BUFFER];
    for (i, p) in parts.iter().enumerate() {
        ctx.step("Joining", i, parts.len());
        let mut source = crate::open_regular(p)?;
        loop {
            ctx.cancel.check()?;
            let n = source.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            stage.write_all(&buffer[..n])?;
            hasher.update(&buffer[..n]);
        }
    }
    ctx.step("Joining", parts.len(), parts.len());
    let digest = hex(&hasher.finalize());
    // A manifest written by Split names the whole file; check against it.
    let manifest = format!("{joined}.sha256");
    let expected = ctx
        .inputs()
        .iter()
        .filter(|p| display_name(p) == manifest)
        .cloned()
        .chain([parts[0].with_file_name(&manifest)])
        .filter_map(|p| fs::read_to_string(p).ok())
        .find_map(|text| {
            text.lines().find_map(|l| {
                l.split_once("  ")
                    .filter(|(_, n)| *n == joined)
                    .map(|(h, _)| h.to_owned())
            })
        });
    match expected {
        Some(h) if h == digest => done
            .notices
            .push("The joined file matches the checksum Split recorded.".into()),
        Some(_) => {
            return Err(Error::InvalidInput(
                "The joined file doesn't match the checksum recorded when it was split. A part is missing, damaged or from another file.".into(),
            ));
        }
        // Without it nothing says how many parts there were. Only the last one
        // is normally smaller, which is the best hint left.
        None => {
            let size = |p: &Path| fs::metadata(p).map(|m| m.len()).ok();
            let whole = size(parts[0]) == size(parts[parts.len() - 1]);
            done.notices.push(format!(
                "Not checked: {manifest} wasn't found beside the parts, so Filewirl can't tell whether this is the whole file. {}",
                if whole {
                    "The last part is as large as the first, so a later part may be missing."
                } else {
                    "Open the joined file and check it before you delete the parts."
                }
            ));
        }
    }
    let (stem_name, ext) = match joined.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), e.to_owned()),
        _ => (joined.clone(), "bin".to_owned()),
    };
    let stem_name = ctx.name_or(stem_name);
    for part in &parts {
        super::provenance::carry(part, stage.path());
    }
    ctx.publish_stage(done, stage, parts[0], &ext, Some(&stem_name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{FileToolOptions, tests_support::*};
    use super::*;
    #[test]
    fn manifests_verify_and_detect_changes() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.txt", b"hello");
        let b = write(dir.path(), "b.bin", &[0, 1, 2]);
        let done = run(&request(
            "file-hashes",
            vec![a.clone(), b.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        let manifest = &done.outputs[0].path;
        let text = fs::read_to_string(manifest).unwrap();
        assert!(
            text.contains(
                "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  a.txt"
            )
        );
        let md5 = run(&request(
            "file-hashes",
            vec![a.clone()],
            FileToolOptions {
                algorithm: Some("md5".into()),
                ..Default::default()
            },
        ))
        .unwrap();
        assert!(
            fs::read_to_string(&md5.outputs[0].path)
                .unwrap()
                .starts_with("5d41402abc4b2a76b9719d911017c592")
        );
        let ok = run(&request(
            "hash-verify",
            vec![manifest.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(ok.notices[0], "2 of 2 files matched.");
        fs::write(&b, [9]).unwrap();
        let changed = run(&request(
            "hash-verify",
            vec![manifest.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(changed.notices[0], "1 of 2 files matched, 1 differ.");
        // A manifest cannot reach outside its folder.
        let evil = write(
            dir.path(),
            "evil.sha256",
            b"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  ../a.txt\n",
        );
        let refused = run(&request(
            "hash-verify",
            vec![evil],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert!(refused.notices[0].contains("1 not found"));
    }
    #[test]
    fn manifests_accept_brackets_and_dot_slash_names() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "photo (1).jpg", b"hello");
        let hash = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        for line in [
            format!("{hash}  photo (1).jpg\n"),
            format!("{hash} *./photo (1).jpg\r\n"),
            format!("SHA256 (photo (1).jpg) = {hash}\n"),
        ] {
            let list = write(dir.path(), "list.sha256", line.as_bytes());
            let done = run(&request("hash-verify", vec![list], Default::default())).unwrap();
            assert_eq!(done.notices[0], "1 of 1 file matched.", "{line}");
        }
    }
    #[test]
    fn duplicates_are_reported_never_removed() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.txt", b"same");
        let b = write(dir.path(), "b.txt", b"same");
        let c = write(dir.path(), "c.txt", b"diff");
        let mut img = image::RgbImage::new(64, 48);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgb([(x * 4) as u8, (y * 5) as u8, 90]);
        }
        let p1 = dir.path().join("photo.png");
        img.save(&p1).unwrap();
        let p2 = dir.path().join("photo small.jpg");
        image::imageops::resize(&img, 32, 24, image::imageops::FilterType::Triangle)
            .save(&p2)
            .unwrap();
        let done = run(&request(
            "duplicates",
            vec![a.clone(), b.clone(), c.clone(), p1.clone(), p2.clone()],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert!(done.notices[0].starts_with("1 group of identical files"));
        assert!(done.notices[1].contains("look alike"), "{:?}", done.notices);
        let csv = fs::read_to_string(&done.outputs[0].path).unwrap();
        assert!(csv.contains("a.txt") && csv.contains("b.txt") && !csv.contains("c.txt"));
        for p in [a, b, c, p1, p2] {
            assert!(p.exists());
        }
    }
    #[test]
    fn compare_finds_first_difference_and_line_changes() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.txt", b"one\ntwo\nthree\n");
        let b = write(dir.path(), "b.txt", b"one\n2\nthree\nfour\n");
        let done = run(&request(
            "file-compare",
            vec![a.clone(), b],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(done.notices[0], "The files differ, first at byte 5.");
        assert_eq!(done.notices[1], "2 lines added and 1 removed.");
        let same = write(dir.path(), "c.txt", b"one\ntwo\nthree\n");
        let done = run(&request(
            "file-compare",
            vec![a, same],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(
            done.notices[0],
            "The two files are identical, byte for byte."
        );
    }
    #[test]
    fn compare_can_ignore_spacing_and_case_and_reads_documents() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.txt", b"One  two\r\nthree\r\n");
        let b = write(dir.path(), "b.txt", b"one two\nthree\n");
        let go = |space, case| {
            let options = FileToolOptions {
                ignore_space: Some(space),
                ignore_case: Some(case),
                ..Default::default()
            };
            run(&request(
                "file-compare",
                vec![a.clone(), b.clone()],
                options,
            ))
            .unwrap()
        };
        assert_eq!(go(false, false).notices[1], "2 lines added and 2 removed.");
        assert_eq!(go(true, false).notices[1], "1 line added and 1 removed.");
        assert_eq!(
            go(true, true).notices[1],
            "The lines match; only what you chose to ignore differs."
        );
        let rtf = |name: &str, body: &str| {
            write(dir.path(), name, format!("{{\\rtf1 {body}}}").as_bytes())
        };
        let done = run(&request(
            "file-compare",
            vec![
                rtf("a.rtf", "Hello\\par World"),
                rtf("b.rtf", "Hello\\par There"),
            ],
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(done.notices[1], "1 line added and 1 removed in the text.");
        let report = fs::read_to_string(&done.outputs[0].path).unwrap();
        assert!(
            report.contains("-World") && report.contains("+There"),
            "{report}"
        );
    }
    #[test]
    fn line_changes_are_a_patch_that_applies() {
        let old: String = (0..40).map(|i| format!("line {i}\n")).collect();
        let new = old
            .replace("line 3\n", "")
            .replace("line 30\n", "line 30\nextra");
        let (ours, added, removed) = line_changes(&old, &new, false, false);
        let theirs = similar::TextDiff::from_lines(&old, &new)
            .unified_diff()
            .context_radius(3)
            .to_string();
        assert_eq!((added, removed), (1, 2));
        assert_eq!(ours, theirs);
    }
    #[test]
    fn rename_numbers_in_order_and_tidies_names() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = ["Trip 10 COPY.txt", "Trip 2 copy.txt", "trip 1.txt"]
            .iter()
            .map(|n| write(dir.path(), n, b"x"))
            .collect();
        let plan = |options: FileToolOptions| {
            run(&request(
                "batch-rename",
                files.clone(),
                FileToolOptions {
                    preview: Some(true),
                    ..options
                },
            ))
            .map(|d| d.preview.into_iter().map(|(_, n)| n).collect::<Vec<_>>())
        };
        assert_eq!(
            plan(FileToolOptions {
                pattern: Some("{n} {name}".into()),
                order: Some("name".into()),
                number_step: Some(10),
                start_number: Some(10),
                find: Some(" copy".into()),
                replace: Some(String::new()),
                ignore_case: Some(true),
                spaces: Some("underscore".into()),
                ..Default::default()
            })
            .unwrap(),
            ["30_Trip_10.txt", "20_Trip_2.txt", "10_trip_1.txt"]
        );
        assert_eq!(
            plan(FileToolOptions {
                drop_start: Some(5),
                ..Default::default()
            })
            .unwrap(),
            ["10 COPY.txt", "2 copy.txt", "1.txt"]
        );
        assert!(
            plan(FileToolOptions {
                drop_end: Some(6),
                ..Default::default()
            })
            .is_err()
        );
    }
    #[test]
    fn rename_previews_copies_and_renames_in_place_safely() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "IMG_001.JPG", b"a");
        let b = write(dir.path(), "IMG_002.JPG", b"b");
        let options = FileToolOptions {
            pattern: Some("Holiday {n}".into()),
            digits: Some(2),
            case: Some("lower".into()),
            preview: Some(true),
            ..Default::default()
        };
        let preview = run(&request(
            "batch-rename",
            vec![a.clone(), b.clone()],
            options.clone(),
        ))
        .unwrap();
        assert_eq!(
            preview.preview[0],
            ("IMG_001.JPG".into(), "holiday 01.jpg".into())
        );
        assert!(preview.outputs.is_empty() && a.exists());
        // Copies by default: originals stay as they are.
        let copied = run(&request(
            "batch-rename",
            vec![a.clone(), b.clone()],
            FileToolOptions {
                preview: None,
                ..options.clone()
            },
        ))
        .unwrap();
        assert!(
            copied.outputs[0].directory && copied.outputs[0].path.join("holiday 02.jpg").is_file()
        );
        assert!(a.exists() && b.exists());
        // Clashing names are refused before anything changes.
        let clash = FileToolOptions {
            pattern: Some("same".into()),
            ..Default::default()
        };
        assert!(run(&request("batch-rename", vec![a.clone(), b.clone()], clash)).is_err());
        // Swapping two names in place works through temporary names.
        let swap = FileToolOptions {
            find: Some("001".into()),
            replace: Some("X".into()),
            in_place: Some(true),
            ..Default::default()
        };
        let done = run(&request("batch-rename", vec![a.clone()], swap)).unwrap();
        assert_eq!(fs::read(dir.path().join("IMG_X.JPG")).unwrap(), b"a");
        assert!(!a.exists());
        assert_eq!(done.outputs.len(), 1);
        // An existing file outside the batch blocks the rename.
        write(dir.path(), "taken.JPG", b"t");
        let blocked = FileToolOptions {
            pattern: Some("taken".into()),
            in_place: Some(true),
            ..Default::default()
        };
        assert!(run(&request("batch-rename", vec![b.clone()], blocked)).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"b");
    }
    #[test]
    fn split_and_join_round_trip_with_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let data: Vec<u8> = (0..10_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let input = write(dir.path(), "movie.mp4", &data);
        let done = run(&request(
            "file-split",
            vec![input.clone()],
            FileToolOptions {
                part_bytes: Some(4096),
                ..Default::default()
            },
        ))
        .unwrap();
        let folder = &done.outputs[0].path;
        let mut parts: Vec<PathBuf> = fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| !p.to_string_lossy().ends_with(".sha256"))
            .collect();
        parts.sort();
        assert_eq!(parts.len(), 3);
        parts.reverse();
        let joined = run(&request(
            "file-join",
            parts.clone(),
            FileToolOptions::default(),
        ))
        .unwrap();
        assert_eq!(fs::read(&joined.outputs[0].path).unwrap(), data);
        assert!(joined.notices[0].contains("matches"));
        // A missing part is named.
        assert!(
            run(&request(
                "file-join",
                vec![parts[0].clone(), parts[2].clone()],
                FileToolOptions::default()
            ))
            .is_err()
        );
    }
    #[test]
    fn reports_flag_mismatched_extensions() {
        let dir = tempfile::tempdir().unwrap();
        let fake = write(dir.path(), "photo.jpg", b"%PDF-1.7 not really");
        let done = run(&request(
            "file-report",
            vec![fake],
            FileToolOptions::default(),
        ))
        .unwrap();
        let csv = fs::read_to_string(&done.outputs[0].path).unwrap();
        assert!(csv.contains("Named .jpg but contains PDF"), "{csv}");
        assert!(done.notices[0].contains("doesn't match"));
        assert_eq!(
            date(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000)),
            "2023-11-14 22:13 UTC"
        );
    }

    #[test]
    fn reports_folder_totals_and_the_largest_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        let inputs = vec![
            write(dir.path(), "top.bin", &[0; 10]),
            write(&dir.path().join("a"), "mid.bin", &[0; 2000]),
            write(&dir.path().join("a/b"), "deep.bin", &[0; 3000]),
        ];
        let options = FileToolOptions {
            to: Some("txt".into()),
            ..Default::default()
        };
        let done = run(&request("file-report", inputs, options)).unwrap();
        let text = std::fs::read_to_string(&done.outputs[0].path).unwrap();
        for line in [
            "Total: 3 files, 5.0 KB",
            "  3.0 KB  a/b/deep.bin",
            "  5.0 KB  a (2 files)",
            "  3.0 KB  a/b (1 file)",
        ] {
            assert!(text.replace('\\', "/").contains(line), "{line}: {text}");
        }
        assert!(done.notices.iter().any(|n| n.contains("Folder totals")));
    }

    /// Everything in a folder, by name, with its contents.
    fn listing(folder: &Path) -> Vec<(String, Vec<u8>)> {
        let mut found: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| (display_name(&p), fs::read(&p).unwrap()))
            .collect();
        found.sort();
        found
    }

    /// Renames `1`, `2` and `3` to one more than they are, and runs `meddle`
    /// before each file is moved to its new name.
    fn rename_chain(folder: &Path, meddle: &(dyn Fn(usize) + Sync)) -> Result<(), Error> {
        let inputs = ["1", "2", "3"].map(|n| folder.join(format!("{n}.txt")));
        let options = FileToolOptions {
            pattern: Some("{n}".into()),
            start_number: Some(2),
            digits: Some(1),
            in_place: Some(true),
            ..Default::default()
        };
        super::super::run_file_tool(
            &request("batch-rename", inputs.into(), options),
            &crate::Cancellation::default(),
            &|p| {
                if p.stage == "Renaming" {
                    meddle(p.completed);
                }
            },
        )
        .map(drop)
    }

    #[test]
    fn a_chain_of_names_is_renamed_or_put_back_whole() {
        let fill = || {
            let dir = tempfile::tempdir().unwrap();
            for n in ["1", "2", "3"] {
                write(dir.path(), &format!("{n}.txt"), n.as_bytes());
            }
            dir
        };
        let entry = |n: &str, c: &str| (format!("{n}.txt"), c.as_bytes().to_vec());

        let dir = fill();
        rename_chain(dir.path(), &|_| {}).unwrap();
        assert_eq!(
            listing(dir.path()),
            [entry("2", "1"), entry("3", "2"), entry("4", "3")]
        );

        // Another program takes the last free name just before it is needed.
        for at in 0..3 {
            let dir = fill();
            let taken = ["4.txt", "2.txt", "3.txt"][at];
            let failed = rename_chain(dir.path(), &|step| {
                if step == at {
                    write(dir.path(), taken, b"other");
                }
            });
            let message = failed.unwrap_err().to_string();
            let found = listing(dir.path());
            assert!(found.iter().any(|(n, c)| n == taken && c == b"other"));
            for n in ["1", "2", "3"] {
                let (name, _) = found.iter().find(|(_, c)| c == n.as_bytes()).unwrap();
                if format!("{n}.txt") == taken {
                    assert!(message.contains(name.as_str()), "{message}");
                } else {
                    assert_eq!(*name, format!("{n}.txt"), "step {at}: {message}");
                }
            }
        }
    }

    #[test]
    fn joining_without_the_manifest_says_it_was_not_checked() {
        let dir = tempfile::tempdir().unwrap();
        let input = write(dir.path(), "._data", &[7; 3000]);
        let options = FileToolOptions {
            part_bytes: Some(1024),
            ..Default::default()
        };
        let made = run(&request("file-split", vec![input], options)).unwrap();
        let folder = made.outputs[0].path.clone();
        let part = |n: u32| folder.join(format!("._data.00{n}"));
        let join = |parts: Vec<PathBuf>| run(&request("file-join", parts, Default::default()));

        // A name that starts with `._` is still the person's own file.
        let whole = join(vec![part(1), part(2), part(3)]).unwrap();
        assert_eq!(whole.source_bytes, 3000);
        assert!(whole.notices[0].contains("matches"), "{:?}", whole.notices);
        assert!(join(vec![part(1), part(2)]).is_err(), "the manifest knows");

        fs::remove_file(folder.join("._data.sha256")).unwrap();
        let cut = join(vec![part(1), part(2)]).unwrap();
        assert!(cut.notices[0].contains("a later part may be missing"));
        let all = join(vec![part(1), part(2), part(3)]).unwrap();
        assert!(all.notices[0].starts_with("Not checked"));
    }
}
