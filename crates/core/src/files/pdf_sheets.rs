//! Several PDF pages on each sheet, or a booklet to fold. Each page becomes a
//! drawing placed on a new sheet, so text stays text and nothing is redrawn.
use super::pdf_text::{open, page_text, parse_pages};
use super::{Context, FileToolCompleted, display_name, read_bounded, stem};
use crate::pdf_edit::{forms, page as pages};
use crate::{Cancellation, Error};
use lopdf::content::Operation;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

const POINTS_PER_MM: f64 = 72.0 / 25.4;
const COUNTS: [u8; 6] = [2, 4, 6, 8, 9, 16];

struct Plan {
    /// Pages on one side of a sheet, 1 or more.
    count: usize,
    booklet: bool,
    border: bool,
    /// Space round every page, in points.
    gap: f32,
    /// The sheet's short and long side.
    paper: (f32, f32),
}

fn plan(ctx: &Context) -> Result<Plan, Error> {
    let o = ctx.options();
    let booklet = o.booklet.unwrap_or(false);
    let count = o.per_sheet.unwrap_or(2);
    if !COUNTS.contains(&count) {
        return Err(Error::InvalidOptions(
            "Put 2, 4, 6, 8, 9 or 16 pages on a sheet.".into(),
        ));
    }
    if booklet && count != 2 {
        return Err(Error::InvalidOptions(
            "A booklet has 2 pages on each side of a sheet.".into(),
        ));
    }
    let gap = o.gap_mm.unwrap_or(5.0);
    if !(0.0..=30.0).contains(&gap) {
        return Err(Error::InvalidOptions(
            "Leave 0 to 30 millimetres round each page.".into(),
        ));
    }
    let paper = match o.page.as_deref() {
        None | Some("a4") => (595.28, 841.89),
        Some("a3") => (841.89, 1190.55),
        Some("letter") => (612.0, 792.0),
        Some(_) => {
            return Err(Error::InvalidOptions(
                "Choose A4, A3 or Letter sheets.".into(),
            ));
        }
    };
    Ok(Plan {
        count: count.into(),
        booklet,
        border: o.border.unwrap_or(false),
        gap: (gap * POINTS_PER_MM) as f32,
        paper,
    })
}

/// Which page goes in each place, sheet side by sheet side. `None` is blank.
fn order(total: usize, plan: &Plan) -> Vec<Vec<Option<usize>>> {
    let at = |i: usize| (i < total).then_some(i);
    if !plan.booklet {
        return (0..total)
            .step_by(plan.count)
            .map(|from| (from..from + plan.count).map(at).collect())
            .collect();
    }
    let whole = total.next_multiple_of(4);
    (0..whole / 2)
        .map(|side| {
            let (low, high) = (at(side), at(whole - 1 - side));
            // The outside of a sheet has its last page on the left.
            if side % 2 == 0 {
                vec![high, low]
            } else {
                vec![low, high]
            }
        })
        .collect()
}

/// Columns, rows and the sheet's width and height that show the pages largest.
fn grid(plan: &Plan, (w, h): (f32, f32)) -> (usize, usize, f32, f32) {
    let (short, long) = plan.paper;
    if plan.booklet {
        return (2, 1, long, short);
    }
    let mut best = (0.0, (1, plan.count, short, long));
    for columns in (1..=plan.count).filter(|c| plan.count.is_multiple_of(*c)) {
        let rows = plan.count / columns;
        // Long strips waste paper: 8 pages go 2 by 4, not 1 by 8.
        if columns.max(rows) > 4 {
            continue;
        }
        for (sw, sh) in [(short, long), (long, short)] {
            let scale =
                ((sw / columns as f32 - plan.gap) / w).min((sh / rows as f32 - plan.gap) / h);
            if scale > best.0 + 1e-4 {
                best = (scale, (columns, rows, sw, sh));
            }
        }
    }
    best.1
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let plan = plan(ctx)?;
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("Arranging pages", index, total);
        let bytes = read_bounded(input)?;
        let password = ctx.options().password.as_deref().filter(|p| !p.is_empty());
        let (mut doc, protected) = crate::pdf_tools::parse(&bytes, password)?;
        doc.encryption_state = None;
        let all: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let wanted = parse_pages(ctx.options().pages.as_deref(), all.len() as u32)?;
        if wanted.is_empty() {
            return Err(Error::InvalidInput(format!(
                "{} has no pages.",
                display_name(input)
            )));
        }
        let chosen: Vec<ObjectId> = wanted.iter().map(|n| all[*n as usize - 1]).collect();
        let sides = arrange(&mut doc, &chosen, &plan, ctx.cancel)?;
        let mut out = Vec::new();
        doc.save_to(&mut out).map_err(|_| Error::InvalidOutput)?;
        verify(&bytes, password, &wanted, &out, &sides)?;
        if protected {
            done.notices.push(format!(
                "{}: the copy opens without a password. Use Protect PDF to add one.",
                display_name(input)
            ));
        }
        let name = ctx.name_or(format!(
            "{} {}",
            stem(input),
            if plan.booklet { "booklet" } else { "sheets" }
        ));
        ctx.publish(done, &out, input, "pdf", Some(&name))?;
    }
    if plan.booklet {
        done.notices.push(
            "Print on both sides, flipping on the short edge, then fold the stack in the middle."
                .into(),
        );
    }
    Ok(())
}

