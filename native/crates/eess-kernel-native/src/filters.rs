//! `applyFilters` (`execute-rule.ts`): what a rule's `.excluding()` patterns and the
//! `eess-exclude` comments leave of its findings, the rule's metadata stamped on what is left, and
//! everything said to stderr on the way.
//!
//! The family has this function twice. `packages/core/src/execute-rule.ts` is the kernel's, which
//! `eess-md` and the other dialects run. `packages/ts/src/core/execute-rule.ts` is the TypeScript
//! dialect's own copy, and it has drifted: the differences are the fields of [`Flavor`]. One
//! implementation here serves both.
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::exclusion_comments::{
    Classified, ExclusionComment, ExclusionWarning, MaskNonComment, ParseResult, SLASHES,
    WarningKind, comment_covers_to, is_code_like, is_markdown_like, parse_classified,
    parse_exclusion_comments, written,
};
use crate::js;
use crate::jsre::JsRegex;
use crate::session::Session;
use crate::source_roots::Lookup;
use crate::violation::{
    MemberWriter, Severity, Thrown, Unreadable, Violation, Writing, Written, WrittenMember,
    add_key, disambiguate_identities,
};
use crate::words::Language;

/// One `.excluding()` argument.
#[derive(Clone, Debug)]
pub enum Exclusion {
    /// Excludes a finding whose element, file or message IS this text.
    Text(String),
    /// Excludes a finding whose element, file or message the pattern matches: its `source` and
    /// `flags` as written, and `display`, which is `String(pattern)`.
    Pattern {
        regex: JsRegex,
        source: String,
        flags: String,
        display: String,
    },
}

impl Exclusion {
    pub fn pattern(source: &str, flags: &str) -> Result<Self, String> {
        Ok(Self::Pattern {
            regex: JsRegex::new(source, flags)?,
            source: source.to_owned(),
            flags: flags.to_owned(),
            display: JsRegex::display(source, flags),
        })
    }
    /// As a request of the kernel's `terminal` names it (`context_of` in the seam).
    fn said(&self) -> Value {
        match self {
            Exclusion::Text(text) => json!({ "text": text }),
            Exclusion::Pattern { source, flags, .. } => json!({ "regex": source, "flags": flags }),
        }
    }
    /// Whether `[v.element, v.file, v.message]` holds this text (`===`), or one the pattern matches
    /// (`test`, which writes it). A member the host holds is never the text, and is written by
    /// `writer` for a pattern there and then (finding 5863); what writing it threw, if anything.
    fn matches(&self, v: &Violation, writer: Option<&dyn MemberWriter>) -> Result<bool, Thrown> {
        for (key, own) in [
            ("element", v.element.as_str()),
            ("file", v.file.as_str()),
            ("message", v.message.as_str()),
        ] {
            let hit = match self {
                _ if v.held(key).is_none() => self.hits(own),
                Exclusion::Text(_) => false,
                Exclusion::Pattern { regex, .. } => {
                    regex.test(&v.text_of(key, own, Writing::Template, writer)?)
                }
            };
            if hit {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// [`Exclusion::matches`] of a finding's `element`, `file` and `message` where none is held.
    pub(crate) fn matches_texts(&self, texts: [&str; 3]) -> bool {
        texts.into_iter().any(|own| self.hits(own))
    }
    /// Whether a member of the finding's own is this text, or one the pattern matches.
    fn hits(&self, own: &str) -> bool {
        match self {
            Exclusion::Text(text) => own == text,
            Exclusion::Pattern { regex, .. } => regex.test(own),
        }
    }
    fn display(&self) -> &str {
        match self {
            Exclusion::Text(text) => text,
            Exclusion::Pattern { display, .. } => display,
        }
    }
    /// The entry as its host writes it, so that an author finds it by it: a text in quotes, a pattern with its flags. No
    /// text is written as a pattern is, so it also tells one entry of a rule's list from another.
    fn shown(&self, words: &crate::words::Words) -> String {
        match self {
            Exclusion::Text(text) => words.text(text),
            Exclusion::Pattern {
                source,
                flags,
                display,
                ..
            } => words.pattern(source, flags, display),
        }
    }
}

/// What an entry of `.excluding()` declares of the day it matches nothing (ADR-028 clause 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// A plain entry: it matches a finding of its rule, or it is one.
    Plain,
    /// `silent(pattern, reason)`: it may match nothing, and the rule file says why.
    Stated,
    /// `silent(pattern)`, or with a reason of no words: it declares nothing, and is told what is missing.
    Unstated,
}

impl Silence {
    /// Of an entry in `silent()`, by the reason it was given.
    pub fn stated(reason: Option<&str>) -> Self {
        if reason.is_some_and(|why| !js::trim(why).is_empty()) {
            Silence::Stated
        } else {
            Silence::Unstated
        }
    }

    /// The places in a rule's list of the entries that declare `self`, as [`RuleContext`] holds them.
    pub fn places(self, list: &[(Exclusion, Silence)]) -> HashSet<usize> {
        let said = list.iter().enumerate();
        said.filter(|(_, (_, silence))| *silence == self)
            .map(|(at, _)| at)
            .collect()
    }
}

/// `ExecuteRuleContext`
#[derive(Default)]
pub struct RuleContext {
    /// `.because(reason)`
    pub reason: Option<String>,
    /// `describe()`: the rule as a sentence.
    pub describe: Option<String>,
    /// `.rule({ id, because, suggestion, docs })`
    pub id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    pub exclusions: Vec<Exclusion>,
    /// The exclusions wrapped in `silent()` with a reason: they may match nothing.
    pub silent: HashSet<usize>,
    /// Those wrapped in `silent()` with none, which declares nothing ([`Silence::Unstated`]).
    pub unstated: HashSet<usize>,
    /// `.expectAllExcluded()`: the rule declares that its exclusions may suppress every finding it
    /// produced (eess bug 0233); undeclared, that is a configuration finding.
    pub expect_all_excluded: bool,
    /// `.expectEmpty()`: the rule says that it looks at nothing, so no entry of its list can match, and what is said of one says
    /// that ([`unused_exclusion_violation`]).
    pub expect_empty: bool,
    /// The words what the filters say of the rule is said in (plan 0686, task 43).
    pub words: crate::words::Words,
}

impl RuleContext {
    /// The rule as a request of the kernel's `terminal` names it (`context_of` in the seam reads it
    /// back): every member that is read there, so that none is lost between two engines.
    pub fn said(&self) -> Value {
        let mut said = serde_json::Map::new();
        for (name, text) in [
            ("id", &self.id),
            ("reason", &self.reason),
            ("suggestion", &self.suggestion),
            ("docs", &self.docs),
            ("describe", &self.describe),
        ] {
            said.extend(text.as_ref().map(|text| (name.to_owned(), json!(text))));
        }
        let exclusions = self.exclusions.iter().map(Exclusion::said).collect();
        said.insert("exclusions".into(), Value::Array(exclusions));
        for (name, places) in [("silent", &self.silent), ("unstated", &self.unstated)] {
            let mut places: Vec<usize> = places.iter().copied().collect();
            if !places.is_empty() {
                places.sort_unstable();
                said.insert(name.into(), json!(places));
            }
        }
        said.insert("expectAllExcluded".into(), json!(self.expect_all_excluded));
        if self.expect_empty {
            said.insert("expectEmpty".into(), json!(true));
        }
        Value::Object(said)
    }

    /// [`RuleContext::said`], and beside it the files `source` names (`waiverFiles`): for a terminal
    /// that is handed the receipt and the rule and no project, whose own source answers with them
    /// (ADR-028 clause 2). A rule with no id is not asked, for no comment applies to it, and of a
    /// source that names none nothing is written: that terminal then says it was handed no project.
    /// One that holds no subject the rule examined, where `examined` says which do, is written so
    /// (`{"file", "examined": false}`): a terminal that sees the rule alone says nothing of its waivers (clause 7).
    pub fn said_with(
        &self,
        source: &mut dyn WaiverSource,
        examined: Option<&BTreeSet<String>>,
    ) -> Value {
        let mut said = self.said();
        if let Some(files) = named_files(self, source) {
            let one = |file: String| match examined {
                Some(held) if !held.contains(&file) => json!({ "file": file, "examined": false }),
                _ => json!(file),
            };
            said["waiverFiles"] = files.into_iter().map(one).collect();
        }
        said
    }
}

/// What a rule looked at, as its receipt says, and whether the terminal it is ended by sees it alone. What is said of an entry
/// that matches nothing names the first (ADR-028 clause 6), and of which files' waivers the rule speaks hangs on both (clause 7).
#[derive(Clone, Debug, Default)]
pub struct Sight {
    /// How many subjects it examined; `None` where nobody counted them.
    pub examined: Option<i64>,
    files: Option<Arc<BTreeSet<String>>>,
    alone: bool,
}

impl Sight {
    /// Of a rule whose findings a run may still take in (`.violations()`): it speaks of every waiver of its project.
    pub fn of(evidence: Option<&crate::collect_result::Evidence>) -> Self {
        Self {
            examined: evidence.map(|e| e.examined),
            files: evidence.and_then(|e| e.files.clone()),
            alone: false,
        }
    }

    /// Of a rule its terminal ends alone (`.check()`, `.warn()`), which cannot know what another rule of its id waives.
    pub fn alone(evidence: Option<&crate::collect_result::Evidence>) -> Self {
        Self {
            alone: true,
            ..Self::of(evidence)
        }
    }

    /// Whether the rule speaks of its waivers in `file`, which holds no finding of it. Alone, only where it examined a subject:
    /// elsewhere it can have no finding, so the waiver hides none of its own today, and may be in use for another rule of its
    /// id. Where nobody says which files those are, it speaks of each.
    fn speaks_of(&self, file: &str) -> bool {
        !self.alone || self.files.as_ref().is_none_or(|held| held.contains(file))
    }
}

/// `ctx.describe?.()`: where the host describes the rule ([`MemberWriter::describe`], finding 6202),
/// what its `describe()` answers now, after what was written before, or what it threw; else the
/// rule's sentence the context holds. Called each time the filters read it, as stock calls it.
pub fn described(
    ctx: &RuleContext,
    session: &Session,
    writer: Option<&dyn MemberWriter>,
) -> Result<Option<String>, Thrown> {
    match writer.and_then(|w| w.describe(&session.writes_in_order())) {
        Some(described) => described,
        None => Ok(ctx.describe.clone()),
    }
}

/// Where the two copies of `applyFilters` differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flavor {
    /// Number the second and later findings on one subject (`disambiguateIdentities`) first.
    pub disambiguate: bool,
    /// Stamp the rule's metadata before the exclusions run, on every finding, taking `because`
    /// from the metadata too and leaving a configuration finding's remedy and docs alone. The
    /// kernel stamps after, in place, and only what is absent.
    pub stamp_first: bool,
    /// Say so when an exclusion matches a configuration finding it cannot exclude.
    pub note_refused: bool,
    /// Say so when one exclusion absorbs more than one distinct cycle edge.
    pub note_cycle_edges: bool,
    /// The finding for a waiver with no reason carries `severity: 'error'`.
    pub undocumented_is_stamped_error: bool,
    /// A file that cannot be read is said on stderr; the kernel passes over it.
    pub note_unreadable: bool,
    /// A claimed file's waivers come from its registered text (ADR-024, `sourceLookup`); the
    /// dialect's copy reads only the disk.
    pub reads_registry: bool,
}

impl Flavor {
    /// `packages/core/src/execute-rule.ts`
    pub const KERNEL: Flavor = Flavor {
        disambiguate: false,
        stamp_first: false,
        note_refused: false,
        note_cycle_edges: false,
        undocumented_is_stamped_error: true,
        note_unreadable: false,
        reads_registry: true,
    };
    /// `packages/ts/src/core/execute-rule.ts`
    pub const TS: Flavor = Flavor {
        disambiguate: true,
        stamp_first: true,
        note_refused: true,
        note_cycle_edges: true,
        undocumented_is_stamped_error: false,
        note_unreadable: true,
        reads_registry: false,
    };
}

/// What reading one file for its directives gave.
pub enum Waivers {
    /// The file was read: its directives and what was wrong with them.
    Read(Arc<ParseResult>),
    /// No such file, or no path: nothing to read and nothing to say.
    Absent,
    /// The file is there and could not be read; the text is the error's message.
    Unreadable(String),
    /// A claimed file whose registered text could not be consulted (ADR-024): the rule reports it.
    Refused { cause: String, remedy: String },
}

impl Waivers {
    /// The directives of a file whose `text` a project or a corpus holds, by the kernel's own masks; a file it holds no
    /// text of is absent.
    pub fn of_text(text: Option<&str>, file: &str) -> Self {
        text.map_or(Waivers::Absent, |text| {
            Waivers::Read(Arc::new(parse_exclusion_comments(text, file, None)))
        })
    }
}

/// Where a file's directives come from. A dialect that has the file parsed already answers from
/// that (and applies its own mask); [`DiskWaivers`] reads the disk.
pub trait WaiverSource {
    fn waivers(&mut self, file: &str) -> Waivers;
    /// The directives of a text that stands in for `file` (its registered text, ADR-024), read
    /// as this source reads a file's own text.
    fn parse(&mut self, text: &str, file: &str) -> Waivers {
        Waivers::Read(Arc::new(parse_exclusion_comments(text, file, None)))
    }
    /// The files of the rule's project that hold a waiver of it, or that may, each by the path a
    /// finding names it by, or why this source names none (ADR-028 clause 2); a reason is never read
    /// as "no files". It has no default, so that a source that does not answer does not compile.
    fn read_files(&mut self) -> ReadFiles;
}

/// What a source of waivers answers of its project's files (ADR-028 clause 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadFiles {
    /// The files of the project, its own and no dependency's: a waiver of the rule in any of them
    /// that waives nothing is a finding. An empty list says the project holds no such file.
    Named(Vec<String>),
    /// The source names none, and why: the rule reads the waivers of its findings' files alone, as
    /// before ADR-028.
    NamesNone(NamesNone),
}

/// Why a source of waivers names no file of a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamesNone {
    /// The dialect reads no waiver comment, so none can be spent or stale (eess-mermaid).
    ReadsNoComment,
    /// The source was handed findings and no project (a rule built by hand on the kernel's
    /// builders, a binding of eess-crossvalidate): bug 1105.
    HandedNoProject,
    /// The source is of a command that replays a gate of eess's own repository as it was recorded (the
    /// binary of eess-md-native, which no host calls): the gate it is compared with read the files
    /// its findings name.
    ReplaysARecordedGate,
}

/// Which files of a project that is held hold a waiver, and of which rules: read once for the
/// project, and asked by each of its rules ([`WaiverSource::read_files`]).
#[derive(Clone, Debug, Default)]
pub struct WaiverIndex(Vec<(String, HashSet<String>)>);

impl WaiverIndex {
    /// Of `files`, each by the path a finding names it by, with its text: a text without the
    /// directive's word is not parsed.
    pub fn of<'t>(files: impl IntoIterator<Item = (String, &'t str)>) -> Self {
        let held = files.into_iter().filter_map(|(file, text)| {
            let parsed = parse_exclusion_comments(text, &file, None);
            let ids: HashSet<String> = parsed.exclusions.into_iter().map(|c| c.rule_id).collect();
            (!ids.is_empty()).then_some((file, ids))
        });
        Self(held.collect())
    }

    /// The files that hold a waiver of the rule `id`, in the project's order.
    pub fn files_of(&self, id: &str) -> Vec<String> {
        let of_id = self.0.iter().filter(|(_, ids)| ids.contains(id));
        of_id.map(|(file, _)| file.clone()).collect()
    }
}

/// Reads each file from the disk, once, with the kernel's own masks.
#[derive(Default)]
pub struct DiskWaivers<'m> {
    read: std::collections::HashMap<String, Option<Arc<ParseResult>>>,
    mask: Option<MaskNonComment<'m>>,
    /// Where a file named by a relative path is read from: the process's own folder, where it is empty.
    folder: std::path::PathBuf,
}

impl<'m> DiskWaivers<'m> {
    pub fn with_mask(mask: MaskNonComment<'m>) -> Self {
        Self {
            mask: Some(mask),
            ..Self::default()
        }
    }

    /// A finding's file that is a relative path is read from `folder`, a request's `cwd`. The process may
    /// stand in another one by then, which has a file of that name with a waiver of its own.
    pub fn in_folder(folder: &str) -> Self {
        Self {
            folder: folder.into(),
            ..Self::default()
        }
    }
}

impl WaiverSource for DiskWaivers<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        if file.is_empty() {
            return Waivers::Absent;
        }
        let (mask, at) = (self.mask, self.folder.join(file));
        let parsed = self.read.entry(file.to_string()).or_insert_with(|| {
            let bytes = std::fs::read(at).ok()?;
            Some(Arc::new(parse_exclusion_comments(
                &String::from_utf8_lossy(&bytes),
                file,
                mask,
            )))
        });
        parsed.clone().map_or(Waivers::Absent, Waivers::Read)
    }

    fn parse(&mut self, text: &str, file: &str) -> Waivers {
        Waivers::Read(Arc::new(parse_exclusion_comments(text, file, self.mask)))
    }

    /// The disk has no project: whoever reads waivers from it was handed findings alone.
    fn read_files(&mut self) -> ReadFiles {
        ReadFiles::NamesNone(NamesNone::HandedNoProject)
    }
}

/// What `applyFilters` leaves, and what the comments waived (the caller may want to count them).
pub struct Filtered {
    pub kept: Vec<Violation>,
    pub waived_by_comment: Vec<Violation>,
    /// The kernel's `applyFilters` hands back the very array it was given (the receipt, its
    /// evidence on it) unless an `.excluding()` ran or a rule with an id found exclusion comments:
    /// only those two reassign `result`. Read with [`Flavor::KERNEL`].
    pub receipt_kept: bool,
}

impl Filtered {
    /// What is left where writing a member, the waiver scan or the rule's `describe()` threw:
    /// `applyFilters` ends there, and the terminal with it.
    fn ended() -> Self {
        Filtered {
            kept: Vec::new(),
            waived_by_comment: Vec::new(),
            receipt_kept: false,
        }
    }
}

