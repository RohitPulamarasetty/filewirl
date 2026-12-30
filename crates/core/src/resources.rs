//! Resource-aware limits for batch work.
//!
//! Filewirl should feel the same on a 4 GB laptop and a 32 GB workstation, so
//! the number of files processed at once and the size of on-screen previews are
//! derived from what the computer actually has, never from a fixed constant.
//! The choice of mode never changes output quality, only how much of the
//! computer a job may use at one time.

use serde::{Deserialize, Serialize};
use std::str::FromStr;

const MIB: u64 = 1024 * 1024;
/// Assumed when the operating system will not say, so unknown means careful.
const ASSUMED_MEMORY: u64 = 4 * 1024 * MIB;
/// Memory kept free for the operating system and the Filewirl interface.
const RESERVED_MEMORY: u64 = 768 * MIB;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PerformanceMode {
    /// Choose from the detected hardware. The default.
    #[default]
    Automatic,
    /// One file at a time and smaller previews, for older or busy computers.
    ResourceSaver,
    /// Use most of the available cores and memory.
    MaxPerformance,
}

impl FromStr for PerformanceMode {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        match value {
            "automatic" | "auto" => Ok(Self::Automatic),
            "resource-saver" | "saver" => Ok(Self::ResourceSaver),
            "maximum" | "max-performance" | "max" => Ok(Self::MaxPerformance),
            other => Err(format!(
                "unknown performance mode {other:?}; use automatic, resource-saver or maximum"
            )),
        }
    }
}

/// What the computer has right now. `None` means the system did not report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemResources {
    pub cpus: usize,
    pub total_memory: Option<u64>,
    pub available_memory: Option<u64>,
}

impl SystemResources {
    pub fn detect() -> Self {
        let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
        let (total_memory, available_memory) = memory();
        Self {
            cpus,
            total_memory,
            available_memory,
        }
    }
}

/// What one decoded picture may take on any computer.
pub(crate) const MIN_PICTURE_MEMORY: u64 = 2 * 1024 * MIB;

/// Memory one decoded picture may take: half of what the computer has. Never
/// under 2 GiB, which ordinary phone photos and long screenshots need, and
/// never over 16 GiB, so a crafted file can't fill a large workstation.
pub fn picture_memory() -> u64 {
    static BYTES: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *BYTES.get_or_init(|| picture_share(SystemResources::detect().total_memory))
}

fn picture_share(total: Option<u64>) -> u64 {
    (total.unwrap_or(ASSUMED_MEMORY) / 2).clamp(MIN_PICTURE_MEMORY, 16 * 1024 * MIB)
}

/// The most memory one worker process may take: everything the computer has,
/// and never under 8 GiB. Real jobs stay far below it.
pub fn process_ceiling() -> usize {
    let total = SystemResources::detect().total_memory;
    usize::try_from(total.unwrap_or(0).max(8 * 1024 * MIB)).unwrap_or(usize::MAX)
}

/// How much work one batch may do at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ProcessingPlan {
    /// Files processed at the same time. At least one.
    pub workers: usize,
    /// Longest edge of generated previews, in pixels.
    pub preview_edge: u32,
}

/// Choose limits for a batch. `per_job_memory` is the caller's estimate of the
/// peak memory one worker needs for the largest file in the batch.
pub fn plan(mode: PerformanceMode, system: SystemResources, per_job_memory: u64) -> ProcessingPlan {
    let per_job = per_job_memory.max(16 * MIB);
    let total = system.total_memory.unwrap_or(ASSUMED_MEMORY);
    // Free memory is a better guide than installed memory, but never trust a
    // reading that claims more than the computer has.
    let free = system.available_memory.map_or(total / 2, |a| a.min(total));
    let by_memory = |reserve: u64| (free.saturating_sub(reserve) / per_job).max(1) as usize;
    let cpus = system.cpus.max(1);
    match mode {
        PerformanceMode::ResourceSaver => ProcessingPlan {
            workers: 1,
            preview_edge: 1024,
        },
        PerformanceMode::Automatic => ProcessingPlan {
            // Leave a core for the interface and cap at four: beyond that,
            // disks and memory bandwidth, not cores, limit most file work.
            workers: (cpus.saturating_sub(1))
                .clamp(1, 4)
                .min(by_memory(RESERVED_MEMORY)),
            preview_edge: if total < 6 * 1024 * MIB { 1280 } else { 2048 },
        },
        PerformanceMode::MaxPerformance => ProcessingPlan {
            workers: cpus.min(by_memory(RESERVED_MEMORY / 2)),
            preview_edge: 2048,
        },
    }
}

