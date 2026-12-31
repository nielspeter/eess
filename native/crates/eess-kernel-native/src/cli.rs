//! The `check`, `check --fix` and `baseline` commands every dialect's CLI has (`packages/ts/src/cli/commands`,
//! with `rule-file-findings.ts`): collect each builder's receipt, gate it, filter, report once,
//! say what was checked, and exit on the errors. The dialect supplies its name and the receipts.
use crate::apply_fixes::{Fix, FsError, apply_fixes_in};
use crate::baseline::dialect::{
    Baseline, Draft, GenerateError, Identity, draft, format_baseline_delta,
};
use crate::collect_result::{CollectResult, Each, Evidence};
use crate::dedupe::dedupe_config_findings;
use crate::diff_aware::{DiffFilter, diff_aware};
use crate::emitter::is_emitter_finding;
use crate::notes::Note;
use crate::report::{
    OutputFormat, PresetReportOptions, ReportMode, finish_preset, report_violations_with,
    write_report_with,
};
use crate::rule_file::Command;
pub use crate::rule_file::attribute_to_rule_file;
use crate::session::{Session, suppression_notice};
use crate::violation::{MemberWriter, Thrown, Violation};
use std::collections::{BTreeSet, HashSet};

/// `finishPreset(receipt, { report: 'return' })`: the evidence gate, what a run that reports itself
/// (ADR-008) does with a receipt before it filters (`checkAll`'s merged one).
///
/// What the receipt's rules declare missing, and how much each looked at, the run says at its end, with what else its verdict
/// rests on.
pub fn gate(session: &mut Session, receipt: CollectResult) -> CollectResult {
    let evidence = receipt.evidence.as_ref();
    let declared = evidence.and_then(|evidence| evidence.declared_missing.as_deref());
    let looked = evidence.and_then(|evidence| evidence.looked.as_deref());
    let looked: Vec<_> = looked.into_iter().flat_map(Each::rules).collect();
    for declares in declared.into_iter().flat_map(Each::rules) {
        // A rule has one entry in a report for a program, and that of how much it looked at holds what it declares.
        let has_one =
            (looked.iter()).any(|one| one.id == declares.rule_id && one.rule == declares.rule);
        session.note(if has_one {
            Note::together(declares)
        } else {
            Note::declares(declares.clone())
        });
    }
    for one in looked {
        session.note(Note::looked(one.clone()));
    }
    let options = PresetReportOptions {
        report: ReportMode::Return,
        ..PresetReportOptions::default()
    };
    #[expect(
        clippy::expect_used,
        reason = "finish_preset errs only in ReportMode::Throw; this is ReportMode::Return"
    )]
    let gated = finish_preset(session, receipt, &options).expect("report: 'return' never throws");
    gated
}

/// Of a run that says how much each rule looked at (`says`), whether this one does not say it, which is counted; of the replay of a
/// recorded run, which says none of it, what this one says is taken off its receipt.
fn count_silent(session: &mut Session, receipt: &mut CollectResult, says: bool) {
    let evidence = receipt.evidence.as_mut();
    let looked = evidence.map(|evidence| &mut evidence.looked);
    if says {
        if !matches!(looked, Some(Some(_))) {
            session.note(Note::silent());
        }
    } else if let Some(looked) = looked {
        *looked = None;
    }
}

/// What a `check` run collected over its rule files ([`collect`]).
pub struct Collected {
    pub violations: Vec<Violation>,
    /// The rule files found.
    pub files: usize,
    /// The rules they contributed.
    pub rules: usize,
    /// The rules that failed, a rule file that failed to load or contributed none counted as one.
    pub failed_rules: usize,
    /// Where in `violations` each rule's own findings lie, of each rule that has any: what a
    /// filter may take whole ([`Summary::rule_spans`]).
    pub rule_spans: Vec<std::ops::Range<usize>>,
}

/// A `check` run's loop over the rule files as it found them (`runCheckInner`): each builder's
/// receipt gated and located at its rule file, a rule file that contributed no rules a finding,
/// and the rules counted, as [`Check::found`] collects them.
pub fn collect(session: &mut Session, tool: &str, files: Vec<(String, RuleFile)>) -> Collected {
    let mut check = Check::unfiltered(tool, OutputFormat::Terminal);
    for (file, found) in files {
        check.found(session, &file, found);
    }
    Collected {
        violations: check.collected,
        files: check.files,
        rules: check.rule_count,
        failed_rules: check.failed_rules,
        rule_spans: check.rule_spans,
    }
}

/// Who says a rule file's findings in this run: the command, in the words of the host whose rule
/// files it reads (the request's `host`, which the session holds).
fn said<'a>(tool: &'a str, session: &Session) -> Command<'a> {
    Command {
        tool,
        language: session.words.language(),
    }
}

/// The gate both commands run on one builder's receipt, and the attribution that follows it.
fn gated(session: &mut Session, receipt: CollectResult, file: &str) -> Vec<Violation> {
    attribute_to_rule_file(gate(session, receipt).violations, file)
}

/// `ms < 1000 ? '<ms>ms' : '<s.ss>s'`
pub fn elapsed(ms: u128) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.2}s", ms as f64 / 1000.0)
    }
}

/// One rule file as a command found it.
pub enum RuleFile {
    /// It loaded: each builder run to its receipt, or, when running it threw, the findings the
    /// dialect made of what it threw (`failureOrViolations`).
    Loaded(Vec<Result<CollectResult, Vec<Violation>>>),
    /// Loading it threw: the findings the dialect made of that (`failureOrViolations`, and in
    /// `check` for a thrown terminal `ruleFileTruncated` after them).
    Failed(Vec<Violation>),
}

/// One `check` run (`runCheckInner`).
pub struct Check {
    tool: String,
    format: OutputFormat,
    baseline: Option<Baseline>,
    diff: Option<DiffFilter>,
    collected: Vec<Violation>,
    files: usize,
    rule_count: usize,
    failed_rules: usize,
    rule_spans: Vec<std::ops::Range<usize>>,
    /// Whether the run says how much each rule looked at (plan 1285): a command's does. One begun with [`Check::begin`] is the
    /// replay of a recorded run, whose oracle says nothing of it.
    says_looked: bool,
}

impl Check {
    /// Reads the baseline and asks git for the changed files, in that order, before any rule runs:
    /// what either has to say comes first on stderr.
    pub fn begin(
        session: &mut Session,
        tool: &str,
        format: OutputFormat,
        baseline: Option<&str>,
        changed: Option<&str>,
    ) -> Result<Self, String> {
        session.reset_edge_coverage();
        session.reset_comment_suppression();
        let baseline = baseline
            .map(|path| Baseline::load(session, tool, path).map_err(|e| e.to_string()))
            .transpose()?;
        let diff = changed.map(|base| diff_aware(session, base));
        Ok(Self {
            baseline,
            diff,
            says_looked: false,
            ..Self::unfiltered(tool, format)
        })
    }

    /// A check with no baseline and no diff, nothing found yet.
    fn unfiltered(tool: &str, format: OutputFormat) -> Self {
        Self {
            tool: tool.to_string(),
            format,
            baseline: None,
            diff: None,
            collected: Vec::new(),
            files: 0,
            rule_count: 0,
            failed_rules: 0,
            rule_spans: Vec::new(),
            says_looked: true,
        }
    }

    /// One rule file's builders, each already run to its receipt.
    pub fn rule_file(&mut self, session: &mut Session, file: &str, builders: Vec<CollectResult>) {
        self.found(
            session,
            file,
            RuleFile::Loaded(builders.into_iter().map(Ok).collect()),
        );
    }

    /// One rule file as it was found: loaded, its builders run (or thrown), or failed to load.
    pub fn found(&mut self, session: &mut Session, file: &str, found: RuleFile) {
        self.files += 1;
        let builders = match found {
            RuleFile::Failed(findings) => {
                self.collected.extend(findings);
                self.failed_rules += 1;
                return;
            }
            RuleFile::Loaded(builders) => builders,
        };
        if builders.is_empty() {
            self.collected
                .push(said(&self.tool, session).contributed_no_rules(file));
            self.failed_rules += 1;
        }
        self.rule_count += builders.len();
        for builder in builders {
            let found = match builder {
                Ok(mut receipt) => {
                    count_silent(session, &mut receipt, self.says_looked);
                    gated(session, receipt, file)
                }
                Err(thrown) => {
                    self.failed_rules += 1;
                    self.collected.extend(thrown);
                    continue;
                }
            };
            if !found.is_empty() {
                self.failed_rules += 1;
                let at = self.collected.len();
                self.rule_spans.push(at..at + found.len());
            }
            self.collected.extend(found);
        }
    }

    /// Filter, report, and say what was checked. Returns the process's exit code.
    pub fn finish(self, session: &mut Session, elapsed_ms: u128) -> i32 {
        let known = |list: Vec<Violation>| match &self.baseline {
            Some(baseline) => Ok(baseline.filter_new(list)),
            None => Ok(list),
        };
        let changed = |list: Vec<Violation>| match &self.diff {
            Some(diff) => diff.filter_to_changed(list),
            None => list,
        };
        let filters = RunFilters {
            known: self.baseline.as_ref().map(|_| &known as &dyn Fn(_) -> _),
            changed: self.diff.as_ref().map(|diff| RunChanged {
                filter: &changed,
                size: Some(diff.size()),
                base: Some(diff.base_branch.as_str()),
            }),
        };
        let ending = Ending::Command(Summary {
            tool: &self.tool,
            rules: self.rule_count,
            files: self.files,
            failed_rules: self.failed_rules,
            rule_spans: &self.rule_spans,
            elapsed_ms,
            says_held_back: false,
        });
        let finished = finish_run(
            session,
            self.collected,
            self.format,
            &filters,
            &ending,
            None,
        );
        i32::from(finished.errors > 0)
    }
}

/// A baseline's `filterNew` as a run calls it: what it keeps, or what writing a member the host
/// holds threw where the filter reads it.
pub type KnownFilter<'a> = dyn Fn(Vec<Violation>) -> Result<Vec<Violation>, Thrown> + 'a;

/// The filters a run's findings pass once the run has deduped them, in stock's order: the
/// baseline's `filterNew`, then the diff's `filterToChanged`.
pub struct RunFilters<'a> {
    pub known: Option<&'a KnownFilter<'a>>,
    pub changed: Option<RunChanged<'a>>,
}

/// The diff a run filters by: its `filterToChanged`, and what its notice says of it, the number of
/// changed files (`size`, `-1` where git could not say) and the branch it was diffed against.
pub struct RunChanged<'a> {
    pub filter: &'a dyn Fn(Vec<Violation>) -> Vec<Violation>,
    pub size: Option<i64>,
    pub base: Option<&'a str>,
}

/// What a command's summary line counts (`runCheckInner`): the rules the rule files contributed,
/// the rule files named, the rules that failed, and the time the run took.
pub struct Summary<'a> {
    pub tool: &'a str,
    pub rules: usize,
    pub files: usize,
    pub failed_rules: usize,
    /// Where in the run's findings each failed rule's own lie ([`Collected::rule_spans`]): a rule
    /// whose every finding the run's filters took is not failing, and is not counted as one (bug
    /// 1088). With none given the count is `failed_rules` as it stands.
    pub rule_spans: &'a [std::ops::Range<usize>],
    pub elapsed_ms: u128,
    /// Whether the line says how many findings the run's baseline held back (plan 1063): `eess
    /// check`'s does, of a run that was given one; eess-ts's line is stock's and says none.
    pub says_held_back: bool,
}

/// Who ends a run that reports once (finding 5956, D2): a dialect's `check` command
/// (`runCheckInner`), which reports every finding left and says what was checked, or `checkAll`,
/// which leaves to a caller that aggregates (`callerAggregates()`) the findings its throw carries,
/// the errors, and writes a JSON document for none only when no caller aggregates.
pub enum Ending<'a> {
    Command(Summary<'a>),
    CheckAll { aggregating: bool },
}

/// What ending a run answers.
pub struct Finished {
    /// What the filters left (`checkAll` throws the errors among them).
    pub left: Vec<Violation>,
    /// How many of them are errors: what eess-ts's `runCheck` returns, its exit code's count.
    pub errors: usize,
    /// How many findings the run's report wrote (`writeReport`'s count; none where it wrote none).
    pub written: usize,
}

