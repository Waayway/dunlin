use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use app_core::CoreError;
use app_store::SessionStore;

use crate::error::{TidalApiError, classify_tidal_error, is_auth_error};
use crate::mapping;

/// The single `tidlers::TidalClient` shared by `TidalSession`, `TidalCatalog` and
/// `TidalLibrary`, so a token obtained by one is immediately visible to the others.
pub struct ClientHandle {
    client: Mutex<tidlers::TidalClient>,
    store: Arc<dyn SessionStore>,
    /// `playlist creator id -> display name` (or `None` when none could be had),
    /// filled in by `resolve_creator_name` at most once per id per session.
    creator_names: Mutex<HashMap<u64, Option<String>>>,
    /// Single-flights every refresh (opportunistic or forced): only one ever talks to
    /// TIDAL at a time. An async mutex, not the plain one `client` uses, because a
    /// refresh holds it across a network `.await`.
    refresh_lock: tokio::sync::Mutex<()>,
}

impl ClientHandle {
    pub fn new(client: tidlers::TidalClient, store: Arc<dyn SessionStore>) -> Self {
        Self {
            client: Mutex::new(client),
            store,
            creator_names: Mutex::new(HashMap::new()),
            refresh_lock: tokio::sync::Mutex::new(()),
        }
    }

    /// The signed-in user's own TIDAL id, if known (set once `refresh_user_info` has
    /// run). `None` before that, or if the session was restored without ever refreshing.
    pub fn own_user_id(&self) -> Option<u64> {
        self.snapshot().user_info.as_ref().map(|user| user.user_id)
    }

    /// The signed-in user's own display name: their full name if TIDAL has one on
    /// file, else their username — never a raw id.
    pub fn own_display_name(&self) -> Option<String> {
        let user = self.snapshot().user_info?;
        user.full_name
            .filter(|name| !name.is_empty())
            .or(Some(user.username))
            .filter(|name| !name.is_empty())
    }

    /// A playlist creator's display name: the signed-in user's own name when they are
    /// the creator (no network call needed), else a cached or freshly looked-up
    /// `get_user_v1` result. `None` (never a raw id) when nothing could be had, which a
    /// failed lookup is treated as — a missing "By ..." line is not worth failing the
    /// whole playlist load over.
    pub async fn resolve_creator_name(&self, creator_id: u64) -> Option<String> {
        if self.own_user_id() == Some(creator_id) {
            return self.own_display_name();
        }
        if let Some(cached) = self.lock_creator_names().get(&creator_id).cloned() {
            return cached;
        }
        let name = self
            .call(|client| {
                let id = creator_id.to_string();
                async move { client.get_user_v1(id).await }
            })
            .await
            .ok()
            .and_then(|user| {
                mapping::user::combine_name(user.first_name.as_deref(), user.last_name.as_deref())
            });
        self.lock_creator_names().insert(creator_id, name.clone());
        name
    }

    fn lock_creator_names(&self) -> MutexGuard<'_, HashMap<u64, Option<String>>> {
        match self.creator_names.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn snapshot(&self) -> tidlers::TidalClient {
        self.lock().clone()
    }

    pub fn replace(&self, client: tidlers::TidalClient) {
        *self.lock() = client;
    }

    /// As [`Self::replace`], but writes only the session/auth half of a refreshed
    /// client, leaving `user_info` exactly as it is on the live client. What
    /// [`Self::ensure_fresh_token`] uses instead of [`Self::replace`]: a token
    /// refresh's own clone is taken before its network call, so writing it back
    /// wholesale could stomp a `user_info` a concurrent `TidalSession::
    /// refresh_country_code` wrote in the meantime (or vice versa — see
    /// [`Self::replace_user_info`]), regardless of which finished last.
    pub fn replace_session(&self, session: tidlers::TidalSession) {
        self.lock().session = session;
    }