#[cfg(target_os = "linux")]
fn memory() -> (Option<u64>, Option<u64>) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (None, None);
    };
    let field = |name: &str| {
        text.lines()
            .find_map(|line| {
                line.strip_prefix(name)?
                    .trim()
                    .strip_suffix("kB")?
                    .trim()
                    .parse::<u64>()
                    .ok()
            })
            .map(|kb| kb * 1024)
    };
    let (total, available) = (field("MemTotal:"), field("MemAvailable:"));
    // Containers and virtual machines limit memory below what /proc/meminfo shows.
    match cgroup_limit() {
        Some(limit) => (
            total.map(|t| t.min(limit)).or(Some(limit)),
            available.map(|a| a.min(limit)),
        ),
        None => (total, available),
    }
}

/// The cgroup v2 or v1 memory limit, when one is set.
#[cfg(target_os = "linux")]
fn cgroup_limit() -> Option<u64> {
    [
        "/sys/fs/cgroup/memory.max",
        "/sys/fs/cgroup/memory/memory.limit_in_bytes",
    ]
    .iter()
    .find_map(|path| parse_limit(&std::fs::read_to_string(path).ok()?))
}

/// "max" and absurdly large values mean unlimited.
#[cfg(any(target_os = "linux", test))]
fn parse_limit(text: &str) -> Option<u64> {
    let value = text.trim().parse::<u64>().ok()?;
    (value < 1 << 50).then_some(value)
}

#[cfg(target_os = "macos")]
fn memory() -> (Option<u64>, Option<u64>) {
    // Installed memory from sysctl; the pages the system can hand out without
    // swapping (free, inactive and speculative) from the Mach VM statistics.
    let mut total: u64 = 0;
    let mut size = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    // SAFETY: the name is NUL-terminated and `total`/`size` describe one u64.
    let ok = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut total).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    } == 0;
    if !ok || total == 0 {
        return (None, None);
    }
    (Some(total), mach_available())
}

#[cfg(target_os = "macos")]
fn mach_available() -> Option<u64> {
    let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = (std::mem::size_of::<libc::vm_statistics64>()
        / std::mem::size_of::<libc::integer_t>())
        as libc::mach_msg_type_number_t;
    // SAFETY: `stats` is a writable vm_statistics64 and `count` is its length in words.
    #[allow(deprecated)]
    let status = unsafe {
        libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_VM_INFO64,
            (&raw mut stats).cast(),
            &raw mut count,
        )
    };
    if status != 0 {
        return None;
    }
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64;
    let pages = u64::from(stats.free_count)
        + u64::from(stats.inactive_count)
        + u64::from(stats.speculative_count);
    Some(pages * page)
}

#[cfg(windows)]
fn memory() -> (Option<u64>, Option<u64>) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: the struct is plain data and its length field is set as the API requires.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return (None, None);
        }
        (Some(status.ullTotalPhys), Some(status.ullAvailPhys))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn memory() -> (Option<u64>, Option<u64>) {
    // Not reported yet on this platform: plans fall back to a careful default.
    (None, None)
}

/// Bytes available to this account on the volume that holds `path`, or `None`
/// when the platform cannot say. A file path is measured through its folder.
pub fn free_space(path: &std::path::Path) -> Option<u64> {
    let folder = if path.is_dir() { path } else { path.parent()? };
    free_space_of(folder)
}

#[cfg(unix)]
fn free_space_of(folder: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    // SAFETY: `c` is a valid NUL-terminated path and `stat` is plain data the call fills in.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut stat) != 0 {
            return None;
        }
        Some((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
    }
}

#[cfg(windows)]
fn free_space_of(folder: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available = 0u64;
    // SAFETY: `wide` is NUL-terminated and the out pointer is valid; the other two are optional.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(available)
}