/// `text.replace(/\s+/g, ' ').trim().replace(/"/g, '\\"')`
fn one_line(text: &str) -> String {
    js::trim(&js::collapse_spaces(text)).replace('"', "\\\"")
}

/// `applyFilters(violations, ctx)`
pub fn apply_filters(
    session: &mut Session,
    violations: Vec<Violation>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    flavor: Flavor,
) -> Filtered {
    let sight = Sight::default();
    apply_filters_with(session, violations, ctx, source, (flavor, &sight), None)
}

/// [`apply_filters`] of a rule whose `sight` is that, each member the host holds written by `writer` where the filters read it (an
/// exclusion's pattern, the waiver scan's read of a `file`, findings 5863 and 5864); what writing
/// one threw ends it there, as the terminal's [`Session::raise`].
pub fn apply_filters_with(
    session: &mut Session,
    violations: Vec<Violation>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    (flavor, sight): (Flavor, &Sight),
    writer: Option<&dyn MemberWriter>,
) -> Filtered {
    let mut result = if flavor.disambiguate {
        disambiguate_identities(violations, &mut session.collisions)
    } else {
        violations
    };
    if flavor.stamp_first {
        stamp_first(&mut result, ctx);
    }
    // The entries of the rule's list that match nothing, kept apart: they are said last, and the rule judged all the same.
    let unused = if ctx.exclusions.is_empty() {
        Vec::new()
    } else {
        exclude(session, &mut result, (ctx, sight), flavor, writer)
    };
    // Writing a member a pattern tested threw: `applyFilters` ends there.
    if session.has_raised() {
        return Filtered::ended();
    }
    let mut receipt_kept = ctx.exclusions.is_empty();
    // A rule that did not judge says nothing of its waivers, and reads no file to look for them ([`did_not_judge`]).
    let judged = !result.iter().any(|v| v.bypass_filters);
    let named = judged.then(|| named_files(ctx, source)).flatten();
    if result.is_empty() {
        // A rule with no finding left read no waiver (bug 0255): it reads those of its project now,
        // and each of its own that waives nothing is a finding (ADR-028), which makes a new list.
        let mut kept = unused;
        let read = HashSet::new();
        kept.extend(stale_elsewhere(
            session,
            (ctx, sight),
            (&named, &read),
            source,
            flavor,
        ));
        return Filtered {
            receipt_kept: receipt_kept && kept.is_empty(),
            kept,
            waived_by_comment: Vec::new(),
        };
    }
    if !flavor.stamp_first {
        stamp_after(&mut result, ctx);
    }
    // The files the findings name, whose waivers the scan below reads: not read a second time.
    let of_findings: HashSet<String> = match &named {
        Some(_) => result.iter().map(|v| v.file.clone()).collect(),
        None => HashSet::new(),
    };
    let read = read_waivers(session, &result, ctx, source, (flavor, writer));
    // The scan threw (finding 5850): `applyFilters` ends there, and the terminal with it.
    if session.has_raised() {
        return Filtered::ended();
    }
    let mut waived = Vec::new();
    let mut stale = Vec::new();
    let ids = ctx.id.as_deref().map(|rule_id| {
        waivable_ids(
            rule_id,
            result
                .iter()
                .filter(|v| !v.bypass_filters)
                .map(|v| v.rule_id.as_deref()),
        )
    });
    match &ctx.id {
        Some(rule_id) if !read.comments.is_empty() => {
            (result, waived) = waive_by_comment(
                session,
                result,
                (ctx, rule_id),
                (&read.comments, &mut stale),
                (flavor, writer),
            );
            receipt_kept = false;
            if session.has_raised() {
                return Filtered::ended();
            }
        }
        Some(_) => {}
        // Said once per file that holds waivers: nothing, when none does.
        None => say_no_id(session, ctx, &read.comments, writer),
    }
    if session.has_raised() {
        return Filtered::ended();
    }
    // A waiver with no reason that waived nothing is said once, as the waiver that waives nothing
    // (ADR-028 clause 4, bug 0837): "it is silently suppressing a real finding" is false of it.
    let said = (
        with_reason_or_spent(read.undocumented, &stale),
        read.refusals,
    );
    match waiver_findings(session, ctx, ids.as_ref(), said, (flavor, writer)) {
        Some(made) => result.extend(made),
        None => return Filtered::ended(),
    }
    let rest = (&named, &of_findings);
    let elsewhere = stale_elsewhere(session, (ctx, sight), rest, source, flavor);
    receipt_kept &= elsewhere.is_empty();
    stale.extend(elsewhere);
    result.extend(unused);
    if judged {
        result.extend(stale);
    }
    Filtered {
        kept: result,
        waived_by_comment: waived,
        receipt_kept,
    }
}

/// The waivers with no reason that are not among `stale`, the waivers that waived nothing: one that
/// waived nothing is said as that, once ([`stale_waiver_violation`]), and not as a waiver that hides
/// a finding and gives no reason.
pub(crate) fn with_reason_or_spent(
    undocumented: Vec<ExclusionWarning>,
    stale: &[Violation],
) -> Vec<ExclusionWarning> {
    let said = |w: &ExclusionWarning| {
        stale
            .iter()
            .any(|v| v.rule_id == w.rule_id && v.line == w.line && stale_file(v) == w.file)
    };
    undocumented.into_iter().filter(|w| !said(w)).collect()
}

/// The file a waiver that waived nothing is in, as its comment names it: a file the host holds by
/// its place ([`held_file_name`]).
fn stale_file(v: &Violation) -> std::borrow::Cow<'_, str> {
    match v.held("file") {
        Some(at) => std::borrow::Cow::Owned(held_file_name(at)),
        None => std::borrow::Cow::Borrowed(&v.file),
    }
}

/// The findings the scan's waivers become, after those the comments left: one for each waiver with
/// no reason of an id the rule may waive, and one for each claimed file whose waivers were not read
/// (ADR-024). `None`: writing one threw, or the rule's `describe()` did, which ends the filters
/// ([`Session::raise`]).
fn waiver_findings(
    session: &mut Session,
    ctx: &RuleContext,
    ids: Option<&HashSet<String>>,
    (undocumented, refusals): (Vec<ExclusionWarning>, Vec<(String, String, String)>),
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
) -> Option<Vec<Violation>> {
    let mut made = match ids {
        Some(ids) => {
            undocumented_findings(session, ids, undocumented, (flavor, writer), &ctx.words)
        }
        None => Vec::new(),
    };
    if session.has_raised() {
        return None;
    }
    // `ctx.describe?.()` once here, as stock's scan reads it for a refused file's finding.
    let described = match described(ctx, session, writer) {
        Ok(described) => described,
        Err(thrown) => {
            session.raise(thrown);
            return None;
        }
    };
    made.extend(refused_waivers(
        session,
        ctx,
        described.as_deref(),
        refusals,
        writer,
    ));
    (!session.has_raised()).then_some(made)
}

/// The files of the rule's project (ADR-028 clause 2), asked of a rule with an id alone: no comment
/// applies to one without. `None`: the source names none, and nothing is read that was not read
/// before.
pub(crate) fn named_files(ctx: &RuleContext, source: &mut dyn WaiverSource) -> Option<Vec<String>> {
    ctx.id.as_ref()?;
    match source.read_files() {
        ReadFiles::Named(files) => Some(files),
        ReadFiles::NamesNone(_) => None,
    }
}

/// The rule's waivers in the files of its project that no finding of it names (`files`, but for
/// those `read` already): the rule has no finding there, so each waives nothing and is a finding
/// (ADR-028 clauses 1 and 2). A file is looked up as a finding's is (ADR-024: a claimed path is
/// never read from the disk); where that lookup refuses, or the file cannot be read, nothing is
/// added and nothing is said (clause 2: not ADR-024's error, which is for a violating file). A
/// waiver with no reason is the same finding here, and no other (clause 4). A rule its terminal ends
/// alone speaks of those in which it examined a subject (clause 7, [`Sight`]).
pub(crate) fn stale_elsewhere(
    session: &Session,
    (ctx, sight): (&RuleContext, &Sight),
    (named, read): (&Option<Vec<String>>, &HashSet<String>),
    source: &mut dyn WaiverSource,
    flavor: Flavor,
) -> Vec<Violation> {
    let (Some(rule_id), Some(files)) = (&ctx.id, named) else {
        return Vec::new();
    };
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for file in files {
        if file.is_empty() || read.contains(file) || !seen.insert(file) {
            continue;
        }
        if !sight.speaks_of(file) {
            continue;
        }
        let waivers = if flavor.reads_registry {
            match session.source_text.lookup(file) {
                Lookup::Disk => source.waivers(file),
                Lookup::Text(text) => source.parse(&text, file),
                Lookup::Finding { .. } => continue,
            }
        } else {
            source.waivers(file)
        };
        let Waivers::Read(parsed) = waivers else {
            continue;
        };
        let own = parsed.exclusions.iter().filter(|c| &c.rule_id == rule_id);
        let stamped = flavor.undocumented_is_stamped_error;
        let among = &parsed.exclusions;
        out.extend(own.map(|c| stale_waiver_violation((c, among), &c.file, stamped, ctx)));
    }
    out
}

/// The dialect's stamp, before the exclusions, on every finding: `{ ...v, ruleId, because,
/// suggestion, docs }` when the rule has any of them, a configuration finding's remedy and docs
/// left alone.
fn stamp_first(result: &mut [Violation], ctx: &RuleContext) {
    let non_empty = |t: &Option<String>| t.as_deref().is_some_and(|s| !s.is_empty());
    if !(non_empty(&ctx.reason)
        || non_empty(&ctx.id)
        || non_empty(&ctx.because)
        || non_empty(&ctx.suggestion)
        || non_empty(&ctx.docs))
    {
        return;
    }
    for v in result {
        v.rule_id = v.rule_id.take().or_else(|| ctx.id.clone());
        v.because = v
            .because
            .take()
            .or_else(|| ctx.reason.clone())
            .or_else(|| ctx.because.clone());
        if !v.bypass_filters {
            v.suggestion = v.suggestion.take().or_else(|| ctx.suggestion.clone());
            v.docs = v.docs.take().or_else(|| ctx.docs.clone());
        }
        // `{ ...v, ruleId, because, suggestion, docs }`: all four keys, whatever their values.
        for key in ["ruleId", "because", "suggestion", "docs"] {
            add_key(v, key);
        }
    }
}

/// The kernel's stamp, after the exclusions: in place, and only what the finding lacks and the
/// rule has; a key the object lacks is added after its own.
pub(crate) fn stamp_after(result: &mut [Violation], ctx: &RuleContext) {
    for v in result {
        if v.rule_id.is_none() && ctx.id.is_some() {
            v.rule_id = ctx.id.clone();
            add_key(v, "ruleId");
        }
        if v.because.is_none() && ctx.reason.is_some() {
            v.because = ctx.reason.clone();
            add_key(v, "because");
        }
        if v.suggestion.is_none() && ctx.suggestion.is_some() {
            v.suggestion = ctx.suggestion.clone();
            add_key(v, "suggestion");
        }
        if v.docs.is_none() && ctx.docs.is_some() {
            v.docs = ctx.docs.clone();
            add_key(v, "docs");
        }
    }
}

