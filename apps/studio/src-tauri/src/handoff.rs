//! How files reach Filewirl from outside: command-line arguments (shell
//! menus, file managers, a second instance) and the macOS Wirl hand-off note.
//!
//! `--wirl <files>` shows the radial menu, `--open [<tool>] <files>` opens
//! Studio, and bare paths do the same as `--open`. `--` ends the options.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Studio,
    Wirl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub mode: Mode,
    /// A registry tool id to open with the files.
    pub tool: Option<String>,
    /// Absolute, in the order given.
    pub files: Vec<PathBuf>,
}

fn is_tool(name: &str) -> bool {
    filewirl_core::tool_capabilities()
        .iter()
        .any(|tool| tool.id == name)
}

/// `args` excludes the program name. Relative paths belong to `cwd`, which for
/// a forwarded launch is the second instance's folder. `None` means the
/// arguments asked for nothing in particular.
pub fn parse(args: &[String], cwd: &Path) -> Option<Launch> {
    let flag = args
        .iter()
        .position(|a| a == "--wirl" || a == "--open" || a == "--");
    let (mode, mut rest) = match flag {
        Some(at) if args[at] == "--wirl" => (Mode::Wirl, &args[at + 1..]),
        Some(at) if args[at] == "--open" => (Mode::Studio, &args[at + 1..]),
        Some(at) => (Mode::Studio, &args[at..]),
        // Other options belong to other features; they are not file names.
        None if args.iter().any(|a| a.starts_with('-')) => return None,
        None => (Mode::Studio, args),
    };
    let mut tool = None;
    // A file that happens to share a tool's name is written `./name`.
    if flag.is_some_and(|at| args[at] == "--open")
        && let Some(first) = rest.first()
        && is_tool(first)
    {
        tool = Some(first.clone());
        rest = &rest[1..];
    }
    let mut literal = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for arg in rest {
        if !literal && arg == "--" {
            literal = true;
            continue;
        }
        if arg.is_empty() || (!literal && arg.starts_with("--")) {
            continue;
        }
        let path = cwd.join(arg);
        if seen.insert(path.clone()) {
            files.push(path);
        }
    }
    (mode == Mode::Wirl || tool.is_some() || !files.is_empty()).then_some(Launch {
        mode,
        tool,
        files,
    })
}

/// Explorer starts one process per selected file, so launches that arrive
/// together and ask for the same thing become one, keeping their order.
pub fn merge(launches: Vec<Launch>) -> Vec<Launch> {
    let mut merged: Vec<Launch> = Vec::new();
    for launch in launches {
        match merged
            .iter_mut()
            .find(|m| m.mode == launch.mode && m.tool == launch.tool)
        {
            Some(into) => {
                for file in launch.files {
                    if !into.files.contains(&file) {
                        into.files.push(file);
                    }
                }
            }
            None => merged.push(launch),
        }
    }
    merged
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// The macOS Wirl host opens files with an open-documents event, which cannot
/// name a tool. It writes this note into Studio's data folder just before.
pub const NOTE: &str = "handoff.json";
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const NOTE_LIFETIME: std::time::Duration = std::time::Duration::from_secs(30);

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
/// Reads and removes the note. Stale, unreadable or unknown requests are
/// ignored; it never names files.
pub fn take_note(folder: &Path, now: std::time::SystemTime) -> Option<String> {
    let path = folder.join(NOTE);
    let found = path.symlink_metadata().ok()?;
    let usable = found.is_file() && found.len() < 4096;
    let modified = found.modified().ok();
    let text = usable.then(|| std::fs::read(&path).ok()).flatten();
    let _ = std::fs::remove_file(&path);
    if now.duration_since(modified?).unwrap_or_default() > NOTE_LIFETIME {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&text?).ok()?;
    let tool = value.get("tool")?.as_str()?;
    is_tool(tool).then(|| tool.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Option<Launch> {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        parse(&args, Path::new("/home/me"))
    }
    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(|p| Path::new("/home/me").join(p)).collect()
    }

    #[test]
    fn wirl_keeps_spaces_unicode_and_order() {
        let launch = run(&[
            "--wirl",
            "/a b/Ünïcode – 写真.png",
            "two words.pdf",
            "/z.txt",
        ])
        .unwrap();
        assert_eq!(launch.mode, Mode::Wirl);
        assert_eq!(
            launch.files,
            paths(&["/a b/Ünïcode – 写真.png", "two words.pdf", "/z.txt"])
        );
    }

    #[test]
    fn open_takes_an_optional_tool() {
        let launch = run(&["--open", "resize", "/p.png"]).unwrap();
        assert_eq!(launch.tool.as_deref(), Some("resize"));
        assert_eq!(launch.files, paths(&["/p.png"]));
        let launch = run(&["--open", "/p.png"]).unwrap();
        assert_eq!((launch.mode, launch.tool), (Mode::Studio, None));
        let launch = run(&["--open", "./resize"]).unwrap();
        assert_eq!(launch.tool, None);
        assert_eq!(launch.files.len(), 1);
    }

    #[test]
    fn terminator_makes_everything_after_a_file() {
        let launch = run(&["--wirl", "--", "--odd-name", "--"]).unwrap();
        assert_eq!(launch.files, paths(&["--odd-name", "--"]));
        assert_eq!(run(&["--", "x"]).unwrap().mode, Mode::Studio);
    }

    #[test]
    fn many_files_and_duplicates() {
        let mut args = vec!["--wirl".to_owned()];
        args.extend((0..5000).map(|i| format!("/in/{i}.png")));
        args.push("/in/0.png".into());
        let launch = parse(&args, Path::new("/")).unwrap();
        assert_eq!(launch.files.len(), 5000);
        assert_eq!(launch.files[4999], PathBuf::from("/in/4999.png"));
    }

    #[test]
    fn plain_launches_and_other_options_ask_for_nothing() {
        assert_eq!(run(&[]), None);
        assert_eq!(run(&["--smoke", "a", "b"]), None);
        assert_eq!(run(&["-psn_0_12345"]), None);
        assert_eq!(run(&["/opened/with.png"]).unwrap().mode, Mode::Studio);
        // An empty selection from a menu still counts as asking for Wirl.
        assert!(run(&["--wirl"]).unwrap().files.is_empty());
    }

    #[test]
    fn simultaneous_launches_merge_in_arrival_order() {
        let one = |file: &str| run(&["--wirl", file]).unwrap();
        let studio = run(&["--open", "/s"]).unwrap();
        let merged = merge(vec![one("/b"), one("/a"), studio.clone(), one("/b")]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].files, paths(&["/b", "/a"]));
        assert_eq!(merged[1], studio);
    }

    #[test]
    fn the_note_is_validated_expires_and_is_consumed() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(NOTE);
        let now = std::time::SystemTime::now();
        for (text, later, expected) in [
            (r#"{"tool":"resize"}"#, 0, Some("resize")),
            (r#"{"tool":null}"#, 0, None),
            (r#"{"tool":"resize"}"#, 60, None),
            (r#"{"tool":"../../x"}"#, 0, None),
            ("not json", 0, None),
        ] {
            std::fs::write(&path, text).unwrap();
            let at = now + std::time::Duration::from_secs(later);
            assert_eq!(take_note(folder.path(), at).as_deref(), expected, "{text}");
            assert!(!path.exists());
        }
        assert_eq!(take_note(folder.path(), now), None);
    }
}
