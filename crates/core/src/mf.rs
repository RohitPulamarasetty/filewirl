//! Windows Media Foundation, used only to decode H.264, HEVC and AAC with the
//! decoders Windows itself provides.
//!
//! Nothing here is bundled: if Windows has no decoder for a stream (for
//! example HEVC without Microsoft's "HEVC Video Extensions"), opening it fails
//! and the caller says so. Frames and sound come out as plain uncompressed
//! data, which the caller feeds to Filewirl's own media engine.
//!
//! The Media Foundation entry points are loaded by name at run time instead
//! of being linked in. Windows N editions without the Media Feature Pack lack
//! these DLLs, and a normal import would stop every Filewirl program from
//! starting there. Without them, every function here reports "unavailable".
//! The interface objects themselves are called through their method tables,
//! so they need no further imports.
use crate::system_frames::{Layout, Span, Stop, Timeline};
use std::ffi::c_void;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, IMFByteStream, IMFCollection, IMFMediaType, IMFSample,
    IMFSourceReader, MF_ACCESSMODE_READ, MF_FILE_ACCESSMODE, MF_FILE_FLAGS, MF_FILE_OPENMODE,
    MF_FILEFLAGS_NONE, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE,
    MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_YUV_MATRIX,
    MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_ENDOFSTREAM, MF_VERSION,
    MFAudioFormat_AAC, MFAudioFormat_PCM, MFMediaType_Audio, MFMediaType_Video, MFSTARTUP_FULL,
    MFT_CATEGORY_AUDIO_DECODER, MFT_CATEGORY_VIDEO_DECODER, MFT_CATEGORY_VIDEO_ENCODER,
    MFT_ENUM_FLAG_ASYNCMFT, MFT_ENUM_FLAG_FIELDOFUSE, MFT_ENUM_FLAG_HARDWARE,
    MFT_ENUM_FLAG_LOCALMFT, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO, MFVideoFormat_H264,
    MFVideoFormat_HEVC, MFVideoFormat_NV12, MFVideoFormat_P010, MFVideoFormat_YUY2,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, w};

type Failure = String;

/// Which stream type to ask Windows about.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    H264,
    Hevc,
    Aac,
}

type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Create = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
type CreateType = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateFile = unsafe extern "system" fn(
    MF_FILE_ACCESSMODE,
    MF_FILE_OPENMODE,
    MF_FILE_FLAGS,
    PCWSTR,
    *mut *mut c_void,
) -> HRESULT;
type CreateReader =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT;
type Enumerate = unsafe extern "system" fn(
    GUID,
    u32,
    *const MFT_REGISTER_TYPE_INFO,
    *const MFT_REGISTER_TYPE_INFO,
    *mut *mut *mut c_void,
    *mut u32,
) -> HRESULT;

type AudioTypes =
    unsafe extern "system" fn(*const GUID, u32, *mut c_void, *mut *mut c_void) -> HRESULT;

struct Api {
    startup: Startup,
    shutdown: Shutdown,
    attributes: Create,
    media_type: CreateType,
    file: CreateFile,
    reader: CreateReader,
    enumerate: Enumerate,
}

