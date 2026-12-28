//! Text recognition: Vision on a Mac, Windows' own recogniser, and Tesseract on
//! Linux. The Linux packages carry a small Tesseract that reads English; an
//! installed one is used first and adds its languages.
//!
//! Nothing leaves the computer. Where no recogniser is present `languages` is
//! empty, and the tool says so instead of running.
use crate::{Cancellation, Error};
use image::RgbImage;
use std::{sync::mpsc, time::Duration};

/// One line of recognised text and where it is: fractions of the picture as
/// `[x, y, width, height]` from its top left corner.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub text: String,
    pub area: [f32; 4],
    /// How sure the recogniser is, 0 to 1. Windows doesn't say.
    pub sure: Option<f32>,
}

/// The languages this computer can recognise, as its recogniser names them.
/// Empty where there is none.
pub fn ocr_languages() -> Vec<String> {
    // Tests can stand in for a computer without a recogniser.
    #[cfg(debug_assertions)]
    if std::env::var_os("FILEWIRL_OCR").is_some_and(|v| v == "off") {
        return Vec::new();
    }
    system::languages()
}

/// Why nothing can be recognised here, for the person to act on.
pub(crate) fn missing() -> Error {
    Error::CodecUnavailable(
        if cfg!(target_os = "macos") {
            "Text recognition isn't available on this Mac."
        } else if cfg!(windows) {
            "Windows has no text recognition installed for your languages. Add one in Settings, Time & language, Language & region: open the language's options and add optical character recognition."
        } else {
            "The text recogniser that comes with Filewirl is missing. Install Filewirl again, or install Tesseract with your package manager, for example `sudo apt install tesseract-ocr`."
        }
        .into(),
    )
}

/// Reads the text in a picture, in reading order.
pub(crate) fn read(
    image: &RgbImage,
    language: Option<&str>,
    cancel: &Cancellation,
) -> Result<Vec<Line>, Error> {
    let known = stoppable(cancel, ocr_languages)?;
    if known.is_empty() {
        return Err(missing());
    }
    let language = language.filter(|l| !l.is_empty() && *l != "auto");
    if let Some(wanted) = language
        && !known.iter().any(|k| k == wanted)
    {
        return Err(Error::InvalidOptions(format!(
            "This computer can't recognise text in “{wanted}”. Choose another language."
        )));
    }
    let mut lines = system::read(image, language, &known, cancel)?;
    lines.retain_mut(|line| {
        line.text = tidy(&line.text);
        for v in &mut line.area {
            *v = v.clamp(0.0, 1.0);
        }
        line.area[2] = line.area[2].min(1.0 - line.area[0]);
        line.area[3] = line.area[3].min(1.0 - line.area[1]);
        !line.text.is_empty() && line.area[2] > 0.0 && line.area[3] > 0.0
    });
    cancel.check()?;
    Ok(lines)
}

/// Runs a system call that can't be interrupted, and stops waiting for it on
/// cancel. The first one after an update can take many seconds while the system
/// loads its recogniser. A call left behind ends with the worker process.
fn stoppable<T: Send + 'static>(
    cancel: &Cancellation,
    call: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Error> {
    cancel.check()?;
    let (done, answer) = mpsc::channel();
    std::thread::Builder::new()
        .name("system-text".into())
        .spawn(move || {
            let _ = done.send(call());
        })?;
    loop {
        match answer.recv_timeout(Duration::from_millis(50)) {
            Ok(value) => return Ok(value),
            Err(mpsc::RecvTimeoutError::Timeout) => cancel.check()?,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Error::InvalidInput(
                    "The system's text recogniser stopped unexpectedly.".into(),
                ));
            }
        }
    }
}

