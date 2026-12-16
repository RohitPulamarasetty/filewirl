//! Loudness normalisation to a LUFS target (EBU R 128 / ITU-R BS.1770,
//! measured with `ebur128`). One gain is applied to the whole recording, so
//! the dynamics are untouched; the gain is held back when the true peak would
//! pass -1 dBTP, and the person is told what was reached.
use super::{decodable, open_audio};
use crate::{Cancellation, Error};
use ebur128::{EbuR128, Mode};
use std::{
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

/// No sample between the written ones may pass this level.
const CEILING_DBTP: f64 = -1.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Loudness {
    /// Integrated loudness in LUFS; None when too quiet or short to measure.
    pub integrated: Option<f64>,
    /// True peak in dBTP.
    pub true_peak: f64,
}

struct Meter(EbuR128, usize);
impl Meter {
    fn new(channels: usize, rate: u32) -> Result<Self, Error> {
        let meter = EbuR128::new(channels as u32, rate, Mode::I | Mode::TRUE_PEAK)
            .map_err(|_| Error::InvalidInput("This audio's loudness can't be measured.".into()))?;
        Ok(Meter(meter, channels))
    }
    fn add(&mut self, samples: &[f32]) -> Result<(), Error> {
        self.0
            .add_frames_f32(samples)
            .map_err(|_| Error::InvalidOutput)
    }
    fn finish(self) -> Loudness {
        let integrated = self.0.loudness_global().ok().filter(|l| l.is_finite());
        let peak = (0..self.1 as u32)
            .filter_map(|c| self.0.true_peak(c).ok())
            .fold(0.0f64, f64::max);
        Loudness {
            integrated,
            true_peak: 20.0 * peak.log10(),
        }
    }
}

/// Measure any audio file Filewirl can decode.
pub(crate) fn measure(path: &Path, cancel: &Cancellation) -> Result<Loudness, Error> {
    let (from, _decoded) = decodable(path, cancel)?;
    let mut d = open_audio(&from)?;
    let mut meter = None;
    loop {
        cancel.check()?;
        let Some(block) = d.next()? else { break };
        let block = block.to_vec();
        if meter.is_none() {
            meter = Some(Meter::new(d.channels, d.rate)?);
        }
        if let Some(m) = meter.as_mut() {
            m.add(&block)?;
        }
    }
    meter
        .map(Meter::finish)
        .ok_or_else(|| Error::InvalidInput("There is no sound to measure.".into()))
}

/// Given a block of samples, the channel count and the sample rate.
type Block<'a> = dyn FnMut(&mut [f32], u16, u32) -> Result<(), Error> + 'a;

/// Read the staged PCM WAV in blocks, handing each block's samples to `each`
/// and writing back whatever it leaves in them when `write` is set.
fn walk(path: &Path, cancel: &Cancellation, write: bool, each: &mut Block) -> Result<(), Error> {
    let mut file = OpenOptions::new().read(true).write(write).open(path)?;
    let mut header = [0u8; 44];
    file.read_exact(&mut header)?;
    let channels = u16::from_le_bytes([header[22], header[23]]);
    let rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]);
    let width = usize::from(u16::from_le_bytes([header[34], header[35]]) / 8);
    if channels == 0 || !(2..=3).contains(&width) {
        return Err(Error::InvalidOutput);
    }
    let full = if width == 3 { 8_388_607.0 } else { 32_767.0 };
    let mut bytes = vec![0u8; 4096 * usize::from(channels) * width];
    let mut samples = Vec::new();
    let mut at = 44u64;
    loop {
        cancel.check()?;
        file.seek(SeekFrom::Start(at))?;
        let mut filled = 0;
        while filled < bytes.len() {
            match file.read(&mut bytes[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        if filled == 0 {
            break;
        }
        samples.clear();
        samples.extend(bytes[..filled].chunks_exact(width).map(|b| {
            let v = if width == 3 {
                i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8
            } else {
                i32::from(i16::from_le_bytes([b[0], b[1]]))
            };
            v as f32 / full
        }));
        each(&mut samples, channels, rate)?;
        if write {
            for (out, s) in bytes[..filled].chunks_exact_mut(width).zip(&samples) {
                let v = (s.clamp(-1.0, 1.0) * full).round() as i32;
                out.copy_from_slice(&v.to_le_bytes()[..width]);
            }
            file.seek(SeekFrom::Start(at))?;
            file.write_all(&bytes[..filled])?;
        }
        at += filled as u64;
    }
    Ok(())
}

/// Bring the staged WAV to `target` LUFS in place. Returns what to tell the
/// person about the source and the gain.
pub(super) fn apply(wav: &Path, target: f64, cancel: &Cancellation) -> Result<String, Error> {
    let mut meter = None;
    walk(wav, cancel, false, &mut |samples, channels, rate| {
        if meter.is_none() {
            meter = Some(Meter::new(usize::from(channels), rate)?);
        }
        meter.as_mut().map_or(Ok(()), |m| m.add(samples))
    })?;
    let found = meter.map(Meter::finish);
    let Some((integrated, peak)) = found.and_then(|f| f.integrated.map(|i| (i, f.true_peak)))
    else {
        return Ok(
            "Loudness was left unchanged: the sound is silent or shorter than 0.4 seconds.".into(),
        );
    };
    let wanted = target - integrated;
    let gain_db = wanted.min(CEILING_DBTP - peak);
    let gain = 10f32.powf(gain_db as f32 / 20.0);
    walk(wav, cancel, true, &mut |samples, _, _| {
        samples.iter_mut().for_each(|s| *s *= gain);
        Ok(())
    })?;
    let held = if gain_db + 0.05 < wanted {
        format!(
            " The {target} LUFS target was not reached: more gain would push the true peak above {CEILING_DBTP} dBTP."
        )
    } else {
        String::new()
    };
    Ok(format!(
        "Loudness before: {integrated:.1} LUFS, true peak {peak:.1} dBTP. Gain applied: {gain_db:+.1} dB.{held}"
    ))
}

/// The sentence describing a finished file.
pub(super) fn describe(found: Loudness) -> String {
    let level = found
        .integrated
        .map_or("too quiet to measure".into(), |i| format!("{i:.1} LUFS"));
    format!("{level}, true peak {:.1} dBTP", found.true_peak)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileToolOptions;
    use crate::files::tests_support::*;

    /// Six seconds of a 997 Hz stereo sine at `amplitude`, with one click.
    fn tone(dir: &Path, amplitude: f32, click: f32) -> std::path::PathBuf {
        let rate = 48_000u32;
        let mut data = Vec::new();
        for i in 0..rate * 6 {
            let v = (i as f32 * 997.0 * std::f32::consts::TAU / rate as f32).sin() * amplitude;
            let v = if i == rate { click } else { v };
            for _ in 0..2 {
                data.extend_from_slice(&((v * 32_767.0) as i16).to_le_bytes());
            }
        }
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        wav.extend_from_slice(
            b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0",
        );
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend(data);
        write(dir, &format!("tone{amplitude}{click}.wav"), &wav)
    }

    fn convert(input: std::path::PathBuf, to: &str, target: f64) -> (Loudness, Vec<String>) {
        let options = FileToolOptions {
            to: Some(to.into()),
            loudness: Some(target),
            ..Default::default()
        };
        let done = run(&request("audio-convert", vec![input], options)).unwrap();
        (
            measure(&done.outputs[0].path, &Default::default()).unwrap(),
            done.notices,
        )
    }

    #[test]
    fn reaches_the_target_and_reports_what_was_measured() {
        let dir = tempfile::tempdir().unwrap();
        for target in [-14.0, -16.0, -23.0] {
            let (found, notices) = convert(tone(dir.path(), 0.05, 0.0), "flac", target);
            assert!(
                (found.integrated.unwrap() - target).abs() < 0.3,
                "{found:?}"
            );
            assert!(found.true_peak <= -0.9, "{found:?}");
            assert!(notices.iter().any(|n| n.contains("Saved file:")));
        }
    }

    #[test]
    fn the_peak_ceiling_wins_over_the_target() {
        let dir = tempfile::tempdir().unwrap();
        // A quiet tone with one loud click leaves almost no headroom.
        let (found, notices) = convert(tone(dir.path(), 0.02, 0.8), "wav", -14.0);
        assert!(found.integrated.unwrap() < -25.0, "{found:?}");
        assert!(found.true_peak <= -0.9, "{found:?}");
        assert!(
            notices.iter().any(|n| n.contains("not reached")),
            "{notices:?}"
        );
    }

    #[test]
    fn refuses_settings_that_fight_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let input = tone(dir.path(), 0.1, 0.0);
        for options in [
            FileToolOptions {
                loudness: Some(-16.0),
                normalize: Some(true),
                ..Default::default()
            },
            FileToolOptions {
                loudness: Some(0.0),
                ..Default::default()
            },
        ] {
            assert!(run(&request("audio-convert", vec![input.clone()], options)).is_err());
        }
    }
}
