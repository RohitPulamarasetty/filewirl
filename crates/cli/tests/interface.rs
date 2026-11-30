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