fn api() -> Result<&'static Api, Failure> {
    static API: OnceLock<Result<Api, Failure>> = OnceLock::new();
    API.get_or_init(|| {
        // SAFETY: the names and signatures below are Media Foundation's
        // documented exports; the libraries come from the system folder only.
        unsafe {
            let load = |name: PCWSTR| {
                LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                    .map_err(|_| "Media Foundation isn't installed on this Windows.".to_string())
            };
            let platform = load(w!("mfplat.dll"))?;
            let readwrite = load(w!("mfreadwrite.dll"))?;
            macro_rules! find {
                ($module:expr, $name:literal, $kind:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(
                        GetProcAddress($module, PCSTR(concat!($name, "\0").as_ptr()))
                            .ok_or_else(|| format!("Media Foundation lacks {}.", $name))?,
                    )
                };
            }
            Ok(Api {
                startup: find!(platform, "MFStartup", Startup),
                shutdown: find!(platform, "MFShutdown", Shutdown),
                attributes: find!(platform, "MFCreateAttributes", Create),
                media_type: find!(platform, "MFCreateMediaType", CreateType),
                file: find!(platform, "MFCreateFile", CreateFile),
                enumerate: find!(platform, "MFTEnumEx", Enumerate),
                reader: find!(
                    readwrite,
                    "MFCreateSourceReaderFromByteStream",
                    CreateReader
                ),
            })
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn check(result: HRESULT, what: &str) -> Result<(), Failure> {
    if result.is_ok() {
        Ok(())
    } else {
        Err(format!("{what} (Windows error {:#010x})", result.0 as u32))
    }
}

/// Media Foundation and COM, started for as long as this value lives. Declare
/// it after the objects that use it, so they are released first.
struct Runtime {
    com: bool,
    api: &'static Api,
}

impl Runtime {
    fn start() -> Result<Self, Failure> {
        let api = api()?;
        // SAFETY: paired with `Drop`. S_FALSE (already started) counts as success.
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            if let Err(e) = check(
                (api.startup)(MF_VERSION, MFSTARTUP_FULL),
                "Media Foundation didn't start",
            ) {
                if com {
                    CoUninitialize();
                }
                return Err(e);
            }
            Ok(Self { com, api })
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: matches the calls made in `start`.
        unsafe {
            let _ = (self.api.shutdown)();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// Whether Windows lists a decoder for this kind of stream. A listed decoder
/// can still refuse a particular file; opening it reports that.
pub(crate) fn can_decode(kind: Kind) -> bool {
    let (category, major, sub) = match kind {
        Kind::H264 => (
            MFT_CATEGORY_VIDEO_DECODER,
            MFMediaType_Video,
            MFVideoFormat_H264,
        ),
        Kind::Hevc => (
            MFT_CATEGORY_VIDEO_DECODER,
            MFMediaType_Video,
            MFVideoFormat_HEVC,
        ),
        Kind::Aac => (
            MFT_CATEGORY_AUDIO_DECODER,
            MFMediaType_Audio,
            MFAudioFormat_AAC,
        ),
    };
    let flags = MFT_ENUM_FLAG_SYNCMFT.0
        | MFT_ENUM_FLAG_ASYNCMFT.0
        | MFT_ENUM_FLAG_HARDWARE.0
        | MFT_ENUM_FLAG_LOCALMFT.0
        | MFT_ENUM_FLAG_FIELDOFUSE.0;
    let info = MFT_REGISTER_TYPE_INFO {
        guidMajorType: major,
        guidSubtype: sub,
    };
    listed(category, flags, &info, std::ptr::null())
}

/// The bitrates, in kbps, at which Windows' encoder makes plain AAC (AAC-LC)
/// for this many channels at this sample rate. Older versions stop at 192. Newer ones go on to 320,
/// and below 96 kbps they switch to HE-AAC, which is left out here because
/// many programs read only half of its sound. Empty when Windows doesn't say.
pub(crate) fn aac_bitrates(channels: u32, rate: u32) -> Vec<u32> {
    let Ok(runtime) = Runtime::start() else {
        return Vec::new();
    };
    // SAFETY: the documented signature of an export of a system library; the
    // collection and its types are owned by the wrappers that release them,
    // before `runtime` ends.
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("mf.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else {
            return Vec::new();
        };
        let Some(entry) = GetProcAddress(
            library,
            PCSTR(c"MFTranscodeGetAudioOutputAvailableTypes".as_ptr().cast()),
        ) else {
            return Vec::new();
        };
        let list_types =
            std::mem::transmute::<unsafe extern "system" fn() -> isize, AudioTypes>(entry);
        let mut list: *mut c_void = std::ptr::null_mut();
        let flags = (MFT_ENUM_FLAG_SYNCMFT.0 | MFT_ENUM_FLAG_LOCALMFT.0) as u32;
        if list_types(&MFAudioFormat_AAC, flags, std::ptr::null_mut(), &mut list).is_err()
            || list.is_null()
        {
            return Vec::new();
        }
        let types = IMFCollection::from_raw(list);
        let mut found: Vec<u32> = (0..types.GetElementCount().unwrap_or(0))
            .filter_map(|i| types.GetElement(i).ok()?.cast::<IMFMediaType>().ok())
            .filter(|t| {
                t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS) == Ok(channels)
                    && t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND) == Ok(rate)
            })
            .filter_map(|t| t.GetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND).ok())
            .map(|bytes| bytes * 8 / 1000)
            .filter(|kbps| *kbps >= 96)
            .collect();
        drop(types);
        drop(runtime);
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Whether Windows lists an HEVC encoder: its own, or the graphics chip's. A
/// listed encoder can still refuse to work, so callers try it before use.
pub(crate) fn lists_hevc_encoder(hardware: bool) -> bool {
    let info = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_HEVC,
    };
    let flags = if hardware {
        MFT_ENUM_FLAG_HARDWARE.0
    } else {
        MFT_ENUM_FLAG_SYNCMFT.0
    };
    listed(MFT_CATEGORY_VIDEO_ENCODER, flags, std::ptr::null(), &info)
}

/// Whether Windows has a transform of this category for these stream types.
fn listed(
    category: GUID,
    flags: i32,
    input: *const MFT_REGISTER_TYPE_INFO,
    output: *const MFT_REGISTER_TYPE_INFO,
) -> bool {
    let Ok(runtime) = Runtime::start() else {
        return false;
    };
    let mut list: *mut *mut c_void = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: `list` receives a CoTaskMem array of `count` activation objects
    // that this function releases and frees.
    unsafe {
        let listed =
            (runtime.api.enumerate)(category, flags as u32, input, output, &mut list, &mut count);
        if listed.is_err() {
            return false;
        }
        if !list.is_null() {
            for i in 0..count as usize {
                let item = *list.add(i);
                if !item.is_null() {
                    drop(IMFActivate::from_raw(item));
                }
            }
            CoTaskMemFree(Some(list as *const c_void));
        }
        count > 0
    }
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn open_reader(runtime: &Runtime, path: &Path) -> Result<IMFSourceReader, Failure> {
    let api = runtime.api;
    let name = wide(path);
    // SAFETY: each out-pointer receives one owned interface, adopted at once.
    unsafe {
        let mut raw = std::ptr::null_mut();
        check(
            (api.file)(
                MF_ACCESSMODE_READ,
                MF_OPENMODE_FAIL_IF_NOT_EXIST,
                MF_FILEFLAGS_NONE,
                PCWSTR(name.as_ptr()),
                &mut raw,
            ),
            "Windows couldn't open the file",
        )?;
        let stream = IMFByteStream::from_raw(raw);
        let mut raw = std::ptr::null_mut();
        check((api.attributes)(&mut raw, 1), "Media Foundation attributes")?;
        let attributes = IMFAttributes::from_raw(raw);
        attributes
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|e| e.to_string())?;
        let mut raw = std::ptr::null_mut();
        check(
            (api.reader)(stream.as_raw(), attributes.as_raw(), &mut raw),
            "Windows can't open this kind of file",
        )?;
        Ok(IMFSourceReader::from_raw(raw))
    }
}

fn new_type(runtime: &Runtime) -> Result<IMFMediaType, Failure> {
    // SAFETY: the out-pointer receives one owned interface.
    unsafe {
        let mut raw = std::ptr::null_mut();
        check(
            (runtime.api.media_type)(&mut raw),
            "Media Foundation media type",
        )?;
        Ok(IMFMediaType::from_raw(raw))
    }
}

/// Moves to the last key picture at or before `span`'s start.
fn seek(reader: &IMFSourceReader, span: Span) -> Result<(), Failure> {
    if span.from() <= 0.0 {
        return Ok(());
    }
    let position = PROPVARIANT::from((span.from() * 1e7) as i64);
    // SAFETY: the null GUID means 100-nanosecond units, as the value is.
    unsafe { reader.SetCurrentPosition(&GUID::zeroed(), &position) }
        .map_err(|e| format!("Windows couldn't go to that time: {e}"))
}

fn pair(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}

/// The layouts to ask for, best first. For HEVC the decoder's own come first,
/// 10-bit before 8-bit: Windows also offers to turn 10-bit pictures into YUY2,
/// but gets their colours wrong.
fn layouts(hevc: bool) -> [Layout; 3] {
    if hevc {
        [Layout::P010, Layout::Nv12, Layout::Yuy2]
    } else {
        [Layout::Yuy2, Layout::Nv12, Layout::P010]
    }
}

fn is_hevc(reader: &IMFSourceReader) -> bool {
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    // SAFETY: plain attribute calls on interfaces the caller owns.
    unsafe {
        reader
            .GetNativeMediaType(stream, 0)
            .and_then(|kind| kind.GetGUID(&MF_MT_SUBTYPE))
            .is_ok_and(|kind| kind == MFVideoFormat_HEVC)
    }
}

fn subtype(layout: Layout) -> GUID {
    match layout {
        Layout::Yuy2 => MFVideoFormat_YUY2,
        Layout::Nv12 => MFVideoFormat_NV12,
        Layout::P010 => MFVideoFormat_P010,
    }
}

/// The part of a decoded picture meant to be seen, when the type names one that
/// starts at the top left. Decoders hand over whole blocks: 1088 rows for 1080.
fn shown(kind: &IMFMediaType, (width, height): (u32, u32)) -> Option<(u32, u32)> {
    // An MFVideoArea: two 4-byte offsets, then the width and height.
    let mut area = [0u8; 16];
    // SAFETY: the buffer is as long as it says; the call only fills it.
    unsafe { kind.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut area, None) }.ok()?;
    let word = |at: usize| u32::from_le_bytes(area[at..at + 4].try_into().unwrap());
    padded((width, height), (word(8), word(12))).filter(|_| word(0) == 0 && word(4) == 0)
}

/// `inner` when it is `outer` without a decoder's block padding.
fn padded(outer: (u32, u32), inner: (u32, u32)) -> Option<(u32, u32)> {
    let fits = |outer: u32, inner: u32| inner > 0 && inner <= outer && outer - inner < 64;
    (fits(outer.0, inner.0) && fits(outer.1, inner.1)).then_some(inner)
}

/// The first video track, opened for decoding to uncompressed frames.
pub(crate) struct VideoReader {
    reader: IMFSourceReader,
    pub width: u32,
    pub height: u32,
    pub rate: (u32, u32),
    pub aspect: (u32, u32),
    pub layout: Layout,
    /// The colour matrix, by the media engine's name for it.
    pub matrix: &'static str,
    /// Whether brightness uses the whole 0–255 range, as some phones record.
    pub full_range: bool,
    /// Whether Windows said which range it is.
    pub range_known: bool,
    span: Span,
    stride: usize,
    /// Rows in the first plane, padding included: the colour plane follows.
    rows: usize,
    _runtime: Runtime,
}

impl VideoReader {
    pub(crate) fn open(path: &Path, span: Span) -> Result<Self, Failure> {
        let runtime = Runtime::start()?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let mut refusal = None;
        let mut opened = None;
        for layout in layouts(is_hevc(&open_reader(&runtime, path)?)) {
            let reader = open_reader(&runtime, path)?;
            let out = new_type(&runtime)?;
            // SAFETY: plain attribute calls on interfaces this function owns.
            unsafe {
                reader
                    .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
                    .map_err(|e| e.to_string())?;
                reader
                    .SetStreamSelection(stream, true)
                    .map_err(|_| "This file has no video track Windows can open.".to_string())?;
                out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                    .map_err(|e| e.to_string())?;
                out.SetGUID(&MF_MT_SUBTYPE, &subtype(layout))
                    .map_err(|e| e.to_string())?;
                match reader.SetCurrentMediaType(stream, None, &out) {
                    Ok(()) => {
                        opened = Some((reader, layout));
                        break;
                    }
                    Err(e) => refusal = Some(e.code().0 as u32),
                }
            }
        }
        let Some((reader, layout)) = opened else {
            return Err(format!(
                "Windows has no decoder that opens this video ({:#010x}). For HEVC, Microsoft's \"HEVC Video Extensions\" provide one.",
                refusal.unwrap_or_default()
            ));
        };
        seek(&reader, span)?;
        // SAFETY: plain attribute calls on interfaces this function owns.
        unsafe {
            let current = reader
                .GetCurrentMediaType(stream)
                .map_err(|e| e.to_string())?;
            let (width, height) = pair(
                current
                    .GetUINT64(&MF_MT_FRAME_SIZE)
                    .map_err(|_| "The video doesn't say how large it is.".to_string())?,
            );
            let rows = height as usize;
            let coded_width = width;
            let native = reader.GetNativeMediaType(stream, 0).ok();
            let (width, height) = shown(&current, (width, height))
                .or_else(|| shown(native.as_ref()?, (width, height)))
                .unwrap_or((width, height));
            let rate = current
                .GetUINT64(&MF_MT_FRAME_RATE)
                .map(pair)
                .ok()
                .filter(|(n, d)| *n > 0 && *d > 0)
                .unwrap_or((30, 1));
            let aspect = current
                .GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO)
                .map(pair)
                .ok()
                .filter(|(n, d)| *n > 0 && *d > 0)
                .unwrap_or((1, 1));
            if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
                return Err("The video's size isn't one Filewirl can handle.".into());
            }
            let told = |key: &GUID| {
                [Some(&current), native.as_ref()]
                    .into_iter()
                    .flatten()
                    .find_map(|t| t.GetUINT32(key).ok())
            };
            // Unlabelled video follows the usual rule: HD is BT.709.
            let matrix = match told(&MF_MT_YUV_MATRIX) {
                Some(1) => "bt709",
                Some(2) => "bt601",
                Some(3) => "smpte240m",
                Some(4 | 5) => "bt2020",
                _ if width.min(height) >= 720 => "bt709",
                _ => "bt601",
            };
            // Only planes straight from the decoder keep the file's range.
            let full_range = layout != Layout::Yuy2 && told(&MF_MT_VIDEO_NOMINAL_RANGE) == Some(1);
            // The stride may be negative (bottom-up); YUV pictures are top-down.
            let stride = current
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .map(|s| (s as i32).unsigned_abs() as usize)
                .unwrap_or(0)
                .max(layout.row(coded_width));
            Ok(Self {
                reader,
                width,
                height,
                rate,
                aspect,
                layout,
                matrix,
                full_range,
                range_known: told(&MF_MT_VIDEO_NOMINAL_RANGE).is_some_and(|n| n != 0),
                span,
                stride,
                rows,
                _runtime: runtime,
            })
        }
    }

    /// Leaves out block padding the decoder did not mention, going by the size
    /// the file itself gives. Any other difference is not padding and is kept.
    pub(crate) fn trim_to(&mut self, size: (u32, u32)) {
        if let Some((width, height)) = padded((self.width, self.height), size) {
            (self.width, self.height) = (width, height);
        }
    }

    /// Writes every frame in this reader's layout, without padding, at a
    /// constant frame rate. `go` is asked before each frame; return `false` to
    /// stop. Returns how many frames were written.
    pub(crate) fn pump(
        &mut self,
        sink: &mut dyn Write,
        go: &mut dyn FnMut() -> bool,
    ) -> Result<u64, Stop> {
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let row = self.layout.row(self.width);
        let (colour_row, colour_rows) = self.layout.colour(self.width, self.height);
        let mut frame = Vec::with_capacity(row * self.height as usize + colour_row * colour_rows);
        let mut timeline = Timeline::new(self.rate);
        loop {
            if !go() {
                return Err(Stop::Stopped);
            }
            let mut flags = 0u32;
            let mut time = 0i64;
            let mut sample: Option<IMFSample> = None;
            // SAFETY: out-pointers are locals that outlive the call.
            let read = unsafe {
                self.reader.ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut time),
                    Some(&mut sample),
                )
            };
            read.map_err(|e| Stop::Failed(format!("Windows stopped decoding: {e}")))?;
            if flags & 0x20 != 0 {
                // CURRENTMEDIATYPECHANGED: decoders report this once the stream
                // is known (often before the first picture). The same size
                // with a new stride is fine; another size cannot be piped.
                // SAFETY: plain attribute calls on interfaces this reader owns.
                let changed = unsafe {
                    self.reader.GetCurrentMediaType(stream).ok().and_then(|t| {
                        let size = t.GetUINT64(&MF_MT_FRAME_SIZE).ok().map(pair)?;
                        let stride = t
                            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                            .map(|s| (s as i32).unsigned_abs() as usize)
                            .unwrap_or(0);
                        Some((size, stride))
                    })
                };
                match changed {
                    // Decoders often report the coded size, padded up to a block
                    // boundary (1088 for 1080). The picture sits at the top left,
                    // so rows are read at the new stride and cropped to the
                    // display size already known. Anything bigger is a real change.
                    Some(((w, h), stride))
                        if w >= self.width
                            && h >= self.height
                            && w - self.width < 64
                            && h - self.height < 64 =>
                    {
                        self.stride = stride.max(self.layout.row(w));
                        self.rows = h as usize;
                    }
                    _ => {
                        return Err(Stop::Failed(
                            "The video changes size partway through.".into(),
                        ));
                    }
                }
            }
            // Pictures before the start are only needed to decode the ones after.
            let seconds = time as f64 / 1e7;
            let half = f64::from(self.rate.1) / f64::from(self.rate.0) / 2.0;
            if sample.is_some() && self.span.end.is_some_and(|end| seconds >= end) {
                return Ok(timeline.written());
            }
            if let Some(sample) = sample.filter(|_| seconds + half >= self.span.from()) {
                // SAFETY: the buffer is locked only while its bytes are copied.
                unsafe {
                    let buffer = sample
                        .ConvertToContiguousBuffer()
                        .map_err(|e| Stop::Failed(e.to_string()))?;
                    let mut data = std::ptr::null_mut();
                    let mut length = 0u32;
                    buffer
                        .Lock(&mut data, None, Some(&mut length))
                        .map_err(|e| Stop::Failed(e.to_string()))?;
                    let colour_start = self.stride * self.rows;
                    let needed = if colour_rows == 0 {
                        self.stride * (self.height as usize - 1) + row
                    } else {
                        colour_start + self.stride * (colour_rows - 1) + colour_row
                    };
                    let ok = (length as usize) >= needed && !data.is_null();
                    if ok {
                        let bytes = std::slice::from_raw_parts(data, length as usize);
                        frame.clear();
                        for y in 0..self.height as usize {
                            frame.extend_from_slice(&bytes[y * self.stride..y * self.stride + row]);
                        }
                        for y in 0..colour_rows {
                            let at = colour_start + y * self.stride;
                            frame.extend_from_slice(&bytes[at..at + colour_row]);
                        }
                    }
                    let _ = buffer.Unlock();
                    if !ok {
                        return Err(Stop::Failed(
                            "Windows returned a frame of an unexpected size.".into(),
                        ));
                    }
                }
                timeline.place(seconds, &mut frame, sink)?;
                if self.span.single {
                    return Ok(timeline.written());
                }
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(timeline.written());
            }
        }
    }
}