/// `.excluding()`: what no exclusion matches is kept, a configuration finding always; then, for
/// each exclusion, what is said of it (refused, or absorbing several cycle edges). Answers the finding
/// for each that matches none ([`unused_exclusion_violation`]).
fn exclude(
    session: &mut Session,
    result: &mut Vec<Violation>,
    (ctx, sight): (&RuleContext, &Sight),
    flavor: Flavor,
    writer: Option<&dyn MemberWriter>,
) -> Vec<Violation> {
    let host = writer;
    let mut matched: HashSet<usize> = HashSet::new();
    let mut refused: HashSet<usize> = HashSet::new();
    let mut cycle_edges: Vec<(usize, BTreeSet<Vec<u16>>)> = Vec::new();
    // What writing a member threw (finding 5863): nothing is tested after it.
    let mut threw: Option<Thrown> = None;
    // What was written before, handed to the host before it writes a member (finding 5759).
    let writer = writer.filter(|_| crate::violation::holds_written(result));
    let before: Vec<(&'static str, String)> = match writer {
        Some(_) => session
            .writes_in_order()
            .into_iter()
            .map(|(stream, text)| (stream, text.to_string()))
            .collect(),
        None => Vec::new(),
    };
    let before: Vec<(&'static str, &str)> = before.iter().map(|(k, t)| (*k, t.as_str())).collect();
    let produced = result.iter().filter(|v| !v.bypass_filters).count();
    let mut matching = |v: &Violation| {
        if threw.is_some() {
            return None;
        }
        if let Some(w) = writer {
            w.before(&before);
        }
        for (index, x) in ctx.exclusions.iter().enumerate() {
            match x.matches(v, writer) {
                Ok(true) => return Some(index),
                Ok(false) => {}
                Err(thrown) => {
                    threw = Some(thrown);
                    return None;
                }
            }
        }
        None
    };
    let mut taken: Vec<Violation> = Vec::new();
    let mut keeps = |v: &Violation| {
        // A configuration finding is matched only by the copy that says it was refused: the
        // kernel's never tests one, so a `g` or `y` pattern's `lastIndex` is not moved by it.
        if v.bypass_filters {
            if flavor.note_refused
                && let Some(index) = matching(v)
            {
                refused.insert(index);
            }
            return true;
        }
        let Some(index) = matching(v) else {
            return true;
        };
        matched.insert(index);
        if flavor.note_cycle_edges
            && v.identity
                .as_deref()
                .is_some_and(|i| i.starts_with("cycle-edge::"))
        {
            let edge: Vec<u16> = v.element.encode_utf16().collect();
            match cycle_edges.iter_mut().find(|(i, _)| *i == index) {
                Some((_, set)) => {
                    set.insert(edge);
                }
                None => cycle_edges.push((index, BTreeSet::from([edge]))),
            }
        }
        false
    };
    for v in std::mem::take(result) {
        if keeps(&v) {
            result.push(v);
        } else {
            taken.push(v);
        }
    }
    // Each finding is taken by the first entry that matches it. One that matches a finding another took is in use all the
    // same, as each of two comments over one finding is: the order of a list decides nothing.
    let rest = |at: &usize| !matched.contains(at) && !refused.contains(at);
    for at in (0..ctx.exclusions.len()).filter(rest).collect::<Vec<_>>() {
        // A copy: the entry matched nothing, so its `lastIndex` is where it stood, and stays there.
        let entry = ctx.exclusions[at].clone();
        for v in taken.iter().take_while(|_| threw.is_none()) {
            match entry.matches(v, writer) {
                Ok(false) => continue,
                Ok(true) => {
                    matched.insert(at);
                }
                Err(thrown) => threw = Some(thrown),
            }
            break;
        }
    }
    if let Some(thrown) = threw {
        session.raise(thrown);
        return Vec::new();
    }
    let matched = Matched {
        matched,
        refused,
        cycle_edges,
    };
    let judged = !result.iter().any(|v| v.bypass_filters);
    let found = (produced, result.is_empty(), judged);
    let said = excluded_said(session, (ctx, sight), found, &matched, host);
    result.extend(said.all_excluded);
    said.unused
}

/// Which of a rule's exclusions matched a finding, matched a configuration finding they cannot
/// exclude, and absorbed which cycle edges.
#[derive(Default)]
pub(crate) struct Matched {
    pub matched: HashSet<usize>,
    pub refused: HashSet<usize>,
    pub cycle_edges: Vec<(usize, BTreeSet<Vec<u16>>)>,
}

/// The findings `.excluding()` makes ([`excluded_said`]).
#[derive(Default)]
pub(crate) struct ExcludedSaid {
    /// Every finding the rule produced was excluded, and the rule does not declare it (eess bug 0233).
    pub all_excluded: Option<Violation>,
    /// One for each entry that matches no finding ([`unused_exclusion_violation`]).
    pub unused: Vec<Violation>,
}

/// What `.excluding()` says once its findings are tested, of which the rule `produced` so many and left none
/// (`emptied`): the finding that every one was excluded (eess bug 0233), unless declared; the finding for each entry that
/// matches none, where the rule `judged` (ADR-028 clauses 1 and 6: a rule that did not says nothing of its list, for
/// what it left unread may be what an entry is for); and the notice of each other. What the entries in use excused is
/// kept in the session, for the run to fold a rule's finding of the same entry by (clause 7).
pub(crate) fn excluded_said(
    session: &mut Session,
    (ctx, sight): (&RuleContext, &Sight),
    (produced, emptied, judged): (usize, bool, bool),
    matched: &Matched,
    writer: Option<&dyn MemberWriter>,
) -> ExcludedSaid {
    let Matched {
        matched,
        refused,
        cycle_edges,
    } = matched;
    // Every finding the rule produced was excluded (eess bug 0233): unless declared, a finding.
    // A configuration finding left beside them already fails the rule by name.
    let all = produced > 0 && !ctx.expect_all_excluded && emptied;
    let unused = |at: &usize| !matched.contains(at) && !ctx.silent.contains(at);
    let unused: Vec<usize> = if judged && !all {
        (0..ctx.exclusions.len()).filter(unused).collect()
    } else {
        Vec::new()
    };
    let described = if all || !unused.is_empty() {
        match described(ctx, session, writer) {
            Ok(described) => described,
            Err(thrown) => {
                session.raise(thrown);
                return ExcludedSaid::default();
            }
        }
    } else {
        None
    };
    let all_excluded = if all {
        let facts = crate::vacuity::RuleFacts {
            rule: described.as_deref(),
            id: ctx.id.as_deref(),
            class_name: "",
            reason: ctx.reason.as_deref(),
            words: &ctx.words,
        };
        Some(crate::vacuity::all_excluded_violation(&facts, produced))
    } else {
        None
    };
    let rule_id = ctx.id.as_deref().unwrap_or("unnamed");
    for (index, pattern) in ctx.exclusions.iter().enumerate() {
        let shown = pattern.display();
        if refused.contains(&index) {
            session.write_stderr(&format!("[eess] Exclusion '{shown}' in rule '{rule_id}' matched a configuration finding, which cannot be excluded — that finding reports the rule enforces nothing. Fix the fault it names instead."));
        } else if let Some((_, edges)) = cycle_edges
            .iter()
            .find(|(i, set)| *i == index && set.len() > 1)
        {
            // Sorted by UTF-16 unit, as `byCodepoint` sorts JavaScript strings.
            let sorted: Vec<String> = edges.iter().map(|e| String::from_utf16_lossy(e)).collect();
            session.write_stderr(&format!(
                "[eess] Exclusion '{shown}' in rule '{rule_id}' matched {} distinct cycle edges ({}). A pattern matching more than one edge silently absorbs any future cycle among the edges it matches — name each edge separately: .{}.",
                sorted.len(),
                sorted.join(", "),
                ctx.words.called("excluding", &sorted.iter().map(String::as_str).collect::<Vec<_>>())
            ));
        }
    }
    if let Some(id) = &ctx.id {
        for (_, entry) in (0..)
            .zip(&ctx.exclusions)
            .filter(|(at, _)| matched.contains(at))
        {
            session.exclusion_used(id, &entry.shown(&ctx.words));
        }
    }
    let unused = unused
        .into_iter()
        .map(|at| unused_exclusion_violation(ctx, sight.examined, described.as_deref(), at))
        .collect();
    ExcludedSaid {
        all_excluded,
        unused,
    }
}

/// A file the waiver scan reads: the finding's own, one the host holds and reads (findings 5863,
/// 5864), one whose lookup throws (finding 5850), or one the host holds under a registry that
/// cannot be read (finding 5874).
pub(crate) enum Scanned<'v> {
    File(&'v str),
    Held(u64),
    Throws(&'v Thrown),
    Refused(u64, &'v Unreadable),
}

/// What a comment read from a `file` the host holds names as its file, and a refusal of one (finding
/// 5874): never a path (it holds a NUL), so it equals only the same held value's, as stock's
/// `comment.file === violation.file` compares the caller's object.
const HELD_FILE: &str = "\u{0}eess-native held file ";

fn held_file_name(at: u64) -> String {
    format!("{HELD_FILE}{at}")
}

/// The place of the `file` the host holds that `file` names, where it names one.
pub fn held_file_place(file: &str) -> Option<u64> {
    file.strip_prefix(HELD_FILE)?.parse().ok()
}

/// The file a finding names, as a comment's file is compared with it: a held one by its place.
pub(crate) fn file_key(v: &Violation) -> String {
    v.held("file")
        .map_or_else(|| v.file.clone(), held_file_name)
}

/// `${file}` of a comment's or a refusal's file: one the host holds written there by `writer`
/// (finding 5874), after what was written before.
fn file_written(
    session: &Session,
    writer: Option<&dyn MemberWriter>,
    file: &str,
) -> Result<String, Thrown> {
    let Some(at) = held_file_place(file) else {
        return Ok(file.to_string());
    };
    let w = writer.ok_or_else(no_host)?;
    w.before(&session.writes_in_order());
    w.text(at, Writing::Template)
}

pub(crate) fn no_host() -> Thrown {
    Thrown {
        name: "Error".into(),
        message: "eess-native: a finding's file the host holds, and no host to read it".into(),
    }
}

/// `parseExclusionComments(text, file)` of a `file` the host holds, which the host read from the
/// disk (finding 5874): each test of the path writes it (`CODE_LIKE`, `MARKDOWN_LIKE` where it is
/// not code, `htmlFormsApply`), and so does each warning that names it.
fn parse_held(w: &dyn MemberWriter, at: u64, text: &str) -> Result<ParseResult, Thrown> {
    let name = held_file_name(at);
    let code = is_code_like(&w.text(at, Writing::Template)?);
    let markdown = !code && is_markdown_like(&w.text(at, Writing::Template)?);
    let html = !is_code_like(&w.text(at, Writing::Template)?);
    let mut parsed = parse_classified(
        text,
        &name,
        Classified {
            code,
            markdown,
            html,
        },
        None,
    );
    for warning in &mut parsed.warnings {
        if warning.message.contains(&name) {
            let written = w.text(at, Writing::Template)?;
            warning.message = warning.message.replace(&name, &written);
        }
    }
    Ok(parsed)
}

/// What the files the findings name hold of waivers, read once each in the order first named.
pub(crate) struct Read {
    pub comments: Vec<ExclusionComment>,
    /// The waivers with no reason, for a rule with an id: each becomes a finding.
    pub undocumented: Vec<ExclusionWarning>,
    /// The claimed files whose registered text could not be consulted: `(file, cause, remedy)`.
    pub refusals: Vec<(String, String, String)>,
}

/// Each file's waivers, from its registered text or the disk; what is wrong with them is said on
/// stderr, but for a waiver with no reason under a rule with an id, which is kept.
fn read_waivers(
    session: &mut Session,
    result: &[Violation],
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
) -> Read {
    // Each file once, in the findings' order; a `file` the host holds is its own (by its place, as
    // stock's `Set` keeps one object once): where looking it up throws (finding 5850), the scan
    // throws there; where no source-text registry exists, the host reads it from the disk there,
    // whatever that throws discarded (finding 5864).
    let mut files = ScannedFiles::default();
    for v in result {
        files.add(v, flavor);
    }
    read_scanned(session, files.files, ctx, source, (flavor, writer))
}

/// The files the waiver scan reads, each once, in the order the findings first name them.
#[derive(Default)]
pub(crate) struct ScannedFiles<'v> {
    pub files: Vec<Scanned<'v>>,
    seen: HashSet<&'v str>,
    seen_held: HashSet<u64>,
}

impl<'v> ScannedFiles<'v> {
    /// The file `v` names, where it is not named already.
    pub fn add(&mut self, v: &'v Violation, flavor: Flavor) {
        let held = v
            .written
            .as_ref()
            .and_then(|w| w.member("file"))
            .and_then(|m| m.held.map(|at| (at, m)));
        if let Some(thrown) = v.file_lookup_throws().filter(|_| flavor.reads_registry) {
            self.files.push(Scanned::Throws(thrown));
        } else if let Some((at, member)) = held {
            let refused = member.refused.as_ref().filter(|_| flavor.reads_registry);
            if (member.disk || refused.is_some()) && self.seen_held.insert(at) {
                self.files.push(match refused {
                    Some(unreadable) => Scanned::Refused(at, unreadable),
                    None => Scanned::Held(at),
                });
            }
        } else {
            self.add_file(&v.file);
        }
    }
    /// The files named so far, but those the host holds.
    pub fn named(&self) -> impl Iterator<Item = &'v str> {
        self.files.iter().filter_map(|file| match file {
            Scanned::File(file) => Some(*file),
            _ => None,
        })
    }
    /// A file of the finding's own, where it is not named already.
    pub fn add_file(&mut self, file: &'v str) {
        if self.seen.insert(file) {
            self.files.push(Scanned::File(file));
        }
    }
}

/// Each of `files`' waivers, from its registered text or the disk ([`read_waivers`]).
pub(crate) fn read_scanned(
    session: &mut Session,
    files: Vec<Scanned<'_>>,
    ctx: &RuleContext,
    source: &mut dyn WaiverSource,
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
) -> Read {
    let mut read = Read {
        comments: Vec::new(),
        undocumented: Vec::new(),
        refusals: Vec::new(),
    };
    for file in files {
        let (file, waivers) = match file {
            Scanned::File(file) => (file, None),
            Scanned::Throws(thrown) => {
                session.raise(thrown.clone());
                return read;
            }
            // The scan reads it from the disk (`fs.readFileSync`, what it throws discarded), and
            // parses what it read under the caller's value (finding 5874).
            Scanned::Held(at) => match held_read(session, writer, at) {
                Ok(Some(parsed)) => ("", Some(Waivers::Read(Arc::new(parsed)))),
                Ok(None) => continue,
                Err(thrown) => {
                    session.raise(thrown);
                    return read;
                }
            },
            // `sourceLookup()(file)`'s refusal writes the file into its cause (finding 5874).
            Scanned::Refused(at, unreadable) => {
                let name = held_file_name(at);
                match file_written(session, writer, &name) {
                    Ok(text) => read.refusals.push((
                        name,
                        format!("{}{text}{}", unreadable.before, unreadable.after),
                        unreadable.remedy.clone(),
                    )),
                    Err(thrown) => {
                        session.raise(thrown);
                        return read;
                    }
                }
                continue;
            }
        };
        // The registry is consulted for this rule's run as it stands now (`sourceLookup()`).
        let waivers = if let Some(waivers) = waivers {
            waivers
        } else if flavor.reads_registry {
            match session.source_text.lookup(file) {
                Lookup::Disk => source.waivers(file),
                Lookup::Text(text) => source.parse(&text, file),
                Lookup::Finding { cause, remedy } => Waivers::Refused { cause, remedy },
            }
        } else {
            source.waivers(file)
        };
        match waivers {
            Waivers::Absent => {}
            Waivers::Unreadable(error) => {
                if flavor.note_unreadable {
                    session.write_stderr(&format!("[eess] could not read {file} to apply its exclusion comments ({error}) — any `{}` directives in it were NOT applied.\n", ctx.words.waiver()));
                }
            }
            Waivers::Refused { cause, remedy } => {
                read.refusals.push((file.to_string(), cause, remedy));
            }
            Waivers::Read(parsed) => {
                for warning in &parsed.warnings {
                    if warning.kind == WarningKind::Undocumented && ctx.id.is_some() {
                        read.undocumented.push(warning.clone());
                    } else if warning.kind == WarningKind::Unread && warning.rule_id != ctx.id {
                        // Another rule's to say.
                    } else {
                        session.write_stderr(&format!("[eess] {}", warning.message));
                    }
                }
                read.comments.extend(parsed.exclusions.iter().cloned());
            }
        }
    }
    read
}

/// The host's read of a `file` it holds from the disk, parsed where it read one (finding 5874). A
/// waiver with no reason in it names the held file by its place, so the finding it becomes under a
/// rule with an id writes it, and its `file` is the caller's value (finding 5887).
fn held_read(
    session: &Session,
    writer: Option<&dyn MemberWriter>,
    at: u64,
) -> Result<Option<ParseResult>, Thrown> {
    let w = writer.ok_or_else(no_host)?;
    w.before(&session.writes_in_order());
    let Some(text) = w.read(at)? else {
        return Ok(None);
    };
    parse_held(w, at, &text).map(Some)
}

/// The waivers of a rule with an id applied: `(kept, waived)`. Each waived finding is recorded as a
/// comment suppression, and each of the rule's waivers that waived nothing is said to be stale.
/// A finding's `line` the host holds is compared where a block waiver reads it (its `valueOf`,
/// finding 5873), and a `file` it holds equals only a comment read from that same value (finding
/// 5874), each written by `writer`; what one throws ends it there.
fn waive_by_comment(
    session: &mut Session,
    result: Vec<Violation>,
    (ctx, rule_id): (&RuleContext, &str),
    (comments, stale): (&[ExclusionComment], &mut Vec<Violation>),
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
) -> (Vec<Violation>, Vec<Violation>) {
    let mut spent = vec![false; comments.len()];
    let mut reached = vec![false; comments.len()];
    let mut kept = Vec::with_capacity(result.len());
    let mut waived_ones = Vec::new();
    if let Some(w) = writer {
        w.before(&session.writes_in_order());
    }
    for v in result {
        if v.bypass_filters {
            reached_unsuppressable(&v, rule_id, comments, &mut reached);
            kept.push(v);
            continue;
        }
        let w = Waivable {
            rule_id: v.rule_id.as_deref(),
            file: std::borrow::Cow::Owned(file_key(&v)),
            line: v.line,
            to_line: v.to_line,
            held_line: v.held("line"),
            held_file: v.held("file"),
        };
        match waived(session, &w, rule_id, comments, &mut spent, (flavor, writer)) {
            Some(true) => waived_ones.push(v),
            Some(false) => kept.push(v),
            None => return (Vec::new(), Vec::new()),
        }
    }
    let stamped = flavor.undocumented_is_stamped_error;
    match stale_said(
        session,
        (ctx, rule_id),
        comments,
        (&spent, &reached),
        (writer, stamped),
    ) {
        Some(made) => stale.extend(made),
        None => return (Vec::new(), Vec::new()),
    }
    if session.words.language() == Language::Python {
        others_said(session, rule_id, comments, &kept);
    }
    (kept, waived_ones)
}

/// Each waiver over a finding of the rule that is `kept`, where it names other rules alone: a mistyped id waives nothing, and
/// its author is told which id was meant. Of a Python host's, for stock says none of it.
fn others_said(
    session: &mut Session,
    rule_id: &str,
    comments: &[ExclusionComment],
    kept: &[Violation],
) {
    let mut said: Vec<(&str, u32, Vec<String>)> = Vec::new();
    for c in comments.iter().filter(|c| c.rule_id != rule_id) {
        let over = |v: &Violation| {
            !v.bypass_filters && v.file == c.file && comment_covers_to(c, (v.line, v.to_line))
        };
        if !kept.iter().any(over) {
            continue;
        }
        let id = format!("'{}'", c.rule_id);
        let mut same = said.iter_mut();
        match same.find(|(file, line, _)| *file == c.file && *line == c.line) {
            Some((_, _, ids)) => ids.push(id),
            None => said.push((&c.file, c.line, vec![id])),
        }
    }
    for (file, line, ids) in said {
        let notice = format!(
            "[eess] The waiver at {}:{line} waives nothing of '{rule_id}', which has a finding there: it names {}.",
            session.shown(file),
            ids.join(" and ")
        );
        session.write_stderr(&notice);
    }
}

/// Marks each of the rule's waivers that covers `v`, a finding no waiver may suppress (an ADR-021
/// cause, an ADR-016 instrument failure, a configuration finding): one that waived nothing else is
/// said to be refused, never stale (bug 0817). A finding whose `file` or `line` the host holds is
/// not tested: stock never read either of such a finding, and reading one calls the caller's code.
pub(crate) fn reached_unsuppressable(
    v: &Violation,
    rule_id: &str,
    comments: &[ExclusionComment],
    reached: &mut [bool],
) {
    if v.held("file").is_some() || v.held("line").is_some() {
        return;
    }
    if v.rule_id.as_deref().is_some_and(|id| id != rule_id) {
        return;
    }
    for (k, c) in comments.iter().enumerate() {
        if c.rule_id == rule_id && c.file == v.file && comment_covers_to(c, (v.line, v.to_line)) {
            reached[k] = true;
        }
    }
}

/// The ids a waiver may name to waive one of a rule's findings: the rule's own, and each id a
/// finding the waivers test carries. A waiver with no reason that names any other id is not this
/// rule's to report (bug 0815), as a stale waiver of another id is not this rule's to say.
pub(crate) fn waivable_ids<'a>(
    rule_id: &str,
    findings: impl Iterator<Item = Option<&'a str>>,
) -> HashSet<String> {
    let mut ids: HashSet<String> = findings.flatten().map(str::to_string).collect();
    ids.insert(rule_id.to_string());
    ids
}

/// What the waivers read of a finding that does not bypass the filters: its `ruleId`, the file it
/// names (a held one by its place, [`file_key`]), its `line`, and the places of its `line` and
/// `file` where the host holds them.
pub(crate) struct Waivable<'a> {
    pub rule_id: Option<&'a str>,
    pub file: std::borrow::Cow<'a, str>,
    pub line: u32,
    /// The last line of what it is about ([`Violation::to_line`]).
    pub to_line: u32,
    pub held_line: Option<u64>,
    pub held_file: Option<u64>,
}

/// Whether a waiver of `comments` waives the finding `w` (each comment that covers it then
/// `spent`), the waiver recorded as a comment suppression; `None`: testing or recording it threw,
/// which ends the terminal ([`Session::raise`]).
pub(crate) fn waived(
    session: &mut Session,
    w: &Waivable,
    rule_id: &str,
    comments: &[ExclusionComment],
    spent: &mut [bool],
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
) -> Option<bool> {
    // `comment.ruleId === ruleId && comment.file === violation.file &&
    // commentCoversViolation(comment, violation.line)`.
    let covers = |c: &ExclusionComment| -> Result<bool, Thrown> {
        let same = w
            .rule_id
            .is_some_and(|id| !id.is_empty() && c.rule_id == id)
            && c.file == w.file;
        match (same, w.held_line, c.end_line) {
            (false, _, _) => Ok(false),
            (true, None, _) => Ok(comment_covers_to(c, (w.line, w.to_line))),
            // `violationLine === comment.line + 1` never holds of a value the host holds.
            (true, Some(_), _) if !c.is_block => Ok(false),
            (true, Some(_), None) => Ok(false),
            (true, Some(at), Some(end)) => writer.ok_or_else(no_host)?.within(at, c.line, end),
        }
    };
    // `isExcludedByComment(v, allComments)`, then each comment again (`spent`).
    let mut excluded = false;
    let mut tested = Ok(());
    for c in comments {
        match covers(c) {
            Ok(true) => {
                excluded = true;
                break;
            }
            Ok(false) => {}
            Err(thrown) => {
                tested = Err(thrown);
                break;
            }
        }
    }
    // The comments that waive it, each by its id and line: what the run folds a sibling rule's finding by.
    let mut waivers: Vec<(String, u32)> = Vec::new();
    if excluded {
        for (k, c) in comments.iter().enumerate() {
            match covers(c) {
                Ok(hit) => {
                    spent[k] |= hit;
                    waivers.extend(hit.then(|| (c.rule_id.clone(), c.line)));
                }
                Err(thrown) => {
                    tested = Err(thrown);
                    break;
                }
            }
        }
    }
    if let Err(thrown) = tested {
        session.raise(thrown);
        return None;
    }
    if !excluded {
        return Some(false);
    }
    // The dialect's copy records the finding's own id; the kernel's the rule's.
    let recorded = if flavor.stamp_first {
        w.rule_id.unwrap_or(rule_id)
    } else {
        rule_id
    };
    // A `file` the host holds is kept by the host under its number, as stock keeps the caller's
    // value among the run's suppressions (finding 5887).
    let recorded_file = match w.held_file {
        Some(at) => {
            let kept = session.next_kept();
            if let Err(thrown) = writer.ok_or_else(no_host).and_then(|w| w.keep(at, kept)) {
                session.raise(thrown);
                return None;
            }
            std::borrow::Cow::Owned(crate::session::kept_file_name(kept))
        }
        None => w.file.clone(),
    };
    let comment = session.words.comment();
    session.record_comment_suppression_in(recorded, &recorded_file, (comment, w.line));
    session.spent_by(waivers);
    Some(true)
}

