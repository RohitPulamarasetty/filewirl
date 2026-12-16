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
//! * Installing happens after Studio has quit, never while a job is running,
//!   and keeps the old app until the new one is in place (see [`crate::install`]).
//!
//! Settings and history live in the person's data directory and the webview
//! profile, never inside the app bundle, so replacing the bundle keeps them as
//! long as the bundle identifier is unchanged, which is checked above.
use crate::install;
#[cfg(target_os = "macos")]
use crate::install::running_bundle;
#[cfg(feature = "update-testing")]
use crate::update_testing;
use crate::updates::{PROTOCOLS, Version, curl_command, current_version};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

/// The public half of the update signing key. The private half exists only as
/// a CI secret. Until the owner generates a key pair this file holds a note,
/// and updates are offered for manual download only.
#[cfg(not(feature = "update-testing"))]
const PUBLIC_KEY: &str = include_str!("../updater/filewirl-update.pub");
#[cfg(feature = "update-testing")]
const PUBLIC_KEY: &str = update_testing::PUBLIC_KEY;
/// The successor key slot used while the update key is being rotated, and the
/// keys this build refuses. Both are plain files so a rotation or a revocation
/// ships as an ordinary release (docs/updates.md, "Key rotation and revocation").
#[cfg(not(feature = "update-testing"))]
const NEXT_KEY: &str = include_str!("../updater/filewirl-update-next.pub");
#[cfg(feature = "update-testing")]
const NEXT_KEY: &str = "";
#[cfg(not(feature = "update-testing"))]
const REVOKED_KEYS: &str = include_str!("../updater/revoked-keys.txt");
#[cfg(feature = "update-testing")]
const REVOKED_KEYS: &str = "";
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
    /// The person stopped the download.
    Cancelled,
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
            Self::Cancelled => f.write_str("Download cancelled. Nothing was changed."),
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
    #[cfg(feature = "update-testing")]
    if update_testing::allowed_url(url) {
        return Ok(());
    }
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

/// The key material of a minisign public key file: the base64 line, not the comment.
fn key_material(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
}

/// Every key this build trusts: the current key and, during a rotation, its
/// successor, minus any revoked key. A file that does not hold a key (the
/// empty successor slot) contributes nothing.
fn keyring(primary: &str, next: &str, revoked: &str) -> Vec<PublicKey> {
    let revoked: Vec<&str> = revoked
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    [primary, next]
        .into_iter()
        .filter(|text| key_material(text).is_some_and(|m| !revoked.contains(&m)))
        .filter_map(|text| PublicKey::decode(text).ok())
        .collect()
}

fn signing_keys() -> Result<Vec<PublicKey>, UpdateError> {
    let keys = keyring(PUBLIC_KEY, NEXT_KEY, REVOKED_KEYS);
    if keys.is_empty() {
        Err(UpdateError::NoKey)
    } else {
        Ok(keys)
    }
}

/// Like `verify_archive`, accepting a signature from any trusted key.
pub fn verify_archive_any(
    keys: &[PublicKey],
    signature: &str,
    archive: &Path,
    version: &str,
    platform: &str,
) -> Result<(), UpdateError> {
    let mut failure = UpdateError::BadSignature;
    for key in keys {
        match verify_archive(key, signature, archive, version, platform) {
            Ok(()) => return Ok(()),
            // A genuine signature for another version or platform is more useful to report.
            Err(UpdateError::WrongTarget) => failure = UpdateError::WrongTarget,
            Err(_) => {}
        }
    }
    Err(failure)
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
    /// Kept so an installer is verified again just before it runs.
    #[serde(default)]
    pub signature: String,
    /// An install was started. Still being here means it did not finish.
    #[serde(default)]
    pub attempted: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct StagedView {
    pub version: String,
    pub install_on_quit: bool,
    /// The last install did not finish and the previous version was kept.
    pub failed: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Progress {
    pub received: u64,
    /// 0 when the feed did not say.
    pub total: u64,
}

#[derive(Default)]
pub struct Updater {
    offer: Mutex<Option<Offer>>,
    staged: Mutex<Option<(PathBuf, Staged)>>,
    busy: AtomicBool,
    relaunch: AtomicBool,
    /// The file being downloaded and its announced size.
    downloading: Arc<Mutex<Option<(PathBuf, u64)>>>,
    cancel: Arc<AtomicBool>,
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
                failed: s.attempted,
            })
    }

    /// A restart-to-update is under way.
    pub fn restarting(&self) -> bool {
        self.relaunch.load(Ordering::Acquire)
    }

    #[cfg(feature = "update-testing")]
    pub fn failed_install(&self) -> bool {
        self.view().is_some_and(|v| v.failed)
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

/// Waits for the download, stopping it as soon as the person cancels.
fn wait_unless_cancelled(
    child: &mut std::process::Child,
    cancel: &AtomicBool,
) -> Result<std::process::ExitStatus, UpdateError> {
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(UpdateError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(e) => return Err(UpdateError::Staging(e.to_string())),
        }
    }
}

