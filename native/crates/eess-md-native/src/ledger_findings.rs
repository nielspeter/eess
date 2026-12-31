//! The ledger gate's side of the kernel (`eess-kernel-native`): a finding and a receipt as this gate
//! holds them, handed to the kernel's `mergeCollectResults`, evidence gate, vacuity findings and
//! `applyFilters`. What is decided is decided there; here are the two shapes and the builder's
//! conversions between them and the kernel's.
use crate::num::{i64_of, u32_of, u64_of};

use eess_kernel::collect_result::{
    CollectResult, Each, Evidence, merge_collect_results, merge_collect_results_in,
};
use eess_kernel::filters::{Flavor, NamesNone, ReadFiles, RuleContext, WaiverSource, Waivers};
use eess_kernel::notes::Looked;
use eess_kernel::report::with_evidence_gate;
use eess_kernel::terminal::TerminalRule;
use eess_kernel::{Session, Violation};

#[derive(Clone, Debug, Default)]
pub struct V {
    pub rule: String,
    pub rule_id: Option<String>,
    pub element: String,
    pub file: String,
    pub line: u64,
    pub message: String,
    pub bypass: bool,
    /// The members only the machine-readable report prints (`--format json`).
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    pub code_frame: Option<String>,
    pub severity: Option<eess_kernel::violation::Severity>,
    /// The keys of the object eess-md's constructor writes, in its order (`Violation::keys`, finding
    /// 4496): the ledger's own literal for [`V::plain`], the kernel's for a finding it made; how the
    /// host writes the finding, never what it says.
    pub keys: Option<Vec<&'static str>>,
}

/// The keys of `rules/ledger.ts`'s findings (its `v()` and the literals beside it), in their order: a
/// `suggestion` is written after them when the finding has one.
const LEDGER_KEYS: [&str; 6] = ["rule", "element", "file", "line", "message", "because"];

impl V {
    pub fn plain(rule: &str, element: &str, file: &str, line: u64, message: String) -> Self {
        Self {
            rule: rule.to_string(),
            rule_id: None,
            element: element.to_string(),
            file: file.to_string(),
            line,
            message,
            bypass: false,
            keys: Some(LEDGER_KEYS.to_vec()),
            ..Self::default()
        }
    }
    /// The finding with its `because` and, when it has one, its `suggestion`.
    pub fn why(mut self, because: Option<&str>, suggestion: Option<String>) -> Self {
        self.because = because.map(str::to_string);
        self.suggestion = suggestion;
        self
    }
    fn of(v: &Violation) -> Self {
        Self {
            rule: v.rule.clone(),
            rule_id: v.rule_id.clone(),
            element: v.element.clone(),
            file: v.file.clone(),
            line: u64::from(v.line),
            message: v.message.clone(),
            bypass: v.bypass_filters,
            because: v.because.clone(),
            suggestion: v.suggestion.clone(),
            docs: v.docs.clone(),
            code_frame: v.code_frame.clone(),
            severity: v.severity,
            keys: v.keys.clone(),
        }
    }
    pub fn violation(&self) -> Violation {
        Violation {
            rule: self.rule.clone(),
            rule_id: self.rule_id.clone(),
            element: self.element.clone(),
            file: self.file.clone(),
            line: u32_of(self.line),
            message: self.message.clone(),
            bypass_filters: self.bypass,
            because: self.because.clone(),
            suggestion: self.suggestion.clone(),
            docs: self.docs.clone(),
            code_frame: self.code_frame.clone(),
            severity: self.severity,
            keys: self.keys.clone(),
            ..Violation::default()
        }
    }
}

/// `CollectResult`
#[derive(Clone, Debug, Default)]
pub struct Receipt {
    pub v: Vec<V>,
    pub examined: u64,
    pub source_empty: bool,
    pub declared_empty: bool,
    pub not_run: bool,
    pub dead_glob: Option<String>,
    pub undecided: Option<u64>,
    /// How much each of its rules looked at (plan 1285).
    pub looked: Vec<Looked>,
}

