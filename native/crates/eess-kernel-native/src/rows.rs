//! A terminal over a receipt whose findings the host handed as columns (finding 6184): the kernel's
//! `applyFilters`, `executeCheck` and its report read each finding where its columns hold it, by
//! its place, and never make a [`Violation`] of it. Each answer is the one the same terminal gives
//! over the findings made from the columns ([`Columns::violations`]): the filters keep the given
//! findings in order, stamp each that is left alike, and only append what they make.
//!
//! The terminals of the kernel's own flavour ([`Flavor::KERNEL`]) only, with no baseline or diff
//! and the terminal format; every other is the receipt's findings made and judged as before.
use std::borrow::Cow;
use std::collections::HashSet;

use crate::collect_result::{Columns, Evidence};
use crate::filters::{
    Flavor, Matched, RuleContext, ScannedFiles, Sight, Waivable, WaiverSource, excluded_said,
    named_files, read_scanned, refused_waivers, say_no_id, stale_elsewhere, stale_said,
    stamp_after, undocumented_findings, waivable_ids, waived,
};
use crate::report::{Gate, evidence_gate};
use crate::session::Session;
use crate::violation::{MemberWriter, Severity, Thrown, Violation, Writing};

/// A finding of a terminal's list: the `k`-th of the receipt's columns, or one the kernel made.
pub enum Row {
    Given(usize),
    Made(Box<Violation>),
}

impl Row {
    /// One the kernel made.
    fn made(v: Violation) -> Self {
        Row::Made(Box::new(v))
    }
    /// The finding as a report reads it.
    pub fn shown<'a>(&'a self, columns: &'a Columns<'a>, stamps: &'a Stamps) -> Shown<'a> {
        match self {
            Row::Given(k) => Shown::Row {
                columns,
                k: *k,
                stamps,
            },
            Row::Made(v) => Shown::Found(v),
        }
    }
}

/// What the kernel's filters stamp on a finding that has none of it: the rule's id, its reason as
/// `because`, its remedy and its docs (`stamp_after`).
pub struct Stamps {
    pub rule_id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
}

impl Stamps {
    pub fn of(ctx: &RuleContext) -> Self {
        Stamps {
            rule_id: ctx.id.clone(),
            because: ctx.reason.clone(),
            suggestion: ctx.suggestion.clone(),
            docs: ctx.docs.clone(),
        }
    }
    /// The `k`-th finding's `ruleId`, `because`, `suggestion` and `docs` (`None` where it has none)
    /// as stamped: its own, else the rule's.
    pub fn stamped<'a>(&'a self, columns: &'a Columns<'a>, k: usize) -> [Option<&'a str>; 4] {
        let [rule_id, because, suggestion, docs] = columns.stamps(k);
        let or = |own: Option<&'a str>, rule: &'a Option<String>| own.or(rule.as_deref());
        [
            or(rule_id, &self.rule_id),
            or(because, &self.because),
            or(suggestion, &self.suggestion),
            or(docs, &self.docs),
        ]
    }
}

/// A finding as a report reads it: one the kernel holds, or the `k`-th of the receipt's columns,
/// stamped (finding 6184).
#[derive(Clone, Copy)]
pub enum Shown<'a> {
    Found(&'a Violation),
    Row {
        columns: &'a Columns<'a>,
        k: usize,
        stamps: &'a Stamps,
    },
}

