//! AVFoundation, used only to decode phone video (H.264, HEVC, ProRes,
//! MPEG-4 and their AAC sound) with the decoders macOS itself provides.
//!
//! Nothing here is bundled. Pictures and sound come out as plain uncompressed
//! data, which the caller feeds to Filewirl's own media engine, exactly as
//! `mf.rs` does on Windows.
use crate::system_frames::{Layout, Span, Stop, Timeline};
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};
use std::ffi::c_void;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

type Object = Retained<AnyObject>;
type Failure = String;

/// `AVErrorDecoderTemporarilyUnavailable`: other programs hold every decoder.
const DECODER_BUSY: isize = -11839;
const BUSY: &str =
    "every video decoder is in use by other apps. Close a video that is playing, then try again";
/// `AVErrorDecodeFailed`: a damaged picture, or the system's decoder let go of
/// the file. macOS gives both the same number inside as well (-12137). A sound
/// file opens on a later try; a damaged one never does.
const DECODE_FAILED: isize = -11821;
pub(crate) const LET_GO: &str = "macOS stopped decoding it. It may be damaged";
/// How long a job waits for a busy decoder before it says so.
const BUSY_WAIT: Duration = Duration::from_secs(10);
/// How long macOS may take over one piece of a film. A distant key picture on a
/// slow disk takes seconds.
const SILENCE: Duration = Duration::from_secs(60);
const SILENT: &str =
    "macOS's video system stopped answering. If other videos don't play either, restart the Mac";
type CFType = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    timescale: i32,
    flags: u32,
    epoch: i64,
}

// SAFETY: the runtime's spelling of `CMTime`, field for field.
unsafe impl Encode for CMTime {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTimeRange {
    start: CMTime,
    duration: CMTime,
}

// SAFETY: as above.
unsafe impl Encode for CMTimeRange {
    const ENCODING: Encoding = Encoding::Struct("?", &[CMTime::ENCODING, CMTime::ENCODING]);
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

/// The fields of `AudioStreamBasicDescription`.
#[repr(C)]
struct SoundFormat {
    rate: f64,
    format: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

/// `CMSampleBuffer`, only ever used behind a pointer.
#[repr(C)]
struct Sample {
    _opaque: [u8; 0],
}

// SAFETY: this is how the Objective-C runtime spells `CMSampleBufferRef`.
unsafe impl RefEncode for Sample {
    const ENCODING_REF: Encoding =
        Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: CFType);
    fn CFEqual(a: CFType, b: CFType) -> bool;
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetImageBuffer(sample: *const Sample) -> CFType;
    fn CMSampleBufferGetDataBuffer(sample: *const Sample) -> CFType;
    fn CMSampleBufferGetFormatDescription(sample: *const Sample) -> CFType;
    fn CMSampleBufferGetPresentationTimeStamp(sample: *const Sample) -> CMTime;
    static kCMTimePositiveInfinity: CMTime;
    fn CMTimeMakeWithSeconds(seconds: f64, scale: i32) -> CMTime;
    fn CMTimeGetSeconds(time: CMTime) -> f64;
    fn CMBlockBufferGetDataLength(block: CFType) -> usize;
    fn CMBlockBufferCopyDataBytes(
        block: CFType,
        offset: usize,
        length: usize,
        out: *mut c_void,
    ) -> i32;
    fn CMAudioFormatDescriptionGetStreamBasicDescription(format: CFType) -> *const SoundFormat;
    fn CMVideoFormatDescriptionGetPresentationDimensions(
        format: CFType,
        pixel_aspect: u8,
        clean_aperture: u8,
    ) -> CGSize;
}

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: &'static AnyObject;
    static kCVImageBufferYCbCrMatrixKey: CFType;
    static kCVImageBufferYCbCrMatrix_ITU_R_709_2: CFType;
    static kCVImageBufferYCbCrMatrix_ITU_R_601_4: CFType;
    static kCVImageBufferYCbCrMatrix_SMPTE_240M_1995: CFType;
    static kCVImageBufferYCbCrMatrix_ITU_R_2020: CFType;
    fn CVBufferCopyAttachment(buffer: CFType, key: CFType, mode: *mut u32) -> CFType;
    fn CVPixelBufferLockBaseAddress(buffer: CFType, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: CFType, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: CFType) -> *const u8;
    fn CVPixelBufferGetBytesPerRow(buffer: CFType) -> usize;
    fn CVPixelBufferGetWidth(buffer: CFType) -> usize;
    fn CVPixelBufferGetHeight(buffer: CFType) -> usize;
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeVideo: &'static AnyObject;
    static AVMediaTypeAudio: &'static AnyObject;
    static AVFormatIDKey: &'static AnyObject;
    static AVLinearPCMBitDepthKey: &'static AnyObject;
    static AVLinearPCMIsFloatKey: &'static AnyObject;
    static AVLinearPCMIsBigEndianKey: &'static AnyObject;
    static AVLinearPCMIsNonInterleaved: &'static AnyObject;
}

/// Packed 4:2:2 in the byte order the engine calls `yuyv422`.
const PACKED: u32 = u32::from_be_bytes(*b"yuvs");
const PCM: u32 = u32::from_be_bytes(*b"lpcm");

/// A sample buffer this module owns.
struct Owned(*const Sample);

// SAFETY: Core Foundation counts references atomically, and only one thread at
// a time holds this one.
unsafe impl Send for Owned {}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: `copyNextSampleBuffer` handed over one reference.
        unsafe { CFRelease(self.0.cast()) }
    }
}

