//! A bound on what a long-lived link or handle keeps between its requests (finding 4164).
//!
//! A command line's run ends and gives back everything it read. A `serve` link or a host's handle
//! lives on, so each map it keeps (projects, parses) is trimmed between requests: the entries that
//! arrived first go first while the map is over its bound, and an entry the last request brought in
//! is never removed, so a request never loses what it just read. A removed entry is read again when
//! a later request asks for it, which gives the same answer from the same files.
//!
//! Not [`crate::budget`], which is what one bounded instrument may read before it gives up (ADR-016).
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

    /// [`Arrivals::trim`] for a map its owner only grows between calls (an entry is inserted, and
    /// removed only here): with no entry inserted since the last walk, and that walk leaving the map
    /// within `cap`, a walk would remove nothing, so none is made (bug 0699: a link that walked every
    /// parse it keeps after every request made each call pay for every corpus held). Answers how many
    /// it removed. Only [`BoundedMap`] calls it, which holds that invariant by its type (bug 0718).
    fn trim_grown<V>(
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

    /// Forgets that `keys` arrived: each arrives again at the next walk, which a map with fewer keys
    /// known than it holds makes ([`Arrivals::trim_grown`]).
    fn forget(&mut self, keys: &HashSet<String>) {
        if !keys.is_empty() {
            self.order.retain(|key| !keys.contains(key));
        }
    }
}

/// A map a link or a handle keeps between its requests, bounded by weight (bug 0718): an entry is
/// read, kept where its key is absent, or replaced, and none leaves but by [`BoundedMap::trim`], the
/// earliest-arrived going first, as [`Arrivals::trim`] trims, or let go by its owner under its own key
/// ([`BoundedMap::let_go`], bug 1085: an entry its owner will not hand out again, before it makes the
/// one that takes its place). A replaced entry arrives again, so the
/// request that brought it in does not lose it, and the next trim walks the whole map: the map did
/// not only grow, and the replacement may weigh more. A trim after keeps alone walks only where an
/// entry arrived or the last walk left the map over its bound (bug 0699): where no walk can remove
/// anything, none is made.
///
/// A replaced entry is kept by the trim after it, and goes at the next:
///
/// ```
/// use eess_kernel::bounded::BoundedMap;
/// let mut m: BoundedMap<usize> = BoundedMap::new(|w| *w);
/// m.keep("a".to_string(), || 1);
/// m.replace("a".to_string(), 2);
/// assert_eq!(m.trim(0), 0);
/// assert_eq!(m.trim(0), 1);
/// ```
///
/// Its fields are private, it hands out no `&mut` to an entry, and its only `&mut self` methods are
/// `keep`, `replace`, `grew`, `let_go` and `trim`. These, written from the lines above, do not compile (a
/// `compile_fail` passes on any error, so each names one door: a `remove`, the map's field, a
/// `get_mut`, and the skipping trim of [`Arrivals`], which is the map's alone):
///
/// ```compile_fail
/// use eess_kernel::bounded::BoundedMap;
/// let mut m: BoundedMap<usize> = BoundedMap::new(|w| *w);
/// m.keep("a".to_string(), || 1);
/// m.remove("a");
/// ```
///
/// ```compile_fail
/// use eess_kernel::bounded::BoundedMap;
/// let mut m: BoundedMap<usize> = BoundedMap::new(|w| *w);
/// m.keep("a".to_string(), || 1);
/// m.map.remove("a");
/// ```
///
/// ```compile_fail
/// use eess_kernel::bounded::BoundedMap;
/// let mut m: BoundedMap<usize> = BoundedMap::new(|w| *w);
/// m.keep("a".to_string(), || 1);
/// *m.get_mut("a").unwrap() = 9;
/// ```
///
/// ```compile_fail
/// use std::collections::HashMap;
/// use eess_kernel::bounded::Arrivals;
/// let mut m: HashMap<String, usize> = HashMap::new();
/// Arrivals::default().trim_grown(&mut m, 0, |w| *w);
/// ```
///
/// [`Arrivals::trim`], which walks every time, is anyone's:
///
/// ```
/// use std::collections::HashMap;
/// use eess_kernel::bounded::Arrivals;
/// let mut m: HashMap<String, usize> = HashMap::new();
/// Arrivals::default().trim(&mut m, 0, |w| *w);
/// ```
pub struct BoundedMap<V> {
    map: HashMap<String, V>,
    arrivals: Arrivals,
    /// What an entry weighs against the bound.
    weight: fn(&V) -> usize,
    /// The keys whose entries were replaced since the last trim: each arrives again there, and the
    /// trim walks the whole map.
    replaced: HashSet<String>,
}