impl Receipt {
    /// What a rule of the preset found, by its words and the id that its findings are known by, in `examined` of `of`, each a
    /// `unit`.
    pub fn of_rule(
        v: Vec<V>,
        (rule, id): (&str, &str),
        (examined, of): (usize, usize),
        unit: &str,
    ) -> Self {
        Self {
            v,
            examined: u64_of(examined),
            looked: vec![Looked::at_part((rule, Some(id)), examined, Some(of), unit)],
            ..Self::default()
        }
    }

    pub fn of(v: Vec<V>, examined: u64) -> Self {
        Self {
            v,
            examined,
            ..Self::default()
        }
    }
    fn collected(&self) -> CollectResult {
        CollectResult::new(
            self.v.iter().map(V::violation).collect(),
            Evidence {
                examined: i64_of(self.examined),
                source_empty: self.source_empty,
                declared_empty: self.declared_empty,
                not_run: self.not_run,
                dead_glob: self.dead_glob.clone(),
                undecided: i64_of(self.undecided.unwrap_or(0)),
                looked: Each::of(self.looked.clone()),
                ..Evidence::default()
            },
        )
    }
    fn from(result: &CollectResult) -> Self {
        let evidence = result.evidence.clone().unwrap_or_default();
        Self {
            v: result.violations.iter().map(V::of).collect(),
            examined: u64_of(evidence.examined.max(0)),
            source_empty: evidence.source_empty,
            declared_empty: evidence.declared_empty,
            not_run: evidence.not_run,
            dead_glob: evidence.dead_glob,
            undecided: (evidence.undecided > 0).then_some(u64_of(evidence.undecided)),
            looked: (evidence.looked.iter())
                .flat_map(|each| each.rules().cloned())
                .collect(),
        }
    }
}

/// `mergeCollectResults`, what it finds said in `words`. The second value is how many findings the merge itself appended.
pub fn merge(parts: Vec<Receipt>, words: &eess_kernel::words::Words) -> (Receipt, usize) {
    let given: usize = parts.iter().map(|p| p.v.len()).sum();
    let merged = merge_collect_results_in(
        &parts.iter().map(Receipt::collected).collect::<Vec<_>>(),
        words,
    );
    (Receipt::from(&merged), merged.len().saturating_sub(given))
}

/// `withEvidenceGate`, which is all `finishPreset(…, { report: 'return' })` does. The second value
/// is how many findings the gate appended (when it replaces the list, the whole list is its own).
pub fn evidence_gate(r: Receipt) -> (Receipt, usize) {
    let given = r.v.len();
    let gated = with_evidence_gate(r.collected());
    (Receipt::from(&gated), gated.len().saturating_sub(given))
}

/// `finishPreset(receipt, { report })`: the receipt it returns, or the violations of the
/// `ArchRuleError` it throws with the error's message. What it prints is not kept.
pub fn finish(
    r: Receipt,
    report: eess_kernel::report::ReportMode,
) -> Result<Receipt, (Vec<V>, String)> {
    use eess_kernel::report::{PresetReportOptions, finish_preset};
    let mut session = Session::new(String::new());
    match finish_preset(
        &mut session,
        r.collected(),
        &PresetReportOptions {
            report,
            ..PresetReportOptions::default()
        },
    ) {
        Ok(gated) => Ok(Receipt::from(&gated)),
        Err(error) => Err((
            error.violations.iter().map(V::of).collect(),
            error.message(),
        )),
    }
}

/// What a builder rule is, as far as the terminal cares.
pub struct Rule<'a> {
    /// The words its findings are said in: its host's.
    pub words: &'a eess_kernel::words::Words,
    pub description: &'a str,
    pub id: Option<&'a str>,
    /// `.expectEmpty()` was declared.
    pub expect_empty: bool,
    /// Every condition asserts cardinality (`notExist()`).
    pub asserts_cardinality: bool,
    /// `.rule({ because, suggestion })`
    pub because: Option<&'a str>,
    pub suggestion: Option<&'a str>,
}

/// `TerminalBuilder.evidencedViolations()`: the kernel's, over this gate's shapes.
pub fn evidenced(rule: &Rule, collected: Receipt) -> Receipt {
    let terminal = TerminalRule {
        words: rule.words.clone(),
        description: rule.description.to_string(),
        id: rule.id.map(str::to_string),
        expect_empty: rule.expect_empty.then_some(true),
        asserts_cardinality: rule.asserts_cardinality,
        reason: rule.because.map(str::to_string),
        suggestion: rule.suggestion.map(str::to_string),
        ..TerminalRule::default()
    };
    Receipt::from(&eess_kernel::terminal::evidenced(
        &terminal,
        collected.collected(),
    ))
}