/// Each of the rule's waivers that waived nothing: the finding of that (ADR-028 clause 1), or, where
/// it covers a finding no waiver may suppress (`reached`, bug 0817), the notice that it was refused
/// (clause 5). `None`: writing the file of one threw, which ends the terminal ([`Session::raise`]).
/// A waiver in a `file` the host holds names it as its finding's `file` (finding 5887).
pub(crate) fn stale_said(
    session: &mut Session,
    (ctx, rule_id): (&RuleContext, &str),
    comments: &[ExclusionComment],
    (spent, reached): (&[bool], &[bool]),
    (writer, stamped_error): (Option<&dyn MemberWriter>, bool),
) -> Option<Vec<Violation>> {
    let mut made = Vec::new();
    for (k, c) in comments.iter().enumerate() {
        if c.rule_id != rule_id || spent[k] {
            continue;
        }
        let file = match file_written(session, writer, &c.file) {
            Ok(file) => file,
            Err(thrown) => {
                session.raise(thrown);
                return None;
            }
        };
        if reached[k] {
            let said = refused_comment_notice(rule_id, &session.shown(&file), c.line);
            session.write_stderr(&said);
            continue;
        }
        let mut v = stale_waiver_violation((c, comments), &file, stamped_error, ctx);
        if let Some(at) = held_file_place(&c.file) {
            hold_file(&mut v, at);
        }
        made.push(v);
    }
    Some(made)
}

/// The finding `v` is in the `file` the host holds at `at`, which is written where a report reads it.
fn hold_file(v: &mut Violation, at: u64) {
    v.file = String::new();
    v.written = Some(Arc::new(Written {
        members: vec![(
            "file",
            WrittenMember {
                held: Some(at),
                ..WrittenMember::default()
            },
        )],
    }));
}

/// A rule with no id found waivers: none can apply to it, which is said once per file.
pub(crate) fn say_no_id(
    session: &mut Session,
    ctx: &RuleContext,
    comments: &[ExclusionComment],
    writer: Option<&dyn MemberWriter>,
) {
    // Said only where a file holds waivers, and only then is the rule described (`ctx.describe?.()`).
    if comments.is_empty() {
        return;
    }
    let mut by_file: Vec<(&str, Vec<u32>)> = Vec::new();
    for c in comments {
        match by_file.iter_mut().find(|(f, _)| *f == c.file) {
            Some((_, lines)) => lines.push(c.line),
            None => by_file.push((&c.file, vec![c.line])),
        }
    }
    let described = match described(ctx, session, writer) {
        Ok(described) => described,
        Err(thrown) => {
            session.raise(thrown);
            return;
        }
    };
    let label = match described.as_deref() {
        Some(described) if described != "unnamed" && !described.is_empty() => {
            Some(one_line(described))
        }
        _ => ctx.reason.as_deref().map(one_line),
    };
    let named = label
        .filter(|l| !l.is_empty())
        .map_or(String::new(), |l| format!(" (\"{l}\")"));
    for (file, lines) in by_file {
        // `${file}`: one the host holds written there (finding 5874).
        let file = match file_written(session, writer, file) {
            Ok(file) => file,
            Err(thrown) => {
                session.raise(thrown);
                return;
            }
        };
        let at = if lines.len() == 1 {
            format!("line {}", lines[0])
        } else {
            format!(
                "lines {}",
                lines
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        session.write_stderr(&format!("[eess] This rule{named} declares no id, so no exclusion comment can apply to it — a comment matches a violation by rule id. {file} has a directive at {at}. If one was meant for this rule, {}; directives naming other rules are not this rule's to honour.", ctx.words.without_id()));
    }
}

/// The finding each waiver with no reason becomes, under a rule with an id: the waiver still
/// applies, and this takes the waived finding's place. Only a waiver of an id in `ids` (the rule's,
/// [`waivable_ids`]) is this rule's, and its finding and remedy keep the id it names: made under
/// another rule's id, its Fix rewrote the waiver into one of that rule and excused that rule's
/// finding (bug 0815). One in a `file` the host holds writes it where its element reads it
/// (`${ruleId}@${warning.file}:…`), and its `file` is the caller's value (finding 5887); what
/// writing it throws ends it there.
pub(crate) fn undocumented_findings(
    session: &mut Session,
    ids: &HashSet<String>,
    undocumented: Vec<ExclusionWarning>,
    (flavor, writer): (Flavor, Option<&dyn MemberWriter>),
    words: &crate::words::Words,
) -> Vec<Violation> {
    let mut out = Vec::with_capacity(undocumented.len());
    for warning in undocumented {
        let Some(rule_id) = warning.rule_id.as_deref().filter(|id| ids.contains(*id)) else {
            continue;
        };
        let held = held_file_place(&warning.file);
        let file = match file_written(session, writer, &warning.file) {
            Ok(file) => file,
            Err(thrown) => {
                session.raise(thrown);
                break;
            }
        };
        let mut v = undocumented_violation_in(
            rule_id,
            (&file, warning.introducer),
            warning.line,
            flavor.undocumented_is_stamped_error,
            words,
        );
        if let Some(at) = held {
            hold_file(&mut v, at);
        }
        out.push(v);
    }
    out
}

/// The finding for each claimed file whose waivers were not read (ADR-024). A `file` the host holds
/// is written where its `element` and `message` read it, and is the finding's `file` (finding 5874);
/// what writing it throws ends it there.
pub(crate) fn refused_waivers(
    session: &mut Session,
    ctx: &RuleContext,
    described: Option<&str>,
    refusals: Vec<(String, String, String)>,
    writer: Option<&dyn MemberWriter>,
) -> Vec<Violation> {
    if refusals.is_empty() {
        return Vec::new();
    }
    let rule_name = ctx.id.clone().unwrap_or_else(|| {
        described
            .filter(|d| !d.is_empty())
            .map_or_else(|| "unnamed".to_string(), str::to_string)
    });
    let mut out = Vec::with_capacity(refusals.len());
    for (file, cause, remedy) in refusals {
        let mut keys = vec!["rule", "ruleId", "element", "file", "line", "message"];
        if ctx.id.is_none() {
            keys.retain(|k| *k != "ruleId");
        }
        keys.extend(["suggestion", "severity", "bypassFilters"]);
        let held = held_file_place(&file);
        let written = file_written(session, writer, &file)
            .and_then(|element| Ok((element, file_written(session, writer, &file)?)));
        let (element, message) = match written {
            Ok(both) => both,
            Err(thrown) => {
                session.raise(thrown);
                return out;
            }
        };
        out.push(Violation {
            rule: rule_name.clone(),
            rule_id: ctx.id.clone(),
            element: format!("{rule_name}@{element}"),
            message: format!("{WAIVERS_NOT_READ}'{message}' were not read: {cause}."),
            suggestion: Some(format!("To fix: {remedy}. {}", ctx.words.unsuppressable())),
            file: if held.is_some() { String::new() } else { file },
            // `line: 0`, as `..Violation::default()` writes it.
            severity: Some(Severity::Error),
            bypass_filters: true,
            keys: Some(keys),
            written: held.map(|at| {
                Arc::new(Written {
                    members: vec![(
                        "file",
                        WrittenMember {
                            held: Some(at),
                            ..WrittenMember::default()
                        },
                    )],
                })
            }),
            ..Violation::default()
        });
    }
    out
}

/// The finding for a waiver that states no reason: the waiver still applies, and this takes its place.
pub fn undocumented_violation(
    rule_id: &str,
    file: &str,
    line: u32,
    stamped_error: bool,
) -> Violation {
    undocumented_violation_in(
        rule_id,
        (file, SLASHES),
        line,
        stamped_error,
        &crate::words::TYPESCRIPT,
    )
}

/// [`undocumented_violation`] of a waiver in a file whose comments open with `introducer`, which its
/// remedy writes (`#` in Python, `parse_lexed_comments`), said in the rule's `words`.
pub fn undocumented_violation_in(
    rule_id: &str,
    (file, introducer): (&str, &str),
    line: u32,
    stamped_error: bool,
    words: &crate::words::Words,
) -> Violation {
    let fix = written(introducer, &format!("eess-exclude {rule_id}: <why>"));
    Violation {
        rule: rule_id.to_string(),
        rule_id: Some(rule_id.to_string()),
        element: format!("{rule_id}@{file}:{line}"),
        file: file.to_string(),
        line,
        message: format!(
            "{STATES_NO_REASON}, so nothing records why the rule is waived here — and it is silently suppressing a real finding."
        ),
        suggestion: Some(format!(
            "Add a reason: {fix}. A reason is prose and nothing verifies it, so this raises the cost of a suppression rather than preventing one — the audience is the reviewer reading the diff. If the exemption is not justifiable, delete it and fix the finding instead. {}",
            words.unsuppressable()
        )),
        severity: stamped_error.then_some(Severity::Error),
        bypass_filters: true,
        // The kernel's literal writes `severity: 'error'`; eess-ts's writes none.
        keys: Some(if stamped_error {
            vec![
                "rule",
                "ruleId",
                "element",
                "file",
                "line",
                "message",
                "suggestion",
                "severity",
                "bypassFilters",
            ]
        } else {
            vec![
                "rule",
                "ruleId",
                "element",
                "file",
                "line",
                "message",
                "suggestion",
                "bypassFilters",
            ]
        }),
        ..Violation::default()
    }
}

/// What each finding the filters make of a waiver says first: how it is known again where a run ends, among findings a host
/// handed back ([`stale_waiver_of`], [`did_not_judge`]).
const WAIVES_NOTHING: &str = "This waiver waives nothing: ";
/// …and what the finding for an entry of `.excluding()` that matches nothing says first ([`unused_exclusion_violation`]).
const EXCLUDES_NOTHING: &str = "This exclusion excludes nothing: ";
const STATES_NO_REASON: &str = "This exclusion states no reason";
const WAIVERS_NOT_READ: &str = "This rule's waivers for ";

/// The comment a finding says waived nothing ([`stale_waiver_violation`]): the id it names, its file and its line.
/// `None`: another finding, or one of a `file` the host holds, which no other rule's waiver is compared with.
pub fn stale_waiver_of(v: &Violation) -> Option<(&str, &str, u32)> {
    let made = waives_nothing(v) && !v.file.is_empty();
    v.rule_id
        .as_deref()
        .filter(|_| made)
        .map(|id| (id, v.file.as_str(), v.line))
}

/// Whether `v` says that a waiver waived nothing ([`stale_waiver_violation`]).
fn waives_nothing(v: &Violation) -> bool {
    v.bypass_filters && v.message.starts_with(WAIVES_NOTHING)
}

/// The entry of `.excluding()` a finding says matches nothing ([`unused_exclusion_violation`]): the id of its rule, where it
/// has one, and the entry as written. `None`: another finding.
pub fn unused_exclusion_of(v: &Violation) -> Option<(Option<&str>, &str)> {
    let made = v.bypass_filters && v.message.starts_with(EXCLUDES_NOTHING);
    made.then_some((v.rule_id.as_deref(), v.element.as_str()))
}

/// Whether `v` is a finding that the end of a run may still drop ([`without_waivers_in_use`]): of a waiver comment or an
/// entry of `.excluding()` that another rule of its id may use.
pub fn settled_at_the_runs_end(v: &Violation) -> bool {
    stale_waiver_of(v).is_some() || unused_exclusion_of(v).is_some()
}

/// Whether `v` says that its rule did not judge what it names: a configuration finding, but for those the filters make
/// of a waiver, whose rule judged. Such a rule says nothing of its waivers (ADR-028 clause 1): what it left unread may be
/// what they waive, and an author told to remove a waiver that is in use loses the reason it states. The rule is red for
/// that finding, and once it is mended, each waiver that waives nothing is said.
pub(crate) fn did_not_judge(v: &Violation) -> bool {
    let of_a_waiver = [
        WAIVES_NOTHING,
        EXCLUDES_NOTHING,
        STATES_NO_REASON,
        WAIVERS_NOT_READ,
    ];
    v.bypass_filters && !of_a_waiver.iter().any(|says| v.message.starts_with(says))
}

/// The rules of a run that did not judge, read off what the run found.
#[derive(Default)]
struct NotJudged {
    /// The ids of those that say it themselves. A rule that asserts nothing gives its id as its `rule` alone.
    ids: HashSet<String>,
    /// Whether one did whose id nothing says: a rule file that did not load, or an emitter's finding, which names no rule.
    unknown: bool,
}

impl NotJudged {
    fn of<'v>(found: impl Iterator<Item = &'v Violation>) -> Self {
        let mut out = Self::default();
        for v in found.filter(|v| did_not_judge(v)) {
            out.unknown |=
                crate::emitter::is_emitter_finding(v) || crate::rule_file::is_of_a_rule_file(v);
            out.ids.extend(v.rule_id.clone());
            out.ids.insert(v.rule.clone());
        }
        out
    }

    fn holds(&self, id: Option<&str>) -> bool {
        self.unknown || id.is_some_and(|id| self.ids.contains(id))
    }
}

/// The findings of a run without those that say a waiver waived nothing, a comment or an entry of `.excluding()`, where a
/// rule of the run spent that waiver (ADR-028 clause 7: a waiver a rule of its id uses is in use), or where a rule of its id did not judge ([`NotJudged`]: it may
/// be the one that uses it); and each such finding once for a comment. Decided where the whole run is seen, for the first of two
/// rules that share an id is judged before the second has waived anything. The one that a rule file stopped at is said
/// whatever else did not judge: the file's own finding says to clear what is above it. So is an entry of a rule with no id,
/// which no other rule can share.
pub fn without_waivers_in_use(session: &Session, found: Vec<Violation>) -> Vec<Violation> {
    without_waivers_in_use_beside(session, found, &[])
}

/// [`without_waivers_in_use`] of a run that holds others of its findings, `beside`, apart from `found`.
pub(crate) fn without_waivers_in_use_beside(
    session: &Session,
    found: Vec<Violation>,
    beside: &[Violation],
) -> Vec<Violation> {
    let not_judged = NotJudged::of(found.iter().chain(beside));
    settled(session, found, &not_judged)
}

/// [`without_waivers_in_use_beside`] of a run that says apart whether a rule file gave it no rules (`unloaded`): then which ids
/// did not judge is not known.
pub(crate) fn without_waivers_in_use_after(
    session: &Session,
    found: Vec<Violation>,
    beside: &[Violation],
    unloaded: bool,
) -> Vec<Violation> {
    let mut not_judged = NotJudged::of(found.iter().chain(beside));
    not_judged.unknown |= unloaded;
    settled(session, found, &not_judged)
}

fn settled(session: &Session, found: Vec<Violation>, not_judged: &NotJudged) -> Vec<Violation> {
    let stopped_at: Vec<bool> = (0..found.len())
        .map(|i| {
            found
                .get(i + 1)
                .is_some_and(crate::rule_file::says_it_stopped)
        })
        .collect();
    let mut said: HashSet<(String, String, u32)> = HashSet::new();
    let mut kept = |v: &Violation, stopped_at: bool| {
        if let Some((id, entry)) = unused_exclusion_of(v) {
            let Some(id) = id else { return true };
            // Once for a list: two rule files may each hold one, and each is to be mended.
            let once = (id.to_owned(), format!("{entry}\0{}", v.file), 0);
            return (stopped_at || !not_judged.holds(Some(id)))
                && !session.was_used(id, entry)
                && said.insert(once);
        }
        if !waives_nothing(v) {
            return true;
        }
        if !stopped_at && not_judged.holds(v.rule_id.as_deref()) {
            return false;
        }
        stale_waiver_of(v).is_none_or(|(id, file, line)| {
            !session.was_spent(id, file, line)
                && said.insert((id.to_owned(), file.to_owned(), line))
        })
    };
    let found = found.into_iter().zip(stopped_at);
    found
        .filter_map(|(v, stopped_at)| kept(&v, stopped_at).then_some(v))
        .collect()
}

/// What to do about a waiver that waives nothing: remove its comment, or, where the comment names other rules too, whose
/// waivers it may be in use for, take the one id out of it. `among`: the waivers read beside it.
fn taken_out(waiver: &ExclusionComment, among: &[ExclusionComment]) -> String {
    let beside = |c: &ExclusionComment| {
        c.rule_id != waiver.rule_id && (&c.file, c.line) == (&waiver.file, waiver.line)
    };
    if among.iter().any(beside) {
        let id = &waiver.rule_id;
        format!(
            "Take '{id}' out of the comment, which names other rules too, and remove the comment if none is left"
        )
    } else {
        "Remove the comment".to_string()
    }
}

/// The way out for a waiver that a Markdown page shows and does not mean, in a place where the kernel does not see that it
/// is code (a fence in a quote, front matter, bug 0291).
fn shown_as_an_example(file: &str) -> &'static str {
    if crate::exclusion_comments::is_markdown_like(file) {
        " If the page shows it as an example, write it in backticks, or with an id no rule holds."
    } else {
        ""
    }
}