/// The end of a run that reports once (`runCheckInner`'s tail and `checkAll`'s, one body for both,
/// finding 5956): one option one finding (`dedupeConfigFindings`), the baseline, the diff and its
/// notice on stderr, the report (the notice its JSON document's `summary.reason`), the edge
/// coverage and the exclusion comments' notices (not under JSON), a command's summary line on
/// the terminal, and what the verdict rests on ([`crate::notes`]). Each member the host holds is written by `writer` where the report reads it; what
/// writing one threw ends the run there ([`Session::has_raised`]).
pub fn finish_run(
    session: &mut Session,
    collected: Vec<Violation>,
    format: OutputFormat,
    filters: &RunFilters,
    ending: &Ending,
    writer: Option<&dyn MemberWriter>,
) -> Finished {
    let mut failed = FailedRules::of(ending, filters, &collected);
    let mut left = dedupe_config_findings(collected);
    failed.before(&left);
    // A waiver or an exclusion that a rule of the run used is in use, whatever another rule of its id found (ADR-028):
    // folded here, where every rule of the run has waived what it waives, and before the filters, which take none.
    left = crate::filters::without_waivers_in_use(session, left);
    // What a baseline may hold back is what the filters may take: before it and after it, counted.
    let filterable = |list: &[Violation]| list.iter().filter(|v| !v.bypass_filters).count();
    let mut held_back = None;
    if let Some(known) = filters.known {
        let before = filterable(&left);
        match known(left) {
            Ok(kept) => {
                held_back = Some(before.saturating_sub(filterable(&kept)));
                left = kept;
            }
            Err(thrown) => {
                session.raise(thrown);
                return Finished {
                    left: Vec::new(),
                    errors: 0,
                    written: 0,
                };
            }
        }
    }
    let mut notice = None;
    if let Some(changed) = &filters.changed {
        let before = left.len();
        left = (changed.filter)(left);
        notice = suppression_notice(
            before.saturating_sub(left.len()),
            changed.size,
            changed.base,
        );
        if let Some(notice) = &notice {
            session.write_stderr(notice);
        }
    }
    let json = format == OutputFormat::Json;
    // The notice is the JSON document's `summary.reason`; on the terminal a reason would print as
    // every finding's "Why:", so there it stays on stderr alone.
    let reason = notice.as_deref().filter(|_| json);
    let untested = session.untested_rules();
    let errors = left.iter().filter(|v| v.is_error()).count();
    let written = match ending {
        Ending::Command(_) => {
            write_report_with(session, &left, format, reason, &untested, writer);
            left.len()
        }
        Ending::CheckAll { aggregating } => {
            // What rides the throw is the errors: a caller that aggregates reports them itself.
            let to_write: Vec<Violation> = if *aggregating {
                left.iter().filter(|v| !v.is_error()).cloned().collect()
            } else {
                left.clone()
            };
            if !to_write.is_empty() || (!aggregating && json) {
                write_report_with(session, &to_write, format, reason, &untested, writer);
                to_write.len()
            } else {
                0
            }
        }
    };
    let finished = Finished {
        left,
        errors,
        written,
    };
    if session.has_raised() || json {
        return finished;
    }
    if let Some(coverage) = session.edge_coverage_notice() {
        session.write_stderr(&format!("{coverage}\n"));
    }
    match session.comment_suppression_notice_with(writer) {
        Ok(Some(suppressed)) => session.write_stderr(&format!("{suppressed}\n")),
        Ok(None) => {}
        Err(thrown) => {
            session.raise(thrown);
            return finished;
        }
    }
    if let (Ending::Command(summary), OutputFormat::Terminal) = (ending, format) {
        let warns = finished.left.len() - errors;
        let held_back = held_back.filter(|_| summary.says_held_back);
        let failing = summary
            .failed_rules
            .saturating_sub(failed.taken(&finished.left));
        session.write_stderr(&summary.said(errors, warns, held_back, failing));
    }
    session.say_notes(format);
    finished
}

/// Each failed rule's findings as they can be told from another's once the run's filters have run,
/// which hand findings back and not which rule each was of (bug 1088): none where no filter runs,
/// or the run is no command's.
struct FailedRules {
    of_rules: Vec<Vec<String>>,
    /// What the run's findings said before the filters, each once.
    before: HashSet<String>,
}

impl FailedRules {
    fn of(ending: &Ending, filters: &RunFilters, collected: &[Violation]) -> Self {
        // Something may take a rule's findings: a filter, or the fold of a waiver or an exclusion another rule of the run used.
        let folded = collected
            .iter()
            .any(crate::filters::settled_at_the_runs_end);
        let filtered = filters.known.is_some() || filters.changed.is_some() || folded;
        let of_rules = match ending {
            Ending::Command(summary) if filtered => summary
                .rule_spans
                .iter()
                .map(|span| collected.get(span.clone()).unwrap_or_default())
                .map(|found| found.iter().map(told_by).collect())
                .collect(),
            _ => Vec::new(),
        };
        Self {
            of_rules,
            before: HashSet::new(),
        }
    }

    /// The run's findings as the filters are about to be handed them.
    fn before(&mut self, left: &[Violation]) {
        if !self.of_rules.is_empty() {
            self.before = left.iter().map(told_by).collect();
        }
    }

    /// How many rules the filters took every finding of: each had one before them, and has none
    /// among what is `left` after. Such a rule is not failing.
    fn taken(&self, left: &[Violation]) -> usize {
        if self.of_rules.is_empty() {
            return 0;
        }
        let after: HashSet<String> = left.iter().map(told_by).collect();
        self.of_rules
            .iter()
            .filter(|found| found.iter().any(|f| self.before.contains(f)))
            .filter(|found| !found.iter().any(|f| after.contains(f)))
            .count()
    }
}

/// What a finding is told from another by, once a filter has handed it back: its rule, its
/// element, its place and what it says. One that the end of a run says once for all the rules that say it is told by the
/// waiver or the entry it is of: the sentence of the rule may differ, and the dedupe writes how often it was said into the first.
fn told_by(v: &Violation) -> String {
    if let Some((id, file, line)) = crate::filters::stale_waiver_of(v) {
        return format!("{id}\0{file}\0{line}");
    }
    if let Some((Some(id), entry)) = crate::filters::unused_exclusion_of(v) {
        return format!("{id}\0{entry}\0{}", v.file);
    }
    format!(
        "{}\0{}\0{}\0{}\0{}",
        v.rule, v.element, v.file, v.line, v.message
    )
}

impl Summary<'_> {
    /// The summary line (`\n✓ eess-ts — 3 rules across 1 file · 0 failing (12ms)\n`): its mark, the
    /// count and the exit code are three renderings of one fact, the errors left; warnings are
    /// said beside them.
    pub fn line(&self, errors: usize, warns: usize) -> String {
        self.line_holding(errors, warns, None)
    }

    /// [`Summary::line`], and after its counts how many findings the run's baseline held back,
    /// where the run had one and says so (`· 328 held back by the baseline`): a green that rests
    /// on a baseline names the number it rests on.
    pub fn line_holding(&self, errors: usize, warns: usize, held_back: Option<usize>) -> String {
        self.said(errors, warns, held_back, self.failed_rules)
    }

    /// [`Summary::line_holding`], of a run in which `failing` rules have a finding left.
    fn said(
        &self,
        errors: usize,
        warns: usize,
        held_back: Option<usize>,
        failing: usize,
    ) -> String {
        let (rules, files, tool) = (self.rules, self.files, self.tool);
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let scope = format!("{rules} rule{} across {files} file{}", s(rules), s(files));
        let warn_note = if warns == 0 {
            String::new()
        } else {
            format!(" · {warns} warning{}", s(warns))
        };
        let warn_note = match held_back {
            Some(held) => format!("{warn_note} · {held} held back by the baseline"),
            None => warn_note,
        };
        let time = elapsed(self.elapsed_ms);
        if errors == 0 {
            format!("\n✓ {tool} — {scope} · 0 failing{warn_note} ({time})\n")
        } else {
            format!(
                "\n✗ {tool} — {scope} · {failing} of {rules} rule{} failing · {errors} violation{}{warn_note} ({time})\n",
                s(rules),
                s(errors)
            )
        }
    }
}

/// A `check` run that reports each rule as it goes (eess-mermaid's `runCheck`): a rule file's own
/// finding (it could not be loaded, or contributed no rules) and each failing rule's findings are
/// reported at once; the run counts them and says what was checked (finding 5956). But for what a
/// rule says of a waiver that another rule of its id may use, an entry of `.excluding()` or a comment:
/// that waits for the run's end ([`Reporting::end`]), which knows what every rule used (ADR-028 clause 7).
#[derive(Debug, Default)]
pub struct Reporting {
    failures: usize,
    file_findings: usize,
    rules: usize,
    examined: i64,
    /// Those findings, each with the place of its rule among the run's where nothing else failed it.
    held: Vec<(Option<usize>, Violation)>,
    /// The run's other findings about a rule itself: whose id did not judge.
    of_rules: Vec<Violation>,
    /// Whether the run says how much each rule looked at, as [`Check`] has it: the command that ships does
    /// ([`Reporting::of_command`]), the replay of a recorded run does not.
    says_looked: bool,
    /// What the verdicts of the rules reported rest on, for the end of the run: a report in JSON is of one rule, and holds that
    /// rule's own alone.
    notes: Vec<Note>,
    /// Which of them are of each rule, in the rules' order.
    of_each: Vec<std::ops::Range<usize>>,
}

impl Reporting {
    /// The command's own run.
    pub fn of_command() -> Reporting {
        Reporting {
            says_looked: true,
            ..Reporting::default()
        }
    }

    /// A finding about a rule file itself, reported (`reportViolations`, nothing examined).
    pub fn file_finding(
        &mut self,
        session: &mut Session,
        finding: Violation,
        format: OutputFormat,
        writer: Option<&dyn MemberWriter>,
    ) {
        self.file_findings += 1;
        let receipt = CollectResult::new(vec![finding], Evidence::examined(0));
        // Not an emitter's finding: `reportViolations` does not throw for it.
        let _reported = report_violations_with(session, receipt, format, None, writer);
    }

    /// One rule of `file`, run to its receipt: the evidence gate (`finishPreset(…, { report:
    /// 'return' })`); a finding about the rule itself is located at the rule file (line 1 where
    /// it had none), and the findings are reported. The gate's own finding is reported, and the
    /// throw `reportViolations` makes for it is the run's to ignore: it is counted already.
    pub fn rule(
        &mut self,
        session: &mut Session,
        file: &str,
        receipt: CollectResult,
        format: OutputFormat,
        writer: Option<&dyn MemberWriter>,
    ) {
        self.rules += 1;
        let mut receipt = receipt;
        count_silent(session, &mut receipt, self.says_looked);
        let gated = gate(session, receipt);
        if !gated.is_empty() {
            self.failed(session, file, gated, format, writer);
        }
        let before = self.notes.len();
        self.notes.append(session.notes_mut());
        self.of_each.push(before..self.notes.len());
    }

    /// A rule that failed, reported.
    fn failed(
        &mut self,
        session: &mut Session,
        file: &str,
        gated: CollectResult,
        format: OutputFormat,
        writer: Option<&dyn MemberWriter>,
    ) {
        let examined = gated.evidence.as_ref().map_or(0, |e| e.examined);
        self.examined += examined;
        let attributed: Vec<Violation> = gated
            .violations
            .into_iter()
            .map(|mut v| {
                if v.file.is_empty() {
                    v.file = file.to_string();
                    if v.line == 0 {
                        v.line = 1;
                    }
                }
                v
            })
            .collect();
        let (held, now): (Vec<Violation>, Vec<Violation>) = attributed
            .into_iter()
            .partition(crate::filters::settled_at_the_runs_end);
        let alone = now.is_empty().then_some(self.rules);
        self.held.extend(held.into_iter().map(|v| (alone, v)));
        if now.is_empty() {
            return;
        }
        self.failures += 1;
        let of_rules = now.iter().filter(|v| v.bypass_filters);
        self.of_rules.extend(of_rules.cloned());
        let receipt = CollectResult::new(now, Evidence::examined(examined));
        let _reported = report_violations_with(session, receipt, format, None, writer);
    }

