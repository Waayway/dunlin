/// An error and every error beneath it, `outer <- cause <- root cause`.
///
/// `reqwest::Error`'s own `Display` is just "error sending request": the part that tells a
/// certificate problem from a name-lookup failure from a refused socket is in `source()`.
/// Flattening an error with `to_string()` throws that part away, so a failed sign-in on a
/// phone said only "failed to do request". Keep the chain wherever an error becomes text —
/// in `tidal-api` where a `tidlers` error is classified, and in the UI where a `CoreError`
/// is logged.
pub fn error_chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut next = error.source();
    while let Some(source) = next {
        let layer = source.to_string();
        // Some libraries repeat their cause in their own message; do not print it twice.
        if !text.ends_with(&layer) {
            text.push_str(" <- ");
            text.push_str(&layer);
        }
        next = source.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::error_chain;

    #[derive(Debug, thiserror::Error)]
    #[error("the socket was refused")]
    struct Root;

    #[derive(Debug, thiserror::Error)]
    #[error("error sending request")]
    struct Middle(#[source] Root);

    #[derive(Debug, thiserror::Error)]
    #[error("failed to do request")]
    struct Outer(#[source] Middle);

    #[test]
    fn every_layer_of_the_cause_is_kept_in_order() {
        assert_eq!(
            error_chain(&Outer(Middle(Root))),
            "failed to do request <- error sending request <- the socket was refused"
        );
    }

    #[test]
    fn an_error_without_a_cause_is_just_its_message() {
        assert_eq!(error_chain(&Root), "the socket was refused");
    }

    #[test]
    fn a_cause_already_repeated_in_the_message_is_not_printed_twice() {
        #[derive(Debug, thiserror::Error)]
        #[error("connect failed: the socket was refused")]
        struct Echo(#[source] Root);
        assert_eq!(
            error_chain(&Echo(Root)),
            "connect failed: the socket was refused"
        );
    }
}
