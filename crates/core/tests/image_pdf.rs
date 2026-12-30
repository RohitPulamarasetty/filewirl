use filewirl_core::{
    Anchor, Cancellation, Error, Format, ImagePdfOperation, ImagePdfOptions, ImagePdfRequest,
    PdfFit, PdfImageInput, PdfOrientation, PdfPaper, image_pdf_layout, images_to_pdf,
};
use image::{Rgba, RgbaImage};
use lopdf::Document;
use std::{
    fs,
    path::{Path, PathBuf},
};
fn request(inputs: &[PathBuf]) -> ImagePdfRequest {
    ImagePdfRequest {
        protocol: 1,
        operation: ImagePdfOperation::ImagesToPdf,
        inputs: inputs
            .iter()
            .map(|p| PdfImageInput {
                input: p.clone(),
                rotate: 0,
            })
            .collect(),
        options: ImagePdfOptions::default(),
        output_dir: None,
    }
}
fn fixture(root: &Path, name: &str, colour: [u8; 4]) -> PathBuf {
    let p = root.join(name);
    RgbaImage::from_pixel(40, 20, Rgba(colour))
        .save(&p)
        .unwrap();
    p
}
#[test]
fn mixed_images_become_ordered_pages_with_real_transparency_and_no_overwrites() {
    let root = tempfile::tempdir().unwrap();
    let first = fixture(root.path(), "照片 α.png", [20, 80, 140, 128]);
    let second = root.path().join("second.svg");
    fs::write(&second,r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="40"><rect width="20" height="40" fill="#ff0000"/></svg>"##).unwrap();
    let before = [fs::read(&first).unwrap(), fs::read(&second).unwrap()];
    let mut req = request(&[first.clone(), second.clone()]);
    req.options.title = Some("A résumé 日本語".into());
    req.options.page_numbers = true;
    let done = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_eq!((done.pages, done.images, done.files), (2, 2, 1));
    assert_eq!(done.bytes, fs::metadata(&done.output).unwrap().len());
    let pdf = Document::load(&done.output).unwrap();
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pdf.extract_text(&[1, 2])
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        vec!["1", "2"]
    );
    let page = pdf.get_dictionary(pages[&1]).unwrap();
    let bbox = page.get(b"MediaBox").unwrap().as_array().unwrap();
    assert!(bbox[2].as_f32().unwrap() > bbox[3].as_f32().unwrap());
    let resources = page.get(b"Resources").unwrap().as_dict().unwrap();
    let objects = resources.get(b"XObject").unwrap().as_dict().unwrap();
    let image = pdf
        .get_object(objects.get(b"Im0").unwrap().as_reference().unwrap())
        .unwrap()
        .as_stream()
        .unwrap();
    let raw = image.decompressed_content_with_limit(40 * 20 * 3).unwrap();
    assert!(raw.as_chunks::<3>().0.iter().all(|p| *p == [20, 80, 140]));
    let alpha = pdf
        .get_object(image.dict.get(b"SMask").unwrap().as_reference().unwrap())
        .unwrap()
        .as_stream()
        .unwrap()
        .decompressed_content_with_limit(800)
        .unwrap();
    assert_eq!(alpha, vec![128; 800]);
    let twice = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_ne!(done.output, twice.output);
    assert_eq!(fs::read(first).unwrap(), before[0]);
    assert_eq!(fs::read(second).unwrap(), before[1]);
}
#[test]
fn layout_shared_by_preview_and_writer_covers_grid_fit_fill_stretch_and_alignment() {
    let mut options = ImagePdfOptions {
        paper: PdfPaper::Custom {
            width_mm: 100.,
            height_mm: 100.,
        },
        orientation: PdfOrientation::Portrait,
        margin_mm: 0.,
        gap_mm: 0.,
        columns: 2,
        rows: 2,
        ..Default::default()
    };
    let plan = image_pdf_layout(
        &[(100, 50), (50, 100), (50, 50), (20, 10), (10, 20)],
        &options,
    )
    .unwrap();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].placements.len(), 4);
    assert_eq!(plan[1].placements[0].input_index, 4);
    let p = &plan[0].placements[0];
    assert!((p.width / 2. - p.height).abs() < 0.001);
    assert!(p.y > 0.);
    options.fit = PdfFit::Fill;
    let fill = image_pdf_layout(&[(100, 50)], &options).unwrap();
    assert!(fill[0].placements[0].width > fill[0].placements[0].clip[2]);
    options.fit = PdfFit::Stretch;
    let stretch = image_pdf_layout(&[(100, 50)], &options).unwrap();
    assert_eq!(
        stretch[0].placements[0].width,
        stretch[0].placements[0].height
    );
    options.columns = 1;
    options.rows = 1;
    options.fit = PdfFit::Fit;
    options.alignment = Anchor::TopLeft;
    let top = image_pdf_layout(&[(100, 50)], &options).unwrap();
    assert_eq!(top[0].placements[0].x, 0.);
    assert!(top[0].placements[0].y > 0.);
    options.paper = PdfPaper::Image;
    options.dpi = 100;
    let original = image_pdf_layout(&[(100, 50)], &options).unwrap();
    assert!((original[0].width - 36.).abs() < 0.001 && (original[0].height - 72.).abs() < 0.001);
}
#[test]
fn separate_exports_commit_as_one_collision_safe_folder_and_roll_back_on_failure_or_cancel() {
    let root = tempfile::tempdir().unwrap();
    let first = fixture(root.path(), "one.png", [40, 60, 80, 255]);
    let second = fixture(root.path(), "two.png", [80, 60, 40, 255]);
    let mut req = request(&[first.clone(), second.clone()]);
    req.options.separate = true;
    let done = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert!(done.directory);
    assert_eq!((done.pages, done.files), (2, 2));
    let contents = fs::read_dir(&done.output)
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect::<Vec<_>>();
    assert_eq!(contents.len(), 2);
    assert!(
        contents
            .iter()
            .all(|p| Document::load(p).unwrap().get_pages().len() == 1)
    );
    let again = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
    assert_ne!(done.output, again.output);
    let entries = fs::read_dir(root.path()).unwrap().count();
    fs::write(&second, b"broken").unwrap();
    assert!(images_to_pdf(&req, &Cancellation::default(), &|_| {}).is_err());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), entries);
    let cancel = Cancellation::default();
    req.inputs.pop();
    assert!(matches!(
        images_to_pdf(&req, &cancel, &|p| {
            if p.stage == "validating" {
                cancel.cancel();
            }
        }),
        Err(Error::Cancelled) | Err(Error::Pdf(_))
    ));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), entries);
}
#[test]
fn every_existing_static_format_routes_into_lossless_or_explicit_jpeg_pdfs() {
    let root = tempfile::tempdir().unwrap();
    let png = fixture(root.path(), "base.png", [40, 80, 120, 255]);
    for format in Format::outputs() {
        let done = filewirl_core::convert(
            &filewirl_core::Request {
                protocol: 1,
                input: png.clone(),
                to: format,
                options: Default::default(),
                output_dir: None,
                watermark_input: None,
            },
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap_or_else(|e| panic!("{format:?}: {e}"));
        let mut req = request(&[done.output]);
        req.options.jpeg_quality = Some(85);
        req.inputs[0].rotate = 90;
        let out = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
        assert_eq!(Document::load(out.output).unwrap().get_pages().len(), 1);
    }
}
#[test]
fn invalid_settings_and_source_changes_never_publish_a_pdf() {
    let root = tempfile::tempdir().unwrap();
    let png = fixture(root.path(), "base.png", [1, 2, 3, 255]);
    let mut req = request(std::slice::from_ref(&png));
    req.options.margin_mm = 1000.;
    assert!(images_to_pdf(&req, &Cancellation::default(), &|_| {}).is_err());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    req.options = Default::default();
    let bad = ImagePdfOptions {
        margin_mm: f32::NAN,
        ..Default::default()
    };
    assert!(bad.validate().is_err());
    req.inputs[0].rotate = 45;
    assert!(images_to_pdf(&req, &Cancellation::default(), &|_| {}).is_err());
    req.inputs[0].rotate = 0;
    let result = images_to_pdf(&req, &Cancellation::default(), &|p| {
        if p.stage == "validating" {
            fs::write(&png, b"replaced").unwrap();
        }
    });
    assert!(matches!(result, Err(Error::InputChanged)));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn photos_are_embedded_as_they_are_upright_and_without_their_details() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("photo.jpg");
    image::RgbImage::from_fn(80, 40, |x, _| {
        image::Rgb(if x < 40 { [220, 0, 0] } else { [0, 0, 220] })
    })
    .save(&path)
    .unwrap();
    // A camera note saying "turn me a quarter clockwise".
    let mut bytes = fs::read(&path).unwrap();
    let mut exif = b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0".to_vec();
    exif.extend_from_slice(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    bytes.splice(2..2, exif);
    bytes.extend_from_slice(b"SECRET-TRAILER");
    fs::write(&path, &bytes).unwrap();
    let mut req = request(std::slice::from_ref(&path));
    req.options.paper = PdfPaper::Image;
    req.options.margin_mm = 0.;
    let done = images_to_pdf(&req, &Cancellation::default(), &|_| {}).unwrap();
    let pdf = fs::read(&done.output).unwrap();
    assert!(!pdf.windows(4).any(|w| w == b"Exif"));
    assert!(!pdf.windows(14).any(|w| w == b"SECRET-TRAILER"));
    assert!((pdf.len() as u64) < bytes.len() as u64 + 4096);

    let mut export = filewirl_core::PdfToolRequest::new(
        filewirl_core::PdfToolOperation::PdfToImages,
        vec![done.output],
    );
    export.export = Some(filewirl_core::PdfImageExport {
        format: "png".into(),
        dpi: 96,
        quality: 90,
        pages: vec![],
    });
    let page = filewirl_core::edit_pdfs(&export, &Cancellation::default(), &|_| {}).unwrap();
    let page = image::open(page.output).unwrap().to_rgb8();
    assert!(page.height() > page.width());
    let top = page.get_pixel(page.width() / 2, page.height() / 4).0;
    let bottom = page.get_pixel(page.width() / 2, page.height() * 3 / 4).0;
    assert!(top[0] > 150 && top[2] < 80, "{top:?}");
    assert!(bottom[2] > 150 && bottom[0] < 80, "{bottom:?}");
}

/// Tools for one still picture each say what they left out of a file.
#[test]
fn a_file_with_several_pages_is_named_when_only_its_first_is_used() {
    use filewirl_core::{
        CombineOperation, CombineOptions, CombineRequest, SplitOperation, SplitOptions,
        SplitRequest, combine_images, split_image,
    };
    let root = tempfile::tempdir().unwrap();
    let plain = fixture(root.path(), "plain.png", [10, 20, 30, 255]);
    let pages = root.path().join("scan.tiff");
    let mut file = fs::File::create(&pages).unwrap();
    let mut writer = tiff::encoder::TiffEncoder::new(&mut file).unwrap();
    for shade in [40u8, 200] {
        writer
            .write_image::<tiff::encoder::colortype::Gray8>(8, 8, &[shade; 64])
            .unwrap();
    }
    drop(writer);
    let none = Cancellation::default();
    let inputs = vec![plain, pages.clone()];
    let pdf = images_to_pdf(&request(&inputs), &none, &|_| {}).unwrap();
    let sheet = combine_images(
        &CombineRequest {
            protocol: 1,
            operation: CombineOperation::CombineImages,
            inputs,
            options: CombineOptions::default(),
            output_dir: None,
        },
        &none,
        &|_| {},
    )
    .unwrap();
    for notices in [pdf.notices, sheet.notices] {
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert!(notices[0].starts_with("scan.tiff: ") && notices[0].contains("2 pages"));
    }
    let tiles = split_image(
        &SplitRequest {
            protocol: 1,
            operation: SplitOperation::SplitImage,
            input: pages,
            options: SplitOptions::default(),
            output_dir: None,
        },
        &none,
        &|_| {},
    )
    .unwrap();
    assert!(tiles.notices[0].contains("2 pages"));
}
