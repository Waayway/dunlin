/// Where the user is in the TIDAL login flow, 1:1 with [`app_core::LoginState`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LoginStatus {
    #[default]
    LoggedOut,
    /// Open `url` in a browser; the redirect it lands on goes to
    /// [`Core::finish_login`](crate::Core::finish_login).
    AwaitingBrowser {
        url: String,
    },
    /// Show `user_code` and tell the user to enter it at `url`, then poll.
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

impl From<app_core::LoginState> for LoginStatus {
    fn from(state: app_core::LoginState) -> Self {
        match state {
            app_core::LoginState::LoggedOut => Self::LoggedOut,
            app_core::LoginState::AwaitingBrowser { url } => Self::AwaitingBrowser { url },
            app_core::LoginState::AwaitingDeviceCode { url, user_code } => {
                Self::AwaitingDeviceCode { url, user_code }
            }
            app_core::LoginState::LoggedIn { user } => Self::LoggedIn { user },
            app_core::LoginState::Failed { reason } => Self::Failed { reason },
        }
    }
}
