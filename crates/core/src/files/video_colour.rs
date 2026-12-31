//! Which colour rules (matrix) a film is read and written with.
//!
//! A film stores brightness and two colour differences, and a label names the
//! matrix that turns them back into red, green and blue. HD uses BT.709 and
//! smaller films BT.601. Read by the wrong one, a pure green of 191 becomes 160
//! or 224. FFmpeg takes everything without a label for BT.601, JPEG is always
//! BT.601, and Apple's converter needs BT.709 with every part of the label, so
//! each step here says which matrix it means.
use super::system_video::{picture_size, streams};

/// Where the pictures go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goal {
    /// A film that carries its own label.
    Film,
    /// The Motion JPEG movie Apple's converter reads, made for what it does to one.
    Apple(Movie),
    /// JPEG pictures.
    Jpeg,
    /// GIF or PNG, which hold red, green and blue.
    Rgb,
}

/// What a Motion JPEG movie holds, so that Apple's converter saves the right
/// colours. `media::apple_movie` finds out which one this Mac needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Movie {
    /// BT.709 that uses all 256 steps of brightness, as its label says.
    Plain,
    /// Limited brightness, for a decoder that hands the numbers on as they are.
    Limited,
    /// Every colour at 219/255, for a converter that multiplies them by 255/219.
    Dark,
    /// BT.601, for a converter that reads every JPEG that way.
    Bt601,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Labelled,
    /// Without a label, with what a player takes it for.
    Plain(&'static str),
    /// Red, green and blue already, as in a GIF.
    Rgb,
}

/// The filters that go before and after a job's own.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Colour {
    pub(crate) before: Option<String>,
    pub(crate) after: Option<String>,
    /// What the pictures were turned into, when that isn't what they came in.
    pub(crate) matrix: Option<&'static str>,
}

/// Who runs the filters, and what its encoder can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tools {
    /// The bundled engine's `scale` labels what it makes. Older FFmpeg versions
    /// people have installed don't, and the bundled engine has no `setparams`.
    pub(crate) scale_labels: bool,
    /// Windows' encoders write no colour label and expect limited range.
    pub(crate) encoder_labels: bool,
}

/// BT.709 for HD, as players assume for a film without a label.
pub(crate) fn usual(width: u32, height: u32) -> &'static str {
    if width.min(height) >= 720 {
        "bt709"
    } else {
        "bt601"
    }
}

fn source(header: &str) -> Source {
    let Some(line) = header
        .lines()
        .find(|l| l.contains("Video: ") && !l.contains("(attached pic)"))
    else {
        return Source::Labelled;
    };
    // `yuv420p(tv, bt709, progressive)`, `yuv420p(pc, bt470bg/unknown/unknown)`.
    let labels = line
        .split('(')
        .skip(1)
        .filter_map(|part| part.split(')').next())
        .flat_map(|part| part.split(", "))
        .map(|part| part.split('/').next().unwrap_or(part).trim());
    for label in labels {
        match label {
            "gbr" => return Source::Rgb,
            "bt709" | "bt470bg" | "smpte170m" | "smpte240m" | "fcc" | "bt2020nc" | "bt2020c" => {
                return Source::Labelled;
            }
            _ => {}
        }
    }
    let rgb = ["rgb", "bgr", "gbr", "argb", "abgr", "0rgb", "0bgr", "pal8"];
    if line
        .split(", ")
        .skip(1)
        .any(|part| rgb.iter().any(|name| part.starts_with(name)))
    {
        return Source::Rgb;
    }
    match streams(header).video.as_deref() {
        // Both are BT.601 at every size.
        Some("vp8" | "mjpeg") => Source::Plain("bt601"),
        _ => {
            let (width, height) = picture_size(header).unwrap_or((0, 0));
            Source::Plain(usual(width, height))
        }
    }
}

fn full_range(header: &str) -> bool {
    header
        .lines()
        .find(|l| l.contains("Video: ") && !l.contains("(attached pic)"))
        .is_some_and(|l| l.contains("(pc,") || l.contains("(pc)") || l.contains(" yuvj"))
}

/// Whether the file itself says its brightness uses all 256 steps.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn says_full_range(header: &str) -> bool {
    full_range(header)
}

fn parameter(matrix: &str) -> &str {
    if matrix == "bt601" {
        "smpte170m"
    } else {
        matrix
    }
}

/// Turns pictures into `matrix` and labels them.
///
/// The `scale` of FFmpeg 4.4 leaves the range as it was when the pixel format stays
/// the same or the matrix changes. From red, green and blue it gets both right.
pub(crate) fn into(matrix: &str, range: &str, tools: Tools) -> String {
    let scale = format!("scale=out_color_matrix={matrix}:out_range={range}");
    if tools.scale_labels {
        scale
    } else {
        let name = parameter(matrix);
        format!("format=gbrp,{scale},setparams=colorspace={name}:range={range}")
    }
}