/// Replaces the document's pages with sheets of them.
fn arrange(
    doc: &mut Document,
    chosen: &[ObjectId],
    plan: &Plan,
    cancel: &Cancellation,
) -> Result<Vec<Vec<Option<usize>>>, Error> {
    let mut drawings = Vec::with_capacity(chosen.len());
    for &id in chosen {
        cancel.check()?;
        // Filled fields and notes are drawn as they look; links can't follow.
        forms::flatten_page(doc, id, false)?;
        let frame = pages::Frame::of(doc, id);
        let mut content = Vec::new();
        for part in pages::contents(doc, id) {
            if let Ok((_, Object::Stream(stream))) = doc.dereference(&part) {
                let plain = match stream.dict.has(b"Filter") {
                    true => stream.decompressed_content().map_err(|_| {
                        Error::InvalidInput("A page of this PDF can't be read.".into())
                    })?,
                    false => stream.content.clone(),
                };
                content.extend(plain);
                content.push(b'\n');
            }
        }
        let mut dict = dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => pages::reals(&frame.bounds),
            "Resources" => pages::resources(doc, id),
        };
        // Keeps see-through artwork blending as it did on its own page.
        if let Ok(group) = doc.get_dictionary(id).and_then(|d| d.get(b"Group")) {
            dict.set("Group", group.clone());
        }
        let mut stream = Stream::new(dict, content);
        let _ = stream.compress();
        drawings.push((doc.add_object(stream), frame));
    }
    let sides = order(chosen.len(), plan);
    let shape = drawings
        .first()
        .map(|(_, f)| (f.width, f.height))
        .ok_or(Error::InvalidOutput)?;
    let (columns, rows, width, height) = grid(plan, shape);
    let (cell_w, cell_h) = (width / columns as f32, height / rows as f32);
    let parent = doc.new_object_id();
    let mut kids = Vec::with_capacity(sides.len());
    for side in &sides {
        cancel.check()?;
        let mut ops = Vec::new();
        let mut used = Dictionary::new();
        for (place, index) in side.iter().enumerate() {
            let Some(index) = *index else { continue };
            let (id, frame) = &drawings[index];
            let (room_w, room_h) = (cell_w - plan.gap, cell_h - plan.gap);
            let scale = (room_w / frame.width).min(room_h / frame.height);
            let (w, h) = (frame.width * scale, frame.height * scale);
            let x = (place % columns) as f32 * cell_w + (cell_w - w) / 2.0;
            let y = height - (place / columns) as f32 * cell_h - (cell_h + h) / 2.0;
            // Page space to upright: the inverse of the frame's own turn.
            let [a, b, c, d, e, f] = frame.matrix();
            let name = format!("P{index}");
            ops.extend([
                Operation::new("q", vec![]),
                pages::op("cm", &[scale, 0.0, 0.0, scale, x, y]),
                pages::op("cm", &[a, c, b, d, -(a * e + b * f), -(c * e + d * f)]),
                pages::named("Do", name.as_bytes()),
                Operation::new("Q", vec![]),
            ]);
            if plan.border {
                ops.extend([
                    Operation::new("q", vec![]),
                    pages::op("w", &[0.5]),
                    pages::op("G", &[0.55]),
                    pages::op("re", &[x, y, w, h]),
                    Operation::new("S", vec![]),
                    Operation::new("Q", vec![]),
                ]);
            }
            used.set(name, *id);
        }
        let content = pages::encode(ops)?;
        let content = pages::stream(doc, content);
        kids.push(Object::Reference(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => parent, "Contents" => content,
            "MediaBox" => pages::reals(&[0.0, 0.0, width, height]),
            "Resources" => dictionary! {"XObject" => used},
        })));
    }
    let count = kids.len() as i64;
    doc.set_object(
        parent,
        dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => count},
    );
    let language = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"Lang").ok())
        .cloned();
    // Bookmarks, forms and tags describe the old pages, so the copy starts clean.
    let mut catalog = dictionary! {"Type" => "Catalog", "Pages" => parent};
    if let Some(language) = language {
        catalog.set("Lang", language);
    }
    let root = doc.add_object(catalog);
    doc.trailer.set("Root", root);
    doc.prune_objects();
    Ok(sides)
}

