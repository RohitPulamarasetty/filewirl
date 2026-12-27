//! Names for what Filewirl puts in the system temporary folder.

/// The start of a temporary name: what it is for, then the process using it.
/// Studio's cleanup reads the process back, so a long job in another copy of
/// Filewirl never loses its files.
pub fn temporary_prefix(purpose: &str) -> String {
    format!("filewirl-{purpose}-{}-", std::process::id())
}

/// The process that made a temporary name, or `None` for a name without one.
pub fn temporary_owner(name: &str) -> Option<u32> {
    // The last part is random, and may be all digits by chance.
    let (named, _random) = name.strip_prefix("filewirl-")?.rsplit_once('-')?;
    named
        .split('-')
        .find(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_temporary_name_says_which_process_owns_it() {
        let name = format!("{}aB3xYz.caf", temporary_prefix("audio"));
        assert_eq!(temporary_owner(&name), Some(std::process::id()));
        let name = format!("{}aB3xYz", temporary_prefix("edit-preview"));
        assert_eq!(temporary_owner(&name), Some(std::process::id()));
        // A worker's cancel file: process, count, time.
        assert_eq!(
            temporary_owner("filewirl-cancel-812-3-1798339032"),
            Some(812)
        );
        // Names from before owners were recorded.
        assert_eq!(temporary_owner("filewirl-audio-aB3xYz.caf"), None);
        assert_eq!(temporary_owner("filewirl-audio-123456"), None);
        assert_eq!(temporary_owner("someone-else-12-x"), None);
    }
}
