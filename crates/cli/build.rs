use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn main() {
    println!("cargo:rerun-if-env-changed=FILEWIRL_PDF_PACK");
    let Some(path) = std::env::var_os("FILEWIRL_PDF_PACK") else {
        return;
    };
    assert_eq!(
        std::env::var("CARGO_CFG_TARGET_OS").unwrap(),
        "macos",
        "This PDF pack requires a macOS build."
    );
    let pack = PathBuf::from(path)
        .canonicalize()
        .expect("Choose an existing PDF pack.");
    let file = pack.join("pack.json");
    println!("cargo:rerun-if-changed={}", file.display());
    let raw = fs::read(&file).expect("The PDF pack manifest is missing.");
    assert!(
        raw.len() <= 65_536,
        "The PDF pack manifest exceeds its limit."
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&raw).expect("Invalid PDF pack manifest.");
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/engines/qpdf-sources.json")).unwrap();
    assert_eq!(
        manifest["sources"], expected,
        "The PDF pack source inventory does not match."
    );
    assert_eq!(manifest["schema"], 1);
    assert_eq!(manifest["engine"], "qpdf");
    assert_eq!(manifest["version"], "12.4.2");
    assert_eq!(manifest["platform"], "macos");
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    assert_eq!(
        manifest["architecture"],
        if arch == "aarch64" { "arm64" } else { "x86_64" }
    );
    let files = manifest["files"]
        .as_object()
        .expect("The PDF pack has no file inventory.");
    assert!(files.len() <= 16);
    for required in [
        "bin/qpdf",
        "lib/libqpdf.30.dylib",
        "notices/qpdf-LICENSE.txt",
        "notices/qpdf-NOTICE.md",
        "notices/openssl-LICENSE.txt",
        "notices/openssl-AUTHORS.md",
        "notices/jpeg-LICENSE.md",
        "notices/jpeg-README.ijg",
    ] {
        assert!(
            files.contains_key(required),
            "A PDF engine file is missing."
        );
    }
    for (relative, digest) in files {
        let valid = relative == "bin/qpdf"
            || relative == "lib/libqpdf.30.dylib"
            || relative.strip_prefix("notices/").is_some_and(|name| {
                !name.is_empty() && !name.contains(['/', '\\']) && name != "." && name != ".."
            });
        assert!(valid, "Unexpected file in PDF pack inventory.");
        let path = pack.join(relative);
        assert!(
            path.symlink_metadata().unwrap().is_file(),
            "PDF pack files must be regular files."
        );
        assert!(
            path.metadata().unwrap().len() <= 16 * 1024 * 1024,
            "PDF pack file exceeds its limit."
        );
        assert_eq!(
            digest.as_str().unwrap(),
            hash(&fs::read(&path).unwrap()),
            "PDF pack checksum mismatch."
        );
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rustc-env=FILEWIRL_PDF_MANIFEST_SHA={}", hash(&raw));
}