/// An `NSDictionary` of numbers.
fn settings(values: &[(&AnyObject, u32)]) -> Option<Object> {
    // SAFETY: documented Foundation calls with objects that outlive them.
    unsafe {
        let dictionary: Option<Object> = msg_send![class!(NSMutableDictionary), dictionary];
        let dictionary = dictionary?;
        for (key, value) in values {
            let number: Option<Object> = msg_send![class!(NSNumber), numberWithUnsignedInt: *value];
            let _: () = msg_send![&*dictionary, setObject: &*number?, forKey: *key];
        }
        Some(dictionary)
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Picture,
    Sound,
}

impl Kind {
    /// Apple's name for the track, and the plain data wanted from it.
    fn asked(self) -> (&'static AnyObject, Option<Object>) {
        // SAFETY: reading Apple's constants.
        unsafe {
            match self {
                Self::Picture => (
                    AVMediaTypeVideo,
                    settings(&[(kCVPixelBufferPixelFormatTypeKey, PACKED)]),
                ),
                Self::Sound => (
                    AVMediaTypeAudio,
                    settings(&[
                        (AVFormatIDKey, PCM),
                        (AVLinearPCMBitDepthKey, 16),
                        (AVLinearPCMIsFloatKey, 0),
                        (AVLinearPCMIsBigEndianKey, 0),
                        (AVLinearPCMIsNonInterleaved, 0),
                    ]),
                ),
            }
        }
    }
}

/// A track being read on a thread of its own. macOS's video system can stop
/// answering, for every program at once and for good. A call into it can't be
/// taken back, so the job waits here, and leaves that thread behind if it must.
struct Track {
    samples: Receiver<Result<Option<Owned>, Failure>>,
    /// Pictures a second, as the file says.
    rate: f32,
    // After `samples`, whose end tells the thread to stop.
    _thread: Ending,
}

/// Waits for a reading thread to put Apple's decoder away. A process that exits
/// meanwhile takes the decoder's own memory from under it, and can crash.
struct Ending(Receiver<()>);

/// Whether a thread that macOS never answered is still there.
static LEFT_BEHIND: AtomicBool = AtomicBool::new(false);

pub(crate) fn left_behind() -> bool {
    LEFT_BEHIND.load(Ordering::Relaxed)
}

impl Drop for Ending {
    fn drop(&mut self) {
        // Nothing is ever sent: the thread's end closes the channel.
        if self.0.recv_timeout(Duration::from_secs(5)) == Err(RecvTimeoutError::Timeout) {
            LEFT_BEHIND.store(true, Ordering::Relaxed);
        }
    }
}

impl Track {
    /// `None` when the file has no such track that macOS can see.
    fn open(
        path: &Path,
        kind: Kind,
        span: Span,
        go: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Self>, Stop> {
        let path = path.to_path_buf();
        let (alive, ended) = sync_channel::<()>(0);
        // Before the other two, so that it is dropped after them.
        let thread = Ending(ended);
        // A piece or two ahead, no more: each holds one of the decoder's buffers.
        let (sample, samples) = sync_channel(1);
        let (opened, open) = sync_channel(1);
        std::thread::spawn(move || {
            let _alive = alive;
            let track = autoreleasepool(|_| {
                let (kind, wanted) = kind.asked();
                let wanted = wanted.ok_or("macOS is out of memory.")?;
                let track = Reading::open(&path, kind, &wanted, span)?;
                Ok(track.map(|track| {
                    // SAFETY: a plain getter.
                    let rate: f32 = unsafe { msg_send![&*track.track, nominalFrameRate] };
                    (track, rate)
                }))
            });
            let (track, told) = match track {
                Ok(Some((track, rate))) => (Some(track), Ok(Some(rate))),
                Ok(None) => (None, Ok(None)),
                Err(why) => (None, Err(why)),
            };
            if opened.send(told).is_err() {
                return;
            }
            while let Some(track) = &track {
                let next = autoreleasepool(|_| track.next());
                let last = !matches!(next, Ok(Some(_)));
                if sample.send(next).is_err() || last {
                    return;
                }
            }
        });
        let rate = answer(&open, SILENCE, go)?;
        Ok(rate.map(|rate| Self {
            samples,
            rate,
            _thread: thread,
        }))
    }

    /// The next decoded piece, or `None` at the end.
    fn next(&self, go: &mut dyn FnMut() -> bool) -> Result<Option<Owned>, Stop> {
        answer(&self.samples, SILENCE, go)
    }
}

/// Waits for the reading thread, as long as `go` agrees and at most `limit`.
fn answer<T>(
    from: &Receiver<Result<T, Failure>>,
    limit: Duration,
    go: &mut dyn FnMut() -> bool,
) -> Result<T, Stop> {
    // Doesn't run while the Mac sleeps, so waking up is no silence.
    let end = Instant::now() + limit;
    loop {
        match from.recv_timeout(Duration::from_millis(100)) {
            Ok(said) => return said.map_err(Stop::Failed),
            Err(RecvTimeoutError::Timeout) if !go() => return Err(Stop::Stopped),
            Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
            Err(_) => return Err(Stop::Failed(SILENT.into())),
        }
    }
}

/// One track of a file, being decoded by `AVAssetReader`.
struct Reading {
    reader: Object,
    output: Object,
    track: Object,
}

impl Reading {
    /// `None` when the file has no such track that macOS can see.
    fn open(
        path: &Path,
        kind: &AnyObject,
        wanted: &AnyObject,
        span: Span,
    ) -> Result<Option<Self>, Failure> {
        let name = path.as_os_str().as_bytes();
        // SAFETY: documented AVFoundation calls. Every object is retained here,
        // the path bytes outlive the call that copies them, and `canAddOutput:`
        // is asked before `addOutput:`, which would otherwise raise.
        unsafe {
            let name: Option<Object> = {
                let manager: Option<Object> = msg_send![class!(NSFileManager), defaultManager];
                let manager = manager.ok_or("macOS gave no file manager.")?;
                msg_send![
                    &*manager,
                    stringWithFileSystemRepresentation: name.as_ptr().cast::<std::ffi::c_char>(),
                    length: name.len()
                ]
            };
            let name = name.ok_or("macOS can't use this file's name.")?;
            let url: Option<Object> = msg_send![class!(NSURL), fileURLWithPath: &*name];
            let url = url.ok_or("macOS can't use this file's name.")?;
            let asset: Option<Object> = msg_send![
                class!(AVURLAsset),
                URLAssetWithURL: &*url,
                options: None::<&AnyObject>
            ];
            let asset = asset.ok_or("macOS can't open this kind of file.")?;
            let tracks: Option<Object> = msg_send![&*asset, tracksWithMediaType: kind];
            let track: Option<Object> = match &tracks {
                Some(tracks) => msg_send![&**tracks, firstObject],
                None => None,
            };
            let Some(track) = track else {
                return Ok(None);
            };
            let mut error: *mut AnyObject = std::ptr::null_mut();
            let reader: Option<Object> = msg_send![
                class!(AVAssetReader),
                assetReaderWithAsset: &*asset,
                error: &mut error
            ];
            let reader = reader.ok_or_else(|| described(error))?;
            let output: Option<Object> = msg_send![
                class!(AVAssetReaderTrackOutput),
                assetReaderTrackOutputWithTrack: &*track,
                outputSettings: wanted
            ];
            let output = output.ok_or("macOS has no decoder for this track.")?;
            let _: () = msg_send![&*output, setAlwaysCopiesSampleData: Bool::NO];
            let fits: Bool = msg_send![&*reader, canAddOutput: &*output];
            if !fits.as_bool() {
                return Err("macOS has no decoder for this track.".into());
            }
            let _: () = msg_send![&*reader, addOutput: &*output];
            if !span.whole() {
                const SCALE: i32 = 90_000;
                let range = CMTimeRange {
                    start: CMTimeMakeWithSeconds(span.from(), SCALE),
                    duration: match span.end {
                        Some(end) => CMTimeMakeWithSeconds((end - span.from()).max(0.0), SCALE),
                        None => kCMTimePositiveInfinity,
                    },
                };
                let _: () = msg_send![&*reader, setTimeRange: range];
            }
            let started: Bool = msg_send![&*reader, startReading];
            if !started.as_bool() {
                return Err(reason(&reader));
            }
            Ok(Some(Self {
                reader,
                output,
                track,
            }))
        }
    }

    /// The next decoded piece, or `None` at the end.
    fn next(&self) -> Result<Option<Owned>, Failure> {
        // SAFETY: returns one owned reference, or null at the end or on failure.
        unsafe {
            let sample: *mut Sample = msg_send![&*self.output, copyNextSampleBuffer];
            if !sample.is_null() {
                return Ok(Some(Owned(sample)));
            }
            // AVAssetReaderStatusFailed
            let status: isize = msg_send![&*self.reader, status];
            if status == 3 {
                return Err(reason(&self.reader));
            }
            Ok(None)
        }
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        // SAFETY: allowed in every state; it stops decoding ahead.
        unsafe {
            let _: () = msg_send![&*self.reader, cancelReading];
        }
    }
}

fn reason(reader: &AnyObject) -> Failure {
    // SAFETY: `error` is a borrowed `NSError` or null.
    unsafe {
        let error: *mut AnyObject = msg_send![reader, error];
        described(error)
    }
}

/// An error's own sentence, or a plain one.
///
/// # Safety
/// `error` is a valid `NSError` or null.
unsafe fn described(error: *mut AnyObject) -> Failure {
    let plain = || "macOS couldn't decode it.".to_string();
    // SAFETY: promised by the caller; the text is copied before it goes away.
    unsafe {
        let Some(error) = error.as_ref() else {
            return plain();
        };
        let code: isize = msg_send![error, code];
        if code == DECODER_BUSY {
            return BUSY.into();
        }
        if code == DECODE_FAILED {
            return LET_GO.into();
        }
        // The description is often only a title, such as "Cannot Decode".
        let why: Option<Object> = msg_send![error, localizedFailureReason];
        let text: Option<Object> = why.or_else(|| msg_send![error, localizedDescription]);
        let Some(text) = text else {
            return plain();
        };
        let bytes: *const std::ffi::c_char = msg_send![&*text, UTF8String];
        if bytes.is_null() {
            return plain();
        }
        std::ffi::CStr::from_ptr(bytes)
            .to_string_lossy()
            .into_owned()
    }
}

/// The rate as a fraction, using the exact broadcast rates where they fit.
fn fraction(rate: f32) -> (u32, u32) {
    let rate = f64::from(rate);
    if !(1.0..=1000.0).contains(&rate) {
        return (30, 1);
    }
    for whole in [24u32, 30, 48, 60, 120, 240] {
        if (rate - f64::from(whole) * 1000.0 / 1001.0).abs() < 0.004 {
            return (whole * 1000, 1001);
        }
    }
    ((rate * 1000.0).round() as u32, 1000)
}

/// The first video track, opened for decoding to uncompressed frames.
pub(crate) struct VideoReader {
    track: Track,
    first: Option<Owned>,
    pub width: u32,
    pub height: u32,
    pub rate: (u32, u32),
    pub aspect: (u32, u32),
    pub layout: Layout,
    /// The colour matrix, by the media engine's name for it.
    pub matrix: &'static str,
    pub full_range: bool,
    single: bool,
}

impl VideoReader {
    /// Opens the file, waiting a while when other programs hold every decoder.
    pub(crate) fn open(
        path: &Path,
        span: Span,
        go: &mut dyn FnMut() -> bool,
    ) -> Result<Self, Stop> {
        let end = Instant::now() + BUSY_WAIT;
        loop {
            match Self::open_now(path, span, go) {
                Err(Stop::Failed(why)) if why == BUSY && go() && Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(200));
                }
                result => return result,
            }
        }
    }

    fn open_now(path: &Path, span: Span, go: &mut dyn FnMut() -> bool) -> Result<Self, Stop> {
        let failed = |why: &str| Stop::Failed(why.into());
        autoreleasepool(|_| {
            // SAFETY: reading Apple's constants, then plain getters on the
            // first decoded picture, which `first` keeps alive.
            unsafe {
                let track = Track::open(path, Kind::Picture, span, go)?
                    .ok_or_else(|| failed("This file has no video track macOS can open."))?;
                let (first, picture) = loop {
                    let sample = track
                        .next(go)?
                        .ok_or_else(|| failed("It has no pictures macOS can decode."))?;
                    let picture = CMSampleBufferGetImageBuffer(sample.0);
                    if !picture.is_null() {
                        break (sample, picture);
                    }
                };
                let (width, height) = (
                    CVPixelBufferGetWidth(picture),
                    CVPixelBufferGetHeight(picture),
                );
                if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
                    return Err(failed("The video's size isn't one Filewirl can handle."));
                }
                let rate = track.rate;
                let format = CMSampleBufferGetFormatDescription(first.0);
                let shown = if format.is_null() {
                    width as f64
                } else {
                    CMVideoFormatDescriptionGetPresentationDimensions(format, 1, 0).width
                };
                let aspect = if shown > 0.0 && (shown - width as f64).abs() >= 0.5 {
                    ((shown.round() as u32).max(1), width as u32)
                } else {
                    (1, 1)
                };
                Ok(Self {
                    track,
                    width: width as u32,
                    height: height as u32,
                    rate: fraction(rate),
                    aspect,
                    layout: Layout::Yuy2,
                    matrix: matrix(picture, width.min(height)),
                    full_range: false,
                    single: span.single,
                    first: Some(first),
                })
            }
        })
    }

    /// Writes every frame as packed rows, without padding, at a constant frame
    /// rate. `go` is asked before each frame; return `false` to stop. Returns
    /// how many frames were written.
    pub(crate) fn pump(
        &mut self,
        sink: &mut dyn Write,
        go: &mut dyn FnMut() -> bool,
    ) -> Result<u64, Stop> {
        let mut timeline = Timeline::new(self.rate);
        let mut frame = Vec::new();
        loop {
            if !go() {
                return Err(Stop::Stopped);
            }
            let more = autoreleasepool(|_| {
                let sample = match self.first.take() {
                    Some(sample) => sample,
                    None => match self.track.next(go)? {
                        Some(sample) => sample,
                        None => return Ok(false),
                    },
                };
                // SAFETY: the sample outlives the picture borrowed from it.
                unsafe {
                    let picture = CMSampleBufferGetImageBuffer(sample.0);
                    if picture.is_null() {
                        return Ok(true);
                    }
                    self.copy(picture, &mut frame)?;
                    let seconds =
                        CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample.0));
                    timeline.place(seconds, &mut frame, sink)?;
                }
                Ok(true)
            })?;
            if !more || (self.single && timeline.written() > 0) {
                return Ok(timeline.written());
            }
        }
    }

    /// Copies a picture's rows, leaving out their padding.
    ///
    /// # Safety
    /// `picture` is a valid pixel buffer in the packed layout.
    unsafe fn copy(&self, picture: CFType, frame: &mut Vec<u8>) -> Result<(), Stop> {
        let row = self.layout.row(self.width);
        // SAFETY: rows are read only while the buffer is locked, and only as
        // many as it says it has.
        unsafe {
            if CVPixelBufferGetWidth(picture) != self.width as usize
                || CVPixelBufferGetHeight(picture) != self.height as usize
            {
                return Err(Stop::Failed(
                    "The video changes size partway through.".into(),
                ));
            }
            const READ_ONLY: u64 = 1;
            if CVPixelBufferLockBaseAddress(picture, READ_ONLY) != 0 {
                return Err(Stop::Failed("macOS returned an unreadable frame.".into()));
            }
            let base = CVPixelBufferGetBaseAddress(picture);
            let stride = CVPixelBufferGetBytesPerRow(picture);
            let usable = !base.is_null() && stride >= row;
            if usable {
                frame.clear();
                for y in 0..self.height as usize {
                    frame.extend_from_slice(std::slice::from_raw_parts(base.add(y * stride), row));
                }
            }
            CVPixelBufferUnlockBaseAddress(picture, READ_ONLY);
            if usable {
                Ok(())
            } else {
                Err(Stop::Failed(
                    "macOS returned a frame of an unexpected size.".into(),
                ))
            }
        }
    }
}

