use app_core::CoreError;

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("the play history database could not be opened or read: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("no directory to keep the play history in")]
    NoDataDir,
}

impl From<HistoryError> for CoreError {
    fn from(err: HistoryError) -> Self {
        CoreError::Other(err.to_string())
    }
}
