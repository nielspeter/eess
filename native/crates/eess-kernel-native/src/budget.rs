//! The budget of a bounded instrument, and what it says when it runs out
//! ([ADR-016](../../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)): an
//! instrument that may give up counts what it reads against a [`Budget`], each read under the name of
//! what consumed it, and one that gave up hands on an [`Exhaustion`] that names what consumed the
//! budget, largest first, so that the remedy is real (clause 4). It was eess-ts's alone (`disk-set.ts`'s
//! `WalkExhaustion`, the walk of the disk under a project); the kernel owns it so that every dialect's
//! instrument that can run out says so the same way (plan 0686, task 107). What the instrument is,
//! how large its budget is (clause 5: set from a measurement of that instrument) and the sentences of
//! its finding stay the dialect's.
//!
//! Not [`crate::bounded`], which bounds what a handle keeps between requests, by weight: this is what
//! one instrument may read before it gives up.
use std::collections::HashMap;

/// What a bounded instrument may still read, and what it read for each consumer.
#[derive(Debug)]
pub struct Budget {
    limit: i64,
    left: i64,
    consumers: HashMap<String, i64>,
}

impl Budget {
    /// A budget of `limit` units (a walk's are directory entries).
    pub fn new(limit: i64) -> Budget {
        Budget {
            limit,
            left: limit,
            consumers: HashMap::new(),
        }
    }

    /// Spends `units` read for `consumer`; `false` once more is spent than the budget holds. Counted
    /// before it is checked, so the consumer that pushed the instrument over is among those named.
    pub fn spend(&mut self, consumer: &str, units: i64) -> bool {
        *self.consumers.entry(consumer.to_string()).or_insert(0) += units;
        self.left -= units;
        self.left >= 0
    }

    /// What an instrument over `root` that gave up says of it (`exhaustedDiskSet`): each consumer
    /// with what it read, largest first, then by its name in UTF-16 code units.
    pub fn exhausted(self, root: String) -> Exhaustion {
        let mut consumers: Vec<(String, i64)> = self.consumers.into_iter().collect();
        consumers.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.encode_utf16().cmp(b.0.encode_utf16()))
        });
        Exhaustion {
            root,
            budget: self.limit,
            consumers,
        }
    }
}

/// `WalkExhaustion`: what the instrument was run over, the budget it gave up past, and what it read
/// for each consumer, largest first (spike 0368's remedy names them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exhaustion {
    pub root: String,
    pub budget: i64,
    pub consumers: Vec<(String, i64)>,
}

impl Exhaustion {
    /// As a host is handed it: `{"root", "budget", "consumers": [{"dir", "entries"}…]}`.
    pub fn for_host(&self) -> serde_json::Value {
        serde_json::json!({
            "root": self.root,
            "budget": self.budget,
            "consumers": self.consumers.iter().map(|(dir, entries)| serde_json::json!({ "dir": dir, "entries": entries })).collect::<Vec<_>>(),
        })
    }

    /// The first `named` consumers as a finding lists them, each with what it read and its share of
    /// all that was read: `dist (812 entries, 74%), .cache (201 entries, 18%)`.
    pub fn listed(&self, named: usize) -> String {
        let total: i64 = self.consumers.iter().map(|(_, n)| n).sum();
        let share = |n: i64| {
            if total == 0 {
                "0%".to_string()
            } else {
                format!("{}%", ((n as f64 / total as f64) * 100.0).round())
            }
        };
        self.consumers
            .iter()
            .take(named)
            .map(|(dir, n)| format!("{dir} ({n} entries, {})", share(*n)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A budget holds until more is spent than it has: spending all of it is within it, and the
    /// consumer that pushed it over is counted with the rest.
    #[test]
    fn a_budget_runs_out_past_its_limit_and_counts_what_pushed_it_over() {
        let mut budget = Budget::new(10);
        assert!(budget.spend("src", 4));
        assert!(budget.spend("dist", 6));
        assert!(!budget.spend("dist", 1));
        assert!(!budget.spend("src", 0));
        let gave_up = budget.exhausted("/repo".to_string());
        assert_eq!((gave_up.root.as_str(), gave_up.budget), ("/repo", 10));
        assert_eq!(
            gave_up.consumers,
            [("dist".to_string(), 7), ("src".to_string(), 4)]
        );
    }

    /// Consumers are said largest first; of two that read as much, by name in UTF-16 code units, as
    /// eess-ts sorts them (a name past the basic plane sorts before one at its end there, and after
    /// it by code point).
    #[test]
    fn consumers_are_largest_first_then_by_name_in_code_units() {
        let mut budget = Budget::new(0);
        for (name, units) in [
            ("b", 2),
            ("\u{ff5e}", 2),
            ("\u{1f600}", 2),
            ("a", 2),
            ("z", 5),
        ] {
            budget.spend(name, units);
        }
        let names: Vec<String> = budget
            .exhausted(String::new())
            .consumers
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["z", "a", "b", "\u{1f600}", "\u{ff5e}"]);
    }

    /// What a host is handed, its members in the order eess-ts wrote them, and what a finding lists: the
    /// first of them, each with its share.
    #[test]
    fn an_exhaustion_is_handed_to_a_host_and_listed_in_a_finding() {
        let gave_up = Exhaustion {
            root: "/repo".to_string(),
            budget: 5,
            consumers: vec![
                ("dist".to_string(), 6),
                (".".to_string(), 2),
                ("src".to_string(), 1),
            ],
        };
        assert_eq!(
            gave_up.for_host().to_string(),
            r#"{"root":"/repo","budget":5,"consumers":[{"dir":"dist","entries":6},{"dir":".","entries":2},{"dir":"src","entries":1}]}"#
        );
        assert_eq!(
            gave_up.listed(2),
            "dist (6 entries, 67%), . (2 entries, 22%)"
        );
        assert_eq!(gave_up.listed(0), "");
        let nothing = Exhaustion {
            root: String::new(),
            budget: 0,
            consumers: vec![("a".to_string(), 0)],
        };
        assert_eq!(nothing.listed(4), "a (0 entries, 0%)");
    }
}
