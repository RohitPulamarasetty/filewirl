//! HEIC/HEIF through libheif, loaded at run time (Linux, other Unix systems and
//! Windows). Nothing from libheif, libde265 or x265 is bundled or
//! linked: if the library or its HEVC plugins are missing, the codec reports
//! itself unavailable and the caller says so.
//!
//! Decoding asks for the image as stored (`ignore_transformations`), because
//! the caller applies the clean aperture, rotation and mirroring itself.
use crate::Error;
use image::{DynamicImage, RgbImage, RgbaImage};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

#[repr(C)]
#[derive(Clone, Copy)]
struct HeifError {
    code: u32,
    subcode: u32,
    message: *const c_char,
}

#[repr(C)]
struct Writer {
    api_version: c_int,
    write: unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_void) -> HeifError,
}

const COLORSPACE_RGB: c_int = 1;
const CHROMA_RGB: c_int = 10;
const CHROMA_RGBA: c_int = 11;
const CHANNEL_INTERLEAVED: c_int = 10;
const COMPRESSION_HEVC: c_int = 1;

type Ptr = *mut c_void;

/// The libheif entry points Filewirl uses, resolved once.
struct Lib {
    context_alloc: unsafe extern "C" fn() -> Ptr,
    context_free: unsafe extern "C" fn(Ptr),
    have_decoder: Option<unsafe extern "C" fn(c_int) -> c_int>,
    read_from_memory: unsafe extern "C" fn(Ptr, *const c_void, usize, *const c_void) -> HeifError,
    primary_handle: unsafe extern "C" fn(Ptr, *mut Ptr) -> HeifError,
    handle_release: unsafe extern "C" fn(Ptr),
    options_alloc: unsafe extern "C" fn() -> Ptr,
    options_free: unsafe extern "C" fn(Ptr),
    decode_image: unsafe extern "C" fn(Ptr, *mut Ptr, c_int, c_int, Ptr) -> HeifError,
    image_release: unsafe extern "C" fn(Ptr),
    plane_readonly: unsafe extern "C" fn(Ptr, c_int, *mut c_int) -> *const u8,
    image_width: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    image_height: unsafe extern "C" fn(Ptr, c_int) -> c_int,
    encoder_for_format: unsafe extern "C" fn(Ptr, c_int, *mut Ptr) -> HeifError,
    encoder_quality: unsafe extern "C" fn(Ptr, c_int) -> HeifError,
    encoder_release: unsafe extern "C" fn(Ptr),
    image_create: unsafe extern "C" fn(c_int, c_int, c_int, c_int, *mut Ptr) -> HeifError,
    image_add_plane: unsafe extern "C" fn(Ptr, c_int, c_int, c_int, c_int) -> HeifError,
    plane: unsafe extern "C" fn(Ptr, c_int, *mut c_int) -> *mut u8,
    encode_image: unsafe extern "C" fn(Ptr, Ptr, Ptr, *const c_void, *mut Ptr) -> HeifError,
    write: unsafe extern "C" fn(Ptr, *const Writer, Ptr) -> HeifError,
}

/// Opens the system's libheif without searching the current folder or `PATH`.
#[cfg(unix)]
fn open_library() -> *mut c_void {
    for name in [c"libheif.so.1", c"libheif.so", c"libheif.1.dylib"] {
        // SAFETY: a NUL-terminated library name; the handle is never closed.
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if !handle.is_null() {
            return handle;
        }
    }
    std::ptr::null_mut()
}

/// Windows: only the folder holding the program and System32 are searched, so
/// a planted DLL in the current folder or on `PATH` is never loaded. A copy of
/// libheif placed beside the program (with its dependencies) is what enables
/// HEIC.
#[cfg(windows)]
fn open_library() -> *mut c_void {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    else {
        return std::ptr::null_mut();
    };
    for name in ["libheif.dll", "heif.dll", "libheif-1.dll"] {
        let wide: Vec<u16> = folder
            .join(name)
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        // SAFETY: `wide` is a NUL-terminated absolute path; the module is never freed.
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_APPLICATION_DIR
                    | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR
                    | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if !handle.is_null() {
            return handle.cast();
        }
    }
    std::ptr::null_mut()
}

