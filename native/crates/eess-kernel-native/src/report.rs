//! `report.ts` and each dialect's `writeReport`: the evidence gate, and writing a report.
use crate::collect_result::{CollectResult, Evidence};
use crate::emitter::{
    Flag, contradictory_evidence_violation, expired_declaration_violation, is_emitter_finding,
    no_receipt_violation, pass_without_evidence_violation, said_in, source_empty_violation,
};
use crate::format::{FormatOptions, format_shown, format_violations};
use crate::format_github::format_shown_github_of;
use crate::format_json::{Beside, format_shown_json, format_violations_json};
use crate::rows::Shown;
use crate::session::{EdgeCoverage, Session};
use crate::violation::{MemberWriter, Severity, Violation, severity_for};

/// `OutputFormat`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Terminal,
    Json,
    Github,
}

impl OutputFormat {
    /// A `--format` value; `auto` is `detectFormat()` (`environment.ts`) in the run's environment.
    pub fn parse(text: &str, run: &crate::Invocation) -> Option<Self> {
        match text {
            "terminal" => Some(Self::Terminal),
            "json" => Some(Self::Json),
            "github" => Some(Self::Github),
            "auto" => Some(Self::detect(run)),
            _ => None,
        }
    }
    /// A terminal's or a report's `format` option as stock's `report.ts` reads it: `json` and `github`
    /// are theirs, `terminal` and `auto` (which only the command lines resolve, with
    /// `detectFormat()`) the terminal report (finding 5967); any other text is none of eess's.
    pub fn of_option(text: &str) -> Option<Self> {
        match text {
            "terminal" | "auto" => Some(Self::Terminal),
            "json" => Some(Self::Json),
            "github" => Some(Self::Github),
            _ => None,
        }
    }

    /// `detectFormat()`, in the run's environment.
    pub fn detect(run: &crate::Invocation) -> Self {
        if run.var("GITHUB_ACTIONS") == Some("true") {
            Self::Github
        } else {
            Self::Terminal
        }
    }

    /// The format's name, as `OutputFormat` spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::Json => "json",
            Self::Github => "github",
        }
    }
}

/// `isCI()`, in the run's environment: any CI, or GitHub Actions.
pub fn is_ci(run: &crate::Invocation) -> bool {
    run.var("CI") == Some("true") || run.var("GITHUB_ACTIONS") == Some("true")
}

/// `ReportMode`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportMode {
    Throw,
    Return,
    Warn,
}

/// `ArchRuleError`: the violations a terminal throws, and the reason they travel with.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleError {
    pub violations: Vec<Violation>,
    pub reason: Option<String>,
    /// The receipt's evidence when the throw carries the whole receipt (`new ArchRuleError(gated)`:
    /// JavaScript's `violations` is then the receipt itself); `None` for a list filtered from it. Behind a pointer: it is the
    /// largest part of what is thrown.
    pub evidence: Option<Box<Evidence>>,
}

impl RuleError {
    /// The error's own message: the count, and the reason when there is one.
    pub fn message(&self) -> String {
        rule_error_message(self.violations.len(), self.reason.as_deref())
    }
}

/// `ArchRuleError`'s message for `n` violations: the count, and the reason when there is one.
pub fn rule_error_message(n: usize, reason: Option<&str>) -> String {
    let reason = reason
        .filter(|r| !r.is_empty())
        .map_or(String::new(), |r| format!(" — {r}"));
    format!(
        "Architecture violation{} ({n} found){reason}",
        if n == 1 { "" } else { "s" }
    )
}

/// What `dispatchRule` does with one rule of a preset, by its effective severity
/// (`overrides?.[id] ?? defaultSeverity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatched {
    /// `'off'`: not run; its receipt is a measured zero, `notRun` (and never declared empty).
    Off,
    /// `'warn'`: its findings written to stderr, only those that are errors anyway kept.
    Warn,
    /// Anything else: its receipt as the rule answered it.
    Error,
}

/// `dispatchRule`'s effective severity: the caller's override for the rule (`None`: none, or
/// `null`), else the preset's default. A value that is neither `'off'` nor `'warn'` runs the rule.
pub fn dispatched(given: Option<&str>, default: &str) -> Dispatched {
    match given.unwrap_or(default) {
        "off" => Dispatched::Off,
        "warn" => Dispatched::Warn,
        _ => Dispatched::Error,
    }
}

/// A `'warn'` rule's findings `dispatchRule` keeps: those that are errors whatever the rule's
/// severity (`severityFor(v, 'warn') === 'error'`: a configuration finding), by their places.
pub fn warned_kept(violations: &[Violation]) -> Vec<usize> {
    violations
        .iter()
        .enumerate()
        .filter(|(_, v)| severity_for(v, Severity::Warn) == Severity::Error)
        .map(|(i, _)| i)
        .collect()
}

/// What `dispatchRule` writes of a `'warn'` rule's findings: all but those that say a waiver waives nothing, a comment or an
/// entry of `.excluding()`. Such a finding is kept ([`warned_kept`]) and said at the preset's end, which alone knows whether a
/// rule of its id uses the waiver (ADR-028 clause 7): written here, it would tell an author to remove what the end then says
/// nothing of.
pub fn warned_written(violations: &[Violation]) -> Vec<Violation> {
    violations
        .iter()
        .filter(|v| !crate::filters::settled_at_the_runs_end(v))
        .cloned()
        .collect()
}