/// The limited-range brightness macOS gives the middle of a film's first picture.
pub(crate) fn brightness(path: &Path, go: &mut dyn FnMut() -> bool) -> Option<u8> {
    let span = Span {
        single: true,
        ..Span::default()
    };
    let mut film = VideoReader::open(path, span, go).ok()?;
    let mut frame = Vec::new();
    film.pump(&mut frame, go).ok()?;
    // Every second byte is brightness.
    let row = film.layout.row(film.width);
    let at = film.height as usize / 2 * row + row / 4 * 2;
    frame.get(at).copied()
}

/// The colour matrix a picture is labelled with. Unlabelled video follows the
/// usual rule: HD is BT.709.
///
/// # Safety
/// `picture` is a valid pixel buffer.
unsafe fn matrix(picture: CFType, short_side: usize) -> &'static str {
    // SAFETY: the copied attachment is released after it is compared.
    unsafe {
        let label =
            CVBufferCopyAttachment(picture, kCVImageBufferYCbCrMatrixKey, std::ptr::null_mut());
        let known = [
            (kCVImageBufferYCbCrMatrix_ITU_R_709_2, "bt709"),
            (kCVImageBufferYCbCrMatrix_ITU_R_601_4, "bt601"),
            (kCVImageBufferYCbCrMatrix_ITU_R_2020, "bt2020"),
            (kCVImageBufferYCbCrMatrix_SMPTE_240M_1995, "smpte240m"),
        ];
        let mut found = None;
        if !label.is_null() {
            found = known.iter().find(|(k, _)| CFEqual(label, *k));
            CFRelease(label);
        }
        match found {
            Some((_, name)) => name,
            None if short_side >= 720 => "bt709",
            None => "bt601",
        }
    }
}

