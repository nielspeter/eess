//! What a case runner did with its known differences (finding 0014) and its decided answers
//! (finding 6127), shared by the crates' case runners through `#[path]`. An entry of a
//! `known-differences.json` (or a list in a runner's code) turns a differing comparison into
//! "known", which the runner does not fail on: a limit of the replay (a decline, a recording
//! artefact, an open gap), never an intended change. An entry that hides no difference any more (the
//! comparison is identical now, or no longer judged) or that names no comparison the runner makes (a
//! key mistyped, a case renamed or re-recorded) would hide whatever differs there next, so each fails
//! the runner, as `runs.rs` fails the run replays.
//!
//! An intended change is a decided answer instead (`decided.json` beside the list, `decided.rs`):
//! native's answer is compared with the pinned one, and the runner fails on a change of it, naming
//! the record that decided it. Every runner tells it each comparison it made, by the key its list
//! names it by (`saw`, or `saw_answer` with native's answer as compared, where it differs), and asks
//! it last.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

#[path = "decided.rs"]
pub mod decided;

/// The entries of one list, its decided answers, and what became of each comparison the runner
/// made.
pub struct KnownUse {
    list: String,
    listed: Vec<String>,
    /// Each comparison by its key: `Ok(true)` differs, `Ok(false)` identical, `Err(why)` not judged.
    seen: BTreeMap<String, Result<bool, String>>,
    decided: decided::Decided,
}

impl KnownUse {
    /// `listed`, the keys of the list `list` names (its file and section, for the message); the
    /// decided answers are `dir`'s `decided.json` under the same `section`.
    pub fn new(
        list: &str,
        listed: impl IntoIterator<Item = String>,
        dir: &Path,
        section: &[&str],
    ) -> KnownUse {
        KnownUse {
            list: list.to_string(),
            listed: listed.into_iter().collect(),
            seen: BTreeMap::new(),
            decided: decided::Decided::load(dir, section),
        }
    }

    /// Whether `key` has a decided answer: a difference from stock the runner does not fail on,
    /// as long as native's answer is the pinned one.
    pub fn is_decided(&self, key: &str) -> bool {
        self.decided.contains(key)
    }

    /// A comparison the runner made of `key`: `Ok(true)` when it differs, `Ok(false)` when it is
    /// identical, `Err(why)` when the runner did not judge it; and native's answer as the runner
    /// compares it, asked only when a decided answer (or `DECIDE_FROM_NATIVE`) needs it. A key
    /// compared more than once is used when any of its comparisons differs.
    pub fn saw(&mut self, key: &str, verdict: Result<bool, &str>, answer: &dyn Fn() -> Value) {
        let listed = self.listed.iter().any(|k| k == key);
        self.decided.judge(key, verdict, listed, answer);
        let verdict = verdict.map_err(str::to_string);
        let merged = match (self.seen.remove(key), verdict) {
            (Some(Ok(true)), _) | (_, Ok(true)) => Ok(true),
            (Some(Ok(false)), _) => Ok(false),
            (None | Some(Err(_)), later) => later,
        };
        self.seen.insert(key.to_string(), merged);
    }

    /// Fails on each entry that hid no difference this run: one whose comparison is identical now or
    /// not judged, and, when the runner made every comparison its list can name (`complete`: no
    /// filter, nothing left out), one that names no comparison at all; and on each decided answer
    /// native no longer gives (`decided.rs`). Prints the counts and the decided ones per record.
    pub fn check(&self, complete: bool) {
        let mut problems = Vec::new();
        for key in &self.listed {
            if self.decided.contains(key) {
                problems.push(format!(
                    "  {key}: listed, and decided too: an intended change is pinned in decided.json, never known; remove the entry"
                ));
            }
            match self.seen.get(key) {
                Some(Ok(true)) => {}
                Some(Ok(false)) => problems.push(format!(
                    "  {key}: listed, but identical now: remove the entry"
                )),
                Some(Err(why)) => problems.push(format!(
                    "  {key}: listed, but not judged now ({why}): it hides no difference; remove the entry"
                )),
                None if complete => problems.push(format!(
                    "  {key}: listed, but names no comparison this runner makes: a key mistyped, or a case renamed or recorded again"
                )),
                None => {}
            }
        }
        let decided = self.decided.finish(complete);
        let count = |pick: &dyn Fn(&String, &Result<bool, String>) -> bool| {
            self.seen.iter().filter(|(k, v)| pick(k, v)).count()
        };
        let identical = count(&|_, v| *v == Ok(false));
        let known = count(&|k, v| *v == Ok(true) && self.listed.contains(k));
        let unjudged = count(&|_, v| v.is_err());
        eprintln!(
            "{}: identical {identical}, {}, known {known}, not judged {unjudged}",
            self.list,
            self.decided.summary()
        );
        assert!(
            problems.is_empty() && decided.is_empty(),
            "{} of {} entries of {} hide no difference (finding 0014), {} decided answers fail (finding 6127):\n{}",
            problems.len(),
            self.listed.len(),
            self.list,
            decided.len(),
            problems
                .iter()
                .chain(&decided)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