/// The finding for a waiver of a rule that waived nothing (ADR-028 clause 1), at the comment's file
/// (`file`, as a finding names it) and line: the one constructor of it. The kernel cannot tell why
/// it waives nothing, so the message names the ways: three, and a fourth where the rule has an
/// `.excluding(…)`, which takes a finding before a comment meets it. A configuration finding, as the
/// one for a waiver with no reason is: an error that no waiver, exclusion, baseline, diff or
/// `.warn()` removes (ADR-021 clause 5), written as that one is ([`undocumented_violation_in`]).
pub fn stale_waiver_violation(
    (comment, among): (&ExclusionComment, &[ExclusionComment]),
    file: &str,
    stamped_error: bool,
    ctx: &RuleContext,
) -> Violation {
    let words = &ctx.words;
    let (rule_id, line) = (&comment.rule_id, comment.line);
    let (under, moved, away) = if comment.is_block {
        (
            "between it and its end",
            "the comments are no longer around it",
            "if what it is to waive lies outside it, move its start or its end",
        )
    } else {
        (
            "on the line under it",
            "the comment is no longer on the line above it",
            "if it is one line away from what it is to waive, move it",
        )
    };
    let (left, excluded) = if ctx.exclusions.is_empty() {
        ("", String::new())
    } else {
        let step = words.step("excluding");
        (
            " left",
            format!("an exclusion of the rule (`.{step}(…)`) takes it first, or "),
        )
    };
    let mut keys = vec![
        "rule",
        "ruleId",
        "element",
        "file",
        "line",
        "message",
        "suggestion",
    ];
    keys.extend(stamped_error.then_some("severity"));
    keys.push("bypassFilters");
    Violation {
        rule: rule_id.clone(),
        rule_id: Some(rule_id.clone()),
        element: format!("{rule_id}@{file}:{line}"),
        file: file.to_string(),
        line,
        message: format!(
            "{WAIVES_NOTHING}'{rule_id}' has no finding{left} {under}. Either the finding it was written for is gone, or {excluded}{moved}, or '{rule_id}' does not judge this file. A waiver left where nothing is waived excuses the next violation written there."
        ),
        suggestion: Some(format!(
            "{}; or, {away}.{} If another rule shares the id '{rule_id}' and this waiver is its, check the two together ({}), or give each an id of its own, or write an entry in the `.{}(…)` of the rule that has the finding, in place of the comment. {}",
            taken_out(comment, among),
            shown_as_an_example(file),
            words.together(),
            words.step("excluding"),
            words.unsuppressable()
        )),
        severity: stamped_error.then_some(Severity::Error),
        bypass_filters: true,
        keys: Some(keys),
        ..Violation::default()
    }
}

/// The finding for the entry at `at` of a rule's `.excluding()` that matches no finding of it (ADR-028 clause 6, bug 1124):
/// the one constructor of it. The rule is `described` by its sentence, and named by its id where it has one. The entry is
/// its `element`, as written ([`Exclusion::shown`]), which is what a run folds it by and what an author searches for: it is
/// in no file the kernel knows, and a command gives it the rule file. The kernel cannot tell whether the rule has stopped to
/// look at what the entry is for (`examined` says at how much it looks), or the entry is left over, written otherwise than the
/// finding names itself, or in use for a rule or a run it does not see, so the remedy is one for each, and none of them is to
/// delete what another uses. The first comes before the word to take it out, which would remove the one sign of a rule gone
/// nearly blind, and asks for a look at the code: a rule that ends in `.notExist()` rightly examines nothing once the function
/// is renamed. A configuration finding, as every finding about a rule is.
pub(crate) fn unused_exclusion_violation(
    ctx: &RuleContext,
    examined: Option<i64>,
    described: Option<&str>,
    at: usize,
) -> Violation {
    let words = &ctx.words;
    let entry = &ctx.exclusions[at];
    let shown = entry.shown(words);
    let unstated = ctx.unstated.contains(&at);
    let silent = words.step("silent");
    let declared = format!(
        "{silent}({shown}, {})",
        words.text("<why it may match nothing here>")
    );
    let of = match &ctx.id {
        Some(id) => format!("'{id}'"),
        None => "this rule".to_owned(),
    };
    let compared = match entry {
        Exclusion::Text(_) => {
            "a text is compared whole with a finding's element, its file (the absolute path) and its message"
        }
        Exclusion::Pattern { .. } => {
            "a pattern is tested on a finding's element, its file (the absolute path) and its message"
        }
    };
    let missing = if unstated {
        format!(
            " `{silent}()` declares that an entry may match nothing, and this one states no reason, so it declares nothing."
        )
    } else {
        String::new()
    };
    let several =
        "Where it runs over several projects or environments and only some have the finding,";
    let declare = if unstated {
        format!("{several} give `{silent}()` the reason: {declared}.")
    } else {
        format!("{several} declare that with the reason: {declared}.")
    };
    let sibling = ctx.id.as_ref().map_or_else(String::new, |id| {
        format!(
            " If another rule shares the id '{id}' and uses it, check the two together ({}) or give each an id of its own.",
            words.together()
        )
    });
    let facts = crate::vacuity::RuleFacts {
        rule: described,
        id: ctx.id.as_deref(),
        class_name: "unnamed",
        reason: ctx.reason.as_deref(),
        words,
    };
    // Why it matches none, when the next finding would be excused, and what to do with it. A rule that says it looks at nothing
    // has lost no finding, and no other way to write the entry would match one.
    let (why, next, mend) = if ctx.expect_empty {
        let empty = words.step("expectEmpty");
        (
            format!(
                "The rule says by .{empty}() that it looks at nothing, so it has no finding for an entry to match."
            ),
            " once the rule looks at something",
            format!(
                "Take it out of this rule's exclusions, and write one for what the rule finds once it looks at something and .{empty}() goes;"
            ),
        )
    } else {
        let so_much = examined.map_or_else(String::new, |n| {
            let s = if n == 1 { "" } else { "s" };
            format!(": it examined {n} subject{s}")
        });
        let that = words.step("that");
        (
            format!(
                "Either the rule does not look at what it was written for any more{so_much}; or the finding is gone; or it is not written as the finding names itself: {compared}."
            ),
            "",
            format!(
                "First see whether what the entry is for is still in the code: where it is and the rule no longer looks at it, mend what the rule selects (its `.{that}()`, or the folders, slices or sides it was given) and keep the entry, which is what shows it. Else take it out of this rule's exclusions, or correct it;"
            ),
        )
    };
    let message = format!(
        "{EXCLUDES_NOTHING}{shown} matches no finding of {of}. {why}{missing} Left in the list, it excuses the next finding it matches{next}."
    );
    let suggestion = format!(
        "{mend} where several rules are given one list, give each rule the entries it uses, for another may use this one.{sibling} {declare} {}",
        words.unsuppressable()
    );
    Violation {
        element: shown,
        ..crate::vacuity::configuration_finding(&facts, message, Some(suggestion))
    }
}

/// What is said of a waiver comment that waived nothing.
pub fn stale_comment_notice(rule_id: &str, file: &str, line: u32) -> String {
    format!(
        "[eess] Exclusion comment for '{rule_id}' at {file}:{line} suppressed nothing. It may be stale, or out of reach: a single-line directive covers only the NEXT line. eess-exclude-start/-end covers a region instead."
    )
}

/// What is said of a waiver comment that covers only findings no waiver may suppress (bug 0817).
pub fn refused_comment_notice(rule_id: &str, file: &str, line: u32) -> String {
    format!(
        "[eess] Exclusion comment for '{rule_id}' at {file}:{line} covers a finding no waiver can suppress, so it waived nothing; it is not stale. That finding is not a verdict on the code: it says this rule could not judge what it names, and waiving it would pass what was never checked. Fix the cause its Fix: line names; the waiver applies again once the rule can judge that line."
    )
}

