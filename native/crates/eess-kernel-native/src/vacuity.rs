//! `vacuity-findings.ts`: what the kernel's own terminal says of a rule that examined nothing
//! (ADR-010). Configuration findings: none can be suppressed.
use crate::violation::Violation;

/// `RuleFacts`, as far as these findings read it.
pub struct RuleFacts<'a> {
    /// `describeRule().rule`
    pub rule: Option<&'a str>,
    /// `describeRule().id`
    pub id: Option<&'a str>,
    /// The builder's class name: the name of last resort.
    pub class_name: &'a str,
    /// `.because(reason)`
    pub reason: Option<&'a str>,
    /// The words its findings are said in (plan 0686, task 43).
    pub words: &'a crate::words::Words,
}

impl RuleFacts<'_> {
    /// `.<step>()` as the rule's host writes it.
    fn step(&self, name: &str) -> String {
        format!(".{}()", self.words.step(name))
    }
}

/// A finding about the rule itself, which nothing suppresses (`configFinding`), in the words a dialect
/// gives it; `suggestion` absent is the message.
pub fn configuration_finding(
    facts: &RuleFacts,
    message: String,
    suggestion: Option<String>,
) -> Violation {
    let name = facts.id.or(facts.rule).unwrap_or(facts.class_name);
    Violation {
        rule: facts.rule.unwrap_or(name).to_string(),
        rule_id: facts.id.map(str::to_string),
        element: name.to_string(),
        suggestion: Some(suggestion.unwrap_or_else(|| message.clone())),
        message,
        because: facts.reason.map(str::to_string),
        bypass_filters: true,
        // `configFinding`'s keys (`vacuity-findings.ts`, finding 4357).
        keys: Some(vec![
            "rule",
            "ruleId",
            "element",
            "file",
            "line",
            "message",
            "suggestion",
            "because",
            "bypassFilters",
        ]),
        ..Violation::default()
    }
}

/// `zeroExaminedViolation`
pub fn zero_examined_violation(facts: &RuleFacts) -> Violation {
    configuration_finding(
        facts,
        format!(
            "this rule examined zero units. Find the cause before acting, since each has its own fix: a dead selector or an empty project (widen the selection, or load the source); subjects written in a form this rule does not read, such as links in a syntax it does not parse (write them in a form the rule reads); a rule that never reaches its own examining seam (fix the rule); or a source that is legitimately empty right now, and only then declare it with {}. Do not suppress this finding.",
            facts.step("expectEmpty")
        ),
        None,
    )
}

/// [`zero_examined_violation`] of a rule whose dialect knows which of its filters kept nothing: that, and what to do.
pub fn nothing_selected_violation(facts: &RuleFacts, why: &str, mend: &str) -> Violation {
    configuration_finding(
        facts,
        format!("{why}, so this rule checked nothing"),
        Some(format!(
            "If that is how it should be, add {}. If not, {mend}. {}",
            facts.step("expectEmpty"),
            facts.words.unsuppressable()
        )),
    )
}

/// `deadGlobViolation`
pub fn dead_glob_violation(facts: &RuleFacts, dead_glob: &str) -> Violation {
    configuration_finding(
        facts,
        format!("this rule examined zero units — {dead_glob}"),
        None,
    )
}

/// A glob that leaves files out, named where the rule writes it (`site`), and that matches no file,
/// with why (`diagnosis`): the dead glob of a rule that may well have examined something, so it says
/// what the glob does not do, where [`dead_glob_violation`] says the rule examined nothing. eess-py
/// is its one user so far (plan 0686, task 35; spike 0695 point 7).
pub fn dead_exclusion_violation(facts: &RuleFacts, site: &str, diagnosis: &str) -> Violation {
    configuration_finding(
        facts,
        format!("this rule's {site} matches no file, so it leaves nothing out — {diagnosis}"),
        Some(format!(
            "Correct the glob, or remove it. {}",
            facts.words.unsuppressable()
        )),
    )
}

/// `unmetExpectNonEmptyViolation`
pub fn unmet_expect_non_empty_violation(facts: &RuleFacts) -> Violation {
    let declared = facts.step("expectNonEmpty");
    configuration_finding(
        facts,
        format!(
            "this rule declared {declared} but examined zero units — the corpus this rule asserted should never be empty is empty right now. If that's still true, fix the selection (a glob typo, a missing folder); if the corpus legitimately can be empty, remove {declared}."
        ),
        None,
    )
}

/// `zeroLoadedSourceViolation`, and after it why the dialect's source loaded nothing, where it says
/// (`diagnosis`, a sentence).
pub fn zero_loaded_source_violation(facts: &RuleFacts, diagnosis: Option<&str>) -> Violation {
    let diagnosis = diagnosis.map_or_else(String::new, |why| format!(" {why}"));
    configuration_finding(
        facts,
        format!(
            "this rule's source loaded zero units before any selection ran — an empty project, {}, or a glob resolving to nothing. This outranks any {} declaration and any condition satisfied by emptiness: fix the project/source configuration, not the rule.{diagnosis}",
            facts.words.configuration(),
            facts.step("expectEmpty")
        ),
        None,
    )
}

/// `expiredExpectEmptyViolation`
pub fn expired_expect_empty_violation(facts: &RuleFacts, examined: i64) -> Violation {
    let declared = facts.step("expectEmpty");
    configuration_finding(
        facts,
        format!(
            "this rule declared {declared} but examined {examined} unit(s) — the declaration has expired. If the corpus legitimately grew past empty, remove {declared} from this rule; the underlying violations (if any) above still stand."
        ),
        None,
    )
}

/// A rule whose `.excluding()` suppressed every finding it produced (eess bug 0233): its pass shows
/// nothing it found, which a catch-all exclusion makes permanent, so it fails by name unless the
/// rule declares it with `.expectAllExcluded()`, as an empty selection is declared with
/// `.expectEmpty()`.
pub fn all_excluded_violation(facts: &RuleFacts, produced: usize) -> Violation {
    configuration_finding(
        facts,
        format!(
            "this rule found {produced} violation(s) and its {} suppressed every one of them, so its pass reports nothing it found; an exclusion that matches everything would keep it passing whatever the code does. If each excluded finding is an exception you accept, declare it with {}; otherwise narrow the exclusions to the findings you mean to accept. Do not suppress this finding.",
            facts.step("excluding"),
            facts.step("expectAllExcluded")
        ),
        None,
    )
}

/// `cardinalitySelectorFaultViolation`
pub fn cardinality_selector_fault_violation(
    facts: &RuleFacts,
    origin: &str,
    cause: &str,
    remedy: &str,
) -> Violation {
    configuration_finding(
        facts,
        format!(
            "This absence rule examined nothing because its selector {origin} is broken: {cause}. It has not been enforcing anything. Correct the selector; do not delete the rule."
        ),
        Some(remedy.to_string()),
    )
}
