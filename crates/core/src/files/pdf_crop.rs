//! Crop PDF pages by trimming margins, by setting each page's visible area
//! (`CropBox`). Page content is not rewritten, so cropped-away content stays
//! in the file: this is a viewing crop, never a way to remove sensitive data.
use super::pdf_text::parse_pages;
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::Error;
use lopdf::{Dictionary, Document, Object, ObjectId};

const POINTS_PER_MM: f64 = 72.0 / 25.4;
/// A cropped page can't be smaller than this on either side, in points.
const MIN_SIDE: f64 = 14.0;

/// Margins to trim in millimetres as seen on the page: top, right, bottom, left.
fn margins(ctx: &Context) -> Result<[f64; 4], Error> {
    let given = ctx
        .options()
        .margins
        .as_deref()
        .ok_or_else(|| Error::InvalidOptions("Enter the margins to trim.".into()))?;
    let [top, right, bottom, left] = <[f64; 4]>::try_from(given).map_err(|_| {
        Error::InvalidOptions("Give four margins: top, right, bottom and left.".into())
    })?;
    let all = [top, right, bottom, left];
    if all
        .iter()
        .any(|m| !m.is_finite() || *m < 0.0 || *m > 2000.0)
    {
        return Err(Error::InvalidOptions(
            "Margins are 0 to 2000 millimetres.".into(),
        ));
    }
    if all.iter().all(|m| *m == 0.0) {
        return Err(Error::InvalidOptions(
            "Enter a margin to trim from at least one side.".into(),
        ));
    }
    Ok(all)
}

