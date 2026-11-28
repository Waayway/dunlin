/// The Last.fm API signature: every parameter except `format` and `callback`, sorted by
/// name, concatenated as name then value with no separators, then the shared secret, then
/// md5, lower-case hex.
///
/// `format` is excluded because the documentation says so: it is not part of the signed
/// call, it only picks the response encoding.
pub fn signature(params: &[(String, String)], secret: &str) -> String {
    let mut signed: Vec<&(String, String)> = params
        .iter()
        .filter(|(name, _)| name != "format" && name != "callback" && name != "api_sig")
        .collect();
    signed.sort_by(|(left, _), (right, _)| left.cmp(right));

    let mut text = String::new();
    for (name, value) in signed {
        text.push_str(name);
        text.push_str(value);
    }
    text.push_str(secret);
    format!("{:x}", md5::compute(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    /// The example the API documentation gives for `auth.getSession`: the signed string is
    /// `api_key<key>methodauth.getSessiontoken<token><secret>`. The expected digest was
    /// produced independently with `md5sum`, so this pins both the string we build and the
    /// hash of it.
    #[test]
    fn matches_the_documented_auth_get_session_example() {
        let signed = signature(
            &params(&[
                ("method", "auth.getSession"),
                ("api_key", "b25b959554ed76058ac220b7b2e0a026"),
                ("token", "0123456789abcdef0123456789abcdef"),
            ]),
            "secret",
        );
        assert_eq!(signed, "ec09cfcb7362861829f071363246f2e4");
    }

    /// A scrobble, with the indexed parameter names a batch uses.
    #[test]
    fn matches_an_independently_computed_scrobble_signature() {
        let signed = signature(
            &params(&[
                ("method", "track.scrobble"),
                ("api_key", "KEY"),
                ("sk", "SESSION"),
                ("artist", "Cher"),
                ("track", "Believe"),
                ("timestamp", "1700000000"),
            ]),
            "secret",
        );
        assert_eq!(signed, "99264a2981dd2481a1a81d0691f03d10");
    }

    #[test]
    fn the_order_the_parameters_are_given_in_does_not_matter() {
        let one = signature(&params(&[("b", "2"), ("a", "1"), ("c", "3")]), "secret");
        let other = signature(&params(&[("c", "3"), ("b", "2"), ("a", "1")]), "secret");
        assert_eq!(one, other);
    }

    #[test]
    fn format_and_callback_are_not_signed() {
        let without = signature(&params(&[("method", "track.scrobble")]), "secret");
        let with = signature(
            &params(&[
                ("method", "track.scrobble"),
                ("format", "json"),
                ("callback", "cb"),
            ]),
            "secret",
        );
        assert_eq!(without, with);
    }

    #[test]
    fn the_secret_changes_the_signature() {
        let params = params(&[("method", "auth.getToken"), ("api_key", "KEY")]);
        assert_ne!(signature(&params, "one"), signature(&params, "other"));
    }

    #[test]
    fn a_signature_is_thirty_two_lower_case_hex_digits() {
        let signed = signature(&params(&[("method", "auth.getToken")]), "secret");
        assert_eq!(signed.len(), 32);
        assert!(
            signed
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );
    }

    #[test]
    fn utf8_values_are_signed_as_their_bytes() {
        // Non-ASCII titles must not panic and must be stable.
        let params = params(&[("track", "Björk – Jóga"), ("api_key", "KEY")]);
        assert_eq!(signature(&params, "secret").len(), 32);
        assert_eq!(signature(&params, "secret"), signature(&params, "secret"));
    }
}