    /// The end of the run, before its summary line: of what its rules said of their waivers, what no rule of the id used is
    /// reported, and a rule that nothing else failed is counted for it.
    pub fn end(&mut self, session: &mut Session, format: OutputFormat) {
        let held = std::mem::take(&mut self.held);
        let found = held.iter().map(|(_, v)| v.clone()).collect();
        let unloaded = self.file_findings > 0;
        let left =
            crate::filters::without_waivers_in_use_after(session, found, &self.of_rules, unloaded);
        if left.is_empty() {
            return;
        }
        let said: HashSet<String> = left.iter().map(told_by).collect();
        let failed = held.iter().filter(|(_, v)| said.contains(&told_by(v)));
        let failed: BTreeSet<usize> = failed.filter_map(|(rule, _)| *rule).collect();
        self.failures += failed.len();
        // A report in JSON holds what the verdicts of its rules rest on, as that of a rule reported at once does.
        let theirs = failed.iter().filter_map(|&rule| self.of_each.get(rule - 1));
        for note in theirs.flat_map(|of_one| &self.notes[of_one.clone()]) {
            session.note(note.clone());
        }
        let receipt = CollectResult::new(left, Evidence::examined(self.examined));
        let _reported = report_violations_with(session, receipt, format, None, None);
        session.notes_mut().clear();
    }

    /// What the run's verdict rests on, said after its summary line: on the terminal and in GitHub's log, for a report in JSON has
    /// said it. The session is left with none of it, for a watched run is followed by another.
    pub fn say_notes(&mut self, session: &mut Session, format: OutputFormat) {
        for note in std::mem::take(&mut self.notes) {
            session.note(note);
        }
        session.say_notes(format);
        session.notes_mut().clear();
    }

    /// The summary line (`\n✗ eess-mermaid — 1 of 2 rules across 1 file failing (12ms)\n`) of a
    /// run over `files` rule files: "0 of 0 rules failing" is noise, so where nothing loaded the
    /// rule-file findings are the denominator.
    pub fn line(&self, tool: &str, files: usize, elapsed_ms: u128) -> String {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let (rules, failures, file_findings) = (self.rules, self.failures, self.file_findings);
        let scope = format!("{rules} rule{} across {files} file{}", s(rules), s(files));
        let note = if file_findings == 0 {
            String::new()
        } else {
            format!(" · {file_findings} rule-file finding{}", s(file_findings))
        };
        let time = elapsed(elapsed_ms);
        let line = if failures == 0 && file_findings == 0 {
            format!("✓ {tool} — {scope} · 0 failing ({time})")
        } else if rules == 0 {
            format!("✗ {tool} — {scope}{note} ({time})")
        } else {
            format!("✗ {tool} — {failures} of {scope} failing{note} ({time})")
        };
        format!("\n{line}\n")
    }

    /// What `runCheck` returns: the rules that failed and the rule-file findings.
    pub fn count(&self) -> usize {
        self.failures + self.file_findings
    }
}

/// The `baseline` command (`runBaseline`): accept what the rules find now. Returns the exit code.
pub fn run_baseline(
    session: &mut Session,
    tool: &str,
    rule_files: Vec<(String, Vec<CollectResult>)>,
    output: &str,
) -> i32 {
    let found = rule_files
        .into_iter()
        .map(|(file, builders)| {
            (
                file,
                RuleFile::Loaded(builders.into_iter().map(Ok).collect()),
            )
        })
        .collect();
    run_baseline_found(session, tool, found, output)
}

/// `runBaseline` over rule files as they were found (`RuleFile`). Returns the exit code; a file
/// that cannot be written ends the command on Node's error for it, before anything is said on
/// stdout, as eess-ts's throw does (its stack trace is Node's, not the command's).
pub fn run_baseline_found(
    session: &mut Session,
    tool: &str,
    rule_files: Vec<(String, RuleFile)>,
    output: &str,
) -> i32 {
    match baseline_found(session, tool, rule_files, output) {
        Ok(code) => code,
        Err(error) => {
            session.write_stderr(&error.to_string());
            i32::from(crate::fail::EXIT_CODE)
        }
    }
}

/// `runBaseline`'s run (finding 5988): every builder's receipt gated and located at its rule file,
/// a rule file that loaded none a finding, the baseline written, its delta said, and the findings
/// that could not be baselined listed. Returns `runBaseline`'s value, or what writing the file
/// threw (a host throws it, as `generateBaseline` threw it, after the writes made before it).
///
/// Nothing is written where every rule was refused, or where something was not judged and the file would
/// lose entries: they may be missing for that alone, as all of them are where a project is refused for one
/// file half written (bug 1163).
pub fn baseline_found(
    session: &mut Session,
    tool: &str,
    rule_files: Vec<(String, RuleFile)>,
    output: &str,
) -> Result<i32, GenerateError> {
    baseline_found_as(session, tool, rule_files, output, Identity::Subject)
}

/// [`baseline_found`], the baseline's entries known by `identity`: `eess baseline` of eess's Python
/// packages writes one known by the file too, and counted (plan 1063).
pub fn baseline_found_as(
    session: &mut Session,
    tool: &str,
    rule_files: Vec<(String, RuleFile)>,
    output: &str,
    identity: Identity,
) -> Result<i32, GenerateError> {
    let mut violations: Vec<Violation> = Vec::new();
    let mut answers = Answers::default();
    for (file, found) in rule_files {
        let builders = match found {
            RuleFile::Failed(findings) => {
                // What stands in the file after that did not run.
                answers.not_all = true;
                answers.some |= judged(&findings);
                violations.extend(findings);
                continue;
            }
            RuleFile::Loaded(builders) => builders,
        };
        if builders.is_empty() {
            answers.not_all = true;
            violations.push(said(tool, session).contributed_no_rules(&file));
            continue;
        }
        for builder in builders {
            match builder {
                Ok(receipt) => {
                    answers.receipt(receipt.evidence.as_ref());
                    violations.extend(gated(session, receipt, &file));
                }
                Err(findings) => {
                    answers.thrown(&findings);
                    violations.extend(findings);
                }
            }
        }
    }
    // A waiver that a rule of the run spent is in use here as at the end of `check` (ADR-028): not one to be mended.
    let violations = crate::filters::without_waivers_in_use(session, violations);
    let draft = draft(session, &violations, output, None, identity)?;
    let refused = Refused::of(&violations);
    if let Some(kept) = kept(&draft, output, &answers) {
        session.write_stdout(&format!(
            "{kept} Fix what is listed here, then write the baseline again:\n"
        ));
        list(session, &refused.rules, true);
        refused.say_waivers(session);
        return Ok(1);
    }
    let delta = draft.write()?;
    session.write_stdout(&format!(
        "{}\nWritten to: {output}\n",
        format_baseline_delta(&delta)
    ));
    if !refused.rules.is_empty() {
        session.write_stdout(&format!("\n{} finding(s) could NOT be baselined — each reports a rule whose verdict cannot be checked, so accepting it would hide the gap. Fix these:\n", refused.rules.len()));
        list(session, &refused.rules, false);
    }
    refused.say_waivers(session);
    Ok(i32::from(!refused.is_empty()))
}

/// What a run found that no baseline accepts, by what there is to mend.
struct Refused<'v> {
    /// Each reports a rule whose verdict cannot be checked.
    rules: Vec<&'v Violation>,
    /// Waiver comments that waive nothing (ADR-028).
    waivers: Vec<&'v Violation>,
    /// Entries of `.excluding()` that exclude nothing (ADR-028 clause 6).
    exclusions: Vec<&'v Violation>,
}

impl<'v> Refused<'v> {
    fn of(violations: &'v [Violation]) -> Self {
        let own = violations.iter().filter(|v| v.bypass_filters);
        let (waivers, own): (Vec<&Violation>, Vec<&Violation>) =
            own.partition(|v| crate::filters::stale_waiver_of(v).is_some());
        let (exclusions, rules) = own
            .into_iter()
            .partition(|v| crate::filters::unused_exclusion_of(v).is_some());
        Self {
            rules,
            waivers,
            exclusions,
        }
    }

    fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.waivers.is_empty() && self.exclusions.is_empty()
    }

    /// The waivers and the entries, each kind apart, for nothing is wrong with the rule's verdict: the remedy is an edit at the
    /// comment or in the rule file, at the entry the message names, so each has its place and what to do, and no two are the
    /// same row.
    fn say_waivers(&self, session: &mut Session) {
        if !self.waivers.is_empty() {
            session.write_stdout(&format!("\n{} waiver comment(s) could NOT be baselined — each waives nothing, so it excuses the next violation written there. Fix these:\n", self.waivers.len()));
        }
        for v in &self.waivers {
            let fix = v.suggestion.as_deref().unwrap_or_default();
            let (file, line, rule) = (&v.file, v.line, &v.rule);
            session.write_stdout(&format!(
                "  - {file}:{line}: {rule}: {}\n    Fix: {fix}\n",
                v.message
            ));
        }
        if !self.exclusions.is_empty() {
            session.write_stdout(&format!("\n{} exclusion(s) could NOT be baselined — each excludes nothing, so it excuses the next finding it matches. Fix these:\n", self.exclusions.len()));
        }
        for v in &self.exclusions {
            let fix = v.suggestion.as_deref().unwrap_or_default();
            let named = v.rule_id.as_deref().unwrap_or(&v.rule);
            session.write_stdout(&format!(
                "  - {}: {named}: {}\n    Fix: {fix}\n",
                v.file, v.message
            ));
        }
    }
}

/// What the rules of a `baseline` run answered.
#[derive(Default)]
struct Answers {
    /// One was judged.
    some: bool,
    /// One was refused: its project, or the rule itself.
    declined: bool,
    /// Not everything was judged. A finding no baseline accepts does not say so by itself: a waiver that
    /// states no reason is one, of a rule that was judged.
    not_all: bool,
}

/// Whether what a rule threw is what it found, and not only why it could not be judged: a waiver or an entry left over is found by
/// a rule that judged.
fn judged(thrown: &[Violation]) -> bool {
    thrown.iter().any(|v| !crate::filters::did_not_judge(v))
}

impl Answers {
    fn thrown(&mut self, findings: &[Violation]) {
        let judged = judged(findings);
        self.some |= judged;
        self.declined |= !judged;
        self.not_all |= !judged;
    }

    fn receipt(&mut self, evidence: Option<&Evidence>) {
        self.some = true;
        self.not_all |= evidence.is_none_or(|e| {
            e.undecided > 0 || (e.examined == 0 && !e.declared_empty && !e.not_run)
        });
    }
}

/// Why the baseline at `output` is left as it is; `None` where `draft` is to be written.
fn kept(draft: &Draft, output: &str, answers: &Answers) -> Option<String> {
    let before = draft.delta.before.unwrap_or(0);
    let entries = if before == 1 { "entry" } else { "entries" };
    let as_it_was = format!("Baseline NOT written: {output} is as it was, {before} {entries}.");
    if answers.declined && !answers.some {
        let said = if draft.delta.before.is_some() {
            as_it_was
        } else {
            "Baseline NOT written.".to_string()
        };
        return Some(format!(
            "{said} No rule was judged, so nobody knows what there is to accept."
        ));
    }
    let loses = draft.loses();
    (answers.not_all && loses > 0).then(|| {
        format!(
            "{as_it_was} This run did not find {loses} of what it accepts, and something could not be judged, so they may be missing for that alone."
        )
    })
}

/// The findings no baseline accepts, each with its place and, where asked for, its remedy.
fn list(session: &mut Session, refused: &[&Violation], remedies: bool) {
    for v in refused {
        let at = if v.file.is_empty() {
            String::new()
        } else {
            format!("{}: ", v.file)
        };
        let fix = v.suggestion.as_ref().filter(|_| remedies);
        let fix = fix.map_or_else(String::new, |fix| format!("\n    Fix: {fix}"));
        session.write_stdout(&format!("  - {at}{}: {}{fix}\n", v.rule, v.message));
    }
}