/// Downloads into `to`, resuming after a dropped connection. A slow link is
/// fine; only a stalled one is given up. The signature check afterwards covers
/// every byte, however many attempts it took.
fn run_curl_download(url: &str, to: &Path, cancel: &AtomicBool) -> Result<(), UpdateError> {
    download_over(PROTOCOLS, url, to, cancel)
}

fn download_over(
    protocols: &str,
    url: &str,
    to: &Path,
    cancel: &AtomicBool,
) -> Result<(), UpdateError> {
    for attempt in 1..=DOWNLOAD_ATTEMPTS {
        let mut child = curl_command()
            .args([
                "--silent",
                "--show-error",
                "--fail",
                "--location",
                "--proto",
                protocols,
                "--proto-redir",
                protocols,
                "--connect-timeout",
                "30",
                "--speed-limit",
                "1000",
                "--speed-time",
                "60",
                "--max-time",
                "3600",
                "--max-filesize",
                &MAX_ARCHIVE_BYTES.to_string(),
                "--user-agent",
                "Filewirl-update",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(to)
            .arg(url)
            .spawn()
            .map_err(|e| UpdateError::Staging(e.to_string()))?;
        let status = wait_unless_cancelled(&mut child, cancel)?;
        if status.success() {
            return Ok(());
        }
        // 33 and 36: the server would not continue, so start over.
        if matches!(status.code(), Some(33 | 36)) {
            let _ = fs::remove_file(to);
        }
        if attempt < DOWNLOAD_ATTEMPTS {
            for _ in 0..20 * attempt {
                if cancel.load(Ordering::Acquire) {
                    return Err(UpdateError::Cancelled);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    Err(UpdateError::Staging(
        "the download did not finish. Check your internet connection and try again.".into(),
    ))
}

const DOWNLOAD_ATTEMPTS: u32 = 4;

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
    downloading: &Mutex<Option<(PathBuf, u64)>>,
    cancel: &AtomicBool,
) -> Result<(PathBuf, Staged), UpdateError> {
    // Re-check the offer so a bad one cannot arrive through shared state.
    validate_download_url(&offer.url)?;
    let keys = signing_keys()?;
    let platform = platform_key();
    private_folder(folder).map_err(|e| UpdateError::Staging(e.to_string()))?;
    let scratch = tempfile::Builder::new()
        .prefix(".stage-")
        .tempdir_in(folder)
        .map_err(|e| UpdateError::Staging(e.to_string()))?;
    let name = offer.url.rsplit('/').next().unwrap_or("update");
    let archive = scratch.path().join(name);
    *downloading.lock().unwrap() = Some((archive.clone(), offer.bytes));
    run_curl_download(&offer.url, &archive, cancel)?;
    let received = fs::metadata(&archive).map_err(|e| UpdateError::Staging(e.to_string()))?;
    if offer.bytes != 0 && received.len() != offer.bytes {
        return Err(UpdateError::Staging(
            "the download is not the announced size.".into(),
        ));
    }
    verify_archive_any(&keys, &offer.signature, &archive, &offer.version, platform)?;
    #[cfg(target_os = "macos")]
    let payload = unpack_and_check(scratch.path(), &archive, &offer.version)?;
    #[cfg(not(target_os = "macos"))]
    let payload = {
        install::check_package(&archive, name, platform)
            .map_err(|why| UpdateError::Staging(why.to_owned()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&archive, fs::Permissions::from_mode(0o755))
                .map_err(|e| UpdateError::Staging(e.to_string()))?;
        }
        name.to_owned()
    };
    let staged = Staged {
        version: offer.version.clone(),
        platform: platform.to_owned(),
        payload,
        install_on_quit,
        signature: offer.signature.clone(),
        attempted: false,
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

/// Creates the folder that holds downloads and the install helper so that only
/// this account can read or change it. The helper script runs after Studio
/// quits, so nobody else may be able to replace it.
fn private_folder(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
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

/// Checks the staged update once more and starts the helper that installs it
/// after Studio exits.
fn start_install(state: &Updater, relaunch: bool) -> Result<(), String> {
    let mut guard = state.staged.lock().unwrap();
    let (dir, staged) = guard.as_mut().ok_or("No update is ready.")?;
    let kind = install::detect();
    let payload = dir.join(&staged.payload);
    // The macOS payload is an unpacked bundle, checked when it was staged.
    if kind != install::Kind::Bundle {
        let checked = signing_keys().and_then(|keys| {
            let signature = &staged.signature;
            verify_archive_any(&keys, signature, &payload, &staged.version, platform_key())
        });
        if let Err(why) = checked {
            let _ = fs::remove_dir_all(dir);
            *guard = None;
            return Err(text(why));
        }
    }
    // Recorded first, so a failed install is reported rather than retried at
    // every quit.
    let quietly = staged.install_on_quit;
    staged.install_on_quit = false;
    staged.attempted = true;
    write_staged(dir, staged).map_err(text)?;
    let helpers = dir.parent().unwrap_or(dir);
    let result = install::spawn(&kind, helpers, &payload, relaunch);
    if result.is_err() {
        staged.install_on_quit = quietly;
        staged.attempted = false;
        write_staged(dir, staged).map_err(text)?;
    }
    result
}

/// Called as Studio exits: installs if "Install when I quit" is on. A restart
/// has already started its helper.
pub fn apply_on_exit(app: &AppHandle) {
    let state = app.state::<Updater>();
    let wanted = state
        .staged
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(_, s)| s.install_on_quit);
    if wanted && !state.restarting() {
        let _ = start_install(&state, false);
    }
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
        let downloading = state.downloading.clone();
        state.cancel.store(false, Ordering::Release);
        let cancel = state.cancel.clone();
        let staged = tauri::async_runtime::spawn_blocking(move || {
            stage(&folder, &offer, install_on_quit, &downloading, &cancel)
        })
        .await
        .map_err(|_| "The update ended unexpectedly.".to_owned())?
        .map_err(text)?;
        let dir = staged.0.clone();
        // An earlier staged update is dropped only once the new one is ready.
        let old = state.staged.lock().unwrap().replace(staged);
        if let Some((old, _)) = old
            && old != dir
        {
            let _ = fs::remove_dir_all(old);
        }
        Ok(state.view().expect("just staged"))
    }
    .await;
    *state.downloading.lock().unwrap() = None;
    state.busy.store(false, Ordering::Release);
    #[cfg(feature = "update-testing")]
    update_testing::trace(&match &result {
        Ok(_) => "outcome download ok".to_owned(),
        Err(why) => format!("outcome download error: {why}"),
    });
    result
}

/// Stops a download that is in progress; the partial file is removed with it.
#[tauri::command]
pub fn cancel_download(state: State<'_, Updater>) {
    state.cancel.store(true, Ordering::Release);
}

/// How far the current download has got.
#[tauri::command]
pub fn update_progress(state: State<'_, Updater>) -> Option<Progress> {
    let guard = state.downloading.lock().unwrap();
    let (path, total) = guard.as_ref()?;
    Some(Progress {
        received: fs::metadata(path).map_or(0, |m| m.len()),
        total: *total,
    })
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
/// Refused while a task is running.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if !crate::workspace::hold_for_restart(&app) {
        return Err("Finish or cancel the current task first, then restart to update.".into());
    }
    let handle = app.clone();
    let started = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<Updater>();
        state.relaunch.store(true, Ordering::Release);
        start_install(&state, true).inspect_err(|_| {
            state.relaunch.store(false, Ordering::Release);
        })
    })
    .await
    .map_err(|_| "The update ended unexpectedly.".to_owned())
    .and_then(|result| result);
    match started {
        Ok(()) => app.exit(0),
        Err(_) => crate::workspace::release_restart(&app),
    }
    started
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

    /// Serves one canned reply per connection, then stops. Returns the URL and
    /// the Range header each request carried.
    fn serve(replies: Vec<Vec<u8>>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/update.bin", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            replies
                .into_iter()
                .map(|reply| {
                    let (mut socket, _) = listener.accept().unwrap();
                    let mut range = String::new();
                    for line in BufReader::new(&socket).lines() {
                        let line = line.unwrap();
                        if line.is_empty() {
                            break;
                        }
                        if line.to_ascii_lowercase().starts_with("range:") {
                            range = line[6..].trim().to_owned();
                        }
                    }
                    socket.write_all(&reply).unwrap();
                    range
                })
                .collect()
        });
        (url, server)
    }

    fn reply(status: &str, extra: &str, length: usize, body: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n{extra}\r\n"
        )
        .into_bytes();
        out.extend_from_slice(body);
        out
    }

    #[cfg(unix)]
    #[test]
    fn the_update_folder_is_private_to_this_account() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let folder = root.path().join("updates");
        private_folder(&folder).unwrap();
        // Also when an earlier version created it with the default mode.
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        private_folder(&folder).unwrap();
        let mode = fs::metadata(&folder).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[test]
    fn a_dropped_download_continues_where_it_stopped() {
        let whole: Vec<u8> = (0..100).collect();
        let (url, server) = serve(vec![
            reply("200 OK", "", 100, &whole[..40]),
            reply(
                "206 Partial Content",
                "Content-Range: bytes 40-99/100\r\n",
                60,
                &whole[40..],
            ),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("update.bin");
        download_over("=http", &url, &to, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(&to).unwrap(), whole);
        assert_eq!(server.join().unwrap(), ["", "bytes=40-"]);
    }

    #[test]
    fn a_server_that_will_not_continue_is_asked_for_the_whole_file_again() {
        let whole: Vec<u8> = (0..100).collect();
        let (url, server) = serve(vec![
            reply("200 OK", "", 100, &whole[..40]),
            reply("200 OK", "", 100, &whole),
            reply("200 OK", "", 100, &whole),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("update.bin");
        download_over("=http", &url, &to, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(&to).unwrap(), whole);
        assert_eq!(server.join().unwrap(), ["", "bytes=40-", ""]);
    }

    #[cfg(unix)]
    #[test]
    fn cancelling_stops_the_download_program() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let cancel = AtomicBool::new(true);
        let result = wait_unless_cancelled(&mut child, &cancel);
        assert!(matches!(result, Err(UpdateError::Cancelled)));
        assert!(child.try_wait().unwrap().is_some(), "the program is gone");
    }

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

    const NOTE: &str = "This file is empty on purpose.";

    #[test]
    fn rotation_accepts_both_keys_and_revocation_removes_one() {
        let (_d, path) = archive(PAYLOAD);
        // Only the current key: signatures from A verify, from B do not.
        let one = keyring(KEY_A, NOTE, "");
        assert_eq!(one.len(), 1);
        verify_archive_any(&one, SIG_NEW, &path, "0.2.0", "darwin-aarch64").unwrap();
        assert!(verify_archive_any(&one, SIG_B, &path, "0.2.0", "darwin-aarch64").is_err());
        // During a rotation both keys are trusted.
        let both = keyring(KEY_A, KEY_B, "# nothing revoked\n");
        assert_eq!(both.len(), 2);
        verify_archive_any(&both, SIG_NEW, &path, "0.2.0", "darwin-aarch64").unwrap();
        verify_archive_any(&both, SIG_B, &path, "0.2.0", "darwin-aarch64").unwrap();
        // Revoking A (by its key line) leaves only B: A's genuine signature is now refused.
        let line_a = key_material(KEY_A).unwrap();
        let after = keyring(KEY_A, KEY_B, &format!("# old key\n{line_a}\n"));
        assert_eq!(after.len(), 1);
        assert_eq!(
            verify_archive_any(&after, SIG_NEW, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::BadSignature)
        );
        verify_archive_any(&after, SIG_B, &path, "0.2.0", "darwin-aarch64").unwrap();
        // Revoking every key fails closed.
        let line_b = key_material(KEY_B).unwrap();
        assert!(keyring(KEY_A, KEY_B, &format!("{line_a}\n{line_b}")).is_empty());
        // A wrong version is still reported as such, not as a bad signature.
        assert_eq!(
            verify_archive_any(&both, SIG_OLD, &path, "0.2.0", "darwin-aarch64"),
            Err(UpdateError::WrongTarget)
        );
    }

    #[test]
    fn the_shipped_key_files_form_a_working_keyring() {
        // The successor slot and the revocation list shipped today add and remove nothing.
        assert_eq!(
            keyring(PUBLIC_KEY, NEXT_KEY, REVOKED_KEYS).len(),
            keyring(PUBLIC_KEY, "", "").len()
        );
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

    /// Run by hand against a published release before trusting its feed:
    ///
    ///   FILEWIRL_RELEASE_DIR=/folder/with/the/downloaded/assets FILEWIRL_RELEASE_VERSION=0.3.0 \
    ///     [FILEWIRL_RELEASE_OLDER=0.0.1-rc.0 for a release candidate] \
    ///     cargo test production_release -- --ignored
    ///
    /// The folder holds latest.json and the archives it names. With the shipped
    /// key, this app code must accept every platform entry of the feed, verify
    /// each archive, and refuse a tampered copy, a wrong version and a wrong
    /// platform. An older build must be offered the release; the same version
    /// must not.
    #[test]
    #[ignore = "needs the downloaded assets of a published release"]
    fn production_release_verifies_with_the_shipped_key() {
        let dir =
            PathBuf::from(std::env::var("FILEWIRL_RELEASE_DIR").expect("FILEWIRL_RELEASE_DIR"));
        let version = std::env::var("FILEWIRL_RELEASE_VERSION").expect("FILEWIRL_RELEASE_VERSION");
        let text = fs::read_to_string(dir.join("latest.json")).unwrap();
        let tag = format!("v{version}");
        let shipped = signing_key().expect("the shipped key must decode");
        let platforms: Vec<String> =
            serde_json::from_str::<serde_json::Value>(&text).unwrap()["platforms"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect();
        assert!(
            platforms.len() >= 4,
            "macOS x2, Windows and Linux: {platforms:?}"
        );
        // A release candidate is only offered to builds on the pre-release channel, so it needs an
        // older pre-release (FILEWIRL_RELEASE_OLDER=0.0.1-rc.0); a stable release uses the default.
        let older = std::env::var("FILEWIRL_RELEASE_OLDER").unwrap_or_else(|_| "0.0.1".to_owned());
        let older = older.as_str();
        for platform in &platforms {
            let offer = parse_feed(&text, older, platform, Some(&tag))
                .unwrap_or_else(|e| panic!("{platform}: {e}"));
            assert_eq!(offer.version, version);
            assert_eq!(
                parse_feed(&text, &version, platform, Some(&tag)),
                Err(UpdateError::NotNewer),
                "{platform}: the same version is not an update"
            );
            let name = offer.url.rsplit('/').next().unwrap();
            let file = dir.join(name);
            verify_archive(&shipped, &offer.signature, &file, &version, platform)
                .unwrap_or_else(|e| panic!("{platform}: {e}"));
            assert!(
                verify_archive(&shipped, &offer.signature, &file, "9.9.9", platform).is_err(),
                "{platform}: a signature for another version must fail"
            );
            let other = platforms
                .iter()
                .find(|p| p.split('-').next() != platform.split('-').next())
                .unwrap();
            assert!(
                verify_archive(&shipped, &offer.signature, &file, &version, other).is_err(),
                "{platform}: a signature for another platform must fail"
            );
            let mut bytes = fs::read(&file).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
            let (_d, copy) = archive(&bytes);
            assert!(
                verify_archive(&shipped, &offer.signature, &copy, &version, platform).is_err(),
                "{platform}: a changed archive must fail"
            );
            println!("{platform}: offered {} and verified {name}", offer.version);
        }
    }
}
