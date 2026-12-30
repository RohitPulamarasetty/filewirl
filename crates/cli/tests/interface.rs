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
    // HEIC output depends on the system encoder: macOS always has one, Linux
    // when libheif is installed. Nothing else may vary between machines.
    let routes = v["capabilities"].as_array().unwrap();
    let heic = routes.iter().any(|route| route["output_format"] == "heif");
    assert!(heic || !cfg!(target_os = "macos"));
    assert_eq!(routes.len(), 9 + usize::from(heic));
    let webp = v["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["output_format"] == "webp")
        .unwrap();
    assert!(
        v["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|route| route["supports_crop"] == true)
    );
    assert_eq!(webp["supports_resize_percent"], true);
    assert_eq!(webp["supports_exact_resize"], true);
    assert_eq!(webp["supports_quality"], true);
    let avif = v["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["output_format"] == "avif")
        .unwrap();
    assert_eq!(avif["supports_quality"], true);
    assert_eq!(avif["supports_metadata_retention"], false);
    assert_eq!(avif["supports_icc"], false);
    assert_eq!(avif["supports_target_bytes"], true);
    let jxl = v["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["output_format"] == "jxl")
        .unwrap();
    assert_eq!(jxl["supports_quality"], false);
    assert_eq!(jxl["supports_metadata_retention"], false);
    assert_eq!(jxl["supports_icc"], false);
    assert_eq!(webp["supports_target_bytes"], true);
    assert_eq!(webp["target_requires_lossy"], true);
    assert_eq!(
        webp["webp_compression"],
        serde_json::json!(["lossless", "lossy"])
    );
    assert_eq!(webp["animation"], false);
    assert!(
        webp["input_formats"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("svg"))
    );
    assert_eq!(v["svg_input"]["input_only"], true);
    assert_eq!(v["svg_input"]["external_resources"], false);
    assert!(
        !v["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["output_format"] == "svg")
    );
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

#[test]
fn crop_cli_batches_and_worker_validate_real_results() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("写真.png");
    let second = dir.path().join("second.png");
    image::RgbaImage::from_pixel(30, 20, image::Rgba([22, 44, 66, 88]))
        .save(&first)
        .unwrap();
    std::fs::copy(&first, &second).unwrap();
    let original = std::fs::read(&first).unwrap();
    let collision = dir.path().join("写真.webp");
    std::fs::write(&collision, b"keep me").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&first)
        .arg(&second)
        .args(["--to", "webp", "--crop", "2,3,17,11", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    for result in value["results"].as_array().unwrap() {
        let path = result["result"]["output"].as_str().unwrap();
        let decoded = image::open(path).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (17, 11));
        assert_eq!(decoded.to_rgba8().get_pixel(0, 0).0, [22, 44, 66, 88]);
    }
    assert_eq!(std::fs::read(&first).unwrap(), original);
    assert_eq!(std::fs::read(collision).unwrap(), b"keep me");
    let out = worker(&serde_json::to_vec(&serde_json::json!({"protocol":1,"input":first,"to":"png","options":{"crop":{"x":1,"y":1,"width":9,"height":8}}})).unwrap());
    assert!(out.status.success());
    let last = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .last()
        .unwrap()
        .to_string();
    let value: serde_json::Value = serde_json::from_str(&last).unwrap();
    assert_eq!(value["event"], "completed");
    assert_eq!(value["result"]["width"], 9);
    assert_eq!(value["result"]["height"], 8);
    let decoded = image::open(value["result"]["output"].as_str().unwrap()).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (9, 8));
    let bad = worker(&serde_json::to_vec(&serde_json::json!({"protocol":1,"input":first,"to":"png","options":{"crop":{"x":0,"y":0,"width":9,"height":8,"shell":"no"}}})).unwrap());
    assert!(!bad.status.success());
    assert_eq!(std::fs::read(&first).unwrap(), original);
}

#[test]
fn resize_cli_batches_validate_dimensions_and_preserve_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("写真.png");
    let second = dir.path().join("second.png");
    image::RgbaImage::new(80, 50).save(&first).unwrap();
    image::RgbaImage::new(40, 30).save(&second).unwrap();
    let before = std::fs::read(&first).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&first)
        .arg(&second)
        .args(["--to", "webp", "--resize-percent", "50", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let results = payload["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    for (result, (w, h)) in results.iter().zip([(40, 25), (20, 15)]) {
        let decoded = image::open(result["result"]["output"].as_str().unwrap()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (w, h));
    }
    for args in [
        vec!["--resize-percent", "50", "--width", "10"],
        vec!["--exact-size", "--width", "10"],
        vec!["--resize-percent", "200"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("convert")
            .arg(&first)
            .args(["--to", "png"])
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
    let out = worker(&serde_json::to_vec(&serde_json::json!({"protocol":1,"input":first,"to":"png","options":{"width":7,"height":3,"keep_aspect":false}})).unwrap());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let last: serde_json::Value = serde_json::from_slice(
        out.stdout
            .split(|b| *b == b'\n')
            .rfind(|s| !s.is_empty())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(last["result"]["width"], 7);
    assert_eq!(last["result"]["height"], 3);
    assert_eq!(std::fs::read(first).unwrap(), before);
}

#[test]
fn adjustment_and_background_flags_produce_decodable_results_and_validate_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("alpha.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([128, 128, 128, 0]))
        .save(&path)
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&path)
        .args([
            "--to",
            "jpeg",
            "--quality",
            "100",
            "--grayscale",
            "--exposure",
            "-1.2",
            "--contrast",
            "20",
            "--saturation",
            "-10",
            "--background",
            "#804020",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let image = image::open(result["results"][0]["result"]["output"].as_str().unwrap())
        .unwrap()
        .into_rgb8();
    for (value, expected) in image.get_pixel(3, 3).0.iter().zip([128u8, 64, 32]) {
        assert!(value.abs_diff(expected) <= 3);
    }
    for args in [
        vec!["--exposure", "NaN"],
        vec!["--exposure", "0.01"],
        vec!["--contrast", "101"],
        vec!["--background", "💚"],
        vec!["--background", "zzzzzz"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("convert")
            .arg(&path)
            .args(["--to", "png"])
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
    assert_eq!(std::fs::read(path).unwrap(), original);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn canvas_and_border_flags_create_the_requested_geometry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.png");
    image::RgbaImage::from_pixel(2, 3, image::Rgba([3, 4, 5, 77]))
        .save(&path)
        .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&path)
        .args([
            "--to",
            "png",
            "--canvas",
            "10x12",
            "--canvas-anchor",
            "bottom_right",
            "--canvas-background",
            "transparent",
            "--border",
            "2",
            "--border-colour",
            "#804020",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let image = image::open(payload["results"][0]["result"]["output"].as_str().unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(image.dimensions(), (14, 16));
    assert_eq!(image.get_pixel(10, 11).0, [3, 4, 5, 77]);
    assert_eq!(image.get_pixel(0, 0).0, [128, 64, 32, 255]);
    for flags in [
        vec!["--canvas", "0x10"],
        vec!["--canvas", "a💚"],
        vec!["--canvas-anchor", "center"],
        vec!["--canvas", "10x10", "--canvas-anchor", "invalid"],
        vec!["--border", "32768"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("convert")
            .arg(&path)
            .args(["--to", "png"])
            .args(flags)
            .output()
            .unwrap();
        assert!(!result.status.success());
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn cli_combines_text_and_image_watermarks_without_modifying_either_source() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("base.png");
    let logo = dir.path().join("logo.png");
    image::RgbaImage::from_pixel(256, 96, image::Rgba([0, 0, 0, 255]))
        .save(&base)
        .unwrap();
    image::RgbaImage::from_pixel(4, 3, image::Rgba([255, 255, 255, 128]))
        .save(&logo)
        .unwrap();
    let before = [std::fs::read(&base).unwrap(), std::fs::read(&logo).unwrap()];
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&base)
        .args(["--to", "png", "--watermark-image"])
        .arg(&logo)
        .args([
            "--watermark-image-opacity",
            "50",
            "--watermark-image-margin",
            "2",
            "--watermark-image-anchor",
            "top_left",
            "--watermark-text",
            "H",
            "--watermark-opacity",
            "50",
            "--watermark-size",
            "32",
            "--watermark-margin",
            "4",
            "--watermark-anchor",
            "center",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let output = payload["results"][0]["result"]["output"].as_str().unwrap();
    let image = image::open(output).unwrap().into_rgba8();
    assert!(image.get_pixel(2, 2)[0].abs_diff(137) <= 1);
    assert!(image.pixels().any(|p| p[0].abs_diff(188) <= 1));
    assert_eq!(
        before,
        [std::fs::read(base).unwrap(), std::fs::read(logo).unwrap()]
    );
}

#[test]
fn batch_naming_numbers_in_input_order_and_rejects_overflow_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("exports");
    std::fs::create_dir(&output).unwrap();
    let paths = [dir.path().join("one.png"), dir.path().join("two.png")];
    for path in &paths {
        image::RgbaImage::new(12, 8).save(path).unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .args(&paths)
        .args([
            "--to",
            "png",
            "--name-template",
            "photo-{n}-{width}x{height}",
            "--start-number",
            "3",
            "--output-dir",
        ])
        .arg(&output)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    for number in [3, 4] {
        assert!(output.join(format!("photo-{number}-12x8.png")).is_file());
    }
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .args(&paths)
        .args([
            "--to",
            "png",
            "--name-template",
            "overflow-{n}",
            "--start-number",
            "1000000",
            "--output-dir",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read_dir(output).unwrap().count(), 2);
}

#[test]
fn palette_cli_and_worker_return_srgb_colours_without_writing_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("palette.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([12, 34, 56, 120]))
        .save(&input)
        .unwrap();
    let before = std::fs::read(&input).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("palette")
        .arg(&input)
        .args(["--colours", "5"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let direct: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(direct["colours"][0]["hex"], "#0C2238");
    let out = worker(
        &serde_json::to_vec(
            &serde_json::json!({"protocol":1,"input":input,"operation":{"palette":{"colours":5}}}),
        )
        .unwrap(),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let events: Vec<serde_json::Value> = out
        .stdout
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect();
    assert_eq!(events.last().unwrap()["result"], direct);
    assert_eq!(std::fs::read(input).unwrap(), before);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn palette_worker_rejects_unknown_nested_settings() {
    let out=worker(br#"{"protocol":1,"operation":{"palette":{"colours":5,"path":"missing.png"}},"input":"missing.png"}"#);
    assert!(!out.status.success());
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["error"], "invalid_request");
}

#[test]
fn metadata_cli_worker_and_retention_flags_keep_the_source_unchanged() {
    use image::ImageEncoder;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("metadata.png");
    let mut packet = vec![
        b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x3b, 1, 2, 0, 7, 0, 0, 0, 26, 0, 0, 0, 0, 0, 0, 0,
    ];
    packet.extend_from_slice(b"Artist\0");
    let mut bytes = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
    encoder.set_exif_metadata(packet).unwrap();
    encoder
        .write_image(&[80; 12], 2, 2, image::ExtendedColorType::Rgb8)
        .unwrap();
    std::fs::write(&input, &bytes).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("metadata")
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["fields"][0]["name"], "Artist");
    let out = worker(
        &serde_json::to_vec(
            &serde_json::json!({"protocol":1,"input":input,"operation":"metadata"}),
        )
        .unwrap(),
    );
    assert!(out.status.success());
    assert!(out.stdout.len() < 262144);
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&input)
        .args(["--to", "png", "--keep-authorship", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(payload["results"][0]["result"]["metadata_removed"], false);
    assert_eq!(
        payload["results"][0]["result"]["metadata_retained"],
        serde_json::json!(["Artist"])
    );
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&input)
        .args(["--to", "bmp", "--keep-gps"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    assert_eq!(std::fs::read(input).unwrap(), bytes);
}

#[test]
fn png_compression_flags_worker_and_capabilities_match_actual_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    image::RgbaImage::from_pixel(80, 60, image::Rgba([40, 80, 120, 160]))
        .save(&input)
        .unwrap();
    let before = std::fs::read(&input).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args([
            "convert",
            input.to_str().unwrap(),
            "--to",
            "png",
            "--png-compression",
            "high",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &value["results"][0]["result"];
    assert_eq!(result["png_compression"], "high");
    let saved = result["output"].as_str().unwrap();
    assert_eq!(
        image::open(saved).unwrap().into_rgba8().get_pixel(0, 0).0,
        [40, 80, 120, 160]
    );
    let mut request = serde_json::json!({"protocol":1,"input":input,"to":"png","options":{"png_compression":"balanced"},"output_dir":null});
    let output = worker(serde_json::to_string(&request).unwrap().as_bytes());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"png_compression\":\"balanced\""));
    request["options"]["png_compression"] = serde_json::json!("imaginary");
    assert!(
        !worker(serde_json::to_string(&request).unwrap().as_bytes())
            .status
            .success()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("capabilities")
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for route in value["capabilities"].as_array().unwrap() {
        assert_eq!(
            route["png_compression"],
            if route["output_format"] == "png" {
                serde_json::json!(["fast", "balanced", "high"])
            } else {
                serde_json::json!([])
            }
        );
    }
    assert_eq!(std::fs::read(input).unwrap(), before);
}

#[test]
fn ico_sizes_cli_worker_and_inspection_report_real_representations() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("icon-source.png");
    image::RgbaImage::from_pixel(64, 32, image::Rgba([30, 90, 150, 128]))
        .save(&input)
        .unwrap();
    let before = std::fs::read(&input).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args([
            "convert",
            input.to_str().unwrap(),
            "--to",
            "ico",
            "--icon-sizes",
            "16,32,64",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &value["results"][0]["result"];
    let path = result["output"].as_str().unwrap();
    assert_eq!(
        result["icon_images"]
            .as_array()
            .unwrap()
            .iter()
            .map(|image| image["width"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [16, 32, 64]
    );
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["inspect", path])
        .output()
        .unwrap();
    assert!(output.status.success());
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(info["width"], 64);
    assert_eq!(info["icon_images"][2]["selected"], true);
    let request = serde_json::json!({"protocol":1,"input":input,"to":"ico","options":{"icon_sizes":[24,48]},"output_dir":null});
    let output = worker(serde_json::to_string(&request).unwrap().as_bytes());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(std::fs::read(input).unwrap(), before);
}

#[test]
fn gif_cli_and_worker_apply_explicit_alpha_policy_without_clobbering() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("alpha.png");
    image::RgbaImage::from_fn(2, 1, |x, _| {
        image::Rgba([30, 60, 90, if x == 0 { 127 } else { 128 }])
    })
    .save(&input)
    .unwrap();
    let before = std::fs::read(&input).unwrap();
    let collision = dir.path().join("alpha.gif");
    std::fs::write(&collision, b"existing output").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&input)
        .args([
            "--to",
            "gif",
            "--gif-alpha",
            "threshold",
            "--gif-cutoff",
            "128",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &value["results"][0]["result"];
    assert_eq!(
        result["gif_transparency"],
        serde_json::json!({"mode":"threshold","cutoff":128})
    );
    let raster = image::open(result["output"].as_str().unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(raster.get_pixel(0, 0)[3], 0);
    assert_eq!(raster.get_pixel(1, 0)[3], 255);
    assert_eq!(std::fs::read(&collision).unwrap(), b"existing output");
    for (to, mode) in [
        ("gif", serde_json::json!({"mode":"threshold","cutoff":0})),
        ("png", serde_json::json!({"mode":"matte"})),
        ("gif", serde_json::json!({"mode":"matte","unknown":true})),
    ] {
        let count = std::fs::read_dir(dir.path()).unwrap().count();
        let out=worker(&serde_json::to_vec(&serde_json::json!({"protocol":1,"input":input,"to":to,"options":{"gif_transparency":mode}})).unwrap());
        assert!(!out.status.success());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), count);
    }
    assert_eq!(std::fs::read(&input).unwrap(), before);
}

#[test]
fn animation_worker_fields_are_typed_and_static_conversion_stays_explicit() {
    for operation in [
        serde_json::json!({"extract_frame":{"index":0,"shell":"no"}}),
        serde_json::json!({"extract_frame":{"index":-1}}),
        serde_json::json!({"animation_info":{"unknown":true}}),
    ] {
        let out = worker(
            &serde_json::to_vec(
                &serde_json::json!({"protocol":1,"input":"missing.gif","operation":operation}),
            )
            .unwrap(),
        );
        assert!(!out.status.success());
        let response: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(response["error"], "invalid_request");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["extract-frame", "missing.gif", "--frame", "0"])
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
fn all_frames_worker_reports_real_progress_and_commits_a_timing_folder() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("motion.gif");
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        encoder
            .encode_frames((0..3).map(|n| {
                image::Frame::new(image::RgbaImage::from_pixel(
                    4,
                    3,
                    image::Rgba([20, 80, n * 40, 255]),
                ))
            }))
            .unwrap();
    }
    std::fs::write(&input, &bytes).unwrap();
    let out = worker(
        &serde_json::to_vec(
            &serde_json::json!({"protocol":1,"input":input,"operation":"extract_frames"}),
        )
        .unwrap(),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let events = out
        .stdout
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    let progress = events
        .iter()
        .filter_map(|event| event["completed_frames"].as_u64())
        .collect::<Vec<_>>();
    assert_eq!(progress, [1, 2, 3]);
    let result = &events.last().unwrap()["result"];
    assert_eq!(result["frames"], 3);
    let folder = std::path::Path::new(result["output"].as_str().unwrap());
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 4);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(folder.join("frames.json")).unwrap()).unwrap();
    assert_eq!(manifest["frames"].as_array().unwrap().len(), 3);
    assert_eq!(std::fs::read(input).unwrap(), bytes);
}

#[test]
fn lossy_webp_cli_and_worker_keep_alpha_and_report_actual_settings() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("rgba.png");
    let raster = image::RgbaImage::from_fn(64, 48, |x, y| {
        image::Rgba([(x * 4) as u8, (y * 5) as u8, 100, ((x * 7 + y) % 256) as u8])
    });
    raster.save(&input).unwrap();
    let before = std::fs::read(&input).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&input)
        .args(["--to", "webp", "--webp-lossy", "--quality", "35", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let result = &payload["results"][0]["result"];
    assert_eq!(result["webp_compression"], "lossy");
    assert_eq!(result["quality"], 35);
    let decoded = image::open(result["output"].as_str().unwrap())
        .unwrap()
        .into_rgba8();
    for (original, actual) in raster.pixels().zip(decoded.pixels()) {
        assert_eq!(original[3], actual[3]);
    }
    let out = worker(
        &serde_json::to_vec(&serde_json::json!({
            "protocol":1, "input":input, "to":"webp",
            "options":{"webp_compression":"lossy","quality":80}
        }))
        .unwrap(),
    );
    assert!(out.status.success());
    let events = String::from_utf8(out.stdout).unwrap();
    let event: serde_json::Value = serde_json::from_str(events.lines().last().unwrap()).unwrap();
    assert_eq!(event["event"], "completed");
    assert_eq!(event["result"]["quality"], 80);
    assert_eq!(event["result"]["webp_compression"], "lossy");
    for args in [
        vec!["--to", "png", "--webp-lossy"],
        vec!["--to", "webp", "--quality", "80"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("convert")
            .arg(&input)
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
    assert_eq!(std::fs::read(input).unwrap(), before);
}

#[test]
fn webp_target_flags_and_worker_enforce_bytes_without_replacing_files() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("target.png");
    image::RgbaImage::from_fn(113, 77, |x, y| {
        image::Rgba([
            (x * 43 + y * 7) as u8,
            (y * 61 + x * 17) as u8,
            (x * y) as u8,
            128,
        ])
    })
    .save(&input)
    .unwrap();
    let original = std::fs::read(&input).unwrap();
    let sentinel = dir.path().join("target.webp");
    std::fs::write(&sentinel, b"existing output").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("convert")
        .arg(&input)
        .args([
            "--to",
            "webp",
            "--webp-lossy",
            "--quality",
            "80",
            "--min-quality",
            "80",
            "--target-bytes",
            "200",
            "--allow-downscale",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let result = &payload["results"][0]["result"];
    assert!(result["output_bytes"].as_u64().unwrap() <= 200);
    assert_eq!(result["quality"], 80);
    assert!(result["width"].as_u64().unwrap() < 64 && result["height"].as_u64().unwrap() < 64);
    assert_ne!(
        result["output"].as_str().unwrap(),
        sentinel.to_str().unwrap()
    );
    let out=worker(&serde_json::to_vec(&serde_json::json!({"protocol":1,"input":input,"to":"webp","options":{"webp_compression":"lossy","quality":80,"min_quality":80,"target_bytes":200,"allow_downscale":true}})).unwrap());
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let event: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(event["event"], "completed");
    assert!(event["result"]["output_bytes"].as_u64().unwrap() <= 200);
    assert_eq!(std::fs::read(sentinel).unwrap(), b"existing output");
    assert_eq!(std::fs::read(input).unwrap(), original);
}

#[test]
fn svg_worker_rasterizes_without_publishing_an_svg_output_route() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("drawing.svg");
    let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20"><rect width="30" height="20" fill="#2468ac"/></svg>"##;
    std::fs::write(&input, source).unwrap();
    let out = worker(
        &serde_json::to_vec(
            &serde_json::json!({"protocol":1,"input":input,"to":"png","options":{}}),
        )
        .unwrap(),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let events: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let result = &events.last().unwrap()["result"];
    assert_eq!(events.last().unwrap()["event"], "completed");
    let output = std::path::Path::new(result["output"].as_str().unwrap());
    let image = image::open(output).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (30, 20));
    assert_eq!(image.get_pixel(4, 4).0, [0x24, 0x68, 0xac, 255]);
    assert_eq!(
        result["output_bytes"],
        std::fs::metadata(output).unwrap().len()
    );
    let out = worker(
        &serde_json::to_vec(
            &serde_json::json!({"protocol":1,"input":input,"to":"svg","options":{}}),
        )
        .unwrap(),
    );
    assert!(!out.status.success());
    assert_eq!(std::fs::read_to_string(input).unwrap(), source);
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[test]
fn image_pdf_worker_publishes_real_counts_and_rejects_invalid_requests() {
    let root = tempfile::tempdir().unwrap();
    let input = root.path().join("résumé 照片.svg");
    std::fs::write(&input, r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="40"><rect width="20" height="40" fill="#2468ac"/></svg>"##).unwrap();
    let original = std::fs::read(&input).unwrap();
    let request = serde_json::json!({"protocol":1,"operation":"images_to_pdf","inputs":[{"input":input},{"input":input,"rotate":90}],"options":{},"output_dir":null});
    let out = worker(&serde_json::to_vec(&request).unwrap());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let events: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let done = events.last().unwrap();
    assert_eq!(done["event"], "completed");
    assert_eq!(done["result"]["pages"], 2);
    assert_eq!(done["result"]["images"], 2);
    let path = std::path::Path::new(done["result"]["output"].as_str().unwrap());
    let data = std::fs::read(path).unwrap();
    assert!(data.starts_with(b"%PDF-"));
    assert_eq!(done["result"]["bytes"].as_u64().unwrap(), data.len() as u64);
    for event in events.iter().filter(|e| e.get("total_items").is_some()) {
        assert!(
            event["completed_items"].as_u64().unwrap() <= event["total_items"].as_u64().unwrap()
        );
        assert_eq!(event["total_items"], 2);
        assert!(event.get("completed_bytes").is_none());
    }
    assert!(events.iter().any(|e| e["stage"] == "validating"));
    for (field, value, expected) in [
        ("protocol", serde_json::json!(2), "protocol_version"),
        (
            "options",
            serde_json::json!({"jpeg_quality":0}),
            "invalid_options",
        ),
        (
            "options",
            serde_json::json!({"execute":"no"}),
            "invalid_request",
        ),
    ] {
        let mut invalid = request.clone();
        invalid[field] = value;
        let failed = worker(&serde_json::to_vec(&invalid).unwrap());
        assert!(!failed.status.success());
        let last: serde_json::Value = serde_json::from_str(
            String::from_utf8_lossy(&failed.stdout)
                .lines()
                .last()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(last["error"], expected);
    }
    assert_eq!(std::fs::read(&input).unwrap(), original);
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
}

#[test]
fn damaged_avif_files_are_refused_without_partial_output() {
    damaged_files_leave_no_partial_output("apple-alpha.avif");
}
#[cfg(target_os = "macos")]
#[test]
fn damaged_heic_files_end_the_worker_without_partial_output() {
    damaged_files_leave_no_partial_output("alpha.heic");
}
fn damaged_files_leave_no_partial_output(name: &str) {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/modern")
        .join(name);
    let ext = name.rsplit('.').next().unwrap();
    let bytes = std::fs::read(fixture).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut decoded = 0;
    for at in (16..bytes.len()).step_by(5).chain(
        [bytes.len() / 2, bytes.len() - 1]
            .into_iter()
            .map(|n| n + bytes.len()),
    ) {
        let damaged = if at >= bytes.len() {
            bytes[..at - bytes.len()].to_vec()
        } else {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x5a;
            damaged
        };
        let job = dir.path().join(format!("job-{at}"));
        std::fs::create_dir(&job).unwrap();
        let input = job.join(format!("damaged.{ext}"));
        std::fs::write(&input, &damaged).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .args(["convert", input.to_str().unwrap(), "--to", "png"])
            .output()
            .unwrap();
        let files: Vec<_> = std::fs::read_dir(&job)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        // Refused, never crashed: an abort has no exit code on Unix and a
        // large one on Windows.
        assert!(
            matches!(out.status.code(), Some(0..=2)),
            "damage at {at} ended the engine: {:?}",
            out.status
        );
        // A cut file must never decode into a blank or partial image.
        assert!(
            at < bytes.len() || !out.status.success(),
            "truncated at {}",
            at - bytes.len()
        );
        if out.status.success() {
            // Damage the decoder tolerates still yields one complete PNG.
            decoded += 1;
            assert_eq!(files.len(), 2);
            image::open(job.join("damaged.png")).unwrap();
        } else {
            assert_eq!(
                files,
                vec![std::ffi::OsString::from(format!("damaged.{ext}"))],
                "{at}"
            );
        }
        assert_eq!(std::fs::read(&input).unwrap(), damaged);
    }
    // Damage inside coded data can still decode; the codec decides.
    let _ = decoded;
}

/// Damage in the coded picture itself used to abort the whole engine.
#[test]
fn a_damaged_avif_does_not_stop_the_rest_of_a_job() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures/modern");
    let good = std::fs::read(fixtures.join("apple-alpha.avif")).unwrap();
    let coded = good.windows(4).position(|w| w == b"mdat").unwrap() + 4;
    let dir = tempfile::tempdir().unwrap();
    let healthy = dir.path().join("healthy.avif");
    std::fs::write(&healthy, &good).unwrap();
    let damaged = dir.path().join("damaged.avif");
    let mut refused = 0;
    // Overwrite stretches of the coded data until the decoder rejects some.
    for (step, at) in (coded..good.len()).step_by(7).enumerate() {
        let mut bytes = good.clone();
        let end = (at + 24).min(bytes.len());
        bytes[at..end].fill(if step % 2 == 0 { 0xff } else { 0x00 });
        std::fs::write(&damaged, &bytes).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .args(["convert", damaged.to_str().unwrap(), "--to", "png"])
            .output()
            .unwrap();
        assert!(
            matches!(out.status.code(), Some(0..=2)),
            "damage at {at} ended the engine: {:?}",
            out.status
        );
        refused += usize::from(!out.status.success());
    }
    assert!(refused > 0, "no variant was damaged enough to be refused");
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["convert", healthy.to_str().unwrap(), "--to", "png"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    image::open(dir.path().join("healthy.png")).unwrap();
}

#[test]
fn tool_command_runs_file_tools_with_relative_paths_and_lists_them() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("c.yaml"), "name: Ada\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .current_dir(dir.path())
        .args(["tool", "data-convert", "c.yaml", "--to", "json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["event"], "completed");
    let saved = std::fs::read_to_string(dir.path().join("c.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&saved).unwrap()["name"],
        "Ada"
    );
    // The source stays as it was.
    assert_eq!(
        std::fs::read_to_string(dir.path().join("c.yaml")).unwrap(),
        "name: Ada\n"
    );

    let bad = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .current_dir(dir.path())
        .args(["tool", "nope", "c.yaml"])
        .output()
        .unwrap();
    assert!(!bad.status.success());

    let list = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["tool", "--list"])
        .output()
        .unwrap();
    let list = String::from_utf8(list.stdout).unwrap();
    assert!(list.contains("archive-create") && list.contains("document-convert"));
    assert!(
        !list.contains("pdf-merge"),
        "PDF tools have their own commands"
    );
}
#[test]
fn every_performance_mode_gives_identical_files_in_input_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut inputs = Vec::new();
    for index in 0..6u8 {
        let path = dir.path().join(format!("photo{index}.png"));
        let mut picture = image::RgbImage::new(64 + u32::from(index), 48);
        for (x, y, pixel) in picture.enumerate_pixels_mut() {
            *pixel = image::Rgb([(x * 3) as u8 ^ index, (y * 5) as u8, index * 40]);
        }
        picture.save(&path).unwrap();
        inputs.push(path);
    }
    let mut outputs = Vec::new();
    for mode in ["resource-saver", "automatic", "maximum"] {
        let folder = dir.path().join(mode);
        std::fs::create_dir(&folder).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("convert")
            .args(&inputs)
            .args([
                "--to",
                "jpeg",
                "--performance",
                mode,
                "--json",
                "--output-dir",
            ])
            .arg(&folder)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let payload: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let names: Vec<_> = payload["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                std::path::Path::new(r["result"]["output"].as_str().unwrap())
                    .file_name()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        let expected: Vec<_> = (0..6)
            .map(|i| std::ffi::OsString::from(format!("photo{i}.jpg")))
            .collect();
        assert_eq!(
            names, expected,
            "{mode} must report files in the order given"
        );
        outputs.push(
            names
                .iter()
                .map(|name| std::fs::read(folder.join(name)).unwrap())
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(
        outputs[0], outputs[1],
        "resource saver and automatic differ"
    );
    assert_eq!(outputs[0], outputs[2], "resource saver and maximum differ");
}

#[test]
fn resources_command_reports_limits_per_mode() {
    let run = |mode: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .args(["resources", "--performance", mode])
            .output()
            .unwrap();
        assert!(out.status.success());
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let saver = run("resource-saver");
    assert_eq!(saver["workers"], 1);
    assert!(run("automatic")["workers"].as_u64().unwrap() >= 1);
    assert!(run("maximum")["cpus"].as_u64().unwrap() >= 1);
    let bad = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["resources", "--performance", "turbo"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
}

/// A worker that cannot reach a safe point, here because it waits for a request
/// that never ends, still stops after it was cancelled.
#[test]
fn a_stuck_worker_stops_after_it_is_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let ask = dir.path().join("cancel");
    let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("worker")
        .env("FILEWIRL_CANCEL_FILE", &ask)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Kept open, so the worker goes on waiting.
    let _open = child.stdin.take().unwrap();
    std::fs::write(&ask, "").unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed().as_secs() > 40 {
            let _ = child.kill();
            panic!("the cancelled worker never stopped");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_eq!(status.code(), Some(130));
    let mut said = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take().unwrap(), &mut said).unwrap();
    assert!(said.contains("\"error\":\"cancelled\""), "{said}");
}
#[test]
fn a_cancel_file_stops_the_worker_where_signals_cannot() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("large.bin");
    // Sparse, and long enough to hash that the file is always seen in time.
    std::fs::File::create(&input)
        .unwrap()
        .set_len(1 << 30)
        .unwrap();
    let flag = folder.path().join("cancel");
    std::fs::File::create(&flag).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .arg("worker")
        .env("FILEWIRL_CANCEL_FILE", &flag)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let request = serde_json::json!({"protocol":1,"operation":"checksum","input":input});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"error\":\"cancelled\""));
}

#[test]
fn pdf_compress_refuses_no_compress_instead_of_ignoring_it() {
    let root = tempfile::tempdir().unwrap();
    let svg = root.path().join("page.svg");
    std::fs::write(&svg, r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="40"><rect width="20" height="40" fill="#2468ac"/></svg>"##).unwrap();
    let made = root.path().join("made");
    std::fs::create_dir(&made).unwrap();
    let exe = env!("CARGO_BIN_EXE_filewirl");
    let built = Command::new(exe)
        .args(["images-to-pdf"])
        .arg(&svg)
        .arg("--output-dir")
        .arg(&made)
        .output()
        .unwrap();
    assert!(built.status.success());
    let pdf = std::fs::read_dir(&made)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let before = std::fs::read(&pdf).unwrap();
    let out = root.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let refused = Command::new(exe)
        .args(["pdf", "compress"])
        .arg(&pdf)
        .arg("--no-compress")
        .arg("--output-dir")
        .arg(&out)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&refused.stdout);
    assert!(!refused.status.success(), "{text}");
    assert!(
        text.contains("--no-compress") && text.contains("invalid_options"),
        "{text}"
    );
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    assert_eq!(std::fs::read(&pdf).unwrap(), before);
    let fine = Command::new(exe)
        .args(["pdf", "compress"])
        .arg(&pdf)
        .arg("--output-dir")
        .arg(&out)
        .output()
        .unwrap();
    assert!(fine.status.success());
}

#[test]
fn pdf_edit_commands_and_worker_requests_run() {
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join("фото.png");
    image::RgbImage::from_pixel(40, 40, image::Rgb([10, 20, 30]))
        .save(&image)
        .unwrap();
    let filewirl = || std::process::Command::new(env!("CARGO_BIN_EXE_filewirl"));
    let made = filewirl()
        .arg("images-to-pdf")
        .arg(&image)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let made: serde_json::Value = serde_json::from_slice(&made.stdout).unwrap();
    let pdf = made["output"].as_str().unwrap().to_owned();
    let redacted = filewirl()
        .args(["pdf", "redact", &pdf, "--area", "1:10,10,50,50"])
        .output()
        .unwrap();
    assert!(redacted.status.success(), "{redacted:?}");
    let items = r#"[{"kind":"text","page":1,"rect":{"x":0.1,"y":0.1,"width":0.5,"height":0.1},"text":"RK"}]"#;
    let placed = filewirl()
        .args(["pdf", "place", &pdf, "--items", items])
        .output()
        .unwrap();
    assert!(placed.status.success(), "{placed:?}");

    let mut worker = filewirl()
        .arg("worker")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let request = serde_json::json!({"protocol":1,"operation":"pdf_edit_inspect","input":pdf});
    std::io::Write::write_all(
        &mut worker.stdin.take().unwrap(),
        format!("{request}\n").as_bytes(),
    )
    .unwrap();
    let out = worker.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("\"completed\"") && text.contains("digitally_signed"),
        "{text}"
    );
}

#[test]
fn the_tool_list_names_each_tool_once() {
    let out = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["tool", "--list"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let mut ids: Vec<_> = text
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total);
    for id in ["media-strip", "video-add-audio", "pdf-target-size"] {
        assert!(ids.contains(&id), "{id} is missing");
    }
}

#[test]
fn a_reader_that_stops_early_is_not_an_error() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
        .args(["tool", "--list"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{:?}", out.status);
    assert!(out.stderr.is_empty());
}

#[test]
fn a_brief_look_names_the_file_without_reading_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("table.csv");
    std::fs::write(&path, "name,city\nAda,London\n").unwrap();
    let ask = |brief: bool| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let request = serde_json::json!({
            "protocol": 1, "operation": "file_inspect", "path": path, "brief": brief,
        });
        std::io::Write::write_all(
            &mut child.stdin.take().unwrap(),
            request.to_string().as_bytes(),
        )
        .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        serde_json::from_str::<serde_json::Value>(text.lines().last().unwrap()).unwrap()["result"]
            .clone()
    };
    let (brief, full) = (ask(true), ask(false));
    for field in ["family", "format", "bytes"] {
        assert_eq!(brief[field], full[field], "{field}");
    }
    assert!(!full["details"].as_array().unwrap().is_empty());
    assert!(brief["details"].as_array().unwrap().is_empty());
}
/// A long conversion in one window must not keep another from opening a file.
#[cfg(unix)]
#[test]
fn opening_and_previewing_do_not_wait_for_a_running_job() {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    let temporary = tempfile::tempdir().unwrap();
    let uid = std::fs::metadata(temporary.path()).unwrap().uid();
    let gate = temporary.path().join(format!("filewirl-worker-{uid}"));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&gate)
        .unwrap();
    let job = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(gate.join("processing.lock"))
        .unwrap();
    job.lock().unwrap();
    let missing = temporary.path().join("missing.pdf");
    // Whether the worker answers while the job runs; that the file is missing is its answer.
    let answers = |request: serde_json::Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_filewirl"))
            .arg("worker")
            .env("TMPDIR", temporary.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(request.to_string().as_bytes());
        for _ in 0..60 {
            if child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        false
    };
    let pdf = |operation: &str| serde_json::json!({"protocol": 1, "operation": operation, "inputs": [missing]});
    assert!(answers(pdf("pdf_inspect")));
    let mut pages = pdf("pdf_render");
    pages["render"] = serde_json::json!({"pages": [1], "max_edge": 200});
    assert!(answers(pages));
    for operation in ["pdf_edit_inspect", "pdf_edit_text"] {
        assert!(
            answers(serde_json::json!({"protocol": 1, "operation": operation, "input": missing})),
            "{operation}"
        );
    }
    let tool = |preview: bool| {
        serde_json::json!({
            "protocol": 1, "operation": "file_tool", "tool": "audio-tags",
            "inputs": [missing], "options": {"preview": preview},
        })
    };
    assert!(answers(tool(true)));
    // Work that saves files still takes its turn.
    assert!(!answers(tool(false)));
    assert!(!answers(pdf("pdf_organize")));
}
