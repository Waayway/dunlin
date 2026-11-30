//! The palette's matcher: a pure subsequence score, and a ranking over it.
//!
//! No state, no allocation beyond the result, no knowledge of actions: give it a query
//! and a list of candidates and it says which ones match and in what order. That is what
//! makes the ranking testable on a fixed list (see the tests at the bottom and
//! `tests/ranking.rs`), and what lets the mobile shells reuse it unchanged.

/// What one row offers the matcher: the text the user reads, plus the synonyms that
/// should find it without being shown.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub label: &'a str,
    pub keywords: &'a [&'a str],
}

impl<'a> Candidate<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            keywords: &[],
        }
    }

    pub fn with_keywords(label: &'a str, keywords: &'a [&'a str]) -> Self {
        Self { label, keywords }
    }
}

/// One surviving candidate: where it was in the input, and how well it matched.
///
/// `score` is a relevance number, only meaningful against the other scores of the same
/// [`rank`] call — a row matched on its label carries [`LABEL_BAND`] on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranked {
    pub index: usize,
    pub score: i32,
}

/// Per matched character.
const MATCH: i32 = 12;
/// On top of `MATCH`, for a character that follows the previous match directly: a run of
/// letters is what the user is actually typing.
const CONSECUTIVE: i32 = 16;
/// On top of `MATCH`, for a match at the start of a word — "sl" should find "Sleep
/// timer" ahead of a word with an `s` and an `l` scattered through it.
const WORD_START: i32 = 18;
/// Per character skipped before the first match, so "Theme" beats "Toggle fullscreen"
/// for a query that starts at the beginning of one and in the middle of the other.
const LEADING_SKIP: i32 = -3;
/// Per character skipped between two matches. A third of what a match is worth, so a
/// query whose letters are scattered across a long label ("station" in "Sort this list:
/// Duration") scores below one that is really about the row.
const GAP: i32 = -4;
/// For a label the whole query is a prefix of.
const PREFIX: i32 = 40;
/// For a label the query is exactly, ignoring case.
const EXACT: i32 = 70;
/// What a match on a keyword rather than on the label costs.
///
/// A keyword is a way *in* to a row whose name the user does not know ("skip" for "Next
/// track"); it must not outrank a row whose name they have actually started typing. The
/// discount is a little more than [`PREFIX`], which together with keywords never earning
/// the prefix/exact bonuses themselves (see [`fuzzy_score`]) is what keeps a label match
/// ahead of an identical keyword match.
const KEYWORD_PENALTY: i32 = 40;

/// How well `query` matches `text`, or `None` if it does not match at all.
///
/// A match means every character of the query appears in the text, in order, ignoring
/// case (the usual "fuzzy" rule: `shfl` finds "Shuffle"). An empty query matches
/// everything with a score of 0, which is what makes "show me everything" the same code
/// path as a search.
///
/// On top of [`match_score`]'s per-character scoring, a text the query is a prefix of
/// (or is exactly) earns a bonus: those two say "this is the name of the thing I want",
/// which is only true of the name itself — a keyword is scored without them.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let mut score = match_score(query, text)?;
    let query: Vec<char> = query.trim().to_lowercase().chars().collect();
    if query.is_empty() {
        return Some(score);
    }
    let haystack: Vec<char> = text.to_lowercase().chars().collect();
    if haystack.starts_with(&query) {
        score += PREFIX;
        if haystack.len() == query.len() {
            score += EXACT;
        }
    }
    Some(score)
}

/// The per-character half of the score: matches, runs, word starts and the gaps between
/// them, with no "this is its name" bonus.
fn match_score(query: &str, text: &str) -> Option<i32> {
    let query: Vec<char> = query.trim().to_lowercase().chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    let haystack: Vec<char> = text.to_lowercase().chars().collect();

    let mut score = 0;
    let mut matched = 0;
    let mut previous: Option<usize> = None;
    for (index, candidate) in haystack.iter().enumerate() {
        if matched == query.len() {
            break;
        }
        if *candidate != query[matched] {
            continue;
        }
        score += MATCH;
        match previous {
            None => score += LEADING_SKIP * index as i32,
            Some(previous) if previous + 1 == index => score += CONSECUTIVE,
            Some(previous) => score += GAP * (index - previous - 1) as i32,
        }
        if is_word_start(&haystack, index) {
            score += WORD_START;
        }
        previous = Some(index);
        matched += 1;
    }

    if matched < query.len() {
        return None;
    }
    Some(score)
}

/// Whether the character at `index` starts a word: the first one, or one that follows a
/// separator.
fn is_word_start(haystack: &[char], index: usize) -> bool {
    match index.checked_sub(1).and_then(|before| haystack.get(before)) {
        None => true,
        Some(before) => !before.is_alphanumeric(),
    }
}