/// `validateOverrides(overrides, knownIds)`: a line on stderr for each key of the caller's overrides
/// (`None`: no overrides) that names no rule of the preset, every known id listed.
pub fn validate_overrides(session: &mut Session, keys: Option<&[String]>, known: &[String]) {
    for key in keys.unwrap_or_default() {
        if !known.contains(key) {
            session.write_stderr(&unknown_override_line(key, &known.join(", ")));
        }
    }
}

/// `validateOverrides`' line for an override `key` that names no rule of the preset, `available`
/// the preset's rule ids as it lists them: the one wording of it, which the dialects' preset
/// expansions write too (finding 5970).
pub fn unknown_override_line(key: &str, available: &str) -> String {
    format!(
        "[eess] Override key '{key}' does not match any rule in this preset. Available rules: {available}"
    )
}

/// `withEvidenceGate` (ADR-014): the one place a verdict becomes a pass, and only on evidence.
pub fn with_evidence_gate(result: CollectResult) -> CollectResult {
    with_evidence_gate_in(result, &crate::words::TYPESCRIPT)
}

/// [`with_evidence_gate`], what it finds said in the `words` of the rule's host (plan 0686, task 43).
pub fn with_evidence_gate_in(result: CollectResult, words: &crate::words::Words) -> CollectResult {
    match evidence_gate(result.evidence.as_ref(), result.len()) {
        Gate::Kept => result,
        Gate::Appended(extra, evidence) => {
            let mut violations = result.violations;
            violations.push(said_in(words, extra));
            CollectResult::new(violations, evidence)
        }
        Gate::Replaced(only, evidence) => CollectResult::new(vec![said_in(words, only)], evidence),
    }
}

/// What the evidence gate does with a receipt of `count` findings and this evidence (`None`: a bare
/// array): keeps it, appends a finding with new evidence, or has only that finding (finding 6184:
/// decided without the findings, which it keeps in order and only appends to).
pub enum Gate {
    Kept,
    Appended(Violation, Evidence),
    Replaced(Violation, Evidence),
}

pub fn evidence_gate(evidence: Option<&Evidence>, count: usize) -> Gate {
    let mut gated = gated(evidence, count);
    if let Gate::Appended(_, after) | Gate::Replaced(_, after) = &mut gated {
        after.declared_missing = evidence.and_then(|before| before.declared_missing.clone());
        after.looked = evidence.and_then(|before| before.looked.clone());
    }
    gated
}

fn gated(evidence: Option<&Evidence>, count: usize) -> Gate {
    let Some(evidence) = evidence else {
        return Gate::Appended(no_receipt_violation(), Evidence::examined(0));
    };
    if evidence.declared_empty && evidence.examined > 0 {
        return Gate::Appended(
            expired_declaration_violation(evidence.examined),
            Evidence {
                examined: evidence.examined,
                source_empty: evidence.source_empty,
                ..Evidence::default()
            },
        );
    }
    if evidence.not_run && (evidence.examined > 0 || count > 0) {
        return Gate::Appended(
            contradictory_evidence_violation(evidence.examined, count, Flag::NotRun),
            Evidence {
                examined: evidence.examined,
                source_empty: evidence.source_empty,
                ..Evidence::default()
            },
        );
    }
    if evidence.source_empty && evidence.examined > 0 {
        return Gate::Appended(
            contradictory_evidence_violation(evidence.examined, count, Flag::SourceEmpty),
            Evidence::examined(evidence.examined),
        );
    }
    if count > 0 || evidence.examined > 0 {
        return Gate::Kept;
    }
    if evidence.source_empty {
        return Gate::Appended(
            source_empty_violation(),
            Evidence {
                examined: evidence.examined,
                source_empty: true,
                declared_empty: evidence.declared_empty,
                not_run: evidence.not_run,
                dead_glob: evidence.dead_glob.clone(),
                ..Evidence::default()
            },
        );
    }
    if evidence.declared_empty || evidence.not_run {
        return Gate::Kept;
    }
    Gate::Replaced(
        pass_without_evidence_violation(),
        Evidence::examined(evidence.examined),
    )
}

fn emit(
    session: &mut Session,
    violations: &[Violation],
    format: OutputFormat,
    reason: Option<&str>,
    examined: Option<i64>,
    writer: Option<&dyn MemberWriter>,
) {
    let shown: Vec<Shown<'_>> = violations.iter().map(Shown::Found).collect();
    emit_shown(session, &shown, format, reason, examined, writer);
}