/// The Motion JPEG movie Apple's converter reads. macOS 27 takes one for BT.709
/// whatever it says. macOS 15 and 26 also convert the colours of one that
/// doesn't name its primaries and curve, or names others: a cyan's red goes from
/// 0 to 53. With all three named, every version keeps them. The movie's own label
/// also needs `APPLE_LABEL`. The label is the same for every kind of `movie`.
pub(crate) fn for_apple(tools: Tools, movie: Movie) -> String {
    let limited = movie == Movie::Limited;
    let matrix = if movie == Movie::Bt601 {
        "bt601"
    } else {
        "bt709"
    };
    let mut made = into(matrix, if limited { "tv" } else { "pc" }, tools);
    if movie == Movie::Dark {
        made = format!("format=gbrp,colorchannelmixer=rr=219/255:gg=219/255:bb=219/255,{made}");
    }
    let made = if tools.scale_labels {
        // Named the same on both sides, so that only the label changes.
        made + ":in_primaries=bt709:out_primaries=bt709:in_transfer=bt709:out_transfer=bt709"
    } else {
        made + ":color_primaries=bt709:color_trc=bt709"
    };
    if limited {
        // Said to be full now, so that the encoder leaves the numbers alone.
        made + ",format=yuv420p,scale=in_range=pc:out_range=pc,format=yuvj420p"
    } else {
        made + ",format=yuvj420p"
    }
}

pub(crate) const APPLE_LABEL: [&str; 2] = ["-movflags", "+write_colr"];

/// How to read the film `header` describes, and hand its pictures on as `goal`
/// needs them.
pub(crate) fn colour(header: &str, goal: Goal, tools: Tools) -> Colour {
    let from = source(header);
    let before = match from {
        // Said once at the start, it holds for every filter after it.
        Source::Plain(matrix) if tools.scale_labels => Some(format!(
            "scale=in_color_matrix={matrix}:out_color_matrix={matrix}"
        )),
        Source::Plain(matrix) => Some(format!("setparams=colorspace={}", parameter(matrix))),
        Source::Labelled | Source::Rgb => None,
    };
    let to = match goal {
        Goal::Apple(_) => Some(("bt709", "pc")),
        Goal::Jpeg => Some(("bt601", "pc")),
        // A film that comes with a label an encoder can pass on stays as it is.
        Goal::Film if from == Source::Labelled && tools.encoder_labels && !full_range(header) => {
            None
        }
        Goal::Film => {
            let (width, height) = picture_size(header).unwrap_or((0, 0));
            Some((usual(width, height), "tv"))
        }
        Goal::Rgb => None,
    };
    Colour {
        before,
        after: match goal {
            Goal::Apple(movie) => Some(for_apple(tools, movie)),
            _ => to.map(|(matrix, range)| into(matrix, range, tools)),
        },
        matrix: to.map(|(matrix, _)| matrix),
    }
}

/// Writes the label into the film for an encoder that doesn't.
pub(crate) fn label(encoder: &str, matrix: &str) -> Vec<String> {
    let filter = match encoder {
        "h264_mf" => "h264_metadata",
        "hevc_mf" => "hevc_metadata",
        _ => return Vec::new(),
    };
    // The standard's numbers for the colours, the curve and the matrix.
    let n = if matrix == "bt709" { 1 } else { 6 };
    vec![
        "-bsf:v".into(),
        format!(
            "{filter}=colour_primaries={n}:transfer_characteristics={n}:matrix_coefficients={n}:video_full_range_flag=0"
        ),
    ]
}

