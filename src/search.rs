use crate::theme::Icon;
use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

pub struct Searcher {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Searcher {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        }
    }

    /// Indices into `icons`, ranked by score then name; input order for an empty query.
    pub fn filter(&mut self, icons: &[Icon], query: &str, symbolic_only: bool) -> Vec<usize> {
        let candidates = icons
            .iter()
            .enumerate()
            .filter(|(_, icon)| !symbolic_only || icon.symbolic);
        if query.trim().is_empty() {
            return candidates.map(|(ix, _)| ix).collect();
        }
        let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
        let mut scored: Vec<(u32, usize)> = candidates
            .filter_map(|(ix, icon)| {
                let name = Utf32Str::new(&icon.name, &mut self.buf);
                pattern
                    .score(name, &mut self.matcher)
                    .map(|score| (score, ix))
            })
            .collect();
        scored.sort_unstable_by(|(sa, a), (sb, b)| {
            sb.cmp(sa).then_with(|| icons[*a].name.cmp(&icons[*b].name))
        });
        scored.into_iter().map(|(_, ix)| ix).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::IconKind;
    use std::path::PathBuf;

    fn icons(names: &[&str]) -> Vec<Icon> {
        names
            .iter()
            .map(|n| Icon {
                name: (*n).to_owned(),
                path: PathBuf::new(),
                kind: IconKind::Svg,
                symbolic: n.ends_with("-symbolic"),
            })
            .collect()
    }

    fn fixture() -> Vec<Icon> {
        icons(&[
            "edit-copy",
            "edit-copy-symbolic",
            "go-next",
            "go-next-symbolic",
            "folder",
        ])
    }

    fn filter(query: &str, symbolic_only: bool) -> Vec<usize> {
        Searcher::new().filter(&fixture(), query, symbolic_only)
    }

    #[test]
    fn empty_query_returns_all_in_order() {
        assert_eq!(filter("", false), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn whitespace_query_counts_as_empty() {
        assert_eq!(filter("  ", false), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn symbolic_only_filters() {
        assert_eq!(filter("", true), [1, 3]);
    }

    #[test]
    fn symbolic_only_applies_to_matches() {
        assert_eq!(filter("go", true), [3]);
    }

    #[test]
    fn fuzzy_matches_and_excludes() {
        assert_eq!(filter("fldr", false), [4]);
    }

    #[test]
    fn exact_name_ranks_first() {
        assert_eq!(filter("go-next", false).first(), Some(&2));
    }

    #[test]
    fn equal_scores_order_by_name() {
        let list = icons(&["b-icon", "a-icon"]);
        assert_eq!(Searcher::new().filter(&list, "icon", false), [1, 0]);
    }

    #[test]
    fn smart_case_uppercase_query_is_case_sensitive() {
        assert!(filter("FOLDER", false).is_empty());
    }

    #[test]
    fn smart_case_lowercase_query_is_insensitive() {
        let list = icons(&["Folder"]);
        assert_eq!(Searcher::new().filter(&list, "folder", false), [0]);
    }

    #[test]
    fn multi_word_query_requires_all_atoms() {
        let hits = filter("next go", false);
        assert!(hits.contains(&2) && hits.contains(&3));
        assert!(!hits.contains(&0));
    }
}