/// `reportViolations`' write of the gated findings, each read where it lies (finding 6184): the
/// report as `format` makes it, one write.
pub fn emit_shown(
    session: &mut Session,
    shown: &[Shown<'_>],
    format: OutputFormat,
    reason: Option<&str>,
    examined: Option<i64>,
    writer: Option<&dyn MemberWriter>,
) {
    session.violations_written += shown.len();
    // What writing a member the host holds threw is kept, and nothing is written (finding 5759).
    session.before_report_of(shown, writer);
    match format {
        OutputFormat::Json => {
            let made = format_shown_json(
                shown,
                reason,
                examined,
                Beside {
                    suppressed: session.comment_suppressions(),
                    notes: session.notes(),
                    ..Beside::default()
                },
                writer,
            );
            session.write_made(made, |s, text| s.write_stdout_owned(text + "\n"));
        }
        OutputFormat::Github => {
            let made = format_shown_github_of(session, shown, "error", writer);
            session.write_made(made, |s, text| s.write_stdout_owned(text + "\n"));
        }
        OutputFormat::Terminal => {
            let made = format_shown(
                shown.iter().copied(),
                shown.len(),
                reason,
                &FormatOptions::in_folder(&session.cwd.clone(), session.color, writer),
            );
            // `process.stderr.write(text + '\n')`: one write
            session.write_made(made, |s, text| s.write_stderr_owned(text + "\n"));
        }
    }
}

/// `reportViolations`: gate, write, and throw only for the emitter's own findings.
pub fn report_violations(
    session: &mut Session,
    result: CollectResult,
    format: OutputFormat,
    reason: Option<&str>,
) -> Result<CollectResult, RuleError> {
    report_violations_with(session, result, format, reason, None)
}

/// [`report_violations`], each member the host holds written by `writer` where the report reads
/// it (finding 5758).
pub fn report_violations_with(
    session: &mut Session,
    result: CollectResult,
    format: OutputFormat,
    reason: Option<&str>,
    writer: Option<&dyn MemberWriter>,
) -> Result<CollectResult, RuleError> {
    let gated = with_evidence_gate_in(result, &session.words);
    if gated.is_empty() {
        return Ok(gated);
    }
    emit(
        session,
        &gated.violations,
        format,
        reason,
        gated.evidence.as_ref().map(|e| e.examined),
        writer,
    );
    if gated
        .violations
        .iter()
        .any(|v| v.bypass_filters && is_emitter_finding(v))
    {
        return Err(RuleError {
            violations: gated.violations,
            reason: reason.map(str::to_string),
            evidence: gated.evidence.map(Box::new),
        });
    }
    Ok(gated)
}

/// `PresetReportOptions`
pub struct PresetReportOptions<'a> {
    pub report: ReportMode,
    pub expect_empty: bool,
    pub format: OutputFormat,
    pub reason: Option<&'a str>,
}

impl Default for PresetReportOptions<'_> {
    fn default() -> Self {
        Self {
            report: ReportMode::Throw,
            expect_empty: false,
            format: OutputFormat::Terminal,
            reason: None,
        }
    }
}

/// `finishPreset`: what a preset, or a command that owns its reporting (`report: 'return'`,
/// ADR-008), does with a receipt.
pub fn finish_preset(
    session: &mut Session,
    result: CollectResult,
    options: &PresetReportOptions,
) -> Result<CollectResult, RuleError> {
    finish_preset_with(session, result, options, None)
}

/// [`finish_preset`], each member the host holds written by `writer` where the report reads it
/// (finding 5758).
pub fn finish_preset_with(
    session: &mut Session,
    result: CollectResult,
    options: &PresetReportOptions,
    writer: Option<&dyn MemberWriter>,
) -> Result<CollectResult, RuleError> {
    // A waiver that one of the preset's rules spent is in use, whatever another of its id found under it (ADR-028).
    let result = CollectResult {
        violations: crate::filters::without_waivers_in_use(session, result.violations),
        ..result
    };
    let declared = match &result.evidence {
        Some(evidence) if options.expect_empty && !evidence.declared_empty => CollectResult::new(
            result.violations.clone(),
            Evidence {
                examined: evidence.examined,
                source_empty: evidence.source_empty,
                dead_glob: evidence.dead_glob.clone(),
                declared_empty: true,
                declared_missing: evidence.declared_missing.clone(),
                looked: evidence.looked.clone(),
                ..Evidence::default()
            },
        ),
        _ => result,
    };
    let gated = with_evidence_gate_in(declared, &session.words);
    if options.report == ReportMode::Return {
        return Ok(gated);
    }
    if !gated.is_empty() {
        emit(
            session,
            &gated.violations,
            options.format,
            options.reason,
            gated.evidence.as_ref().map(|e| e.examined),
            writer,
        );
    }
    let reason = options.reason.map(str::to_string);
    if options.report == ReportMode::Throw && !gated.is_empty() {
        return Err(RuleError {
            violations: gated.violations,
            reason,
            evidence: gated.evidence.map(Box::new),
        });
    }
    let escalated: Vec<Violation> = gated
        .violations
        .iter()
        .filter(|v| severity_for(v, Severity::Warn) == Severity::Error)
        .cloned()
        .collect();
    if !escalated.is_empty() {
        return Err(RuleError {
            violations: escalated,
            reason,
            evidence: None,
        });
    }
    Ok(gated)
}

/// `writeReport` (each dialect's `execute-rule.ts`): the one report a run writes. JSON always
/// prints a document; the other formats print nothing for no violations.
pub fn write_report(
    session: &mut Session,
    violations: &[Violation],
    format: OutputFormat,
    reason: Option<&str>,
    untested: &[EdgeCoverage],
) {
    write_report_with(session, violations, format, reason, untested, None);
}

