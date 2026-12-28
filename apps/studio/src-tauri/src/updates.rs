//! Checking GitHub Releases for a newer Filewirl.
//!
//! The check runs once a day, after the welcome screen offered to turn it off,
//! or when the person asks for it. It sends one anonymous HTTPS request to the GitHub
//! Releases API for this repository: no identifiers, file names or usage
//! data. Downloading and installing are [`crate::updater`]'s job; a copy that
//! cannot replace itself only says that a newer release exists.
use crate::install::{self, Kind};
#[cfg(feature = "update-testing")]
use crate::update_testing;
use crate::updater::{
    Offer, Updater, parse_feed, platform_key, signing_key_present, validate_download_url,
};
use serde::Serialize;
use std::cmp::Ordering;
use tauri::State;

const REPOSITORY: &str = "RohitPulamarasetty/filewirl";
#[cfg(feature = "update-testing")]
const RELEASES_API: &str = update_testing::RELEASES_API;
#[cfg(feature = "update-testing")]
pub const PROTOCOLS: &str = "=http,https";
#[cfg(not(feature = "update-testing"))]
pub const PROTOCOLS: &str = "=https";
#[cfg(not(feature = "update-testing"))]
const RELEASES_API: &str =
    "https://api.github.com/repos/RohitPulamarasetty/filewirl/releases?per_page=20";

/// The release this build was made for. Release builds set FILEWIRL_RELEASE
/// (for example 0.1.0-preview.3); a source build reports the crate version.
pub fn current_version() -> &'static str {
    option_env!("FILEWIRL_RELEASE").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// A version such as 1.2.3 or 1.2.3-preview.4, compared like SemVer:
/// a release sorts after its own pre-releases.
#[derive(Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    pre: Option<Vec<String>>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let text = text.split('+').next()?;
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => {
                (core, Some(pre.split('.').map(str::to_owned).collect()))
            }
            Some(_) => return None,
            None => (text, None),
        };
        let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
        let version = [parts.next()??, parts.next()??, parts.next()??];
        if parts.next().is_some() {
            return None;
        }
        Some(Self { core: version, pre })
    }
}

impl Version {
    pub fn is_prerelease(&self) -> bool {
        self.pre.is_some()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => {
                    for (x, y) in a.iter().zip(b) {
                        let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                            (Ok(x), Ok(y)) => x.cmp(&y),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => x.cmp(y),
                        };
                        if order != Ordering::Equal {
                            return order;
                        }
                    }
                    a.len().cmp(&b.len())
                }
            })
    }
}
impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Release {
    tag: String,
    name: String,
    published: String,
    notes: String,
    prerelease: bool,
    installer: Option<Installer>,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Installer {
    name: String,
    bytes: u64,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct UpdateCheck {
    current: String,
    newer: bool,
    latest: Option<Release>,
    /// True when this build can download, verify and install the update itself.
    installable: bool,
    /// Why it cannot, in words for the person; empty when installable.
    blocker: String,
    /// The system's package manager owns this copy, so it only notifies.
    managed: bool,
}

/// The release a check settled on, and where its update feed lives.
#[derive(Debug, PartialEq)]
struct Picked {
    check: UpdateCheck,
    feed_url: Option<String>,
}

fn safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Picks the newest published release this build may move to.
///
/// A stable build only follows stable releases; a pre-release build follows
/// both, so developer previews keep updating until a stable release exists.
fn newest(json: &serde_json::Value, current: &str) -> Result<Picked, String> {
    let releases = json
        .as_array()
        .ok_or("GitHub sent an unexpected answer. Try again later.")?;
    let installer_suffix = if cfg!(target_os = "macos") {
        ".dmg"
    } else if cfg!(target_os = "windows") {
        "-setup.exe"
    } else {
        ".AppImage"
    };
    let mine = Version::parse(current);
    let follows_previews = mine.as_ref().is_none_or(Version::is_prerelease);
    let latest = releases
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str().filter(|t| safe_tag(t))?;
            let version = Version::parse(tag)?;
            (follows_previews || !version.is_prerelease()).then_some((version, r, tag))
        })
        .max_by(|a, b| a.0.cmp(&b.0));
    Ok(match latest {
        None => Picked {
            check: UpdateCheck {
                current: current.into(),
                newer: false,
                latest: None,
                installable: false,
                blocker: String::new(),
                managed: false,
            },
            feed_url: None,
        },
        Some((version, release, tag)) => {
            let installer = release["assets"].as_array().and_then(|assets| {
                assets.iter().find_map(|a| {
                    let name = a["name"].as_str()?;
                    name.ends_with(installer_suffix).then(|| Installer {
                        name: name.chars().take(120).collect(),
                        bytes: a["size"].as_u64().unwrap_or(0),
                    })
                })
            });
            let feed_url = release["assets"].as_array().and_then(|assets| {
                assets.iter().find_map(|a| {
                    (a["name"].as_str()? == "latest.json")
                        .then(|| a["browser_download_url"].as_str().map(str::to_owned))?
                })
            });
            Picked {
                check: UpdateCheck {
                    current: current.into(),
                    newer: mine.is_none_or(|mine| version > mine),
                    installable: false,
                    blocker: String::new(),
                    managed: false,
                    latest: Some(Release {
                        tag: tag.into(),
                        name: release["name"]
                            .as_str()
                            .unwrap_or(tag)
                            .chars()
                            .take(120)
                            .collect(),
                        published: release["published_at"]
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(10)
                            .collect(),
                        notes: release["body"]
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(4000)
                            .collect(),
                        prerelease: release["prerelease"].as_bool().unwrap_or(false),
                        installer,
                    }),
                },
                feed_url,
            }
        }
    })
}