/// `runFix` (`check --fix [--apply]`, plan 0066), over rule files as they were found: three
/// buckets, each builder gated where its rule file is known. A builder whose gated receipt holds an
/// emitter's finding is refused (its findings' fixes dropped, the emitter's findings listed); a
/// rule file whose load threw, a builder that threw, and a rule file with no rules are refused too.
/// What is refused is said on stderr before any file is written; every other builder's fixes are
/// applied (`write`) or measured, files named from `cwd`; what has no fix is listed as remaining.
/// Returns `runFix`'s value (`1` where anything was refused, else the findings with no fix, at
/// most 255), or the file a fix could not read or write, as Node's `fs` throws it.
pub fn run_fix_found(
    session: &mut Session,
    tool: &str,
    rule_files: Vec<(String, RuleFile)>,
    write: bool,
    cwd: &std::path::Path,
) -> Result<usize, FsError> {
    let (mut accepted, mut refused, mut no_rules): (
        Vec<Violation>,
        Vec<Violation>,
        Vec<Violation>,
    ) = (Vec::new(), Vec::new(), Vec::new());
    for (file, found) in rule_files {
        let builders = match found {
            RuleFile::Failed(findings) => {
                refused.extend(findings);
                continue;
            }
            RuleFile::Loaded(builders) => builders,
        };
        if builders.is_empty() {
            no_rules.push(said(tool, session).contributed_no_rules(&file));
            continue;
        }
        for builder in builders {
            let found = match builder {
                Ok(receipt) => gated(session, receipt, &file),
                Err(thrown) => {
                    refused.extend(thrown);
                    continue;
                }
            };
            let emitter: Vec<Violation> = found
                .iter()
                .filter(|v| is_emitter_finding(v))
                .cloned()
                .collect();
            if emitter.is_empty() {
                accepted.extend(found);
            } else {
                refused.extend(emitter);
            }
        }
    }
    // A waiver that a rule of the run spent is in use here as at the end of `check` (ADR-028): nothing remains of it.
    let accepted = crate::filters::without_waivers_in_use_beside(session, accepted, &refused);
    let blocked: Vec<Violation> = refused.into_iter().chain(no_rules).collect();
    if !blocked.is_empty() {
        session.write_stderr(&format!("{tool} check --fix: {} finding(s) report a rule whose verdict cannot be checked, so the fixes computed from it are not applied. Fix these first:\n", blocked.len()));
        for v in &blocked {
            let at = if v.file.is_empty() {
                String::new()
            } else {
                format!("{}: ", v.file)
            };
            let named = v.rule_id.as_deref().unwrap_or(&v.rule);
            session.write_stderr(&format!("  - {at}{named}: {}\n", v.message));
        }
    }
    let fixes: Vec<Fix> = accepted.iter().filter_map(|v| v.fix.clone()).collect();
    let applied = apply_fixes_in(&fixes, write, cwd)?;
    let (header, verb, each) = if write {
        (format!("{tool} --fix (applied)"), "applied", "fixed")
    } else {
        (
            format!("{tool} --fix (dry run — pass --apply to write)"),
            "would apply",
            "would fix",
        )
    };
    let mut out = format!("{header}\n");
    for d in &applied.descriptions {
        out.push_str(&format!("  {each}: {d}\n"));
    }
    if applied.skipped > 0 {
        out.push_str(&format!(
            "  {} fix(es) skipped (overlapping — resolve manually)\n",
            applied.skipped
        ));
    }
    out.push_str(&format!(
        "{} fix(es) {verb} across {} file(s)\n",
        applied.applied,
        applied.files.len()
    ));
    let remaining: Vec<&Violation> = accepted.iter().filter(|v| v.fix.is_none()).collect();
    if !remaining.is_empty() {
        out.push_str(&format!(
            "{} violation(s) with no automatic fix remain:\n",
            remaining.len()
        ));
        for v in &remaining {
            let first = v.message.split('\n').next().unwrap_or_default();
            out.push_str(&format!("  {}:{}  {first}\n", v.file, v.line));
        }
    }
    session.write_stdout(&out);
    Ok(if blocked.is_empty() {
        remaining.len().min(255)
    } else {
        1
    })
}

/// `requireRuleFiles`: the error for a command given no rule file.
pub fn no_rule_files(config_name: &str) -> String {
    format!(
        "Error: No rule files specified. Pass rule files as arguments or set them in {config_name}."
    )
}

#[cfg(test)]
mod tests {
    //! eess-ts's `cli/diff-disclosure.test.ts` and `cli/check.test.ts` drive `runCheck` with a
    //! mocked `diffAware()` and `withBaseline()`; in the native build the filter and the baseline
    //! are this module's, so the run is driven here with a [`DiffFilter`] over a fixed changed set
    //! (the mocks' `new DiffFilter(new Set([...]), 'main')`) and a baseline file written by
    //! eess-ts's own baseline format.
    use std::collections::HashSet;

    use super::*;
    use crate::collect_result::Evidence;

    fn v(file: &str) -> Violation {
        Violation {
            rule: "test".to_string(),
            element: "Foo".to_string(),
            file: file.to_string(),
            line: 1,
            message: format!("violation in {file}"),
            ..Violation::default()
        }
    }

    /// `runCheck({ ruleFiles: ['rules.ts'], changed: true, base: 'main', format })` over one rule
    /// file whose one builder found `found`, `changed` the files git named (`None`: git failed).
    /// Answers the exit code, stdout and stderr.
    fn run(
        found: &[&str],
        changed: Option<&[&str]>,
        format: OutputFormat,
    ) -> (i32, String, String) {
        let mut session = Session::new("/r");
        let mut check = Check {
            tool: "eess-ts".to_string(),
            format,
            baseline: None,
            diff: Some(DiffFilter::new(
                changed.map(|files| {
                    files
                        .iter()
                        .map(|f| (*f).to_string())
                        .collect::<HashSet<_>>()
                }),
                "main",
            )),
            collected: Vec::new(),
            files: 0,
            rule_count: 0,
            failed_rules: 0,
            rule_spans: Vec::new(),
            says_looked: true,
        };
        let receipt =
            CollectResult::new(found.iter().map(|f| v(f)).collect(), Evidence::examined(1));
        check.rule_file(&mut session, "rules.ts", vec![receipt]);
        let code = check.finish(&mut session, 5);
        (code, session.stdout.clone(), session.stderr.clone())
    }

    /// What a rule of the id `r` says of a waiver of `r` it did not spend, at line 3 of `/r/shared.ts` (ADR-028).
    fn stale() -> Violation {
        let comment = crate::exclusion_comments::ExclusionComment {
            rule_id: "r".into(),
            reason: "the other half's".into(),
            file: "/r/shared.ts".into(),
            line: 3,
            is_block: false,
            end_line: None,
        };
        crate::filters::stale_waiver_violation(
            (&comment, &[]),
            "/r/shared.ts",
            true,
            &crate::filters::RuleContext::default(),
        )
    }

    /// Another rule of the run, of that id too, spent it.
    fn spend(session: &mut Session) {
        session.record_comment_suppression("r", "/r/shared.ts");
        session.spent_by(vec![("r".into(), 3)]);
    }

    /// ADR-028, a waiver that a rule of the same id uses: two rules of a run share the id `r`, and one comment of `r`
    /// waived a finding of the second (`spent`: before the run read either receipt, as a host hands them over, or
    /// between the two, where the first rule was judged when nothing had been waived yet) while the first found nothing
    /// under it. The run's end knows both, and folds the first rule's finding: the comment is in use, and no rule is
    /// counted as failing. Where no rule spent it, it is one error of the run, said once though both rules say it, and
    /// both rules fail.
    #[test]
    fn a_run_folds_a_waiver_that_another_rule_of_its_id_spent() {
        let run = |spent: Option<usize>, second: Vec<Violation>| {
            let mut session = Session::new("/r");
            let mut check = Check::unfiltered("eess-ts", OutputFormat::Terminal);
            for (at, found) in [vec![stale()], second].into_iter().enumerate() {
                if spent == Some(at) {
                    spend(&mut session);
                }
                let receipt = CollectResult::new(found, Evidence::examined(1));
                check.rule_file(&mut session, "rules.ts", vec![receipt]);
            }
            if spent == Some(2) {
                spend(&mut session);
            }
            (check.finish(&mut session, 5), session.stderr.clone())
        };
        for spent in [0, 1] {
            let (code, said) = run(Some(spent), Vec::new());
            assert_eq!(code, 0, "{said}");
            assert!(
                !said.contains("This waiver waives nothing")
                    && said.contains("2 rules across 2 files · 0 failing"),
                "{said}"
            );
        }
        // Beside a rule that does fail, the folded one is not counted with it.
        for spent in [0, 1] {
            let (code, said) = run(Some(spent), vec![v("/r/a.ts")]);
            assert_eq!(code, 1, "{said}");
            assert!(said.contains("1 of 2 rules failing"), "{said}");
        }
        // Nor where both say it, and it is spent after them.
        let (code, said) = run(Some(2), vec![stale(), v("/r/a.ts")]);
        assert_eq!(code, 1, "{said}");
        assert!(said.contains("1 of 2 rules failing"), "{said}");
        // Said by both, in one sentence or in two of their own, it is one error, and both rules fail.
        for sentence in [stale().rule, "another sentence".to_string()] {
            let second = Violation {
                rule: sentence,
                ..stale()
            };
            let (code, said) = run(None, vec![second]);
            assert_eq!(code, 1, "{said}");
            assert_eq!(
                said.matches("This waiver waives nothing").count(),
                1,
                "{said}"
            );
            assert!(said.contains("2 of 2 rules failing"), "{said}");
        }
        // Spent by a comment on another line, or of another id, it is not in use.
        let mut session = Session::new("/r");
        session.record_comment_suppression("r", "/r/shared.ts");
        session.spent_by(vec![("r".into(), 4), ("other".into(), 3)]);
        assert_eq!(
            crate::filters::without_waivers_in_use(&session, vec![stale()]).len(),
            1
        );
    }

    /// What a rule of the id `r` says of the entry `'gone'` of its list, which matched nothing (ADR-028 clause 6).
    fn unused() -> Violation {
        let ctx = crate::filters::RuleContext {
            id: Some("r".into()),
            exclusions: vec![crate::filters::Exclusion::Text("gone".into())],
            ..Default::default()
        };
        crate::filters::unused_exclusion_violation(&ctx, None, None, 0)
    }