#[cfg(not(any(unix, windows)))]
fn free_space_of(_folder: &std::path::Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_space_of_a_real_folder_is_reported() {
        let dir = std::env::temp_dir();
        assert!(free_space(&dir).is_some_and(|n| n > 0));
        assert!(
            free_space(&dir.join("no-such-file-xyz")).is_some(),
            "a missing file is measured through its folder"
        );
        assert_eq!(
            free_space(std::path::Path::new("/definitely/not/here/x")),
            None
        );
    }

    fn machine(cpus: usize, gib: u64, free_gib: u64) -> SystemResources {
        SystemResources {
            cpus,
            total_memory: Some(gib * 1024 * MIB),
            available_memory: Some(free_gib * 1024 * MIB),
        }
    }

    #[test]
    fn a_picture_may_take_half_the_memory_within_bounds() {
        let gib = 1024 * MIB;
        for (installed, share) in [(2, 2), (4, 2), (8, 4), (16, 8), (32, 16), (128, 16)] {
            assert_eq!(picture_share(Some(installed * gib)), share * gib);
        }
        assert_eq!(picture_share(None), 2 * gib);
        assert!(crate::max_pixels() >= 268_435_456);
        assert!(process_ceiling() as u64 >= crate::decode_bytes() * 2);
    }

    #[test]
    fn older_laptop_processes_one_file_at_a_time_with_big_images() {
        // 2 cores, 4 GB total, 1.5 GB free, 400 MB per large image.
        let plan = plan(PerformanceMode::Automatic, machine(2, 4, 2), 400 * MIB);
        assert_eq!(plan.workers, 1);
        assert_eq!(plan.preview_edge, 1280);
    }

    #[test]
    fn workstation_runs_several_workers_but_not_every_core() {
        let plan = plan(PerformanceMode::Automatic, machine(16, 32, 24), 200 * MIB);
        assert_eq!(plan.workers, 4);
        assert_eq!(plan.preview_edge, 2048);
    }

    #[test]
    fn memory_limits_workers_even_with_many_cores() {
        let plan = plan(PerformanceMode::Automatic, machine(16, 8, 3), 800 * MIB);
        assert_eq!(plan.workers, 2);
    }

    #[test]
    fn resource_saver_is_always_one_worker_with_smaller_previews() {
        let plan = plan(
            PerformanceMode::ResourceSaver,
            machine(32, 64, 60),
            50 * MIB,
        );
        assert_eq!((plan.workers, plan.preview_edge), (1, 1024));
    }

    #[test]
    fn maximum_uses_cores_but_still_respects_memory() {
        let big = plan(
            PerformanceMode::MaxPerformance,
            machine(8, 32, 28),
            100 * MIB,
        );
        assert_eq!(big.workers, 8);
        let tight = plan(PerformanceMode::MaxPerformance, machine(8, 4, 1), 600 * MIB);
        assert_eq!(tight.workers, 1);
    }

    #[test]
    fn unknown_memory_is_treated_carefully() {
        let unknown = SystemResources {
            cpus: 8,
            total_memory: None,
            available_memory: None,
        };
        let plan = plan(PerformanceMode::Automatic, unknown, 800 * MIB);
        assert_eq!(plan.workers, 1);
        assert_eq!(plan.preview_edge, 1280);
    }

    #[test]
    fn a_reading_above_installed_memory_is_not_trusted() {
        let odd = SystemResources {
            cpus: 8,
            total_memory: Some(4 * 1024 * MIB),
            available_memory: Some(64 * 1024 * MIB),
        };
        assert_eq!(plan(PerformanceMode::Automatic, odd, 1000 * MIB).workers, 3);
    }

    #[test]
    fn container_limits_are_read_and_unlimited_is_ignored() {
        assert_eq!(parse_limit("4294967296\n"), Some(4 << 30));
        assert_eq!(parse_limit("max\n"), None);
        assert_eq!(parse_limit("9223372036854771712"), None);
    }

    #[test]
    fn modes_parse_from_settings_text() {
        assert_eq!("automatic".parse(), Ok(PerformanceMode::Automatic));
        assert_eq!("resource-saver".parse(), Ok(PerformanceMode::ResourceSaver));
        assert_eq!("maximum".parse(), Ok(PerformanceMode::MaxPerformance));
        assert!("turbo".parse::<PerformanceMode>().is_err());
    }

    #[test]
    fn this_computer_reports_something_sensible() {
        let here = SystemResources::detect();
        assert!(here.cpus >= 1);
        let plan = plan(PerformanceMode::Automatic, here, 100 * MIB);
        assert!(plan.workers >= 1 && plan.workers <= 4);
    }
}