/// A violating file's waivers, from the text `read` gives for it.
struct Read<'a>(&'a dyn Fn(&str) -> Option<String>);

impl WaiverSource for Read<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        Waivers::of_text((self.0)(file).as_deref(), file)
    }

    /// Asked by the ledger gate's own rules alone: those of `honestyAtClose` have no id, so no waiver applies to them.
    fn read_files(&mut self) -> ReadFiles {
        ReadFiles::NamesNone(NamesNone::ReplaysARecordedGate)
    }
}

/// What the filters of a run wrote and recorded: the lines `writeStderr` would print, and each
/// finding a waiver comment removed (the run's `commentSuppressed`).
#[derive(Debug, Default)]
pub struct Writes {
    pub stderr: Vec<String>,
    pub suppressed: Vec<eess_kernel::session::Suppression>,
}

/// `applyFilters` for a rule with no `.excluding()`. `read` gives a violating file's text, as
/// `fs.readFileSync` would; `stderr` collects what `writeStderr` would print and what the waivers
/// removed.
pub fn apply_filters(
    result: Vec<V>,
    rule: &Rule,
    read: &dyn Fn(&str) -> Option<String>,
    stderr: &mut Writes,
) -> Vec<V> {
    let mut session = Session::new(String::new());
    let context = RuleContext {
        words: rule.words.clone(),
        describe: Some(rule.description.to_string()),
        id: rule.id.map(str::to_string),
        because: rule.because.map(str::to_string),
        suggestion: rule.suggestion.map(str::to_string),
        ..RuleContext::default()
    };
    let kept = eess_kernel::filters::apply_filters(
        &mut session,
        result.iter().map(V::violation).collect(),
        &context,
        &mut Read(read),
        Flavor::KERNEL,
    )
    .kept;
    stderr
        .stderr
        .extend(session.stderr.lines().map(str::to_string));
    stderr
        .suppressed
        .extend(session.comment_suppressions().iter().cloned());
    SUPPRESSED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .extend(session.comment_suppressions().iter().cloned());
    kept.iter().map(V::of).collect()
}

/// `TerminalBuilder.violations()`: the evidenced receipt, filtered.
pub fn violations(
    rule: &Rule,
    collected: Receipt,
    read: &dyn Fn(&str) -> Option<String>,
    stderr: &mut Writes,
) -> Receipt {
    let e = evidenced(rule, collected);
    Receipt {
        v: apply_filters(e.v, rule, read, stderr),
        examined: e.examined,
        source_empty: e.source_empty,
        declared_empty: e.declared_empty,
        looked: e.looked,
        ..Receipt::default()
    }
}

/// The findings a waiver removed, over every rule of the run (`commentSuppressed` in the JSON report).
static SUPPRESSED: std::sync::Mutex<Vec<eess_kernel::session::Suppression>> =
    std::sync::Mutex::new(Vec::new());

/// `finishPreset(receipt, { report: 'return' })`, then `reportViolations(emitted, { format })`: the
/// report, how many findings it holds, and whether `reportViolations` threw.
pub fn emit(
    parts: Vec<Receipt>,
    format: eess_kernel::report::OutputFormat,
    cwd: &str,
) -> (String, usize, bool) {
    use eess_kernel::report::{PresetReportOptions, ReportMode, finish_preset, report_violations};
    let mut session = Session::new(cwd.to_string());
    for suppression in SUPPRESSED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
    {
        session.record_comment_suppression(&suppression.rule_id, &suppression.file);
        session.spent_by(suppression.waivers.clone());
    }
    let merged = merge_collect_results(&parts.iter().map(Receipt::collected).collect::<Vec<_>>());
    let gated = match finish_preset(
        &mut session,
        merged,
        &PresetReportOptions {
            report: ReportMode::Return,
            ..PresetReportOptions::default()
        },
    ) {
        Ok(gated) => gated,
        Err(error) => return (session.stdout, error.violations.len(), true),
    };
    let count = gated.len();
    let threw = report_violations(&mut session, gated, format, None).is_err();
    (session.stdout, count, threw)
}