    /// The same of an entry of `.excluding()` that another rule of its id uses, at the end of `check`, `baseline` and
    /// `check --fix`: in use, said by none of them, and its rule is not counted as failing. One that none uses is said by each,
    /// by the rule file and the entry; `baseline` lists it apart with what to do.
    #[test]
    fn a_run_folds_an_entry_of_a_list_that_another_rule_of_its_id_used() {
        let receipt = || CollectResult::new(vec![unused()], Evidence::examined(1));
        let loaded = || {
            let builders = vec![Ok(receipt()), Ok(receipt())];
            vec![("rules.ts".to_string(), RuleFile::Loaded(builders))]
        };
        let dir = std::env::temp_dir().join(format!("eess-unused-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let known = dir.join("known.json").to_string_lossy().into_owned();
        for used in [true, false] {
            let session = || {
                let mut session = Session::new("/r");
                if used {
                    session.exclusion_used("r", "'gone'");
                }
                session
            };
            // Used after the three are counted, as by a later rule: before, their own rule file's fold would take them.
            let mut ran = Session::new("/r");
            let mut check = Check::unfiltered("eess-ts", OutputFormat::Terminal);
            // Said by three rules, two of them in one sentence, beside a rule that fails, so that the line counts the failing.
            let failing = CollectResult::new(vec![v("/r/a.ts")], Evidence::examined(1));
            let mut another = unused();
            another.rule = "another sentence".to_string();
            let another = CollectResult::new(vec![another], Evidence::examined(1));
            let rules = vec![receipt(), receipt(), another, failing];
            check.rule_file(&mut ran, "rules.ts", rules);
            if used {
                ran.exclusion_used("r", "'gone'");
            }
            let code = check.finish(&mut ran, 5);
            let said = &ran.stderr;
            assert_eq!(code, 1, "{said}");
            let failing = if used {
                "1 of 4 rules failing"
            } else {
                "4 of 4 rules failing"
            };
            assert!(said.contains(failing), "{said}");
            assert_eq!(said.contains("rules.ts:1"), !used, "{said}");

            let mut ran = session();
            let code = baseline_found(&mut ran, "eess-ts", loaded(), &known).unwrap();
            let said = &ran.stdout;
            assert_eq!(code, i32::from(!used), "{said}");
            let row = "\n1 exclusion(s) could NOT be baselined — each excludes nothing, so it excuses the next finding it matches. Fix these:\n  - rules.ts: r: This exclusion excludes nothing: 'gone' matches";
            assert_eq!(said.contains(row), !used, "{said}");
            assert_eq!(
                said.contains("\n    Fix: First see whether what the entry is for"),
                !used,
                "{said}"
            );
            assert!(!said.contains("whose verdict cannot be checked"), "{said}");

            let mut ran = session();
            let remain = run_fix_found(&mut ran, "eess-ts", loaded(), false, &dir).unwrap();
            assert_eq!(remain, usize::from(!used), "{}", ran.stdout);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess-mermaid's run, which reports each rule as it comes, holds what a rule says of its list for the end: an entry that a
    /// later rule of its id used is said by none, and its rule does not fail; one that none used is said then, once for a rule
    /// file, and fails each rule that says it, one that failed already not again; and none is said of an id of which a rule
    /// did not judge, or beside a rule file that gave no rules.
    #[test]
    fn a_reporting_run_says_an_entry_of_a_list_at_its_end() {
        let receipt = |found| CollectResult::new(found, Evidence::examined(1));
        let ran = |rules: Vec<Vec<Violation>>, used: bool, unloaded: bool| {
            let mut session = Session::new("/r");
            let mut run = Reporting::default();
            for found in rules {
                run.rule(
                    &mut session,
                    "rules.ts",
                    receipt(found),
                    OutputFormat::Terminal,
                    None,
                );
            }
            assert!(
                !session.stderr.contains("excludes nothing"),
                "{}",
                session.stderr
            );
            if used {
                session.exclusion_used("r", "'gone'");
            }
            if unloaded {
                run.file_finding(&mut session, v("b.ts"), OutputFormat::Terminal, None);
            }
            run.end(&mut session, OutputFormat::Terminal);
            let said = session
                .stderr
                .matches("This exclusion excludes nothing: ")
                .count();
            (run.failures, said)
        };
        assert_eq!(ran(vec![vec![unused()]], true, false), (0, 0));
        assert_eq!(ran(vec![vec![unused()]], false, false), (1, 1));
        // Said once, in the sentence of the first, and both rules fail.
        let mut another = unused();
        another.rule = "another sentence".to_string();
        for second in [unused(), another] {
            assert_eq!(
                ran(vec![vec![unused()], vec![second]], false, false),
                (2, 1)
            );
        }
        assert_eq!(ran(vec![vec![v("/a.ts"), unused()]], false, false), (1, 1));
        assert_eq!(ran(vec![vec![unused()]], false, true), (0, 0));
        let did_not_judge = Violation {
            rule_id: Some("r".into()),
            bypass_filters: true,
            ..v("rules.ts")
        };
        assert_eq!(
            ran(vec![vec![unused()], vec![did_not_judge]], false, false),
            (1, 0)
        );
    }

    fn summary(stdout: &str) -> serde_json::Value {
        let parsed: serde_json::Value = serde_json::from_str(stdout).unwrap();
        parsed["summary"].clone()
    }

    /// The command says how much each rule looked at (plan 1285), a rule that declares something missing has one entry for both,
    /// and the document ends with the entries. The replay of a recorded run says none of it: its oracle did not.
    #[test]
    fn a_command_says_what_each_rule_looked_at_and_the_replay_of_one_does_not() {
        use crate::collect_result::Each;
        use crate::missing::Declares;
        use crate::notes::Looked;
        let of = |id: &str, examined: u32, missing: &[&str]| {
            let missing: Vec<String> = missing.iter().map(|&text| text.to_owned()).collect();
            let looked = Looked {
                rule: "should not import".to_owned(),
                id: Some(id.to_owned()),
                examined: examined.into(),
                of: Some(9),
                unit: "modules".to_owned(),
                declared_missing: missing.iter().map(|text| (text.clone(), 0)).collect(),
                ..Looked::default()
            };
            let declares = Declares {
                rule: looked.rule.clone(),
                rule_id: looked.id.clone(),
                examined: examined.into(),
                missing: missing.clone(),
            };
            let evidence = Evidence {
                examined: examined.into(),
                declared_missing: Each::of(if missing.is_empty() {
                    vec![]
                } else {
                    vec![declares]
                }),
                looked: Each::of(vec![looked]),
                ..Evidence::default()
            };
            CollectResult::new(Vec::new(), evidence)
        };
        let builders = || vec![of("a", 2, &[]), of("b", 9, &["src/v1/**"])];
        let run = |mut check: Check| {
            let mut session = Session::new("/r");
            check.rule_file(&mut session, "rules.ts", builders());
            assert_eq!(check.finish(&mut session, 5), 0);
            (session.stdout, session.stderr)
        };
        let (_, said) = run(Check::unfiltered("eess-ts", OutputFormat::Terminal));
        assert_eq!(
            said.lines()
                .skip_while(|line| !line.starts_with("  "))
                .collect::<Vec<_>>(),
            [
                "  what each rule looked at:",
                "    2 of 9 modules: `a`",
                "    all 9 modules: `b`",
                "  the rules declare missing: `src/v1/**` (`b`)",
            ]
        );
        // A rule that does not say it is counted, for "each rule" is not said of it.
        let mut session = Session::new("/r");
        let mut check = Check::unfiltered("eess-ts", OutputFormat::Terminal);
        let own = CollectResult::new(Vec::new(), Evidence::examined(1));
        check.rule_file(&mut session, "rules.ts", vec![own, of("a", 9, &[])]);
        check.finish(&mut session, 5);
        assert!(
            (session.stderr)
                .ends_with("  `a` looked at all 9 modules (1 other rule does not say)\n"),
            "{}",
            session.stderr
        );
        let (document, _) = run(Check::unfiltered("eess-ts", OutputFormat::Json));
        let document: serde_json::Value = serde_json::from_str(&document).unwrap();
        let entry = |id: &str, examined: u32| serde_json::json!({ "rule": "should not import", "ruleId": id, "examined": examined, "of": 9, "unit": "modules" });
        let mut declares = entry("b", 9);
        declares["declaredMissing"] = serde_json::json!({ "src/v1/**": 0 });
        assert_eq!(
            document["rules"],
            serde_json::json!([entry("a", 2), declares])
        );
        let keys: Vec<&String> = document.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            [
                "summary",
                "notes",
                "untestedAllowlists",
                "commentSuppressed",
                "violations",
                "rules"
            ]
        );
        let replay = |format| {
            let mut session = Session::new("/r");
            run(Check::begin(&mut session, "eess-ts", format, None, None).unwrap())
        };
        let (_, said) = replay(OutputFormat::Terminal);
        assert!(
            !said.contains("looked at") && said.contains("declare missing"),
            "{said}"
        );
        let (document, _) = replay(OutputFormat::Json);
        let document: serde_json::Value = serde_json::from_str(&document).unwrap();
        assert_eq!(
            document["rules"].as_array().unwrap().len(),
            1,
            "what one declares: {document}"
        );
    }

    /// `says so when it suppressed EVERYTHING, which is the run that looks clean`.
    #[test]
    fn a_diff_that_suppressed_every_finding_says_so_and_passes() {
        let (code, _, err) = run(
            &["/a.ts", "/b.ts", "/c.ts"],
            Some(&["/x.ts", "/y.ts"]),
            OutputFormat::Terminal,
        );
        assert_eq!(code, 0);
        assert!(err.contains("suppressed 3 findings"), "{err}");
        assert!(err.contains("2 changed files"));
        assert!(err.contains("diffed against 'main'"));
    }

    /// `says so when only some were suppressed, and still reports the survivors`: once, with the
    /// file count in the singular, and never as a finding's "Why:".
    #[test]
    fn a_diff_that_suppressed_some_says_so_once_and_reports_the_rest() {
        let (code, _, err) = run(
            &["/a.ts", "/b.ts", "/c.ts"],
            Some(&["/a.ts"]),
            OutputFormat::Terminal,
        );
        assert_eq!(code, 1);
        assert!(err.contains("suppressed 2 findings"), "{err}");
        assert!(err.contains("1 changed file"));
        assert!(!err.contains("1 changed files"));
        assert_eq!(err.matches("Diff-aware mode suppressed").count(), 1);
        assert!(
            !err.lines()
                .any(|l| l.contains("Why:") && l.contains("Diff-aware"))
        );
        assert!(err.contains("violation in /a.ts"));
    }

    /// `stays quiet when it suppressed nothing, so the notice keeps meaning something`.
    #[test]
    fn a_diff_that_suppressed_nothing_says_nothing() {
        let (_, _, err) = run(&["/a.ts"], Some(&["/a.ts"]), OutputFormat::Terminal);
        assert!(!err.contains("Diff-aware mode"), "{err}");
    }

    /// `stays quiet when git was unavailable, because then nothing was hidden`: a filter with no
    /// changed set passes everything, and its size `-1` never reaches the reader.
    #[test]
    fn a_diff_git_could_not_answer_hides_nothing_and_says_nothing() {
        let (code, _, err) = run(&["/a.ts"], None, OutputFormat::Terminal);
        assert_eq!(code, 1);
        assert!(!err.contains("Diff-aware mode"), "{err}");
        assert!(!err.contains("-1"));
    }

    /// `does not disclose when --changed was not asked for` (finding 5208): a check with no diff
    /// filter at all reports its finding and says nothing of a diff.
    #[test]
    fn a_check_without_changed_says_nothing_of_a_diff() {
        let mut session = Session::new("/r");
        let mut check = plain(OutputFormat::Terminal);
        let receipt = CollectResult::new(vec![v("/a.ts")], Evidence::examined(1));
        check.rule_file(&mut session, "rules.ts", vec![receipt]);
        let code = check.finish(&mut session, 5);
        assert_eq!(code, 1);
        assert!(
            session.stderr.contains("violation in /a.ts"),
            "{}",
            session.stderr
        );
        assert!(
            !session.stderr.contains("Diff-aware mode"),
            "{}",
            session.stderr
        );
        assert!(
            !session.stderr.contains("changed file"),
            "{}",
            session.stderr
        );
    }

    /// `--format json carries the disclosure on stdout`: `summary.reason` is the notice when
    /// something was suppressed, and `null` when nothing was.
    #[test]
    fn a_json_report_carries_the_diff_notice_as_its_reason_or_null() {
        let (_, out, _) = run(
            &["/a.ts", "/b.ts"],
            Some(&["/x.ts", "/y.ts", "/z.ts"]),
            OutputFormat::Json,
        );
        let s = summary(&out);
        assert_eq!(
            (s["total"].as_i64(), s["errors"].as_i64()),
            (Some(0), Some(0))
        );
        assert!(
            s["reason"]
                .as_str()
                .is_some_and(|r| r.contains("suppressed 2 findings"))
        );
        let (_, out, _) = run(&["/a.ts"], Some(&["/a.ts"]), OutputFormat::Json);
        assert!(summary(&out)["reason"].is_null(), "{out}");
    }

    /// `cli/check.test.ts`, `applies the baseline to the unified list before computing the exit
    /// code`: two builders, one finding each; the baseline knows one, so one error is reported
    /// and counted.
    #[test]
    fn the_baseline_filters_every_rule_s_findings_before_they_are_counted() {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-check-baseline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let finding = |element: &str| Violation {
            element: element.to_string(),
            severity: Some(crate::violation::Severity::Error),
            ..v(&format!("{cwd}/a.ts"))
        };
        let mut session = Session::new(cwd.as_str());
        crate::baseline::dialect::generate_baseline(
            &session,
            &[finding("Known")],
            "baseline.json",
            None,
        )
        .unwrap();
        let mut check = Check::begin(
            &mut session,
            "eess-ts",
            OutputFormat::Json,
            Some("baseline.json"),
            None,
        )
        .unwrap();
        check.rule_file(
            &mut session,
            "rules.ts",
            vec![
                CollectResult::new(vec![finding("Known")], Evidence::examined(1)),
                CollectResult::new(vec![finding("New")], Evidence::examined(1)),
            ],
        );
        let code = check.finish(&mut session, 5);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(code, 1);
        let parsed: serde_json::Value = serde_json::from_str(&session.stdout).unwrap();
        assert_eq!(
            parsed["summary"]["errors"].as_i64(),
            Some(1),
            "{}",
            session.stdout
        );
        let elements: Vec<&str> = parsed["violations"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["element"].as_str())
            .collect();
        assert_eq!(elements, ["New"]);
    }

    /// Bug 1088: the failing rules are counted after the run's filters, as the violations beside
    /// them are. Three rules, two with an old finding each: with no baseline two of three fail;
    /// with the two held back none does; with one new finding of the third, one of three fails,
    /// where the line said three. A rule with one finding held back and one left still fails, a
    /// rule file that failed is still counted, and the diff's filter counts likewise. eess-ts's
    /// line, which says nothing of what was held back, counts the same.
    #[test]
    fn a_rule_whose_every_finding_a_filter_took_is_not_counted_as_failing() {
        let of = |rule: &str, file: &str| Violation {
            rule: rule.to_string(),
            severity: Some(crate::violation::Severity::Error),
            ..v(file)
        };
        // What the baseline knows lies under `/known`; what the diff did not change under `/old`.
        let known = |list: Vec<Violation>| {
            let kept = list.into_iter().filter(|v| !v.file.starts_with("/known"));
            Ok(kept.collect())
        };
        let changed = |list: Vec<Violation>| -> Vec<Violation> {
            let kept = list.into_iter().filter(|v| !v.file.starts_with("/old"));
            kept.collect()
        };
        let end = |rules: &[Vec<Violation>], failed_files: usize, by: (bool, bool), eess: bool| {
            let mut session = Session::new("/r");
            let mut check = Check {
                tool: if eess { "eess" } else { "eess-ts" }.to_string(),
                ..plain(OutputFormat::Terminal)
            };
            let receipts = rules.iter().cloned();
            let receipts = receipts.map(|found| CollectResult::new(found, Evidence::examined(1)));
            check.rule_file(&mut session, "rules.py", receipts.collect());
            let filters = RunFilters {
                known: by.0.then_some(&known as &KnownFilter),
                changed: by.1.then_some(RunChanged {
                    filter: &changed,
                    size: Some(1),
                    base: Some("main"),
                }),
            };
            let ending = Ending::Command(Summary {
                tool: &check.tool,
                rules: check.rule_count,
                files: check.files,
                failed_rules: check.failed_rules + failed_files,
                rule_spans: &check.rule_spans,
                elapsed_ms: 5,
                says_held_back: eess,
            });
            let format = OutputFormat::Terminal;
            let done = finish_run(
                &mut session,
                check.collected,
                format,
                &filters,
                &ending,
                None,
            );
            (done.errors, summary_line(&session.stderr).to_string())
        };
        let old = [vec![of("a", "/known/a.py")], vec![of("b", "/known/b.py")]];
        let three = |third: Vec<Violation>| [old[0].clone(), old[1].clone(), third];
        let none = (false, false);
        let baseline = (true, false);
        // Nothing held back.
        assert_eq!(
            end(&three(Vec::new()), 0, none, true),
            (
                2,
                "✗ eess — 3 rules across 1 file · 2 of 3 rules failing · 2 violations (5ms)"
                    .to_string()
            )
        );
        // Some held back, and none new.
        assert_eq!(
            end(&three(Vec::new()), 0, baseline, true),
            (
                0,
                "✓ eess — 3 rules across 1 file · 0 failing · 2 held back by the baseline (5ms)"
                    .to_string()
            )
        );
        // Some held back, and one new.
        let new = three(vec![of("c", "/new.py")]);
        assert_eq!(
            end(&new, 0, baseline, true),
            (1, "✗ eess — 3 rules across 1 file · 1 of 3 rules failing · 1 violation · 2 held back by the baseline (5ms)".to_string())
        );
        assert_eq!(
            end(&new, 0, baseline, false),
            (
                1,
                "✗ eess-ts — 3 rules across 1 file · 1 of 3 rules failing · 1 violation (5ms)"
                    .to_string()
            )
        );
        assert_eq!(
            end(&new, 0, none, false),
            (
                3,
                "✗ eess-ts — 3 rules across 1 file · 3 of 3 rules failing · 3 violations (5ms)"
                    .to_string()
            )
        );
        // One of a rule's two held back: it has one left, and fails.
        let half = [
            vec![of("a", "/known/a.py"), of("a", "/new.py")],
            old[1].clone(),
        ];
        assert_eq!(
            end(&half, 0, baseline, true).1,
            "✗ eess — 2 rules across 1 file · 1 of 2 rules failing · 1 violation · 2 held back by the baseline (5ms)"
        );
        // A rule file that failed is counted beside them, whatever the filters took.
        assert!(
            end(&new, 1, baseline, true)
                .1
                .contains("· 2 of 3 rules failing · 1 violation ·"),
            "{}",
            end(&new, 1, baseline, true).1
        );
        // Every rule's findings taken, and one finding left that is no rule's (the baseline's of
        // itself, which no filter takes): no rule is failing, and the run fails on that one.
        let own = |list| Ok(knowing(of("eess-ts: baseline", "/baseline.json"), list));
        let mut session = Session::new("/r");
        let mut check = plain(OutputFormat::Terminal);
        let receipts = old.iter().cloned();
        let receipts = receipts.map(|found| CollectResult::new(found, Evidence::examined(1)));
        check.rule_file(&mut session, "rules.ts", receipts.collect());
        let filters = RunFilters {
            known: Some(&own as &KnownFilter),
            changed: None,
        };
        let ending = Ending::Command(Summary {
            tool: "eess-ts",
            rules: 2,
            files: 1,
            failed_rules: check.failed_rules,
            rule_spans: &check.rule_spans,
            elapsed_ms: 5,
            says_held_back: false,
        });
        let format = OutputFormat::Terminal;
        let done = finish_run(
            &mut session,
            check.collected,
            format,
            &filters,
            &ending,
            None,
        );
        assert_eq!(done.errors, 1);
        assert_eq!(
            summary_line(&session.stderr),
            "✗ eess-ts — 2 rules across 1 file · 0 of 2 rules failing · 1 violation (5ms)"
        );
        // The diff's filter takes a rule's findings whole too, alone and after the baseline's.
        let unchanged = three(vec![of("c", "/old/c.py"), of("c", "/new.py")]);
        assert!(
            end(&unchanged, 0, (false, true), false)
                .1
                .contains("· 3 of 3 rules failing · 3 violations")
        );
        let both = [
            old[0].clone(),
            vec![of("b", "/old/b.py")],
            vec![of("c", "/new.py")],
        ];
        assert!(
            end(&both, 0, (true, true), false)
                .1
                .contains("· 1 of 3 rules failing · 1 violation")
        );
        assert!(
            end(&both, 0, (false, true), false)
                .1
                .contains("· 2 of 3 rules failing · 2 violations")
        );
    }

    /// A check with no baseline and no diff, in `format`.
    fn plain(format: OutputFormat) -> Check {
        Check::unfiltered("eess-ts", format)
    }

    /// What a baseline that knows every file under `/known` leaves of `list`, behind `said`, the
    /// one finding it makes of itself, which no filter takes.
    fn knowing(said: Violation, list: Vec<Violation>) -> Vec<Violation> {
        let said = Violation {
            bypass_filters: true,
            ..said
        };
        let kept = list.into_iter().filter(|v| !v.file.starts_with("/known"));
        std::iter::once(said).chain(kept).collect()
    }

    /// The summary line a terminal check ends with.
    fn summary_line(stderr: &str) -> &str {
        stderr
            .lines()
            .rfind(|l| l.contains(" — "))
            .unwrap_or_default()
    }

    /// `ms < 1000 ? '<ms>ms' : '<s.ss>s'`, at the edge.
    #[test]
    fn elapsed_is_milliseconds_below_a_second_and_seconds_from_one() {
        assert_eq!(elapsed(0), "0ms");
        assert_eq!(elapsed(999), "999ms");
        assert_eq!(elapsed(1000), "1.00s");
        assert_eq!(elapsed(1234), "1.23s");
    }

    /// The terminal summary counts files, rules and failing rules: a rule file that failed to load
    /// fails one rule, one that contributed none fails one, a builder that threw fails one, and one
    /// whose receipt holds findings fails one; a passing builder counts as a rule only.
    #[test]
    fn the_terminal_summary_counts_every_kind_of_failing_rule() {
        let mut session = Session::new("/nonexistent-eess-kernel-cli-tests");
        let mut check = plain(OutputFormat::Terminal);
        check.found(
            &mut session,
            "broken.ts",
            RuleFile::Failed(vec![v("/broken.ts")]),
        );
        check.found(&mut session, "empty.ts", RuleFile::Loaded(Vec::new()));
        check.found(
            &mut session,
            "rules.ts",
            RuleFile::Loaded(vec![
                Err(vec![v("/thrown.ts")]),
                Ok(CollectResult::new(vec![v("/a.ts")], Evidence::examined(1))),
                Ok(CollectResult::new(Vec::new(), Evidence::examined(1))),
            ]),
        );
        let code = check.finish(&mut session, 1500);
        assert_eq!(code, 1);
        assert_eq!(
            summary_line(&session.stderr),
            "✗ eess-ts — 3 rules across 3 files · 4 of 3 rules failing · 4 violations (1.50s)",
            "{}",
            session.stderr
        );
    }

    /// One file, one passing rule: the singulars, no warning note, and the time.
    #[test]
    fn a_passing_terminal_summary_names_no_warnings_when_there_are_none() {
        let mut session = Session::new("/nonexistent-eess-kernel-cli-tests");
        let mut check = plain(OutputFormat::Terminal);
        check.rule_file(
            &mut session,
            "rules.ts",
            vec![CollectResult::new(Vec::new(), Evidence::examined(1))],
        );
        assert_eq!(check.finish(&mut session, 12), 0);
        assert_eq!(
            summary_line(&session.stderr),
            "✓ eess-ts — 1 rule across 1 file · 0 failing (12ms)",
            "{}",
            session.stderr
        );
    }

    /// A warning is counted apart from the errors and does not fail the run.
    #[test]
    fn a_warning_is_noted_in_the_summary_and_passes() {
        let mut session = Session::new("/nonexistent-eess-kernel-cli-tests");
        let mut check = plain(OutputFormat::Terminal);
        let warning = Violation {
            severity: Some(crate::violation::Severity::Warn),
            ..v("/a.ts")
        };
        check.rule_file(
            &mut session,
            "rules.ts",
            vec![CollectResult::new(vec![warning], Evidence::examined(1))],
        );
        assert_eq!(check.finish(&mut session, 12), 0);
        assert_eq!(
            summary_line(&session.stderr),
            "✓ eess-ts — 1 rule across 1 file · 0 failing · 1 warning (12ms)",
            "{}",
            session.stderr
        );
    }

    /// The comment-suppression notice is said on the terminal, and json says neither it nor the
    /// summary line on stderr.
    #[test]
    fn json_keeps_stderr_free_of_the_notices_and_the_summary() {
        let run = |format| {
            let mut session = Session::new("/nonexistent-eess-kernel-cli-tests");
            let mut check = plain(format);
            check.rule_file(
                &mut session,
                "rules.ts",
                vec![CollectResult::new(Vec::new(), Evidence::examined(1))],
            );
            session.record_comment_suppression("no-cycles", "src/a.ts");
            check.finish(&mut session, 12);
            session.stderr
        };
        let terminal = run(OutputFormat::Terminal);
        assert!(
            terminal.contains("suppressed by inline // eess-exclude comments"),
            "{terminal}"
        );
        assert!(terminal.contains("✓ eess-ts — "), "{terminal}");
        let json = run(OutputFormat::Json);
        assert!(!json.contains("eess-exclude"), "{json}");
        assert!(!json.contains(" — "), "{json}");
    }

    /// A folder of this test's own, under the system's temporary folder.
    fn own_dir(test: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-cli-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// `runBaseline` accepts what the rules find and exits 0 when every finding could be baselined.
    #[test]
    fn a_baseline_of_ordinary_findings_is_written_and_passes() {
        let dir = own_dir("baseline-passes");
        let cwd = dir.to_string_lossy().into_owned();
        let mut session = Session::new(cwd.as_str());
        let code = run_baseline(
            &mut session,
            "eess-ts",
            vec![(
                "rules.ts".to_string(),
                vec![CollectResult::new(
                    vec![v(&format!("{cwd}/a.ts"))],
                    Evidence::examined(1),
                )],
            )],
            "baseline.json",
        );
        let written = dir.join("baseline.json").exists();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(code, 0, "{}", session.stdout);
        assert!(written);
        assert!(
            session.stdout.contains("Written to: baseline.json"),
            "{}",
            session.stdout
        );
        assert!(
            !session.stdout.contains("could NOT be baselined"),
            "{}",
            session.stdout
        );
    }

    /// A finding that bypasses the filters cannot be baselined: it is listed and the run fails.
    #[test]
    fn a_rule_file_with_no_rules_cannot_be_baselined_and_fails() {
        let dir = own_dir("baseline-refuses");
        let cwd = dir.to_string_lossy().into_owned();
        let mut session = Session::new(cwd.as_str());
        let code = run_baseline_found(
            &mut session,
            "eess-ts",
            vec![
                ("empty.ts".to_string(), RuleFile::Loaded(Vec::new())),
                (
                    "broken.ts".to_string(),
                    RuleFile::Failed(vec![v(&format!("{cwd}/b.ts"))]),
                ),
            ],
            "baseline.json",
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(code, 1, "{}", session.stdout);
        assert!(
            session.stdout.contains(
                "1 finding(s) could NOT be baselined — each reports a rule whose verdict cannot be checked"
            ),
            "{}",
            session.stdout
        );
        assert!(
            session
                .stdout
                .contains("  - empty.ts: eess-ts: rule file: This rule file loaded without error"),
            "{}",
            session.stdout
        );
    }

    /// The other two commands that end a run fold as `check` does (ADR-028): a waiver that a rule of the run spent is
    /// not among what could not be baselined, nor among what `--fix` leaves; one that no rule spent is, once.
    #[test]
    fn a_baseline_and_a_fix_fold_a_waiver_that_another_rule_of_its_id_spent() {
        let dir = own_dir("stale-folded");
        let found = |receipts: usize| {
            let receipt = || CollectResult::new(vec![stale()], Evidence::examined(1));
            let builders = (0..receipts).map(|_| Ok(receipt())).collect();
            vec![("rules.ts".to_string(), RuleFile::Loaded(builders))]
        };
        let ended = |spent: bool, fix: bool| {
            let mut session = Session::new(dir.to_string_lossy().as_ref());
            if spent {
                spend(&mut session);
            }
            let code = if fix {
                run_fix_found(&mut session, "eess-ts", found(2), false, &dir).unwrap()
            } else {
                let code =
                    run_baseline_found(&mut session, "eess-ts", found(2), "folded-baseline.json");
                usize::try_from(code).unwrap()
            };
            (
                code,
                session.stdout.matches("This waiver waives nothing").count(),
                session.stdout,
            )
        };
        for fix in [false, true] {
            let (code, times, out) = ended(true, fix);
            assert_eq!((code, times), (0, 0), "{out}");
            let (code, times, out) = ended(false, fix);
            assert_eq!((code, times), (1, 1), "{out}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `baseline` lists a waiver that waives nothing by its line, and says what to do about it, for its remedy is an edit at
    /// the comment: two in one file are two rows. `check --fix` lists none of an id whose other rule's file did not load.
    #[test]
    fn a_baseline_lists_each_waiver_by_its_line_and_a_fix_none_beside_a_file_that_did_not_load() {
        let dir = own_dir("stale-listed");
        let loaded = || {
            let other_line = Violation { line: 9, ..stale() };
            let receipt = CollectResult::new(vec![stale(), other_line], Evidence::examined(1));
            ("rules.ts".to_string(), RuleFile::Loaded(vec![Ok(receipt)]))
        };
        let mut session = Session::new(dir.to_string_lossy().as_ref());
        run_baseline_found(&mut session, "eess-ts", vec![loaded()], "listed.json");
        let out = session.stdout;
        for line in [3, 9] {
            let row = format!("  - /r/shared.ts:{line}: r: This waiver waives nothing: ");
            assert_eq!(out.matches(&row).count(), 1, "{out}");
        }
        assert_eq!(
            out.matches("\n    Fix: Remove the comment").count(),
            2,
            "{out}"
        );
        // Not among the rules whose verdict cannot be checked: these judged.
        assert!(
            out.contains("\n2 waiver comment(s) could NOT be baselined")
                && !out.contains("cannot be checked"),
            "{out}"
        );
        let failed = said("eess-ts", &Session::new("/r")).failure(
            &crate::rule_file::Met::at_first_line("/r/other.ts", 2.0),
            &crate::rule_file::Thrown::Error {
                message: "no registry".into(),
            },
        );
        let files = vec![
            loaded(),
            ("/r/other.ts".to_string(), RuleFile::Failed(vec![failed])),
        ];
        let mut session = Session::new(dir.to_string_lossy().as_ref());
        let code = run_fix_found(&mut session, "eess-ts", files, false, &dir).unwrap();
        assert_eq!(code, 1);
        assert!(
            !session.stdout.contains("waives nothing"),
            "{}",
            session.stdout
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 1163: a run that could not judge every rule leaves a baseline that would lose entries as it is,
    /// and makes none where it judged nothing. It said "1 → 0 entries", and the accepted finding was gone.
    #[test]
    fn a_baseline_is_not_written_over_what_a_run_could_not_judge() {
        let dir = own_dir("baseline-kept");
        let cwd = dir.to_string_lossy().into_owned();
        let found = |name: &str| v(&format!("{cwd}/{name}"));
        let refusal = || Violation {
            message: "not judged".to_string(),
            suggestion: Some("mend a.ts".to_string()),
            bypass_filters: true,
            ..Violation::default()
        };
        let judged =
            |findings: Vec<Violation>| Ok(CollectResult::new(findings, Evidence::examined(1)));
        let run = |builders: Vec<Result<CollectResult, Vec<Violation>>>| {
            let mut session = Session::new(cwd.as_str());
            let files = vec![("r.ts".to_string(), RuleFile::Loaded(builders))];
            let code = run_baseline_found(&mut session, "eess-ts", files, "b.json");
            let held = std::fs::read_to_string(dir.join("b.json")).ok();
            let count = held.map(|text| {
                let file: serde_json::Value = serde_json::from_str(&text).unwrap();
                file["count"].as_u64().unwrap()
            });
            (code, session.stdout, count)
        };

        let (code, said, count) = run(vec![Err(vec![refusal()])]);
        assert_eq!((code, count), (1, None), "{said}");
        assert!(
            said.starts_with("Baseline NOT written. No rule was judged"),
            "{said}"
        );
        assert!(said.contains("not judged\n    Fix: mend a.ts\n"), "{said}");

        assert_eq!(run(vec![judged(vec![found("a.ts")])]).2, Some(1));
        let (code, said, count) = run(vec![Err(vec![refusal()])]);
        assert_eq!((code, count), (1, Some(1)), "{said}");
        assert!(
            said.starts_with("Baseline NOT written: b.json is as it was, 1 entry. No rule"),
            "{said}"
        );
        let (code, said, count) = run(vec![judged(Vec::new()), Err(vec![refusal()])]);
        assert_eq!((code, count), (1, Some(1)), "{said}");
        assert!(said.contains("did not find 1 of what it accepts"), "{said}");

        // Nothing is lost, so what the other rules found is written (bug 0025); and what was mended is let go.
        let both = || {
            vec![
                found("a.ts"),
                Violation {
                    element: "g".to_string(),
                    ..found("c.ts")
                },
            ]
        };
        let (code, said, count) = run(vec![judged(both()), Err(vec![refusal()])]);
        assert_eq!((code, count), (1, Some(2)), "{said}");
        assert!(said.contains("could NOT be baselined"), "{said}");
        let waiver = || Violation {
            message: "states no reason".to_string(),
            ..refusal()
        };
        let (code, said, count) = run(vec![judged(vec![found("a.ts"), waiver()])]);
        assert_eq!((code, count), (1, Some(1)), "{said}");
        let undecided = Evidence {
            undecided: 1,
            ..Evidence::examined(2)
        };
        let part = CollectResult::new(vec![refusal()], undecided);
        let (code, said, count) = run(vec![Ok(part)]);
        assert_eq!((code, count), (1, Some(1)), "{said}");
        assert!(said.contains("did not find 1 of what it accepts"), "{said}");
        let (code, said, count) = run(vec![judged(Vec::new())]);
        assert_eq!((code, count), (0, Some(0)), "{said}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Where bug 1163 and ADR-028 meet: a rule that threw for a waiver or an entry alone was judged, so what it no longer finds
    /// is let go; and where the baseline is left as it was, both are listed apart from the rules that could not be judged.
    #[test]
    fn a_waiver_left_over_is_no_reason_to_leave_the_baseline_and_is_listed_where_it_is_left() {
        let dir = own_dir("baseline-waivers");
        let mut accepted = v("/r/a.ts");
        accepted.element = "accepted".to_string();
        let run = |builders: Vec<Result<CollectResult, Vec<Violation>>>| {
            let mut session = Session::new(dir.to_string_lossy().as_ref());
            let files = vec![("rules.ts".to_string(), RuleFile::Loaded(builders))];
            let code = run_baseline_found(&mut session, "eess-ts", files, "b.json");
            (code, session.stdout)
        };
        let judged = |found: Vec<Violation>| Ok(CollectResult::new(found, Evidence::examined(1)));
        let listed = |out: &str| {
            let at = |of: &str| out.find(of);
            (
                at("\n1 waiver comment(s) could NOT"),
                at("\n1 exclusion(s) could NOT"),
            )
        };
        for thrown in [stale(), unused()] {
            assert_eq!(run(vec![judged(vec![accepted.clone()])]).0, 0);
            let (code, out) = run(vec![Err(vec![thrown])]);
            assert_eq!(code, 1, "{out}");
            assert!(out.contains("1 → 0 entries"), "{out}");
            assert!(!out.contains("NOT written"), "{out}");
            assert!(listed(&out) != (None, None), "{out}");
        }

        assert_eq!(run(vec![judged(vec![accepted])]).0, 0);
        let refusal = Violation {
            message: "not judged".to_string(),
            suggestion: Some("mend a.ts".to_string()),
            bypass_filters: true,
            ..Violation::default()
        };
        let (code, out) = run(vec![judged(vec![stale(), unused()]), Err(vec![refusal])]);
        assert_eq!(code, 1, "{out}");
        assert!(out.starts_with("Baseline NOT written: b.json"), "{out}");
        let (waiver, entry) = listed(&out);
        let refused = out.find("not judged\n    Fix: mend a.ts\n");
        assert!(
            refused.is_some() && refused < waiver && waiver < entry,
            "{out}"
        );
        assert_eq!(out.matches("nothing: ").count(), 2, "{out}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Errors and warnings side by side: the warning note follows the violation count.
    #[test]
    fn a_failing_summary_counts_its_warnings_apart() {
        let mut session = Session::new("/nonexistent-eess-kernel-cli-tests");
        let mut check = plain(OutputFormat::Terminal);
        let warning = Violation {
            severity: Some(crate::violation::Severity::Warn),
            ..v("/b.ts")
        };
        check.rule_file(
            &mut session,
            "rules.ts",
            vec![CollectResult::new(
                vec![v("/a.ts"), warning],
                Evidence::examined(2),
            )],
        );
        assert_eq!(check.finish(&mut session, 12), 1);
        assert_eq!(
            summary_line(&session.stderr),
            "✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 1 violation · 1 warning (12ms)",
            "{}",
            session.stderr
        );
    }

    /// `requireRuleFiles`
    #[test]
    fn no_rule_files_names_where_to_set_them() {
        assert_eq!(
            no_rule_files("eess-ts.config.ts"),
            "Error: No rule files specified. Pass rule files as arguments or set them in eess-ts.config.ts."
        );
    }

    /// `eess-ts baseline` whose file cannot be written stops on Node's error for the write, says
    /// nothing on stdout and exits 1 (finding 5044): eess-ts's `generateBaseline` throws
    /// `EISDIR: illegal operation on a directory, open '<path>'` for an output that is a folder.
    #[test]
    fn a_baseline_that_cannot_be_written_is_an_error_not_a_success() {
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-unwritable-{}", std::process::id()));
        let output = dir.join("baseline.json");
        std::fs::create_dir_all(&output).unwrap();
        let mut session = Session::new(dir.to_string_lossy().into_owned());
        let receipt = CollectResult::new(vec![v("/a.ts")], Evidence::examined(1));
        let code = run_baseline(
            &mut session,
            "eess-ts",
            vec![("rules.ts".to_string(), vec![receipt])],
            "baseline.json",
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            (code, session.stdout.as_str(), session.stderr.as_str()),
            (
                1,
                "",
                format!(
                    "EISDIR: illegal operation on a directory, open '{}'\n",
                    output.display()
                )
                .as_str()
            )
        );
    }

    /// A command that says so names how many findings its baseline held back, beside the summary's
    /// other counts (plan 1063): what the filters may not take is not counted, a run with no
    /// baseline says none, and a command that does not say it (eess-ts's, whose line is stock's)
    /// says none either.
    #[test]
    fn a_summary_says_how_many_findings_the_baseline_held_back() {
        let error = |file: &str| Violation {
            severity: Some(crate::violation::Severity::Error),
            ..v(file)
        };
        let unfilterable = Violation {
            bypass_filters: true,
            ..error("/cause.py")
        };
        let end = |says_held_back: bool, with_baseline: bool| {
            let mut session = Session::new("/r");
            // A baseline that knows `/known-*`, and says one finding of its own.
            let known = |list| Ok(knowing(error("/baseline.json"), list));
            let filters = RunFilters {
                known: with_baseline.then_some(&known as &KnownFilter),
                changed: None,
            };
            let ending = Ending::Command(Summary {
                tool: "eess",
                rules: 1,
                files: 1,
                failed_rules: 1,
                rule_spans: &[],
                elapsed_ms: 5,
                says_held_back,
            });
            let found = vec![
                error("/known-a.py"),
                error("/known-b.py"),
                error("/new.py"),
                unfilterable.clone(),
            ];
            let format = OutputFormat::Terminal;
            let done = finish_run(&mut session, found, format, &filters, &ending, None);
            (done.errors, session.stderr.clone())
        };
        let (errors, said) = end(true, true);
        assert_eq!(errors, 3, "the new one, the cause, and the baseline's own");
        assert!(
            said.contains("· 3 violations · 2 held back by the baseline (5ms)"),
            "{said}"
        );
        let (errors, said) = end(true, false);
        assert_eq!(errors, 4);
        assert!(!said.contains("held back"), "{said}");
        assert!(!end(false, true).1.contains("held back"));
        // A green says it too, after its warnings: the number the green rests on.
        let summary = Summary {
            tool: "eess",
            rules: 2,
            files: 1,
            failed_rules: 0,
            rule_spans: &[],
            elapsed_ms: 5,
            says_held_back: true,
        };
        assert_eq!(
            summary.line_holding(0, 1, Some(328)),
            "\n✓ eess — 2 rules across 1 file · 0 failing · 1 warning · 328 held back by the baseline (5ms)\n"
        );
        assert_eq!(
            summary.line_holding(0, 0, Some(0)),
            "\n✓ eess — 2 rules across 1 file · 0 failing · 0 held back by the baseline (5ms)\n"
        );
        assert_eq!(summary.line(0, 0), summary.line_holding(0, 0, None));
    }

    /// `checkAll` under a caller that aggregates (bug 0203): the errors ride the throw, so only the
    /// warning is written, and a clean run in JSON writes no document; with no caller aggregating,
    /// everything is written and a clean JSON run is still a document. No summary line either way.
    #[test]
    fn check_all_leaves_what_rides_the_throw_to_a_caller_that_aggregates() {
        let warned = Violation {
            severity: Some(crate::violation::Severity::Warn),
            ..v("/w.ts")
        };
        let end = |found: Vec<Violation>, aggregating: bool, format: OutputFormat| {
            let mut session = Session::new("/r");
            let none = RunFilters {
                known: None,
                changed: None,
            };
            let ending = Ending::CheckAll { aggregating };
            let done = finish_run(&mut session, found, format, &none, &ending, None);
            (
                done.errors,
                done.written,
                session.stdout.clone(),
                session.stderr.clone(),
            )
        };
        let (errors, written, _, err) = end(
            vec![v("/e.ts"), warned.clone()],
            true,
            OutputFormat::Terminal,
        );
        assert_eq!((errors, written), (1, 1));
        assert!(
            err.contains("violation in /w.ts") && !err.contains("/e.ts"),
            "{err}"
        );
        assert!(!err.contains("eess-ts —"), "{err}");
        let (_, written, out, err) = end(vec![v("/e.ts"), warned], false, OutputFormat::Terminal);
        assert_eq!(written, 2);
        assert!(
            err.contains("/e.ts") && err.contains("/w.ts") && out.is_empty(),
            "{err}"
        );
        assert_eq!(end(Vec::new(), true, OutputFormat::Json).2, "");
        assert!(
            end(Vec::new(), false, OutputFormat::Json)
                .2
                .contains("\"summary\"")
        );
    }

    /// eess-mermaid's run (`runCheck`): its summary line in each of its three forms, and what it
    /// returns, the rules that failed and the rule-file findings.
    #[test]
    fn a_reporting_run_counts_failing_rules_and_rule_file_findings_apart() {
        let mut session = Session::new("/r");
        let mut run = Reporting::default();
        let line = |run: &Reporting, files| run.line("eess-mermaid", files, 12);
        assert_eq!(
            line(&run, 1),
            "\n✓ eess-mermaid — 0 rules across 1 file · 0 failing (12ms)\n"
        );
        let finding = Violation {
            bypass_filters: true,
            ..v("rules.ts")
        };
        run.file_finding(&mut session, finding, OutputFormat::Terminal, None);
        assert_eq!(
            line(&run, 2),
            "\n✗ eess-mermaid — 0 rules across 2 files · 1 rule-file finding (12ms)\n"
        );
        let passing = CollectResult::new(Vec::new(), Evidence::examined(1));
        run.rule(
            &mut session,
            "rules.ts",
            passing,
            OutputFormat::Terminal,
            None,
        );
        let failing = CollectResult::new(vec![v("/a.ts")], Evidence::examined(1));
        run.rule(
            &mut session,
            "rules.ts",
            failing,
            OutputFormat::Terminal,
            None,
        );
        assert_eq!(
            line(&run, 2),
            "\n✗ eess-mermaid — 1 of 2 rules across 2 files failing · 1 rule-file finding (12ms)\n"
        );
        assert_eq!(run.count(), 2);
        assert!(
            session.stderr.contains("violation in /a.ts"),
            "{}",
            session.stderr
        );
    }

    /// eess-mermaid's command reports each rule as it comes, so a report in JSON holds its own rule's entry alone, and the lines
    /// for a person are of all of them, at the end. The replay of a recorded run says none of it, and a watched run's next says
    /// its own.
    #[test]
    fn a_reporting_run_says_what_each_rule_looked_at_at_its_end() {
        use crate::notes::Looked;
        let of = |id: &str, examined, found: Vec<Violation>| {
            let looked = Looked::at_part(("r", Some(id)), examined, Some(9), "diagram classes");
            CollectResult::new(found, Evidence::looked(looked))
        };
        let run = |mut run: Reporting, format| {
            let mut session = Session::new("/r");
            for receipt in [
                of("a", 2, vec![v("/a.mmd")]),
                CollectResult::new(Vec::new(), Evidence::examined(1)),
                of("b", 9, vec![v("/b.mmd")]),
            ] {
                run.rule(&mut session, "rules.ts", receipt, format, None);
            }
            assert_eq!(run.count(), 2);
            let mut end = Session::new("/r");
            run.say_notes(&mut end, format);
            assert!(end.notes().is_empty() && run.notes.is_empty());
            (session, end)
        };
        const LINES: &str = "  what each rule looked at (1 other rule does not say):\n    2 of 9 diagram classes: `a`\n    all 9 diagram classes: `b`\n";
        let (session, end) = run(Reporting::of_command(), OutputFormat::Terminal);
        assert!(!session.stderr.contains("looked at"), "{}", session.stderr);
        assert_eq!(end.stderr, LINES);
        let (_, end) = run(Reporting::of_command(), OutputFormat::Github);
        assert_eq!(end.stdout, LINES);
        let (session, end) = run(Reporting::of_command(), OutputFormat::Json);
        assert_eq!((end.stdout.as_str(), end.stderr.as_str()), ("", ""));
        let documents = serde_json::Deserializer::from_str(&session.stdout);
        let entries: Vec<serde_json::Value> = documents
            .into_iter::<serde_json::Value>()
            .map(|document| document.unwrap()["rules"].clone())
            .collect();
        let entry = |id: &str, examined: u32| serde_json::json!([{ "rule": "r", "ruleId": id, "examined": examined, "of": 9, "unit": "diagram classes" }]);
        assert_eq!(entries, [entry("a", 2), entry("b", 9)]);
        let (_, end) = run(Reporting::default(), OutputFormat::Terminal);
        assert_eq!(end.stderr, "");
    }

    /// What waits for the end of such a run is of several rules, and its report in JSON holds the entry of each that it tells of,
    /// in their order: not that of a rule that passed, or of one that has been reported.
    #[test]
    fn what_a_reporting_run_says_at_its_end_holds_the_entries_of_its_rules() {
        use crate::notes::Looked;
        let of = |id: &str, examined, found: Vec<Violation>| {
            let looked = Looked::at_part(("r", Some(id)), examined, Some(9), "diagram classes");
            CollectResult::new(found, Evidence::looked(looked))
        };
        let left_over = |id: &str| Violation {
            rule_id: Some(id.into()),
            ..unused()
        };
        let mut session = Session::new("/r");
        let mut run = Reporting::of_command();
        for receipt in [
            of("a", 2, vec![left_over("a")]),
            of("b", 3, Vec::new()),
            of("c", 4, vec![left_over("c"), v("/c.mmd")]),
            of("d", 5, vec![left_over("d")]),
        ] {
            run.rule(&mut session, "rules.ts", receipt, OutputFormat::Json, None);
        }
        run.end(&mut session, OutputFormat::Json);
        assert_eq!((run.count(), session.notes().len()), (3, 0));
        let documents = serde_json::Deserializer::from_str(&session.stdout);
        let entries: Vec<Vec<String>> = documents
            .into_iter::<serde_json::Value>()
            .map(|document| {
                let document = document.unwrap();
                let rules = document["rules"].as_array().unwrap().iter();
                rules.map(|one| one["ruleId"].to_string()).collect()
            })
            .collect();
        assert_eq!(entries, [vec!["\"c\""], vec!["\"a\"", "\"d\""]]);
    }

    /// `check --fix` over overlapping fixes, against stock's recorded answer: the host case
    /// `cli-commands-end-of-a-run` (`cases/host/eess-ts.json`, `fix-dry` and `fix-apply`), its
    /// rule file `fixable` as `record/ts-host-scenarios.mjs` writes it (`rules/r1.mjs`: an
    /// identical fix twice, two that overlap, one in another file, a finding with no fix, and a
    /// rule's configuration finding).
    #[test]
    fn overlapping_fixes_are_skipped_and_said_as_stock_says_them() {
        // The file holds half of a surrogate pair alone in other cases: read as the seam reads it.
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../conformance/cases/host/eess-ts.json"
        ))
        .unwrap();
        let text = crate::carried::request(&text).unwrap().unwrap_or(text);
        let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
        let case = doc["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["key"] == "cli-commands-end-of-a-run")
            .unwrap();
        let base =
            std::env::temp_dir().join(format!("eess-kernel-fix-overlap-{}", std::process::id()));
        let at = |rel: &str| base.join(rel).display().to_string();
        let found = |file: &str, line: u32, fix: Option<(usize, usize, &str, &str)>| -> Violation {
            let mut v = Violation {
                rule: "r".to_string(),
                element: "E".to_string(),
                file: file.to_string(),
                line,
                message: format!("in {file}\nsecond line"),
                ..Violation::default()
            };
            v.fix = fix.map(
                |(start, end, replacement, describe)| crate::apply_fixes::Fix {
                    file: at(if describe == "upper two" {
                        "docs/b.md"
                    } else {
                        "docs/a.md"
                    }),
                    start,
                    end,
                    replacement: replacement.to_string(),
                    describe: describe.to_string(),
                },
            );
            v
        };
        for (run, write) in [("fix-dry", false), ("fix-apply", true)] {
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(base.join("docs")).unwrap();
            std::fs::write(base.join("docs/a.md"), "hello world, hello moon\n").unwrap();
            std::fs::write(base.join("docs/b.md"), "one two three\n").unwrap();
            let fixable = CollectResult::new(
                vec![
                    found(
                        "docs/a.md",
                        2,
                        Some((0, 5, "HELLO", "upper the first hello")),
                    ),
                    found(
                        "docs/a.md",
                        2,
                        Some((0, 5, "HELLO", "upper the first hello")),
                    ),
                    found(
                        "docs/a.md",
                        2,
                        Some((13, 18, "HELLO", "upper the second hello")),
                    ),
                    found(
                        "docs/a.md",
                        2,
                        Some((15, 20, "X", "overlaps the second hello")),
                    ),
                    found("docs/b.md", 2, Some((4, 7, "TWO", "upper two"))),
                    found("src/a.ts", 3, None),
                ],
                crate::collect_result::Evidence::examined(1),
            );
            let about = Violation {
                rule: "about the rule".to_string(),
                rule_id: Some("preset/x/option".to_string()),
                bypass_filters: true,
                ..found("", 2, None)
            };
            let about =
                CollectResult::new(vec![about], crate::collect_result::Evidence::examined(1));
            let mut session = Session::new(base.display().to_string());
            let files = vec![(
                "rules/r1.mjs".to_string(),
                RuleFile::Loaded(vec![Ok(fixable), Ok(about)]),
            )];
            let count = run_fix_found(&mut session, "eess-ts", files, write, &base).unwrap();
            let stock = &case["answer"][run];
            assert_eq!(serde_json::json!(count), stock["value"], "{run}");
            assert_eq!(session.stdout, stock["stdout"], "{run}");
            assert_eq!(session.stderr, stock["stderr"], "{run}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
