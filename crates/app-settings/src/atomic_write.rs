use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::SettingsError;

/// The suffix the in-progress write lands on. A sibling of the target, so the rename
/// below is within one filesystem and therefore atomic.
const TEMP_SUFFIX: &str = ".tmp";

/// The copy kept when the file on disk turns out to be unreadable, so a corrupt file is
/// recoverable by hand instead of silently replaced by defaults.
const BACKUP_SUFFIX: &str = ".bak";

pub fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(TEMP_SUFFIX);
    PathBuf::from(name)
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(BACKUP_SUFFIX);
    PathBuf::from(name)
}

/// Writes `bytes` to `path` as a write-then-rename, so a reader never sees a partial
/// file and a failed write leaves whatever was already there untouched. The temp file is
/// removed on failure rather than left behind to confuse the next write.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let temp = temp_path(path);
    let write = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        // Durability before the rename: otherwise a crash between the two can leave the
        // renamed file present but empty.
        file.sync_all()
    })();
    if let Err(source) = write {
        let _ = fs::remove_file(&temp);
        return Err(SettingsError::Write { path: temp, source });
    }
    rename_over(&temp, path).map_err(|source| {
        let _ = fs::remove_file(&temp);
        SettingsError::Write {
            path: path.to_path_buf(),
            source,
        }
    })
}

/// How long to wait before each retry of the rename. Empty on every OS but Windows.
///
/// `std::fs::rename` is `MoveFileEx(MOVEFILE_REPLACE_EXISTING)` on Windows, so replacing
/// an existing file is fine — but it fails with a sharing violation while something else
/// has the target open without `FILE_SHARE_DELETE`, which on a real desktop means the
/// search indexer or an antivirus happening to read `settings.json` in the same
/// millisecond. Those holds last microseconds, so three short waits turn a lost settings
/// write into a slightly slower one. Pure, so the schedule is testable on this Linux host.
pub fn rename_retry_delays() -> &'static [Duration] {
    const WINDOWS_DELAYS: [Duration; 3] = [
        Duration::from_millis(10),
        Duration::from_millis(40),
        Duration::from_millis(100),
    ];
    if cfg!(windows) { &WINDOWS_DELAYS } else { &[] }
}

/// `fs::rename`, retried on the schedule above. One attempt plus one per delay.
fn rename_over(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = match fs::rename(from, to) {
        Ok(()) => return Ok(()),
        Err(err) => err,
    };
    for delay in rename_retry_delays() {
        std::thread::sleep(*delay);
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) => last = err,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_bytes_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        atomic_write(&path, b"{}").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        assert!(!temp_path(&path).exists());
    }

    #[test]
    fn overwrites_an_existing_file_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        atomic_write(&path, b"old").unwrap();
        atomic_write(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn a_failed_temp_write_leaves_the_previous_file_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        atomic_write(&path, b"good").unwrap();

        // A directory where the temp file wants to be: `File::create` on it fails, which
        // is the "the temp write failed" case without needing a full filesystem.
        fs::create_dir(temp_path(&path)).unwrap();
        let error = atomic_write(&path, b"bad").expect_err("the temp write must fail");

        assert!(matches!(error, SettingsError::Write { .. }));
        assert_eq!(
            fs::read(&path).unwrap(),
            b"good",
            "the old settings must survive a failed write"
        );
    }

    #[test]
    fn a_missing_directory_is_an_error_not_a_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope").join("settings.json");
        assert!(atomic_write(&path, b"{}").is_err());
        assert!(!path.exists());
        assert!(!temp_path(&path).exists());
    }

    #[test]
    fn the_temp_and_backup_names_sit_next_to_the_target() {
        let path = Path::new("/tmp/x/settings.json");
        assert_eq!(temp_path(path), Path::new("/tmp/x/settings.json.tmp"));
        assert_eq!(backup_path(path), Path::new("/tmp/x/settings.json.bak"));
    }

    /// Windows retries a rename an indexer may have blocked; every other OS does not pay
    /// for a problem it does not have.
    #[test]
    fn only_windows_retries_the_rename_and_it_backs_off() {
        let delays = rename_retry_delays();
        if cfg!(windows) {
            assert_eq!(delays.len(), 3);
            assert!(
                delays.windows(2).all(|pair| pair[0] < pair[1]),
                "the waits must grow, not repeat"
            );
            assert!(
                delays.iter().sum::<Duration>() < Duration::from_millis(500),
                "a settings save must never feel like a stall"
            );
        } else {
            assert!(delays.is_empty());
        }
    }

    /// Whatever the schedule is, a rename that cannot ever succeed still reports the real
    /// error rather than looping or swallowing it.
    #[test]
    fn a_rename_that_can_never_succeed_still_fails_with_its_own_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope").join("settings.json");
        let error = rename_over(&dir.path().join("absent.tmp"), &missing)
            .expect_err("renaming a file that is not there must fail");
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
