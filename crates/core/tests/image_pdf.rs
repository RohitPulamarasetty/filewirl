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
        .unwrap();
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
