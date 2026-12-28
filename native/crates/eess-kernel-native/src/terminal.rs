//! `terminal-builder.ts`: what a rule builder's terminal does with what the rule collected. The
//! vacuity findings for a selection that examined nothing, the filters, and `.check()`.
use crate::baseline::Baseline;
use crate::collect_result::{CollectResult, Evidence, WhyNothing};
use crate::diff_aware::DiffFilter;
use crate::filters::{DiskWaivers, Exclusion, Flavor, RuleContext, WaiverSource, apply_filters};
use crate::format::{FormatOptions, format_shown};
use crate::format_github::format_shown_github;
use crate::format_json::{Beside, format_shown_json};
use crate::report::{OutputFormat, RuleError, report_violations_with};
use crate::rows::Shown;
use crate::session::Session;
use crate::vacuity::{
    RuleFacts, cardinality_selector_fault_violation, dead_glob_violation,
    expired_expect_empty_violation, nothing_selected_violation, unmet_expect_non_empty_violation,
    zero_examined_violation, zero_loaded_source_violation,
};
use crate::violation::{MemberWriter, Severity, Violation, severity_for};
use crate::words::Language;

/// What a rule is, as far as its terminal cares.
#[derive(Clone, Debug, Default)]
pub struct TerminalRule {
    /// `describeRule().rule`: a rule builder's sentence, or a correspondence's id (`unnamed` without one).
    pub description: String,
    pub id: Option<String>,
    pub reason: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    /// `.expectEmpty()` is `Some(true)`, `.expectNonEmpty()` is `Some(false)`.
    pub expect_empty: Option<bool>,
    pub asserts_cardinality: bool,
    /// `.expectAllExcluded()`: its exclusions may suppress every finding (eess bug 0233).
    pub expect_all_excluded: bool,
    /// The words its findings are said in: its host's spelling, its files' comments (plan 0686, task 43).
    pub words: crate::words::Words,
}

impl TerminalRule {
    /// `described.id ?? described.rule`: an empty description is still a string, so `??` keeps it.
    pub fn facts(&self) -> RuleFacts<'_> {
        RuleFacts {
            rule: Some(&self.description),
            id: self.id.as_deref(),
            class_name: "",
            reason: self.reason.as_deref(),
            words: &self.words,
        }
    }
}