    /// As [`Self::replace_session`], the other half: writes only `user_info`, leaving
    /// the session/auth untouched. What `TidalSession::refresh_country_code` uses.
    pub fn replace_user_info(&self, user_info: Option<tidlers::client::models::user::User>) {
        self.lock().user_info = user_info;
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

    /// Refreshes the access token if it is about to expire, persisting the refresh
    /// when one happened. Never an error: a missing refresh token (device-code
    /// sessions do not always carry one) or a network failure just leaves whatever
    /// access token is already in hand, since this is a background opportunity, not a
    /// response to a rejection.
    ///
    /// Single-flighted through `refresh_lock` so two concurrent calls landing here at
    /// once (both near the token's natural expiry) do not both hit the network: the
    /// second one re-snapshots once it has the lock, and `tidlers::
    /// refresh_access_token`'s own expiry check sees whatever the first one just did.
    async fn ensure_fresh_token(&self) {
        let _guard = self.refresh_lock.lock().await;
        let mut client = self.snapshot();
        match client.refresh_access_token(false).await {
            Ok(true) => {
                self.replace_session(client.session);
                if let Err(err) = self.persist() {
                    tracing::debug!(error = %err, "could not persist the refreshed session");
                }
            }
            Ok(false) => {}
            Err(err) => {
                tracing::debug!(error = %err, "skipped an opportunistic token refresh");
            }
        }
    }

    /// Forces a refresh — what `call_raw` does once `f` reports `rejected_token` was
    /// refused — unless the live access token has already moved past
    /// `rejected_token`, in which case someone else's concurrent forced refresh
    /// already fixed the exact thing this call hit, and reusing it is both sufficient
    /// and the only thing that is safe: if TIDAL rotates the refresh token on use, a
    /// second forced refresh against the same (by now spent) refresh token would
    /// itself fail and could log the session out from under a call that only wanted a
    /// retry.
    ///
    /// Note `rejected_token` has to be observed *before* `f` ran, not re-read here:
    /// by the time a caller that lost the race for `refresh_lock` gets it, the other
    /// caller's refresh may already be long done, so comparing against "whatever is
    /// live right now" would never catch it — only the token that was live when `f`
    /// was attempted (and got rejected) proves whether this call's own reason to
    /// refresh is still current.
    async fn force_fresh_token_past(
        &self,
        rejected_token: Option<String>,
    ) -> Result<(), tidlers::TidalError> {
        let _guard = self.refresh_lock.lock().await;
        let mut client = self.snapshot();
        if client.session.auth.access_token != rejected_token {
            return Ok(());
        }
        client.refresh_access_token(true).await?;
        self.replace_session(client.session);
        if let Err(err) = self.persist() {
            tracing::debug!(error = %err, "could not persist the refreshed session");
        }
        Ok(())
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
        self.ensure_fresh_token().await;
        let snapshot = self.snapshot();
        let rejected_token = snapshot.session.auth.access_token.clone();
        match f(snapshot).await {
            Ok(value) => Ok(value),
            Err(err) if is_auth_error(&err) => {
                tracing::debug!("retrying a tidal api call after a forced token refresh");
                self.force_fresh_token_past(rejected_token).await?;
                f(self.snapshot()).await
            }
            Err(err) => Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_store::MemoryStore;
    use tidlers::client::models::user::User;

    use super::*;

    fn handle_with_user_info(user_info: Option<User>) -> ClientHandle {
        let mut client = tidlers::TidalClient::new(&tidlers::auth::TidalAuth::new());
        client.user_info = user_info;
        ClientHandle::new(client, Arc::new(MemoryStore::new()))
    }

    fn user(id: u64, full_name: Option<&str>, username: &str) -> User {
        User {
            user_id: id,
            email: String::new(),
            country_code: String::new(),
            full_name: full_name.map(str::to_string),
            first_name: None,
            last_name: None,
            nickname: None,
            username: username.to_string(),
            address: None,
            city: None,
            postal_code: None,
            us_state: None,
            phone_number: None,
            birthday: 0,
            channel_id: 0,
            parent_id: 0,
            accepted_eula: true,
            created: 0,
            updated: 0,
            facebook_uid: None,
            apple_uid: None,
            google_uid: None,
            account_link_created: false,
            email_verified: true,
            new_user: false,
        }
    }

    #[test]
    fn own_user_id_and_display_name_read_the_client_s_user_info() {
        let handle = handle_with_user_info(Some(user(42, Some("Thijs van Waaij"), "thijs")));
        assert_eq!(handle.own_user_id(), Some(42));
        assert_eq!(
            handle.own_display_name(),
            Some("Thijs van Waaij".to_string())
        );
    }

    #[test]
    fn own_display_name_falls_back_to_the_username_with_no_full_name() {
        let handle = handle_with_user_info(Some(user(42, None, "thijs")));
        assert_eq!(handle.own_display_name(), Some("thijs".to_string()));
    }

    #[test]
    fn nothing_is_known_before_user_info_is_ever_loaded() {
        let handle = handle_with_user_info(None);
        assert_eq!(handle.own_user_id(), None);
        assert_eq!(handle.own_display_name(), None);
    }

    #[test]
    fn resolving_the_signed_in_user_s_own_playlist_needs_no_network_call() {
        let handle = handle_with_user_info(Some(user(42, Some("Thijs"), "thijs")));
        let name = pollster::block_on(handle.resolve_creator_name(42));
        assert_eq!(name, Some("Thijs".to_string()));
    }
}