/// One anonymous HTTPS GET with curl, which ships with every supported system.
///
/// curl's own size limit only covers answers that announce their length, so
/// the answer is also counted as it arrives.
fn fetch(url: &str, accept: &str, max_bytes: u32) -> Result<Vec<u8>, String> {
    let mut command = curl_command();
    command.args([
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--proto",
        PROTOCOLS,
        "--proto-redir",
        PROTOCOLS,
        "--max-time",
        "20",
        "--max-filesize",
        &max_bytes.to_string(),
        "--header",
        accept,
        "--user-agent",
        "Filewirl-update-check",
        url,
    ]);
    read_bounded(command, max_bytes)
}

/// Runs `command` and returns what it prints, stopping it past `max_bytes`.
fn read_bounded(mut command: std::process::Command, max_bytes: u32) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let unreachable =
        || "Couldn’t reach GitHub. Check your internet connection and try again.".to_owned();
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "Filewirl couldn’t start the update check on this computer.".to_owned())?;
    let mut body = Vec::new();
    let read = child.stdout.take().ok_or_else(unreachable).and_then(|out| {
        out.take(u64::from(max_bytes) + 1)
            .read_to_end(&mut body)
            .map_err(|_| unreachable())
    });
    let too_large = body.len() > max_bytes as usize;
    if too_large || read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| unreachable())?;
    read?;
    if too_large {
        return Err("GitHub sent an unexpected answer. Try again later.".into());
    }
    status.success().then_some(body).ok_or_else(unreachable)
}

/// Reads the release's update feed and fills in whether it can be installed.
/// Any problem leaves the release as a manual download instead of failing the check.
fn apply_feed(picked: &mut Picked, offer: &mut Option<Offer>, kind: &Kind) {
    let check = &mut picked.check;
    let Some(release) = check.latest.as_ref().filter(|_| check.newer) else {
        return;
    };
    let tag = release.tag.clone();
    check.managed = *kind == Kind::PackageManaged;
    if !kind.replaces_itself() {
        check.blocker = kind.blocker().into();
        return;
    }
    check.blocker = match (&picked.feed_url, signing_key_present()) {
        (_, false) => "This build can’t verify updates yet.".into(),
        (None, _) => "This release doesn’t include an update package.".into(),
        (Some(url), true) => {
            let found = validate_download_url(url)
                .map_err(|e| e.to_string())
                .and_then(|_| fetch(url, "Accept: application/octet-stream", 1_000_000))
                .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "Bad feed.".into()))
                .and_then(|text| {
                    parse_feed(&text, &check.current, platform_key(), Some(&tag))
                        .map_err(|e| e.to_string())
                });
            match found {
                Ok(found) => {
                    *offer = Some(found);
                    String::new()
                }
                Err(why) => why,
            }
        }
    };
    check.installable = offer.is_some();
}