/// `TerminalBuilder.evidencedViolations()`, for a rule whose selector cannot be at fault. A receipt's
/// `dead_glob`, the diagnosis of a selector that matches nothing, is what a rule that examined
/// nothing says instead of the generic finding, as a host's `deadGlob()` is
/// ([`crate::host_rule`]); its `why_nothing`, why the source loaded nothing or which filter kept nothing, is said in the
/// kernel's finding of that. A receipt with no evidence is read as one that examined nothing.
pub fn evidenced(rule: &TerminalRule, collected: CollectResult) -> CollectResult {
    let evidence = collected.evidence.unwrap_or_default();
    let examined = evidence.examined;
    let undecided = evidence.undecided != 0;
    let mut violations = collected.violations;
    // What contradicts the declaration is said below, once where the host is Python: stock's emitter says it again, in the
    // same words under an id of its own, of evidence that still claims it.
    let expired = rule.expect_empty == Some(true)
        && examined > 0
        && rule.words.language() == Language::Python;
    // An absence rule that examined nothing over a broken selector checked no absence: asked after an empty source and
    // before every declaration, as `host_rule`'s and eess-md's are (bug 0460).
    let broken = match evidence.why_nothing.as_deref() {
        Some(WhyNothing::Broken {
            origin,
            cause,
            remedy,
        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality => {
            Some((origin, cause, remedy))
        }
        _ => None,
    };
    let out = Evidence {
        examined,
        source_empty: evidence.source_empty,
        declared_empty: broken.is_none()
            && !undecided
            && !expired
            && (rule.expect_empty == Some(true) || (examined == 0 && rule.asserts_cardinality)),
        undecided: evidence.undecided,
        dead_glob: evidence.dead_glob,
        ..Evidence::default()
    };
    let facts = rule.facts();
    if examined == 0 {
        if out.source_empty {
            let why = evidence.why_nothing.as_deref();
            let why = why.and_then(|why| match why {
                WhyNothing::Loaded(why) => Some(why.as_str()),
                WhyNothing::Selected { .. } | WhyNothing::Broken { .. } => None,
            });
            violations.push(zero_loaded_source_violation(&facts, why));
        } else if let Some((origin, cause, remedy)) = broken {
            violations.push(cardinality_selector_fault_violation(
                &facts, origin, cause, remedy,
            ));
        } else if rule.expect_empty == Some(true) {
        } else if rule.expect_empty == Some(false) {
            violations.push(unmet_expect_non_empty_violation(&facts));
        } else if rule.asserts_cardinality {
        } else if let Some(dead) = &out.dead_glob {
            violations.push(dead_glob_violation(&facts, dead));
        } else if !undecided {
            violations.push(match evidence.why_nothing.as_deref() {
                Some(WhyNothing::Selected { why, mend }) => {
                    nothing_selected_violation(&facts, why, mend)
                }
                _ => zero_examined_violation(&facts),
            });
        }
    } else if rule.expect_empty == Some(true) {
        violations.push(expired_expect_empty_violation(&facts, examined));
    }
    CollectResult::new(violations, out)
}

/// `assertionLessViolation`'s keys, in its order: the object every dialect's builder hands a
/// caller (`violations()`, a thrown error's `violations`) has exactly these (findings 4496, 5474).
const ASSERTION_LESS: [&str; 7] = [
    "rule",
    "element",
    "file",
    "line",
    "message",
    "suggestion",
    "bypassFilters",
];

/// `assertionLessViolation`
pub fn assertion_less_violation(rule_id: &str, advice: &str) -> Violation {
    assertion_less_violation_in(rule_id, advice, &crate::words::TYPESCRIPT)
}

/// [`assertion_less_violation`] said in the rule's `words` (plan 0686, task 43).
pub fn assertion_less_violation_in(
    rule_id: &str,
    advice: &str,
    words: &crate::words::Words,
) -> Violation {
    Violation {
        keys: Some(ASSERTION_LESS.to_vec()),
        rule: rule_id.to_string(),
        element: rule_id.to_string(),
        message: format!(
            "Rule '{rule_id}' selects subjects but asserts nothing about them, so it cannot fail and certifies nothing."
        ),
        suggestion: Some(format!(
            "{advice} (`.{}()` also satisfies this gate, but asserts only that the corpus is non-empty — it is not a substitute for the condition you meant.) {}",
            words.step("expectNonEmpty"),
            words.unsuppressable()
        )),
        bypass_filters: true,
        ..Violation::default()
    }
}

/// `assertionAdviceFor({ reachedShould, misplaced, conditionCount })`
pub fn assertion_advice(reached_should: bool, misplaced: &[String], conditions: usize) -> String {
    if !reached_should {
        return "This rule never reached .should(), so it asserts nothing and can never fail. Add .should() and a condition, or delete the rule.".to_string();
    }
    if !misplaced.is_empty() {
        let names = misplaced
            .iter()
            .map(|d| format!("\"{d}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let one = misplaced.len() == 1;
        let verb = if one {
            "is a predicate, which filters"
        } else {
            "are predicates, which filter"
        };
        let it = if one { "it" } else { "them" };
        if conditions > 0 {
            let comes = if one { "it comes" } else { "they come" };
            return format!(
                "This rule's {names} {verb} subjects rather than asserting anything about them, and {comes} after .should() — so {it} narrowed the selection this rule's conditions are evaluated over, and if that narrowed it to nothing the conditions hold vacuously. Move {it} before .should(), where the filtering is explicit."
            );
        }
        return format!(
            "This rule asserts nothing: {names} {verb} subjects rather than asserting anything about them. Move {it} before .should(), then add a condition."
        );
    }
    "This rule reached .should() but no condition follows, so it asserts nothing and can never fail. Add a condition after .should() — or, if this rule is generated from configuration, skip generating it when there is nothing to assert.".to_string()
}

/// The context the filters run in (`ApplyFiltersContext`): the rule's metadata and its
/// `.excluding(…)` in the order written, each `true` when wrapped in `silent()`, which then gives no
/// advice when it matches nothing.
pub fn filter_context(rule: &TerminalRule, exclusions: Vec<(Exclusion, bool)>) -> RuleContext {
    let silent = exclusions
        .iter()
        .enumerate()
        .filter(|(_, (_, silent))| *silent)
        .map(|(i, _)| i)
        .collect();
    RuleContext {
        reason: rule.reason.clone(),
        describe: Some(rule.description.clone()),
        id: rule.id.clone(),
        suggestion: rule.suggestion.clone(),
        docs: rule.docs.clone(),
        exclusions: exclusions.into_iter().map(|(e, _)| e).collect(),
        silent,
        expect_all_excluded: rule.expect_all_excluded,
        words: rule.words.clone(),
        ..RuleContext::default()
    }
}

/// The filter context of a rule with no `.excluding()`.
fn context(rule: &TerminalRule) -> RuleContext {
    filter_context(rule, Vec::new())
}

/// The evidenced receipt through `applyFilters`, and whether what came back is the receipt itself.
fn filtered(
    session: &mut Session,
    rule: &TerminalRule,
    collected: CollectResult,
) -> (CollectResult, bool) {
    let e = evidenced(rule, collected);
    let filtered = apply_filters(
        session,
        e.violations,
        &context(rule),
        &mut DiskWaivers::default(),
        Flavor::KERNEL,
    );
    // `.violations()` hands the waivers that waived nothing back on the receipt and writes nothing
    // of them: its caller owns what is said (ADR-028 clause 4, ADR-008).
    let kept = CollectResult {
        violations: filtered.kept,
        evidence: e.evidence,
        stale_waivers: filtered.stale,
    };
    (kept, filtered.receipt_kept)
}

/// `TerminalBuilder.violations()`: the evidenced receipt, filtered (waiver comments read from disk).
pub fn violations(
    session: &mut Session,
    rule: &TerminalRule,
    collected: CollectResult,
) -> CollectResult {
    filtered(session, rule, collected).0
}

/// `TerminalBuilder.check({ format })`: `executeCheck` over the evidenced receipt. It throws what
/// `applyFilters` returned: the receipt itself, its evidence on it, unless an exclusion comment
/// filtered it (finding 2501).
pub fn check(
    session: &mut Session,
    rule: &TerminalRule,
    collected: CollectResult,
    format: OutputFormat,
) -> Result<(), RuleError> {
    let receipt = evidenced(rule, collected);
    execute_check(
        session,
        receipt,
        &context(rule),
        &mut DiskWaivers::default(),
        &CheckOptions::format(format),
    )
}

/// A filter the caller wrote (finding 5252): a `BaselineFilter`'s `filterNew` or a
/// `DiffFilterLike`'s `filterToChanged`, called back with the findings left and whether that list is
/// still the receipt itself. It answers the findings it keeps, and whether it handed back the very
/// list it was given (as `(v) => v` does), which decides whether what is left is still the receipt.
pub type CallerFilter<'a> = dyn Fn(&[Violation], bool) -> (Vec<Violation>, bool) + 'a;

/// The check option `baseline`: eess's `Baseline`, or a `filterNew` the caller wrote.
pub enum KnownFilter<'a> {
    Baseline(&'a Baseline),
    Caller(&'a CallerFilter<'a>),
}

/// The check option `diff`: eess's `DiffFilter`, or a `filterToChanged` the caller wrote.
pub enum ChangedFilter<'a> {
    Diff(&'a DiffFilter),
    Caller(&'a CallerFilter<'a>),
}

/// `CheckOptions` (`check-options.ts`): what `.check(options)` and `.warn(options)` take.
pub struct CheckOptions<'a> {
    pub baseline: Option<KnownFilter<'a>>,
    pub diff: Option<ChangedFilter<'a>>,
    pub format: OutputFormat,
    /// The host that writes a finding's member it holds where the report reads it (finding 5758).
    pub writer: Option<&'a dyn MemberWriter>,
}

impl CheckOptions<'_> {
    /// `{ format }` alone.
    pub fn format(format: OutputFormat) -> Self {
        Self {
            baseline: None,
            diff: None,
            format,
            writer: None,
        }
    }
}

/// What `executeCheck` and `executeWarn` keep of a receipt: `applyFilters`, then the baseline, then
/// the diff, whose notice is said once per run (the kernel's names only the count). Answers the
/// receipt's evidence, what is left, and whether what is left is still the receipt itself:
/// `applyFilters` hands it back unless it filtered, `filterNew` always makes a new array,
/// `filterToChanged` too unless git could not say what changed.
fn narrowed(
    session: &mut Session,
    receipt: CollectResult,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &CheckOptions,
) -> (Option<Evidence>, Vec<Violation>, bool) {
    let filtered = crate::filters::apply_filters_with(
        session,
        receipt.violations,
        ctx,
        source,
        Flavor::KERNEL,
        options.writer,
    );
    // What the filters threw ends the terminal: no filter of the caller's is called after it.
    if session.has_raised() {
        return (receipt.evidence, Vec::new(), false);
    }
    // Before the baseline and the diff, neither of which is handed one: nothing the author writes
    // removes a waiver that waived nothing (ADR-028 clause 3), and it is said whether or not a
    // filter then makes a new list of the findings and the evidence is dropped with it.
    say_stale(session, filtered.stale, options);
    let (mut kept, mut same) = (filtered.kept, filtered.receipt_kept);
    match &options.baseline {
        None => {}
        Some(KnownFilter::Baseline(baseline)) => {
            // A member the host holds is written where `hashViolation` reads it (finding 5873);
            // what writing it threw ends the terminal there, after what was written before.
            if crate::violation::holds_written(&kept) {
                hand_over_writes(session, options);
            }
            match baseline.filter_new_with(kept, options.writer) {
                Ok(new) => kept = new,
                Err(thrown) => {
                    session.raise(thrown);
                    return (receipt.evidence, Vec::new(), false);
                }
            }
            same = false;
        }
        Some(KnownFilter::Caller(filter)) => {
            hand_over_writes(session, options);
            let handed_back;
            (kept, handed_back) = filter(&kept, same);
            same &= handed_back;
        }
    }
    if let Some(changed) = &options.diff {
        let before = kept.len();
        match changed {
            ChangedFilter::Diff(diff) => {
                same &= diff.size() < 0;
                kept = diff.filter_to_changed(kept);
            }
            ChangedFilter::Caller(filter) => {
                hand_over_writes(session, options);
                let handed_back;
                (kept, handed_back) = filter(&kept, same);
                same &= handed_back;
            }
        }
        // A filter the caller wrote may hand back more than it was given: then it suppressed none.
        if let Some(notice) = session.active_notice(before.saturating_sub(kept.len()), None, None) {
            session.write_stderr(&format!("{notice}\n"));
        }
    }
    (receipt.evidence, kept, same)
}

/// What an emitting terminal (`.check()`, `.warn()`) does with the waivers that waived nothing
/// (ADR-028 clause 4): each is recorded for the terminal's answer, and written as a warning in the
/// caller's format, with no throw; under a command's run nothing is written, for the run reports
/// what its terminals recorded, once.
fn say_stale(session: &mut Session, stale: Vec<Violation>, options: &CheckOptions) {
    if stale.is_empty() {
        return;
    }
    if !session.under_run {
        write_warnings_with(session, &stale, None, options.format, None, options.writer);
    }
    session.record_stale_waivers(stale);
}

/// Hands the host the writes made so far, before a filter the caller wrote is called back: stock
/// makes them first (an unused exclusion's notice, finding 5850).
fn hand_over_writes(session: &Session, options: &CheckOptions) {
    if let Some(w) = options.writer {
        w.before(&session.writes_in_order());
    }
}

/// `executeCheck(violations, ctx, options)` (`execute-rule.ts`): the filters, the baseline and the
/// diff, then `reportViolations` and the throw. What is thrown is the receipt itself, its evidence on
/// it, while no filter made a new array of it.
pub fn execute_check(
    session: &mut Session,
    receipt: CollectResult,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &CheckOptions,
) -> Result<(), RuleError> {
    let (evidence, kept, same) = narrowed(session, receipt, ctx, source, options);
    if kept.is_empty() {
        return Ok(());
    }
    let filtered = kept.len();
    // `collectResult(filtered, { examined, sourceEmpty, declaredEmpty, deadGlob, undecided })`:
    // every part of the evidence but `notRun`.
    let reported = CollectResult {
        violations: kept,
        evidence: evidence.clone().map(|e| Evidence {
            not_run: false,
            ..e
        }),
        stale_waivers: Vec::new(),
    };
    // `reportViolations`: the receipt goes through the evidence gate again before it prints, and
    // throws by itself for an emitter's own finding. The gate keeps what it is given, in order, and
    // only appends, so what is thrown is the first `filtered` of what it reported (not a copy made
    // before: finding 6184, a copy of every finding of a large rule).
    let mut thrown = report_violations_with(
        session,
        reported,
        options.format,
        ctx.reason.as_deref(),
        options.writer,
    )?
    .violations;
    thrown.truncate(filtered);
    Err(RuleError {
        violations: thrown,
        reason: ctx.reason.clone(),
        evidence: evidence.filter(|_| same),
    })
}

/// What `executeWarn` writes for the findings the filters kept, when there are any: terminal and
/// json on stderr, GitHub annotations of severity `warning` on stdout (one write each). The json
/// document says the run's comment suppressions so far, and `examined` when what it is given is
/// still the receipt (`formatViolationsJson` reads both off what it is handed and the run).
pub fn write_warnings(
    session: &mut Session,
    filtered: &[Violation],
    reason: Option<&str>,
    format: OutputFormat,
    examined: Option<i64>,
) {
    write_warnings_with(session, filtered, reason, format, examined, None);
}

/// [`write_warnings`], each member the host holds written by `writer` where the report reads it
/// (finding 5758); what writing one threw is kept, and nothing is written (finding 5759).
fn write_warnings_with(
    session: &mut Session,
    filtered: &[Violation],
    reason: Option<&str>,
    format: OutputFormat,
    examined: Option<i64>,
    writer: Option<&dyn MemberWriter>,
) {
    let shown: Vec<Shown<'_>> = filtered.iter().map(Shown::Found).collect();
    write_warnings_shown(session, &shown, reason, format, examined, writer);
}

/// [`write_warnings`] of findings each read where it lies (finding 6184).
pub fn write_warnings_shown(
    session: &mut Session,
    filtered: &[Shown<'_>],
    reason: Option<&str>,
    format: OutputFormat,
    examined: Option<i64>,
    writer: Option<&dyn MemberWriter>,
) {
    if filtered.is_empty() {
        return;
    }
    session.before_report_of(filtered, writer);
    match format {
        OutputFormat::Json => {
            let made = format_shown_json(
                filtered,
                reason,
                examined,
                Beside {
                    suppressed: session.comment_suppressions(),
                    notes: session.notes(),
                    ..Beside::default()
                },
                writer,
            );
            session.write_made(made, |s, text| {
                let text = s.json_report(text);
                s.write_stderr_owned(text);
            });
        }
        OutputFormat::Github => {
            let made = format_shown_github(filtered, "warning", &session.cwd.clone(), writer);
            session.write_made(made, |s, text| s.write_stdout_owned(text + "\n"));
        }
        OutputFormat::Terminal => {
            let cwd = session.cwd.clone();
            let options = FormatOptions::in_folder(&cwd, session.color, writer);
            let made = format_shown(filtered.iter().copied(), filtered.len(), reason, &options);
            session.write_made(made, Session::write_stderr_owned);
        }
    }
}

/// `executeWarn(violations, ctx, { format })` (`execute-rule.ts`), without a baseline or a diff:
/// the findings `applyFilters` keeps are written as warnings (terminal and json on stderr, GitHub
/// annotations of severity `warning` on stdout), and the configuration findings among them, which
/// `.warn()` cannot soften (`severityFor`), are thrown.
pub fn execute_warn(
    session: &mut Session,
    violations: Vec<Violation>,
    ctx: &RuleContext,
    format: OutputFormat,
) -> Result<(), RuleError> {
    execute_warn_with(
        session,
        violations,
        ctx,
        &mut DiskWaivers::default(),
        &CheckOptions::format(format),
    )
}

/// `executeWarn(violations, ctx, options)`: [`execute_warn`] with the baseline and the diff of
/// `options`, and the waivers read from `source`.
pub fn execute_warn_with(
    session: &mut Session,
    violations: Vec<Violation>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &CheckOptions,
) -> Result<(), RuleError> {
    execute_warn_receipt(
        session,
        CollectResult::bare(violations),
        ctx,
        source,
        options,
    )
}

/// `executeWarn` handed the receipt itself (`TerminalBuilder.warn()`): what it writes as json says
/// how many units were examined while no filter made a new array of it.
pub fn execute_warn_receipt(
    session: &mut Session,
    receipt: CollectResult,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &CheckOptions,
) -> Result<(), RuleError> {
    let (evidence, filtered, same) = narrowed(session, receipt, ctx, source, options);
    // What the filters threw ends the terminal before it writes anything (finding 5850).
    if session.has_raised() {
        return Ok(());
    }
    let examined = evidence.filter(|_| same).map(|e| e.examined);
    write_warnings_with(
        session,
        &filtered,
        ctx.reason.as_deref(),
        options.format,
        examined,
        options.writer,
    );
    let escalated: Vec<Violation> = filtered
        .into_iter()
        .filter(|v| severity_for(v, Severity::Warn) == Severity::Error)
        .collect();
    if escalated.is_empty() {
        return Ok(());
    }
    Err(RuleError {
        violations: escalated,
        reason: ctx.reason.clone(),
        evidence: None,
    })
}

#[cfg(test)]
mod tests {
    //! `terminal-builder.ts` and `execute-rule.ts`, as eess's `terminal-builder.test.ts` and
    //! `execute-rule.test.ts` describe them. The kernel's recorded cases do not reach these: the
    //! builder's methods are not exported calls, and `executeCheck`'s one case passes a diff that is
    //! a function, so the behaviour is pinned here by hand.
    use std::collections::HashSet;

    use super::*;
    use crate::format::format_violations;
    use crate::format_json::format_violations_json;

    /// A session whose cwd does not exist: the waiver comments read from disk find nothing.
    fn session() -> Session {
        Session::new("/nonexistent-eess-kernel-terminal-tests")
    }

    fn rule() -> TerminalRule {
        TerminalRule {
            description: "classes should be sealed".to_string(),
            ..TerminalRule::default()
        }
    }

    /// `.expectAllExcluded()` reaches the filters of a rule built on [`filter_context`] (eess-gherkin's,
    /// eess-mermaid's): its exclusions may then suppress every finding with nothing said (the native
    /// release's decision on eess bug 0233, finding 6092).
    #[test]
    fn a_rule_that_expects_all_excluded_says_nothing_when_all_are() {
        let declared = TerminalRule {
            expect_all_excluded: true,
            ..rule()
        };
        assert!(filter_context(&declared, Vec::new()).expect_all_excluded);
        assert!(!filter_context(&rule(), Vec::new()).expect_all_excluded);
    }

    fn finding(file: &str) -> Violation {
        Violation {
            rule: "classes should be sealed".to_string(),
            element: "Foo".to_string(),
            file: file.to_string(),
            line: 1,
            message: format!("Foo in {file} is not sealed"),
            ..Violation::default()
        }
    }

    fn receipt(examined: i64, undecided: i64, source_empty: bool) -> CollectResult {
        CollectResult::new(
            Vec::new(),
            Evidence {
                examined,
                undecided,
                source_empty,
                ..Evidence::default()
            },
        )
    }

    fn messages(result: &CollectResult) -> Vec<&str> {
        result
            .violations
            .iter()
            .map(|v| v.message.as_str())
            .collect()
    }

    #[test]
    fn a_rule_that_examined_nothing_and_asserts_no_cardinality_is_a_finding() {
        let reasoned = TerminalRule {
            reason: Some("seal what is final".to_string()),
            ..rule()
        };
        let out = evidenced(&reasoned, receipt(0, 0, false));
        assert_eq!(out.violations.len(), 1);
        assert!(out.violations[0].message.contains("examined zero units"));
        assert_eq!(out.violations[0].rule, "classes should be sealed");
        assert_eq!(out.violations[0].element, "classes should be sealed");
        assert_eq!(
            out.violations[0].because.as_deref(),
            Some("seal what is final")
        );
        let evidence = out.evidence.unwrap();
        assert_eq!((evidence.examined, evidence.undecided), (0, 0));
        assert!(!evidence.declared_empty);
    }

    /// The diagnosis of a dead selector is said instead of the generic finding, and is kept in the
    /// evidence; a declaration, a source with no units and a rule that examined something each come
    /// before it, as in `host_rule`'s.
    #[test]
    fn a_dead_glob_is_said_for_the_generic_finding_of_nothing_examined() {
        let dead = |examined, undecided, source_empty| {
            let mut receipt = receipt(examined, undecided, source_empty);
            receipt.evidence.as_mut().unwrap().dead_glob = Some("`x/**` matches no file".into());
            receipt
        };
        for undecided in [0, 1] {
            let out = evidenced(&rule(), dead(0, undecided, false));
            assert_eq!(
                messages(&out),
                ["this rule examined zero units — `x/**` matches no file"]
            );
            assert_eq!(
                out.evidence.unwrap().dead_glob.as_deref(),
                Some("`x/**` matches no file")
            );
        }
        let out = evidenced(&rule(), dead(0, 0, true));
        assert!(messages(&out)[0].starts_with("this rule's source loaded zero units"));
        assert!(messages(&evidenced(&rule(), dead(2, 0, false))).is_empty());
        let declared = |expect_empty| TerminalRule {
            expect_empty: Some(expect_empty),
            ..rule()
        };
        assert!(messages(&evidenced(&declared(true), dead(0, 0, false))).is_empty());
        let unmet = evidenced(&declared(false), dead(0, 0, false));
        assert_eq!(messages(&unmet).len(), 1);
        assert!(messages(&unmet)[0].starts_with("this rule declared .expectNonEmpty()"));
        let asserting = TerminalRule {
            asserts_cardinality: true,
            ..rule()
        };
        assert!(messages(&evidenced(&asserting, dead(0, 0, false))).is_empty());
    }

    #[test]
    fn a_rule_left_undecided_on_nothing_examined_is_not_a_vacuity_finding() {
        let out = evidenced(&rule(), receipt(0, 2, false));
        assert_eq!(messages(&out), Vec::<&str>::new());
        let evidence = out.evidence.unwrap();
        assert_eq!(evidence.undecided, 2);
        assert!(!evidence.declared_empty);
    }

    #[test]
    fn a_rule_that_asserts_cardinality_declares_its_emptiness_unless_undecided() {
        let asserting = TerminalRule {
            asserts_cardinality: true,
            ..rule()
        };
        let out = evidenced(&asserting, receipt(0, 0, false));
        assert_eq!(messages(&out), Vec::<&str>::new());
        assert!(out.evidence.unwrap().declared_empty);
        let out = evidenced(&asserting, receipt(0, 1, false));
        assert!(!out.evidence.unwrap().declared_empty);
        let out = evidenced(&asserting, receipt(4, 0, false));
        assert!(out.violations.is_empty());
        let evidence = out.evidence.unwrap();
        assert_eq!(evidence.examined, 4);
        assert!(!evidence.declared_empty);
    }

    /// An absence rule whose selector is broken checked no absence (bug 0460): one finding, which
    /// outranks its emptiness and every declaration, and no emptiness claimed; a source with no
    /// units comes before it, and a rule that asserts something, or examined something, has none.
    #[test]
    fn a_broken_selector_outranks_what_an_absence_rule_asserts_and_declares() {
        let broken = |examined, source_empty| {
            let mut receipt = receipt(examined, 0, source_empty);
            receipt.evidence.as_mut().unwrap().why_nothing = Some(Box::new(WhyNothing::Broken {
                origin: "resideIn('lib')".into(),
                cause: "it names a folder".into(),
                remedy: "Write 'lib/**'.".into(),
            }));
            receipt
        };
        let asserting = |expect_empty| TerminalRule {
            asserts_cardinality: true,
            expect_empty,
            ..rule()
        };
        for declared in [None, Some(true), Some(false)] {
            let out = evidenced(&asserting(declared), broken(0, false));
            assert_eq!(
                messages(&out),
                [
                    "This absence rule examined nothing because its selector resideIn('lib') is broken: it names a folder. It has not been enforcing anything. Correct the selector; do not delete the rule."
                ],
                "{declared:?}"
            );
            assert_eq!(
                out.violations[0].suggestion.as_deref(),
                Some("Write 'lib/**'.")
            );
            assert!(out.violations[0].bypass_filters);
            let evidence = out.evidence.unwrap();
            assert!(!evidence.declared_empty, "{declared:?}");
            assert_eq!(evidence.why_nothing, None);
        }
        // Of a source that loaded nothing no selector is asked: the receipt is the one of a rule with none broken.
        let out = evidenced(&asserting(None), broken(0, true));
        assert!(messages(&out)[0].starts_with("this rule's source loaded zero units"));
        assert_eq!(messages(&out).len(), 1);
        assert_eq!(
            out.evidence,
            evidenced(&asserting(None), receipt(0, 0, true)).evidence
        );
        assert!(messages(&evidenced(&asserting(None), broken(2, false))).is_empty());
        // What it examined is found by its conditions, and the selector says nothing of it: as with none broken.
        let out = evidenced(&asserting(Some(true)), broken(2, false));
        assert_eq!(out.violations.len(), 1);
        assert!(out.evidence.unwrap().declared_empty);
        let out = evidenced(&rule(), broken(0, false));
        assert_eq!(messages(&out).len(), 1);
        assert!(messages(&out)[0].contains("examined zero units"));
    }

    #[test]
    fn a_rule_that_examined_something_declares_nothing_and_finds_nothing() {
        let out = evidenced(&rule(), receipt(3, 0, false));
        assert_eq!(messages(&out), Vec::<&str>::new());
        let evidence = out.evidence.unwrap();
        assert_eq!(evidence.examined, 3);
        assert!(!evidence.declared_empty);
    }

    #[test]
    fn expect_empty_holds_on_nothing_and_expires_on_something() {
        let empty = TerminalRule {
            expect_empty: Some(true),
            ..rule()
        };
        let out = evidenced(&empty, receipt(0, 0, false));
        assert_eq!(messages(&out), Vec::<&str>::new());
        assert!(out.evidence.unwrap().declared_empty);
        let out = evidenced(&empty, receipt(0, 1, false));
        assert!(!out.evidence.unwrap().declared_empty);
        let out = evidenced(&empty, receipt(2, 0, false));
        assert_eq!(out.violations.len(), 1);
        assert!(
            out.violations[0]
                .message
                .contains("declared .expectEmpty() but examined 2 unit(s)"),
            "{:?}",
            messages(&out)
        );
    }

    #[test]
    fn expect_non_empty_on_nothing_is_its_own_finding() {
        let non_empty = TerminalRule {
            expect_empty: Some(false),
            ..rule()
        };
        let out = evidenced(&non_empty, receipt(0, 0, false));
        assert_eq!(out.violations.len(), 1);
        assert!(
            out.violations[0]
                .message
                .contains("declared .expectNonEmpty() but examined zero units"),
            "{:?}",
            messages(&out)
        );
        assert!(!out.evidence.unwrap().declared_empty);
    }

    #[test]
    fn a_source_that_loaded_nothing_outranks_expect_empty() {
        let empty = TerminalRule {
            expect_empty: Some(true),
            ..rule()
        };
        let out = evidenced(&empty, receipt(0, 0, true));
        assert_eq!(out.violations.len(), 1);
        assert!(
            out.violations[0]
                .message
                .contains("source loaded zero units")
        );
        assert!(out.evidence.unwrap().source_empty);
    }

    #[test]
    fn the_assertion_less_finding_names_the_rule_and_cannot_be_suppressed() {
        let v = assertion_less_violation("no-cycles", "Add a condition.");
        assert_eq!(
            (v.rule.as_str(), v.element.as_str()),
            ("no-cycles", "no-cycles")
        );
        assert_eq!(
            v.message,
            "Rule 'no-cycles' selects subjects but asserts nothing about them, so it cannot fail and certifies nothing."
        );
        assert!(
            v.suggestion
                .as_deref()
                .is_some_and(|s| s.starts_with("Add a condition. ("))
        );
        assert!(v.bypass_filters);
    }

    #[test]
    fn violations_are_the_receipt_filtered_and_stamped_with_the_rule() {
        let described = TerminalRule {
            id: Some("sealed".to_string()),
            reason: Some("seal what is final".to_string()),
            suggestion: Some("add sealed".to_string()),
            docs: Some("https://example.test/sealed".to_string()),
            ..rule()
        };
        let collected = CollectResult::new(vec![finding("src/a.ts")], Evidence::examined(1));
        let out = violations(&mut session(), &described, collected);
        assert_eq!(out.violations.len(), 1);
        let v = &out.violations[0];
        assert_eq!(v.rule_id.as_deref(), Some("sealed"));
        assert_eq!(v.because.as_deref(), Some("seal what is final"));
        assert_eq!(v.suggestion.as_deref(), Some("add sealed"));
        assert_eq!(v.docs.as_deref(), Some("https://example.test/sealed"));
        assert_eq!(out.evidence.map(|e| e.examined), Some(1));
    }

    #[test]
    fn check_throws_the_receipt_with_its_evidence() {
        let collected = CollectResult::new(vec![finding("src/a.ts")], Evidence::examined(1));
        let mut session = session();
        let thrown = check(&mut session, &rule(), collected, OutputFormat::Terminal).unwrap_err();
        assert_eq!(thrown.violations.len(), 1);
        assert_eq!(thrown.evidence.map(|e| e.examined), Some(1));
        assert!(
            session.stderr.contains("Foo in src/a.ts is not sealed"),
            "{}",
            session.stderr
        );
    }

    fn diff(changed: &[&str]) -> DiffFilter {
        DiffFilter::new(
            Some(
                changed
                    .iter()
                    .map(|f| (*f).to_string())
                    .collect::<HashSet<_>>(),
            ),
            "main",
        )
    }

    fn check_with(
        session: &mut Session,
        found: &[&str],
        diff: &DiffFilter,
    ) -> Result<(), RuleError> {
        let receipt = CollectResult::new(
            found.iter().map(|f| finding(f)).collect(),
            Evidence::examined(5),
        );
        let options = CheckOptions {
            baseline: None,
            diff: Some(ChangedFilter::Diff(diff)),
            format: OutputFormat::Terminal,
            writer: None,
        };
        execute_check(
            session,
            receipt,
            &RuleContext::default(),
            &mut DiskWaivers::default(),
            &options,
        )
    }

    #[test]
    fn a_diff_with_a_changed_set_throws_a_new_list_without_the_receipts_evidence() {
        let mut session = session();
        let thrown = check_with(
            &mut session,
            &["src/a.ts", "src/b.ts"],
            &diff(&["src/a.ts"]),
        )
        .unwrap_err();
        assert_eq!(thrown.violations.len(), 1);
        assert!(thrown.evidence.is_none());
        assert!(
            session.stderr.contains("Diff-aware mode is active"),
            "{}",
            session.stderr
        );
    }

    #[test]
    fn a_diff_that_suppressed_nothing_says_nothing() {
        let mut session = session();
        let thrown = check_with(
            &mut session,
            &["src/a.ts", "src/b.ts"],
            &diff(&["src/a.ts", "src/b.ts"]),
        )
        .unwrap_err();
        assert_eq!(thrown.violations.len(), 2);
        assert!(
            !session.stderr.contains("Diff-aware mode"),
            "{}",
            session.stderr
        );
    }

    #[test]
    fn a_diff_git_could_not_answer_keeps_the_receipt() {
        let mut session = session();
        let thrown =
            check_with(&mut session, &["src/a.ts"], &DiffFilter::new(None, "main")).unwrap_err();
        assert_eq!(thrown.evidence.map(|e| e.examined), Some(5));
    }

    /// Finding 5252: a `filterToChanged` and a `filterNew` the caller wrote are called with the
    /// findings left, in the order eess calls them; the diff notice counts what the caller's diff
    /// removed; a filter that hands back the very list keeps the receipt (and its evidence).
    /// `executeCheck` throws its receipt, its evidence on it, only while no step made a new list
    /// (finding 5252): once `applyFilters` or a caller's `filterNew` made one, a caller's filter
    /// that hands back the very list it was given hands back that new list, not the receipt.
    #[test]
    fn a_caller_s_filter_that_hands_back_a_new_list_s_own_list_keeps_no_evidence() {
        let keeps = |list: &[Violation], _: bool| (list.to_vec(), true);
        let copies = |list: &[Violation], _: bool| (list.to_vec(), false);
        let receipt = || {
            CollectResult::new(
                vec![finding("src/a.ts"), finding("src/b.ts")],
                Evidence::examined(2),
            )
        };
        // The receipt kept by the filters, a new list made by the caller's baseline, the very
        // list handed back by the caller's diff.
        let options = CheckOptions {
            baseline: Some(KnownFilter::Caller(&copies)),
            diff: Some(ChangedFilter::Caller(&keeps)),
            format: OutputFormat::Terminal,
            writer: None,
        };
        let thrown = execute_check(
            &mut session(),
            receipt(),
            &RuleContext::default(),
            &mut DiskWaivers::default(),
            &options,
        )
        .unwrap_err();
        assert_eq!(thrown.evidence.map(|e| e.examined), None);
        // A new list made by an exclusion, the very list handed back by the caller's baseline.
        let options = CheckOptions {
            baseline: Some(KnownFilter::Caller(&keeps)),
            diff: None,
            format: OutputFormat::Terminal,
            writer: None,
        };
        let ctx = RuleContext {
            exclusions: vec![Exclusion::Text("src/b.ts".into())],
            ..RuleContext::default()
        };
        let thrown = execute_check(
            &mut session(),
            receipt(),
            &ctx,
            &mut DiskWaivers::default(),
            &options,
        )
        .unwrap_err();
        assert_eq!(thrown.violations.len(), 1);
        assert_eq!(thrown.evidence.map(|e| e.examined), None);
    }

    #[test]
    fn check_options_the_caller_wrote_are_called_in_eess_s_order() {
        let calls = std::cell::RefCell::new(Vec::new());
        let drops = |list: &[Violation], receipt: bool| {
            calls.borrow_mut().push(("diff", list.len(), receipt));
            (Vec::new(), false)
        };
        let keeps = |list: &[Violation], receipt: bool| {
            calls.borrow_mut().push(("baseline", list.len(), receipt));
            (list.to_vec(), true)
        };
        let receipt = || CollectResult::new(vec![finding("src/a.ts")], Evidence::examined(1));
        let mut first = session();
        let options = CheckOptions {
            baseline: Some(KnownFilter::Caller(&keeps)),
            diff: Some(ChangedFilter::Caller(&drops)),
            format: OutputFormat::Terminal,
            writer: None,
        };
        let ctx = RuleContext::default();
        let checked = execute_check(
            &mut first,
            receipt(),
            &ctx,
            &mut DiskWaivers::default(),
            &options,
        );
        assert!(checked.is_ok());
        assert_eq!(
            *calls.borrow(),
            [("baseline", 1, true), ("diff", 1, true)],
            "each is handed the receipt itself while no filter made a new list"
        );
        assert!(
            first.stderr.contains("Diff-aware mode is active"),
            "{}",
            first.stderr
        );

        // A diff the caller wrote that keeps everything removes none: no notice, and what is thrown
        // is still the receipt, its evidence on it.
        let mut session = session();
        let keeps_all = |list: &[Violation], _: bool| (list.to_vec(), true);
        let options = CheckOptions {
            baseline: None,
            diff: Some(ChangedFilter::Caller(&keeps_all)),
            format: OutputFormat::Terminal,
            writer: None,
        };
        let thrown = execute_check(
            &mut session,
            receipt(),
            &ctx,
            &mut DiskWaivers::default(),
            &options,
        )
        .unwrap_err();
        assert_eq!(thrown.evidence.map(|e| e.examined), Some(1));
        assert!(
            !session.stderr.contains("Diff-aware mode"),
            "{}",
            session.stderr
        );
    }

    #[test]
    fn an_empty_changed_set_is_still_a_new_list() {
        // A configuration finding survives any diff; the json warning says `examined` only for
        // the receipt itself, and a changed set, even empty, makes a new list.
        let config = Violation {
            bypass_filters: true,
            ..finding("src/a.ts")
        };
        let examined = |diff: Option<&DiffFilter>| {
            let mut session = session();
            let receipt = CollectResult::new(vec![config.clone()], Evidence::examined(5));
            let _ = execute_warn_receipt(
                &mut session,
                receipt,
                &RuleContext::default(),
                &mut DiskWaivers::default(),
                &CheckOptions {
                    baseline: None,
                    diff: diff.map(ChangedFilter::Diff),
                    format: OutputFormat::Json,
                    writer: None,
                },
            );
            let parsed: serde_json::Value = serde_json::from_str(&session.stderr).unwrap();
            parsed["summary"]["examined"].clone()
        };
        assert_eq!(examined(None), serde_json::json!(5));
        assert_eq!(examined(Some(&diff(&[]))), serde_json::Value::Null);
        assert_eq!(
            examined(Some(&DiffFilter::new(None, "main"))),
            serde_json::json!(5)
        );
    }

    /// A rule with no id names itself by its description when a file it found holds exclusion
    /// comments that cannot apply to it.
    #[test]
    fn a_rule_without_an_id_names_its_description_to_a_file_with_exclusion_comments() {
        let dir = std::env::temp_dir().join(format!(
            "eess-kernel-terminal-unnamed-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.ts").to_string_lossy().into_owned();
        std::fs::write(
            &file,
            "// eess-exclude other-rule: not this one\nclass Foo {}\n",
        )
        .unwrap();
        let found = Violation {
            line: 2,
            ..finding(&file)
        };
        let mut session = session();
        let out = violations(
            &mut session,
            &rule(),
            CollectResult::new(vec![found], Evidence::examined(1)),
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(out.violations.len(), 1);
        assert!(
            session
                .stderr
                .contains("This rule (\"classes should be sealed\") declares no id"),
            "{}",
            session.stderr
        );
    }

    /// `executeWarn`: an ordinary finding is written as a warning and passes; a configuration
    /// finding, which `.warn()` cannot soften, is written and thrown.
    #[test]
    fn warn_writes_a_finding_and_throws_only_what_it_cannot_soften() {
        let mut session = session();
        let passed = execute_warn(
            &mut session,
            vec![finding("src/a.ts")],
            &RuleContext::default(),
            OutputFormat::Terminal,
        );
        assert!(passed.is_ok());
        assert!(
            session.stderr.contains("Foo in src/a.ts is not sealed"),
            "{}",
            session.stderr
        );
        let config = Violation {
            bypass_filters: true,
            ..finding("src/b.ts")
        };
        let mut session = self::session();
        let thrown = execute_warn(
            &mut session,
            vec![finding("src/a.ts"), config],
            &RuleContext::default(),
            OutputFormat::Terminal,
        )
        .unwrap_err();
        assert_eq!(thrown.violations.len(), 1);
        assert_eq!(thrown.violations[0].file, "src/b.ts");
        assert!(thrown.evidence.is_none());
    }

    /// `executeCheck` reports the receipt's evidence without `notRun` (`execute-rule.ts` copies
    /// `examined`, `sourceEmpty`, `declaredEmpty`, `deadGlob` and `undecided`), so the report's
    /// gate finds no contradiction in it (finding 5041). eess, over `collectResult([v], { examined:
    /// 1, notRun: true })` with `{ format: 'json' }`: one violation reported, the terminal's throw.
    #[test]
    fn a_check_reports_the_receipt_without_its_not_run_flag() {
        let mut session = Session::new("/");
        let receipt = CollectResult::new(
            vec![Violation {
                rule: "r".into(),
                element: "e".into(),
                file: "a.ts".into(),
                line: 1,
                message: "m".into(),
                ..Violation::default()
            }],
            Evidence {
                examined: 1,
                not_run: true,
                ..Evidence::default()
            },
        );
        let thrown = execute_check(
            &mut session,
            receipt,
            &RuleContext::default(),
            &mut DiskWaivers::default(),
            &CheckOptions::format(OutputFormat::Json),
        );
        let report: serde_json::Value = serde_json::from_str(&session.stdout).unwrap();
        assert_eq!(report["summary"]["total"], 1, "{}", session.stdout);
        assert_eq!(thrown.map_err(|e| e.violations.len()), Err(1));
    }

    /// A host that records what it was handed before each callback, and writes no member.
    struct Recorder(std::cell::RefCell<Vec<String>>);

    impl MemberWriter for Recorder {
        fn text(
            &self,
            held: u64,
            _: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            Ok(format!("held {held}"))
        }
        fn json(
            &self,
            _: u64,
            _: &str,
        ) -> Result<Option<serde_json::Value>, crate::violation::Thrown> {
            Ok(None)
        }
        fn before(&self, writes: &[(&'static str, &str)]) {
            let said: Vec<String> = writes.iter().map(|(s, t)| format!("{s}: {t}")).collect();
            self.0
                .borrow_mut()
                .push(format!("before [{}]", said.join(", ")));
        }
    }

    /// An exclusion that matches nothing, so the filters write its notice first.
    fn excluding_nothing() -> RuleContext {
        RuleContext {
            exclusions: vec![Exclusion::Text("nothing it matches".into())],
            ..RuleContext::default()
        }
    }

    /// Finding 5850: a filter the caller wrote is called back after the host was handed what the
    /// terminal wrote before it (an unused exclusion's notice), as stock writes it first.
    #[test]
    fn a_filter_the_caller_wrote_comes_after_what_was_written_before_it() {
        let host = Recorder(std::cell::RefCell::new(Vec::new()));
        let keeps = |list: &[Violation], _: bool| {
            host.0.borrow_mut().push("filterNew".into());
            (list.to_vec(), true)
        };
        let options = CheckOptions {
            baseline: Some(KnownFilter::Caller(&keeps)),
            diff: None,
            format: OutputFormat::Terminal,
            writer: Some(&host),
        };
        let receipt = CollectResult::new(vec![finding("src/a.ts")], Evidence::examined(1));
        let mut session = session();
        let checked = execute_check(
            &mut session,
            receipt,
            &excluding_nothing(),
            &mut DiskWaivers::default(),
            &options,
        );
        assert!(checked.is_err());
        let asked = host.0.borrow();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(
            asked[0].starts_with("before [stderr: [eess] Unused exclusion 'nothing it matches'"),
            "{asked:?}"
        );
        assert_eq!(asked[1], "filterNew");
    }

    /// Finding 5850: a `file` the host holds whose lookup throws (`isAbsolute` of an object) is
    /// thrown where the waiver scan reads it, after the exclusion's notice, and the terminal writes
    /// nothing more and calls no filter of the caller's.
    #[test]
    fn a_held_file_whose_lookup_throws_ends_the_terminal_at_the_waiver_scan() {
        let thrown = crate::violation::Thrown {
            name: "TypeError".into(),
            message: "The \"path\" argument must be of type string. Received an instance of Object"
                .into(),
        };
        let mut held = finding("");
        held.bypass_filters = true;
        held.written = Some(std::sync::Arc::new(crate::violation::Written {
            members: vec![(
                "file",
                crate::violation::WrittenMember {
                    text: Ok(String::new()),
                    json: Ok(None),
                    held: Some(0),
                    lookup: Some(thrown.clone()),
                    disk: false,
                    falsy: false,
                    refused: None,
                },
            )],
        }));
        let called = std::cell::Cell::new(false);
        let keeps = |list: &[Violation], _: bool| {
            called.set(true);
            (list.to_vec(), true)
        };
        for terminal in ["check", "warn"] {
            let options = CheckOptions {
                baseline: Some(KnownFilter::Caller(&keeps)),
                diff: None,
                format: OutputFormat::Json,
                writer: None,
            };
            let receipt = CollectResult::new(
                vec![finding("src/a.ts"), held.clone()],
                Evidence::examined(1),
            );
            let mut session = session();
            let ctx = excluding_nothing();
            let ended = if terminal == "check" {
                execute_check(
                    &mut session,
                    receipt,
                    &ctx,
                    &mut DiskWaivers::default(),
                    &options,
                )
            } else {
                execute_warn_receipt(
                    &mut session,
                    receipt,
                    &ctx,
                    &mut DiskWaivers::default(),
                    &options,
                )
            };
            assert!(ended.is_ok(), "{terminal}");
            assert_eq!(session.take_raised(), Some(thrown.clone()), "{terminal}");
            assert!(session.stdout.is_empty(), "{terminal}: {}", session.stdout);
            assert!(
                session
                    .stderr
                    .starts_with("[eess] Unused exclusion 'nothing it matches'"),
                "{terminal}: {}",
                session.stderr
            );
            assert!(!called.get(), "{terminal}");
        }
    }

    /// A host that says each write it was asked, in order, and writes `held N` for each.
    struct Said(std::cell::RefCell<Vec<String>>);

    impl MemberWriter for Said {
        fn text(
            &self,
            held: u64,
            how: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            self.0.borrow_mut().push(format!("{} {held}", how.name()));
            Ok(format!("held {held}"))
        }
        fn json(
            &self,
            held: u64,
            key: &str,
        ) -> Result<Option<serde_json::Value>, crate::violation::Thrown> {
            self.0.borrow_mut().push(format!("json {held} {key}"));
            Ok(None)
        }
        fn before(&self, writes: &[(&'static str, &str)]) {
            self.0.borrow_mut().push(format!("before {}", writes.len()));
        }
    }

    /// A finding whose `file` the host holds at 0, read from the disk where no source-text
    /// registry exists (finding 5864).
    fn held_on_disk() -> Violation {
        let mut held = finding("");
        held.bypass_filters = true;
        held.written = Some(std::sync::Arc::new(crate::violation::Written {
            members: vec![(
                "file",
                crate::violation::WrittenMember {
                    text: Ok(String::new()),
                    json: Ok(None),
                    held: Some(0),
                    lookup: None,
                    disk: true,
                    falsy: false,
                    refused: None,
                },
            )],
        }));
        held
    }

    /// Finding 5864: a `file` the host holds, where no source-text registry exists, is read by the
    /// host once (as stock's `Set` of files holds one value once), after what was written before
    /// it, and each format reads it where stock's does: the terminal's `path.relative` after the
    /// message, GitHub's first, JSON's as a member that has a location.
    #[test]
    fn a_held_file_with_no_registry_is_read_once_at_the_scan_and_by_each_format() {
        let scan = "before 1, read 0, before 1";
        for (format, report) in [
            (OutputFormat::Terminal, "relative 0, relative 0"),
            (OutputFormat::Github, "relative 0, relative 0"),
            (OutputFormat::Json, "json 0 file, json 0 file"),
        ] {
            let host = Said(std::cell::RefCell::new(Vec::new()));
            let options = CheckOptions {
                writer: Some(&host),
                ..CheckOptions::format(format)
            };
            let receipt =
                CollectResult::new(vec![held_on_disk(), held_on_disk()], Evidence::examined(1));
            let mut session = session();
            let checked = execute_check(
                &mut session,
                receipt,
                &excluding_nothing(),
                &mut DiskWaivers::default(),
                &options,
            );
            assert!(checked.is_err(), "{format:?}");
            assert_eq!(
                host.0.borrow().join(", "),
                format!("{scan}, {report}"),
                "{format:?}"
            );
        }
    }

    /// A finding whose members `held` the host holds, by their places, `member` set on each.
    fn holding(
        mut v: Violation,
        held: &[(&'static str, u64)],
        member: crate::violation::WrittenMember,
    ) -> Violation {
        v.written = Some(std::sync::Arc::new(crate::violation::Written {
            members: held
                .iter()
                .map(|(k, at)| {
                    let m = crate::violation::WrittenMember {
                        held: Some(*at),
                        ..member.clone()
                    };
                    (*k, m)
                })
                .collect(),
        }));
        v
    }

    /// Finding 5875: `formatViolationsPlain` called by the caller writes each member the host holds
    /// where its template reads it: `${v.file}`, `String(v.line)`, then `${v.element}`, `${v.message}`.
    #[test]
    fn the_plain_formatter_writes_held_members_in_its_templates_order() {
        let host = Said(std::cell::RefCell::new(Vec::new()));
        let v = holding(
            finding("docs/a.md"),
            &[("message", 3), ("element", 2), ("line", 1), ("file", 0)],
            crate::violation::WrittenMember::default(),
        );
        let made = crate::format::format_violations_plain_with(&[v], None, &host);
        assert_eq!(
            made.as_deref(),
            Ok("Architecture violation (1 found)\n\n  [1/1] held 2: held 3 (held 0:held 1)")
        );
        assert_eq!(
            host.0.borrow().join(", "),
            "text 0, string 1, text 2, text 3"
        );
    }

    /// A host that writes `text` for each member it holds and answers each comparison of a line it
    /// holds `within`, saying each call in order.
    struct Comparing {
        said: std::cell::RefCell<Vec<String>>,
        text: &'static str,
        within: bool,
    }

    impl MemberWriter for Comparing {
        fn text(
            &self,
            held: u64,
            how: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            self.said
                .borrow_mut()
                .push(format!("{} {held}", how.name()));
            Ok(self.text.to_string())
        }
        fn json(
            &self,
            held: u64,
            key: &str,
        ) -> Result<Option<serde_json::Value>, crate::violation::Thrown> {
            self.said.borrow_mut().push(format!("json {held} {key}"));
            Ok(None)
        }
        fn before(&self, _: &[(&'static str, &str)]) {}
        fn within(&self, held: u64, from: u32, to: u32) -> Result<bool, crate::violation::Thrown> {
            self.said
                .borrow_mut()
                .push(format!("within {held} {from} {to}"));
            Ok(self.within)
        }
    }

    /// An exclusion's pattern tests a member the host holds as the host writes it (`${v}`, finding
    /// 5863), never the finding's own text: stock's answer is recorded by the eess-md host cases
    /// `predicate-cause-counted-*` (`cases/host/eess-md.json`), which the Rust gate does not replay.
    #[test]
    fn a_pattern_tests_a_held_member_as_the_host_writes_it() {
        let host = Comparing {
            said: std::cell::RefCell::new(Vec::new()),
            text: "fixed",
            within: false,
        };
        let options = CheckOptions {
            writer: Some(&host),
            ..CheckOptions::format(OutputFormat::Terminal)
        };
        for (pattern, left) in [("^fix", 1), ("^Foo$", 2)] {
            let held = holding(
                finding("docs/a.md"),
                &[("element", 0)],
                crate::violation::WrittenMember::default(),
            );
            let other = Violation {
                element: "Bar".into(),
                ..finding("docs/b.md")
            };
            let ctx = RuleContext {
                exclusions: vec![Exclusion::pattern(pattern, "").unwrap()],
                ..RuleContext::default()
            };
            let thrown = execute_check(
                &mut session(),
                CollectResult::new(vec![held, other], Evidence::examined(2)),
                &ctx,
                &mut DiskWaivers::default(),
                &options,
            )
            .unwrap_err();
            assert_eq!(thrown.violations.len(), left, "{pattern}");
        }
    }

    /// GitHub's format writes a message the host holds, with nothing added to it, as
    /// `escapeGitHub(v.message)` reads it: the host's own `replace` called (finding 5863), not its
    /// text escaped here.
    #[test]
    fn github_writes_a_held_message_as_escape_github_reads_it() {
        let host = Comparing {
            said: std::cell::RefCell::new(Vec::new()),
            text: "50%",
            within: false,
        };
        let v = holding(
            finding("docs/a.md"),
            &[("message", 0)],
            crate::violation::WrittenMember::default(),
        );
        let made = crate::format_github::format_violations_github(&[v], "error", "/", Some(&host));
        assert_eq!(
            made.as_deref(),
            Ok(
                "::error file=docs/a.md,line=1,title=Architecture Violation%3A classes should be sealed::50%"
            )
        );
        assert_eq!(host.said.borrow().join(", "), "github 0");
    }

    /// A project of two files (ADR-028): `docs/a.md`, where the rule has a finding, and `docs/b.md`, which holds a
    /// waiver of the rule `r` over nothing.
    struct LeftOver;

    impl WaiverSource for LeftOver {
        fn waivers(&mut self, file: &str) -> crate::filters::Waivers {
            let text = match file {
                "docs/b.md" => "<!-- eess-exclude r: it was here once -->\nB\n",
                _ => "A\n",
            };
            crate::filters::Waivers::Read(std::sync::Arc::new(
                crate::exclusion_comments::parse_exclusion_comments(text, file, None),
            ))
        }

        fn read_files(&mut self) -> crate::filters::ReadFiles {
            crate::filters::ReadFiles::Named(vec!["docs/a.md".into(), "docs/b.md".into()])
        }
    }

    fn rule_r() -> RuleContext {
        RuleContext {
            id: Some("r".into()),
            ..RuleContext::default()
        }
    }

    const STALE: &str = "This waiver waives nothing";

    /// ADR-028 clause 4: `.check()` and `.warn()` of a rule with no finding write a waiver that waives nothing as a
    /// warning, in the caller's format, and throw nothing; the terminal's session holds it for its answer.
    #[test]
    fn an_emitting_terminal_writes_a_stale_waiver_as_a_warning_and_does_not_throw() {
        for format in [
            OutputFormat::Terminal,
            OutputFormat::Json,
            OutputFormat::Github,
        ] {
            let options = CheckOptions::format(format);
            let receipt = || CollectResult::new(Vec::new(), Evidence::examined(2));
            let mut session = session();
            assert!(
                execute_check(&mut session, receipt(), &rule_r(), &mut LeftOver, &options).is_ok()
            );
            let said = format!("{}{}", session.stdout, session.stderr);
            assert!(
                said.contains(STALE) && said.contains("docs/b.md"),
                "{format:?}: {said}"
            );
            match format {
                OutputFormat::Github => assert!(session.stdout.starts_with("::warning "), "{said}"),
                OutputFormat::Json => {
                    assert!(session.stderr.contains("\"severity\": \"warn\""), "{said}")
                }
                OutputFormat::Terminal => assert!(session.stdout.is_empty(), "{said}"),
            }
            assert_eq!(session.stale_waivers().len(), 1, "{format:?}");
            let mut warned = self::session();
            assert!(
                execute_warn_receipt(&mut warned, receipt(), &rule_r(), &mut LeftOver, &options)
                    .is_ok()
            );
            assert_eq!(
                format!("{}{}", warned.stdout, warned.stderr),
                said,
                "{format:?}"
            );
        }
    }

    /// Under a command's run the terminal writes nothing of it, in any format, and leaves it for the run to report.
    #[test]
    fn under_a_run_a_terminal_writes_nothing_of_a_stale_waiver_and_leaves_it_to_the_run() {
        for format in [
            OutputFormat::Terminal,
            OutputFormat::Json,
            OutputFormat::Github,
        ] {
            let mut session = session();
            session.under_run = true;
            let receipt = CollectResult::new(Vec::new(), Evidence::examined(2));
            let options = CheckOptions::format(format);
            assert!(
                execute_check(&mut session, receipt, &rule_r(), &mut LeftOver, &options).is_ok()
            );
            assert_eq!(
                (session.stdout.as_str(), session.stderr.as_str()),
                ("", ""),
                "{format:?}"
            );
            assert_eq!(session.take_stale_waivers().len(), 1, "{format:?}");
            assert!(session.take_stale_waivers().is_empty());
        }
    }

    /// Clause 3, where the property could be lost: a baseline that is there and holds the rule's finding back, and a
    /// diff that is there and leaves it out, each make a new list of the findings (the terminal then drops the
    /// evidence), and the stale waiver is said and recorded all the same, by a file neither of them names.
    #[test]
    fn a_baseline_and_a_diff_that_remove_a_finding_remove_no_stale_waiver() {
        let found = finding("docs/a.md");
        let baseline = Baseline::of(
            HashSet::from([crate::baseline::hash_violation(&found, None)]),
            None,
            Vec::new(),
        );
        let diff = DiffFilter::new(Some(HashSet::from(["docs/other.md".to_string()])), "main");
        let receipt = || CollectResult::new(vec![found.clone()], Evidence::examined(2));
        let filters: [(Option<KnownFilter>, Option<ChangedFilter>); 2] = [
            (Some(KnownFilter::Baseline(&baseline)), None),
            (None, Some(ChangedFilter::Diff(&diff))),
        ];
        for (known, changed) in filters {
            let which = (known.is_some(), changed.is_some());
            let options = CheckOptions {
                baseline: known,
                diff: changed,
                ..CheckOptions::format(OutputFormat::Terminal)
            };
            let mut session = session();
            // The filter removed the one finding, so the check passes; without it, it throws for that finding.
            assert!(
                execute_check(&mut session, receipt(), &rule_r(), &mut LeftOver, &options).is_ok(),
                "{which:?}"
            );
            assert!(
                session.stderr.contains(STALE) && session.stderr.contains("docs/b.md"),
                "{which:?}: {}",
                session.stderr
            );
            assert_eq!(session.stale_waivers().len(), 1, "{which:?}");
        }
        let mut session = session();
        let plain = CheckOptions::format(OutputFormat::Terminal);
        let thrown =
            execute_check(&mut session, receipt(), &rule_r(), &mut LeftOver, &plain).unwrap_err();
        assert_eq!(thrown.violations.len(), 1);
        assert!(thrown.violations.iter().all(|v| !v.message.contains(STALE)));
        assert!(session.stderr.contains(STALE), "{}", session.stderr);
    }

    /// `.violations()` hands it back on the receipt, beside the findings and never among them, and writes nothing.
    #[test]
    fn the_violations_door_hands_a_stale_waiver_back_on_the_receipt_and_writes_nothing() {
        let mut session = session();
        let filtered = crate::filters::apply_filters(
            &mut session,
            Vec::new(),
            &rule_r(),
            &mut LeftOver,
            Flavor::KERNEL,
        );
        let receipt = CollectResult {
            stale_waivers: filtered.stale,
            ..CollectResult::new(filtered.kept, Evidence::examined(2))
        };
        assert!(receipt.is_empty() && receipt.stale_waivers.len() == 1);
        assert_eq!((session.stdout.as_str(), session.stderr.as_str()), ("", ""));
        // As a host reads it: a key of its own beside `violations`, which holds none; and read back the same.
        let flat = receipt.flat_json();
        assert_eq!(flat["violations"], serde_json::json!([]));
        assert_eq!(flat["staleWaivers"][0]["severity"], "warn");
        assert!(flat["staleWaivers"][0].get("bypassFilters").is_none());
        let back = CollectResult::of_json(&serde_json::json!({ "violations": [], "evidence": { "examined": 2 }, "staleWaivers": flat["staleWaivers"] })).unwrap();
        assert_eq!(back.stale_waivers.len(), 1);
        // A finding with `bypassFilters` among the findings is an error after the same round trip, as before.
        let hard = Violation {
            bypass_filters: true,
            ..finding("docs/a.md")
        };
        let sent = serde_json::json!({ "violations": [hard], "evidence": { "examined": 2 } });
        let back = CollectResult::of_json(&sent).unwrap();
        assert!(
            back.violations[0].bypass_filters
                && severity_for(&back.violations[0], Severity::Warn) == Severity::Error
        );
        // The one merge carries the property, and says one comment of one rule once.
        let merged =
            crate::collect_result::merge_collect_results(&[receipt.clone(), receipt.clone()]);
        assert_eq!(merged.stale_waivers.len(), 1);
        assert!(merged.is_empty());
    }

    /// Every file's waivers: one block for the rule `r` over lines 1 to 5.
    struct Block;

    impl WaiverSource for Block {
        fn waivers(&mut self, file: &str) -> crate::filters::Waivers {
            crate::filters::Waivers::Read(std::sync::Arc::new(
                crate::exclusion_comments::parse_exclusion_comments(
                    "<!-- eess-exclude-start r: why -->\nA\n\nB\n<!-- eess-exclude-end -->\n",
                    file,
                    None,
                ),
            ))
        }

        /// A test's source: it was handed findings and no project.
        fn read_files(&mut self) -> crate::filters::ReadFiles {
            crate::filters::ReadFiles::NamesNone(crate::filters::NamesNone::HandedNoProject)
        }
    }

    fn with_id() -> RuleContext {
        RuleContext {
            id: Some("r".into()),
            ..RuleContext::default()
        }
    }

    /// Finding 5873: a `line` the host holds is compared by the host where a block waiver for the
    /// rule reads it (`commentCoversViolation`: `>=` and `<=`), once for the waiver's test and once
    /// for which waiver was spent, as stock calls it; a waiver that covers it waives the finding.
    #[test]
    fn a_held_line_is_compared_by_the_host_where_a_block_waiver_reads_it() {
        for (within, waived, said) in [
            (true, true, "within 0 1 5, within 0 1 5"),
            (false, false, "within 0 1 5, string 0"),
        ] {
            let host = Comparing {
                said: std::cell::RefCell::new(Vec::new()),
                text: "3",
                within,
            };
            let options = CheckOptions {
                writer: Some(&host),
                ..CheckOptions::format(OutputFormat::Terminal)
            };
            let v = holding(
                finding("docs/a.md"),
                &[("line", 0)],
                crate::violation::WrittenMember::default(),
            );
            let mut session = session();
            let checked = execute_check(
                &mut session,
                CollectResult::new(vec![v], Evidence::examined(1)),
                &with_id(),
                &mut Block,
                &options,
            );
            assert_eq!(checked.is_ok(), waived, "{within}");
            assert_eq!(host.said.borrow().join(", "), said, "{within}");
            assert_eq!(session.take_raised(), None);
        }
    }

    /// Finding 5873: eess's `Baseline` writes a finding's `element` and `message` the host holds
    /// where `hashViolation` reads them (`${v.element}::${v.message}`), and keys the finding by
    /// what was written; eess's `DiffFilter` reads nothing of a held `file`, which is no changed
    /// file.
    #[test]
    fn a_baseline_writes_a_held_member_where_it_hashes_it_and_a_diff_reads_none() {
        let host = Comparing {
            said: std::cell::RefCell::new(Vec::new()),
            text: "fixed",
            within: false,
        };
        let v = holding(
            finding("docs/a.md"),
            &[("message", 0)],
            crate::violation::WrittenMember::default(),
        );
        let known = Violation {
            message: "fixed".into(),
            ..finding("docs/a.md")
        };
        let baseline = Baseline::of(
            HashSet::from([crate::baseline::hash_violation(&known, None)]),
            None,
            Vec::new(),
        );
        let kept = baseline.filter_new_with(vec![v], Some(&host));
        assert_eq!(kept.map(|k| k.len()), Ok(0));
        assert_eq!(host.said.borrow().join(", "), "text 0");
        let file = holding(
            finding(""),
            &[("file", 0)],
            crate::violation::WrittenMember::default(),
        );
        let diff = DiffFilter::new(Some(HashSet::from([String::new()])), "main");
        assert!(diff.filter_to_changed(vec![file]).is_empty());
        assert_eq!(host.said.borrow().join(", "), "text 0");
        // With an `identity`, `hashViolation` keys the finding by it (`v.identity ?? …`): a
        // member the host holds is not written.
        let identified = Violation {
            identity: Some("src/a.ts::parseInt".into()),
            ..holding(
                finding("docs/a.md"),
                &[("message", 1)],
                crate::violation::WrittenMember::default(),
            )
        };
        let by_identity = Baseline::of(
            HashSet::from([crate::baseline::hash_violation(&identified, None)]),
            None,
            Vec::new(),
        );
        let kept = by_identity.filter_new_with(vec![identified], Some(&host));
        assert_eq!(kept.map(|k| k.len()), Ok(0));
        assert_eq!(host.said.borrow().join(", "), "text 0");
    }

    /// [`Comparing`], that also reads `read` from the disk for a `file` it holds.
    struct Answering {
        host: Comparing,
        read: Option<&'static str>,
    }

    impl Answering {
        fn new(text: &'static str, read: Option<&'static str>) -> Self {
            let said = std::cell::RefCell::new(Vec::new());
            let host = Comparing {
                said,
                text,
                within: false,
            };
            Self { host, read }
        }
        fn said(&self) -> String {
            self.host.said.borrow().join(", ")
        }
    }

    impl MemberWriter for Answering {
        fn text(
            &self,
            held: u64,
            how: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            self.host.text(held, how)
        }
        fn json(
            &self,
            held: u64,
            key: &str,
        ) -> Result<Option<serde_json::Value>, crate::violation::Thrown> {
            self.host.json(held, key)
        }
        fn before(&self, writes: &[(&'static str, &str)]) {
            self.host.before(writes);
        }
        fn read(&self, held: u64) -> Result<Option<String>, crate::violation::Thrown> {
            self.host.said.borrow_mut().push(format!("read {held}"));
            Ok(self.read.map(str::to_string))
        }
        fn keep(&self, held: u64, kept: u64) -> Result<(), crate::violation::Thrown> {
            self.host
                .said
                .borrow_mut()
                .push(format!("keep {held} as {kept}"));
            Ok(())
        }
        fn kept_text(
            &self,
            kept: u64,
            how: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            self.host
                .said
                .borrow_mut()
                .push(format!("kept {} {kept}", how.name()));
            Ok(self.host.text.to_string())
        }
        fn kept_json(
            &self,
            kept: u64,
            key: &str,
        ) -> Result<Option<serde_json::Value>, crate::violation::Thrown> {
            self.host
                .said
                .borrow_mut()
                .push(format!("kept json {kept} {key}"));
            Ok(Some(serde_json::json!({ "own": kept })))
        }
    }

    /// What the kernel's filters of the rule `r` keep of a finding of it whose `file` the host
    /// holds and the disk reads, at line 2, the file's text as `host` reads it.
    fn filtered_held_on_disk(session: &mut Session, host: &Answering) -> Vec<Violation> {
        let mut v = held_on_disk();
        v.bypass_filters = false;
        v.line = 2;
        v.rule_id = Some("r".into());
        let ctx = with_id();
        let source = &mut DiskWaivers::default();
        crate::filters::apply_filters_with(
            session,
            vec![v],
            &ctx,
            source,
            Flavor::KERNEL,
            Some(host),
        )
        .kept
    }

    /// Finding 5887: a waiver applied to a `file` the host holds keeps the caller's value among the
    /// run's suppressions (the host keeps it under its number), which a later JSON report writes by
    /// its `toJSON('file')` and the notice by its `toString`, each asked of the host.
    #[test]
    fn a_waived_held_file_is_kept_by_the_host_for_later_reports() {
        let host = Answering::new("/t/a.md", Some("<!-- eess-exclude r: why -->\nA\n"));
        let mut session = session();
        session.record_comment_suppression("q", "docs/q.md");
        let kept = filtered_held_on_disk(&mut session, &host);
        assert!(kept.is_empty(), "{}", session.stderr);
        assert!(host.said().ends_with("keep 0 as 1"), "{}", host.said());
        assert_eq!(
            session.comment_suppressions()[1].file,
            crate::session::kept_file_name(1)
        );
        let later = Answering::new("/t/a.md", None);
        let waived = Beside {
            suppressed: session.comment_suppressions(),
            ..Beside::default()
        };
        let report =
            format_violations_json(&[], None, None, waived, Some(&later)).unwrap_or_default();
        assert!(
            report.contains("\"ruleId\": \"q\",\n      \"file\": \"docs/q.md\""),
            "{report}"
        );
        assert!(
            report.contains("\"ruleId\": \"r\",\n      \"file\": {\n        \"own\": 1"),
            "{report}"
        );
        let notice = session.comment_suppression_notice_with(Some(&later));
        assert_eq!(
            notice.map(|n| n.unwrap_or_default().lines().last().map(str::to_string)),
            Ok(Some("  - r in /t/a.md".to_string()))
        );
        assert_eq!(later.said(), "kept json 1 file, kept text 1");
        // With no host to write it, a JSON report that reads it says so.
        assert!(format_violations_json(&[], None, None, waived, None).is_err());
    }

    /// A waiver of a Python host's keeps the line it is at, which the JSON report gives as the notice does. One in a `//`
    /// comment, whose line stock's report does not have, is written as it was.
    #[test]
    fn a_report_gives_the_line_of_a_waiver_that_has_one() {
        let mut session = session();
        session.record_comment_suppression_in("a/b", "app.py", ("#", 3));
        session.record_comment_suppression("c/d", "app.ts");
        let waived = Beside {
            suppressed: session.comment_suppressions(),
            ..Beside::default()
        };
        let report = format_violations_json(&[], None, None, waived, None).unwrap_or_default();
        let report: serde_json::Value = serde_json::from_str(&report).unwrap();
        assert_eq!(
            report["commentSuppressed"],
            serde_json::json!([
                { "ruleId": "a/b", "file": "app.py", "line": 3 },
                { "ruleId": "c/d", "file": "app.ts" },
            ])
        );
    }

    /// Finding 5887: a waiver with no reason in a `file` the host holds, under a rule with an id,
    /// still waives, and becomes a finding whose element writes the file and whose `file` is the
    /// caller's value.
    #[test]
    fn a_reasonless_waiver_in_a_held_file_becomes_a_finding_of_the_callers_file() {
        let host = Answering::new("/t/a.md", Some("<!-- eess-exclude r -->\nA\n"));
        let mut session = session();
        let kept = filtered_held_on_disk(&mut session, &host);
        let promoted: Vec<_> = kept
            .iter()
            .map(|v| {
                (
                    v.element.as_str(),
                    v.file.as_str(),
                    v.held("file"),
                    v.bypass_filters,
                )
            })
            .collect();
        assert_eq!(promoted, vec![("r@/t/a.md:1", "", Some(0), true)]);
        assert_eq!(session.comment_suppressions().len(), 1);
        assert!(
            host.said().ends_with("keep 0 as 0, text 0"),
            "{}",
            host.said()
        );
    }

    /// Finding 5887: `formatViolations(…, { cwd })` reads a relative `file` from the working folder
    /// (`process.cwd()`), as `path.relative(cwd, v.file)` does, and writes it relative to `cwd`.
    #[test]
    fn a_relative_file_is_read_from_the_working_folder_and_written_from_cwd() {
        let options = FormatOptions {
            cwd: "/elsewhere",
            base: "/work",
            code_frames: true,
            color: false,
            writer: None,
        };
        let made = format_violations(&[finding("docs/a.md")], None, &options).unwrap_or_default();
        assert!(made.contains("  ../work/docs/a.md:1 — Foo"), "{made}");
    }

    /// Finding 5874: a `file` the host holds that is falsy (`0n`) is no location where the terminal
    /// format reads `v.file ?`: the message alone, no `path.relative` asked; it is one where
    /// `v.file === ''` reads it.
    #[test]
    fn a_falsy_held_file_is_no_location_in_the_terminal_format() {
        let host = Answering::new("x", None);
        let mut v = holding(
            finding(""),
            &[("file", 0)],
            crate::violation::WrittenMember {
                falsy: true,
                ..crate::violation::WrittenMember::default()
            },
        );
        v.bypass_filters = true;
        let options = FormatOptions {
            cwd: "/",
            base: "/",
            code_frames: true,
            color: false,
            writer: Some(&host),
        };
        let made = format_violations(std::slice::from_ref(&v), None, &options).unwrap_or_default();
        assert!(made.ends_with(&format!("\n  {}", v.message)), "{made}");
        assert_eq!(host.said(), "");
        assert!(!v.has_no_file());
    }

    /// Finding 5874: a `file` the host holds that the disk reads is parsed under the caller's value:
    /// each test of its path writes it (`CODE_LIKE`, `MARKDOWN_LIKE`, `htmlFormsApply`), and so does
    /// the notice of a waiver for the rule that waived nothing (a configuration finding).
    #[test]
    fn a_held_file_the_disk_reads_is_parsed_under_the_callers_value() {
        let host = Answering::new("/t/a.md", Some("<!-- eess-exclude r: why -->\nA\n"));
        let mut v = holding(
            finding(""),
            &[("file", 0)],
            crate::violation::WrittenMember {
                disk: true,
                ..crate::violation::WrittenMember::default()
            },
        );
        v.bypass_filters = true;
        let mut session = session();
        let filtered = crate::filters::apply_filters_with(
            &mut session,
            vec![v],
            &with_id(),
            &mut DiskWaivers::default(),
            Flavor::KERNEL,
            Some(&host),
        );
        assert_eq!(filtered.kept.len(), 1);
        assert_eq!(
            host.said(),
            "read 0, text 0, text 0, text 0, text 0",
            "{}",
            session.stderr
        );
        assert!(
            session
                .stderr
                .starts_with("[eess] Exclusion comment for 'r' at /t/a.md:1 suppressed nothing."),
            "{}",
            session.stderr
        );
    }

    /// Finding 5874: under a source-text registry that cannot be read, a `file` the host holds is
    /// written into the scan's refusal (its cause), then into the refusal finding's `element` and
    /// `message`, whose `file` is the caller's value.
    #[test]
    fn a_held_file_under_an_unreadable_registry_is_written_into_its_refusal() {
        let host = Answering::new("F", None);
        let mut v = holding(
            finding(""),
            &[("file", 0)],
            crate::violation::WrittenMember {
                refused: Some(crate::violation::Unreadable {
                    before: "unreadable, whether '".into(),
                    after: "' is claimed".into(),
                    remedy: "remove it".into(),
                }),
                ..crate::violation::WrittenMember::default()
            },
        );
        v.bypass_filters = true;
        let mut session = session();
        let filtered = crate::filters::apply_filters_with(
            &mut session,
            vec![v],
            &RuleContext::default(),
            &mut DiskWaivers::default(),
            Flavor::KERNEL,
            Some(&host),
        );
        assert_eq!(host.said(), "text 0, text 0, text 0");
        let refusal = filtered
            .kept
            .last()
            .map(|r| (r.element.as_str(), r.message.as_str(), r.held("file")));
        assert_eq!(
            refusal,
            Some((
                "unnamed@F",
                "This rule's waivers for 'F' were not read: unreadable, whether 'F' is claimed.",
                Some(0)
            ))
        );
    }
}