/// [`write_report`], each member the host holds written by `writer` where the report reads it
/// (finding 5758): a run's report over the findings its rule files handed over (finding 5956).
pub fn write_report_with(
    session: &mut Session,
    violations: &[Violation],
    format: OutputFormat,
    reason: Option<&str>,
    untested: &[EdgeCoverage],
    writer: Option<&dyn MemberWriter>,
) {
    session.violations_written += violations.len();
    session.before_report(violations, writer);
    match format {
        OutputFormat::Json => {
            let made = format_violations_json(
                violations,
                reason,
                None,
                Beside {
                    untested,
                    suppressed: session.comment_suppressions(),
                    notes: session.notes(),
                },
                writer,
            );
            session.write_made(made, |s, text| {
                let text = s.json_report(text);
                s.write_stdout(&format!("{text}\n"));
            });
        }
        _ if violations.is_empty() => {}
        OutputFormat::Github => {
            let errors: Vec<Violation> = violations
                .iter()
                .filter(|v| v.is_error())
                .cloned()
                .collect();
            let warnings: Vec<Violation> = violations
                .iter()
                .filter(|v| v.severity == Some(Severity::Warn))
                .cloned()
                .collect();
            let made = [(errors, "error"), (warnings, "warning")]
                .iter()
                .filter(|(list, _)| !list.is_empty())
                .map(|(list, severity)| {
                    let shown: Vec<Shown<'_>> = list.iter().map(Shown::Found).collect();
                    format_shown_github_of(session, &shown, severity, writer)
                })
                .collect::<Result<Vec<_>, _>>();
            session.write_made(made, |s, parts| {
                s.write_stdout(&format!("{}\n", parts.join("\n")));
            });
        }
        OutputFormat::Terminal => {
            let made = format_violations(
                violations,
                reason,
                &FormatOptions::in_folder(&session.cwd.clone(), session.color, writer),
            );
            session.write_made(made, |s, text| s.write_stderr(&text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn eess() -> Value {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/report.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        // A host's working folder is absolute; one written relative is read from itself and every
        // file written from it climbs (`../../../../../src/none.ts`, finding 6134).
        assert!(
            doc["cwd"].as_str().is_some_and(|cwd| cwd.starts_with('/')),
            "the recorded working folder {} is not absolute",
            doc["cwd"]
        );
        doc
    }

    fn listed(violations: &[Violation]) -> Value {
        violations
            .iter()
            .map(crate::violation::host_entries)
            .collect()
    }

    fn evidence(evidence: Option<&Evidence>) -> Value {
        evidence.map_or(Value::Null, |e| serde_json::to_value(e).unwrap())
    }

    fn format(v: &Value) -> OutputFormat {
        match v.as_str() {
            None | Some("terminal") => OutputFormat::Terminal,
            Some("json") => OutputFormat::Json,
            Some("github") => OutputFormat::Github,
            Some(other) => panic!("no format {other}"),
        }
    }

    /// What a call answered, as the recorder writes eess's: its value or what it threw, each write
    /// in order, and how many violations it counted as written.
    fn answer(
        session: &mut Session,
        outcome: Option<Result<CollectResult, RuleError>>,
        written0: usize,
    ) -> Value {
        let (value, thrown) = match outcome {
            None => (Value::Null, Value::Null),
            Some(Ok(r)) => (
                json!({ "violations": listed(&r.violations), "evidence": evidence(r.evidence.as_ref()) }),
                Value::Null,
            ),
            Some(Err(e)) => (
                Value::Null,
                json!({ "name": "ArchRuleError", "message": e.message(), "violations": listed(&e.violations), "evidence": evidence(e.evidence.as_deref()) }),
            ),
        };
        let writes: Vec<Value> = session
            .writes_in_order()
            .iter()
            .map(|(stream, text)| json!([stream, text]))
            .collect();
        json!({ "value": value, "thrown": thrown, "writes": writes, "counted": session.violations_written - written0 })
    }

    /// The gate's own finding is said as the session's rules are written (plan 0686, task 43): what a Python host reads of an
    /// expired declaration offers no remedy of TypeScript's, and what a TypeScript host reads is what it read.
    #[test]
    fn the_gates_finding_is_said_in_the_sessions_words() {
        let expired = || {
            let evidence = Evidence {
                declared_empty: true,
                ..Evidence::examined(1)
            };
            CollectResult::new(Vec::new(), evidence)
        };
        let host =
            serde_json::json!({ "language": "python", "spelling": { "excluding": "excluding" } });
        let words = crate::words::Words::of_host(Some(&host))
            .unwrap()
            .commenting("#");
        let fix_of = |words: &crate::words::Words| {
            let mut session = Session::new("/r");
            session.words = words.clone();
            let reported = report_violations(&mut session, expired(), OutputFormat::Terminal, None);
            let preset = finish_preset(&mut session, expired(), &PresetReportOptions::default());
            let fixes =
                [reported, preset].map(|threw| threw.unwrap_err().violations[0].suggestion.clone());
            assert_eq!(fixes[0], fixes[1]);
            fixes[0].clone().unwrap_or_default()
        };
        let python = fix_of(&words);
        assert!(python.ends_with(&words.unsuppressable()), "{python}");
        assert!(
            !python.contains("//") && !python.contains("asSeverity"),
            "{python}"
        );
        assert_eq!(
            fix_of(&crate::words::TYPESCRIPT),
            expired_declaration_violation(1)
                .suggestion
                .unwrap_or_default()
        );
    }

    /// A preset's end sees its rules together (ADR-028): a waiver that one of them spent is no finding of another that
    /// shares its id, and the preset passes on what it examined; one that none spent fails it, once.
    #[test]
    fn a_preset_folds_a_waiver_that_another_of_its_rules_spent() {
        let comment = crate::exclusion_comments::ExclusionComment {
            rule_id: "preset/r".into(),
            reason: "the other half's".into(),
            file: "/r/shared.ts".into(),
            line: 3,
            is_block: false,
            end_line: None,
        };
        let receipt = || {
            let ctx = crate::filters::RuleContext::default();
            let stale = || {
                crate::filters::stale_waiver_violation((&comment, &[]), "/r/shared.ts", true, &ctx)
            };
            CollectResult::new(vec![stale(), stale()], Evidence::examined(2))
        };
        let mut session = Session::new("/r");
        session.record_comment_suppression("preset/r", "/r/shared.ts");
        session.spent_by(vec![("preset/r".into(), 3)]);
        let options = PresetReportOptions::default();
        let passed = finish_preset(&mut session, receipt(), &options).unwrap();
        assert!(passed.is_empty() && passed.evidence.unwrap().examined == 2);
        let failed = finish_preset(&mut Session::new("/r"), receipt(), &options).unwrap_err();
        assert_eq!(failed.violations.len(), 1, "{:?}", failed.violations);
    }

    /// The same of an entry of `.excluding()` that another of its rules used, and of what its warning rule writes.
    #[test]
    fn a_preset_folds_an_entry_of_a_list_that_another_of_its_rules_used() {
        let ctx = crate::filters::RuleContext {
            id: Some("preset/r".into()),
            exclusions: vec![crate::filters::Exclusion::Text("gone".into())],
            ..Default::default()
        };
        let unused = || crate::filters::unused_exclusion_violation(&ctx, None, None, 0);
        let receipt = || CollectResult::new(vec![unused(), unused()], Evidence::examined(2));
        let options = PresetReportOptions::default();
        let mut session = Session::new("/r");
        session.exclusion_used("preset/r", "'gone'");
        assert!(
            finish_preset(&mut session, receipt(), &options)
                .unwrap()
                .is_empty()
        );
        let failed = finish_preset(&mut Session::new("/r"), receipt(), &options).unwrap_err();
        assert_eq!(failed.violations.len(), 1, "{:?}", failed.violations);
        assert_eq!(warned_written(&[unused()]), []);
        assert_eq!(warned_kept(&[unused()]), [0]);
    }

    /// What a preset's warning rule writes leaves out a waiver that waives nothing, which the preset's end says where no rule
    /// used it (ADR-028 clause 7); it is kept, as each configuration finding is, and every other finding is written.
    #[test]
    fn a_warning_rule_writes_no_waiver_that_waives_nothing_and_keeps_it() {
        let comment = crate::exclusion_comments::ExclusionComment {
            rule_id: "r".into(),
            reason: "why".into(),
            file: "/r/a.ts".into(),
            line: 3,
            is_block: false,
            end_line: None,
        };
        let ctx = crate::filters::RuleContext::default();
        let stale = crate::filters::stale_waiver_violation((&comment, &[]), "/r/a.ts", true, &ctx);
        let cause = Violation {
            bypass_filters: true,
            message: "the selector matched nothing".into(),
            ..Violation::default()
        };
        let found = [Violation::default(), stale, cause.clone()];
        let written = warned_written(&found);
        assert_eq!(written, [Violation::default(), cause]);
        assert_eq!(warned_kept(&found), [1, 2]);
    }

    /// What a verdict over nothing is told to do has each host's own names (plan 0686, task 114): no Python author has a
    /// `collectResult` to declare it on, or a tsconfig that could not be read.
    #[test]
    fn a_verdict_over_nothing_is_told_what_to_do_in_the_sessions_words() {
        let host = serde_json::json!({ "language": "python", "spelling": { "expectEmpty": "expect_empty" } });
        let python = crate::words::Words::of_host(Some(&host)).unwrap();
        let said = |words: &crate::words::Words, evidence: Evidence| {
            let gated = with_evidence_gate_in(CollectResult::new(Vec::new(), evidence), words);
            let [only] = gated.violations.as_slice() else {
                panic!("not one finding: {:?}", gated.violations);
            };
            let fix = format!("{} {}", only.message, words.unsuppressable());
            assert_eq!(only.suggestion.as_deref(), Some(fix.as_str()));
            only.message.clone()
        };
        let nothing = || Evidence::examined(0);
        let unread = || Evidence {
            source_empty: true,
            ..Evidence::examined(0)
        };
        for (evidence, theirs, ours) in [
            (
                nothing(),
                "collectResult(",
                "expect_empty=True where it is called, or .expect_empty() on a rule",
            ),
            (unread(), "tsconfig", "roots that hold no file"),
        ] {
            let typescript = said(&crate::words::TYPESCRIPT, evidence.clone());
            assert!(typescript.contains(theirs), "{typescript}");
            let python = said(&python, evidence);
            assert!(
                python.contains(ours) && !python.contains(theirs),
                "{python}"
            );
        }
        assert_eq!(
            said(&crate::words::TYPESCRIPT, nothing()),
            pass_without_evidence_violation().message
        );
        assert_eq!(
            said(&crate::words::TYPESCRIPT, unread()),
            source_empty_violation().message
        );
    }

    /// eess's answers (`tests/eess_pool/record.mjs`) for `withEvidenceGate` through `finishPreset`
    /// (every receipt returned, with and without `expectEmpty`; some thrown, warned and written in
    /// each format) and `reportViolations`: what each returned or threw, wrote and counted.
    #[test]
    fn the_gate_and_its_terminals_answer_as_eess_does() {
        let doc = eess();
        let lists: &Value = &json!({
            "none": [], "error": ["error"], "warn": ["warn"], "both": ["error", "warn"], "config": ["config"],
        });
        let finding = |name: &str| -> Violation {
            let base = Violation {
                rule: "demo rule".into(),
                element: "a".into(),
                file: "src/none.ts".into(),
                line: 3,
                message: "a is wrong".into(),
                ..Violation::default()
            };
            match name {
                "error" => base,
                "warn" => Violation {
                    element: "w".into(),
                    message: "w is a warning".into(),
                    severity: Some(Severity::Warn),
                    ..base
                },
                _ => Violation {
                    rule: "demo rule".into(),
                    element: "demo rule".into(),
                    file: String::new(),
                    line: 0,
                    message: "the rule selects nothing it can read".into(),
                    severity: Some(Severity::Error),
                    bypass_filters: true,
                    ..Violation::default()
                },
            }
        };
        let cases = doc["gate"].as_array().unwrap();
        assert_eq!(cases.len(), 80);
        for case in cases {
            let (list, ev) = (&case["receipt"][0], &case["receipt"][1]);
            let violations: Vec<Violation> = lists[list.as_str().unwrap()]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| finding(n.as_str().unwrap()))
                .collect();
            let receipt = if ev.is_null() {
                CollectResult::bare(violations)
            } else {
                CollectResult::new(violations, serde_json::from_value(ev.clone()).unwrap())
            };
            let options = &case["options"];
            let mut session = Session::new(doc["cwd"].as_str().unwrap());
            let outcome = if case["call"] == "finishPreset" {
                let report = match options["report"].as_str() {
                    Some("return") => ReportMode::Return,
                    Some("warn") => ReportMode::Warn,
                    _ => ReportMode::Throw,
                };
                finish_preset(
                    &mut session,
                    receipt,
                    &PresetReportOptions {
                        report,
                        expect_empty: options["expectEmpty"] == true,
                        format: format(&options["format"]),
                        reason: options["reason"].as_str(),
                    },
                )
            } else {
                report_violations(
                    &mut session,
                    receipt,
                    format(&options["format"]),
                    options["reason"].as_str(),
                )
            };
            let mut eess = case["answer"].clone();
            eess["counted"] = eess["counted"][0].clone();
            assert_eq!(answer(&mut session, Some(outcome), 0), eess, "{case}");
        }
    }

    /// eess-ts's `writeReport`, each format, for no findings, an error, a warning and both, with and
    /// without an untested allowlist rule in JSON.
    #[test]
    fn a_report_is_written_as_eess_ts_writes_it() {
        let doc = eess();
        let error = Violation {
            rule: "demo rule".into(),
            element: "a".into(),
            file: "src/none.ts".into(),
            line: 3,
            message: "a is wrong".into(),
            ..Violation::default()
        };
        let warn = Violation {
            element: "w".into(),
            message: "w is a warning".into(),
            severity: Some(Severity::Warn),
            ..error.clone()
        };
        let cases = doc["written"].as_array().unwrap();
        assert_eq!(cases.len(), 16);
        for case in cases {
            let violations = match case["list"].as_str().unwrap() {
                "none" => vec![],
                "error" => vec![error.clone()],
                "warn" => vec![warn.clone()],
                _ => vec![error.clone(), warn.clone()],
            };
            let untested: Vec<EdgeCoverage> = case["untested"]
                .as_array()
                .unwrap()
                .iter()
                .map(crate::session::edge_coverage_of)
                .collect();
            let mut session = Session::new(doc["cwd"].as_str().unwrap());
            session.violations_written = 5;
            write_report(
                &mut session,
                &violations,
                format(&case["format"]),
                Some("kept small"),
                &untested,
            );
            let mut eess = case["answer"].clone();
            eess["counted"] = eess["counted"][1].clone();
            assert_eq!(answer(&mut session, None, 5), eess, "{case}");
        }
    }

    /// A `--format` value: the three formats by name, `auto` as the environment decides it, and
    /// nothing else.
    #[test]
    fn a_format_is_read_by_its_name() {
        let plain = crate::Invocation::at("/r");
        // The variables given whole, as a run is made: the engines name the one they read
        // (eess-seam's `env_read` test, finding 5111).
        let actions = crate::Invocation {
            env: [("GITHUB_ACTIONS".to_string(), "true".to_string())].into(),
            ..crate::Invocation::at("/r")
        };
        for (text, run, format) in [
            ("terminal", &actions, Some(OutputFormat::Terminal)),
            ("json", &plain, Some(OutputFormat::Json)),
            ("github", &plain, Some(OutputFormat::Github)),
            ("auto", &plain, Some(OutputFormat::Terminal)),
            ("auto", &actions, Some(OutputFormat::Github)),
            ("Json", &plain, None),
            ("", &plain, None),
        ] {
            assert_eq!(OutputFormat::parse(text, run), format, "{text}");
        }
    }

    /// A host that writes each member it holds as `<how> <held> <n>`, `n` counting its writes, and
    /// throws writing the member `held` 9.
    struct Counting(std::cell::RefCell<Vec<String>>);

    impl crate::violation::MemberWriter for Counting {
        fn text(
            &self,
            held: u64,
            how: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            if held == 9 {
                return Err(crate::violation::Thrown {
                    name: "TypeError".into(),
                    message: "Cannot convert a Symbol value to a string".into(),
                });
            }
            let mut asked = self.0.borrow_mut();
            asked.push(format!("{} {held}", how.name()));
            Ok(format!("{} {held} {}", how.name(), asked.len()))
        }
        fn json(&self, held: u64, key: &str) -> Result<Option<Value>, crate::violation::Thrown> {
            self.0.borrow_mut().push(format!("json {held} {key}"));
            Ok((held != 1).then(|| json!(format!("json {held}"))))
        }
        fn before(&self, writes: &[(&'static str, &str)]) {
            self.0.borrow_mut().push(format!("before {}", writes.len()));
        }
    }

    /// A cause's finding whose members `held` names the host holds, by their places.
    fn holding(held: &[(&'static str, u64)]) -> Violation {
        let member = |at: u64| crate::violation::WrittenMember {
            text: Ok(String::new()),
            json: Ok(None),
            held: Some(at),
            lookup: None,
            disk: false,
            falsy: false,
            refused: None,
        };
        Violation {
            rule: "r".into(),
            element: "e".into(),
            file: "docs/a.md".into(),
            line: 3,
            message: "m".into(),
            suggestion: Some("Fix it".into()),
            bypass_filters: true,
            written: Some(std::sync::Arc::new(crate::violation::Written {
                members: held.iter().map(|(k, at)| (*k, member(*at))).collect(),
            })),
            ..Violation::default()
        }
    }

    /// Finding 5758: each format asks the host for a member it holds where stock's reads it, once
    /// per read, in its order; JSON leaves out one whose `toJSON` gives nothing.
    #[test]
    fn a_report_asks_the_host_for_each_member_it_holds_where_it_reads_it() {
        let v = holding(&[("element", 0), ("line", 1), ("message", 2)]);
        let report = |format: OutputFormat| {
            let host = Counting(std::cell::RefCell::new(Vec::new()));
            let mut session = Session::new("/");
            session.write_stderr("a notice");
            let result = CollectResult::new(vec![v.clone()], Evidence::examined(0));
            let _ = report_violations_with(&mut session, result, format, None, Some(&host));
            (
                host.0.into_inner(),
                session
                    .writes_in_order()
                    .iter()
                    .map(|(_, t)| t.to_string())
                    .collect::<Vec<_>>(),
            )
        };
        let (asked, writes) = report(OutputFormat::Terminal);
        assert_eq!(asked, ["before 1", "text 2", "string 1", "text 0"]);
        assert!(
            writes[1].contains("  text 2 2\n  docs/a.md:string 1 3 — text 0 4"),
            "{writes:?}"
        );
        let (asked, writes) = report(OutputFormat::Github);
        assert_eq!(asked, ["before 1", "text 2", "concat 2", "string 1"]);
        assert!(writes[1].contains(",line=string 1 4,"), "{writes:?}");
        assert!(
            writes[1].contains("::concat 2 3. Fix: Fix it"),
            "{writes:?}"
        );
        let (asked, writes) = report(OutputFormat::Json);
        assert_eq!(
            asked,
            [
                "before 1",
                "json 0 element",
                "json 1 line",
                "json 2 message"
            ]
        );
        assert!(writes[1].contains("\"element\": \"json 0\""), "{writes:?}");
        assert!(!writes[1].contains("\"line\""), "{writes:?}");
    }

    /// Finding 5759: what writing a member throws ends the report there, written nothing, and the
    /// session keeps it for the host to throw after the writes made before.
    #[test]
    fn what_writing_a_member_throws_ends_the_report_and_is_kept() {
        let host = Counting(std::cell::RefCell::new(Vec::new()));
        let mut session = Session::new("/");
        session.write_stderr("a notice");
        let result = CollectResult::new(vec![holding(&[("element", 9)])], Evidence::examined(0));
        let _ = report_violations_with(
            &mut session,
            result,
            OutputFormat::Terminal,
            None,
            Some(&host),
        );
        assert_eq!(session.writes_in_order().len(), 1);
        let raised = session.take_raised().map(|t| t.to_string());
        assert_eq!(
            raised.as_deref(),
            Some("TypeError: Cannot convert a Symbol value to a string")
        );
        assert!(session.take_raised().is_none());
    }

    /// A `'warn'` rule's findings `dispatchRule` keeps, against stock's recorded answers
    /// (`cases/kernel/dispatchRule.json`, whose receipts are the test's own function and so not
    /// data): each receipt as `packages/core/tests/preset-dispatch.test.ts` writes it.
    #[test]
    fn a_warn_rule_keeps_what_stock_s_dispatch_rule_kept() {
        let doc: Value = serde_json::from_str(include_str!(
            "../../../conformance/cases/kernel/dispatchRule.json"
        ))
        .unwrap();
        let ordinary =
            json!({ "rule": "r", "element": "e", "file": "f.ts", "line": 1, "message": "m" });
        let config = json!({ "rule": "r", "element": "e", "file": "", "line": 0, "message": "m", "bypassFilters": true });
        let mixed = [
            json!({ "rule": "r", "element": "ordinary", "file": "f.ts", "line": 1, "message": "m" }),
            json!({ "rule": "r", "element": "config", "file": "", "line": 0, "message": "m", "bypassFilters": true }),
        ];
        let receipts = [
            ("6e85023b461a", vec![ordinary]),
            ("8a0cdd068d44", vec![config]),
            ("438c7becb1d7", mixed.to_vec()),
        ];
        for (key, receipt) in receipts {
            let case = doc["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["key"] == key)
                .unwrap();
            assert_eq!(case["input"][2], "warn", "{key}");
            let stock = case["output"]["$array"].as_array().unwrap();
            let found: Vec<Violation> = receipt
                .iter()
                .map(|v| serde_json::from_value(v.clone()).unwrap())
                .collect();
            let kept: Vec<&Value> = warned_kept(&found)
                .into_iter()
                .map(|i| &receipt[i])
                .collect();
            assert_eq!(kept, stock.iter().collect::<Vec<_>>(), "{key}");
        }
    }

    /// How much each rule looked at (plan 1285) stands on the receipt as what it declares missing does: merged, over a source that
    /// loaded nothing, found empty, or declared empty by the preset's caller; and the run that gates it says so.
    #[test]
    fn how_much_each_rule_looked_at_stands_on_the_receipt_whatever_becomes_of_it() {
        use crate::collect_result::{Each, merge_collect_results, with_source_empty};
        let part = |id: &str, examined: i64| {
            let looked = crate::notes::Looked {
                rule: "modules should not import".into(),
                id: Some(id.to_owned()),
                examined: examined.unsigned_abs(),
                of: Some(9),
                unit: "modules".to_owned(),
                project: None,
                declared_missing: std::collections::BTreeMap::new(),
            };
            let evidence = Evidence {
                examined,
                looked: Each::of(vec![looked]),
                ..Evidence::default()
            };
            CollectResult::new(Vec::new(), evidence)
        };
        let stands = |result: &CollectResult| -> Vec<(String, u64)> {
            let evidence = result.evidence.as_ref();
            let looked = evidence.and_then(|evidence| evidence.looked.as_ref());
            let rules = looked.unwrap().rules();
            rules
                .map(|one| (one.id.clone().unwrap(), one.examined))
                .collect()
        };
        let of = |id: &str, examined: u64| (id.to_owned(), examined);
        // Dialects that say nothing of it leave none.
        let plain = CollectResult::new(Vec::new(), Evidence::examined(1));
        let merged = merge_collect_results(&[plain.clone(), plain]);
        assert!(merged.evidence.unwrap().looked.is_none());
        // A preset's rules in one receipt, each with its own number, though one of them is a finding.
        let merged = merge_collect_results(&[part("a", 2), part("b", 0)]);
        assert_eq!(
            (merged.violations.len(), stands(&merged)),
            (1, vec![of("a", 2), of("b", 0)])
        );
        for examined in [0, 2] {
            let loaded_nothing = with_source_empty(true, part("a", examined));
            assert_eq!(stands(&loaded_nothing), [of("a", examined.unsigned_abs())]);
        }
        let gated = with_evidence_gate(part("a", 0));
        assert_eq!(
            (gated.violations.len(), stands(&gated)),
            (1, vec![of("a", 0)])
        );
        let mut session = Session::new(String::new());
        let options = PresetReportOptions {
            report: ReportMode::Return,
            expect_empty: true,
            ..PresetReportOptions::default()
        };
        let declared = finish_preset(&mut session, part("a", 0), &options).unwrap();
        assert_eq!(
            (declared.violations.len(), stands(&declared)),
            (0, vec![of("a", 0)])
        );
        assert!(session.notes().is_empty(), "only a run says it");
        crate::cli::gate(&mut session, merged);
        assert_eq!(
            crate::notes::said(session.notes())[0].whole(),
            "what each rule looked at: none of 9 modules: `b`; 2 of 9 modules: `a`"
        );
    }

    /// What rules declare missing (plan 1248) stands on the receipt whatever becomes of it: merged, found empty, or declared empty
    /// by the preset's caller; and the run that gates it says so.
    #[test]
    fn what_is_declared_missing_stands_on_the_receipt_whatever_becomes_of_it() {
        let part = |examined: i64, missing: &str| {
            let declares = crate::missing::Declares {
                rule: "modules should not import".into(),
                rule_id: None,
                examined,
                missing: vec![missing.to_owned()],
            };
            let evidence = Evidence {
                examined,
                declared_missing: crate::missing::Declared::of(vec![declares]),
                ..Evidence::default()
            };
            CollectResult::new(Vec::new(), evidence)
        };
        let stands = |result: &CollectResult| -> Vec<String> {
            let evidence = result.evidence.as_ref();
            let declared = evidence.and_then(|evidence| evidence.declared_missing.as_ref());
            let rules = declared.unwrap().rules();
            rules.flat_map(|rule| rule.missing.clone()).collect()
        };
        let both = ["src/v1/**", "src/v0/**"];
        // Rules that declare nothing say nothing of it, one or several.
        let plain = CollectResult::new(Vec::new(), Evidence::default());
        let merged = crate::collect_result::merge_collect_results(&[plain.clone(), plain]);
        assert!(merged.evidence.unwrap().declared_missing.is_none());
        // One member that examined nothing has a finding; what each declares is said all the same.
        let merged =
            crate::collect_result::merge_collect_results(&[part(2, both[0]), part(0, both[1])]);
        assert_eq!(
            (merged.violations.len(), stands(&merged)),
            (1, both.map(str::to_owned).to_vec())
        );
        let mut session = Session::new(String::new());
        assert_eq!(stands(&crate::cli::gate(&mut session, merged)), both);
        assert!(crate::notes::said(session.notes())[0].text.ends_with(
            "`src/v1/**` (`modules should not import`); `src/v0/**` (`modules should not import`)"
        ));
        let gated = with_evidence_gate(part(0, both[0]));
        assert_eq!(
            (gated.violations.len(), stands(&gated)),
            (1, vec![both[0].to_owned()])
        );
        let options = PresetReportOptions {
            report: ReportMode::Return,
            expect_empty: true,
            ..PresetReportOptions::default()
        };
        let declared = finish_preset(&mut session, part(0, both[0]), &options).unwrap();
        assert_eq!(
            (declared.violations.len(), stands(&declared)),
            (0, vec![both[0].to_owned()])
        );
    }
}