impl Colour {
    /// `chain` with these steps around it.
    pub(crate) fn around(self, mut chain: Vec<String>) -> Vec<String> {
        if let Some(before) = self.before {
            chain.insert(0, before);
        }
        chain.extend(self.after);
        chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(pixels: &str, size: &str) -> String {
        format!("  Stream #0:0: Video: vp9 (Profile 0), {pixels}, {size}, SAR 1:1 DAR 16:9, 24 fps")
    }

    const OURS: Tools = Tools {
        scale_labels: true,
        encoder_labels: true,
    };

    #[test]
    fn an_encoder_without_labels_gets_limited_range_and_a_label_of_its_own() {
        let windows = Tools {
            encoder_labels: false,
            ..OURS
        };
        let made = colour(
            &film("yuv420p(tv, smpte170m)", "1280x720"),
            Goal::Film,
            windows,
        );
        assert_eq!(made.matrix, Some("bt709"));
        assert!(made.after.unwrap().contains("out_range=tv"));
        assert!(label("h264_mf", "bt709")[1].contains("matrix_coefficients=1:"));
        assert!(label("hevc_mf", "bt601")[1].contains("matrix_coefficients=6:"));
        assert!(label("libx264", "bt709").is_empty());
    }

    #[test]
    fn an_installed_ffmpeg_is_told_the_label() {
        let installed = Tools {
            scale_labels: false,
            ..OURS
        };
        let made = colour(&film("yuv420p", "1280x720"), Goal::Film, installed);
        assert_eq!(made.before.as_deref(), Some("setparams=colorspace=bt709"));
        assert!(
            made.after
                .unwrap()
                .ends_with("setparams=colorspace=bt709:range=tv")
        );
        // Without this FFmpeg 4.4 keeps the range of a film that uses all 256 steps.
        let full = colour(
            &film("yuv420p(pc, bt709)", "1280x720"),
            Goal::Film,
            installed,
        );
        assert!(full.after.unwrap().starts_with("format=gbrp,scale="));
        let vp8 = "  Stream #0:0: Video: vp8, yuv420p, 1920x1080, 24 fps";
        let made = colour(vp8, Goal::Jpeg, installed);
        assert_eq!(
            made.before.as_deref(),
            Some("setparams=colorspace=smpte170m")
        );
    }

    #[test]
    fn full_range_becomes_limited_in_a_film() {
        for pixels in [
            "yuv420p(pc, bt709)",
            "none(pc, bt709)",
            "yuvj420p(pc, bt470bg/unknown/unknown)",
        ] {
            let made = colour(&film(pixels, "1280x720"), Goal::Film, OURS);
            assert!(made.after.unwrap().contains("out_range=tv"), "{pixels}");
        }
    }

    #[test]
    fn a_label_is_kept_and_a_missing_one_is_worked_out() {
        for labelled in [
            "yuv420p(tv, bt709, progressive)",
            "yuv420p(tv, bt470bg/unknown/unknown, progressive)",
            "yuv420p10le(tv, bt2020nc/bt2020/smpte2084)",
        ] {
            assert_eq!(source(&film(labelled, "1280x720")), Source::Labelled);
            let kept = colour(&film(labelled, "1280x720"), Goal::Film, OURS);
            assert_eq!(kept, Colour::default());
        }
        for plain in [
            "yuv420p",
            "yuv420p(tv, progressive)",
            "yuv420p(tv, unknown/bt709/bt709)",
        ] {
            assert_eq!(source(&film(plain, "1280x720")), Source::Plain("bt709"));
            assert_eq!(source(&film(plain, "720x1280")), Source::Plain("bt709"));
            assert_eq!(source(&film(plain, "1024x576")), Source::Plain("bt601"));
        }
        // The codec's own tag is no colour label.
        let phone =
            "  Stream #0:0[0x1](und): Video: h264 (avc1 / 0x31637661), none, 1920x1080, 24 fps";
        assert_eq!(source(phone), Source::Plain("bt709"));
        let vp8 = "  Stream #0:0: Video: vp8, yuv420p(tv, progressive), 1920x1080, 24 fps";
        assert_eq!(source(vp8), Source::Plain("bt601"));
    }

    #[test]
    fn a_gif_gets_a_matrix_only_when_it_becomes_a_film() {
        let gif = "  Stream #0:0: Video: gif, bgra, 1280x720, 10 fps, 10 tbr, 100 tbn";
        assert_eq!(source(gif), Source::Rgb);
        assert_eq!(colour(gif, Goal::Rgb, OURS), Colour::default());
        let after = colour(gif, Goal::Film, OURS).after.unwrap();
        assert!(after.contains("out_color_matrix=bt709"), "{after}");
    }

    #[test]
    fn a_movie_is_made_for_what_the_mac_does_to_it() {
        for tools in [
            OURS,
            Tools {
                scale_labels: false,
                ..OURS
            },
        ] {
            let full = for_apple(tools, Movie::Plain);
            assert!(
                full.contains("out_range=pc") && !full.contains("tv"),
                "{full}"
            );
            let limited = for_apple(tools, Movie::Limited);
            assert!(limited.contains("out_range=tv"), "{limited}");
            assert!(limited.contains("in_range=pc:out_range=pc"), "{limited}");
            let dark = for_apple(tools, Movie::Dark);
            assert!(dark.starts_with("format=gbrp,colorchannelmixer="), "{dark}");
            assert!(dark.ends_with(&full), "{dark}");
            let old = for_apple(tools, Movie::Bt601);
            assert!(old.contains("out_color_matrix=bt601"), "{old}");
            assert!(old.contains("primaries=bt709"), "{old}");
        }
    }

    #[test]
    fn apple_gets_bt709_and_jpeg_bt601_from_every_film() {
        for pixels in ["yuv420p(tv, smpte170m)", "yuv420p(tv, bt709)", "yuv420p"] {
            let header = film(pixels, "1280x720");
            let apple =
                colour(&header, Goal::Apple(Movie::Plain), OURS).around(vec!["hflip".into()]);
            for part in ["color_matrix", "primaries", "transfer"] {
                assert!(
                    apple.last().unwrap().contains(&format!("out_{part}=bt709")),
                    "{apple:?}"
                );
            }
            let jpeg = colour(&header, Goal::Jpeg, OURS).around(vec!["hflip".into()]);
            assert!(jpeg.last().unwrap().contains("bt601"), "{jpeg:?}");
        }
    }
}