/// A page attribute, looking up through the page tree when the page has none.
fn inherited(doc: &Document, mut id: ObjectId, key: &[u8]) -> Option<Object> {
    for _ in 0..32 {
        let dict = doc.get_object(id).ok()?.as_dict().ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(doc.dereference(value).ok()?.1.clone());
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn rectangle(object: &Object, doc: &Document) -> Option<[f64; 4]> {
    let array = object.as_array().ok()?;
    if array.len() != 4 {
        return None;
    }
    let mut out = [0.0; 4];
    for (slot, value) in out.iter_mut().zip(array) {
        let value = doc.dereference(value).ok()?.1;
        *slot = match value {
            Object::Integer(i) => *i as f64,
            Object::Real(r) => *r,
            _ => return None,
        };
    }
    // Corners may be given in any order.
    Some([
        out[0].min(out[2]),
        out[1].min(out[3]),
        out[0].max(out[2]),
        out[1].max(out[3]),
    ])
}

/// Inset `[llx, lly, urx, ury]` by margins measured on the page as displayed
/// (`rotate` clockwise degrees).
fn inset(visible: [f64; 4], margins_mm: [f64; 4], rotate: i64) -> [f64; 4] {
    let [top, right, bottom, left] = margins_mm.map(|m| m * POINTS_PER_MM);
    // Margins for the unrotated page: left, bottom, right, top of the box.
    // Turned clockwise by 90°, the box's left edge is shown on top and its
    // bottom edge on the left; by 270° its left edge is shown at the bottom
    // and its top edge on the left.
    let (l, b, r, t) = match rotate.rem_euclid(360) {
        90 => (top, left, bottom, right),
        180 => (right, top, left, bottom),
        270 => (bottom, right, top, left),
        _ => (left, bottom, right, top),
    };
    [
        visible[0] + l,
        visible[1] + b,
        visible[2] - r,
        visible[3] - t,
    ]
}

pub(crate) fn crop(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let margins = margins(ctx)?;
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Cropping", index, total);
        let bytes = read_bounded(input)?;
        let mut doc = Document::load_mem(&bytes).map_err(|_| {
            Error::InvalidInput(format!("{} isn't a readable PDF.", display_name(input)))
        })?;
        if doc.is_encrypted() || doc.was_encrypted() {
            return Err(Error::PasswordRequired(
                "Unlock this PDF first, then crop it.".into(),
            ));
        }
        let pages = doc.get_pages();
        let wanted = parse_pages(ctx.options().pages.as_deref(), pages.len() as u32)?;
        let mut changed: Vec<(u32, [f64; 4])> = Vec::new();
        for number in &wanted {
            ctx.cancel.check()?;
            let id = pages[number];
            let visible = inherited(&doc, id, b"CropBox")
                .or_else(|| inherited(&doc, id, b"MediaBox"))
                .and_then(|o| rectangle(&o, &doc))
                .ok_or_else(|| {
                    Error::InvalidInput(format!("Page {number} has no readable page size."))
                })?;
            let rotate = match inherited(&doc, id, b"Rotate") {
                Some(Object::Integer(r)) => r,
                _ => 0,
            };
            let next = inset(visible, margins, rotate);
            if next[2] - next[0] < MIN_SIDE || next[3] - next[1] < MIN_SIDE {
                return Err(Error::InvalidOptions(format!(
                    "Those margins leave nothing of page {number}. Trim less."
                )));
            }
            changed.push((*number, next));
        }
        for (number, rect) in &changed {
            let dict: &mut Dictionary = doc
                .get_object_mut(pages[number])
                .and_then(Object::as_dict_mut)
                .map_err(|_| Error::InvalidOutput)?;
            dict.set(
                "CropBox",
                Object::Array(rect.iter().map(|v| Object::Real(*v)).collect()),
            );
        }
        let mut out = Vec::new();
        doc.save_to(&mut out).map_err(|_| Error::InvalidOutput)?;
        // The result must reopen with the same pages and the new boxes.
        let check = Document::load_mem(&out).map_err(|_| Error::InvalidOutput)?;
        let check_pages = check.get_pages();
        if check_pages.len() != pages.len() {
            return Err(Error::InvalidOutput);
        }
        for (number, rect) in &changed {
            let got = inherited(&check, check_pages[number], b"CropBox")
                .and_then(|o| rectangle(&o, &check))
                .ok_or(Error::InvalidOutput)?;
            if got.iter().zip(rect).any(|(a, b)| (a - b).abs() > 0.01) {
                return Err(Error::InvalidOutput);
            }
        }
        let name = ctx
            .options()
            .name
            .clone()
            .filter(|_| total == 1)
            .unwrap_or_else(|| format!("{} cropped", stem(input)));
        ctx.publish(done, &out, input, "pdf", Some(&name))?;
    }
    done.notices.push(
        "Cropping hides the trimmed margins but does not delete what is in them. Don't use it to remove private content."
            .into(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;
    use lopdf::dictionary;

    /// Two pages: A4 as drawn, and the same size rotated a quarter turn.
    fn sample(dir: &std::path::Path) -> std::path::PathBuf {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font =
            doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
        let mut kids = Vec::new();
        for rotate in [0, 90] {
            let content = doc.add_object(lopdf::Stream::new(
                dictionary! {},
                b"BT /F1 24 Tf 72 700 Td (Cropped page) Tj ET".to_vec(),
            ));
            let page = doc.add_object(dictionary! {
                "Type"=>"Page","Parent"=>pages_id,"Contents"=>content,"Rotate"=>rotate,
                "MediaBox"=>vec![0.into(),0.into(),595.into(),842.into()],
                "Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>font}},
            });
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>2}),
        );
        let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages_id});
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        write(dir, "paper.pdf", &bytes)
    }

    fn options(margins: Vec<f64>, pages: Option<&str>) -> FileToolOptions {
        FileToolOptions {
            margins: Some(margins),
            pages: pages.map(String::from),
            ..Default::default()
        }
    }

    fn visible(path: &std::path::Path, page: usize) -> (f32, f32) {
        let pdf = super::super::pdf_text::open(std::fs::read(path).unwrap(), None).unwrap();
        pdf.pages()[page].render_dimensions()
    }

    #[test]
    fn trims_the_margins_as_seen_including_rotated_pages() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = sample(dir.path());
        let original = std::fs::read(&pdf).unwrap();
        // 25.4 mm is exactly one inch (72 pt) on the chosen sides.
        let done = run(&request(
            "pdf-crop",
            vec![pdf.clone()],
            options(vec![25.4, 0.0, 0.0, 50.8], None),
        ))
        .unwrap();
        let out = &done.outputs[0].path;
        assert_eq!(out.file_name().unwrap(), "paper cropped.pdf");
        // Upright page: 595 - 144 wide, 842 - 72 high.
        let (w, h) = visible(out, 0);
        assert!(
            (w - 451.0).abs() < 0.5 && (h - 770.0).abs() < 0.5,
            "{w}×{h}"
        );
        // Rotated page shows 842 across and 595 down: the same trims remove
        // 144 from the displayed width and 72 from the displayed height.
        let (w, h) = visible(out, 1);
        assert!(
            (w - 698.0).abs() < 0.5 && (h - 523.0).abs() < 0.5,
            "{w}×{h}"
        );
        // Which edges moved: upright, top trims the high-y edge and left the
        // low-x edge; a page turned 90° clockwise shows its left edge on top
        // and its bottom edge on the left.
        let check = Document::load_mem(&std::fs::read(out).unwrap()).unwrap();
        let ids = check.get_pages();
        let boxes: Vec<[f64; 4]> = [1, 2]
            .iter()
            .map(|n| rectangle(&inherited(&check, ids[n], b"CropBox").unwrap(), &check).unwrap())
            .collect();
        let near = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.1);
        assert!(near(boxes[0], [144.0, 0.0, 595.0, 770.0]), "{:?}", boxes[0]);
        assert!(
            near(boxes[1], [72.0, 144.0, 595.0, 842.0]),
            "{:?}",
            boxes[1]
        );
        assert!(done.notices.iter().any(|n| n.contains("does not delete")));
        assert_eq!(std::fs::read(&pdf).unwrap(), original);
    }

    #[test]
    fn every_rotation_moves_the_edge_that_is_shown() {
        // One inch from the top only: which edge of the unrotated box moves.
        let top = [25.4, 0.0, 0.0, 0.0];
        let page = [0.0, 0.0, 300.0, 500.0];
        let moved = |rotate| {
            let out = inset(page, top, rotate);
            let edge = out
                .iter()
                .zip(page)
                .position(|(a, b)| (a - b).abs() > 1.0)
                .unwrap();
            (edge, (out[edge] - page[edge]).round())
        };
        assert_eq!(moved(0), (3, -72.0), "upper edge");
        assert_eq!(moved(90), (0, 72.0), "left edge is on top");
        assert_eq!(moved(180), (1, 72.0), "lower edge is on top");
        assert_eq!(moved(270), (2, -72.0), "right edge is on top");
        assert_eq!(moved(-90), moved(270));
    }

    #[test]
    fn only_selected_pages_and_impossible_trims_are_handled() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = sample(dir.path());
        let done = run(&request(
            "pdf-crop",
            vec![pdf.clone()],
            options(vec![10.0, 10.0, 10.0, 10.0], Some("2")),
        ))
        .unwrap();
        let out = &done.outputs[0].path;
        let (w, h) = visible(out, 0);
        assert!(
            (w - 595.0).abs() < 0.5 && (h - 842.0).abs() < 0.5,
            "page 1 untouched: {w}×{h}"
        );
        let (w, _) = visible(out, 1);
        assert!(w < 842.0 - 50.0);
        for bad in [
            vec![0.0; 4],
            vec![1.0, 2.0],
            vec![-1.0, 0.0, 0.0, 0.0],
            vec![300.0, 0.0, 300.0, 0.0],
        ] {
            assert!(
                run(&request(
                    "pdf-crop",
                    vec![pdf.clone()],
                    options(bad.clone(), None)
                ))
                .is_err(),
                "{bad:?}"
            );
        }
        assert!(
            run(&request(
                "pdf-crop",
                vec![pdf],
                options(vec![5.0; 4], Some("9"))
            ))
            .is_err()
        );
        // Nothing was written for refused requests.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
    }
}
