//! Reading and writing SRT, WebVTT and ASS/SSA subtitle text, and moving
//! their times. No engine or library is involved.
//!
//! Saving in the source's own format keeps what the format carries (ASS styles
//! and effects, WebVTT cue settings and notes); only the times change. Saving
//! in another format keeps the words, line breaks and bold, italic and
//! underline, and says what was left behind.
use crate::Error;

/// Largest subtitle file read. A long film's subtitles are under 1 MB.
pub(crate) const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_CUES: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Srt,
    Vtt,
    Ass,
}
impl Format {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Ass => "ass",
        }
    }
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "srt" => Some(Format::Srt),
            "vtt" => Some(Format::Vtt),
            "ass" | "ssa" => Some(Format::Ass),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cue {
    /// Milliseconds.
    pub start: i64,
    pub end: i64,
    /// As written in the source format.
    pub text: String,
    /// WebVTT cue identifier.
    pub id: String,
    /// WebVTT position settings after the end time.
    pub settings: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Subtitles {
    pub format: Format,
    pub cues: Vec<Cue>,
    /// WebVTT `STYLE`, `REGION` and `NOTE` blocks before the first cue.
    header: Vec<String>,
    /// The whole ASS source, so that saving as ASS changes only the times.
    source: String,
}

fn unreadable(line: usize) -> Error {
    Error::InvalidInput(format!(
        "Line {line} of the subtitles has a time Filewirl can't read, so nothing was saved."
    ))
}

/// `[H:]MM:SS.mmm`, with a comma or a point before the fraction.
fn time(text: &str) -> Option<i64> {
    let text = text.trim();
    let (clock, fraction) = text.split_once([',', '.'])?;
    if fraction.is_empty() || fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = fraction.parse::<i64>().ok()? * 10i64.pow(3 - fraction.len() as u32);
    let parts: Vec<&str> = clock.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    let mut seconds = 0i64;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || part.len() > 4 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value: i64 = part.parse().ok()?;
        if i > 0 && value > 59 {
            return None;
        }
        seconds = seconds * 60 + value;
    }
    Some(seconds * 1000 + millis)
}

/// `start --> end settings`.
fn timing(line: &str) -> Option<(i64, i64, String)> {
    let (start, rest) = line.split_once("-->")?;
    let rest = rest.trim_start();
    let (end, settings) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
    let (start, end) = (time(start)?, time(end)?);
    (end >= start).then(|| (start, end, settings.trim().to_string()))
}

pub(crate) fn parse(text: &str, format: Format) -> Result<Subtitles, Error> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    if text.contains('\0') {
        return Err(Error::InvalidInput(
            "This isn't a text subtitle file.".into(),
        ));
    }
    let mut out = Subtitles {
        format,
        cues: Vec::new(),
        header: Vec::new(),
        source: String::new(),
    };
    match format {
        Format::Srt => parse_srt(&text, &mut out)?,
        Format::Vtt => parse_vtt(&text, &mut out)?,
        Format::Ass => {
            parse_ass(&text, &mut out)?;
            out.source = text;
        }
    }
    if out.cues.is_empty() {
        return Err(Error::InvalidInput(
            "No subtitles were found in the file. It may be damaged or in another format.".into(),
        ));
    }
    if out.cues.len() > MAX_CUES {
        return Err(Error::InvalidInput(format!(
            "The file has more than {MAX_CUES} subtitles."
        )));
    }
    Ok(out)
}

fn parse_srt(text: &str, out: &mut Subtitles) -> Result<(), Error> {
    let lines: Vec<&str> = text.lines().collect();
    let is_number = |l: &str| !l.trim().is_empty() && l.trim().bytes().all(|b| b.is_ascii_digit());
    let timings: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].contains("-->"))
        .collect();
    for (n, &at) in timings.iter().enumerate() {
        let (start, end, _) = timing(lines[at]).ok_or_else(|| unreadable(at + 1))?;
        let mut stop = timings.get(n + 1).copied().unwrap_or(lines.len());
        // The next cue's number sits just above its time.
        if stop < lines.len() && stop > at + 1 && is_number(lines[stop - 1]) {
            stop -= 1;
        }
        let body: Vec<&str> = lines[at + 1..stop]
            .iter()
            .map(|l| l.trim_end())
            .filter(|l| !l.is_empty())
            .collect();
        out.cues.push(Cue {
            start,
            end,
            text: body.join("\n"),
            id: String::new(),
            settings: String::new(),
        });
    }
    Ok(())
}