impl<'a> Shown<'a> {
    pub fn rule(&self) -> &'a str {
        match *self {
            Shown::Found(v) => &v.rule,
            Shown::Row { columns, k, .. } => columns.rule_of(k),
        }
    }
    /// `ruleId`, `because`, `suggestion` and `docs`.
    pub fn stamps(&self) -> [Option<&'a str>; 4] {
        match *self {
            Shown::Found(v) => [
                v.rule_id.as_deref(),
                v.because.as_deref(),
                v.suggestion.as_deref(),
                v.docs.as_deref(),
            ],
            Shown::Row { columns, k, stamps } => stamps.stamped(columns, k),
        }
    }
    pub fn file(&self) -> &'a str {
        match *self {
            Shown::Found(v) => &v.file,
            Shown::Row { columns, k, .. } => columns.file_of(k),
        }
    }
    pub fn line(&self) -> u32 {
        match *self {
            Shown::Found(v) => v.line,
            Shown::Row { columns, k, .. } => columns.line_of(k),
        }
    }
    pub fn code_frame(&self) -> Option<&'a str> {
        match *self {
            Shown::Found(v) => v.code_frame.as_deref(),
            Shown::Row { columns, k, .. } => columns.code_frame_of(k),
        }
    }
    /// The place of the member `key` where the host holds it: never, for a row.
    pub fn held(&self, key: &str) -> Option<u64> {
        match *self {
            Shown::Found(v) => v.held(key),
            Shown::Row { .. } => None,
        }
    }
    /// `!v.file`, as the terminal format reads it ([`Violation::file_is_falsy`]).
    pub fn file_is_falsy(&self) -> bool {
        match *self {
            Shown::Found(v) => v.file_is_falsy(),
            Shown::Row { columns, k, .. } => columns.file_of(k).is_empty(),
        }
    }
    /// The text a report writes for `element`, `line` or `message` ([`Violation::text_of`]): a
    /// row's own, where it lies.
    pub fn text(
        &self,
        key: &str,
        how: Writing,
        writer: Option<&dyn MemberWriter>,
    ) -> Result<Cow<'a, str>, Thrown> {
        match *self {
            Shown::Found(v) => {
                let own = match key {
                    "element" => Cow::Borrowed(v.element.as_str()),
                    "message" => Cow::Borrowed(v.message.as_str()),
                    _ => Cow::Owned(v.line.to_string()),
                };
                v.text_of(key, &own, how, writer).map(Cow::Owned)
            }
            Shown::Row { columns, k, .. } => Ok(match key {
                "element" => Cow::Borrowed(columns.element_of(k)),
                "message" => Cow::Borrowed(columns.message_of(k)),
                _ => Cow::Owned(columns.line_of(k).to_string()),
            }),
        }
    }
    /// The finding the kernel holds, where it is one.
    pub fn found(&self) -> Option<&'a Violation> {
        match *self {
            Shown::Found(v) => Some(v),
            Shown::Row { .. } => None,
        }
    }
    /// `element` and `message` as the finding holds them (a member the host holds is written by
    /// [`Shown::text`]).
    pub fn element(&self) -> &'a str {
        match *self {
            Shown::Found(v) => &v.element,
            Shown::Row { columns, k, .. } => columns.element_of(k),
        }
    }
    pub fn message(&self) -> &'a str {
        match *self {
            Shown::Found(v) => &v.message,
            Shown::Row { columns, k, .. } => columns.message_of(k),
        }
    }
    pub fn identity(&self) -> Option<&'a str> {
        match *self {
            Shown::Found(v) => v.identity.as_deref(),
            Shown::Row { columns, k, .. } => columns.identity_of(k),
        }
    }
    pub fn measured(&self) -> Option<f64> {
        match *self {
            Shown::Found(v) => v.measured,
            Shown::Row { columns, k, .. } => columns.measured_of(k),
        }
    }
    pub fn measured_unit(&self) -> Option<&'a str> {
        match *self {
            Shown::Found(v) => v.measured_unit.as_deref(),
            Shown::Row { columns, k, .. } => columns.measured_unit_of(k),
        }
    }
    pub fn related_files(&self) -> Option<&'a [String]> {
        match *self {
            Shown::Found(v) => v.related_files.as_deref(),
            Shown::Row { columns, k, .. } => columns.related_files_of(k),
        }
    }
    /// `v.severity ?? 'error'`.
    pub fn severity_or_error(&self) -> Severity {
        match *self {
            Shown::Found(v) => v.severity_or_error(),
            Shown::Row { columns, k, .. } => columns.severity_of(k).unwrap_or(Severity::Error),
        }
    }
    /// A configuration finding: a row never is one.
    pub fn bypass_filters(&self) -> bool {
        self.found().is_some_and(|v| v.bypass_filters)
    }
    /// `v.file === ''`: no location ([`Violation::has_no_file`]).
    pub fn has_no_file(&self) -> bool {
        match *self {
            Shown::Found(v) => v.has_no_file(),
            Shown::Row { columns, k, .. } => columns.file_of(k).is_empty(),
        }
    }
    /// Whether the host's object holds the member `key` as another kind than this finding holds
    /// it ([`Violation::written`]): a row's never does.
    pub fn writes(&self, key: &str) -> bool {
        self.found()
            .and_then(|v| v.written.as_ref())
            .is_some_and(|w| w.member(key).is_some())
    }
    /// The remedy is the message itself (`remedy_repeats_message`).
    pub fn remedy_repeats_message(&self) -> bool {
        match *self {
            Shown::Found(v) => crate::violation::remedy_repeats_message(v),
            Shown::Row { columns, k, .. } => self.stamps()[2] == Some(columns.message_of(k)),
        }
    }
}

