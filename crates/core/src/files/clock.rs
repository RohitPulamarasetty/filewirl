//! Wall-clock time where the person is, as file managers and ZIP show it.
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Local {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

#[cfg(unix)]
pub(crate) fn local(time: SystemTime) -> Option<Local> {
    let secs = time.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    let secs = libc::time_t::try_from(secs).ok()?;
    // SAFETY: both pointers are valid for the call; `tm` is plain data.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some(Local {
        year: u16::try_from(tm.tm_year + 1900).ok()?,
        month: (tm.tm_mon + 1) as u8,
        day: tm.tm_mday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
    })
}

#[cfg(unix)]
pub(crate) fn from_local(at: Local) -> Option<SystemTime> {
    // SAFETY: `tm` is plain data, fully initialised before the call.
    let secs = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        tm.tm_year = i32::from(at.year) - 1900;
        tm.tm_mon = i32::from(at.month) - 1;
        tm.tm_mday = i32::from(at.day);
        tm.tm_hour = i32::from(at.hour);
        tm.tm_min = i32::from(at.minute);
        tm.tm_sec = i32::from(at.second);
        tm.tm_isdst = -1;
        libc::mktime(&mut tm)
    };
    let secs = u64::try_from(secs).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(secs))
}

/// FILETIME counts 100 ns steps from 1601.
#[cfg(windows)]
const EPOCH_TICKS: u64 = 116_444_736_000_000_000;

#[cfg(windows)]
pub(crate) fn local(time: SystemTime) -> Option<Local> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    let since = time.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    let ticks = u64::try_from(since.as_nanos() / 100).ok()? + EPOCH_TICKS;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    // SAFETY: plain data in and out; a null zone means the system's own.
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut at: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&file, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut at) == 0
        {
            return None;
        }
        Some(Local {
            year: at.wYear,
            month: at.wMonth as u8,
            day: at.wDay as u8,
            hour: at.wHour as u8,
            minute: at.wMinute as u8,
            second: at.wSecond as u8,
        })
    }
}

#[cfg(windows)]
pub(crate) fn from_local(at: Local) -> Option<SystemTime> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime},
    };
    // SAFETY: plain data in and out; a null zone means the system's own.
    let ticks = unsafe {
        let mut wall: SYSTEMTIME = std::mem::zeroed();
        wall.wYear = at.year;
        wall.wMonth = u16::from(at.month);
        wall.wDay = u16::from(at.day);
        wall.wHour = u16::from(at.hour);
        wall.wMinute = u16::from(at.minute);
        wall.wSecond = u16::from(at.second);
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        let mut file: FILETIME = std::mem::zeroed();
        if TzSpecificLocalTimeToSystemTime(std::ptr::null(), &wall, &mut utc) == 0
            || SystemTimeToFileTime(&utc, &mut file) == 0
        {
            return None;
        }
        u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime)
    };
    let nanos = ticks.checked_sub(EPOCH_TICKS)?;
    SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_nanos(nanos.checked_mul(100)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_clock_time_round_trips() {
        let then = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_750_000_000);
        assert_eq!(from_local(local(then).unwrap()), Some(then));
    }
}
