//! Folders the person chose or dropped, opened as the files inside them.
//! Hidden files and links are left out, so nothing outside the folder is
//! reached and nothing the person can't see is processed.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::display_name;

/// The most files one selection holds.
pub(super) const MAX_FILES: usize = filewirl_core::wirl::MAX_FILES;
/// Folders nested deeper than this are not opened.
const MAX_DEPTH: usize = 32;

/// What a folder held, for the page to show.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub(super) struct FolderFound {
    pub(super) name: String,
    pub(super) files: usize,
    pub(super) bytes: u64,
}

#[derive(Default)]
pub(super) struct Opened {
    pub(super) files: Vec<PathBuf>,
    /// The chosen folder each file came from, so results can keep its layout.
    pub(super) roots: HashMap<PathBuf, PathBuf>,
    pub(super) folders: Vec<FolderFound>,
    /// Folders, or parts of them, that could not be opened, and why.
    pub(super) problems: Vec<String>,
}

enum Stop {
    TooMany,
    Cancelled,
}

struct Walk<'a> {
    found: Vec<PathBuf>,
    bytes: u64,
    /// Folders that could not be read, or lie too deep.
    unreadable: Vec<PathBuf>,
    /// Called with the files found so far; false stops the search.
    going: &'a mut dyn FnMut(usize) -> bool,
}

impl Walk<'_> {
    fn folder(&mut self, folder: &Path, depth: usize) -> Result<(), Stop> {
        if !(self.going)(self.found.len()) {
            return Err(Stop::Cancelled);
        }
        let Ok(entries) = std::fs::read_dir(folder) else {
            self.unreadable.push(folder.to_path_buf());
            return Ok(());
        };
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth == MAX_DEPTH {
                    self.unreadable.push(entry.path());
                } else {
                    self.folder(&entry.path(), depth + 1)?;
                }
            } else if kind.is_file() {
                if self.found.len() == MAX_FILES {
                    return Err(Stop::TooMany);
                }
                self.bytes += entry.metadata().map_or(0, |m| m.len());
                self.found.push(entry.path());
            }
        }
        Ok(())
    }
}

/// Replaces each folder among `paths` with the files inside it, in order. Other
/// paths are kept as they are. `None` when `going` asks to stop.
pub(super) fn open(paths: Vec<PathBuf>, mut going: impl FnMut(usize) -> bool) -> Option<Opened> {
    let mut opened = Opened::default();
    for path in paths {
        if !path.is_dir() {
            opened.files.push(path);
            continue;
        }
        let name = display_name(&path);
        let Ok(root) = path.canonicalize() else {
            opened.problems.push(format!("{name} can’t be opened."));
            continue;
        };
        let before = opened.files.len();
        let mut count = |found: usize| going(before + found);
        let mut walk = Walk {
            found: Vec::new(),
            bytes: 0,
            unreadable: Vec::new(),
            going: &mut count,
        };
        match walk.folder(&root, 0) {
            Err(Stop::Cancelled) => return None,
            Err(Stop::TooMany) => {
                opened.problems.push(format!(
                    "{name} holds more than {MAX_FILES} files. Choose a smaller folder."
                ));
                continue;
            }
            Ok(()) => {}
        }
        match walk.unreadable.as_slice() {
            [] if walk.found.is_empty() => opened
                .problems
                .push(format!("{name} has no files to open.")),
            [] => {}
            [only] if *only == root => opened.problems.push(format!(
                "{name} couldn’t be opened. Check that you have permission to read it."
            )),
            [only] => opened.problems.push(format!(
                "The folder “{}” inside {name} couldn’t be opened.",
                display_name(only)
            )),
            [first, rest @ ..] => opened.problems.push(format!(
                "The folder “{}” and {} more inside {name} couldn’t be opened.",
                display_name(first),
                rest.len()
            )),
        }
        if walk.found.is_empty() {
            continue;
        }
        opened.folders.push(FolderFound {
            name,
            files: walk.found.len(),
            bytes: walk.bytes,
        });
        for file in walk.found {
            opened.roots.insert(file.clone(), root.clone());
            opened.files.push(file);
        }
    }
    Some(opened)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_open_as_their_visible_files() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap().join("Trip");
        std::fs::create_dir_all(top.join("day 1/.cache")).unwrap();
        std::fs::create_dir(top.join("empty")).unwrap();
        for name in [
            "b.txt",
            "a.txt",
            ".hidden",
            "day 1/c.txt",
            "day 1/.cache/d.txt",
        ] {
            std::fs::write(top.join(name), "12345").unwrap();
        }
        let secret = dir.path().join("secret.txt");
        std::fs::write(&secret, "no").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, top.join("link.txt")).unwrap();
            std::os::unix::fs::symlink(&top, top.join("loop")).unwrap();
        }
        let opened = open(vec![secret.clone(), top.clone()], |_| true).unwrap();
        assert_eq!(
            opened.files,
            [
                secret.clone(),
                top.join("a.txt"),
                top.join("b.txt"),
                top.join("day 1/c.txt")
            ]
        );
        assert_eq!(
            opened.folders,
            [FolderFound {
                name: "Trip".into(),
                files: 3,
                bytes: 15
            }]
        );
        assert_eq!(opened.roots.get(&top.join("day 1/c.txt")), Some(&top));
        assert!(!opened.roots.contains_key(&secret) && opened.problems.is_empty());
        // Nothing is half opened: stopping gives nothing back.
        assert!(open(vec![top.clone()], |_| false).is_none());
        let empty = open(vec![top.join("empty")], |_| true).unwrap();
        assert!(empty.files.is_empty());
        assert_eq!(empty.problems, ["empty has no files to open."]);
    }

    #[cfg(unix)]
    #[test]
    fn a_locked_folder_is_named() {
        use std::os::unix::fs::PermissionsExt;
        let lock = |path: &std::path::Path, mode| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap().join("Trip");
        let private = top.join("Private");
        std::fs::create_dir_all(&private).unwrap();
        std::fs::write(top.join("a.txt"), "a").unwrap();
        lock(&private, 0o000);
        if std::fs::read_dir(&private).is_ok() {
            return; // root reads everything
        }
        let inside = open(vec![top.clone()], |_| true).unwrap();
        let itself = open(vec![private.clone()], |_| true).unwrap();
        lock(&private, 0o700);
        assert_eq!(inside.files, [top.join("a.txt")]);
        assert_eq!(
            inside.problems,
            ["The folder “Private” inside Trip couldn’t be opened."]
        );
        assert_eq!(
            itself.problems,
            ["Private couldn’t be opened. Check that you have permission to read it."]
        );
    }

    #[test]
    fn a_folder_past_the_limit_is_refused_whole() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..=MAX_FILES {
            std::fs::write(dir.path().join(format!("{i}.txt")), "").unwrap();
        }
        let opened = open(vec![dir.path().to_path_buf()], |_| true).unwrap();
        assert!(opened.files.is_empty() && opened.problems[0].contains("more than 10000 files"));
        std::fs::remove_file(dir.path().join("0.txt")).unwrap();
        let opened = open(vec![dir.path().to_path_buf()], |_| true).unwrap();
        assert_eq!(opened.files.len(), MAX_FILES);
    }
}