/// What the kernel's `applyFilters` left of a receipt's columns: the findings in order, each given
/// one stamped ([`Stamps`]), and whether what is left is still the receipt itself.
pub struct RowsFiltered {
    pub kept: Vec<Row>,
    pub receipt_kept: bool,
}

impl RowsFiltered {
    /// What is left where the waiver scan or the rule's `describe()` threw.
    fn ended() -> Self {
        RowsFiltered {
            kept: Vec::new(),
            receipt_kept: false,
        }
    }
}

/// The rule's `.excluding()` patterns over the given findings' element, file and message, as
/// [`crate::filters::apply_filters_with`] runs them, and what the exclusions say in their place.
fn exclude_rows(
    session: &mut Session,
    result: &mut Vec<Row>,
    columns: &Columns<'_>,
    (ctx, sight): (&RuleContext, &Sight),
    writer: Option<&dyn MemberWriter>,
) -> Vec<Violation> {
    let produced = result.len();
    let mut matched = Matched::default();
    let mut taken = Vec::new();
    let texts = |k: usize| {
        [
            columns.element_of(k),
            columns.file_of(k),
            columns.message_of(k),
        ]
    };
    result.retain(|r| {
        let Row::Given(k) = *r else { return true };
        match ctx
            .exclusions
            .iter()
            .position(|x| x.matches_texts(texts(k)))
        {
            Some(index) => {
                matched.matched.insert(index);
                taken.push(k);
                false
            }
            None => true,
        }
    });
    // One that matches a finding another entry took is in use all the same, as in `crate::filters`.
    for (at, entry) in ctx.exclusions.iter().enumerate() {
        if !matched.matched.contains(&at) {
            let entry = entry.clone();
            if taken.iter().any(|k| entry.matches_texts(texts(*k))) {
                matched.matched.insert(at);
            }
        }
    }
    // A receipt with a configuration finding is never handed as columns, so the rule judged.
    let found = (produced, result.is_empty(), true);
    let said = excluded_said(session, (ctx, sight), found, &matched, writer);
    result.extend(said.all_excluded.map(Row::made));
    said.unused
}

/// The files the rows name, each once, in the order first named: the given findings' (`all` of them, or those the
/// exclusions left), then each the kernel made, which follow them.
fn files_of_rows<'v>(rows: &'v [Row], columns: &'v Columns<'_>, all: bool) -> ScannedFiles<'v> {
    let mut files = ScannedFiles::default();
    if all {
        for file in columns.files() {
            files.add_file(file);
        }
    }
    for r in rows {
        match r {
            Row::Given(_) if all => {}
            Row::Given(k) => files.add_file(columns.file_of(*k)),
            Row::Made(v) => files.add(v, Flavor::KERNEL),
        }
    }
    files
}

