//! Downloading, verifying and installing a Filewirl update.
//!
//! The check in [`crate::updates`] only learns that a newer release exists.
//! This module does everything after that, and trusts nothing it is sent:
//!
//! * The feed (`latest.json`, one per GitHub release) is parsed strictly and
//!   its version must be newer than the running one and must match the release
//!   tag. A feed that offers an older or equal version is never installed.
//! * Downloads are HTTPS only, from this repository's GitHub release assets.
//! * The archive must carry a minisign signature made by the key compiled into
//!   this build. The signature's trusted comment binds the archive to one
//!   version and one platform, so a validly signed older archive cannot be
//!   replayed as a newer one, or a Windows build served to a Mac.
//! * Nothing is installed from the download directly. The archive is unpacked
//!   into a fresh staging folder, checked (same bundle identifier, announced
//!   version, valid code signature on macOS) and only then marked ready.
//! * Installing replaces the app bundle after Studio has quit, keeps the old
//!   bundle until the new one is in place, and rolls back if the swap fails.
//!
//! Settings and history live in the person's data directory and the webview
//! profile, never inside the app bundle, so replacing the bundle keeps them as
//! long as the bundle identifier is unchanged, which is checked above.
use crate::updates::{Version, curl, current_version};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, State};

/// The public half of the update signing key. The private half exists only as
/// a CI secret. Until the owner generates a key pair this file holds a note,
/// and updates are offered for manual download only.
const PUBLIC_KEY: &str = include_str!("../updater/filewirl-update.pub");
const REPOSITORY_PATH: &str = "/RohitPulamarasetty/filewirl/releases/download/";
const MAX_FEED_BYTES: usize = 1_000_000;
const MAX_ARCHIVE_BYTES: u64 = 600_000_000;
const MAX_SIGNATURE_BYTES: usize = 4096;

#[derive(Debug, PartialEq)]
pub enum UpdateError {
    BadFeed(&'static str),
    /// The feed offers this version or an older one.
    NotNewer,
    /// The feed is for a pre-release channel the running build did not opt into.
    Channel,
    NoPlatform,
    UntrustedUrl,
    NoKey,
    BadSignature,
    WrongTarget,
    Staging(String),
}
impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadFeed(why) => write!(f, "The update information was not valid ({why})."),
            Self::NotNewer => f.write_str("That version is not newer than this one."),
            Self::Channel => f.write_str("That release is on a different update channel."),
            Self::NoPlatform => f.write_str("This release has no update for this computer."),
            Self::UntrustedUrl => f.write_str("The update is not hosted where Filewirl allows."),
            Self::NoKey => f.write_str(
                "This build has no update signing key, so it cannot install updates. Download the new version from GitHub instead.",
            ),
            Self::BadSignature => f.write_str(
                "The update’s signature did not check out, so it was discarded. Nothing was installed.",
            ),
            Self::WrongTarget => f.write_str(
                "The update was signed for a different version or computer, so it was discarded.",
            ),
            Self::Staging(why) => write!(f, "The update could not be prepared: {why}"),
        }
    }
}

/// The platform name used by the feed and by signatures.
pub fn platform_key() -> &'static str {
    use std::env::consts::{ARCH, OS};
    match (OS, ARCH) {
        ("macos", "aarch64") => "darwin-aarch64",
        ("macos", "x86_64") => "darwin-x86_64",
        ("windows", "x86_64") => "windows-x86_64",
        ("windows", "aarch64") => "windows-aarch64",
        ("linux", "x86_64") => "linux-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        _ => "unsupported",
    }
}

/// What the signature's trusted comment must say for one archive.
pub fn expected_comment(version: &str, platform: &str) -> String {
    format!("filewirl-update version={version} platform={platform}")
}

// ---------------------------------------------------------------- feed

#[derive(Deserialize)]
struct RawFeed {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    pub_date: String,
    platforms: BTreeMap<String, RawPlatform>,
}
#[derive(Deserialize)]
struct RawPlatform {
    url: String,
    signature: String,
    #[serde(default)]
    size: u64,
}