/// The candidates that match `query`, best first.
///
/// Ties keep the input order (the registry's own order, which is the order a menu would
/// list them in), so the result is fully determined by the query and the input: the same
/// call always gives the same list, which is what the palette's rows depend on.
pub fn rank(query: &str, candidates: &[Candidate<'_>]) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = candidates
        .iter()
        .enumerate()
        .filter_map(|(index, candidate)| {
            best_score(query, candidate).map(|score| Ranked { index, score })
        })
        .collect();
    // `sort_by_key` is stable, so equal scores come out in input order.
    ranked.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    ranked
}

/// The better of the label's score and the best keyword's, the keywords discounted by
/// [`KEYWORD_PENALTY`] and scored without the prefix/exact bonuses.
fn best_score(query: &str, candidate: &Candidate<'_>) -> Option<i32> {
    let label = fuzzy_score(query, candidate.label);
    let keyword = candidate
        .keywords
        .iter()
        .filter_map(|keyword| match_score(query, keyword))
        .max()
        .map(|score| score - KEYWORD_PENALTY);
    match (label, keyword) {
        (Some(label), Some(keyword)) => Some(label.max(keyword)),
        (Some(label), None) => Some(label),
        (None, keyword) => keyword,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_query_matches_everything_equally() {
        assert_eq!(fuzzy_score("", "Anything at all"), Some(0));
        assert_eq!(fuzzy_score("   ", "Anything at all"), Some(0));
        let candidates = [Candidate::new("Second"), Candidate::new("First")];
        let ranked = rank("", &candidates);
        assert_eq!(
            ranked.iter().map(|hit| hit.index).collect::<Vec<_>>(),
            vec![0, 1],
            "with nothing typed the input order stands"
        );
    }

    #[test]
    fn characters_must_appear_in_order_but_need_not_be_adjacent() {
        assert!(fuzzy_score("shfl", "Shuffle").is_some());
        assert!(fuzzy_score("sleep", "Sleep timer").is_some());
        assert!(fuzzy_score("pelse", "Sleep").is_none(), "wrong order");
        assert!(fuzzy_score("sleepy", "Sleep").is_none(), "extra letter");
    }

    #[test]
    fn matching_ignores_case_on_both_sides() {
        assert!(fuzzy_score("FLAC", "flac").is_some());
        assert!(fuzzy_score("tHeMe", "Theme").is_some());
    }

    #[test]
    fn an_exact_label_outranks_a_prefix_which_outranks_a_scattered_match() {
        let exact = fuzzy_score("theme", "Theme").expect("matches");
        let prefix = fuzzy_score("theme", "Theme and colours").expect("matches");
        let scattered = fuzzy_score("theme", "Toggle the menu").expect("matches");
        assert!(exact > prefix, "{exact} should beat {prefix}");
        assert!(prefix > scattered, "{prefix} should beat {scattered}");
    }

    #[test]
    fn a_run_of_letters_beats_the_same_letters_spread_out() {
        let run = fuzzy_score("next", "Next track").expect("matches");
        let spread = fuzzy_score("next", "Now playing, expanded, with text").expect("matches");
        assert!(run > spread, "{run} should beat {spread}");
    }

    #[test]
    fn initials_find_a_multi_word_label() {
        let initials = fuzzy_score("np", "Now playing").expect("matches");
        let inside = fuzzy_score("np", "Open the panel").expect("matches");
        assert!(initials > inside, "{initials} should beat {inside}");
    }

    #[test]
    fn a_keyword_finds_a_row_without_outranking_a_label_match() {
        let candidates = [
            Candidate::with_keywords("Next track", &["skip"]),
            Candidate::with_keywords("Skip silence", &["quiet"]),
        ];
        let ranked = rank("skip", &candidates);
        assert_eq!(ranked.len(), 2);
        assert_eq!(
            ranked[0].index, 1,
            "the label match comes before the keyword match"
        );
    }

    #[test]
    fn a_row_that_does_not_match_at_all_is_dropped() {
        let candidates = [
            Candidate::new("Playback speed"),
            Candidate::with_keywords("Theme", &["dark", "light"]),
        ];
        let ranked = rank("dark", &candidates);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].index, 1);
        assert!(rank("zzz", &candidates).is_empty());
    }

    /// Two runs of the same query over the same list must give the same answer, down to
    /// the order of equal scores: the palette's selection moves with the row order.
    #[test]
    fn ranking_is_deterministic() {
        let candidates = [
            Candidate::new("Shuffle"),
            Candidate::new("Shuffle: album runs"),
            Candidate::new("Cycle the shuffle mode"),
        ];
        let first = rank("shuffle", &candidates);
        let second = rank("shuffle", &candidates);
        assert_eq!(first, second);
        assert_eq!(first[0].index, 0, "the plain label wins");
    }
}
