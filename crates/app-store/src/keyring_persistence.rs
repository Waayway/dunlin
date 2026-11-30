use keyring::credential::CredentialPersistence;

/// Whether the `keyring` crate **this binary was compiled with** has a real OS backend, or
/// only the in-process mock.
///
/// keyring 3 chooses its backend by Cargo feature rather than by target: without
/// `apple-native` on macOS or `windows-native` on Windows it still compiles, still answers
/// every call with `Ok`, and keeps the secret inside the `Entry` object — so a saved login
/// would be gone the moment the process exits, with nothing in the logs to say why. The
/// mock is the one backend that reports [`CredentialPersistence::EntryOnly`], which makes
/// "this build has no real keyring" a value we can branch on and assert in a test instead
/// of a surprise the owner finds a week later.
pub fn keyring_is_persistent() -> bool {
    !matches!(
        keyring::default::default_credential_builder().persistence(),
        CredentialPersistence::EntryOnly
    )
}

/// The backend's name for a log line, so a start-up report can say which store the token is
/// actually going into. Deliberately coarse: the exact crate module matters less than
/// "a real one" versus "the mock".
pub fn keyring_backend_name() -> &'static str {
    if !keyring_is_persistent() {
        return "mock (nothing is persisted)";
    }
    if cfg!(target_os = "macos") || cfg!(target_os = "ios") {
        "the macOS Keychain"
    } else if cfg!(target_os = "windows") {
        "the Windows Credential Manager"
    } else {
        "the Secret Service"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The regression this whole module exists for. It runs on every OS the test suite is
    /// run on, so the owner's `cargo test` on his Mac fails loudly if `apple-native` ever
    /// drops out of `Cargo.toml` — and the same on Windows for `windows-native`.
    #[test]
    fn the_compiled_keyring_backend_is_not_the_mock() {
        assert!(
            keyring_is_persistent(),
            "`keyring` was compiled without this OS's backend feature, so it would keep the \
             session in memory and lose it at exit — see app-store/Cargo.toml"
        );
    }

    #[test]
    fn the_backend_name_says_which_store_is_in_use() {
        let name = keyring_backend_name();
        assert!(!name.contains("mock"));
        let expected = if cfg!(any(target_os = "macos", target_os = "ios")) {
            "the macOS Keychain"
        } else if cfg!(target_os = "windows") {
            "the Windows Credential Manager"
        } else {
            "the Secret Service"
        };
        assert_eq!(name, expected);
    }
}