fn parse_vtt(text: &str, out: &mut Subtitles) -> Result<(), Error> {
    if !text.starts_with("WEBVTT") {
        return Err(Error::InvalidInput(
            "A WebVTT file starts with WEBVTT; this one doesn't.".into(),
        ));
    }
    let mut line = 1;
    for (index, block) in text.split("\n\n").enumerate() {
        let first_line = line;
        line += block.matches('\n').count() + 2;
        let block = block.trim_matches('\n');
        if index == 0 || block.is_empty() {
            continue;
        }
        let lines: Vec<&str> = block.lines().collect();
        let Some(at) = lines.iter().take(2).position(|l| l.contains("-->")) else {
            let kind = lines[0].split_whitespace().next().unwrap_or_default();
            if matches!(kind, "NOTE" | "STYLE" | "REGION") {
                if out.cues.is_empty() {
                    out.header.push(block.to_string());
                }
                continue;
            }
            return Err(unreadable(first_line));
        };
        let (start, end, settings) =
            timing(lines[at]).ok_or_else(|| unreadable(first_line + at))?;
        out.cues.push(Cue {
            start,
            end,
            text: lines[at + 1..].join("\n"),
            id: if at == 1 {
                lines[0].into()
            } else {
                String::new()
            },
            settings,
        });
    }
    Ok(())
}

/// The position of the start, end and text fields in an ASS events line.
fn ass_fields(format_line: &str) -> Option<(usize, usize, usize)> {
    let names: Vec<String> = format_line
        .split(',')
        .map(|n| n.trim().to_ascii_lowercase())
        .collect();
    let at = |name: &str| names.iter().position(|n| n == name);
    let (start, end, text) = (at("start")?, at("end")?, at("text")?);
    // Text is last because it may itself hold commas.
    (text == names.len() - 1).then_some((start, end, text))
}

fn parse_ass(text: &str, out: &mut Subtitles) -> Result<(), Error> {
    let mut events = false;
    let mut fields = None;
    for (number, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if line.starts_with('[') {
            events = line.trim_end().eq_ignore_ascii_case("[events]");
        } else if events && let Some(rest) = line.strip_prefix("Format:") {
            fields = ass_fields(rest);
        } else if events && let Some(rest) = line.strip_prefix("Dialogue:") {
            let (start_at, end_at, text_at) = fields.ok_or_else(|| unreadable(number + 1))?;
            let parts: Vec<&str> = rest.trim_start().splitn(text_at + 1, ',').collect();
            if parts.len() != text_at + 1 {
                return Err(unreadable(number + 1));
            }
            let start = time(parts[start_at]).ok_or_else(|| unreadable(number + 1))?;
            let end = time(parts[end_at]).ok_or_else(|| unreadable(number + 1))?;
            if end < start {
                return Err(unreadable(number + 1));
            }
            out.cues.push(Cue {
                start,
                end,
                text: parts[text_at].to_string(),
                id: String::new(),
                settings: String::new(),
            });
        }
    }
    // Events may be listed in any order.
    out.cues.sort_by_key(|c| (c.start, c.end));
    Ok(())
}

impl Subtitles {
    /// Move every time by `seconds`. Subtitles that would end before the
    /// start are removed and those that would begin before it start at zero.
    /// Returns how many were removed.
    pub(crate) fn shift(&mut self, seconds: f64) -> Result<usize, Error> {
        let by = (seconds * 1000.0).round() as i64;
        if by == 0 {
            return Ok(0);
        }
        let before = self.cues.len();
        self.cues.retain(|c| c.end + by > 0);
        for cue in &mut self.cues {
            cue.start = (cue.start + by).max(0);
            cue.end += by;
        }
        if self.format == Format::Ass {
            self.source = shift_ass(&self.source, by);
        }
        if self.cues.is_empty() {
            return Err(Error::InvalidOptions(
                "Moving the times that far back would remove every subtitle.".into(),
            ));
        }
        Ok(before - self.cues.len())
    }

