/// Where the user is in the TIDAL login flow.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LoginState {
    #[default]
    LoggedOut,
    AwaitingBrowser {
        url: String,
    },
    AwaitingDeviceCode {
        url: String,
        user_code: String,
    },
    LoggedIn {
        user: String,
    },
    Failed {
        reason: String,
    },
}

/// An event that can move the login state machine forward.
#[derive(Debug, Clone, PartialEq)]
pub enum LoginEvent {
    BrowserLoginStarted { url: String },
    DeviceCodeReceived { url: String, user_code: String },
    LoggedIn { user: String },
    Failed { reason: String },
    LoggedOut,
}

/// Pure login state machine: current state + an event -> next state. Every event fully
/// determines the next state (a login can fail, be cancelled or hand off from any state),
/// so the current state is only here for symmetry with the other `reduce` functions in
/// this codebase (`app-ui`'s `nav::reduce`, `player_bar_state::reduce`).
pub fn reduce(_state: &LoginState, event: LoginEvent) -> LoginState {
    match event {
        LoginEvent::BrowserLoginStarted { url } => LoginState::AwaitingBrowser { url },
        LoginEvent::DeviceCodeReceived { url, user_code } => {
            LoginState::AwaitingDeviceCode { url, user_code }
        }
        LoginEvent::LoggedIn { user } => LoginState::LoggedIn { user },
        LoginEvent::Failed { reason } => LoginState::Failed { reason },
        LoginEvent::LoggedOut => LoginState::LoggedOut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_is_logged_out() {
        assert_eq!(LoginState::default(), LoginState::LoggedOut);
    }

    #[test]
    fn browser_login_started_moves_to_awaiting_browser() {
        let next = reduce(
            &LoginState::LoggedOut,
            LoginEvent::BrowserLoginStarted {
                url: "https://login.tidal.com/authorize".to_string(),
            },
        );
        assert_eq!(
            next,
            LoginState::AwaitingBrowser {
                url: "https://login.tidal.com/authorize".to_string(),
            }
        );
    }

    #[test]
    fn device_code_received_moves_to_awaiting_device_code() {
        let next = reduce(
            &LoginState::LoggedOut,
            LoginEvent::DeviceCodeReceived {
                url: "https://link.tidal.com/ABCD".to_string(),
                user_code: "ABCD".to_string(),
            },
        );
        assert_eq!(
            next,
            LoginState::AwaitingDeviceCode {
                url: "https://link.tidal.com/ABCD".to_string(),
                user_code: "ABCD".to_string(),
            }
        );
    }

    #[test]
    fn logged_in_is_reachable_from_either_awaiting_state() {
        let from_browser = reduce(
            &LoginState::AwaitingBrowser {
                url: "u".to_string(),
            },
            LoginEvent::LoggedIn {
                user: "Thijs".to_string(),
            },
        );
        let from_device = reduce(
            &LoginState::AwaitingDeviceCode {
                url: "u".to_string(),
                user_code: "c".to_string(),
            },
            LoginEvent::LoggedIn {
                user: "Thijs".to_string(),
            },
        );
        assert_eq!(
            from_browser,
            LoginState::LoggedIn {
                user: "Thijs".to_string()
            }
        );
        assert_eq!(from_browser, from_device);
    }

    #[test]
    fn a_login_in_progress_can_fail() {
        let next = reduce(
            &LoginState::AwaitingDeviceCode {
                url: "u".to_string(),
                user_code: "c".to_string(),
            },
            LoginEvent::Failed {
                reason: "expired".to_string(),
            },
        );
        assert_eq!(
            next,
            LoginState::Failed {
                reason: "expired".to_string()
            }
        );
    }

    #[test]
    fn a_failed_login_can_be_retried() {
        let next = reduce(
            &LoginState::Failed {
                reason: "expired".to_string(),
            },
            LoginEvent::BrowserLoginStarted {
                url: "u".to_string(),
            },
        );
        assert_eq!(
            next,
            LoginState::AwaitingBrowser {
                url: "u".to_string()
            }
        );
    }

    #[test]
    fn sign_out_returns_to_logged_out_from_logged_in() {
        let next = reduce(
            &LoginState::LoggedIn {
                user: "Thijs".to_string(),
            },
            LoginEvent::LoggedOut,
        );
        assert_eq!(next, LoginState::LoggedOut);
    }
}
