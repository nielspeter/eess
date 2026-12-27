//! `dedupe-config-findings.ts`: one misconfiguration, reported by several rules, is listed once.
use std::collections::HashMap;

use crate::emitter::EMITTER_IDS;
use crate::violation::Violation;

/// What a reader knows a configuration finding by: the rule file or the module, the rule, its subject, the line, what it says and
/// what to do. Two that differ in any of them are two (bug 0782): three packages that one module imports and nothing holds are
/// three to install, and a rule that keeps each cause of its own apart is not told that they are one.
#[derive(PartialEq, Eq, Hash)]
struct Told<'v> {
    file: &'v str,
    rule: &'v str,
    element: &'v str,
    line: u32,
    message: &'v str,
    suggestion: Option<&'v str>,
}

/// `v` as one that may be told again; `None` of one that is no configuration finding, or that names no rule or no subject to be
/// one by.
fn told(v: &Violation) -> Option<Told<'_>> {
    if !v.bypass_filters {
        return None;
    }
    let rule = v.rule_id.as_deref().unwrap_or(&v.rule);
    if rule.is_empty()
        || rule == "unnamed"
        || v.element.is_empty()
        || v.element == "unnamed"
        || EMITTER_IDS.contains(&rule)
    {
        return None;
    }
    Some(Told {
        file: &v.file,
        rule,
        element: &v.element,
        line: v.line,
        message: &v.message,
        suggestion: v.suggestion.as_deref(),
    })
}

/// `dedupeConfigFindings`
pub fn dedupe_config_findings(violations: Vec<Violation>) -> Vec<Violation> {
    let listed = listed(violations);
    listed.into_iter().map(|(_, v)| v).collect()
}

/// Each finding that is listed, beside its place among those given. A caller that answers with places takes them from here: one
/// that looked for a listed finding again, by less than what makes two of them one, named another (the review of #446, its B1).
pub fn listed(violations: Vec<Violation>) -> Vec<(usize, Violation)> {
    let mut first: HashMap<Told<'_>, usize> = HashMap::new();
    // How many times each is told: at the first of them, and none at those that tell it again.
    let mut times = vec![0_usize; violations.len()];
    for (at, v) in violations.iter().enumerate() {
        let at = told(v).map_or(at, |told| *first.entry(told).or_insert(at));
        times[at] += 1;
    }
    drop(first);
    let listed = violations
        .into_iter()
        .enumerate()
        .zip(times)
        .filter(|(_, times)| *times > 0);
    listed
        .map(|((at, mut v), times)| {
            if times > 1 {
                let note = format!(
                    " Reported {times} times in this run under this rule id and subject; listed once."
                );
                v.message.push_str(&note);
                if let Some(suggestion) = &mut v.suggestion {
                    suggestion.push_str(&note);
                }
            }
            (at, v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told_of(change: impl FnOnce(&mut Violation)) -> Violation {
        let mut v = Violation {
            rule: "modules should not import 'sqlite3'".into(),
            rule_id: Some("db/one-driver".into()),
            element: "app.jobs".into(),
            file: "app/jobs.py".into(),
            line: 3,
            message: "nothing here holds `yaml`".into(),
            suggestion: Some("Install it.".into()),
            bypass_filters: true,
            ..Violation::default()
        };
        change(&mut v);
        v
    }

    /// Two that a reader can tell apart are both listed, neither said to be told twice (bug 0782): by their line, by what they
    /// say, by what to do.
    #[test]
    fn findings_that_differ_in_line_words_or_remedy_are_each_listed() {
        let others = [
            told_of(|v| v.line = 4),
            told_of(|v| v.message = "nothing here holds `toml`".into()),
            told_of(|v| v.suggestion = Some("Correct the name.".into())),
            told_of(|v| v.suggestion = None),
        ];
        for other in others {
            let both = vec![told_of(|_| ()), other];
            assert_eq!(dedupe_config_findings(both.clone()), both);
        }
    }

    /// What several rules tell in the same words of one place is listed once, where it was told first, and says how often.
    #[test]
    fn a_finding_told_again_is_listed_once_and_counted() {
        for times in [2, 3] {
            let between = told_of(|v| v.line = 9);
            let mut run = vec![told_of(|_| ()), between.clone()];
            run.resize(times + 1, told_of(|_| ()));
            let note = format!(
                "Reported {times} times in this run under this rule id and subject; listed once."
            );
            let listed = told_of(|v| {
                v.message = format!("nothing here holds `yaml` {note}");
                v.suggestion = Some(format!("Install it. {note}"));
            });
            assert_eq!(dedupe_config_findings(run), [listed, between]);
        }
    }

    /// Each that is listed is the one at the place that is said, whatever is told again before it.
    #[test]
    fn each_finding_listed_is_said_by_its_own_place() {
        let (a, b) = (told_of(|_| ()), told_of(|v| v.line = 4));
        for (given, places) in [
            (vec![&a, &a, &b], vec![(0, 3), (2, 4)]),
            (vec![&a, &a, &b, &b], vec![(0, 3), (2, 4)]),
            (vec![&b, &a, &b, &a], vec![(0, 4), (1, 3)]),
        ] {
            let said = listed(given.into_iter().cloned().collect());
            let said: Vec<(usize, u32)> = said.iter().map(|(at, v)| (*at, v.line)).collect();
            assert_eq!(said, places);
        }
    }
}