    /// Write as `format`. The second value is what could not be carried over.
    pub(crate) fn write(&self, format: Format) -> (String, Option<&'static str>) {
        if format == Format::Ass && self.format == Format::Ass {
            return (self.source.clone(), None);
        }
        let same = format == self.format;
        let lost = match (self.format, format) {
            (Format::Ass, Format::Srt | Format::Vtt) => Some(
                "ASS styles, positions and effects were left behind; words, line breaks, bold, italic and underline were kept.",
            ),
            (Format::Vtt, Format::Srt | Format::Ass)
                if !self.header.is_empty() || self.cues.iter().any(|c| !c.settings.is_empty()) =>
            {
                Some("WebVTT positions, styles and notes were left behind.")
            }
            _ => None,
        };
        let text = |cue: &Cue| {
            if same {
                cue.text.clone()
            } else {
                from_plain(&plain(&cue.text, self.format), format)
            }
        };
        let mut out = String::new();
        match format {
            Format::Srt => {
                for (i, cue) in self.cues.iter().enumerate() {
                    out.push_str(&format!(
                        "{}\n{} --> {}\n{}\n\n",
                        i + 1,
                        clock(cue.start, ','),
                        clock(cue.end, ','),
                        text(cue)
                    ));
                }
            }
            Format::Vtt => {
                out.push_str("WEBVTT\n\n");
                for block in &self.header {
                    out.push_str(block);
                    out.push_str("\n\n");
                }
                for cue in &self.cues {
                    if !cue.id.is_empty() {
                        out.push_str(&cue.id);
                        out.push('\n');
                    }
                    out.push_str(&format!(
                        "{} --> {}",
                        clock(cue.start, '.'),
                        clock(cue.end, '.')
                    ));
                    if !cue.settings.is_empty() {
                        out.push(' ');
                        out.push_str(&cue.settings);
                    }
                    out.push_str(&format!("\n{}\n\n", text(cue)));
                }
            }
            Format::Ass => {
                out.push_str(ASS_HEADER);
                for cue in &self.cues {
                    out.push_str(&format!(
                        "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                        ass_clock(cue.start),
                        ass_clock(cue.end),
                        text(cue)
                    ));
                }
            }
        }
        (out, lost)
    }
}

const ASS_HEADER: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 384\nPlayResY: 288\nWrapStyle: 0\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,16,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,1,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";

