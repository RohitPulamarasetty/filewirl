//! Make a PDF fit a size: try the lossless repack, then steps of picture
//! quality from best to smallest, and keep the first result that fits. Uses
//! only the public PDF tools, so pages, text and fonts are treated exactly as
//! Compress PDF treats them.
use super::{Context, FileToolCompleted, display_name, stem};
use crate::{
    Error, PdfImageQuality, PdfPageRun, PdfToolOperation, PdfToolRequest, edit_pdfs, inspect_pdfs,
};

/// Picture quality and longest side, from lightest to strongest.
const STEPS: [(u8, u32); 6] = [
    (85, 3000),
    (70, 2000),
    (50, 1400),
    (40, 1100),
    (30, 800),
    (20, 600),
];
const DEFAULT_MINIMUM: u8 = 30;

fn kilobytes(bytes: u64) -> String {
    format!("{} KB", bytes.div_ceil(1000))
}

pub(crate) fn run(ctx: &Context, done: &mut FileToolCompleted) -> Result<(), Error> {
    let o = ctx.options();
    let target = o
        .target_bytes
        .filter(|t| *t > 0)
        .ok_or_else(|| Error::InvalidOptions("Choose the size the PDF must fit.".into()))?;
    let minimum = o.min_quality.unwrap_or(DEFAULT_MINIMUM);
    if !(20..=95).contains(&minimum) {
        return Err(Error::InvalidOptions(
            "The lowest picture quality is 20 to 95.".into(),
        ));
    }
    let passwords: Vec<String> = o.password.iter().cloned().collect();
    let total = ctx.inputs().len();
    for (index, input) in ctx.inputs().iter().enumerate() {
        ctx.cancel.check()?;
        ctx.step("compressing", index, total);
        let mut inspect = PdfToolRequest::new(PdfToolOperation::PdfInspect, vec![input.clone()]);
        inspect.passwords = passwords.clone();
        let pages = inspect_pdfs(&inspect, ctx.cancel)?
            .documents
            .first()
            .map(|d| d.pages)
            .filter(|p| *p > 0)
            .ok_or(Error::InvalidOutput)?;
        let scratch = tempfile::tempdir()?;
        let steps = std::iter::once(None).chain(
            STEPS
                .iter()
                .filter(|(quality, _)| *quality >= minimum)
                .map(|&(quality, max_edge)| Some(PdfImageQuality { quality, max_edge })),
        );
        let mut smallest = u64::MAX;
        let mut fitted = None;
        for (step, images) in steps.enumerate() {
            ctx.cancel.check()?;
            let mut request =
                PdfToolRequest::new(PdfToolOperation::PdfOrganize, vec![input.clone()]);
            request.passwords = passwords.clone();
            request.pages = vec![PdfPageRun(0, 1, pages, 0)];
            request.output_dir = Some(scratch.path().to_path_buf());
            request.options.repack = true;
            request.options.images = images;
            request.options.name = Some(format!("step{step}"));
            let written = edit_pdfs(&request, ctx.cancel, &|_| {})?;
            smallest = smallest.min(written.bytes);
            if written.bytes <= target {
                fitted = Some((written, images));
                break;
            }
        }
        let Some((written, images)) = fitted else {
            return Err(Error::InvalidInput(format!(
                "{} can't be made to fit {}: the smallest result allowed was {}. Allow a lower picture quality or a larger size. Text and fonts are never removed to save space.",
                display_name(input),
                kilobytes(target),
                kilobytes(smallest)
            )));
        };
        let bytes = std::fs::read(&written.output)?;
        let name = o
            .name
            .clone()
            .filter(|_| total == 1)
            .unwrap_or_else(|| format!("{}-compressed", stem(input)));
        ctx.publish(done, &bytes, input, "pdf", Some(&name))?;
        for note in &written.notes {
            done.notices
                .push(format!("{}: {note}", display_name(input)));
        }
        done.notices.push(match images {
            None => format!(
                "{}: {} with every picture unchanged.",
                display_name(input),
                kilobytes(written.bytes)
            ),
            Some(q) => format!(
                "{}: {} with pictures re-saved at quality {}, at most {} pixels.",
                display_name(input),
                kilobytes(written.bytes),
                q.quality,
                q.max_edge
            ),
        });
    }
    ctx.step("compressing", total, total);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::{request, run, write};

    /// A one-page PDF holding one large noisy JPEG.
    fn picture_pdf(dir: &std::path::Path) -> std::path::PathBuf {
        let (w, h) = (1200u32, 900u32);
        let image = image::RgbImage::from_fn(w, h, |x, y| {
            let n = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761);
            image::Rgb([(n >> 24) as u8, (x % 256) as u8, (y % 256) as u8])
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode_image(&image)
            .unwrap();
        let content = b"q 600 0 0 450 0 0 cm /I Do Q";
        let objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 450] /Resources << /XObject << /I 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
            [
                format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpeg.len()).into_bytes(),
                jpeg,
                b"\nendstream".to_vec(),
            ]
            .concat(),
            [
                format!("<< /Length {} >>\nstream\n", content.len()).into_bytes(),
                content.to_vec(),
                b"\nendstream".to_vec(),
            ]
            .concat(),
        ];
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend(format!("{} 0 obj\n", i + 1).bytes());
            pdf.extend(object);
            pdf.extend(b"\nendobj\n");
        }
        let xref = pdf.len();
        pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for offset in offsets {
            pdf.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        pdf.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .bytes(),
        );
        write(dir, "scan.pdf", &pdf)
    }

    #[test]
    fn fits_a_size_and_says_when_it_cannot() {
        let dir = tempfile::tempdir().unwrap();
        let input = picture_pdf(dir.path());
        let original = std::fs::read(&input).unwrap();
        let options = |target| FileToolOptions {
            target_bytes: Some(target),
            ..Default::default()
        };
        let target = original.len() as u64 / 3;
        let done = run(&request(
            "pdf-target-size",
            vec![input.clone()],
            options(target),
        ))
        .unwrap();
        let out = &done.outputs[0].path;
        assert!(std::fs::metadata(out).unwrap().len() <= target);
        let inspect = PdfToolRequest::new(PdfToolOperation::PdfInspect, vec![out.clone()]);
        let found = inspect_pdfs(&inspect, &Default::default()).unwrap();
        assert_eq!(found.documents[0].pages, 1);
        assert!(done.notices[0].contains("quality"), "{:?}", done.notices);

        let count = std::fs::read_dir(dir.path()).unwrap().count();
        let refused = run(&request(
            "pdf-target-size",
            vec![input.clone()],
            options(500),
        ));
        assert!(
            refused
                .unwrap_err()
                .to_string()
                .contains("can't be made to fit")
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), count);
        assert_eq!(std::fs::read(&input).unwrap(), original);
    }
}
