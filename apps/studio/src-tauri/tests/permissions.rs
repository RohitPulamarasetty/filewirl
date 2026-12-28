//! Every command the interface invokes must be registered, listed in the app
//! manifest and granted to the Studio window, or the real app refuses it with
//! "not allowed by ACL" while the browser test doubles still pass.
use std::{collections::BTreeSet, fs, path::Path};

fn sources(dir: &Path, out: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("svelte" | "ts")
        ) {
            out.push_str(&fs::read_to_string(&path).unwrap());
        }
    }
}

fn invoked() -> BTreeSet<String> {
    let mut text = String::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../src"),
        &mut text,
    );
    let mut names = BTreeSet::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("invoke") {
        rest = &rest[at + 6..];
        // invoke("name" or invoke<Type>("name"
        let after = rest.trim_start_matches(|c: char| c != '(' && c != '\n' && c != ';');
        if let Some(call) = after.strip_prefix('(') {
            let call = call.trim_start();
            if let Some(quoted) = call.strip_prefix('"')
                && let Some(end) = quoted.find('"')
            {
                let name = &quoted[..end];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                    names.insert(name.to_string());
                }
            }
        }
    }
    names
}

#[test]
fn every_invoked_command_is_registered_listed_and_granted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let names = invoked();
    assert!(names.len() > 40, "found only {names:?}");
    let build = fs::read_to_string(root.join("build.rs")).unwrap();
    let capability = fs::read_to_string(root.join("capabilities/studio.json")).unwrap();
    let wirl = fs::read_to_string(root.join("capabilities/wirl.json")).unwrap();
    let workspace = fs::read_to_string(root.join("src/workspace.rs")).unwrap();
    let handler = &workspace[workspace.find("generate_handler![").unwrap()..];
    let handler = &handler[..handler.find(']').unwrap()];
    let mut problems = Vec::new();
    for name in &names {
        if !build.contains(&format!("\"{name}\"")) {
            problems.push(format!("{name}: missing from build.rs"));
        }
        // The radial window has its own, smaller grant. Wirl's settings are in
        // Studio, and the wheel may not change them.
        let granted = if name.starts_with("wirl_settings_") {
            assert!(!wirl.contains(&name.replace('_', "-")), "{name}");
            &capability
        } else if name.starts_with("wirl_") {
            &wirl
        } else {
            &capability
        };
        if !granted.contains(&format!("\"allow-{}\"", name.replace('_', "-"))) {
            problems.push(format!("{name}: not granted to its window"));
        }
        if !handler
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| w == name)
        {
            problems.push(format!("{name}: not in generate_handler!"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