fn clock(ms: i64, separator: char) -> String {
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

fn ass_clock(ms: i64) -> String {
    let cs = (ms + 5) / 10;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360_000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}

/// Rewrite the two times of every event line, leaving all else as it was.
fn shift_ass(source: &str, by: i64) -> String {
    let mut events = false;
    let mut fields = None;
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let trimmed = body.trim_start();
        if trimmed.starts_with('[') {
            events = trimmed.trim_end().eq_ignore_ascii_case("[events]");
        } else if events && let Some(rest) = trimmed.strip_prefix("Format:") {
            fields = ass_fields(rest);
        } else if events
            && let Some((kind, rest)) = trimmed.split_once(':')
            && matches!(kind, "Dialogue" | "Comment")
            && let Some((start_at, end_at, text_at)) = fields
        {
            let mut parts: Vec<String> = rest
                .trim_start()
                .splitn(text_at + 1, ',')
                .map(str::to_string)
                .collect();
            if parts.len() == text_at + 1
                && let (Some(start), Some(end)) = (time(&parts[start_at]), time(&parts[end_at]))
            {
                if end + by > 0 {
                    parts[start_at] = ass_clock((start + by).max(0));
                    parts[end_at] = ass_clock(end + by);
                    out.push_str(&format!("{kind}: {}", parts.join(",")));
                    out.push_str(&line[body.len()..]);
                }
                // An event that now ends before the start is dropped.
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// The words of one cue with `<i>`, `<b>` and `<u>` as the only markup and
/// no escapes.
fn plain(text: &str, format: Format) -> String {
    let mut out = String::new();
    let mut rest = text;
    let ass = format == Format::Ass;
    let mut drawing = false;
    while let Some(c) = rest.chars().next() {
        if ass
            && c == '{'
            && let Some(end) = rest.find('}')
        {
            for tag in rest[1..end].split('\\').map(str::trim) {
                match tag {
                    "i1" => out.push_str("<i>"),
                    "i0" => out.push_str("</i>"),
                    "b1" => out.push_str("<b>"),
                    "b0" => out.push_str("</b>"),
                    "u1" => out.push_str("<u>"),
                    "u0" => out.push_str("</u>"),
                    "p0" => drawing = false,
                    t if t.starts_with('p')
                        && !t[1..].is_empty()
                        && t[1..].bytes().all(|b| b.is_ascii_digit()) =>
                    {
                        drawing = true;
                    }
                    _ => {}
                }
            }
            rest = &rest[end + 1..];
            continue;
        }
        if !ass
            && c == '<'
            && let Some(end) = rest.find('>')
        {
            let tag = &rest[1..end];
            if matches!(tag, "i" | "/i" | "b" | "/b" | "u" | "/u") || !is_markup(tag) {
                out.push_str(&rest[..=end]);
            }
            rest = &rest[end + 1..];
            continue;
        }
        // SRT files sometimes carry ASS position codes such as {\an8}.
        if format == Format::Srt
            && rest.starts_with("{\\")
            && let Some(end) = rest.find('}')
        {
            rest = &rest[end + 1..];
            continue;
        }
        if ass && c == '\\' {
            let next = rest[1..].chars().next();
            if matches!(next, Some('N' | 'n' | 'h')) {
                if !drawing {
                    out.push(if next == Some('h') { ' ' } else { '\n' });
                }
                rest = &rest[2..];
                continue;
            }
        }
        if !drawing {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    if format == Format::Vtt {
        out = out
            .replace("&lt;", "<\u{200b}")
            .replace("&gt;", ">")
            .replace("&nbsp;", "\u{a0}")
            .replace("&lrm;", "\u{200e}")
            .replace("&rlm;", "\u{200f}")
            .replace("&amp;", "&")
            .replace("<\u{200b}", "<");
    }
    // A blank line would end the cue early in SRT and WebVTT.
    out.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `<tag>` is styling rather than words that happen to be in angle
/// brackets: font and colour tags, WebVTT spans and its word timings.
fn is_markup(tag: &str) -> bool {
    let name = tag.trim_start_matches('/');
    let name = name.split([' ', '.']).next().unwrap_or_default();
    matches!(name, "font" | "s" | "c" | "v" | "lang" | "ruby" | "rt")
        || name.starts_with(|c: char| c.is_ascii_digit())
}

fn from_plain(text: &str, format: Format) -> String {
    match format {
        Format::Srt => text.to_string(),
        Format::Vtt => {
            let mut out = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            for tag in ["i", "/i", "b", "/b", "u", "/u"] {
                out = out.replace(&format!("&lt;{tag}&gt;"), &format!("<{tag}>"));
            }
            out
        }
        Format::Ass => {
            // Braces start override codes in ASS.
            let mut out = text.replace('{', "(").replace('}', ")");
            for (tag, code) in [
                ("<i>", "{\\i1}"),
                ("</i>", "{\\i0}"),
                ("<b>", "{\\b1}"),
                ("</b>", "{\\b0}"),
                ("<u>", "{\\u1}"),
                ("</u>", "{\\u0}"),
            ] {
                out = out.replace(tag, code);
            }
            out.replace('\n', "\\N")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRT: &str = "1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>Hello</i>, world\r\nsecond & <line>\r\n\r\n2\r\n00:01:00,000 --> 00:01:01,000\r\n{\\an8}Bye\r\n";
    const ASS: &str = "[Script Info]\nTitle: t\n\n[V4+ Styles]\nFormat: Name, Fontname\nStyle: Default,Arial\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nComment: 0,0:00:00.00,0:00:09.00,Default,,0,0,0,,note\nDialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,{\\pos(1,2)\\i1}Two{\\i0}, with comma\\Nnext\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,One\nDialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\p1}m 0 0 l 1 1{\\p0}\n";

    fn times(s: &Subtitles) -> Vec<(i64, i64)> {
        s.cues.iter().map(|c| (c.start, c.end)).collect()
    }

    #[test]
    fn srt_converts_and_round_trips() {
        let srt = parse(SRT, Format::Srt).unwrap();
        assert_eq!(times(&srt), [(1000, 2500), (60_000, 61_000)]);
        let (vtt, _) = srt.write(Format::Vtt);
        assert!(vtt.starts_with("WEBVTT\n\n00:00:01.000 --> 00:00:02.500\n<i>Hello</i>, world\nsecond &amp; &lt;line&gt;\n"));
        let back = parse(&vtt, Format::Vtt).unwrap();
        assert_eq!(times(&back), times(&srt));
        let (ass, _) = srt.write(Format::Ass);
        assert!(ass.contains(
            "Dialogue: 0,0:00:01.00,0:00:02.50,Default,,0,0,0,,{\\i1}Hello{\\i0}, world\\N"
        ));
        assert!(ass.ends_with(",,Bye\n"));
    }

    #[test]
    fn ass_keeps_styling_when_shifted_and_loses_it_when_converted() {
        let mut ass = parse(ASS, Format::Ass).unwrap();
        assert_eq!(times(&ass)[0], (1000, 2000));
        let (srt, lost) = ass.write(Format::Srt);
        assert!(lost.is_some());
        assert!(srt.contains("<i>Two</i>, with comma\nnext\n"), "{srt}");
        assert!(!srt.contains("m 0 0"));
        assert_eq!(ass.shift(-2.5).unwrap(), 1);
        let (same, lost) = ass.write(Format::Ass);
        assert!(lost.is_none());
        assert!(same.contains("Title: t"));
        assert!(
            same.contains("Dialogue: 0,0:00:02.50,0:00:03.50,Default,,0,0,0,,{\\pos(1,2)\\i1}Two")
        );
        assert!(!same.contains(",,One"));
        assert_eq!(times(&parse(&same, Format::Ass).unwrap()), times(&ass));
    }

    #[test]
    fn vtt_keeps_settings_and_notes_in_its_own_format() {
        let source = "WEBVTT - title\n\nSTYLE\n::cue { color: red }\n\nintro\n00:01.000 --> 00:02.000 line:0\n<v Ann>Fish &amp; chips\n";
        let mut vtt = parse(source, Format::Vtt).unwrap();
        vtt.shift(10.0).unwrap();
        let (same, _) = vtt.write(Format::Vtt);
        assert!(same.contains("::cue { color: red }"));
        assert!(
            same.contains("intro\n00:00:11.000 --> 00:00:12.000 line:0\n<v Ann>Fish &amp; chips")
        );
        let (srt, lost) = vtt.write(Format::Srt);
        assert!(lost.is_some());
        assert!(srt.contains("\nFish & chips\n"), "{srt}");
    }

    #[test]
    fn damaged_files_are_refused() {
        for (text, format) in [
            ("", Format::Srt),
            ("just some words\n", Format::Srt),
            ("1\n00:00:aa,000 --> 00:00:02,000\nx\n", Format::Srt),
            ("1\n00:00:05,000 --> 00:00:02,000\nx\n", Format::Srt),
            ("00:00:01.000 --> 00:00:02.000\nx\n", Format::Vtt),
            ("[Events]\nDialogue: nonsense\n", Format::Ass),
            ("\0\0\0\0", Format::Srt),
        ] {
            assert!(parse(text, format).is_err(), "{text:?}");
        }
        let mut s = parse(SRT, Format::Srt).unwrap();
        assert!(s.shift(-3600.0).is_err());
    }
}