/// The system's curl by its fixed location where there is one, so a copy
/// earlier on the search path is not run. Linux falls back to the search path
/// only on systems that keep curl elsewhere.
#[cfg(not(target_os = "windows"))]
fn linux_or_mac_curl() -> &'static str {
    ["/usr/bin/curl", "/bin/curl"]
        .into_iter()
        .find(|p| std::path::Path::new(p).is_file())
        .unwrap_or(if cfg!(target_os = "macos") {
            "/usr/bin/curl"
        } else {
            "curl"
        })
}

/// The system's curl, started so it behaves the same from inside an AppImage.
pub fn curl_command() -> std::process::Command {
    #[cfg(not(target_os = "windows"))]
    let program = linux_or_mac_curl();
    // Windows ships curl in System32; naming it keeps a stray copy elsewhere
    // on the search path from being run.
    #[cfg(target_os = "windows")]
    let program = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("System32\\curl.exe");
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up for a check.
        command.creation_flags(0x0800_0000);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    install::leave_appimage(&mut command);
    command
}

#[tauri::command]
pub fn app_version() -> &'static str {
    current_version()
}

#[tauri::command]
pub async fn check_for_updates(state: State<'_, Updater>) -> Result<UpdateCheck, String> {
    let result = tauri::async_runtime::spawn_blocking(|| {
        let body = fetch(
            RELEASES_API,
            "Accept: application/vnd.github+json",
            5_000_000,
        )?;
        let json: serde_json::Value = serde_json::from_slice(&body)
            .map_err(|_| "GitHub sent an unexpected answer. Try again later.".to_owned())?;
        let mut picked = newest(&json, current_version())?;
        let mut offer = None;
        apply_feed(&mut picked, &mut offer, &install::detect());
        Ok::<_, String>((picked.check, offer))
    })
    .await
    .map_err(|_| "The update check ended unexpectedly.".to_owned())
    .and_then(|result| result);
    // A check that leads to a download is reported when the download ends.
    #[cfg(feature = "update-testing")]
    match &result {
        Err(why) => update_testing::trace(&format!("outcome check error: {why}")),
        Ok((check, _)) if !check.installable => update_testing::trace(&format!(
            "outcome check newer={} managed={} blocker={}",
            check.newer, check.managed, check.blocker
        )),
        Ok(_) => update_testing::trace("check installable"),
    }
    let (check, offer) = result?;
    state.remember_offer(offer);
    Ok(check)
}