#[cfg(unix)]
unsafe fn find_symbol(handle: *mut c_void, name: &str) -> *mut c_void {
    // SAFETY: `name` is NUL-terminated and `handle` is a live library.
    unsafe { libc::dlsym(handle, name.as_ptr().cast()) }
}

#[cfg(windows)]
unsafe fn find_symbol(handle: *mut c_void, name: &str) -> *mut c_void {
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
    // SAFETY: `name` is NUL-terminated and `handle` is a live module.
    unsafe { GetProcAddress(handle.cast(), name.as_ptr()) }
        .map_or(std::ptr::null_mut(), |f| f as *mut c_void)
}

/// Resolves a function in the loaded library.
///
/// # Safety
/// `T` must be the `extern "C"` function pointer type the symbol really has,
/// and `name` must end in NUL.
unsafe fn function<T: Copy>(handle: *mut c_void, name: &str) -> Option<T> {
    assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<*mut c_void>());
    // SAFETY: the caller guarantees `name` ends in NUL.
    let found = unsafe { find_symbol(handle, name) };
    if found.is_null() {
        return None;
    }
    // SAFETY: sizes match (asserted) and the caller vouches for the type.
    Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&found) })
}

fn load() -> Option<Lib> {
    let handle = open_library();
    if handle.is_null() {
        return None;
    }
    macro_rules! symbol {
        ($name:literal) => {
            // SAFETY: `handle` is a live library and the target type is the C
            // signature libheif documents for this name.
            unsafe { function(handle, concat!($name, "\0"))? }
        };
    }
    Some(Lib {
        // SAFETY: as for the names below. A build without it is still usable.
        have_decoder: unsafe { function(handle, "heif_have_decoder_for_format\0") },
        context_alloc: symbol!("heif_context_alloc"),
        context_free: symbol!("heif_context_free"),
        read_from_memory: symbol!("heif_context_read_from_memory_without_copy"),
        primary_handle: symbol!("heif_context_get_primary_image_handle"),
        handle_release: symbol!("heif_image_handle_release"),
        options_alloc: symbol!("heif_decoding_options_alloc"),
        options_free: symbol!("heif_decoding_options_free"),
        decode_image: symbol!("heif_decode_image"),
        image_release: symbol!("heif_image_release"),
        plane_readonly: symbol!("heif_image_get_plane_readonly"),
        image_width: symbol!("heif_image_get_width"),
        image_height: symbol!("heif_image_get_height"),
        encoder_for_format: symbol!("heif_context_get_encoder_for_format"),
        encoder_quality: symbol!("heif_encoder_set_lossy_quality"),
        encoder_release: symbol!("heif_encoder_release"),
        image_create: symbol!("heif_image_create"),
        image_add_plane: symbol!("heif_image_add_plane"),
        plane: symbol!("heif_image_get_plane"),
        encode_image: symbol!("heif_context_encode_image"),
        write: symbol!("heif_context_write"),
    })
}

fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(load).as_ref()
}

/// Whether libheif is here with something that decodes HEVC. Distributions
/// ship the library and its decoder as separate packages, and the library
/// alone opens a photo's container but none of its pixels.
pub(super) fn can_decode() -> bool {
    lib().is_some_and(|lib| {
        lib.have_decoder.is_none_or(|have| {
            // SAFETY: takes a plain enum value.
            unsafe { have(COMPRESSION_HEVC) != 0 }
        })
    })
}

fn message(error: HeifError) -> String {
    if error.message.is_null() {
        return format!("error {}.{}", error.code, error.subcode);
    }
    // SAFETY: libheif returns a static NUL-terminated string.
    unsafe { CStr::from_ptr(error.message) }
        .to_string_lossy()
        .into_owned()
}

