use std::path::Path;
use sysinfo::Disks;

/// Below this much free space, spooling is skipped outright (the guard the brief asks
/// for): a nearly-full disk should not be pushed closer to full by a feature whose whole
/// point is resilience, not storage.
pub const MIN_FREE_BYTES: u64 = 500 * 1024 * 1024;

/// Bytes free on the filesystem that holds `path`, or `None` if that cannot be
/// determined — the caller treats `None` the same as "not enough room", never as
/// "assume there is".
///
/// Walks every mounted disk `sysinfo` can see and picks the one whose mount point is
/// the longest prefix of `path` (the usual way to answer "which filesystem is this
/// path actually on" without a syscall of our own — this crate is `unsafe_code =
/// "forbid"`, so the libc call underneath stays inside `sysinfo`, not here).
pub fn free_space_bytes(path: &Path) -> Option<u64> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_hosts_temp_directory_reports_some_free_space() {
        // Not a claim about the number, only that a real, existing directory on this
        // host answers rather than silently defaulting to "not enough room".
        let free = free_space_bytes(&std::env::temp_dir());
        assert!(
            free.unwrap_or(0) > 0,
            "expected a positive free-space reading"
        );
    }
}