/// One update this computer may install, after the feed passed every rule.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Offer {
    pub version: String,
    pub notes: String,
    pub published: String,
    pub url: String,
    pub signature: String,
    pub bytes: u64,
}

/// Only this repository's release assets may be downloaded, over HTTPS.
pub fn validate_download_url(url: &str) -> Result<(), UpdateError> {
    let rest = url
        .strip_prefix("https://")
        .ok_or(UpdateError::UntrustedUrl)?;
    let (host, path) = rest.split_once('/').ok_or(UpdateError::UntrustedUrl)?;
    let path = format!("/{path}");
    let clean = url.len() <= 300
        && url.is_ascii()
        && !url.contains(['?', '#', '\\', '%', ' ', '@'])
        && !path.split('/').any(|part| part == ".." || part == ".")
        && host == "github.com"
        && path.starts_with(REPOSITORY_PATH)
        && path.len() > REPOSITORY_PATH.len() + 2;
    if clean {
        Ok(())
    } else {
        Err(UpdateError::UntrustedUrl)
    }
}

/// Reads a feed and decides whether it offers this computer an update.
///
/// `Ok(None)` means the running version is the newest. Errors explain why an
/// offer was refused; a downgrade is [`UpdateError::NotNewer`].
pub fn parse_feed(
    text: &str,
    current: &str,
    platform: &str,
    release_tag: Option<&str>,
) -> Result<Offer, UpdateError> {
    if text.len() > MAX_FEED_BYTES {
        return Err(UpdateError::BadFeed("too large"));
    }
    let feed: RawFeed =
        serde_json::from_str(text).map_err(|_| UpdateError::BadFeed("not understood"))?;
    let offered = Version::parse(&feed.version).ok_or(UpdateError::BadFeed("version"))?;
    let mine = Version::parse(current).ok_or(UpdateError::BadFeed("this version"))?;
    // A feed is for exactly one release; a tag mismatch means it was swapped.
    if let Some(tag) = release_tag
        && Version::parse(tag).as_ref() != Some(&offered)
    {
        return Err(UpdateError::BadFeed("version does not match its release"));
    }
    if offered <= mine {
        return Err(UpdateError::NotNewer);
    }
    if offered.is_prerelease() && !mine.is_prerelease() {
        return Err(UpdateError::Channel);
    }
    let entry = feed
        .platforms
        .get(platform)
        .ok_or(UpdateError::NoPlatform)?;
    validate_download_url(&entry.url)?;
    if entry.signature.trim().is_empty() || entry.signature.len() > MAX_SIGNATURE_BYTES {
        return Err(UpdateError::BadFeed("signature"));
    }
    Ok(Offer {
        version: feed
            .version
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_owned(),
        notes: feed.notes.chars().take(4000).collect(),
        published: feed.pub_date.chars().take(10).collect(),
        url: entry.url.clone(),
        signature: entry.signature.clone(),
        bytes: entry.size,
    })
}

// ----------------------------------------------------------- signature

pub fn signing_key_present() -> bool {
    signing_key().is_ok()
}

fn signing_key() -> Result<PublicKey, UpdateError> {
    PublicKey::decode(PUBLIC_KEY).map_err(|_| UpdateError::NoKey)
}

/// Accepts a minisign signature as written by `minisign -S`, or the same
/// text wrapped in base64 the way Tauri's signer stores it.
fn signature_text(text: &str) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let text = text.trim();
    if text.starts_with("untrusted comment:") {
        return text.to_owned();
    }
    STANDARD
        .decode(text)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| text.to_owned())
}

/// Checks the archive against the key, streaming it from disk, and checks the
/// signed comment names this version and platform.
pub fn verify_archive(
    key: &PublicKey,
    signature: &str,
    archive: &Path,
    version: &str,
    platform: &str,
) -> Result<(), UpdateError> {
    let signature =
        Signature::decode(&signature_text(signature)).map_err(|_| UpdateError::BadSignature)?;
    let mut file = fs::File::open(archive).map_err(|e| UpdateError::Staging(e.to_string()))?;
    let mut verifier = key
        .verify_stream(&signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| UpdateError::Staging(e.to_string()))?;
        if n == 0 {
            break;
        }
        verifier.update(&buffer[..n]);
    }
    verifier.finalize().map_err(|_| UpdateError::BadSignature)?;
    if signature.trusted_comment() != expected_comment(version, platform) {
        return Err(UpdateError::WrongTarget);
    }
    Ok(())
}