/// Owns a libheif object and releases it with the function it was made for.
struct Owned {
    pointer: Ptr,
    release: unsafe extern "C" fn(Ptr),
}
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.pointer.is_null() {
            // SAFETY: the pointer came from the matching constructor, once.
            unsafe { (self.release)(self.pointer) }
        }
    }
}

fn check(error: HeifError, what: &str) -> Result<(), Error> {
    if error.code == 0 {
        Ok(())
    } else {
        Err(Error::InvalidInput(format!("{what}: {}", message(error))))
    }
}

pub(super) fn decode(
    bytes: &[u8],
    clean_width: u32,
    clean_height: u32,
    alpha: bool,
) -> Result<DynamicImage, Error> {
    let lib = lib().ok_or_else(super::unavailable)?;
    // SAFETY: every pointer below comes from libheif and is owned by a guard;
    // `bytes` outlives the context (it is read without copying) because the
    // guards drop before this function returns.
    unsafe {
        let context = Owned {
            pointer: (lib.context_alloc)(),
            release: lib.context_free,
        };
        if context.pointer.is_null() {
            return Err(Error::InvalidOutput);
        }
        check(
            (lib.read_from_memory)(
                context.pointer,
                bytes.as_ptr().cast(),
                bytes.len(),
                std::ptr::null(),
            ),
            "The HEIC file could not be read",
        )?;
        let mut handle = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.handle_release,
        };
        check(
            (lib.primary_handle)(context.pointer, &mut handle.pointer),
            "The HEIC file has no main image",
        )?;
        let options = Owned {
            pointer: (lib.options_alloc)(),
            release: lib.options_free,
        };
        if !options.pointer.is_null() {
            // `ignore_transformations` is the byte after `version`.
            *options.pointer.cast::<u8>().add(1) = 1;
        }
        let mut image = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.image_release,
        };
        let chroma = if alpha { CHROMA_RGBA } else { CHROMA_RGB };
        let decoded = (lib.decode_image)(
            handle.pointer,
            &mut image.pointer,
            COLORSPACE_RGB,
            chroma,
            options.pointer,
        );
        if decoded.code != 0 {
            // Missing HEVC decoder plugins are the usual cause: say so.
            return Err(Error::CodecUnavailable(format!(
                "libheif could not decode this photo ({}). Install its HEVC decoder (for example the libde265 plugin) and try again.",
                message(decoded)
            )));
        }
        let (w, h) = (
            (lib.image_width)(image.pointer, CHANNEL_INTERLEAVED),
            (lib.image_height)(image.pointer, CHANNEL_INTERLEAVED),
        );
        // The picture is at its coded size (transformations are ignored). That
        // is never smaller than the clean size the caller asked about, and the
        // caller crops it; it must still fit the same admission limits.
        let (width, height) = (w.max(0) as u32, h.max(0) as u32);
        if width == 0 || height == 0 || width < clean_width || height < clean_height {
            return Err(Error::InvalidOutput);
        }
        crate::modern::admit_size(width, height)?;
        let mut stride: c_int = 0;
        let plane = (lib.plane_readonly)(image.pointer, CHANNEL_INTERLEAVED, &mut stride);
        if plane.is_null() || stride <= 0 {
            return Err(Error::InvalidOutput);
        }
        let (per, row) = (if alpha { 4 } else { 3 }, width as usize);
        let mut pixels = Vec::with_capacity(row * height as usize * per);
        for y in 0..height as usize {
            pixels.extend_from_slice(std::slice::from_raw_parts(
                plane.add(y * stride as usize),
                row * per,
            ));
        }
        if alpha {
            Ok(DynamicImage::ImageRgba8(
                RgbaImage::from_raw(width, height, pixels).ok_or(Error::InvalidOutput)?,
            ))
        } else {
            Ok(DynamicImage::ImageRgb8(
                RgbImage::from_raw(width, height, pixels).ok_or(Error::InvalidOutput)?,
            ))
        }
    }
}