/// Opens one of Filewirl's own pages. The page names are fixed, so the
/// interface can never ask Studio to open an arbitrary address.
#[tauri::command]
pub async fn open_filewirl_page(page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "website" => "https://filewirl.app/".to_owned(),
        "source" => format!("https://github.com/{REPOSITORY}"),
        "issues" => format!("https://github.com/{REPOSITORY}/issues"),
        "releases" => format!("https://github.com/{REPOSITORY}/releases"),
        tag if tag.strip_prefix("release:").is_some_and(safe_tag) => {
            format!("https://github.com/{REPOSITORY}/releases/tag/{}", &tag[8..])
        }
        _ => return Err("That page isn’t available.".into()),
    };
    #[cfg(target_os = "macos")]
    let program = "/usr/bin/open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    let shown = url.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(program).arg(url).status()
    })
    .await
    .map_err(|_| "The browser task ended unexpectedly.".to_owned())?
    .map_err(|e| e.to_string())?;
    if status.success() || cfg!(target_os = "windows") {
        Ok(())
    } else {
        Err(format!("Your browser could not open. Visit {shown}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[cfg(unix)]
    #[test]
    fn an_answer_of_unknown_length_is_stopped_at_the_limit() {
        let run = |script: &str, limit| {
            let mut command = std::process::Command::new("/bin/sh");
            command.args(["-c", script]);
            read_bounded(command, limit)
        };
        assert_eq!(run("printf 12345", 5).unwrap(), b"12345");
        assert!(run("printf 123456", 5).is_err());
        // Never ends by itself.
        assert!(run("while :; do echo 1234567890; done", 100_000).is_err());
        assert!(run("printf 1; exit 22", 5).is_err());
    }

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versions_order_like_semver() {
        assert!(v("v0.1.0-preview.10") > v("0.1.0-preview.2"));
        assert!(v("0.1.0") > v("0.1.0-preview.9"));
        assert!(v("0.2.0-preview.1") > v("0.1.0"));
        assert!(v("1.0.0-beta") > v("1.0.0-alpha.5"));
        assert_eq!(v("1.2.3+build"), v("1.2.3"));
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3-").is_none());
        assert!(Version::parse("latest").is_none());
    }

    #[test]
    fn newest_release_skips_drafts_and_unsafe_tags() {
        let answer = json!([
            {"tag_name": "v0.1.0-preview.2", "draft": false, "prerelease": true, "name": "Preview 2",
             "published_at": "2026-12-03T19:18:43Z", "body": "Notes",
             "assets": [{"name": "Filewirl-0.1.0-preview.2.dmg", "size": 1234}]},
            {"tag_name": "v0.1.0-preview.9", "draft": true},
            {"tag_name": "v9.9.9/../../x", "draft": false},
            {"tag_name": "v0.1.0-preview.1", "draft": false},
        ]);
        let picked = newest(&answer, "0.1.0-preview.1").unwrap();
        assert_eq!(picked.feed_url, None);
        let found = picked.check;
        assert!(found.newer);
        let latest = found.latest.unwrap();
        assert_eq!(latest.tag, "v0.1.0-preview.2");
        assert_eq!(latest.published, "2026-12-03");
        if cfg!(target_os = "macos") {
            assert_eq!(
                latest.installer,
                Some(Installer {
                    name: "Filewirl-0.1.0-preview.2.dmg".into(),
                    bytes: 1234
                })
            );
        }
        assert!(!newest(&answer, "0.1.0-preview.2").unwrap().check.newer);
        // A stable build does not follow pre-releases.
        assert!(newest(&answer, "0.1.0").unwrap().check.latest.is_none());
        assert!(!newest(&json!([]), "0.1.0").unwrap().check.newer);
        assert!(newest(&json!({"message": "rate limited"}), "0.1.0").is_err());
    }

    #[test]
    fn the_release_feed_asset_is_found() {
        let answer = json!([{"tag_name": "v0.2.0", "draft": false, "assets": [
            {"name": "latest.json", "browser_download_url": "https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.2.0/latest.json"}]}]);
        let picked = newest(&answer, "0.1.0").unwrap();
        assert!(picked.check.newer && !picked.check.installable);
        assert!(picked.feed_url.unwrap().ends_with("/v0.2.0/latest.json"));
    }

    #[test]
    fn copies_that_cannot_replace_themselves_only_notify() {
        let answer = json!([{"tag_name": "v0.2.0", "draft": false, "assets": [
            {"name": "latest.json", "browser_download_url": "https://github.com/RohitPulamarasetty/filewirl/releases/download/v0.2.0/latest.json"}]}]);
        for (kind, managed) in [(Kind::PackageManaged, true), (Kind::Manual, false)] {
            let mut picked = newest(&answer, "0.1.0").unwrap();
            let mut offer = None;
            // Returns before the feed is requested.
            apply_feed(&mut picked, &mut offer, &kind);
            assert!(offer.is_none() && !picked.check.installable);
            assert!(picked.check.newer);
            assert_eq!(picked.check.managed, managed);
            assert_eq!(picked.check.blocker, kind.blocker());
        }
    }

    #[test]
    fn only_filewirl_pages_open() {
        assert!(safe_tag("v0.1.0-preview.2"));
        assert!(!safe_tag("v1/../../evil"));
        assert!(!safe_tag("x?y=1"));
        assert!(!safe_tag(""));
    }
}
