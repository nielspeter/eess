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
    /// How many times [`Arrivals::trim`] walked the map (bug 0699: a measure of the work a link does
    /// between requests).
    walks: usize,
    /// The map's weight when the last walk ended; `None` before the first.
    left: Option<usize>,
}

impl Arrivals {
    /// How many times [`Arrivals::trim`] has walked the map whole.
    pub fn walks(&self) -> usize {
        self.walks
    }

    /// Notes the keys that arrived since the last call (in key order, after every earlier one),
    /// forgets the ones that left, then removes the earliest entries while the map's total weight is
    /// over `cap`, never one that arrived since the last call. Answers how many it removed.
    pub fn trim<V>(
        &mut self,
        map: &mut HashMap<String, V>,
        cap: usize,
        weight: impl Fn(&V) -> usize,
    ) -> usize {
        self.walks += 1;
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
        self.left = Some(total);
        removed
    }

    /// [`Arrivals::trim`] for a map its owner only grows between calls (an entry is inserted, or
    /// replaced by one of the same weight, and removed only here): with no entry inserted since the
    /// last walk, and that walk leaving the map within `cap`, a walk would remove nothing, so none is
    /// made (bug 0699: a link that walked every parse it keeps after every request made each call
    /// pay for every corpus held). Answers how many it removed.
    pub fn trim_grown<V>(
        &mut self,
        map: &mut HashMap<String, V>,
        cap: usize,
        weight: impl Fn(&V) -> usize,
    ) -> usize {
        if map.len() == self.order.len() && self.left.is_some_and(|left| left <= cap) {
            return 0;
        }
        self.trim(map, cap, weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(keys: &[&str]) -> HashMap<String, usize> {
        keys.iter().map(|k| (k.to_string(), 1)).collect()
    }

    /// Bug 0699: a map that only grows is walked again only when an entry arrived, or when the last
    /// walk left it over its bound; then it is trimmed as [`Arrivals::trim`] trims it.
    #[test]
    fn a_grown_map_is_walked_only_when_it_changed_or_is_over_its_bound() {
        let mut arrivals = Arrivals::default();
        let mut m = map(&["a", "b"]);
        assert_eq!(arrivals.trim_grown(&mut m, 10, |w| *w), 0);
        assert_eq!(arrivals.walks(), 1, "the first trim walks");
        assert_eq!(arrivals.trim_grown(&mut m, 10, |w| *w), 0);
        assert_eq!(
            arrivals.walks(),
            1,
            "nothing arrived, within the bound: no walk"
        );
        m.insert("c".to_string(), 1);
        assert_eq!(arrivals.trim_grown(&mut m, 10, |w| *w), 0);
        assert_eq!(arrivals.walks(), 2, "an arrival: a walk");
        // A bound lowered to 1: nothing arrived, so the earliest go until it holds.
        assert_eq!(arrivals.trim_grown(&mut m, 1, |w| *w), 2);
        assert_eq!(m.len(), 1);
        assert_eq!(arrivals.walks(), 3, "over the bound: a walk");
        assert_eq!(arrivals.trim_grown(&mut m, 1, |w| *w), 0);
        assert_eq!(arrivals.walks(), 3, "within the bound again: no walk");
    }

    /// Bug 0699: a walk that leaves the map over its bound, because what arrived since the last walk
    /// stays, is followed by another walk though nothing arrives, which then removes it.
    #[test]
    fn a_map_left_over_its_bound_by_its_arrivals_is_walked_again() {
        let mut arrivals = Arrivals::default();
        let mut m = map(&["a"]);
        assert_eq!(
            arrivals.trim_grown(&mut m, 0, |w| *w),
            0,
            "an arrival stays"
        );
        assert_eq!(arrivals.trim_grown(&mut m, 0, |w| *w), 1, "then goes");
        assert!(m.is_empty());
        assert_eq!(arrivals.walks(), 2);
    }

    /// Bug 0699: over one sequence of arrivals and bounds, [`Arrivals::trim_grown`] leaves the map
    /// and returns what [`Arrivals::trim`] does, step by step, with fewer walks.
    #[test]
    fn a_grown_map_is_trimmed_as_trim_trims_it() {
        let steps: [(&[(&str, usize)], usize); 9] = [
            (&[("a", 3), ("b", 2)], 10),
            (&[], 10),
            (&[("c", 4)], 10),
            (&[], 6),
            (&[], 6),
            (&[("d", 9)], 6),
            (&[], 6),
            (&[("e", 1), ("f", 1)], 100),
            (&[], 0),
        ];
        let (mut whole, mut grown) = (Arrivals::default(), Arrivals::default());
        let (mut m1, mut m2) = (HashMap::new(), HashMap::new());
        for (i, (arrive, cap)) in steps.iter().enumerate() {
            for (k, w) in arrive.iter() {
                m1.entry(k.to_string()).or_insert(*w);
                m2.entry(k.to_string()).or_insert(*w);
            }
            let removed = whole.trim(&mut m1, *cap, |w| *w);
            assert_eq!(grown.trim_grown(&mut m2, *cap, |w| *w), removed, "step {i}");
            assert_eq!(m1, m2, "step {i}");
        }
        assert!(
            grown.walks() < whole.walks(),
            "{} walks against {}",
            grown.walks(),
            whole.walks()
        );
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
