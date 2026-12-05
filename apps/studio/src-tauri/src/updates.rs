//! Checking GitHub Releases for a newer Filewirl.
//!
//! The check runs only when the person asks for it, or after they turn on
//! automatic checks. It sends one anonymous HTTPS request to the GitHub
//! Releases API for this repository: no identifiers, file names or usage
//! data. Filewirl never downloads or installs anything by itself; a newer
//! release opens in the browser, where the person downloads the installer
//! and can compare it with the published SHA-256.
use serde::Serialize;
use std::cmp::Ordering;

const REPOSITORY: &str = "RohitPulamarasetty/filewirl";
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
struct Version {
    core: [u64; 3],
    pre: Option<Vec<String>>,
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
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
}

fn safe_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 64
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Picks the newest published release from the GitHub API response.
fn newest(json: &serde_json::Value, current: &str) -> Result<UpdateCheck, String> {
    let releases = json
        .as_array()
        .ok_or("GitHub sent an unexpected answer. Try again later.")?;
    let installer_suffix = if cfg!(target_os = "macos") {
        ".dmg"
    } else if cfg!(target_os = "windows") {
        ".msi"
    } else {
        ".AppImage"
    };
    let latest = releases
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str().filter(|t| safe_tag(t))?;
            Some((Version::parse(tag)?, r, tag))
        })
        .max_by(|a, b| a.0.cmp(&b.0));
    let mine = Version::parse(current);
    Ok(match latest {
        None => UpdateCheck {
            current: current.into(),
            newer: false,
            latest: None,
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
            UpdateCheck {
                current: current.into(),
                newer: mine.is_none_or(|mine| version > mine),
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
            }
        }
    })
}

fn curl() -> &'static str {
    if cfg!(target_os = "macos") {
        "/usr/bin/curl"
    } else if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    }
}

#[tauri::command]
pub fn app_version() -> &'static str {
    current_version()
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheck, String> {
    let output = tauri::async_runtime::spawn_blocking(|| {
        std::process::Command::new(curl())
            .args([
                "--silent",
                "--show-error",
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--max-time",
                "20",
                "--max-filesize",
                "5000000",
                "--header",
                "Accept: application/vnd.github+json",
                "--user-agent",
                "Filewirl-update-check",
                RELEASES_API,
            ])
            .output()
    })
    .await
    .map_err(|_| "The update check ended unexpectedly.".to_owned())?
    .map_err(|_| "Filewirl couldn’t start the update check on this computer.".to_owned())?;
    if !output.status.success() {
        return Err("Couldn’t reach GitHub. Check your internet connection and try again.".into());
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "GitHub sent an unexpected answer. Try again later.")?;
    newest(&json, current_version())
}

/// Opens one of Filewirl's own pages. The page names are fixed, so the
/// interface can never ask Studio to open an arbitrary address.
#[tauri::command]
pub async fn open_filewirl_page(page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "website" => "https://filewirl.vercel.app/".to_owned(),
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
        let found = newest(&answer, "0.1.0-preview.1").unwrap();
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
        assert!(!newest(&answer, "0.1.0-preview.2").unwrap().newer);
        assert!(!newest(&answer, "0.1.0").unwrap().newer);
        assert!(!newest(&json!([]), "0.1.0").unwrap().newer);
        assert!(newest(&json!({"message": "rate limited"}), "0.1.0").is_err());
    }

    #[test]
    fn only_filewirl_pages_open() {
        assert!(safe_tag("v0.1.0-preview.2"));
        assert!(!safe_tag("v1/../../evil"));
        assert!(!safe_tag("x?y=1"));
        assert!(!safe_tag(""));
    }
}