/// Chinese and Japanese are written without spaces; some recognisers put one
/// between every character.
fn tidy(text: &str) -> String {
    let wide = |c: char| matches!(c, '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}' | '\u{20000}'..='\u{3FFFF}');
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars().map(|c| if c.is_control() { ' ' } else { c }) {
        if c == ' ' {
            gap = !out.is_empty();
            continue;
        }
        if gap && !(wide(c) && out.chars().next_back().is_some_and(wide)) {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

#[cfg(target_os = "macos")]
mod system {
    use super::Line;
    use crate::{Cancellation, Error};
    use image::{ExtendedColorType, ImageEncoder, RgbImage};
    use objc2::encode::{Encode, Encoding};
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use std::ffi::{CStr, CString, c_char, c_void};

    type Object = Retained<AnyObject>;

    #[link(name = "Vision", kind = "framework")]
    unsafe extern "C" {}

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Area {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }
    const PAIR: [Encoding; 2] = [Encoding::Double, Encoding::Double];
    // SAFETY: the runtime's spelling of `CGRect`, field for field.
    unsafe impl Encode for Area {
        const ENCODING: Encoding = Encoding::Struct(
            "CGRect",
            &[
                Encoding::Struct("CGPoint", &PAIR),
                Encoding::Struct("CGSize", &PAIR),
            ],
        );
    }

    fn string(text: &str) -> Option<Object> {
        let text = CString::new(text).ok()?;
        // SAFETY: a documented Foundation call with a terminated UTF-8 string.
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    /// # Safety
    /// `text` must be an `NSString`.
    unsafe fn copied(text: &AnyObject) -> String {
        // SAFETY: promised by the caller; the bytes are copied at once.
        unsafe {
            let bytes: *const c_char = msg_send![text, UTF8String];
            if bytes.is_null() {
                return String::new();
            }
            CStr::from_ptr(bytes).to_string_lossy().into_owned()
        }
    }

    fn request() -> Option<Object> {
        // SAFETY: documented Vision calls. Level 0 is the accurate one.
        unsafe {
            let request: Option<Object> = msg_send![class!(VNRecognizeTextRequest), new];
            let request = request?;
            let _: () = msg_send![&*request, setRecognitionLevel: 0isize];
            let _: () = msg_send![&*request, setUsesLanguageCorrection: Bool::YES];
            Some(request)
        }
    }

    pub fn languages() -> Vec<String> {
        static KNOWN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        KNOWN
            .get_or_init(|| {
                autoreleasepool(|_| {
                    let Some(request) = request() else {
                        return Vec::new();
                    };
                    // SAFETY: returns an array of strings, or nil with an error.
                    unsafe {
                        let list: Option<Object> = msg_send![&*request, supportedRecognitionLanguagesAndReturnError: std::ptr::null_mut::<*mut AnyObject>()];
                        let Some(list) = list else {
                            return Vec::new();
                        };
                        let count: usize = msg_send![&*list, count];
                        (0..count)
                            .map(|i| {
                                let item: Object = msg_send![&*list, objectAtIndex: i];
                                copied(&item)
                            })
                            .collect()
                    }
                })
            })
            .clone()
    }

    pub fn read(
        image: &RgbImage,
        language: Option<&str>,
        _: &[String],
        cancel: &Cancellation,
    ) -> Result<Vec<Line>, Error> {
        let (image, language) = (image.clone(), language.map(str::to_owned));
        super::stoppable(cancel, move || recognise(&image, language.as_deref()))?
    }

    fn recognise(image: &RgbImage, language: Option<&str>) -> Result<Vec<Line>, Error> {
        let failed = || Error::InvalidInput("macOS couldn't read the text in this picture.".into());
        // An uncompressed copy is the quickest for ImageIO to open.
        let mut bytes = Vec::new();
        image::codecs::bmp::BmpEncoder::new(&mut bytes).write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgb8,
        )?;
        autoreleasepool(|_| {
            // SAFETY: documented Vision and Foundation calls. `bytes` outlives
            // the copy `dataWithBytes` makes, and every object is retained here.
            unsafe {
                let request = request().ok_or_else(failed)?;
                match language {
                    Some(tag) => {
                        let tag = string(tag).ok_or_else(failed)?;
                        let list: Option<Object> =
                            msg_send![class!(NSArray), arrayWithObject: &*tag];
                        let _: () = msg_send![&*request, setRecognitionLanguages: &*list.ok_or_else(failed)?];
                    }
                    None => {
                        let _: () =
                            msg_send![&*request, setAutomaticallyDetectsLanguage: Bool::YES];
                    }
                }
                let data: Option<Object> = msg_send![class!(NSData), dataWithBytes: bytes.as_ptr().cast::<c_void>(), length: bytes.len()];
                let none: Option<Object> = msg_send![class!(NSDictionary), dictionary];
                let handler: Option<Object> = msg_send![
                    msg_send![class!(VNImageRequestHandler), alloc],
                    initWithData: &*data.ok_or_else(failed)?,
                    options: &*none.ok_or_else(failed)?
                ];
                let all: Option<Object> = msg_send![class!(NSArray), arrayWithObject: &*request];
                let done: Bool = msg_send![
                    &*handler.ok_or_else(failed)?,
                    performRequests: &*all.ok_or_else(failed)?,
                    error: std::ptr::null_mut::<*mut AnyObject>()
                ];
                if !done.as_bool() {
                    return Err(failed());
                }
                let results: Option<Object> = msg_send![&*request, results];
                let Some(results) = results else {
                    return Ok(Vec::new());
                };
                let count: usize = msg_send![&*results, count];
                let mut lines = Vec::with_capacity(count);
                for i in 0..count {
                    let found: Object = msg_send![&*results, objectAtIndex: i];
                    let best: Option<Object> = msg_send![&*found, topCandidates: 1usize];
                    let best: Option<Object> = match &best {
                        Some(list) => msg_send![&**list, firstObject],
                        None => None,
                    };
                    let Some(best) = best else { continue };
                    let text: Option<Object> = msg_send![&*best, string];
                    let sure: f32 = msg_send![&*best, confidence];
                    // Vision measures from the bottom left corner.
                    let area: Area = msg_send![&*found, boundingBox];
                    if let Some(text) = text {
                        lines.push(Line {
                            text: copied(&text),
                            area: [area.x, 1.0 - area.y - area.height, area.width, area.height]
                                .map(|v| v as f32),
                            sure: Some(sure),
                        });
                    }
                }
                Ok(lines)
            }
        })
    }
}

#[cfg(windows)]
mod system {
    use super::Line;
    use crate::{Cancellation, Error};
    use image::RgbImage;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::core::HSTRING;

    pub fn languages() -> Vec<String> {
        let Ok(list) = OcrEngine::AvailableRecognizerLanguages() else {
            return Vec::new();
        };
        (&list)
            .into_iter()
            .filter_map(|language| Some(language.LanguageTag().ok()?.to_string()))
            .collect()
    }

    pub fn read(
        image: &RgbImage,
        language: Option<&str>,
        known: &[String],
        cancel: &Cancellation,
    ) -> Result<Vec<Line>, Error> {
        let (image, language, known) = (image.clone(), language.map(str::to_owned), known.to_vec());
        super::stoppable(cancel, move || {
            recognise(&image, language.as_deref(), &known)
        })?
        .map_err(|_| Error::InvalidInput("Windows couldn't read the text in this picture.".into()))
    }

    fn recognise(
        image: &RgbImage,
        language: Option<&str>,
        known: &[String],
    ) -> windows::core::Result<Vec<Line>> {
        let named = |tag: &str| {
            OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(tag))?)
        };
        let engine = match language {
            Some(tag) => named(tag)?,
            None => {
                OcrEngine::TryCreateFromUserProfileLanguages().or_else(|e| match known.first() {
                    Some(tag) => named(tag),
                    None => Err(e),
                })?
            }
        };
        // Windows refuses pictures over its own limit; a smaller copy reads as well.
        let limit = OcrEngine::MaxImageDimension()?.max(1);
        let longest = image.width().max(image.height());
        let smaller;
        let image = if longest > limit {
            let scale = f64::from(limit) / f64::from(longest);
            let side = |v: u32| ((f64::from(v) * scale) as u32).max(1);
            smaller = image::imageops::resize(
                image,
                side(image.width()),
                side(image.height()),
                image::imageops::FilterType::Triangle,
            );
            &smaller
        } else {
            image
        };
        let (width, height) = image.dimensions();
        let pixels: Vec<u8> = image
            .pixels()
            .flat_map(|p| [p.0[2], p.0[1], p.0[0], 255])
            .collect();
        let writer = DataWriter::new()?;
        writer.WriteBytes(&pixels)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            width as i32,
            height as i32,
        )?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut lines = Vec::new();
        for line in &result.Lines()? {
            let mut edges: Option<[f32; 4]> = None;
            for word in &line.Words()? {
                let r = word.BoundingRect()?;
                let [a, b, c, d] = edges.unwrap_or([f32::MAX, f32::MAX, 0.0, 0.0]);
                edges = Some([
                    a.min(r.X),
                    b.min(r.Y),
                    c.max(r.X + r.Width),
                    d.max(r.Y + r.Height),
                ]);
            }
            let Some([left, top, right, bottom]) = edges else {
                continue;
            };
            let (w, h) = (width as f32, height as f32);
            lines.push(Line {
                text: line.Text()?.to_string(),
                area: [left / w, top / h, (right - left) / w, (bottom - top) / h],
                sure: None,
            });
        }
        Ok(lines)
    }
}