/// The result must open with the right number of sheets, each holding the
/// words of its own pages.
fn verify(
    before: &[u8],
    password: Option<&str>,
    wanted: &[u32],
    after: &[u8],
    sides: &[Vec<Option<usize>>],
) -> Result<(), Error> {
    let old = open(before.to_vec(), password)?;
    let new = open(after.to_vec(), None).map_err(|_| Error::InvalidOutput)?;
    if new.pages().len() != sides.len() {
        return Err(Error::InvalidOutput);
    }
    let first = |text: &str| text.split_whitespace().next().map(str::to_owned);
    for (number, side) in (1..).zip(sides).take(8) {
        let read = page_text(&new, number);
        for index in side.iter().flatten() {
            if let Some(word) = first(&page_text(&old, wanted[*index]))
                && !read.is_empty()
                && !read.contains(&word)
            {
                return Err(Error::InvalidOutput);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::run as start;
    use crate::files::tests_support::*;

    fn plan_of(count: usize, booklet: bool) -> Plan {
        Plan {
            count,
            booklet,
            border: false,
            gap: 0.0,
            paper: (595.28, 841.89),
        }
    }

    #[test]
    fn booklet_pages_follow_each_other_once_folded() {
        let sides = order(6, &plan_of(2, true));
        // Two sheets, printed on both sides, with two blanks at the end.
        assert_eq!(
            sides,
            [
                vec![None, Some(0)],
                vec![Some(1), None],
                vec![Some(5), Some(2)],
                vec![Some(3), Some(4)]
            ]
        );
        assert_eq!(
            order(3, &plan_of(2, false)),
            [vec![Some(0), Some(1)], vec![Some(2), None]]
        );
    }

    #[test]
    fn the_sheet_turns_to_show_pages_largest() {
        let a4 = (595.28, 841.89);
        assert_eq!(grid(&plan_of(2, false), a4), (2, 1, 841.89, 595.28));
        assert_eq!(grid(&plan_of(4, false), a4), (2, 2, 595.28, 841.89));
        // Slides are wider than tall: two stack on an upright sheet.
        assert_eq!(
            grid(&plan_of(2, false), (960.0, 540.0)),
            (1, 2, 595.28, 841.89)
        );
    }

    fn sample(dir: &std::path::Path, turn: i64) -> std::path::PathBuf {
        let mut doc = Document::with_version("1.5");
        let parent = doc.new_object_id();
        let font =
            doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
        let kids: Vec<Object> = ["Alpha", "Beta", "Gamma", "Delta", "Epsilon"]
            .iter()
            .map(|word| {
                let content = doc.add_object(Stream::new(
                    dictionary! {},
                    format!("BT /F1 24 Tf 72 700 Td ({word}) Tj ET").into_bytes(),
                ));
                doc.add_object(dictionary! {
                    "Type"=>"Page","Parent"=>parent,"Contents"=>content,"Rotate"=>turn,
                    "MediaBox"=>vec![0.into(),0.into(),595.into(),842.into()],
                    "Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>font}},
                })
                .into()
            })
            .collect();
        doc.set_object(
            parent,
            dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>5},
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>parent});
        doc.trailer.set("Root", root);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        write(dir, "five.pdf", &bytes)
    }

    #[test]
    fn pages_share_sheets_in_order_and_upright() {
        for turn in [0, 90, 180, 270] {
            let dir = tempfile::tempdir().unwrap();
            let input = sample(dir.path(), turn);
            let done = start(&request(
                "pdf-sheets",
                vec![input.clone()],
                FileToolOptions {
                    per_sheet: Some(4),
                    border: Some(true),
                    ..Default::default()
                },
            ))
            .unwrap();
            let out = std::fs::read(&done.outputs[0].path).unwrap();
            let pdf = open(out, None).unwrap();
            assert_eq!(pdf.pages().len(), 2);
            let words = crate::files::pdf_text::page_words(&pdf, 1);
            let place = |w: &str| words.iter().find(|x| x.text == w).unwrap().area;
            let (alpha, beta, gamma) = (place("Alpha"), place("Beta"), place("Gamma"));
            assert!(beta[0] > alpha[0] + 0.3, "{turn}: beside");
            assert!(gamma[1] > alpha[1] + 0.3, "{turn}: below");
            assert!(page_text(&pdf, 2).contains("Epsilon"));
            assert!(!page_text(&pdf, 2).contains("Alpha"));
        }
    }

    #[test]
    fn a_booklet_of_chosen_pages_and_bad_settings() {
        let dir = tempfile::tempdir().unwrap();
        let input = sample(dir.path(), 0);
        let go = |o: FileToolOptions| start(&request("pdf-sheets", vec![input.clone()], o));
        let done = go(FileToolOptions {
            booklet: Some(true),
            pages: Some("1-4".into()),
            ..Default::default()
        })
        .unwrap();
        let pdf = open(std::fs::read(&done.outputs[0].path).unwrap(), None).unwrap();
        assert_eq!(pdf.pages().len(), 2);
        assert!(page_text(&pdf, 1).contains("Delta") && page_text(&pdf, 1).contains("Alpha"));
        assert!(page_text(&pdf, 2).contains("Beta") && page_text(&pdf, 2).contains("Gamma"));
        assert!(done.notices[0].contains("short edge"));
        for bad in [
            FileToolOptions {
                per_sheet: Some(3),
                ..Default::default()
            },
            FileToolOptions {
                gap_mm: Some(31.0),
                ..Default::default()
            },
            FileToolOptions {
                per_sheet: Some(4),
                booklet: Some(true),
                ..Default::default()
            },
            FileToolOptions {
                page: Some("b5".into()),
                ..Default::default()
            },
        ] {
            assert!(go(bad).is_err());
        }
    }
}
