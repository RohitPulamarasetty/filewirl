use filewirl_core::{
    Cancellation, Error, Format, Options, Request, Stage, convert, inspect, make_preview,
};
use image::{GenericImageView, Rgba};
use std::{fs, path::Path};
const START: &str =
    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\" viewBox=\"0 0 40 20\">";
fn svg(body: &str) -> String {
    format!("{START}{body}</svg>")
}
fn run(path: &Path, to: Format, options: Options) -> Result<filewirl_core::Completed, Error> {
    convert(
        &Request {
            protocol: 1,
            input: path.into(),
            to,
            options,
            output_dir: None,
            watermark_input: None,
        },
        &Cancellation::default(),
        &|_| {},
    )
}
#[test]
fn static_vector_renders_real_alpha_and_uses_every_raster_output_route_without_changing_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("绘图 – café.SVG");
    let original = svg(
        "<rect x=\"0\" y=\"0\" width=\"20\" height=\"20\" fill=\"#2468ac\"/><rect x=\"20\" y=\"0\" width=\"10\" height=\"20\" fill=\"red\" fill-opacity=\"0.5\"/>",
    );
    fs::write(&path, &original).unwrap();
    let info = inspect(&path, &Cancellation::default()).unwrap();
    assert_eq!(info.format, Format::Svg);
    assert_eq!((info.width, info.height), (40, 20));
    assert!(info.has_alpha && info.colour_editable && !info.has_icc_profile);
    for format in Format::outputs() {
        let mut options = Options::default();
        if format == Format::Gif {
            options.gif_transparency =
                Some(filewirl_core::GifTransparency::Threshold { cutoff: 128 });
        }
        let done = run(&path, format, options).unwrap();
        assert_eq!(done.output_bytes, fs::metadata(&done.output).unwrap().len());
        if matches!(format, Format::Avif | Format::Jxl | Format::Heif) {
            // The `image` crate cannot decode these here; check through Filewirl.
            let info = inspect(&done.output, &Cancellation::default()).unwrap();
            assert_eq!((info.width, info.height, info.has_alpha), (40, 20, true));
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            continue;
        }
        let image = image::open(&done.output).unwrap();
        assert_eq!(image.dimensions(), (40, 20));
        if matches!(
            format,
            Format::Png | Format::Webp | Format::Tiff | Format::Bmp | Format::Ico
        ) {
            assert_eq!(image.get_pixel(2, 2), Rgba([0x24, 0x68, 0xac, 255]));
            assert_eq!(image.get_pixel(22, 2), Rgba([255, 0, 0, 128]));
            assert_eq!(image.get_pixel(32, 2).0[3], 0);
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }
    let again = run(&path, Format::Png, Options::default()).unwrap();
    assert!(
        again
            .output
            .file_name()
            .unwrap()
            .to_string_lossy()
            .ends_with("-1.png")
    );
}
#[test]
fn local_use_gradients_clipping_text_and_transforms_use_the_common_edit_preview_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vector.svg");
    fs::write(&path, svg("<defs><linearGradient id=\"g\"><stop stop-color=\"black\"/><stop offset=\"1\" stop-color=\"white\"/></linearGradient><rect id=\"r\" width=\"40\" height=\"20\" fill=\"url(#g)\"/></defs><use href=\"#r\"/><text y=\"15\" font-size=\"10\">Hi</text>")).unwrap();
    let preview = make_preview(&path, 20, 20, &Cancellation::default()).unwrap();
    assert_eq!((preview.width, preview.height), (20, 10));
    let done = run(
        &path,
        Format::Png,
        Options {
            width: Some(20),
            rotate: 90,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!((done.width, done.height), (10, 20));
    assert!(
        image::open(done.output)
            .unwrap()
            .to_rgba8()
            .pixels()
            .any(|p| p[3] != 0)
    );
    assert!(run(&path, Format::Svg, Options::default()).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
#[test]
fn external_resources_active_content_entities_and_malformed_svg_never_create_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hostile.svg");
    let sentinel = dir.path().join("private.txt");
    fs::write(&sentinel, "private marker").unwrap();
    let bodies = [
        "<image href=\"file:///private.txt\"/>",
        "<image href=\"data:image/png;base64,abcd\"/>",
        "<image href=\"https://example.invalid/private.png\"/>",
        "<use href=\"elsewhere.svg#shape\"/>",
        "<g xml:base=\"file:///private/\"><use href=\"#shape\"/></g>",
        "<rect width=\"10\" height=\"10\" fill=\"url(file:///private.txt)\"/>",
        "<style>@import url(https://example.invalid/a.css);</style>",
        "<style>rect { fill: url('https://example.invalid/a.svg#g') }</style>",
        "<style>@font-face {font-family: secret;src: url(file:///private.txt)}</style>",
        "<rect style=\"fill:u\\72l(https://example.invalid/a.svg)\"/>",
        "<foreignObject><p>missing</p></foreignObject>",
        "<g id=\"cycle\"><use href=\"#cycle\"/></g>",
    ];
    for body in bodies {
        let bytes = svg(body);
        fs::write(&path, &bytes).unwrap();
        assert!(
            run(&path, Format::Png, Options::default()).is_err(),
            "accepted {body}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), bytes);
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            2,
            "output for {body}"
        );
    }
    for bytes in [
        "<!DOCTYPE svg [<!ENTITY secret SYSTEM 'file:///private.txt'>]><svg xmlns=\"http://www.w3.org/2000/svg\">&secret;</svg>",
        "<svg>",
        "<html/>",
        "<?xml-stylesheet href=\"private.txt\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    ] {
        fs::write(&path, bytes).unwrap();
        assert!(inspect(&path, &Cancellation::default()).is_err());
    }
    assert_eq!(fs::read_to_string(sentinel).unwrap(), "private marker");
}
#[test]
fn resource_limits_expansion_depth_cancellation_and_extension_checks_preserve_everything() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.svg");
    for dimensions in [
        "width=\"70001\" height=\"1\"",
        "width=\"20000\" height=\"20000\"",
        "width=\"1e20\" height=\"1e20\"",
    ] {
        fs::write(&path, format!("<svg xmlns=\"http://www.w3.org/2000/svg\" {dimensions}><rect width=\"100%\" height=\"100%\"/></svg>")).unwrap();
        assert!(inspect(&path, &Cancellation::default()).is_err());
    }
    fs::write(
        &path,
        svg("<g opacity=\"0.5\"><rect width=\"1e30\" height=\"1e30\"/></g>"),
    )
    .unwrap();
    assert!(inspect(&path, &Cancellation::default()).is_err());
    let mut body = String::from("<defs><g id=\"g0\"><rect width=\"1\" height=\"1\"/></g>");
    for i in 1..25 {
        body.push_str(&format!(
            "<g id=\"g{i}\"><use href=\"#g{}\"/><use href=\"#g{}\"/></g>",
            i - 1,
            i - 1
        ));
    }
    body.push_str("</defs><use href=\"#g19\"/>");
    body = body.replace("#g19\"/>", "#g24\"/>");
    fs::write(&path, svg(&body)).unwrap();
    assert!(matches!(
        inspect(&path, &Cancellation::default()),
        Err(Error::OverLimit(_))
    ));
    fs::write(
        &path,
        svg(&format!(
            "{}{}{}",
            "<g>".repeat(300),
            "<rect/>",
            "</g>".repeat(300)
        )),
    )
    .unwrap();
    assert!(inspect(&path, &Cancellation::default()).is_err());
    fs::write(&path, svg(&" ".repeat(128 * 1024 * 1024))).unwrap();
    assert!(matches!(
        inspect(&path, &Cancellation::default()),
        Err(Error::OverLimit(_))
    ));
    fs::write(&path, svg("<rect width=\"40\" height=\"20\"/>")).unwrap();
    let cancel = Cancellation::default();
    let request = Request {
        protocol: 1,
        input: path.clone(),
        to: Format::Png,
        options: Options::default(),
        output_dir: None,
        watermark_input: None,
    };
    assert!(matches!(
        convert(&request, &cancel, &|stage| {
            if stage == Stage::Encoding {
                cancel.cancel();
            }
        }),
        Err(Error::Cancelled)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let wrong = dir.path().join("wrong.jpg");
    fs::copy(&path, &wrong).unwrap();
    assert_eq!(
        inspect(&wrong, &Cancellation::default()).unwrap().format,
        Format::Svg
    );
}

/// What drawing programs and websites write, and Filewirl once refused.
#[test]
fn ordinary_exports_are_drawn() {
    use base64::Engine as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.svg");
    let mut dot = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, Rgba([36, 104, 172, 255]))
        .write_to(&mut dot, image::ImageFormat::Png)
        .unwrap();
    let dot = base64::engine::general_purpose::STANDARD.encode(dot.into_inner());
    let blue = "<rect width=\"40\" height=\"20\" fill=\"#2468ac\"/>";
    let start = START;
    for (name, bytes) in [
        (
            "document type",
            format!(
                "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">{start}{blue}</svg>"
            ),
        ),
        (
            "named value",
            format!(
                "<!DOCTYPE svg [<!ENTITY blue \"#2468ac\">]>{start}<rect width=\"40\" height=\"20\" fill=\"&blue;\"/></svg>"
            ),
        ),
        (
            "40 groups",
            svg(&format!("{}{blue}{}", "<g>".repeat(40), "</g>".repeat(40))),
        ),
        (
            "30,000 shapes",
            svg(&format!(
                "{blue}{}",
                "<rect width=\"1\" height=\"1\" fill=\"none\"/>".repeat(30_000)
            )),
        ),
        (
            "stored picture",
            svg(&format!(
                "<image width=\"40\" height=\"20\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,{dot}\"/>"
            )),
        ),
        (
            "script",
            svg(&format!(
                "<script>alert(1)</script><g onclick=\"alert(1)\">{blue}</g>"
            )),
        ),
        (
            "missing name",
            svg(&format!("{blue}<use href=\"#missing\"/>")),
        ),
        (
            "repeated name",
            svg(&format!("<g id=\"a\"/><g id=\"a\"/>{blue}")),
        ),
        (
            "link",
            svg(&format!("<a href=\"https://example.invalid/\">{blue}</a>")),
        ),
    ] {
        fs::write(&path, bytes).unwrap();
        let done = run(&path, Format::Png, Options::default())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            image::open(done.output).unwrap().get_pixel(8, 8),
            Rgba([0x24, 0x68, 0xac, 255]),
            "{name}"
        );
        assert!(done.notices.is_empty(), "{name}: {:?}", done.notices);
    }
    for moving in [
        "<animate attributeName=\"x\" dur=\"1s\"/>",
        "<style>@keyframes spin {to {opacity:0}}</style>",
        "<style>rect { animation : spin 1s; }</style>",
        "<g style=\"animation /**/: spin 1s\"/>",
    ] {
        fs::write(&path, svg(&format!("{blue}{moving}"))).unwrap();
        let done = run(&path, Format::Png, Options::default()).unwrap();
        assert_eq!(done.notices.len(), 1, "{moving}");
    }
}