pub(super) fn can_encode() -> bool {
    let Some(lib) = lib() else { return false };
    // SAFETY: guards own the context and encoder.
    unsafe {
        let context = Owned {
            pointer: (lib.context_alloc)(),
            release: lib.context_free,
        };
        if context.pointer.is_null() {
            return false;
        }
        let mut encoder = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.encoder_release,
        };
        (lib.encoder_for_format)(context.pointer, COMPRESSION_HEVC, &mut encoder.pointer).code == 0
            && !encoder.pointer.is_null()
    }
}

unsafe extern "C" fn collect(
    _: *mut c_void,
    data: *const c_void,
    size: usize,
    sink: *mut c_void,
) -> HeifError {
    // SAFETY: `sink` is the `Vec` passed to `heif_context_write`; `data` has `size` bytes.
    unsafe {
        (*sink.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(data.cast(), size))
    };
    HeifError {
        code: 0,
        subcode: 0,
        // libheif rejects a success result whose text is null.
        message: c"Success".as_ptr(),
    }
}

pub(super) fn encode(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, Error> {
    let lib = lib().ok_or_else(super::encode_unavailable)?;
    let alpha = img.color().has_alpha();
    let (width, height) = (img.width(), img.height());
    let (w, h) = (
        c_int::try_from(width).map_err(|_| Error::TooLarge)?,
        c_int::try_from(height).map_err(|_| Error::TooLarge)?,
    );
    let (raw, per) = if alpha {
        (img.to_rgba8().into_raw(), 4usize)
    } else {
        (img.to_rgb8().into_raw(), 3usize)
    };
    let mut out: Vec<u8> = Vec::new();
    // SAFETY: guards own every libheif object; plane writes stay inside
    // `stride * height` bytes that libheif allocated for the plane.
    unsafe {
        let context = Owned {
            pointer: (lib.context_alloc)(),
            release: lib.context_free,
        };
        let mut encoder = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.encoder_release,
        };
        let found =
            (lib.encoder_for_format)(context.pointer, COMPRESSION_HEVC, &mut encoder.pointer);
        if found.code != 0 || encoder.pointer.is_null() {
            return Err(super::encode_unavailable());
        }
        check(
            (lib.encoder_quality)(encoder.pointer, c_int::from(quality.clamp(1, 100))),
            "The HEIC quality was refused",
        )?;
        let mut image = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.image_release,
        };
        let chroma = if alpha { CHROMA_RGBA } else { CHROMA_RGB };
        check(
            (lib.image_create)(w, h, COLORSPACE_RGB, chroma, &mut image.pointer),
            "The picture could not be prepared",
        )?;
        check(
            (lib.image_add_plane)(image.pointer, CHANNEL_INTERLEAVED, w, h, 8),
            "The picture could not be prepared",
        )?;
        let mut stride: c_int = 0;
        let plane = (lib.plane)(image.pointer, CHANNEL_INTERLEAVED, &mut stride);
        if plane.is_null() || (stride as usize) < width as usize * per {
            return Err(Error::InvalidOutput);
        }
        for y in 0..height as usize {
            std::ptr::copy_nonoverlapping(
                raw.as_ptr().add(y * width as usize * per),
                plane.add(y * stride as usize),
                width as usize * per,
            );
        }
        let mut handle = Owned {
            pointer: std::ptr::null_mut(),
            release: lib.handle_release,
        };
        check(
            (lib.encode_image)(
                context.pointer,
                image.pointer,
                encoder.pointer,
                std::ptr::null(),
                &mut handle.pointer,
            ),
            "The HEIC encoder failed",
        )?;
        let writer = Writer {
            api_version: 1,
            write: collect,
        };
        check(
            (lib.write)(context.pointer, &writer, (&raw mut out).cast()),
            "The HEIC file could not be written",
        )?;
    }
    Ok(out)
}
