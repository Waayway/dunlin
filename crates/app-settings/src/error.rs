use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("no config directory for this platform")]
    NoConfigDir,
    #[error("writing {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("serialising settings: {0}")]
    Serialize(#[from] serde_json::Error),
}
