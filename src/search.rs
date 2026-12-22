// Lower scores win. Input names have already been lowercased during discovery.
fn score(name: &str, query: &str) -> Option<(u8, usize)> {
    if query.is_empty() || name == query {
        return Some((0, 0));
    }
    if name.starts_with(query) {
        return Some((1, 0));
    }
    if let Some(index) = name.find(query) {
        let boundary = name[..index].ends_with(|c: char| !c.is_alphanumeric());
        return Some((if boundary { 2 } else { 3 }, index));
    }
    let mut rest = name;
    let mut gaps = 0;
    for ch in query.chars().filter(|c| !c.is_whitespace()) {
        let position = rest.find(ch)?;
        gaps += position;
        rest = &rest[position + ch.len_utf8()..];
    }
    Some((4, gaps))
}

pub fn rank<'a>(names: impl Iterator<Item = &'a str>, query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut results: Vec<_> = names
        .enumerate()
        .filter_map(|(i, name)| score(name, &query).map(|s| (s, i)))
        .collect();
    results.sort_unstable();
    results.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_matches_and_keep_pinned_order_for_ties() {
        let names = [
            "web kit",
            "kitty",
            "kit",
            "toolkit",
            "kite",
            "k integer t",
            "other",
        ];
        assert_eq!(rank(names.into_iter(), "  KIT "), [2, 1, 4, 0, 3, 5]);
        assert_eq!(rank(names.into_iter(), ""), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn unicode_subsequence_and_misses() {
        assert!(score("éditeur", "édr").is_some());
        assert!(score("éditeur", "ré").is_none());
        assert!(score("terminal", "t m l").is_some());
    }
}