/// The first audio track, decoded to 16-bit PCM and written as raw
/// little-endian samples. Returns the sample rate and channel count, or
/// `None` when the file has no audio Windows can open.
pub(crate) fn decode_audio(
    path: &Path,
    span: Span,
    out: &mut dyn Write,
    go: &mut dyn FnMut() -> bool,
) -> Result<Option<(u32, u32)>, Stop> {
    let runtime = Runtime::start().map_err(Stop::Failed)?;
    let reader = open_reader(&runtime, path).map_err(Stop::Failed)?;
    let stream = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
    let wanted = new_type(&runtime).map_err(Stop::Failed)?;
    // SAFETY: plain attribute calls on interfaces this function owns.
    let (rate, channels) = unsafe {
        reader
            .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        if reader.SetStreamSelection(stream, true).is_err() {
            return Ok(None);
        }
        wanted
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        wanted
            .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        wanted
            .SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        reader
            .SetCurrentMediaType(stream, None, &wanted)
            .map_err(|_| Stop::Failed("Windows has no decoder for this sound.".into()))?;
        let current = reader
            .GetCurrentMediaType(stream)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        let rate = current
            .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        let channels = current
            .GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        (rate, channels)
    };
    if rate == 0 || channels == 0 || channels > 8 {
        return Err(Stop::Failed(
            "The sound's format isn't one Filewirl can handle.".into(),
        ));
    }
    seek(&reader, span).map_err(Stop::Failed)?;
    let bytes_at = |seconds: f64| {
        (seconds.max(0.0) * f64::from(rate)).round() as usize * channels as usize * 2
    };
    loop {
        if !go() {
            return Err(Stop::Stopped);
        }
        let mut flags = 0u32;
        let mut time = 0i64;
        let mut sample: Option<IMFSample> = None;
        // SAFETY: out-pointers are locals that outlive the call.
        unsafe {
            reader
                .ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut time),
                    Some(&mut sample),
                )
                .map_err(|e| Stop::Failed(format!("Windows stopped decoding: {e}")))?;
        }
        if let Some(sample) = sample {
            // SAFETY: the buffer is locked only while its bytes are copied out.
            unsafe {
                let buffer = sample
                    .ConvertToContiguousBuffer()
                    .map_err(|e| Stop::Failed(e.to_string()))?;
                let mut data = std::ptr::null_mut();
                let mut length = 0u32;
                buffer
                    .Lock(&mut data, None, Some(&mut length))
                    .map_err(|e| Stop::Failed(e.to_string()))?;
                let begins = time as f64 / 1e7;
                let length = length as usize;
                let first = bytes_at(span.from() - begins).min(length);
                let last = span
                    .end
                    .map_or(length, |end| bytes_at(end - begins).min(length))
                    .max(first);
                let written = if data.is_null() {
                    Ok(())
                } else {
                    out.write_all(&std::slice::from_raw_parts(data, length)[first..last])
                };
                let _ = buffer.Unlock();
                written.map_err(|_| Stop::Stopped)?;
                if span.end.is_some_and(|end| begins >= end) {
                    return Ok(Some((rate, channels)));
                }
            }
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Ok(Some((rate, channels)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what this Windows lists and how its decoders answer, so a CI log
    /// shows why a phone video did or didn't open.
    #[test]
    fn windows_describes_its_video_codecs() {
        for (name, kind) in [
            ("H.264", Kind::H264),
            ("HEVC", Kind::Hevc),
            ("AAC", Kind::Aac),
        ] {
            println!("decoder listed for {name}: {}", can_decode(kind));
        }
        for hardware in [false, true] {
            println!(
                "HEVC encoder listed (hardware {hardware}): {}",
                lists_hevc_encoder(hardware)
            );
        }
        for (channels, rate) in [(1, 44_100), (1, 48_000), (2, 44_100), (2, 48_000)] {
            println!(
                "plain AAC bitrates, {channels} channel(s) at {rate} Hz: {:?}",
                aac_bitrates(channels, rate)
            );
        }
        let Ok(runtime) = Runtime::start() else {
            println!("Media Foundation isn't here");
            return;
        };
        let clips = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codecs");
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        for name in [
            "h264-aac.mp4",
            "hevc-aac.mp4",
            "hevc-1080.mp4",
            "hevc-hdr.mp4",
        ] {
            for layout in layouts(true) {
                let reader = open_reader(&runtime, &clips.join(name)).unwrap();
                let out = new_type(&runtime).unwrap();
                // SAFETY: plain calls on interfaces this test owns.
                unsafe {
                    out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
                    out.SetGUID(&MF_MT_SUBTYPE, &subtype(layout)).unwrap();
                    let native = reader
                        .GetNativeMediaType(stream, 0)
                        .and_then(|t| t.GetGUID(&MF_MT_SUBTYPE));
                    println!(
                        "{name} ({native:?}) as {layout:?}: {:?}",
                        reader.SetCurrentMediaType(stream, None, &out)
                    );
                }
            }
            match VideoReader::open(&clips.join(name), Span::default()) {
                Ok(r) => println!(
                    "{name} opened as {:?}: {}x{}, {} rows of {} bytes, {}",
                    r.layout, r.width, r.height, r.rows, r.stride, r.matrix
                ),
                Err(why) => println!("{name} did not open: {why}"),
            }
        }
    }
}
