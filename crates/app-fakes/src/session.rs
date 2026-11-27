use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use app_core::login_state::{self, LoginEvent};
use app_core::{BoxFuture, CoreError, LoginState, Session};

struct Inner {
    state: LoginState,
    subscribers: Vec<Sender<LoginState>>,
}

/// An in-memory `Session` that completes every step instantly, with a state picked at
/// construction time (`LoggedIn` by default, so `--fake` mode looks like phase 0; pass a
/// different starting state to drive the login screens for screenshots).
pub struct FakeSession {
    inner: Mutex<Inner>,
}

impl Default for FakeSession {
    fn default() -> Self {
        Self::with_state(LoginState::LoggedIn {
            user: "Fake User".to_string(),
        })
    }
}

impl FakeSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_state(state: LoginState) -> Self {
        Self {
            inner: Mutex::new(Inner {
                state,
                subscribers: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn apply(&self, event: LoginEvent) {
        let mut inner = self.lock();
        inner.state = login_state::reduce(&inner.state, event);
        let snapshot = inner.state.clone();
        inner
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
    }
}

impl Session for FakeSession {
    fn state(&self) -> LoginState {
        self.lock().state.clone()
    }

    fn subscribe(&self) -> Receiver<LoginState> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    fn start_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.apply(LoginEvent::BrowserLoginStarted {
                url: "https://login.tidal.com/authorize?fake=1".to_string(),
            });
            Ok(())
        })
    }

    fn start_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.apply(LoginEvent::DeviceCodeReceived {
                url: "https://link.tidal.com/FAKE".to_string(),
                user_code: "FAKE-CODE".to_string(),
            });
            Ok(())
        })
    }

    fn finish_login(&self, _redirect_url: String) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.apply(LoginEvent::LoggedIn {
                user: "Fake User".to_string(),
            });
            Ok(())
        })
    }

    fn poll_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.apply(LoginEvent::LoggedIn {
                user: "Fake User".to_string(),
            });
            Ok(())
        })
    }

    fn logout(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move {
            self.apply(LoginEvent::LoggedOut);
            Ok(())
        })
    }

    fn restore(&self) -> BoxFuture<'_, Result<(), CoreError>> {
        Box::pin(async move { Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_logged_in_so_fake_mode_matches_phase_0() {
        let session = FakeSession::new();
        assert!(matches!(session.state(), LoginState::LoggedIn { .. }));
    }

    #[test]
    fn start_login_moves_to_awaiting_browser() {
        let session = FakeSession::with_state(LoginState::LoggedOut);
        pollster::block_on(session.start_login()).unwrap();
        assert!(matches!(
            session.state(),
            LoginState::AwaitingBrowser { .. }
        ));
    }

    #[test]
    fn start_device_login_then_poll_reaches_logged_in() {
        let session = FakeSession::with_state(LoginState::LoggedOut);
        pollster::block_on(session.start_device_login()).unwrap();
        assert!(matches!(
            session.state(),
            LoginState::AwaitingDeviceCode { .. }
        ));

        pollster::block_on(session.poll_device_login()).unwrap();
        assert!(matches!(session.state(), LoginState::LoggedIn { .. }));
    }

    #[test]
    fn logout_returns_to_logged_out() {
        let session = FakeSession::new();
        pollster::block_on(session.logout()).unwrap();
        assert_eq!(session.state(), LoginState::LoggedOut);
    }

    #[test]
    fn subscribers_receive_state_after_a_transition() {
        let session = FakeSession::with_state(LoginState::LoggedOut);
        let receiver = session.subscribe();
        pollster::block_on(session.start_login()).unwrap();
        assert!(matches!(
            receiver.try_recv().unwrap(),
            LoginState::AwaitingBrowser { .. }
        ));
    }
}
