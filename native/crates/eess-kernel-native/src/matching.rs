//! `matching.ts`: two selections matched by key or by a predicate over each pair.
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// How `matchSelections` matches two selections: by a predicate over each pair, or by a key on each
/// side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    Predicate,
    Keys,
}

/// The `TypeError` `matchSelections` throws when it is given neither.
pub const NEITHER_PREDICATE_NOR_KEYS: &str =
    "matchSelections requires either matchBy or both leftKey and rightKey";

/// `matchSelections`' choice, from which of its options are set (truthy): `matchBy` wins; otherwise
/// both keys are needed, and without them the call is refused.
pub fn strategy(match_by: bool, left_key: bool, right_key: bool) -> Result<Strategy, &'static str> {
    if match_by {
        Ok(Strategy::Predicate)
    } else if left_key && right_key {
        Ok(Strategy::Keys)
    } else {
        Err(NEITHER_PREDICATE_NOR_KEYS)
    }
}

/// `setCorrespondence(aKeys, bKeys)`: two key sets compared by identity. Each side's keys collapse
/// (set semantics), and `missing` (A less B) and `orphans` (B less A) keep the order each key first
/// appears in its side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetCorrespondence {
    pub missing: Vec<String>,
    pub orphans: Vec<String>,
    pub a_empty: bool,
    pub b_empty: bool,
}

/// `setCorrespondence(aKeys, bKeys)`
pub fn set_correspondence(a: &[String], b: &[String]) -> SetCorrespondence {
    let first = |keys: &[String]| -> Vec<String> {
        let mut seen = HashSet::new();
        keys.iter()
            .filter(|k| seen.insert(k.as_str()))
            .cloned()
            .collect()
    };
    let (a, b) = (first(a), first(b));
    let (in_a, in_b): (HashSet<&str>, HashSet<&str>) = (
        a.iter().map(String::as_str).collect(),
        b.iter().map(String::as_str).collect(),
    );
    SetCorrespondence {
        missing: a
            .iter()
            .filter(|k| !in_b.contains(k.as_str()))
            .cloned()
            .collect(),
        orphans: b
            .iter()
            .filter(|k| !in_a.contains(k.as_str()))
            .cloned()
            .collect(),
        a_empty: a.is_empty(),
        b_empty: b.is_empty(),
    }
}

pub struct Matched {
    pub left_unmatched: Vec<usize>,
    pub right_unmatched: Vec<usize>,
    pub left_ambiguous: Vec<usize>,
}

/// `matchSelections`' answer: every matched pair (left, right) in eess's order, the left and right
/// elements with no counterpart, and the left elements with more than one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Paired {
    pub pairs: Vec<(usize, usize)>,
    pub left_unmatched: Vec<usize>,
    pub right_unmatched: Vec<usize>,
    pub left_ambiguous: Vec<usize>,
}

/// `matchSelections` by key: each left element paired with every right element of its key, in the
/// right side's order. A key is whatever the host compares keys by (eess's `Map`).
pub fn pair_by_keys<K: Eq + Hash>(left: &[K], right: &[K]) -> Paired {
    let mut right_by_key: HashMap<&K, Vec<usize>> = HashMap::new();
    for (r, k) in right.iter().enumerate() {
        right_by_key.entry(k).or_default().push(r);
    }
    // `rightUnmatched` asks only whether a left element has the key: how many is never read.
    let left_keys: HashSet<&K> = left.iter().collect();
    let on_right = |l: usize| right_by_key.get(&left[l]).map_or(0, Vec::len);
    Paired {
        pairs: left
            .iter()
            .enumerate()
            .flat_map(|(l, k)| {
                right_by_key
                    .get(k)
                    .into_iter()
                    .flatten()
                    .map(move |r| (l, *r))
            })
            .collect(),
        left_unmatched: (0..left.len()).filter(|l| on_right(*l) == 0).collect(),
        right_unmatched: (0..right.len())
            .filter(|r| !left_keys.contains(&right[*r]))
            .collect(),
        left_ambiguous: (0..left.len()).filter(|l| on_right(*l) > 1).collect(),
    }
}

/// `matchSelections` by a predicate: `matched[l * right + r]` is what it answered for the pair, asked
/// left by left. An element is matched, and counted, by its identity (`left_ids`, `right_ids`: the
/// same element given twice is one element, as eess's `Set` and `Map` of elements have it).
pub fn pair_by_predicate(left_ids: &[u64], right_ids: &[u64], matched: &[bool]) -> Paired {
    let nr = right_ids.len();
    let mut pairs = Vec::new();
    let (mut matched_left, mut matched_right) = (HashSet::new(), HashSet::new());
    let mut matches: HashMap<u64, usize> = HashMap::new();
    for (k, yes) in matched.iter().enumerate() {
        let (l, r) = (k / nr.max(1), k % nr.max(1));
        if let (true, Some(lid), Some(rid)) = (*yes, left_ids.get(l), right_ids.get(r)) {
            pairs.push((l, r));
            matched_left.insert(*lid);
            matched_right.insert(*rid);
            *matches.entry(*lid).or_default() += 1;
        }
    }
    Paired {
        pairs,
        left_unmatched: (0..left_ids.len())
            .filter(|l| !matched_left.contains(&left_ids[*l]))
            .collect(),
        right_unmatched: (0..nr)
            .filter(|r| !matched_right.contains(&right_ids[*r]))
            .collect(),
        left_ambiguous: (0..left_ids.len())
            .filter(|l| matches.get(&left_ids[*l]).copied().unwrap_or(0) > 1)
            .collect(),
    }
}

/// `matchSelections` by key, without the pairs.
pub fn match_selections(left: &[String], right: &[String]) -> Matched {
    let Paired {
        left_unmatched,
        right_unmatched,
        left_ambiguous,
        ..
    } = pair_by_keys(left, right);
    Matched {
        left_unmatched,
        right_unmatched,
        left_ambiguous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn eess() -> Value {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/matching.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        doc
    }

    /// eess's `matchSelections` (`tests/eess_pool/record.mjs`): a predicate when one is given,
    /// whatever the keys; both keys otherwise; neither, refused with its `TypeError`.
    #[test]
    fn the_strategy_is_eess_s() {
        for case in eess()["strategy"].as_array().unwrap() {
            let answer = match strategy(case[0] == true, case[1] == true, case[2] == true) {
                Ok(Strategy::Predicate) => "predicate".to_string(),
                Ok(Strategy::Keys) => "keys".to_string(),
                Err(message) => format!("TypeError: {message}"),
            };
            assert_eq!(answer, case[3].as_str().unwrap(), "{case}");
        }
    }

    /// By key, what eess leaves unmatched on each side and ambiguous on the left: no keys, one
    /// side's alone, keys repeated on either side.
    #[test]
    fn matching_by_key_leaves_what_eess_leaves() {
        let strings = |v: &Value| -> Vec<String> { serde_json::from_value(v.clone()).unwrap() };
        let indices = |v: &Value| -> Vec<usize> { serde_json::from_value(v.clone()).unwrap() };
        for case in eess()["byKey"].as_array().unwrap() {
            let m = match_selections(&strings(&case["left"]), &strings(&case["right"]));
            assert_eq!(m.left_unmatched, indices(&case["leftUnmatched"]), "{case}");
            assert_eq!(
                m.right_unmatched,
                indices(&case["rightUnmatched"]),
                "{case}"
            );
            assert_eq!(m.left_ambiguous, indices(&case["leftAmbiguous"]), "{case}");
        }
    }
}