/// The known differences and decided answers of the pool's scenarios (finding 6127), shared with
/// the case runners.
#[cfg(test)]
#[path = "../../../conformance/replay/known.rs"]
mod known;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect_result::Evidence;
    use serde_json::Value;

    /// A recorded context (`tests/eess_pool/record.mjs`) as a [`RuleContext`].
    fn context(ctx: &Value) -> RuleContext {
        let text = |v: &Value| v.as_str().map(str::to_string);
        RuleContext {
            words: crate::words::TYPESCRIPT,
            reason: text(&ctx["reason"]),
            describe: text(&ctx["describe"]),
            id: text(&ctx["metadata"]["id"]),
            because: text(&ctx["metadata"]["because"]),
            suggestion: text(&ctx["metadata"]["suggestion"]),
            docs: text(&ctx["metadata"]["docs"]),
            exclusions: ctx["exclusions"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .map(|x| match x.as_str() {
                            Some(t) => Exclusion::Text(t.to_string()),
                            None => Exclusion::pattern(
                                x["$regex"].as_str().unwrap(),
                                x["flags"].as_str().unwrap(),
                            )
                            .unwrap(),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            expect_all_excluded: false,
            expect_empty: false,
            unstated: HashSet::new(),
            silent: ctx["silent"]
                .as_array()
                .map(|l| l.iter().map(|n| n.as_u64().unwrap() as usize).collect())
                .unwrap_or_default(),
        }
    }

    /// eess's answers (`tests/eess_pool/record.mjs`) for both copies of `applyFilters`: the stamp,
    /// `.excluding()`, waivers read from the disk (`tests/eess_pool/files/`) and from registered
    /// texts. What is kept (each finding's keys, in order), each write to stderr, the comment
    /// suppressions recorded, and, for the kernel's copy, whether the array it was given is handed
    /// back.
    #[test]
    fn both_copies_filter_as_eess_does() {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/filters.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        let scenarios = doc["filters"].as_array().unwrap();
        assert!(scenarios.len() >= 60, "{} scenarios", scenarios.len());
        // The scenarios answered otherwise on purpose are pinned whole beside the pool
        // (`tests/eess_pool/decided.json`, finding 6127): native's answer, compared with the pinned
        // one; the known list beside it holds the limits of the replay, by index.
        let pool = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/eess_pool");
        let known: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/known-differences.json"))
                .unwrap();
        let listed: Vec<String> = known["filters"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let mut used = super::known::KnownUse::new(
            "eess_pool/known-differences.json filters",
            listed.clone(),
            &pool,
            &["filters"],
        );
        for (index, case) in scenarios.iter().enumerate() {
            let kernel = case["flavor"] == "kernel";
            let ctx = &case["ctx"];
            let mut session = Session::new("/r");
            if let Some(registry) = ctx.get("registry") {
                let files: Vec<(String, Option<String>)> = registry["files"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, t)| (k.clone(), t.as_str().map(str::to_string)))
                    .collect();
                session
                    .source_text
                    .register(registry["root"].as_str().unwrap(), &files)
                    .unwrap();
            }
            let violations: Vec<Violation> =
                serde_json::from_value(case["violations"].clone()).unwrap();
            let filtered = apply_filters(
                &mut session,
                violations,
                &context(ctx),
                &mut DiskWaivers::default(),
                if kernel { Flavor::KERNEL } else { Flavor::TS },
            );
            let eess = &case["answer"];
            let kept: Vec<Value> = filtered
                .kept
                .iter()
                .map(crate::violation::host_entries)
                .collect();
            let suppressed: Vec<Value> = session
                .comment_suppressions()
                .iter()
                .map(|s| Value::from(vec![s.rule_id.as_str(), s.file.as_str()]))
                .collect();
            // The answer as compared: what is kept, stderr, the suppressions, and for the
            // kernel's copy whether the array given is handed back; stock's in the same form.
            let mut answer = serde_json::json!({
                "kept": kept,
                "stderr": session.stderr_writes().to_vec(),
                "suppressions": suppressed,
            });
            let mut stock = serde_json::json!({
                "kept": eess["kept"],
                "stderr": eess["stderr"],
                "suppressions": eess["suppressions"],
            });
            if kernel {
                answer["same"] = Value::Bool(filtered.receipt_kept);
                stock["same"] = Value::Bool(eess["same"] == true);
            }
            let key = index.to_string();
            used.saw(&key, Ok(answer != stock), &|| answer.clone());
            if used.is_decided(&key) || listed.contains(&key) {
                continue;
            }
            for field in ["kept", "stderr", "suppressions", "same"] {
                assert_eq!(answer[field], stock[field], "{field}: {case}");
            }
        }
        used.check(true);
    }

    /// A finding's file that is a relative path is the one in the folder the reader was given, wherever the
    /// process stands; an absolute one is itself.
    #[test]
    fn a_relative_file_is_read_in_the_folder_it_is_said_from() {
        let dir = std::env::temp_dir().join(format!("eess-waivers-in-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        let whole = dir.join("docs/a.md");
        std::fs::write(&whole, "<!-- eess-exclude r: why -->\n").unwrap();
        let mut here = DiskWaivers::in_folder(&dir.to_string_lossy());
        for file in ["docs/a.md", whole.to_str().unwrap()] {
            let Waivers::Read(read) = here.waivers(file) else {
                panic!("{file}: not read")
            };
            assert_eq!(read.exclusions.len(), 1, "{file}");
            assert!(matches!(here.waivers("a.md"), Waivers::Absent));
            here = DiskWaivers::in_folder("/");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A reader given a mask parses the masked text: a directive the mask blanks is not read.
    #[test]
    fn a_reader_with_a_mask_reads_the_masked_text() {
        let blank = |text: &str, _file: &str| " ".repeat(text.len());
        let text = "// eess-exclude demo/rule: why\nx\n";
        let comments = |w: Waivers| match w {
            Waivers::Read(parsed) => parsed.exclusions.len(),
            _ => panic!("not read"),
        };
        assert_eq!(comments(DiskWaivers::default().parse(text, "a.ts")), 1);
        assert_eq!(
            comments(DiskWaivers::with_mask(&blank).parse(text, "a.ts")),
            0
        );
    }

    /// Answers every file with one text, parsed as the disk reader would.
    struct Text(&'static str);
    impl WaiverSource for Text {
        fn waivers(&mut self, file: &str) -> Waivers {
            Waivers::Read(Arc::new(parse_exclusion_comments(self.0, file, None)))
        }

        fn read_files(&mut self) -> ReadFiles {
            ReadFiles::NamesNone(NamesNone::HandedNoProject)
        }
    }

    fn finding() -> Vec<Violation> {
        vec![Violation {
            rule: "r".into(),
            element: "a".into(),
            file: "a.ts".into(),
            line: 2,
            message: "m".into(),
            ..Violation::default()
        }]
    }

    fn kept(ctx: &RuleContext, text: &'static str) -> bool {
        let mut session = Session::new("/");
        apply_filters(
            &mut session,
            finding(),
            ctx,
            &mut Text(text),
            Flavor::KERNEL,
        )
        .receipt_kept
    }

    /// Answers every file with the comments a dialect's lexer would lend of it, read after `#`.
    struct Lent(&'static [(u32, &'static str)]);
    impl WaiverSource for Lent {
        fn waivers(&mut self, file: &str) -> Waivers {
            let comments = self.0.iter().copied();
            Waivers::Read(Arc::new(crate::exclusion_comments::parse_lexed_comments(
                comments, file, "#",
            )))
        }

        fn read_files(&mut self) -> ReadFiles {
            ReadFiles::NamesNone(NamesNone::HandedNoProject)
        }
    }

    /// The filters over lent comments (ADR-012's amendment, plan 0686 task 44): a waiver with a reason
    /// waives the next line's finding and is recorded; one with no reason still waives it, and becomes
    /// the finding whose remedy is written with the file's own introducer, `#`, never `//`.
    #[test]
    fn a_lent_waiver_is_applied_and_one_with_no_reason_is_told_in_its_own_form() {
        let ctx = RuleContext {
            id: Some("r".into()),
            ..RuleContext::default()
        };
        let mut session = Session::new("/");
        let filtered = apply_filters(
            &mut session,
            finding(),
            &ctx,
            &mut Lent(&[(1, "# eess-exclude r: the one place")]),
            Flavor::KERNEL,
        );
        assert!(filtered.kept.is_empty());
        assert_eq!(filtered.waived_by_comment.len(), 1);
        assert_eq!(
            serde_json::to_value(session.comment_suppressions()).unwrap(),
            serde_json::json!([{ "ruleId": "r", "file": "a.ts" }])
        );
        let mut session = Session::new("/");
        let filtered = apply_filters(
            &mut session,
            finding(),
            &ctx,
            &mut Lent(&[(1, "# eess-exclude r")]),
            Flavor::KERNEL,
        );
        assert_eq!(filtered.kept.len(), 1, "{:?}", filtered.kept);
        let told = filtered.kept[0].suggestion.as_deref().unwrap_or_default();
        assert!(
            told.starts_with("Add a reason: # eess-exclude r: <why>."),
            "{told}"
        );
        assert_eq!(filtered.kept[0].line, 1);
        // The finding of a file the kernel lexes keeps `//`, as stock's does.
        let slashes = undocumented_violation("r", "a.ts", 1, true);
        let told = slashes.suggestion.as_deref().unwrap_or_default();
        assert!(
            told.starts_with("Add a reason: // eess-exclude r: <why>."),
            "{told}"
        );
    }

    /// A comment that names a directive and is none, for it begins with something else, is said to the rule whose id it names
    /// and to no other (plan 0686, task 43): its author waived a finding that stays.
    #[test]
    fn a_lent_comment_that_names_a_waiver_and_is_none_is_said_to_its_rule() {
        let said = |id: Option<&str>| {
            let ctx = RuleContext {
                id: id.map(str::to_owned),
                ..RuleContext::default()
            };
            let mut session = Session::new("/");
            let filtered = apply_filters(
                &mut session,
                finding(),
                &ctx,
                &mut Lent(&[(1, "# noqa: E501  # eess-exclude r: why")]),
                Flavor::KERNEL,
            );
            assert_eq!(filtered.kept.len(), 1, "{:?}", filtered.kept);
            session.stderr
        };
        let told = said(Some("r"));
        assert!(
            told.starts_with(
                "[eess] The comment at a.ts:1 names eess-exclude for 'r' and waives nothing"
            ),
            "{told}"
        );
        assert_eq!(said(Some("other")), "");
        assert_eq!(said(None), "");
    }

    /// What the filters say of a rule is said as its host writes rules (plan 0686, task 43): what does not suppress a waiver
    /// with no reason, how a rule is given an id, and what an exclusion of every finding is declared by.
    #[test]
    fn what_the_filters_say_is_said_in_the_hosts_words() {
        let host = serde_json::json!({ "language": "python", "spelling": {
            "expectAllExcluded": "expect_all_excluded", "excluding": "excluding", "rule": "rule", "id": "id",
        } });
        let words = crate::words::Words::of_host(Some(&host)).unwrap();
        let run = |ctx: RuleContext, comments: &'static [(u32, &'static str)]| {
            let ctx = RuleContext {
                words: words.clone().commenting("#"),
                ..ctx
            };
            let mut session = Session::new("/");
            let kept = apply_filters(
                &mut session,
                finding(),
                &ctx,
                &mut Lent(comments),
                Flavor::KERNEL,
            )
            .kept;
            (kept, session.stderr)
        };
        let id = || RuleContext {
            id: Some("r".into()),
            ..RuleContext::default()
        };
        let (kept, _) = run(id(), &[(1, "# eess-exclude r")]);
        let told = kept[0].suggestion.as_deref().unwrap_or_default();
        assert!(
            told.ends_with(&words.clone().commenting("#").unsuppressable()),
            "{told}"
        );
        assert!(
            !told.contains("//") && !told.contains("overrides"),
            "{told}"
        );
        let (_, said) = run(RuleContext::default(), &[(1, "# eess-exclude r: why")]);
        assert!(
            said.contains("give the rule an id with .rule(id=\"<your-id>\");"),
            "{said}"
        );
        let all = RuleContext {
            exclusions: vec![Exclusion::Text("a".into())],
            ..id()
        };
        let (kept, _) = run(all, &[]);
        assert!(
            kept[0]
                .message
                .contains("declare it with .expect_all_excluded();"),
            "{kept:?}"
        );
    }

    // Finding 2501: only an `.excluding()` or a rule with an id that found exclusion comments
    // reassigns `result`; otherwise `executeCheck` throws the receipt itself.
    #[test]
    fn the_receipt_is_kept_unless_an_exclusion_or_a_comment_filtered_it() {
        let id = RuleContext {
            id: Some("r".into()),
            ..RuleContext::default()
        };
        assert!(kept(&id, "const a = 1\n"));
        assert!(!kept(&id, "// eess-exclude other: why\nconst a = 1\n"));
        assert!(kept(
            &RuleContext::default(),
            "// eess-exclude other: why\nconst a = 1\n"
        ));
        let excluding = RuleContext {
            exclusions: vec![Exclusion::Text("nothing".into())],
            ..RuleContext::default()
        };
        assert!(!kept(&excluding, "const a = 1\n"));
    }

    /// The kernel's `applyFilters` never tests a configuration finding against `.excluding()`, so a
    /// `/x/g` pattern starts the next finding where its last real match left it (finding 5040).
    /// eess (`internal.applyFilters`) keeps `x1` and excludes `x2`, saying nothing.
    #[test]
    fn a_configuration_finding_does_not_move_a_global_exclusions_last_index() {
        let mut session = Session::new("/");
        let found = vec![
            Violation {
                rule: "r".into(),
                element: "x1".into(),
                message: "m".into(),
                bypass_filters: true,
                ..Violation::default()
            },
            Violation {
                rule: "r".into(),
                element: "x2".into(),
                file: "a.ts".into(),
                line: 1,
                message: "m".into(),
                ..Violation::default()
            },
        ];
        let ctx = RuleContext {
            exclusions: vec![Exclusion::pattern("x", "g").unwrap()],
            ..RuleContext::default()
        };
        let filtered = apply_filters(
            &mut session,
            found,
            &ctx,
            &mut Text("const a = 1\n"),
            Flavor::KERNEL,
        );
        let kept: Vec<&str> = filtered.kept.iter().map(|v| v.element.as_str()).collect();
        assert_eq!(kept, ["x1"]);
        assert_eq!(session.stderr, "");
    }

    /// What the filters keep of two real findings under `exclusions` (each text, `silent()` where
    /// its index is in `silent`), declared with `.expectAllExcluded()` or not (eess bug 0233).
    fn excluded(exclusions: &[&str], silent: &[usize], declared: bool) -> Vec<Violation> {
        let mut session = Session::new("/");
        let found = ["x1", "x2"]
            .iter()
            .map(|e| Violation {
                rule: "r".into(),
                element: (*e).into(),
                file: "a.ts".into(),
                line: 1,
                message: "m".into(),
                ..Violation::default()
            })
            .collect();
        let ctx = RuleContext {
            id: Some("r/id".into()),
            describe: Some("modules should not x".into()),
            exclusions: exclusions
                .iter()
                .map(|x| Exclusion::Text((*x).into()))
                .collect(),
            silent: silent.iter().copied().collect(),
            expect_all_excluded: declared,
            ..RuleContext::default()
        };
        apply_filters(
            &mut session,
            found,
            &ctx,
            &mut Text("const a = 1\n"),
            Flavor::KERNEL,
        )
        .kept
    }

    /// eess bug 0233: exclusions that suppress every finding a rule produced are a configuration
    /// finding naming the rule and the count, unsuppressable; `silent()` does not quiet it, and
    /// `.expectAllExcluded()` declares it. Exclusions that leave a finding, or a rule that found
    /// nothing, say nothing of the kind. Beside it an entry that matches nothing is not said (ADR-028
    /// clause 1), nor is one with a reason in `silent()` ever.
    #[test]
    fn exclusions_that_suppress_every_finding_fail_by_name_unless_declared() {
        let all = excluded(&["x1", "x2"], &[], false);
        assert_eq!(all.len(), 1, "{all:?}");
        assert!(all[0].bypass_filters);
        assert_eq!(all[0].rule_id.as_deref(), Some("r/id"));
        assert_eq!(all[0].element, "r/id");
        assert!(
            all[0].message.starts_with(
                "this rule found 2 violation(s) and its .excluding() suppressed every one of them"
            ),
            "{}",
            all[0].message
        );
        assert!(all[0].message.contains(".expectAllExcluded()"));
        assert_eq!(excluded(&["x1", "x2"], &[0, 1], false).len(), 1);
        assert!(excluded(&["x1", "x2"], &[], true).is_empty());
        let some = excluded(&["x1"], &[], false);
        let left: Vec<&str> = some.iter().map(|v| v.element.as_str()).collect();
        assert_eq!(left, ["x2"]);
        assert_eq!(excluded(&["nothing"], &[0], false).len(), 2);
        assert_eq!(excluded(&["x1", "x2", "nothing"], &[], false).len(), 1);
    }

    /// What the filters say of a list over `found`, and what the run is told of it.
    fn listed(
        ctx: &RuleContext,
        found: Vec<Violation>,
        flavor: Flavor,
    ) -> (Vec<Violation>, Session) {
        let mut session = Session::new("/");
        let kept = apply_filters(&mut session, found, ctx, &mut Text("const a = 1\n"), flavor).kept;
        (kept, session)
    }

    /// A finding of the element `element`, in `a.ts`.
    fn of(element: &str) -> Violation {
        Violation {
            rule: "r".into(),
            element: element.into(),
            file: "/p/a.ts".into(),
            line: 1,
            message: format!("{element} calls eval"),
            ..Violation::default()
        }
    }

    /// A rule of the id `r` whose list is `entries`, and which declares that it may excuse all it finds.
    fn listing(entries: Vec<Exclusion>) -> RuleContext {
        RuleContext {
            exclusions: entries,
            expect_all_excluded: true,
            describe: Some("functions should not call eval".into()),
            ..rule(Some("r"))
        }
    }

    fn unused(kept: &[Violation]) -> Vec<&str> {
        let each = kept.iter().filter_map(unused_exclusion_of);
        each.map(|(_, entry)| entry).collect()
    }

    /// ADR-028 clause 6 (bug 1124): an entry of `.excluding()` that matches no finding of its rule is a finding of it, beside
    /// one in use, beside a finding that stays and where the rule finds nothing; it is said after the rule's own, on no
    /// stream, and the entries in use are kept for the run. Each copy of the filters alike.
    #[test]
    fn an_entry_that_matches_no_finding_is_a_finding_of_its_rule() {
        let text = |t: &str| Exclusion::Text(t.into());
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let ctx = listing(vec![
                text("run"),
                text("gone"),
                Exclusion::pattern("old$", "i").unwrap(),
            ]);
            let (kept, session) = listed(&ctx, vec![of("run"), of("stays")], flavor);
            assert_eq!(kept[0].element, "stays", "{flavor:?}");
            assert_eq!(unused(&kept), ["'gone'", "/old$/i"], "{flavor:?}");
            assert_eq!(kept.len(), 3);
            assert!(
                kept[1..]
                    .iter()
                    .all(|v| v.bypass_filters && v.is_error() && v.file.is_empty())
            );
            assert_eq!(kept[1].rule_id.as_deref(), Some("r"));
            assert_eq!(kept[1].rule, "functions should not call eval");
            assert_eq!(session.stderr, "", "{flavor:?}");
            assert!(session.was_used("r", "'run'") && !session.was_used("r", "'gone'"));
            let (kept, _) = listed(&ctx, Vec::new(), flavor);
            assert_eq!(unused(&kept), ["'run'", "'gone'", "/old$/i"], "{flavor:?}");
        }
    }

    /// The finding says which entry of which rule, how such an entry is compared, and what to do: never only to delete it,
    /// for another rule may use it, or another run. A rule with no id has no sibling, and `silent()` with no reason is told
    /// that a reason is what is missing.
    #[test]
    fn an_entry_that_matches_nothing_is_told_as_written_and_what_to_do() {
        let one = |ctx: RuleContext| {
            let (mut kept, _) = listed(&ctx, Vec::new(), Flavor::KERNEL);
            let said = kept.remove(0);
            (said.message, said.suggestion.unwrap_or_default())
        };
        let (text, pattern) = (
            Exclusion::Text("a.ts".into()),
            Exclusion::pattern("a$", "").unwrap(),
        );
        let (said, fix) = one(listing(vec![text.clone()]));
        assert!(
            said.starts_with("This exclusion excludes nothing: 'a.ts' matches no finding of 'r'.")
                && said.contains("a text is compared whole with")
                && !said.contains("silent"),
            "{said}"
        );
        for part in [
            "First see whether what the entry is for is still in the code: where it is and the rule no longer looks at it, mend what the rule selects (its `.that()`, or the folders, slices or sides it was given) and keep the entry",
            "Else take it out of this rule's exclusions, or correct it",
            "give each rule the entries it uses, for another may use this one",
            "If another rule shares the id 'r' and uses it, check the two together (`checkAll()`",
            "declare that with the reason: silent('a.ts', '<why it may match nothing here>').",
            "This finding cannot be suppressed",
        ] {
            assert!(fix.contains(part), "`{part}` is not in: {fix}");
        }
        // In that order, for the rule may have gone nearly blind, and the entry is then the one sign of it; at how much it
        // looks is said where it was counted.
        assert!(fix.find("First see").unwrap() < fix.find("Else take it out").unwrap());
        assert!(
            said.contains("does not look at what it was written for any more; or the finding"),
            "{said}"
        );
        for (examined, so_much) in [
            (4, "it examined 4 subjects;"),
            (1, "it examined 1 subject;"),
        ] {
            let evidence = Evidence {
                examined,
                ..Evidence::default()
            };
            let ruled = Sight::of(Some(&evidence));
            let ctx = listing(vec![text.clone()]);
            let mut session = Session::new("/");
            let left = apply_filters_with(
                &mut session,
                Vec::new(),
                &ctx,
                &mut Project::of(&[]),
                (Flavor::KERNEL, &ruled),
                None,
            );
            assert!(
                left.kept[0].message.contains(so_much),
                "{}",
                left.kept[0].message
            );
        }
        let (said, fix) = one(listing(vec![pattern]));
        assert!(said.contains("a pattern is tested on"), "{said}");
        assert!(
            fix.contains("silent(/a$/, '<why it may match nothing here>')"),
            "{fix}"
        );
        let nameless = RuleContext {
            id: None,
            ..listing(vec![text.clone()])
        };
        let (said, fix) = one(nameless);
        assert!(said.contains("matches no finding of this rule."), "{said}");
        assert!(!fix.contains("shares the id"), "{fix}");
        let unstated = RuleContext {
            unstated: HashSet::from([0]),
            ..listing(vec![text])
        };
        let (said, fix) = one(unstated);
        assert!(
            said.contains("this one states no reason, so it declares nothing."),
            "{said}"
        );
        assert!(
            fix.contains("give `silent()` the reason: silent('a.ts', "),
            "{fix}"
        );
    }

    /// An entry is in use where it matches a finding of the rule, whichever entry of the list takes it: the first does, and
    /// the order of a list decides nothing. A pattern that keeps its place (`g`) keeps it.
    #[test]
    fn an_entry_that_matches_a_finding_another_entry_took_is_in_use() {
        let entry = |t: &str| Exclusion::pattern(t, "g").unwrap();
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            for list in [["ru", "^run"], ["^run", "ru"]] {
                let ctx = listing(list.map(entry).to_vec());
                let (kept, session) = listed(&ctx, vec![of("run")], flavor);
                assert_eq!(unused(&kept), [""; 0], "{flavor:?} {list:?}");
                assert!(session.was_used("r", "/ru/g") && session.was_used("r", "/^run/g"));
            }
        }
    }

    /// `silent()` declares that an entry may match nothing where it says why, and only there: a reason of no words is none.
    #[test]
    fn silent_declares_with_a_reason_alone() {
        for (reason, said) in [
            (Some("only the api has one"), Silence::Stated),
            (Some(" \n"), Silence::Unstated),
            (Some(""), Silence::Unstated),
            (None, Silence::Unstated),
        ] {
            assert_eq!(Silence::stated(reason), said, "{reason:?}");
        }
        let entry = |t: &str, silence| (Exclusion::Text(t.into()), silence);
        let list = [
            entry("a", Silence::Plain),
            entry("b", Silence::Stated),
            entry("c", Silence::Unstated),
        ];
        assert_eq!(Silence::Stated.places(&list), HashSet::from([1]));
        assert_eq!(Silence::Unstated.places(&list), HashSet::from([2]));
        let ctx = RuleContext {
            silent: Silence::Stated.places(&list),
            unstated: Silence::Unstated.places(&list),
            ..listing(list.iter().map(|(entry, _)| entry.clone()).collect())
        };
        let (kept, _) = listed(&ctx, Vec::new(), Flavor::KERNEL);
        assert_eq!(unused(&kept), ["'a'", "'c'"]);
        // A second engine is handed both, by the places of the list.
        let handed = ctx.said();
        assert_eq!(
            (&handed["silent"], &handed["unstated"]),
            (&json!([1]), &json!([2]))
        );
    }

    /// Of a rule that says by `.expectEmpty()` that it looks at nothing, no finding is gone and no entry is written otherwise than
    /// one names itself: it says that instead, in the words of its host, and a second engine is handed it.
    #[test]
    fn an_entry_of_a_rule_that_looks_at_nothing_is_said_in_words_that_are_true_of_it() {
        let ctx = RuleContext {
            expect_empty: true,
            ..listing(vec![Exclusion::Text("gone".into())])
        };
        assert_eq!(ctx.said()["expectEmpty"], json!(true));
        assert!(
            !listing(Vec::new())
                .said()
                .to_string()
                .contains("expectEmpty")
        );
        let (kept, _) = listed(&ctx, Vec::new(), Flavor::KERNEL);
        let [found] = kept.as_slice() else {
            panic!("{kept:?}")
        };
        assert!(
            found.message.contains(
                "The rule says by .expectEmpty() that it looks at nothing, so it has no finding for an entry to match. Left in the list, it excuses the next finding it matches once the rule looks at something."
            ),
            "{}",
            found.message
        );
        assert!(
            !found.message.contains("Either the finding"),
            "{}",
            found.message
        );
        let mend = found.suggestion.as_deref().unwrap_or_default();
        assert!(
            mend.starts_with("Take it out of this rule's exclusions, and write one for what the rule finds once it looks at something and .expectEmpty() goes; where several rules")
                && mend.contains("silent('gone', "),
            "{mend}"
        );
    }

    /// ADR-028 clause 1: a rule that did not judge says nothing of its list either, for what it left unread may be what an
    /// entry is for; and a list that takes every finding, undeclared, is that finding alone. An entry that matches nothing is
    /// itself no such finding: the rule judged, and its waivers that waive nothing are said beside it.
    #[test]
    fn a_rule_that_did_not_judge_says_nothing_of_its_list() {
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let ctx = listing(vec![Exclusion::Text("gone".into())]);
            let (kept, session) = listed(&ctx, vec![of("run"), cause("r", Some("r"))], flavor);
            assert_eq!(unused(&kept), [""; 0], "{flavor:?}");
            assert_eq!(session.stderr, "", "{flavor:?}");
            let mut project = Project::of(&[("b.ts", "// eess-exclude r: left over\nx\n")]);
            let session = &mut Session::new("/");
            let kept = apply_filters(session, Vec::new(), &ctx, &mut project, flavor).kept;
            assert_eq!(unused(&kept), ["'gone'"], "{flavor:?}");
            assert_eq!(places(&kept), [("b.ts", 1)], "{flavor:?}");
        }
    }

    /// ADR-028 clause 7 for a list: at a run's end an entry that any rule of the id used is in use, one that none did is said
    /// once for each rule file that holds it, and none is said of an id of which a rule did not judge, or beside a rule file
    /// that did not load; but where a file stopped at it, and of a rule with no id, which no other shares, always.
    #[test]
    fn a_run_folds_an_entry_that_another_rule_of_its_id_used() {
        let entry = |id: Option<&str>, file: &str| Violation {
            file: file.into(),
            ..unused_exclusion_violation(
                &RuleContext {
                    id: id.map(str::to_owned),
                    ..listing(vec![Exclusion::Text("gone".into())])
                },
                None,
                None,
                0,
            )
        };
        let own = || entry(Some("r"), "/r/a.rules.ts");
        let left = |session: &Session, found| without_waivers_in_use(session, found).len();
        let none = Session::new("/r");
        assert_eq!(left(&none, vec![own(), own()]), 1);
        assert_eq!(
            left(&none, vec![own(), entry(Some("r"), "/r/b.rules.ts")]),
            2
        );
        let mut used = Session::new("/r");
        used.exclusion_used("other", "'gone'");
        used.exclusion_used("r", "/gone/");
        assert_eq!(
            left(&used, vec![own()]),
            1,
            "another id's, or a pattern written alike"
        );
        used.exclusion_used("r", "'gone'");
        assert_eq!(left(&used, vec![own()]), 0);
        let nameless = || entry(None, "/r/a.rules.ts");
        assert_eq!(left(&used, vec![nameless()]), 1);
        assert_eq!(left(&none, vec![own(), cause("r", Some("r"))]), 1);
        assert_eq!(left(&none, vec![own(), cause("s", Some("s"))]), 2);
        let command = crate::rule_file::Command {
            tool: "eess-ts",
            language: Language::TypeScript,
        };
        let met = crate::rule_file::Met::at_first_line("/r/broken.rules.ts", 2.0);
        let threw = crate::rule_file::Thrown::Error {
            message: "no registry".into(),
        };
        let broken = || command.failure(&met, &threw);
        assert_eq!(left(&none, vec![own(), nameless(), broken()]), 2);
        assert_eq!(
            left(&none, vec![own(), command.truncated(&met), broken()]),
            3
        );
        // It is no rule that did not judge: a waiver of the id that waives nothing is said beside it.
        assert!(!did_not_judge(&own()) && settled_at_the_runs_end(&own()));
        assert!(!settled_at_the_runs_end(&cause("r", Some("r"))));
    }

    /// An entry whose second reading calls the host: a member it holds is written for each entry that has matched nothing,
    /// and what writing it throws ends the terminal.
    #[test]
    fn an_entry_read_again_of_a_member_the_host_holds_may_throw() {
        struct Host(std::cell::Cell<u32>);
        impl MemberWriter for Host {
            fn text(&self, _: u64, _: Writing) -> Result<String, Thrown> {
                self.0.set(self.0.get() + 1);
                if self.0.get() < 3 {
                    return Ok("held run".into());
                }
                Err(Thrown {
                    name: "Error".into(),
                    message: "gone".into(),
                })
            }
            fn json(&self, _: u64, _: &str) -> Result<Option<Value>, Thrown> {
                Ok(None)
            }
            fn before(&self, _: &[(&'static str, &str)]) {}
        }
        let mut held = of("");
        held.written = Some(std::sync::Arc::new(crate::violation::Written {
            members: vec![(
                "element",
                crate::violation::WrittenMember {
                    text: Ok(String::new()),
                    json: Ok(None),
                    held: Some(0),
                    lookup: None,
                    disk: false,
                    falsy: false,
                    refused: None,
                },
            )],
        }));
        let entry = |t: &str| Exclusion::pattern(t, "").unwrap();
        // The first entry takes the finding (one reading); the second is read over it again (the next), and matches.
        let ctx = listing(vec![entry("run"), entry("held")]);
        let judged = |host: &Host| {
            let (mut session, mut source) = (Session::new("/"), Text("const a = 1\n"));
            let found = vec![held.clone()];
            let filtered = apply_filters_with(
                &mut session,
                found,
                &ctx,
                &mut source,
                (Flavor::KERNEL, &Sight::default()),
                Some(host),
            );
            (filtered.kept.len(), session.take_raised())
        };
        assert_eq!(judged(&Host(std::cell::Cell::new(0))), (0, None));
        let (kept, raised) = judged(&Host(std::cell::Cell::new(1)));
        assert_eq!((kept, raised.map(|t| t.message)), (0, Some("gone".into())));
    }

    /// The findings `text` leaves of `found` under the rule `id`, in either flavour, and what was said.
    fn filtered(
        id: &str,
        found: Vec<Violation>,
        text: &'static str,
        flavor: Flavor,
    ) -> (Vec<Violation>, String) {
        let ctx = RuleContext {
            id: Some(id.into()),
            ..RuleContext::default()
        };
        let mut session = Session::new("/");
        let kept = apply_filters(&mut session, found, &ctx, &mut Text(text), flavor).kept;
        (kept, session.stderr)
    }

    /// Each kept finding's id and line.
    fn ids_and_lines(kept: &[Violation]) -> Vec<(Option<&str>, u32)> {
        kept.iter()
            .map(|v| (v.rule_id.as_deref(), v.line))
            .collect()
    }

    /// Bug 0815: a waiver with no reason is a finding of the rule it names, with a remedy in that
    /// id, and never of another rule with a finding in its file.
    #[test]
    fn a_reasonless_waiver_is_a_finding_of_the_rule_it_names_only() {
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let (kept, _) = filtered(
                "this/rule",
                finding(),
                "// eess-exclude other/rule\nx\n",
                flavor,
            );
            let lines: Vec<u32> = kept.iter().map(|v| v.line).collect();
            assert_eq!(lines, [2], "{flavor:?}");
            let (kept, _) = filtered(
                "other/rule",
                finding(),
                "// eess-exclude other/rule\nx\n",
                flavor,
            );
            assert_eq!(
                ids_and_lines(&kept),
                [(Some("other/rule"), 1)],
                "{flavor:?}"
            );
            assert!(
                kept[0].suggestion.as_deref().is_some_and(
                    |s| s.starts_with("Add a reason: // eess-exclude other/rule: <why>")
                )
            );
        }
        // A finding that carries its own id is waived by that id: its reasonless waiver is reported.
        let own = vec![Violation {
            rule_id: Some("own/id".into()),
            ..finding().remove(0)
        }];
        let (kept, _) = filtered(
            "this/rule",
            own,
            "// eess-exclude own/id\nx\n",
            Flavor::KERNEL,
        );
        assert_eq!(ids_and_lines(&kept), [(Some("own/id"), 1)]);
    }

    /// Bug 0817: a waiver over a finding no waiver may suppress is said to be refused, never stale.
    #[test]
    fn a_waiver_over_an_unsuppressable_finding_is_refused_not_stale() {
        let unsuppressable = || {
            vec![Violation {
                bypass_filters: true,
                ..finding().remove(0)
            }]
        };
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let (kept, said) =
                filtered("r", unsuppressable(), "// eess-exclude r: why\nx\n", flavor);
            assert_eq!(kept.len(), 1, "{flavor:?}");
            assert_eq!(
                said,
                format!("{}\n", refused_comment_notice("r", "a.ts", 1)),
                "{flavor:?}"
            );
            // A waiver of another id reached nothing of this rule's, and is not this rule's to say.
            let (_, said) = filtered(
                "r",
                unsuppressable(),
                "// eess-exclude other: why\nx\n",
                flavor,
            );
            assert_eq!(said, "", "{flavor:?}");
            // Out of reach (the finding is on line 2, the waiver covers line 4), it is not refused; nor is it said to
            // waive nothing, of a rule that could not judge what it names (ADR-028 clause 1).
            let (kept, said) = filtered(
                "r",
                unsuppressable(),
                "x\nx\n// eess-exclude r: why\nx\n",
                flavor,
            );
            assert_eq!((kept.len(), said.as_str()), (1, ""), "{flavor:?}");
            // Over the same line of another file, it reached nothing: not refused.
            let found = vec![
                Violation {
                    line: 3,
                    ..finding().remove(0)
                },
                Violation {
                    file: "b.ts".into(),
                    bypass_filters: true,
                    ..finding().remove(0)
                },
            ];
            let ctx = RuleContext {
                id: Some("r".into()),
                ..RuleContext::default()
            };
            let mut session = Session::new("/");
            let texts = [
                ("a.ts", "// eess-exclude r: why\nx\nx\n"),
                ("b.ts", "x\nx\n"),
            ];
            let kept = apply_filters(&mut session, found, &ctx, &mut PerFile(&texts), flavor).kept;
            assert_eq!((kept.len(), session.stderr.as_str()), (2, ""), "{flavor:?}");
            // Over an unsuppressable finding of another id, it reached nothing of its own: not refused.
            let other = vec![Violation {
                rule_id: Some("other".into()),
                bypass_filters: true,
                ..finding().remove(0)
            }];
            let (kept, said) = filtered("r", other, "// eess-exclude r: why\nx\n", flavor);
            assert_eq!((kept.len(), said.as_str()), (1, ""), "{flavor:?}");
        }
    }

    /// Answers each file it names with its text, and no other file.
    struct PerFile<'t>(&'t [(&'static str, &'static str)]);
    impl WaiverSource for PerFile<'_> {
        fn waivers(&mut self, file: &str) -> Waivers {
            match self.0.iter().find(|(f, _)| *f == file) {
                Some((_, text)) => {
                    Waivers::Read(Arc::new(parse_exclusion_comments(text, file, None)))
                }
                None => Waivers::Absent,
            }
        }

        fn read_files(&mut self) -> ReadFiles {
            ReadFiles::NamesNone(NamesNone::HandedNoProject)
        }
    }

    /// The lines of the waivers that waived nothing among `kept` (ADR-028).
    fn stale_lines(kept: &[Violation]) -> Vec<u32> {
        let stale = kept.iter().filter(|v| v.message.starts_with(STALE));
        stale.map(|v| v.line).collect()
    }

    const STALE: &str = "This waiver waives nothing";

    /// A project of texts (ADR-028 clause 2): answers each of its files, names those it is told to (`named`: all of them,
    /// some, or a reason it names none), and counts each file it was asked to read.
    struct Project<'t> {
        texts: &'t [(&'static str, &'static str)],
        named: ReadFiles,
        asked: Vec<String>,
    }

    impl<'t> Project<'t> {
        fn of(texts: &'t [(&'static str, &'static str)]) -> Self {
            let named = ReadFiles::Named(texts.iter().map(|(f, _)| (*f).to_string()).collect());
            Project {
                texts,
                named,
                asked: Vec::new(),
            }
        }
    }

    impl WaiverSource for Project<'_> {
        fn waivers(&mut self, file: &str) -> Waivers {
            self.asked.push(file.to_string());
            PerFile(self.texts).waivers(file)
        }

        fn read_files(&mut self) -> ReadFiles {
            self.named.clone()
        }
    }

    fn rule(id: Option<&str>) -> RuleContext {
        RuleContext {
            id: id.map(str::to_string),
            ..RuleContext::default()
        }
    }

    fn places(kept: &[Violation]) -> Vec<(&str, u32)> {
        let stale = kept.iter().filter(|v| v.message.starts_with(STALE));
        stale.map(|v| (v.file.as_str(), v.line)).collect()
    }

    const CLEAN: [(&str, &str); 3] = [
        ("a.ts", "// eess-exclude r: it was here once\nx\n"),
        (
            "b.ts",
            "x\n// eess-exclude-start r: and here\nx\n// eess-exclude-end\n",
        ),
        ("c.ts", "// eess-exclude other: another rule's\nx\n"),
    ];

    /// ADR-028 clauses 1 to 3: a rule with no finding reads the waivers of its project's files, and each of its own
    /// that waives nothing is a finding at the comment's line, among its findings: a configuration finding, an error
    /// whatever the rule's severity, said by no notice. A waiver of another id is not this rule's.
    #[test]
    fn a_rule_with_no_finding_fails_for_each_waiver_of_its_own_that_waives_nothing() {
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let mut session = Session::new("/");
            let mut project = Project::of(&CLEAN);
            let filtered = apply_filters(
                &mut session,
                Vec::new(),
                &rule(Some("r")),
                &mut project,
                flavor,
            );
            assert!(!filtered.receipt_kept, "{flavor:?}");
            assert_eq!(
                places(&filtered.kept),
                [("a.ts", 1), ("b.ts", 2)],
                "{flavor:?}"
            );
            assert_eq!(
                (filtered.kept.len(), session.stderr.as_str()),
                (2, ""),
                "{flavor:?}"
            );
            for v in &filtered.kept {
                assert!(v.bypass_filters && v.rule_id.as_deref() == Some("r"));
                assert_eq!(
                    crate::violation::severity_for(v, Severity::Warn),
                    Severity::Error
                );
                assert_eq!(v.severity.is_some(), flavor.undocumented_is_stamped_error);
                for way in ["is gone", "no longer", "does not judge this file"] {
                    assert!(v.message.contains(way), "{}", v.message);
                }
                let fix = v.suggestion.as_deref().unwrap();
                assert!(
                    fix.starts_with("Remove the comment")
                        && fix.ends_with(&crate::words::TYPESCRIPT.unsuppressable()),
                    "{fix}"
                );
            }
            // Each file of the project once, and no other.
            assert_eq!(project.asked, ["a.ts", "b.ts", "c.ts"], "{flavor:?}");
        }
        // A rule with nothing to say keeps the receipt it was handed.
        let mut session = Session::new("/");
        let texts = [("a.ts", "x\n")];
        let filtered = apply_filters(
            &mut session,
            Vec::new(),
            &rule(Some("r")),
            &mut Project::of(&texts),
            Flavor::KERNEL,
        );
        assert!(filtered.kept.is_empty() && filtered.receipt_kept);
    }

    /// ADR-028 clause 7: a rule its terminal ends alone speaks of the waivers in files where it examined a subject, or has a
    /// finding; one whose findings a run may still take in, and one of which nobody says what it examined where, of each.
    #[test]
    fn a_rule_ended_alone_speaks_of_the_waivers_in_files_it_examined() {
        let evidence = |files: Option<&[&str]>| Evidence {
            examined: 1,
            files: files.map(|held| Arc::new(held.iter().map(|f| (*f).to_string()).collect())),
            ..Evidence::default()
        };
        let said = |sight: &Sight, found: Vec<Violation>| {
            let mut session = Session::new("/");
            let mut project = Project::of(&CLEAN);
            let ctx = rule(Some("r"));
            let ruled = (Flavor::KERNEL, sight);
            let kept =
                apply_filters_with(&mut session, found, &ctx, &mut project, ruled, None).kept;
            let places = places(&kept).into_iter().map(|(file, _)| file.to_string());
            (places.collect::<Vec<_>>(), project.asked)
        };
        let (one, none) = (evidence(Some(&["b.ts"])), evidence(Some(&[])));
        assert_eq!(said(&Sight::alone(Some(&one)), Vec::new()).0, ["b.ts"]);
        // What it does not speak of, it does not read.
        assert_eq!(said(&Sight::alone(Some(&one)), Vec::new()).1, ["b.ts"]);
        assert!(said(&Sight::alone(Some(&none)), Vec::new()).0.is_empty());
        for all in [
            Sight::of(Some(&one)),
            Sight::alone(Some(&evidence(None))),
            Sight::alone(None),
        ] {
            assert_eq!(said(&all, Vec::new()).0, ["a.ts", "b.ts"], "{all:?}");
        }
        // A file its own finding stands in is read for that finding, whatever it examined there.
        let found = Violation {
            file: "a.ts".into(),
            line: 9,
            element: "e".into(),
            ..Violation::default()
        };
        assert_eq!(said(&Sight::alone(Some(&none)), vec![found]).0, ["a.ts"]);
    }

    /// Clause 2's "every": a source that names one file of two says one, which is what the sabotage row "names only the
    /// first file" breaks; one that names a reason says none, and reads nothing it did not read before.
    #[test]
    fn what_a_source_names_is_what_is_read_and_a_reason_is_no_list() {
        let said = |named: ReadFiles| {
            let mut session = Session::new("/");
            let mut project = Project {
                named,
                ..Project::of(&CLEAN)
            };
            let filtered = apply_filters(
                &mut session,
                Vec::new(),
                &rule(Some("r")),
                &mut project,
                Flavor::KERNEL,
            );
            (filtered.kept.len(), project.asked.len(), session.stderr)
        };
        assert_eq!(
            said(ReadFiles::Named(vec!["a.ts".into()])),
            (1, 1, String::new())
        );
        assert_eq!(said(ReadFiles::Named(Vec::new())), (0, 0, String::new()));
        for reason in [
            NamesNone::ReadsNoComment,
            NamesNone::HandedNoProject,
            NamesNone::ReplaysARecordedGate,
        ] {
            assert_eq!(
                said(ReadFiles::NamesNone(reason)),
                (0, 0, String::new()),
                "{reason:?}"
            );
            assert_ne!(ReadFiles::NamesNone(reason), ReadFiles::Named(Vec::new()));
        }
        // A rule with no id is asked nothing: no comment applies to it.
        let mut session = Session::new("/");
        let mut project = Project::of(&CLEAN);
        let filtered = apply_filters(
            &mut session,
            Vec::new(),
            &rule(None),
            &mut project,
            Flavor::KERNEL,
        );
        assert!(filtered.kept.is_empty() && project.asked.is_empty());
    }

    /// Beside a finding: the waiver that waives it is spent; the one in its file that waives nothing is the finding,
    /// whoever the source is (the notice it was is gone); one in a file no finding names is read where the source
    /// names its files, and only there.
    #[test]
    fn beside_a_finding_a_waiver_that_waives_nothing_is_a_finding_whoever_the_source_is() {
        let texts = [
            (
                "a.ts",
                "// eess-exclude r: this one is meant\nx\n\n// eess-exclude r: this one is left over\nx\n",
            ),
            ("b.ts", "// eess-exclude r: and this\nx\n"),
        ];
        let mut session = Session::new("/");
        let mut project = Project::of(&texts);
        let filtered = apply_filters(
            &mut session,
            finding(),
            &rule(Some("r")),
            &mut project,
            Flavor::KERNEL,
        );
        assert!(filtered.waived_by_comment.len() == 1 && !filtered.receipt_kept);
        assert_eq!(places(&filtered.kept), [("a.ts", 4), ("b.ts", 1)]);
        assert_eq!((filtered.kept.len(), session.stderr.as_str()), (2, ""));
        // Each file once: the finding's is not read a second time for being named.
        assert_eq!(project.asked, ["a.ts", "b.ts"]);
        let mut session = Session::new("/");
        let filtered = apply_filters(
            &mut session,
            finding(),
            &rule(Some("r")),
            &mut PerFile(&texts),
            Flavor::KERNEL,
        );
        assert_eq!(places(&filtered.kept), [("a.ts", 4)]);
        assert_eq!(session.stderr, "");
    }

    /// Clause 4: a waiver with no reason that waives nothing is one finding, the waiver that waives nothing, in a clean
    /// file and beside a finding alike (bug 0837: "it is silently suppressing a real finding" was false of it). One with
    /// no reason that does waive a finding is the error it was.
    #[test]
    fn a_reasonless_waiver_that_waives_nothing_is_said_once_as_that() {
        let texts = [("b.ts", "// eess-exclude r\nx\n")];
        let mut session = Session::new("/");
        let clean = apply_filters(
            &mut session,
            Vec::new(),
            &rule(Some("r")),
            &mut Project::of(&texts),
            Flavor::KERNEL,
        );
        assert_eq!(
            (places(&clean.kept), clean.kept.len()),
            (vec![("b.ts", 1)], 1)
        );
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            // Beside a finding on line 1 that nothing waives: the finding, and the comment on line 3 said once.
            let (kept, said) = filtered("r", finding(), "x\nx\n// eess-exclude r\nx\n", flavor);
            assert_eq!(
                (stale_lines(&kept), kept.len(), said.as_str()),
                (vec![3], 2, ""),
                "{flavor:?}"
            );
            assert!(
                kept.iter()
                    .all(|v| !v.message.starts_with("This exclusion states no reason"))
            );
            // Over the finding: it waives it, and is the error for a waiver with no reason, alone.
            let (kept, _) = filtered("r", finding(), "// eess-exclude r\nx\n", flavor);
            assert_eq!((stale_lines(&kept), kept.len()), (vec![], 1), "{flavor:?}");
            assert!(
                kept[0]
                    .message
                    .starts_with("This exclusion states no reason")
            );
        }
    }

    /// Clause 5: a waiver over a finding no waiver may suppress stays refused, a notice, and is no finding.
    #[test]
    fn a_refused_waiver_is_not_a_waiver_that_waives_nothing() {
        let texts = [("a.ts", "// eess-exclude r: why\nx\n")];
        let found = vec![Violation {
            bypass_filters: true,
            ..finding().remove(0)
        }];
        let mut session = Session::new("/");
        let filtered = apply_filters(
            &mut session,
            found,
            &rule(Some("r")),
            &mut Project::of(&texts),
            Flavor::KERNEL,
        );
        assert!(places(&filtered.kept).is_empty() && filtered.kept.len() == 1);
        assert_eq!(
            session.stderr,
            format!("{}\n", refused_comment_notice("r", "a.ts", 1))
        );
    }

    /// Clause 3: an exclusion that is there and removes the rule's finding removes no waiver that waives nothing, nor
    /// does one that matches that finding's own file or its words.
    #[test]
    fn an_exclusion_removes_no_waiver_that_waives_nothing() {
        let texts = [
            ("a.ts", "x\n"),
            ("b.ts", "// eess-exclude r: left over\nx\n"),
        ];
        let ctx = RuleContext {
            exclusions: vec![
                Exclusion::Text("a.ts".into()),
                Exclusion::Text("b.ts".into()),
            ],
            expect_all_excluded: true,
            silent: HashSet::from([1]),
            ..rule(Some("r"))
        };
        let mut session = Session::new("/");
        let filtered = apply_filters(
            &mut session,
            finding(),
            &ctx,
            &mut Project::of(&texts),
            Flavor::KERNEL,
        );
        assert_eq!(
            (places(&filtered.kept), filtered.kept.len()),
            (vec![("b.ts", 1)], 1)
        );
        assert!(!filtered.receipt_kept);
    }

    /// ADR-028 clause 1, the fourth way: an exclusion of the rule takes a finding before a comment meets it, which is said
    /// where the rule has one, and nowhere else.
    #[test]
    fn an_exclusion_that_takes_the_finding_first_is_named_where_the_rule_has_one() {
        let texts = [("a.ts", "// eess-exclude r: why\nx\n")];
        let said = |exclusions: Vec<Exclusion>, found: Vec<Violation>| {
            let ctx = RuleContext {
                exclusions,
                expect_all_excluded: true,
                ..rule(Some("r"))
            };
            let mut session = Session::new("/");
            let project = &mut Project::of(&texts);
            let kept = apply_filters(&mut session, found, &ctx, project, Flavor::KERNEL).kept;
            assert_eq!(places(&kept), [("a.ts", 1)]);
            kept[0].message.clone()
        };
        let excluded = said(vec![Exclusion::Text("a.ts".into())], finding());
        assert!(
            excluded.contains("has no finding left on the line under it")
                && excluded
                    .contains("or an exclusion of the rule (`.excluding(…)`) takes it first, or"),
            "{excluded}"
        );
        let plain = said(Vec::new(), Vec::new());
        assert!(
            plain.contains("has no finding on the line under it") && !plain.contains("exclusion"),
            "{plain}"
        );
    }

    /// A project that is held names, for a rule, the files that hold a waiver of it, in its order, by the parser's own
    /// reading of each (a directive in a code block or in a file whose comments the kernel does not read is none); and
    /// the rule is said with them where it has an id and its source names any (ADR-028 clause 2).
    #[test]
    fn a_rule_is_said_with_the_files_its_project_holds_a_waiver_of_it_in() {
        let index = WaiverIndex::of([
            ("c.md".to_string(), "<!-- eess-exclude r: why -->\n"),
            (
                "a.ts".to_string(),
                "// eess-exclude other: why\nx\n// eess-exclude-start r: why\n// eess-exclude-end\n",
            ),
            (
                "d.md".to_string(),
                "```\n<!-- eess-exclude r: shown -->\n```\n",
            ),
            (
                "e.feature".to_string(),
                "# eess-exclude r: why\n// eess-exclude r: why\n<!-- eess-exclude r: why -->\n",
            ),
        ]);
        assert_eq!(index.files_of("r"), ["c.md", "a.ts"]);
        assert_eq!(index.files_of("other"), ["a.ts"]);
        assert!(index.files_of("none").is_empty());
        let said = |id: Option<&str>, named: ReadFiles| {
            let mut project = Project {
                named,
                ..Project::of(&[])
            };
            rule(id).said_with(&mut project, None)["waiverFiles"].clone()
        };
        let files = ReadFiles::Named(index.files_of("r"));
        assert_eq!(said(Some("r"), files.clone()), json!(["c.md", "a.ts"]));
        assert_eq!(said(Some("r"), ReadFiles::Named(Vec::new())), json!([]));
        assert_eq!(said(None, files), Value::Null);
        let none = ReadFiles::NamesNone(NamesNone::HandedNoProject);
        assert_eq!(said(Some("r"), none), Value::Null);
        // Where the receipt says which files held a subject, one that held none is told apart: a terminal that sees the
        // rule alone says nothing of its waivers, and a run says them.
        let mut project = Project {
            named: ReadFiles::Named(index.files_of("r")),
            ..Project::of(&[])
        };
        let held = BTreeSet::from(["c.md".to_string()]);
        assert_eq!(
            rule(Some("r")).said_with(&mut project, Some(&held))["waiverFiles"],
            json!(["c.md", { "file": "a.ts", "examined": false }])
        );
    }

    /// What to do about it is true of the comment it is: one that names other rules too keeps their waivers, which may be in
    /// use, and loses this id alone; in a Markdown page, one that is an example has a way out of its own.
    #[test]
    fn what_to_do_about_a_waiver_that_waives_nothing_is_true_of_its_comment() {
        let texts = [
            (
                "a.ts",
                "// eess-exclude r, other: why\nx\n// eess-exclude r: why\nx\n",
            ),
            ("b.md", "<!-- eess-exclude r: why -->\nx\n"),
        ];
        let example = "If the page shows it as an example, write it in backticks, or with an id no rule holds.";
        // In a file with no finding of the rule, and beside one.
        for beside in [false, true] {
            let out_of_reach = || Violation {
                line: 9,
                ..finding().remove(0)
            };
            let found: Vec<Violation> = beside.then(out_of_reach).into_iter().collect();
            let project = &mut Project::of(&texts);
            let mut session = Session::new("/");
            let ctx = rule(Some("r"));
            let kept = apply_filters(&mut session, found, &ctx, project, Flavor::KERNEL).kept;
            let stale = kept.iter().filter(|v| v.message.starts_with(STALE));
            let fixes: Vec<&str> = stale.filter_map(|v| v.suggestion.as_deref()).collect();
            assert_eq!(fixes.len(), 3, "{fixes:?}");
            assert!(
                fixes[0]
                    .starts_with("Take 'r' out of the comment, which names other rules too, and remove the comment if none is left; or, "),
                "{}",
                fixes[0]
            );
            assert!(
                fixes[1].starts_with("Remove the comment; or, "),
                "{}",
                fixes[1]
            );
            let shown: Vec<bool> = fixes.iter().map(|f| f.contains(example)).collect();
            assert_eq!(shown, [false, false, true]);
        }
    }

    /// The finding of a rule that did not judge: a configuration finding of its own.
    fn cause(rule: &str, rule_id: Option<&str>) -> Violation {
        Violation {
            rule: rule.into(),
            rule_id: rule_id.map(str::to_string),
            message: "the selector matched nothing".into(),
            bypass_filters: true,
            ..Violation::default()
        }
    }

    /// ADR-028 clause 1: a rule that did not judge (a selector that matched nothing, a subject it could not read, every
    /// finding excluded and not declared) says nothing of its waivers, beside its findings or in any other file, and reads
    /// no file to look for them; its own finding stands. What the filters say of a waiver itself (one with no reason) is
    /// no such finding, and hushes nothing.
    #[test]
    fn a_rule_that_did_not_judge_says_nothing_of_its_waivers() {
        let texts = [
            (
                "a.ts",
                "// eess-exclude r\nx\n// eess-exclude r: left over\nx\n",
            ),
            ("b.ts", "// eess-exclude r: left over\nx\n"),
        ];
        let stale = |found: Vec<Violation>, exclusions: Vec<Exclusion>, flavor: Flavor| {
            let ctx = RuleContext {
                exclusions,
                ..rule(Some("r"))
            };
            let mut project = Project::of(&texts);
            let kept =
                apply_filters(&mut Session::new("/"), found, &ctx, &mut project, flavor).kept;
            let places = places(&kept).into_iter();
            let places: Vec<(String, u32)> = places.map(|(f, l)| (f.to_string(), l)).collect();
            (places, kept.len(), project.asked)
        };
        for flavor in [Flavor::KERNEL, Flavor::TS] {
            let none: Vec<(String, u32)> = Vec::new();
            let of_no_file = vec![cause("r", None)];
            let (said, kept, asked) = stale(of_no_file, Vec::new(), flavor);
            assert_eq!((said, kept), (none.clone(), 1), "{flavor:?}");
            assert!(!asked.contains(&"b.ts".to_string()), "{asked:?}");
            let beside = [finding(), vec![cause("r", Some("r"))]].concat();
            let (said, _, asked) = stale(beside, Vec::new(), flavor);
            assert_eq!(said, none, "{flavor:?}");
            assert!(!asked.contains(&"b.ts".to_string()), "{asked:?}");
            let (said, kept, _) = stale(finding(), vec![Exclusion::Text("a.ts".into())], flavor);
            assert_eq!((said, kept), (none, 1), "{flavor:?}");
            // The rule judged: its waiver with no reason is said, and so are those that waive nothing.
            let (said, kept, _) = stale(finding(), Vec::new(), flavor);
            let each = [("a.ts".to_string(), 3), ("b.ts".to_string(), 1)];
            assert_eq!((said.as_slice(), kept), (each.as_slice(), 3), "{flavor:?}");
        }
    }

    /// ADR-028 clause 1 at a run's end: a waiver of `r` that one rule says waives nothing is not said where another rule of
    /// `r` did not judge, or where one did whose id nothing says; it is, whatever did not judge of another id, and whatever
    /// else is said of a waiver. A rule file that stopped at that very finding stopped for it, so it is said.
    #[test]
    fn a_run_says_none_of_an_id_of_which_a_rule_did_not_judge() {
        let waiver = |file: &str, line| {
            stale_waiver_violation(
                (
                    &ExclusionComment {
                        rule_id: "r".into(),
                        reason: "why".into(),
                        file: file.into(),
                        line,
                        is_block: false,
                        end_line: None,
                    },
                    &[],
                ),
                file,
                true,
                &rule(Some("r")),
            )
        };
        let command = crate::rule_file::Command {
            tool: "eess-ts",
            language: Language::TypeScript,
        };
        let met = crate::rule_file::Met::at_first_line("/r/arch.rules.ts", 2.0);
        let threw = crate::rule_file::Thrown::Error {
            message: "no registry".into(),
        };
        let said = |others: Vec<Violation>| {
            let mut found = vec![waiver("/r/a.ts", 1)];
            found.extend(others);
            places(&without_waivers_in_use(&Session::new("/r"), found)).len()
        };
        for (why, other) in [
            ("its own id", cause("a sentence", Some("r"))),
            ("its id as its rule alone", cause("r", None)),
            ("a rule file that threw", command.failure(&met, &threw)),
            (
                "a rule file with no rules",
                command.contributed_no_rules("/r/arch.rules.ts"),
            ),
            (
                "a receipt with no evidence",
                crate::emitter::no_receipt_violation(),
            ),
        ] {
            assert_eq!(said(vec![other]), 0, "{why}");
        }
        let not_read = (
            "/r/b.ts".into(),
            "two roots claim it".into(),
            "name one".into(),
        );
        let ctx = rule(Some("r"));
        let not_read =
            refused_waivers(&mut Session::new("/r"), &ctx, None, vec![not_read], None).remove(0);
        for (why, other) in [
            ("a file of r whose waivers were not read", not_read),
            ("another id's", cause("s", Some("s"))),
            ("a rule with no id", cause("a sentence", None)),
            ("a violation of r", finding().remove(0)),
            (
                "a waiver of r with no reason",
                undocumented_violation("r", "/r/b.ts", 1, true),
            ),
            (
                "findings a filter missed",
                command.baseline_not_applied("/r/arch.rules.ts", Some("known.json"), false),
            ),
        ] {
            assert_eq!(said(vec![other]), 1, "{why}");
        }
        // The file stopped at the waiver of `/r/a.ts`, not at that of `/r/b.ts`.
        let stopped = || command.truncated(&met);
        let found = vec![waiver("/r/b.ts", 1), waiver("/r/a.ts", 1), stopped()];
        let left = without_waivers_in_use(&Session::new("/r"), found);
        assert_eq!(places(&left), [("/r/a.ts", 1)]);
        assert_eq!(said(vec![finding().remove(0), stopped()]), 0);
        // What did not judge may be held apart from the findings.
        let beside = [cause("r", Some("r"))];
        let found = vec![waiver("/r/a.ts", 1)];
        let left = without_waivers_in_use_beside(&Session::new("/r"), found, &beside);
        assert!(left.is_empty());
    }

    /// A project that holds a file nobody could read refuses each of its rules (bugs 0910, 1163), and what refuses one names no id
    /// that a run could tell others by. So nothing is said of a comment or an entry in that run, by the first refusal, which says
    /// why, or by a later one, which names the first.
    #[test]
    fn a_run_says_nothing_of_a_list_beside_a_rule_refused_for_a_file_nobody_could_read() {
        let command = crate::rule_file::Command {
            tool: "eess-ts",
            language: Language::TypeScript,
        };
        let met = crate::rule_file::Met::at_first_line("/r/arch.rules.ts", 1.0);
        let refused = |rule: &str| {
            let error = crate::rule_file::Thrown::ConfigError {
                subject: rule.to_string(),
                message: format!(
                    "eess-native declined rule \"{rule}\" (source-file-not-read): tsconfig.json: a.ts\nFix: mend it."
                ),
                cause: None,
            };
            Err(command.failure_or_violations(&met, &error))
        };
        let builders = vec![refused("one"), refused("two")];
        let file = crate::cli::RuleFile::Loaded(builders);
        let mut files = vec![("/r/arch.rules.ts".to_string(), file)];
        crate::rule_file::said_once(&mut files);
        let crate::cli::RuleFile::Loaded(builders) = files.remove(0).1 else {
            panic!("the rule file loaded");
        };
        let refusals: Vec<Violation> = builders.into_iter().flat_map(Result::unwrap_err).collect();
        assert!(refusals[1].message.contains("the reason said above of one"));
        let ctx = RuleContext {
            exclusions: vec![Exclusion::Text("gone".into())],
            ..rule(Some("r"))
        };
        let comment = ExclusionComment {
            rule_id: "r".into(),
            reason: "why".into(),
            file: "/r/a.ts".into(),
            line: 1,
            is_block: false,
            end_line: None,
        };
        let left_over = || {
            let waiver = stale_waiver_violation((&comment, &[]), "/r/a.ts", true, &ctx);
            vec![waiver, unused_exclusion_violation(&ctx, None, None, 0)]
        };
        let said = |others: &[Violation]| {
            let found = left_over().into_iter().chain(others.iter().cloned());
            let left = without_waivers_in_use(&Session::new("/r"), found.collect());
            left.len() - others.len()
        };
        assert_eq!(said(&[]), 2);
        for refusal in &refusals {
            assert_eq!(
                said(std::slice::from_ref(refusal)),
                0,
                "{}",
                refusal.message
            );
        }
    }

    /// Clause 2: a file the source names is looked up as a finding's is (ADR-024), and where that lookup refuses,
    /// nothing is added and the disk is not asked: not ADR-024's error, which is for a violating file.
    #[test]
    fn a_refused_lookup_of_a_file_only_the_source_names_adds_nothing() {
        let mut session = Session::new("/");
        session.source_text = crate::source_roots::SourceText {
            slot: crate::source_roots::Slot::Unreadable(crate::source_roots::Foreign::Shape(
                "99".into(),
            )),
        };
        let texts = [("/r/b.ts", "// eess-exclude r: left over\nx\n")];
        let mut project = Project::of(&texts);
        let filtered = apply_filters(
            &mut session,
            Vec::new(),
            &rule(Some("r")),
            &mut project,
            Flavor::KERNEL,
        );
        assert!(filtered.kept.is_empty() && filtered.receipt_kept);
        assert!(project.asked.is_empty(), "{:?}", project.asked);
        assert_eq!(session.stderr, "");
    }
}
