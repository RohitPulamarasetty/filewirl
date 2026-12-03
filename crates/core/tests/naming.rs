use filewirl_core::{Cancellation, Error, Format, Options, Request, convert};
use image::{Rgba, RgbaImage};
use std::{fs, path::Path};
fn request(input: &Path, output: &Path, template: &str) -> Request {
    Request {
        protocol: 1,
        input: input.into(),
        to: Format::Png,
        options: Options {
            name_template: Some(template.into()),
            width: Some(6),
            name_index: 7,
            ..Options::default()
        },
        output_dir: Some(output.into()),
        watermark_input: None,
    }
}
#[test]
fn names_use_final_dimensions_unicode_and_exclusive_collision_suffixes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("写真.png");
    let output = dir.path().join("exports");
    fs::create_dir(&output).unwrap();
    RgbaImage::from_pixel(12, 8, Rgba([10, 20, 30, 70]))
        .save(&input)
        .unwrap();
    let before = fs::read(&input).unwrap();
    let req = request(&input, &output, "{name}-{width}x{height}-{format}-{n}");
    fs::write(output.join("写真-6x4-png-7.png"), b"existing").unwrap();
    let first = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    let second = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_eq!(
        first.output,
        output.canonicalize().unwrap().join("写真-6x4-png-7-1.png")
    );
    assert_eq!(
        second.output,
        output.canonicalize().unwrap().join("写真-6x4-png-7-2.png")
    );
    assert_eq!(
        fs::read(output.join("写真-6x4-png-7.png")).unwrap(),
        b"existing"
    );
    let decoded = image::open(first.output).unwrap().into_rgba8();
    assert_eq!(decoded.dimensions(), (6, 4));
    assert_eq!(decoded.get_pixel(0, 0).0, [10, 20, 30, 70]);
    assert_eq!(fs::read(input).unwrap(), before);
    assert!(fs::read_dir(output).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".part")
    }));
}
#[test]
fn token_like_source_names_are_not_expanded_recursively() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("{width}.png");
    RgbaImage::new(12, 8).save(&input).unwrap();
    let req = request(&input, dir.path(), "{name}-{width}");
    let out = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_eq!(out.output.file_name().unwrap(), "{width}-6.png");
}
#[test]
fn paths_unknown_tokens_devices_control_characters_and_oversized_names_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("original.png");
    RgbaImage::new(12, 8).save(&input).unwrap();
    let before = fs::read(&input).unwrap();
    for name in [
        "",
        ".",
        "..",
        "../escape",
        "a/b",
        "a\\b",
        "{unknown}",
        "{name",
        "name}",
        "CON",
        "Lpt1",
        "COM¹",
        "CON .backup",
        "NUL.backup",
        "a:b",
        "a\nfile",
        "trailing.",
        "trailing ",
    ] {
        let req = request(&input, dir.path(), name);
        assert!(
            matches!(
                convert(&req, &Cancellation::default(), &|_| {}),
                Err(Error::InvalidOptions(_))
            ),
            "{name:?}"
        );
    }
    let req = request(&input, dir.path(), &"é".repeat(121));
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    let req = request(&input, dir.path(), &format!("{}{{name}}", "a".repeat(233)));
    assert!(matches!(
        convert(&req, &Cancellation::default(), &|_| {}),
        Err(Error::InvalidOptions(_))
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read(input).unwrap(), before);
}
#[cfg(unix)]
#[test]
fn custom_name_collisions_do_not_follow_or_replace_symlinks() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.png");
    RgbaImage::new(12, 8).save(&input).unwrap();
    let target = dir.path().join("private");
    fs::write(&target, b"unchanged").unwrap();
    symlink(&target, dir.path().join("export.png")).unwrap();
    let req = request(&input, dir.path(), "export");
    let out = convert(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_eq!(out.output.file_name().unwrap(), "export-1.png");
    assert_eq!(fs::read(target).unwrap(), b"unchanged");
    assert!(
        fs::symlink_metadata(dir.path().join("export.png"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}
