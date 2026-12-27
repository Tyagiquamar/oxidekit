/// Scored fuzzy match for command palette and tool filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: i32,
    pub positions: Vec<usize>,
}

/// Case-insensitive subsequence matcher with prefix, word-boundary, and adjacency bonuses.
pub fn fuzzy_match(query: &str, candidate: &str) -> Option<FuzzyMatch> {
    let query = query.trim();
    if query.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            positions: Vec::new(),
        });
    }

    let q_chars: Vec<char> = query.to_lowercase().chars().collect();
    let c_lower: Vec<char> = candidate.to_lowercase().chars().collect();
    let c_orig: Vec<char> = candidate.chars().collect();

    let mut positions = Vec::with_capacity(q_chars.len());
    let mut score = 0i32;
    let mut q_idx = 0usize;
    let mut prev_pos: Option<usize> = None;

    for (c_idx, ch) in c_lower.iter().enumerate() {
        if q_idx == q_chars.len() {
            break;
        }
        if *ch == q_chars[q_idx] {
            score += 10;
            if c_idx == 0 {
                score += 20;
            } else {
                let prev = c_orig[c_idx - 1];
                if matches!(prev, ' ' | '-' | '_' | '/' | ':' | '.')
                    || (prev.is_lowercase() && c_orig[c_idx].is_uppercase())
                {
                    score += 14;
                }
            }
            if let Some(p) = prev_pos
                && c_idx == p + 1
            {
                score += 12;
            }
            positions.push(c_idx);
            prev_pos = Some(c_idx);
            q_idx += 1;
        } else {
            score -= 1;
        }
    }

    if q_idx == q_chars.len() {
        if c_lower == q_chars {
            score += 50;
        }
        Some(FuzzyMatch { score, positions })
    } else {
        None
    }
}

/// Filters and ranks candidate items by best fuzzy score across multiple searchable fields.
pub fn rank_items<'a, T, F>(query: &str, items: &'a [T], fields: F) -> Vec<(&'a T, i32)>
where
    F: Fn(&'a T) -> Vec<&'a str>,
{
    let mut ranked: Vec<(&'a T, i32)> = items
        .iter()
        .filter_map(|item| {
            let best = fields(item)
                .into_iter()
                .filter_map(|field| fuzzy_match(query, field).map(|m| m.score))
                .max()?;
            Some((item, best))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_prefers_prefix_and_word_boundary() {
        let m1 = fuzzy_match("jf", "JSON Formatter").unwrap();
        let m2 = fuzzy_match("jf", "Objectify Java").unwrap();
        assert!(m1.score > m2.score);
        assert_eq!(m1.positions, vec![0, 5]);
        assert!(fuzzy_match("zzz", "JSON Formatter").is_none());
    }

    #[test]
    fn empty_query_matches_all() {
        let m = fuzzy_match("", "Anything").unwrap();
        assert_eq!(m.score, 0);
        assert!(m.positions.is_empty());
    }
}
