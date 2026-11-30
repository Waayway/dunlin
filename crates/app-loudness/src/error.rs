use std::path::PathBuf;

/// Why a [`crate::FileCache`] could not be opened. Reading a *corrupt* file is not in
/// here: a cache is disposable, so a file that will not parse is replaced by an empty one
/// rather than reported as a failure.
#[derive(Debug, thiserror::Error)]
pub enum LoudnessCacheError {
    #[error("no cache directory for this platform")]
    NoCacheDir,

    #[error("could not create the cache directory {path}: {source}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
