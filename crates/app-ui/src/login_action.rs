/// A user-facing intent on the login screen.
#[derive(Debug, Clone, PartialEq)]
pub enum LoginAction {
    SignInBrowser,
    SignInDevice,
    SubmitRedirectUrl,
    RetryLogin,
    CancelLogin,
    SignOut,
}
