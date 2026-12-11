//! A bound on what a long-lived link or handle keeps between its requests (finding 4164).
//!
//! A command line's run ends and gives back everything it read. A `serve` link or a host's handle
//! lives on, so each map it keeps (projects, parses) is trimmed between requests: the entries that
//! arrived first go first while the map is over its bound, and an entry the last request brought in
//! is never removed, so a request never loses what it just read. A removed entry is read again when
//! a later request asks for it, which gives the same answer from the same files.
use std::collections::{HashMap, HashSet};

/// The order in which a map's keys arrived, for trimming it.
#[derive(Debug, Default)]
pub struct Arrivals {
    order: Vec<String>,
}

impl Arrivals {
    /// Notes the keys that arrived since the last call (in key order, after every earlier one),
    /// forgets the ones that left, then removes the earliest entries while the map's total weight is
    /// over `cap`, never one that arrived since the last call. Answers how many it removed.
    pub fn trim<V>(
        &mut self,
        map: &mut HashMap<String, V>,
        cap: usize,
        weight: impl Fn(&V) -> usize,
    ) -> usize {
        self.order.retain(|key| map.contains_key(key));
        let old = self.order.len();
        let known: HashSet<&String> = self.order.iter().collect();
        let mut arrived: Vec<String> = map
            .keys()
            .filter(|key| !known.contains(key))
            .cloned()
            .collect();
        arrived.sort();
        self.order.extend(arrived);
        let mut total: usize = map.values().map(&weight).sum();
        let mut removed = 0;
        while total > cap && removed < old {
            if let Some(value) = map.remove(&self.order[removed]) {
                total -= weight(&value);
            }
            removed += 1;
        }
        self.order.drain(..removed);
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(keys: &[&str]) -> HashMap<String, usize> {
        keys.iter().map(|k| (k.to_string(), 1)).collect()
    }

    #[test]
    fn the_earliest_entries_go_first_and_the_last_requests_stay() {
        let mut arrivals = Arrivals::default();
        let mut m = map(&["a", "b"]);
        assert_eq!(
            arrivals.trim(&mut m, 1, |w| *w),
            0,
            "what just arrived stays"
        );
        m.insert("c".into(), 1);
        assert_eq!(arrivals.trim(&mut m, 1, |w| *w), 2);
        assert_eq!(m.keys().collect::<Vec<_>>(), vec!["c"]);
        m.insert("d".into(), 1);
        m.insert("e".into(), 1);
        assert_eq!(arrivals.trim(&mut m, 2, |w| *w), 1);
        let mut kept: Vec<_> = m.keys().cloned().collect();
        kept.sort();
        assert_eq!(kept, vec!["d", "e"]);
    }

    /// A map at its bound is not trimmed; one over it loses its earliest entries until it is at or
    /// under the bound, and no more.
    #[test]
    fn trimming_stops_at_the_bound() {
        let mut arrivals = Arrivals::default();
        let mut m = map(&["a", "b"]);
        arrivals.trim(&mut m, 10, |w| *w);
        m.insert("c".into(), 1);
        assert_eq!(arrivals.trim(&mut m, 3, |w| *w), 0, "at the bound");
        m.insert("d".into(), 1);
        assert_eq!(arrivals.trim(&mut m, 3, |w| *w), 1, "one over");
        let mut kept: Vec<_> = m.keys().cloned().collect();
        kept.sort();
        assert_eq!(kept, vec!["b", "c", "d"]);
    }

    #[test]
    fn weight_is_counted_and_a_key_that_left_is_forgotten() {
        let mut arrivals = Arrivals::default();
        let mut m: HashMap<String, usize> = [("a".to_string(), 5), ("b".to_string(), 5)].into();
        arrivals.trim(&mut m, 100, |w| *w);
        m.remove("a");
        m.insert("c".into(), 7);
        assert_eq!(arrivals.trim(&mut m, 8, |w| *w), 1);
        assert_eq!(m.keys().collect::<Vec<_>>(), vec!["c"]);
        assert!(arrivals.order == vec!["c".to_string()]);
    }
}