impl<V> BoundedMap<V> {
    /// An empty map whose entries weigh what `weight` says. An entry must weigh the same for as long
    /// as it is kept, unless its owner says it grew ([`BoundedMap::grew`]): a trim after keeps alone
    /// trusts the weight its last walk measured, so an entry that grew inside the map unannounced (a
    /// reading made lazily) would keep the map over its bound. Weigh what an entry holds once
    /// complete, as eess-ts's `HeldFile::weight` does, or announce each growth, as eess-py's held
    /// reads do (plan 0795).
    pub fn new(weight: fn(&V) -> usize) -> Self {
        Self {
            map: HashMap::new(),
            arrivals: Arrivals::default(),
            weight,
            replaced: HashSet::new(),
        }
    }

    /// The entry kept under `key`.
    pub fn get(&self, key: &str) -> Option<&V> {
        self.map.get(key)
    }

    /// The entry kept under `key`, `value` kept first where none is: a kept entry is never replaced
    /// by this.
    pub fn keep(&mut self, key: String, value: impl FnOnce() -> V) -> &V {
        self.map.entry(key).or_insert_with(value)
    }

    /// Keeps `value` under `key`, in place of the entry kept there: that key arrives again at the
    /// next trim, which walks the whole map. (A `HashMap::insert` over a kept key, trimmed by
    /// [`Arrivals::trim`], keeps the key where it first arrived instead.)
    pub fn replace(&mut self, key: String, value: V) {
        if self.map.contains_key(&key) {
            self.replaced.insert(key.clone());
        }
        self.map.insert(key, value);
    }

    /// The entry kept under `key` may weigh more than when it was kept (a read that goes on after it is
    /// kept): it arrives again at the next trim, as a replaced entry does, so that trim walks the
    /// whole map and weighs it anew, and keeps it as the request that grew it brought it in. A key the
    /// map does not hold is no error.
    pub fn grew(&mut self, key: &str) {
        if self.map.contains_key(key) {
            self.replaced.insert(key.to_owned());
        }
    }

    /// Lets the entry kept under `key` go, and answers whether one was kept: for an entry its owner
    /// will not hand out again (a read that no longer holds), let go before the one that takes its
    /// place is made, so that the two are never held at once (bug 1085). A key kept again after
    /// arrives again at the next trim, as a replaced entry does, so the request that brings it in
    /// does not lose it.
    pub fn let_go(&mut self, key: &str) -> bool {
        let kept = self.map.remove(key).is_some();
        if kept {
            self.replaced.insert(key.to_owned());
        }
        kept
    }

    /// Trims the map to `cap` of weight, the entries that arrived first going first and never one
    /// that arrived, or was replaced or grew, since the last trim. Answers how many it removed.
    pub fn trim(&mut self, cap: usize) -> usize {
        let replaced = std::mem::take(&mut self.replaced);
        self.arrivals.forget(&replaced);
        self.arrivals.trim_grown(&mut self.map, cap, self.weight)
    }

    /// How many entries are kept.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether no entry is kept.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// How many times [`BoundedMap::trim`] has walked the map whole (bug 0699).
    pub fn walks(&self) -> usize {
        self.arrivals.walks()
    }
}

#[cfg(test)]
mod tests {
    /// Plan 0795 (bug 0718's rule, the architecture review of #396): an entry that grows inside the
    /// map is weighed anew only once its owner says so. Unannounced, a trim after keeps alone trusts
    /// the last walk's weight and leaves the map over its bound; announced, the trim walks, lets the
    /// earlier entry go, and keeps the grown one, as the request that grew it brought it in.
    #[test]
    fn an_entry_that_grew_is_weighed_anew_once_announced() {
        use std::cell::Cell;
        let mut m: BoundedMap<Cell<usize>> = BoundedMap::new(Cell::get);
        m.keep("a".to_string(), || Cell::new(1));
        m.keep("b".to_string(), || Cell::new(1));
        assert_eq!(m.trim(3), 0);
        if let Some(a) = m.get("a") {
            a.set(5);
        }
        let walks = m.walks();
        assert_eq!(
            m.trim(3),
            0,
            "unannounced: nothing walked, the map stays over its bound"
        );
        assert_eq!(m.walks(), walks);
        m.grew("a");
        m.grew("absent");
        assert_eq!(m.trim(3), 1, "announced: walked, the earlier entry let go");
        assert!(m.get("a").is_some() && m.get("b").is_none());
        assert_eq!(m.walks(), walks + 1);
    }

    use super::*;