// ------------------------------------------------------------- staging

/// A verified update waiting to be installed.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Staged {
    pub version: String,
    pub platform: String,
    /// Relative to the staging folder: the unpacked app bundle on macOS, the
    /// verified installer elsewhere.
    pub payload: String,
    pub install_on_quit: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct StagedView {
    pub version: String,
    pub install_on_quit: bool,
    /// False when this system opens the verified installer instead of
    /// replacing the app itself.
    pub replaces_app: bool,
}

#[derive(Default)]
pub struct Updater {
    offer: Mutex<Option<Offer>>,
    staged: Mutex<Option<(PathBuf, Staged)>>,
    busy: AtomicBool,
    relaunch: AtomicBool,
}

impl Updater {
    /// Picks up an update staged by an earlier run, dropping anything stale.
    pub fn load(folder: &Path) -> Self {
        let this = Self::default();
        let mut found = None;
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.flatten() {
                let dir = entry.path();
                let staged = fs::read_to_string(dir.join("staged.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<Staged>(&t).ok());
                let fresh = staged.as_ref().is_some_and(|s| {
                    s.platform == platform_key()
                        && dir.join(&s.payload).exists()
                        && Version::parse(&s.version)
                            .zip(Version::parse(current_version()))
                            .is_some_and(|(staged, mine)| staged > mine)
                });
                match (fresh, staged) {
                    (true, Some(staged)) if found.is_none() => found = Some((dir, staged)),
                    _ if dir.is_dir() => {
                        let _ = fs::remove_dir_all(&dir);
                    }
                    _ => {}
                }
            }
        }
        *this.staged.lock().unwrap() = found;
        this
    }

    fn view(&self) -> Option<StagedView> {
        self.staged
            .lock()
            .unwrap()
            .as_ref()
            .map(|(_, s)| StagedView {
                version: s.version.clone(),
                install_on_quit: s.install_on_quit,
                replaces_app: cfg!(target_os = "macos"),
            })
    }

    pub fn remember_offer(&self, offer: Option<Offer>) {
        *self.offer.lock().unwrap() = offer;
    }
}

fn updates_folder(app: &AppHandle) -> Result<PathBuf, UpdateError> {
    app.path()
        .app_data_dir()
        .map(|p| p.join("updates"))
        .map_err(|e| UpdateError::Staging(e.to_string()))
}

fn run_curl_download(url: &str, to: &Path) -> Result<(), UpdateError> {
    let status = std::process::Command::new(curl())
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "900",
            "--max-filesize",
            &MAX_ARCHIVE_BYTES.to_string(),
            "--user-agent",
            "Filewirl-update",
            "--output",
        ])
        .arg(to)
        .arg(url)
        .status()
        .map_err(|e| UpdateError::Staging(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(UpdateError::Staging(
            "the download did not finish. Check your internet connection and try again.".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn plist_value(plist: &Path, key: &str) -> Option<String> {
    let out = std::process::Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(plist)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The outermost `.app` that contains this process: the bundle to replace.
#[cfg(target_os = "macos")]
fn running_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors()
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        .last()
        .map(Path::to_path_buf)
}

/// Unpacks and checks a macOS update archive, returning the app bundle's
/// path relative to `stage`.
#[cfg(target_os = "macos")]
fn unpack_and_check(stage: &Path, archive: &Path, version: &str) -> Result<String, UpdateError> {
    let fail = |why: &str| UpdateError::Staging(why.to_owned());
    let out = stage.join("app");
    fs::create_dir(&out).map_err(|e| UpdateError::Staging(e.to_string()))?;
    let status = std::process::Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(&out)
        .status()
        .map_err(|e| UpdateError::Staging(e.to_string()))?;
    if !status.success() {
        return Err(fail("the archive could not be unpacked."));
    }
    let mut bundles = fs::read_dir(&out)
        .map_err(|e| UpdateError::Staging(e.to_string()))?
        .flatten()
        .map(|e| e.path())
        .collect::<Vec<_>>();
    if bundles.len() != 1 || bundles[0].extension().is_none_or(|e| e != "app") {
        return Err(fail("the archive must hold exactly one app."));
    }
    let bundle = bundles.remove(0);
    let plist = bundle.join("Contents/Info.plist");
    // Release builds stamp FilewirlRelease (for example 0.2.0-preview.1), since
    // macOS wants a purely numeric CFBundleShortVersionString.
    let announced = plist_value(&plist, "FilewirlRelease")
        .or_else(|| plist_value(&plist, "CFBundleShortVersionString"));
    if announced.as_deref() != Some(version) {
        return Err(fail("the app inside is not the announced version."));
    }
    let mine = running_bundle().map(|b| b.join("Contents/Info.plist"));
    let same_id = mine
        .and_then(|p| plist_value(&p, "CFBundleIdentifier"))
        .zip(plist_value(&plist, "CFBundleIdentifier"))
        .is_some_and(|(a, b)| a == b);
    if !same_id {
        return Err(fail(
            "the app inside has a different identity, so settings would not carry over.",
        ));
    }
    let valid = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&bundle)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !valid {
        return Err(fail("the app inside has an invalid code signature."));
    }
    let name = bundle.file_name().unwrap().to_string_lossy().into_owned();
    Ok(format!("app/{name}"))
}

/// Downloads, verifies and unpacks `offer` into a fresh staging folder.
fn stage(
    folder: &Path,
    offer: &Offer,
    install_on_quit: bool,
) -> Result<(PathBuf, Staged), UpdateError> {
    // Re-check the offer so a bad one cannot arrive through shared state.
    validate_download_url(&offer.url)?;
    let key = signing_key()?;
    let platform = platform_key();
    fs::create_dir_all(folder).map_err(|e| UpdateError::Staging(e.to_string()))?;
    let scratch = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(folder)
        .map_err(|e| UpdateError::Staging(e.to_string()))?;
    let name = offer.url.rsplit('/').next().unwrap_or("update");
    let archive = scratch.path().join(name);
    run_curl_download(&offer.url, &archive)?;
    verify_archive(&key, &offer.signature, &archive, &offer.version, platform)?;
    #[cfg(target_os = "macos")]
    let payload = unpack_and_check(scratch.path(), &archive, &offer.version)?;
    #[cfg(not(target_os = "macos"))]
    let payload = name.to_owned();
    let staged = Staged {
        version: offer.version.clone(),
        platform: platform.to_owned(),
        payload,
        install_on_quit,
    };
    write_staged(scratch.path(), &staged)?;
    let final_dir = folder.join(format!("{}-{platform}", offer.version));
    if final_dir.exists() {
        fs::remove_dir_all(&final_dir).map_err(|e| UpdateError::Staging(e.to_string()))?;
    }
    let kept = scratch.keep();
    fs::rename(&kept, &final_dir).map_err(|e| UpdateError::Staging(e.to_string()))?;
    Ok((final_dir, staged))
}

fn write_staged(dir: &Path, staged: &Staged) -> Result<(), UpdateError> {
    // Written through a handle and flushed so the record is whole on disk.
    use std::io::Write;
    let mut file = fs::File::create(dir.join("staged.json"))
        .map_err(|e| UpdateError::Staging(e.to_string()))?;
    file.write_all(serde_json::to_string(staged).unwrap().as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| UpdateError::Staging(e.to_string()))
}

// ------------------------------------------------------------- install

/// Swaps one app bundle for another after the running process has exited.
///
/// Arguments: pid, current bundle, new bundle, backup path, relaunch (0/1).
/// The new bundle is first copied next to the current one so the swap is two
/// renames on one volume; any failure puts the original back.
#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SWAP_SCRIPT: &str = r#"#!/bin/sh
pid=$1; cur=$2; new=$3; bak=$4; relaunch=$5
n=0
while kill -0 "$pid" 2>/dev/null; do
  n=$((n+1)); [ "$n" -gt 600 ] && exit 3
  sleep 0.1
done
tmp="$cur.update"
[ -e "$bak" ] || [ -e "$tmp" ] && exit 4
if command -v ditto >/dev/null 2>&1; then ditto "$new" "$tmp"; else cp -R "$new" "$tmp"; fi || { rm -rf "$tmp"; exit 5; }
mv "$cur" "$bak" || { rm -rf "$tmp"; exit 6; }
if mv "$tmp" "$cur"; then
  rm -rf "$bak"
  [ "$relaunch" = 1 ] && command -v open >/dev/null 2>&1 && open "$cur"
  exit 0
fi
mv "$bak" "$cur"
rm -rf "$tmp"
exit 7
"#;

#[cfg(target_os = "macos")]
fn spawn_swap(staged_dir: &Path, staged: &Staged, relaunch: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    let current = running_bundle().ok_or("The running app could not be located.")?;
    let parent = current.parent().ok_or("The running app has no folder.")?;
    let writable = tempfile::Builder::new()
        .prefix(".filewirl-write-test-")
        .tempfile_in(parent)
        .is_ok();
    if !writable {
        return Err("Filewirl can’t replace itself in this folder. Move it to Applications, or download the new version.".into());
    }
    let script = staged_dir.join("swap.sh");
    fs::write(&script, SWAP_SCRIPT).map_err(|e| e.to_string())?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let backup = parent.join(format!(
        ".{}.previous",
        current.file_name().unwrap().to_string_lossy()
    ));
    std::process::Command::new("/bin/sh")
        .arg(&script)
        .arg(std::process::id().to_string())
        .arg(&current)
        .arg(staged_dir.join(&staged.payload))
        .arg(backup)
        .arg(if relaunch { "1" } else { "0" })
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Called as Studio exits: starts the swap if one was requested.
pub fn apply_on_exit(app: &AppHandle) {
    let state = app.state::<Updater>();
    let relaunch = state.relaunch.load(Ordering::Acquire);
    let staged = state.staged.lock().unwrap().clone();
    let Some((dir, staged)) = staged else { return };
    if !(relaunch || staged.install_on_quit) {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = spawn_swap(&dir, &staged, relaunch);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (dir, staged);
}

// ------------------------------------------------------------ commands

fn text(e: UpdateError) -> String {
    e.to_string()
}

#[tauri::command]
pub async fn download_update(
    app: AppHandle,
    state: State<'_, Updater>,
    install_on_quit: bool,
) -> Result<StagedView, String> {
    if state.busy.swap(true, Ordering::AcqRel) {
        return Err("An update is already being prepared.".into());
    }
    let result = async {
        let offer = state
            .offer
            .lock()
            .unwrap()
            .clone()
            .ok_or("Check for updates first.")?;
        // Refuse anything that is not strictly newer, even from earlier state.
        let newer = Version::parse(&offer.version)
            .zip(Version::parse(current_version()))
            .is_some_and(|(o, m)| o > m);
        if !newer {
            return Err(text(UpdateError::NotNewer));
        }
        let folder = updates_folder(&app).map_err(text)?;
        let old = state.staged.lock().unwrap().take();
        let staged =
            tauri::async_runtime::spawn_blocking(move || stage(&folder, &offer, install_on_quit))
                .await
                .map_err(|_| "The update ended unexpectedly.".to_owned())?
                .map_err(text)?;
        if let Some((dir, _)) = old
            && dir != staged.0
        {
            let _ = fs::remove_dir_all(dir);
        }
        *state.staged.lock().unwrap() = Some(staged);
        Ok(state.view().expect("just staged"))
    }
    .await;
    state.busy.store(false, Ordering::Release);
    result
}

#[tauri::command]
pub fn update_status(state: State<'_, Updater>) -> Option<StagedView> {
    state.view()
}

#[tauri::command]
pub fn set_install_on_quit(state: State<'_, Updater>, enabled: bool) -> Result<(), String> {
    let mut guard = state.staged.lock().unwrap();
    let (dir, staged) = guard.as_mut().ok_or("No update is ready.")?;
    staged.install_on_quit = enabled;
    write_staged(dir, staged).map_err(text)
}

/// Quits Studio and installs the staged update, reopening it afterwards.
#[tauri::command]
pub fn install_update(app: AppHandle, state: State<'_, Updater>) -> Result<(), String> {
    let (dir, staged) = state
        .staged
        .lock()
        .unwrap()
        .clone()
        .ok_or("No update is ready.")?;
    if cfg!(target_os = "macos") {
        state.relaunch.store(true, Ordering::Release);
        app.exit(0);
    } else {
        // Windows and Linux: open the verified installer; the person runs it.
        crate::platform::open(&dir.join(&staged.payload))?;
    }
    Ok(())
}

#[tauri::command]
pub fn discard_update(state: State<'_, Updater>) {
    if let Some((dir, _)) = state.staged.lock().unwrap().take() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: &str = include_str!("../tests/fixtures/update/test-a.pub");
    const KEY_B: &str = include_str!("../tests/fixtures/update/test-b.pub");
    const SIG_NEW: &str = include_str!("../tests/fixtures/update/payload-0.2.0.sig");
    const SIG_OLD: &str = include_str!("../tests/fixtures/update/payload-0.1.5.sig");
    const SIG_B: &str = include_str!("../tests/fixtures/update/payload-keyB.sig");
    const PAYLOAD: &[u8] = include_bytes!("../tests/fixtures/update/payload.bin");
    const GOOD_URL: &str = "https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.2.0/Filewirl-0.2.0.app.tar.gz";

    fn archive(bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("update.bin");
        fs::write(&path, bytes).unwrap();
        (dir, path)
    }
    fn key(text: &str) -> PublicKey {
        PublicKey::decode(text).unwrap()
    }
    fn feed(version: &str, url: &str) -> String {
        serde_json::json!({
            "version": version, "notes": "Fixes.", "pub_date": "2026-12-06T00:00:00Z",
            "platforms": {"darwin-aarch64": {"url": url, "signature": SIG_NEW, "size": 12}}
        })
        .to_string()
    }

    #[test]
    fn a_valid_signature_for_this_version_and_platform_is_accepted() {
        let (_d, path) = archive(PAYLOAD);
        verify_archive(&key(KEY_A), SIG_NEW, &path, "0.2.0", "darwin-aarch64").unwrap();
    }

    #[test]
    fn a_tampered_archive_is_rejected() {
        let mut bytes = PAYLOAD.to_vec();
        bytes[3] ^= 1;
        let (_d, path) = archive(&bytes);
        assert_eq!(
            verify_archive(&key(KEY_A), SIG_NEW, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::BadSignature)
        );
    }

    #[test]
    fn a_signature_from_another_key_is_rejected() {
        let (_d, path) = archive(PAYLOAD);
        assert_eq!(
            verify_archive(&key(KEY_A), SIG_B, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::BadSignature)
        );
        // And the right signature does not verify under the wrong key.
        assert_eq!(
            verify_archive(&key(KEY_B), SIG_NEW, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::BadSignature)
        );
    }

    #[test]
    fn garbage_or_missing_signatures_are_rejected() {
        let (_d, path) = archive(PAYLOAD);
        for bad in ["", "not a signature", "untrusted comment: x\nAAAA\n"] {
            assert_eq!(
                verify_archive(&key(KEY_A), bad, &path, "0.2.0", "darwin-aarch64"),
                Err(UpdateError::BadSignature)
            );
        }
    }

    #[test]
    fn an_older_signed_archive_cannot_pose_as_a_newer_one() {
        let (_d, path) = archive(PAYLOAD);
        assert_eq!(
            verify_archive(&key(KEY_A), SIG_OLD, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::WrongTarget)
        );
    }

    #[test]
    fn a_signature_for_another_platform_is_rejected() {
        let (_d, path) = archive(PAYLOAD);
        assert_eq!(
            verify_archive(&key(KEY_A), SIG_NEW, &path, "0.2.0", "windows-x86_64"),
            Err(UpdateError::WrongTarget)
        );
    }

    #[test]
    fn tauri_style_wrapped_signatures_are_understood() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let (_d, path) = archive(PAYLOAD);
        let wrapped = STANDARD.encode(SIG_NEW);
        verify_archive(&key(KEY_A), &wrapped, &path, "0.2.0", "darwin-aarch64").unwrap();
    }

    #[test]
    fn the_shipped_placeholder_key_cannot_install_anything() {
        // Until the owner commits a real key, installs must fail closed.
        if PublicKey::decode(PUBLIC_KEY).is_err() {
            assert_eq!(signing_key().err(), Some(UpdateError::NoKey));
        }
    }

    #[test]
    fn the_feed_scripts_write_is_the_feed_studio_accepts() {
        // tests/fixtures/update/latest.json is made by scripts/make-update-feed.py
        // (checked by scripts/test-release-scripts.py), so both ends agree.
        let text = include_str!("../tests/fixtures/update/latest.json");
        let offer = parse_feed(text, "0.1.0", "darwin-aarch64", Some("v0.2.0")).unwrap();
        let (_d, path) = archive(PAYLOAD);
        verify_archive(
            &key(KEY_A),
            &offer.signature,
            &path,
            &offer.version,
            "darwin-aarch64",
        )
        .unwrap();
        assert_eq!(offer.bytes, PAYLOAD.len() as u64);
    }

    #[test]
    fn feed_offers_only_newer_versions() {
        let offer = parse_feed(
            &feed("0.2.0", GOOD_URL),
            "0.1.0",
            "darwin-aarch64",
            Some("v0.2.0"),
        )
        .unwrap();
        assert_eq!(offer.version, "0.2.0");
        assert_eq!(offer.published, "2026-12-06");
        assert_eq!(offer.url, GOOD_URL);
        for current in ["0.2.0", "0.2.1", "1.0.0"] {
            assert_eq!(
                parse_feed(&feed("0.2.0", GOOD_URL), current, "darwin-aarch64", None),
                Err(UpdateError::NotNewer),
                "{current}"
            );
        }
    }

    #[test]
    fn feed_downgrade_attempts_are_refused() {
        // A stale or replayed feed announcing an older release.
        assert_eq!(
            parse_feed(
                &feed("0.1.0-preview.1", GOOD_URL),
                "0.1.0-preview.3",
                "darwin-aarch64",
                None
            ),
            Err(UpdateError::NotNewer)
        );
        assert_eq!(
            parse_feed(
                &feed("0.1.0-preview.9", GOOD_URL),
                "0.1.0",
                "darwin-aarch64",
                None
            ),
            Err(UpdateError::NotNewer)
        );
    }

    #[test]
    fn feed_prereleases_stay_on_the_preview_channel() {
        assert_eq!(
            parse_feed(
                &feed("0.3.0-preview.1", GOOD_URL),
                "0.2.0",
                "darwin-aarch64",
                None
            ),
            Err(UpdateError::Channel)
        );
        assert!(
            parse_feed(
                &feed("0.3.0-preview.1", GOOD_URL),
                "0.2.0-preview.4",
                "darwin-aarch64",
                None
            )
            .is_ok()
        );
    }

    #[test]
    fn feed_must_match_its_release_and_platform() {
        assert!(matches!(
            parse_feed(
                &feed("0.2.0", GOOD_URL),
                "0.1.0",
                "darwin-aarch64",
                Some("v0.9.0")
            ),
            Err(UpdateError::BadFeed(_))
        ));
        assert_eq!(
            parse_feed(&feed("0.2.0", GOOD_URL), "0.1.0", "linux-x86_64", None),
            Err(UpdateError::NoPlatform)
        );
    }

    #[test]
    fn malformed_feeds_are_rejected() {
        for bad in [
            "",
            "[]",
            "{}",
            r#"{"version":"x","platforms":{}}"#,
            r#"{"version":"0.2.0"}"#,
        ] {
            assert!(
                parse_feed(bad, "0.1.0", "darwin-aarch64", None).is_err(),
                "{bad}"
            );
        }
        let huge = format!(
            r#"{{"version":"0.2.0","notes":"{}","platforms":{{}}}}"#,
            "x".repeat(MAX_FEED_BYTES)
        );
        assert!(matches!(
            parse_feed(&huge, "0.1.0", "darwin-aarch64", None),
            Err(UpdateError::BadFeed("too large"))
        ));
    }

    #[test]
    fn downloads_are_https_only_from_this_repository() {
        assert!(validate_download_url(GOOD_URL).is_ok());
        for bad in [
            "http://github.com/RohitPulamarasetty/filewirl/releases/download/v1/a.tar.gz",
            "https://evil.example/RohitPulamarasetty/filewirl/releases/download/v1/a.tar.gz",
            "https://github.com.evil.example/RohitPulamarasetty/filewirl/releases/download/v1/a",
            "https://github.com@evil.example/RohitPulamarasetty/filewirl/releases/download/v1/a",
            "https://github.com/Other/filewirl/releases/download/v1/a.tar.gz",
            "https://github.com/RohitPulamarasetty/filewirl/releases/download/../../x",
            "https://github.com/RohitPulamarasetty/filewirl/releases/download/v1/a?x=1",
            "https://github.com/RohitPulamarasetty/filewirl/releases/download/",
            "ftp://github.com/RohitPulamarasetty/filewirl/releases/download/v1/a",
            "file:///etc/passwd",
            "https://github.com:8443/RohitPulamarasetty/filewirl/releases/download/v1/a",
        ] {
            assert_eq!(
                validate_download_url(bad),
                Err(UpdateError::UntrustedUrl),
                "{bad}"
            );
        }
        let mut text = feed(
            "0.2.0",
            "http://github.com/RohitPulamarasetty/filewirl/releases/download/v0.2.0/a",
        );
        assert_eq!(
            parse_feed(&text, "0.1.0", "darwin-aarch64", None),
            Err(UpdateError::UntrustedUrl)
        );
        text = feed("0.2.0", "https://evil.example/a");
        assert_eq!(
            parse_feed(&text, "0.1.0", "darwin-aarch64", None),
            Err(UpdateError::UntrustedUrl)
        );
    }

    #[cfg(unix)]
    mod swap {
        use super::*;
        use std::process::Command;

        fn bundle(root: &Path, name: &str, marker: &str) -> PathBuf {
            let app = root.join(name);
            fs::create_dir_all(app.join("Contents")).unwrap();
            fs::write(app.join("Contents/marker"), marker).unwrap();
            app
        }
        fn run(cur: &Path, new: &Path, bak: &Path, pid: &str) -> i32 {
            let root = cur.parent().unwrap();
            let script = root.join("swap.sh");
            fs::write(&script, SWAP_SCRIPT).unwrap();
            Command::new("/bin/sh")
                .arg(&script)
                .args([pid])
                .args([cur, new, bak])
                .arg("0")
                .status()
                .unwrap()
                .code()
                .unwrap()
        }
        /// A process id that is not running.
        fn dead_pid() -> String {
            let mut child = Command::new("true").spawn().unwrap();
            let pid = child.id();
            child.wait().unwrap();
            pid.to_string()
        }

        #[test]
        fn swap_replaces_the_app_and_removes_the_backup() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let new = bundle(&root.path().join("stage-parent"), "Filewirl.app", "new");
            let bak = root.path().join(".Filewirl.app.previous");
            assert_eq!(run(&cur, &new, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "new"
            );
            assert!(!bak.exists());
            assert!(!root.path().join("Filewirl.app.update").exists());
        }

        #[test]
        fn swap_with_a_missing_new_app_keeps_the_original() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let missing = root.path().join("nowhere/Filewirl.app");
            let bak = root.path().join(".Filewirl.app.previous");
            assert_ne!(run(&cur, &missing, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "old"
            );
            assert!(!bak.exists());
        }

        #[test]
        fn swap_never_overwrites_an_existing_backup() {
            let root = tempfile::tempdir().unwrap();
            let cur = bundle(root.path(), "Filewirl.app", "old");
            let new = bundle(&root.path().join("s"), "Filewirl.app", "new");
            let bak = bundle(root.path(), ".Filewirl.app.previous", "keep");
            assert_ne!(run(&cur, &new, &bak, &dead_pid()), 0);
            assert_eq!(
                fs::read_to_string(cur.join("Contents/marker")).unwrap(),
                "old"
            );
            assert_eq!(
                fs::read_to_string(bak.join("Contents/marker")).unwrap(),
                "keep"
            );
        }
    }
}