/// `applyFilters(violations, ctx)` of the kernel ([`crate::filters::apply_filters_with`] with
/// [`Flavor::KERNEL`]) over the receipt's columns, whose findings are plain: none bypasses the
/// filters, and the host holds none of their members.
pub fn apply_filters_rows(
    session: &mut Session,
    columns: &Columns<'_>,
    (ctx, sight): (&RuleContext, &Sight),
    source: &mut dyn WaiverSource,
    writer: Option<&dyn MemberWriter>,
) -> RowsFiltered {
    let flavor = Flavor::KERNEL;
    let mut result: Vec<Row> = (0..columns.len()).map(Row::Given).collect();
    let unused = if ctx.exclusions.is_empty() {
        Vec::new()
    } else {
        exclude_rows(session, &mut result, columns, (ctx, sight), writer)
    };
    let receipt_kept = ctx.exclusions.is_empty();
    // As `apply_filters_with` has it: a rule that did not judge says nothing of its waivers. Here that is one whose every
    // finding an `.excluding()` took, for a receipt with another such finding is never handed as columns.
    let made = |r: &Row| matches!(r, Row::Made(v) if v.bypass_filters);
    let named = if result.iter().any(made) {
        None
    } else {
        named_files(ctx, source)
    };
    if result.is_empty() {
        let mut kept = unused;
        let read = HashSet::new();
        kept.extend(stale_elsewhere(
            session,
            (ctx, sight),
            (&named, &read),
            source,
            flavor,
        ));
        return RowsFiltered {
            receipt_kept: receipt_kept && kept.is_empty(),
            kept: kept.into_iter().map(Row::made).collect(),
        };
    }
    // `stamp_after`: each given finding is stamped where it is read ([`Stamps`]).
    for r in &mut result {
        if let Row::Made(v) = r {
            stamp_after(std::slice::from_mut(v), ctx);
        }
    }
    let files = files_of_rows(&result, columns, receipt_kept);
    let of_findings: HashSet<String> = match &named {
        Some(_) => files.named().map(str::to_string).collect(),
        None => HashSet::new(),
    };
    let read = read_scanned(session, files.files, ctx, source, (flavor, writer));
    if session.has_raised() {
        return RowsFiltered::ended();
    }
    let mut receipt_kept = receipt_kept;
    // The ids a waiver may name to waive one of these findings (bug 0815): each given one's stamp,
    // else the rule's, and each made one's own.
    let ids = ctx.id.as_deref().map(|rule_id| {
        waivable_ids(
            rule_id,
            result.iter().filter_map(|r| match r {
                Row::Given(k) => Some(columns.stamps(*k)[0].or(ctx.id.as_deref())),
                Row::Made(v) if v.bypass_filters => None,
                Row::Made(v) => Some(v.rule_id.as_deref()),
            }),
        )
    });
    let mut stale: Vec<Violation> = Vec::new();
    match &ctx.id {
        Some(rule_id) if !read.comments.is_empty() => {
            let Some((kept, made)) =
                waive_rows(session, result, columns, ctx, rule_id, &read, writer)
            else {
                return RowsFiltered::ended();
            };
            (result, stale) = (kept, made);
            receipt_kept = false;
        }
        Some(_) => {}
        None => say_no_id(session, ctx, &read.comments, writer),
    }
    if session.has_raised() {
        return RowsFiltered::ended();
    }
    if let Some(ids) = &ids {
        // One with no reason that waived nothing is said once, as the waiver that waives nothing.
        let undocumented = crate::filters::with_reason_or_spent(read.undocumented, &stale);
        let made = undocumented_findings(session, ids, undocumented, (flavor, writer), &ctx.words);
        result.extend(made.into_iter().map(Row::made));
    }
    if session.has_raised() {
        return RowsFiltered::ended();
    }
    // `ctx.describe?.()` once here, as stock's scan reads it for a refused file's finding.
    let described = match crate::filters::described(ctx, session, writer) {
        Ok(described) => described,
        Err(thrown) => {
            session.raise(thrown);
            return RowsFiltered::ended();
        }
    };
    let refused = refused_waivers(session, ctx, described.as_deref(), read.refusals, writer);
    result.extend(refused.into_iter().map(Row::made));
    if session.has_raised() {
        return RowsFiltered::ended();
    }
    // Each waiver of the rule that waived nothing, a finding after the rest (ADR-028): in the files its findings name, and
    // then in the others of its project.
    let rest = (&named, &of_findings);
    let elsewhere = stale_elsewhere(session, (ctx, sight), rest, source, flavor);
    receipt_kept &= elsewhere.is_empty();
    stale.extend(elsewhere);
    result.extend(unused.into_iter().chain(stale).map(Row::made));
    RowsFiltered {
        kept: result,
        receipt_kept,
    }
}

