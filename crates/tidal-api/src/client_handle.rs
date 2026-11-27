use std::sync::{Arc, Mutex, MutexGuard};

use app_core::CoreError;
use app_store::SessionStore;

use crate::error::{TidalApiError, classify_tidal_error, is_auth_error};

/// The single `tidlers::TidalClient` shared by `TidalSession`, `TidalCatalog` and
/// `TidalLibrary`, so a token obtained by one is immediately visible to the others.
pub struct ClientHandle {
    client: Mutex<tidlers::TidalClient>,
    store: Arc<dyn SessionStore>,
}

impl ClientHandle {
    pub fn new(client: tidlers::TidalClient, store: Arc<dyn SessionStore>) -> Self {
        Self {
            client: Mutex::new(client),
            store,
        }
    }

    pub fn snapshot(&self) -> tidlers::TidalClient {
        self.lock().clone()
    }

    pub fn replace(&self, client: tidlers::TidalClient) {
        *self.lock() = client;
    }

    pub fn persist(&self) -> Result<(), TidalApiError> {
        let json = self.snapshot().get_json();
        self.store
            .save(json.as_bytes())
            .map_err(TidalApiError::Store)
    }

    pub fn clear_store(&self) -> Result<(), TidalApiError> {
        self.store.clear().map_err(TidalApiError::Store)
    }

    pub fn load_store(&self) -> Result<Option<Vec<u8>>, TidalApiError> {
        self.store.load().map_err(TidalApiError::Store)
    }

    fn lock(&self) -> MutexGuard<'_, tidlers::TidalClient> {
        match self.client.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Refreshes the access token if it is (or, with `force`, regardless of whether
    /// it is) about to expire, persisting the refresh when one happened. A missing
    /// refresh token (device-code sessions do not always carry one) is not an error
    /// for an opportunistic (`force == false`) refresh: the call proceeds with
    /// whatever access token is already in hand.
    async fn ensure_fresh_token(&self, force: bool) -> Result<(), tidlers::TidalError> {
        let mut client = self.snapshot();
        match client.refresh_access_token(force).await {
            Ok(true) => {
                self.replace(client);
                if let Err(err) = self.persist() {
                    tracing::debug!(error = %err, "could not persist the refreshed session");
                }
                Ok(())
            }
            Ok(false) => Ok(()),
            Err(err) if !force => {
                tracing::debug!(error = %err, "skipped an opportunistic token refresh");
                Ok(())
            }
            Err(err) => Err(err),
        }
    }

    /// Runs one TIDAL API call: refreshes the access token first, then calls `f`
    /// with a snapshot of the client. On an auth failure, refreshes once (forced)
    /// and retries once.
    pub async fn call<T, F, Fut>(&self, f: F) -> Result<T, CoreError>
    where
        F: Fn(tidlers::TidalClient) -> Fut,
        Fut: std::future::Future<Output = Result<T, tidlers::TidalError>>,
    {
        self.call_raw(f).await.map_err(classify_tidal_error)
    }

    /// Like [`Self::call`], but returns `tidlers`' own error untouched instead of the
    /// classified `CoreError` — for callers that need to distinguish error shapes
    /// `classify_tidal_error` collapses (the playback resolver, which treats "asset not
    /// ready for playback" — a 401 with `subStatus: 4005` — as a different outcome than
    /// a real auth failure, even though both arrive as a bare 401). Same retry-once-on-
    /// auth-failure behavior as `call`.
    pub async fn call_raw<T, F, Fut>(&self, f: F) -> Result<T, tidlers::TidalError>
    where
        F: Fn(tidlers::TidalClient) -> Fut,
        Fut: std::future::Future<Output = Result<T, tidlers::TidalError>>,
    {
        self.ensure_fresh_token(false).await?;
        match f(self.snapshot()).await {
            Ok(value) => Ok(value),
            Err(err) if is_auth_error(&err) => {
                tracing::debug!("retrying a tidal api call after a forced token refresh");
                self.ensure_fresh_token(true).await?;
                f(self.snapshot()).await
            }
            Err(err) => Err(err),
        }
    }
}