/// Reads Tesseract's table: one row per word, grouped into lines.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn from_table(table: &str, width: u32, height: u32) -> Vec<Line> {
    let mut lines: Vec<(Vec<&str>, Line, [f32; 4], f32)> = Vec::new();
    for row in table.lines().skip(1) {
        let cells: Vec<&str> = row.splitn(12, '\t').collect();
        let (Some(&"5"), Some(word)) = (cells.first(), cells.get(11)) else {
            continue;
        };
        let number = |i: usize| cells[i].trim().parse::<f32>().unwrap_or(-1.0);
        if word.trim().is_empty() || number(8) <= 0.0 || number(9) <= 0.0 {
            continue;
        }
        let place = [
            number(6),
            number(7),
            number(6) + number(8),
            number(7) + number(9),
        ];
        let line = cells[1..5].to_vec();
        match lines.last_mut() {
            Some((which, found, edges, count)) if *which == line => {
                found.text.push(' ');
                found.text.push_str(word);
                *edges = [
                    edges[0].min(place[0]),
                    edges[1].min(place[1]),
                    edges[2].max(place[2]),
                    edges[3].max(place[3]),
                ];
                found.sure = found.sure.map(|s| s + number(10).max(0.0) / 100.0);
                *count += 1.0;
            }
            _ => lines.push((
                line,
                Line {
                    text: (*word).into(),
                    area: [0.0; 4],
                    sure: Some(number(10).max(0.0) / 100.0),
                },
                place,
                1.0,
            )),
        }
    }
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    lines
        .into_iter()
        .map(|(_, mut line, [left, top, right, bottom], count)| {
            line.area = [left / w, top / h, (right - left) / w, (bottom - top) / h];
            line.sure = line.sure.map(|s| s / count);
            line
        })
        .collect()
}