/// The first audio track, decoded to 16-bit PCM and written as raw
/// little-endian samples. Returns the sample rate and channel count, or
/// `None` when the file has no audio macOS can open.
pub(crate) fn decode_audio(
    path: &Path,
    span: Span,
    out: &mut dyn Write,
    go: &mut dyn FnMut() -> bool,
) -> Result<Option<(u32, u32)>, Stop> {
    let track = Track::open(path, Kind::Sound, span, go)?;
    let Some(track) = track else {
        return Ok(None);
    };
    let mut format = None;
    let mut bytes = Vec::new();
    loop {
        if !go() {
            return Err(Stop::Stopped);
        }
        let more = autoreleasepool(|_| {
            let Some(sample) = track.next(go)? else {
                return Ok(false);
            };
            // SAFETY: everything read here is borrowed from the live sample,
            // and the copy is bounded by the length the block reports.
            unsafe {
                if format.is_none() {
                    let description = CMSampleBufferGetFormatDescription(sample.0);
                    if !description.is_null()
                        && let Some(sound) =
                            CMAudioFormatDescriptionGetStreamBasicDescription(description).as_ref()
                    {
                        if !(1.0..=768_000.0).contains(&sound.rate)
                            || !(1..=8).contains(&sound.channels)
                            || sound.bytes_per_frame != sound.channels * 2
                        {
                            return Err(Stop::Failed(
                                "The sound's format isn't one Filewirl can handle.".into(),
                            ));
                        }
                        format = Some((sound.rate.round() as u32, sound.channels));
                    }
                }
                let block = CMSampleBufferGetDataBuffer(sample.0);
                if !block.is_null() {
                    bytes.resize(CMBlockBufferGetDataLength(block), 0);
                    if CMBlockBufferCopyDataBytes(block, 0, bytes.len(), bytes.as_mut_ptr().cast())
                        != 0
                    {
                        return Err(Stop::Failed("macOS returned unreadable sound.".into()));
                    }
                    out.write_all(&bytes).map_err(|_| Stop::Stopped)?;
                }
            }
            Ok(true)
        })?;
        if !more {
            return Ok(format);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rates_use_the_exact_broadcast_fraction() {
        assert_eq!(fraction(29.97), (30_000, 1001));
        assert_eq!(fraction(59.94006), (60_000, 1001));
        assert_eq!(fraction(25.0), (25_000, 1000));
        assert_eq!(fraction(0.0), (30, 1));
        assert_eq!(fraction(f32::NAN), (30, 1));
    }

    #[test]
    fn a_file_that_is_not_a_video_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken é.mp4");
        std::fs::write(&path, b"not a video").unwrap();
        assert!(VideoReader::open(&path, Span::default(), &mut || true).is_err());
    }

    #[test]
    fn a_busy_decoder_is_told_from_a_missing_one() {
        // SAFETY: a plain Foundation constructor with valid arguments.
        let said = |code: isize| unsafe {
            let domain: Object = msg_send![class!(NSString), stringWithUTF8String: c"AVFoundationErrorDomain".as_ptr()];
            let none: *const AnyObject = std::ptr::null();
            let error: Object =
                msg_send![class!(NSError), errorWithDomain: &*domain, code: code, userInfo: none];
            described(Object::as_ptr(&error).cast_mut())
        };
        assert_eq!(said(DECODER_BUSY), BUSY);
        assert_eq!(said(DECODE_FAILED), LET_GO);
        assert!(!said(-11833).is_empty() && said(-11833) != BUSY);
    }

    #[test]
    fn a_silent_system_ends_the_job_and_cancel_ends_it_at_once() {
        // Kept, and never spoken through.
        let (_silent, hear) = sync_channel::<Result<u8, Failure>>(1);
        let limit = Duration::from_millis(300);
        let began = Instant::now();
        let said = answer(&hear, limit, &mut || true);
        assert!(matches!(said, Err(Stop::Failed(why)) if why == SILENT));
        assert!(began.elapsed() >= limit);
        let began = Instant::now();
        let said = answer(&hear, SILENCE, &mut || false);
        assert!(matches!(said, Err(Stop::Stopped)));
        assert!(began.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_job_waits_for_its_reading_thread() {
        let (alive, ended) = sync_channel::<()>(0);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(alive);
        });
        let began = Instant::now();
        drop(Ending(ended));
        assert!(began.elapsed() >= Duration::from_millis(250));
        thread.join().unwrap();
        assert!(!left_behind());
    }
}