    /// Bug 1085: an entry let go is gone at once, and its key kept again arrives again: the trim after
    /// the request that brought it back never removes it, though the key was the earliest before.
    #[test]
    fn an_entry_let_go_is_gone_and_its_key_kept_again_arrives_again() {
        let mut m: BoundedMap<usize> = BoundedMap::new(|w| *w);
        m.keep("a".to_string(), || 1);
        m.keep("b".to_string(), || 1);
        assert_eq!(m.trim(10), 0);
        assert!(m.let_go("a"), "one was kept");
        assert!(!m.let_go("a") && !m.let_go("absent"), "none is kept now");
        assert!(m.get("a").is_none() && m.len() == 1);
        m.keep("a".to_string(), || 1);
        assert_eq!(m.trim(1), 1, "over the bound: the earliest goes");
        assert!(
            m.get("a").is_some() && m.get("b").is_none(),
            "the key kept again is the one that just arrived"
        );
        // Let go and not kept again: the map is as one that never held it.
        assert!(m.let_go("a"));
        assert_eq!(m.trim(0), 0);
        assert!(m.is_empty());
    }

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

    fn bounded(entries: &[(&str, usize)]) -> BoundedMap<usize> {
        let mut m = BoundedMap::new(|w| *w);
        for (k, w) in entries {
            m.keep(k.to_string(), || *w);
        }
        m
    }

    fn keys(m: &BoundedMap<usize>) -> Vec<String> {
        let mut keys: Vec<String> = m.map.keys().cloned().collect();
        keys.sort();
        keys
    }

    /// Bug 0718: keeping a key already kept hands back the entry kept first and makes none.
    #[test]
    fn a_bounded_maps_keep_never_replaces() {
        let mut m = bounded(&[("a", 1)]);
        assert_eq!(*m.keep("a".into(), || panic!("a kept key made again")), 1);
        assert_eq!(*m.keep("b".into(), || 2), 2);
        assert_eq!((m.get("a"), m.get("b"), m.len()), (Some(&1), Some(&2), 2));
    }

    /// Bug 0718, bug 0699's saving: a trim after keeps alone walks only when an entry arrived or the
    /// last walk left the map over its bound, and then the earliest go first.
    #[test]
    fn a_bounded_map_after_keeps_alone_is_walked_only_when_it_grew_or_is_over_its_bound() {
        let mut m = bounded(&[("a", 1), ("b", 1)]);
        assert_eq!(m.trim(10), 0);
        assert_eq!(m.walks(), 1, "the first trim walks");
        m.keep("a".into(), || 5);
        assert_eq!(m.trim(10), 0);
        assert_eq!(m.walks(), 1, "nothing arrived, within the bound: no walk");
        m.keep("c".into(), || 1);
        assert_eq!(m.trim(10), 0);
        assert_eq!(m.walks(), 2, "an arrival, within the bound: a walk");
        assert_eq!(m.trim(1), 2, "over a lowered bound: the earliest go");
        assert_eq!(m.walks(), 3);
        assert_eq!(keys(&m), ["c"]);
        assert_eq!(m.trim(1), 0);
        assert_eq!(m.walks(), 3, "within the bound again: no walk");
    }

    /// Bug 0718: a replace makes the next trim walk the whole map, though no key arrived, so a
    /// replacement heavier than the entry it replaced is trimmed for; the replaced entry arrived
    /// again, so that trim keeps it and the earliest other goes.
    #[test]
    fn a_replace_makes_the_next_trim_walk_the_whole_map() {
        let mut m = bounded(&[("a", 1), ("b", 1)]);
        assert_eq!(m.trim(2), 0);
        m.replace("a".into(), 5);
        assert_eq!(m.trim(2), 1, "over the bound: b, the earliest other, goes");
        assert_eq!(m.walks(), 2, "a replace: a walk");
        assert_eq!(keys(&m), ["a"]);
        assert_eq!(m.get("a"), Some(&5));
        assert_eq!(
            m.trim(2),
            1,
            "the replacement, alone over the bound, goes next"
        );
        assert!(m.is_empty());
        // A replace of a key not kept keeps it, as a keep would: it arrives, and stays that trim.
        m.replace("c".into(), 1);
        assert_eq!((m.len(), m.trim(0), m.walks()), (1, 0, 4));
        assert_eq!(m.trim(0), 1);
    }

    /// Bug 0718: a replaced key arrives again after every key kept before it, so the earliest of
    /// those goes first and it goes last.
    #[test]
    fn a_replaced_key_arrives_after_the_keys_kept_before_it() {
        let mut m = bounded(&[("a", 1), ("b", 1), ("c", 1)]);
        assert_eq!(m.trim(10), 0);
        m.replace("a".into(), 1);
        assert_eq!(m.trim(10), 0);
        assert_eq!(m.trim(2), 1);
        assert_eq!(keys(&m), ["a", "c"], "b, the earliest, goes");
        assert_eq!(m.trim(1), 1);
        assert_eq!(keys(&m), ["a"], "then c: a arrived last");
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
