use std::{
    io::Write,
    process::{Command, Stdio},
};
fn worker(input: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}
#[test]
fn capabilities_are_machine_readable_and_truthful() {
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("capabilities")
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["capabilities"].as_array().unwrap().len(), 3);
    let webp = v["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["output_format"] == "webp")
        .unwrap();
    assert_eq!(webp["supports_quality"], false);
    assert_eq!(webp["animation"], false);
}
#[test]
fn worker_rejects_unknown_commands_before_accessing_files() {
    let out = worker(
        br#"{"protocol":1,"input":"missing.png","to":"webp","options":{},"shell":"echo no"}"#,
    );
    assert!(!out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"], "invalid_request");
}
#[test]
fn worker_rejects_unknown_option_fields() {
    let out =
        worker(br#"{"protocol":1,"input":"missing.png","to":"webp","options":{"execute":"no"}}"#);
    assert!(!out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"], "invalid_request");
}
#[test]
fn worker_checks_protocol_version() {
    let out = worker(br#"{"protocol":9,"input":"missing.png","to":"webp","options":{}}"#);
    assert!(!out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"], "protocol_version");
}
#[test]
fn oversized_worker_input_has_a_bounded_response() {
    let out = worker(&vec![b'x'; 70_000]);
    assert!(!out.status.success());
    assert!(out.stdout.len() < 1000);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["error"], "invalid_request");
}
#[test]
fn missing_batch_input_is_reported_with_nonzero_status() {
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["convert", "missing.png", "--to", "webp", "--json"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["results"][0]["ok"], false);
}

#[test]
fn checksum_worker_hashes_binary_input_without_writing_and_bounds_progress() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("download.bin");
    let bytes = vec![0xab; 2_000_000];
    std::fs::write(&path, &bytes).unwrap();
    let out = worker(
        &serde_json::to_vec(&serde_json::json!({"protocol":1,"operation":"checksum","input":path}))
            .unwrap(),
    );
    assert!(out.status.success());
    let frames: Vec<serde_json::Value> = out
        .stdout
        .split(|b| *b == b'\n')
        .filter(|s| !s.is_empty())
        .map(|s| serde_json::from_slice(s).unwrap())
        .collect();
    assert!(frames.len() <= 30);
    assert_eq!(frames.last().unwrap()["result"]["bytes"], bytes.len());
    let expected = filewirl_core::checksum(&path, &filewirl_core::Cancellation::default()).unwrap();
    assert_eq!(frames.last().unwrap()["result"]["sha256"], expected);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn checksum_worker_rejects_unknown_operations_and_fields() {
    for request in [
        br#"{"protocol":1,"operation":"execute","input":"missing"}"#.as_slice(),
        br#"{"protocol":1,"operation":"checksum","input":"missing","shell":"no"}"#.as_slice(),
    ] {
        let out = worker(request);
        assert!(!out.status.success());
        let frame: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(frame["error"], "invalid_request");
    }
}
