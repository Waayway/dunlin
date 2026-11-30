use thiserror::Error;

/// Why an HTTPS client could not be built.
///
/// Both variants are "this build of the app is wrong", not "the network is down": a
/// caller's only sensible reaction is to report it and go without the feature, which is
/// what `app-images` and `audio-engine` do.
#[derive(Debug, Error)]
pub enum HttpError {
    /// `reqwest` refused the configuration. On Android this is also what an *extra* root
    /// on top of [`RootStore::Platform`](crate::RootStore::Platform) comes back as:
    /// reqwest's `Verifier::new_with_extra_roots` is compiled for unix-minus-Android and
    /// Windows only, so the Android arm of that call is a builder error by construction.
    #[error("the HTTPS client could not be built: {0}")]
    Client(String),
    /// A root certificate handed to the builder is not a certificate rustls will parse.
    #[error("a root certificate could not be added: {0}")]
    Root(String),
}