/// The waivers of a rule with an id applied to the rows ([`crate::filters`]'s `waive_by_comment`):
/// what is kept, or `None` where testing or recording a waiver threw.
fn waive_rows(
    session: &mut Session,
    result: Vec<Row>,
    columns: &Columns<'_>,
    ctx: &RuleContext,
    rule_id: &str,
    read: &crate::filters::Read,
    writer: Option<&dyn MemberWriter>,
) -> Option<(Vec<Row>, Vec<Violation>)> {
    let flavor = Flavor::KERNEL;
    let comments = &read.comments;
    let mut spent = vec![false; comments.len()];
    // No waiver here covers a finding no waiver may suppress (bug 0817's refused notice): a receipt
    // with such a finding is never handed as columns ([`Columns`]), and the only one the kernel
    // makes before the waivers, `.excluding()`'s, has no place.
    let reached = vec![false; comments.len()];
    let mut kept = Vec::with_capacity(result.len());
    if let Some(w) = writer {
        w.before(&session.writes_in_order());
    }
    for r in result {
        let w = match &r {
            Row::Made(v) if v.bypass_filters => {
                kept.push(r);
                continue;
            }
            Row::Made(v) => Waivable {
                rule_id: v.rule_id.as_deref(),
                file: Cow::Owned(crate::filters::file_key(v)),
                line: v.line,
                to_line: v.to_line,
                held_line: v.held("line"),
                held_file: v.held("file"),
            },
            // Stamped: its own id, else the rule's.
            Row::Given(k) => Waivable {
                rule_id: columns.stamps(*k)[0].or(ctx.id.as_deref()),
                file: Cow::Borrowed(columns.file_of(*k)),
                line: columns.line_of(*k),
                to_line: 0,
                held_line: None,
                held_file: None,
            },
        };
        if !waived(session, &w, rule_id, comments, &mut spent, (flavor, writer))? {
            kept.push(r);
        }
    }
    let stamped = flavor.undocumented_is_stamped_error;
    let stale = stale_said(
        session,
        (ctx, rule_id),
        comments,
        (&spent, &reached),
        (writer, stamped),
    )?;
    Some((kept, stale))
}

/// What `executeCheck` threw over the rows: the list its report gated, its first `filtered` being
/// the filters' (`RuleError`'s violations), its reason, and the receipt's evidence while what was
/// thrown is still the receipt itself.
pub struct RowsThrown {
    pub violations: Vec<Row>,
    pub reason: Option<String>,
    /// Behind a pointer: it is the largest part of what is thrown.
    pub evidence: Option<Box<Evidence>>,
    /// Thrown by `reportViolations` itself, for an emitter's own finding, rather than the terminal.
    pub by_report: bool,
}

/// The check options a terminal over columns takes: eess's own `Baseline` and `DiffFilter` (one
/// the caller wrote is called back over the findings made, never here), and the format.
pub struct RowsOptions<'a> {
    pub baseline: Option<&'a crate::baseline::Baseline>,
    pub diff: Option<&'a crate::diff_aware::DiffFilter>,
    pub format: crate::report::OutputFormat,
    pub writer: Option<&'a dyn MemberWriter>,
}

/// What `executeCheck` and `executeWarn` keep of the rows (`terminal.rs`'s `narrowed`):
/// `applyFilters`, then the baseline, then the diff and its notice; and whether what is left is
/// still the receipt itself. What a filter threw ends it: nothing is kept.
fn narrowed_rows(
    session: &mut Session,
    columns: &Columns<'_>,
    (ctx, evidence): (&RuleContext, Option<&Evidence>),
    source: &mut dyn WaiverSource,
    options: &RowsOptions,
) -> (Vec<Row>, bool) {
    // As `terminal.rs`'s: `.check()` and `.warn()` see the rule alone (ADR-028 clause 7).
    let ruled = (ctx, &Sight::alone(evidence));
    let filtered = apply_filters_rows(session, columns, ruled, source, options.writer);
    if session.has_raised() {
        return (Vec::new(), false);
    }
    let (mut kept, mut same) = (filtered.kept, filtered.receipt_kept);
    let stamps = Stamps::of(ctx);
    if let Some(baseline) = options.baseline {
        // A member the host holds is written where `hashViolation` reads it, after what was
        // written before (finding 5873).
        let holds = kept.iter().any(|r| match r {
            Row::Made(v) => crate::violation::holds_written(std::slice::from_ref(v)),
            Row::Given(_) => false,
        });
        if let (true, Some(w)) = (holds, options.writer) {
            w.before(&session.writes_in_order());
        }
        let mut new = Vec::with_capacity(kept.len());
        for r in kept {
            let shown = r.shown(columns, &stamps);
            match baseline.is_known_shown(shown, options.writer) {
                Ok(known) if shown.bypass_filters() || !known => new.push(r),
                Ok(_) => {}
                Err(thrown) => {
                    session.raise(thrown);
                    return (Vec::new(), false);
                }
            }
        }
        kept = new;
        same = false;
    }
    if let Some(diff) = options.diff {
        let before = kept.len();
        same &= diff.size() < 0;
        kept.retain(|r| diff.keeps(r.shown(columns, &stamps)));
        if let Some(notice) = session.active_notice(before.saturating_sub(kept.len()), None, None) {
            session.write_stderr(&format!("{notice}\n"));
        }
    }
    (kept, same)
}

