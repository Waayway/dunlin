//! Owner-only permissions on Unix (F-23): the cache directory and everything in it hold
//! full track audio, so it gets the same treatment `app-store::FileStore` already gives
//! the session file — 0700 for the directory, 0600 for each file — instead of whatever
//! the umask happens to leave it at. A no-op on platforms with no such permission model
//! (Android's app-private storage is already sandboxed per-app by the OS).

use std::path::Path;

#[cfg(unix)]
pub(crate) fn set_dir_private(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;

    if let Err(error) = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)) {
        tracing::warn!(?dir, %error, "could not restrict the audio cache directory to owner-only");
    }
}

#[cfg(not(unix))]
pub(crate) fn set_dir_private(_dir: &Path) {}

#[cfg(unix)]
pub(crate) fn set_file_private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)) {
        tracing::warn!(?path, %error, "could not restrict a cached file to owner-only");
    }
}

#[cfg(not(unix))]
pub(crate) fn set_file_private(_path: &Path) {}
