/// Builds a display name from `get_user_v1`'s optional first/last name, trimmed and
/// joined with a space. `None` when neither is present (or both are blank) — the
/// caller shows no "By ..." line rather than a raw id in that case.
pub fn combine_name(first: Option<&str>, last: Option<&str>) -> Option<String> {
    let name = [first, last]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_first_and_last_name() {
        assert_eq!(
            combine_name(Some("Thijs"), Some("van Waaij")),
            Some("Thijs van Waaij".to_string())
        );
    }

    #[test]
    fn falls_back_to_whichever_half_is_present() {
        assert_eq!(combine_name(Some("Thijs"), None), Some("Thijs".to_string()));
        assert_eq!(combine_name(None, Some("Waaij")), Some("Waaij".to_string()));
    }

    #[test]
    fn neither_name_is_no_name_at_all() {
        assert_eq!(combine_name(None, None), None);
        assert_eq!(combine_name(Some(""), Some("  ")), None);
    }
}