/// `executeCheck(violations, ctx, options)` ([`crate::terminal::execute_check`]) over the
/// receipt's columns: the filters, the baseline and the diff, then `reportViolations` and the throw.
pub fn execute_check_rows(
    session: &mut Session,
    columns: &Columns<'_>,
    evidence: Option<Evidence>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &RowsOptions,
) -> Result<(), RowsThrown> {
    let of = (ctx, evidence.as_ref());
    let (mut list, same) = narrowed_rows(session, columns, of, source, options);
    // What a filter threw ends the terminal.
    if session.has_raised() || list.is_empty() {
        return Ok(());
    }
    let count = list.len();
    // `collectResult(filtered, { … })`: every part of the evidence but `notRun`.
    let reported = evidence.clone().map(|e| Evidence {
        not_run: false,
        ..e
    });
    // `reportViolations`: the evidence gate, which keeps what it is given and only appends, the
    // report, and its own throw for an emitter's finding.
    let gated = match evidence_gate(reported.as_ref(), count) {
        Gate::Kept => reported,
        Gate::Appended(extra, evidence) => {
            list.push(Row::made(extra));
            Some(evidence)
        }
        Gate::Replaced(only, evidence) => {
            list = vec![Row::made(only)];
            Some(evidence)
        }
    };
    let stamps = Stamps::of(ctx);
    let shown: Vec<Shown<'_>> = list.iter().map(|r| r.shown(columns, &stamps)).collect();
    let examined = gated.as_ref().map(|e| e.examined);
    let reason = ctx.reason.as_deref();
    crate::report::emit_shown(
        session,
        &shown,
        options.format,
        reason,
        examined,
        options.writer,
    );
    let by_report = shown
        .iter()
        .filter_map(Shown::found)
        .any(|v| v.bypass_filters && crate::emitter::is_emitter_finding(v));
    drop(shown);
    if by_report {
        return Err(RowsThrown {
            violations: list,
            reason: ctx.reason.clone(),
            evidence: gated.map(Box::new),
            by_report,
        });
    }
    list.truncate(count);
    Err(RowsThrown {
        violations: list,
        reason: ctx.reason.clone(),
        evidence: evidence.filter(|_| same).map(Box::new),
        by_report,
    })
}

/// `executeWarn(violations, ctx, options)` ([`crate::terminal::execute_warn_receipt`]) over the
/// receipt's columns: what the filters, the baseline and the diff keep is written as warnings, and
/// the configuration findings among it, which `.warn()` cannot soften, are thrown.
pub fn execute_warn_rows(
    session: &mut Session,
    columns: &Columns<'_>,
    evidence: Option<&Evidence>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    options: &RowsOptions,
) -> Result<(), RowsThrown> {
    let (list, same) = narrowed_rows(session, columns, (ctx, evidence), source, options);
    // What the filters threw ends the terminal before it writes anything (finding 5850).
    if session.has_raised() {
        return Ok(());
    }
    let stamps = Stamps::of(ctx);
    let shown: Vec<Shown<'_>> = list.iter().map(|r| r.shown(columns, &stamps)).collect();
    let examined = evidence.filter(|_| same).map(|e| e.examined);
    let reason = ctx.reason.as_deref();
    crate::terminal::write_warnings_shown(
        session,
        &shown,
        reason,
        options.format,
        examined,
        options.writer,
    );
    drop(shown);
    // `severityFor(v, 'warn')`: only a configuration finding is an error, and no row is one.
    let escalated: Vec<Row> = list
        .into_iter()
        .filter(|r| matches!(r, Row::Made(v) if v.bypass_filters))
        .collect();
    if escalated.is_empty() {
        return Ok(());
    }
    Err(RowsThrown {
        violations: escalated,
        reason: ctx.reason.clone(),
        evidence: None,
        by_report: false,
    })
}