#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use super::Line;
    use crate::{Cancellation, Error};
    use image::{ExtendedColorType, ImageEncoder, RgbImage};
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    /// A Tesseract, where its languages are when they came with it, and which
    /// languages those are.
    struct Program {
        path: PathBuf,
        data: Option<PathBuf>,
        languages: Vec<String>,
    }

    impl Program {
        fn command(&self) -> Command {
            let mut command = Command::new(&self.path);
            if let Some(data) = &self.data {
                command.arg("--tessdata-dir").arg(data);
            }
            command
        }
    }

    /// The Tesseract shipped with Filewirl, with its English model.
    fn bundled() -> Option<(PathBuf, PathBuf)> {
        // Development builds and tests may point at a locally built one.
        #[cfg(debug_assertions)]
        if let Some(dir) = std::env::var_os("FILEWIRL_OCR_ENGINE").map(PathBuf::from) {
            return Some((dir.join("filewirl-ocr"), dir.join("tessdata")));
        }
        let program = std::env::current_exe().ok()?.with_file_name("filewirl-ocr");
        // The packages put programs in `usr/bin` and data in `usr/lib`.
        let data = program
            .parent()?
            .parent()?
            .join("lib/Filewirl Studio/tessdata");
        Some((program, data))
    }

    /// Every usable Tesseract, looked up once: an installed one, which may know
    /// more languages, before Filewirl's own.
    fn programs() -> &'static [Program] {
        static FOUND: OnceLock<Vec<Program>> = OnceLock::new();
        FOUND.get_or_init(|| {
            let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default();
            // Apps started from a desktop launcher don't get the shell's PATH.
            dirs.extend(["/usr/bin", "/usr/local/bin", "/snap/bin"].map(PathBuf::from));
            let installed = dirs
                .into_iter()
                .filter(|d| d.is_absolute())
                .map(|d| d.join("tesseract"))
                .find_map(|path| usable(path, None));
            let own = bundled().and_then(|(path, data)| usable(path, Some(data)));
            installed.into_iter().chain(own).collect()
        })
    }

    /// The program with its languages, when it runs and has any.
    fn usable(path: PathBuf, data: Option<PathBuf>) -> Option<Program> {
        if !path.is_file() || data.as_ref().is_some_and(|d| !d.is_dir()) {
            return None;
        }
        let mut program = Program {
            path,
            data,
            languages: Vec::new(),
        };
        let mut command = program.command();
        command.arg("--list-langs");
        let out = run(command, &[], &Cancellation::default(), 15).ok()?;
        program.languages = out
            .lines()
            .skip(1)
            .map(str::trim)
            .filter(|l| !l.is_empty() && !matches!(*l, "osd" | "equ" | "snum"))
            .map(String::from)
            .collect();
        (!program.languages.is_empty()).then_some(program)
    }

    /// Runs the program with `input`, stopping it on cancel or after a while.
    fn run(
        mut command: Command,
        input: &[u8],
        cancel: &Cancellation,
        seconds: u64,
    ) -> Result<String, Error> {
        let failed =
            || Error::InvalidInput("Tesseract couldn't read the text in this picture.".into());
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // One page at a time keeps the computer usable.
            .env("OMP_THREAD_LIMIT", "2")
            .spawn()?;
        let mut to = child.stdin.take().ok_or_else(failed)?;
        let mut from = child.stdout.take().ok_or_else(failed)?;
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let _ = to.write_all(input);
            });
            let reader = scope.spawn(move || {
                let mut out = Vec::new();
                let _ = (&mut from).take(64 * 1024 * 1024).read_to_end(&mut out);
                out
            });
            let started = Instant::now();
            let good = loop {
                match child.try_wait()? {
                    Some(status) if crate::ran_out_of_memory(status) => {
                        return Err(Error::OutOfMemory);
                    }
                    Some(status) => break status.success(),
                    None if cancel.check().is_err()
                        || started.elapsed() > Duration::from_secs(seconds) =>
                    {
                        let _ = child.kill();
                        let _ = child.wait();
                        break false;
                    }
                    None => std::thread::sleep(Duration::from_millis(15)),
                }
            };
            cancel.check()?;
            let out = reader.join().map_err(|_| failed())?;
            if !good {
                return Err(failed());
            }
            Ok(String::from_utf8_lossy(&out).into_owned())
        })
    }

    pub fn languages() -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for language in programs().iter().flat_map(|p| &p.languages) {
            if !all.contains(language) {
                all.push(language.clone());
            }
        }
        all
    }

    pub fn read(
        image: &RgbImage,
        language: Option<&str>,
        known: &[String],
        cancel: &Cancellation,
    ) -> Result<Vec<Line>, Error> {
        let usual = known
            .iter()
            .find(|l| *l == "eng")
            .or(known.first())
            .map(String::as_str)
            .unwrap_or("eng");
        let language = language.unwrap_or(usual);
        let program = programs()
            .iter()
            .find(|p| p.languages.iter().any(|l| l == language))
            .ok_or_else(super::missing)?;
        let mut bytes = Vec::new();
        image::codecs::bmp::BmpEncoder::new(&mut bytes).write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgb8,
        )?;
        let mut command = program.command();
        // A setting instead of the "tsv" configuration file, which Filewirl's
        // own Tesseract doesn't carry.
        command.args(["stdin", "stdout", "-l", language]);
        command.args(["-c", "tessedit_create_tsv=1"]);
        let table = run(command, &bytes, cancel, 300)?;
        Ok(super::from_table(&table, image.width(), image.height()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stuck_system_call_does_not_hold_up_cancel() {
        let cancel = std::sync::Arc::new(Cancellation::default());
        let (release, held) = mpsc::channel::<()>();
        let presses_stop = std::sync::Arc::clone(&cancel);
        let stop = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            presses_stop.cancel();
        });
        let begun = std::time::Instant::now();
        let result = stoppable(&cancel, move || {
            let _ = held.recv_timeout(Duration::from_secs(20));
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(begun.elapsed() < Duration::from_secs(5));
        drop(release);
        stop.join().unwrap();
        assert_eq!(stoppable(&Cancellation::default(), || 7).unwrap(), 7);
    }

    #[test]
    fn spaces_are_kept_between_words_and_dropped_between_characters() {
        assert_eq!(tidy("  two \u{7}  words "), "two words");
        assert_eq!(tidy("日 本 語 の PDF です"), "日本語の PDF です");
    }

    #[test]
    fn a_table_of_words_becomes_lines() {
        let table = "level\tpage\tblock\tpar\tline\tword\tleft\ttop\twidth\theight\tconf\ttext\n\
            4\t1\t1\t1\t1\t0\t10\t20\t80\t10\t-1\t\n\
            5\t1\t1\t1\t1\t1\t10\t20\t30\t10\t90\tHello\n\
            5\t1\t1\t1\t1\t2\t50\t18\t40\t12\t70\tthere\n\
            5\t1\t1\t1\t2\t1\t10\t60\t20\t10\t95\tNext\n";
        let lines = from_table(table, 100, 100);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Hello there");
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        assert!(
            near(lines[0].area, [0.1, 0.18, 0.8, 0.12]),
            "{:?}",
            lines[0]
        );
        assert!((lines[0].sure.unwrap() - 0.8).abs() < 1e-4);
        assert_eq!(lines[1].text, "Next");
    }
}
