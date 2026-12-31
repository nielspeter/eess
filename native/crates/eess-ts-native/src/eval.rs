//! Judge recorded rules. A rule arrives as the chain its rule file wrote, as data.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use eess_kernel::Session;
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::filters::{
    Exclusion, Flavor, RuleContext, Sight, Silence, WaiverSource, Waivers, apply_filters_with,
};
use eess_kernel::jsre::why_refused;
use eess_kernel::violation::{Severity, Violation, stamp_severity};
use eess_kernel::words::TYPESCRIPT;
use serde_json::Value;

use crate::glob::Glob;
use crate::project::{File, ModuleEdge, Project};

/// Builder queries (`subjects()`, `examinedUnits()`): what a test asks a builder without running it.
pub mod queries;

/// `diagnose()` and `orphanExclusions()`: what each rule cannot enforce, and the exclusion comments
/// that name no rule (what `doctor` reports).
pub mod diagnose;

/// A `!…` that takes nothing out of what another glob of its step matches, so that every import passes the step.
mod allows_all;
/// A condition that is given an empty list, and so finds nothing in any project.
pub(crate) mod asks_nothing;
/// An import glob that is a folder's own path, or a scope alone, and so finds no import of what is in it.
mod bare_folder;
/// A glob written as an import is, `./x*`, and the imports it passes over.
mod by_text;
#[cfg(test)]
mod held;
/// What a rule's receipt says of it beside its findings.
mod looked;
/// What a rule declares missing, `.expectMissing()`, and what is wrong with a declaration.
mod missing;
/// What meets each glob that a rule forbids an import by, for `diagnose()` and `doctor`.
pub mod targets;
/// A `crossLayer()` rule whose `mapping()` keeps no pair of files.
mod unpaired;

/// One rule judged: the gates about the rule itself, its selection, then its conditions.
mod judge;
use judge::judge;

/// A finding as the engine's conditions draft it; the kernel's [`Violation`] is what leaves here.
#[derive(Clone)]
pub struct Finding {
    /// The rule as a sentence.
    pub rule: String,
    pub rule_id: String,
    pub severity: &'static str,
    pub element: String,
    pub file: String,
    pub line: u32,
    pub kind: &'static str,
    pub message: String,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    pub code_frame: Option<String>,
    pub measured: Option<u32>,
    pub related_files: Option<Vec<String>>,
    /// What a baseline knows the finding by, where the condition gives it one (`ArchViolation.identity`).
    pub identity: Option<String>,
    /// Whether the report shows the source around the line.
    pub framed: bool,
    /// The keys of eess-ts's object for this finding, in its constructor's order ([`crate::shapes`]);
    /// `None`: `createViolation`'s.
    pub keys: Option<&'static [&'static str]>,
}

/// What a recorded rule file calls a rule that has no `.rule({ id })`.
pub const NO_ID: &str = "(no id)";

/// The name `TerminalBuilder.describeRule()` gives an id-less rule whose builder composes no
/// sentence of its own (`crossLayer()`'s `PairFinalBuilder`).
pub(crate) const UNNAMED: &str = "unnamed";

/// `describeRule().rule` of the rule's builder, what its gates name it by: its id where it has
/// one; else `unnamed` for a `crossLayer()` rule, whose `PairFinalBuilder` keeps
/// `TerminalBuilder.describeRule()` (finding 5514); else its sentence.
pub(crate) fn described(rule: &Rule) -> String {
    if rule.id != NO_ID {
        rule.id.clone()
    } else if matches!(rule.whole, Some(crate::eval_rest::Whole::CrossLayer { .. })) {
        UNNAMED.to_string()
    } else {
        rule.sentence.clone()
    }
}

impl Finding {
    /// The kernel's violation. A rule with no id has none here either, and is named by its sentence.
    fn into_violation(self, rule: &Rule, frame: &dyn Fn(&str, u32) -> Option<String>) -> Violation {
        let named = |text: String| {
            if text == NO_ID {
                rule.sentence.clone()
            } else {
                text
            }
        };
        let code_frame = if self.framed {
            frame(&self.file, self.line)
        } else {
            self.code_frame
        };
        let mut v = Violation {
            rule: named(self.rule),
            rule_id: (self.rule_id != NO_ID).then_some(self.rule_id),
            element: named(self.element),
            file: self.file,
            line: self.line,
            related_files: self.related_files,
            identity: self.identity,
            message: self.message,
            measured: self.measured.map(f64::from),
            because: self.because,
            code_frame,
            suggestion: self.suggestion,
            docs: self.docs,
            bypass_filters: self.kind == "configuration",
            ..Violation::default()
        };
        // eess-ts's `metricViolation` writes what it counts (`unit ?? metric`): the identity's last
        // part, `lines` counted as code lines (bug 0170); `haveMaxExports` its own.
        if v.measured.is_some() {
            v.measured_unit = v
                .identity
                .as_deref()
                .and_then(|i| i.rsplit("::").next())
                .map(|m| if m == "lines" { "code-lines" } else { m }.to_string());
        }
        v.keys = self
            .keys
            .map(|shape| eess_kernel::violation::written_keys(shape, &v));
        v
    }

    /// A finding about the rule itself (`kind: "configuration"`, which no filter hides), not about
    /// a subject in a file: the rule named `name`, about `element`, with the keys of eess-ts's
    /// object for it ([`crate::shapes`]).
    pub(crate) fn about_rule(
        rule: &Rule,
        name: String,
        element: String,
        message: String,
        suggestion: String,
        keys: &'static [&'static str],
    ) -> Finding {
        Finding {
            rule: name,
            rule_id: rule.id.clone(),
            severity: "error",
            element,
            file: String::new(),
            line: 0,
            kind: "configuration",
            message,
            because: None,
            suggestion: Some(suggestion),
            docs: None,
            code_frame: None,
            measured: None,
            related_files: None,
            identity: None,
            framed: false,
            keys: Some(keys),
        }
    }
}

/// The keys of eess-ts's object for a finding of `cond` ([`crate::shapes`]); `None`:
/// `createViolation`'s (a class's or a member's finding, a metric, a host's own object).
fn shape_of(cond: &Cond, head: &str) -> Option<&'static [&'static str]> {
    use crate::shapes::{IDENTITY_AFTER_MESSAGE, IDENTITY_FIRST, SUBJECT};
    match cond {
        Cond::NotImportFrom { .. }
        | Cond::OnlyImportFrom { .. }
        | Cond::BeImported
        | Cond::OnlyBeImportedVia { .. }
        | Cond::NoUnusedExports
        | Cond::Call(..) => Some(SUBJECT),
        Cond::DependOn { .. } => Some(IDENTITY_FIRST),
        Cond::NotContain { .. } => Some(IDENTITY_AFTER_MESSAGE),
        Cond::Fn(cond) => crate::fn_eval::shape_of(cond),
        Cond::Rest(rest) => rest.shape(head),
        _ => None,
    }
}

pub(crate) fn quoted(globs: &[String]) -> String {
    globs
        .iter()
        .map(|g| format!("\"{g}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A condition as the rule's sentence words it.
fn describe_cond(step: &Value, cond: &Cond) -> String {
    match cond {
        Cond::NotImportFrom { globs, .. } => format!("not import from {}", quoted(globs)),
        Cond::OnlyImportFrom { globs, .. } => format!("only import from {}", quoted(globs)),
        Cond::DependOn { globs, .. } if globs.len() == 1 => format!("depend on {}", quoted(globs)),
        Cond::DependOn { globs, .. } => format!("depend on at least one of {}", quoted(globs)),
        Cond::OnlyBeImportedVia { globs, .. } => format!("only be imported via {}", quoted(globs)),
        Cond::BeImported => "be imported by at least one other module".to_string(),
        Cond::NoUnusedExports => "have no unused exports".to_string(),
        Cond::FamilyReExports { description, .. } => description.clone(),
        Cond::MaxMethods(n) => format!("have no more than {n} methods"),
        Cond::MaxClassLines(n) => format!("have no more than {n} code lines"),
        Cond::MaxMethodLines(n) => format!("have no method longer than {n} code lines"),
        Cond::PublicMethodsDocumented => "have JSDoc on all public methods".to_string(),
        Cond::Fn(cond) => crate::fn_eval::describe_cond(cond),
        Cond::Call(_, words) => words.clone(),
        Cond::Node(node) => node.describe(),
        Cond::NoPublicFields => "have no public mutable fields".to_string(),
        Cond::NoMagicNumbers(_) => "have no magic numbers in member code".to_string(),
        Cond::MaxParameters(n) => format!("have no method with more than {n} parameters"),
        Cond::MaxComplexity(n) => format!("have no method with cyclomatic complexity > {n}"),
        Cond::NotExist => "not exist".to_string(),
        Cond::NotContain { description, .. } => format!("not contain {description}"),
        Cond::Host { description, .. } => description.clone(),
        Cond::Rest(rest) => rest.describe(),
        Cond::SilentCatch => {
            let _ = step;
            "not have silent catch blocks (catch must reference the error)".to_string()
        }
    }
}

pub struct PathGlob {
    /// The names of a path the glob reads, and its negation over them (finding 6138).
    pub(crate) path: eess_kernel::path_universe::PathGlob,
    /// What is wrong with the glob's text, where something is: a `./` segment, or no anchor.
    pub(crate) fault: Option<&'static str>,
}

/// A glob this reader cannot compile declines the rule, naming the glob. `pathGlobMatcher`'s
/// `picomatch(glob)`: a leading `!` negates it (finding 5655), over every name of the path it
/// reads (finding 6138). Asked of a file's path; one asked of a folder is [`folder_glob`]'s.
pub(crate) fn path_glob(text: &str) -> Result<PathGlob, String> {
    let path = eess_kernel::path_universe::PathGlob::file(text)?;
    Ok(PathGlob {
        path,
        fault: text_fault(text),
    })
}

/// [`path_glob`] of a glob asked of a folder: `resideInFolder`'s (eess bug 1126).
pub(crate) fn folder_glob(text: &str) -> Result<PathGlob, String> {
    let path = eess_kernel::path_universe::PathGlob::folder(text)?;
    Ok(PathGlob {
        path,
        fault: text_fault(text),
    })
}

/// What is wrong with a glob's text ([`PathGlob::fault`]).
fn text_fault(text: &str) -> Option<&'static str> {
    let relative_segment = text.starts_with("./")
        || text.starts_with("../")
        || text.contains("/./")
        || text.contains("/../");
    let globstar_led = text.starts_with("**/");
    let anchored = globstar_led || text.starts_with('/');
    let project_relative = !relative_segment && !anchored && !text.starts_with("*/");
    let dot = text.starts_with("./") || text.contains("/./");
    if dot {
        Some("dot-segment")
    } else if !project_relative && !anchored {
        Some("unanchored")
    } else {
        None
    }
}

pub(crate) enum Pred {
    Rest(crate::eval_rest::RestPred),
    /// A predicate over a function, judged only by `functions()` rules.
    Fn(crate::fn_eval::FnPred),
    /// A predicate about a call itself, which no file alone decides.
    Call(crate::calls::CallPred),
    InFolder(PathGlob),
    InFile(PathGlob),
    /// `resolvers(p, glob)`: the glob read against the path relative to the tsconfig's folder.
    Discovered(Glob),
    Imports {
        written: Vec<String>,
        globs: Vec<Target>,
        ignore_type: bool,
        negate: bool,
    },
    Not(Box<Pred>),
    Or(Vec<Pred>),
    And(Vec<Pred>),
    /// `satisfy(definePredicate(…))` over `functions()`: the host's `test`, called back with views
    /// of the candidates (decision record 4340, [`crate::host_view`]).
    Host(HostPred),
}

/// A predicate the host answers: what it said, set before the rule is judged ([`set_tested`]), one
/// asking at a time ([`Asking`]); unanswered it holds for every function, which only the judgement
/// that names the candidates ever sees.
pub(crate) struct HostPred {
    pub(crate) id: u64,
    /// Its `description`, by which a query it would decide unanswered declines (finding 5851).
    description: String,
    /// Its first asking, and through it each after (finding 5913).
    asked: Asking,
    /// Whether it stands under an odd number of `not(…)`: an undecided subject is kept by the
    /// selection whichever way the predicate would go, so the refusal sees every subject the
    /// selection could admit ([`mark_negated`], [`refused_undecided`]).
    negated: bool,
    /// Whether it has `undecided` (the plan's `undecided`: the host says it is truthy), which
    /// makes a selection, `and()` and `or()` holding it three-valued, and `not()` of it ask it
    /// (`partition`, `kleene`; finding 5712).
    has_undecided: bool,
    /// How the context that reads it asks the host ([`mark_reading`], finding 5713): two-valued,
    /// as `membership` judges it, or as `not()`'s input.
    pub(crate) read: Read,
    /// Whether the `membership` that reads it is `all` (a selection, `and()`), where a value that
    /// spreads into no cause admits, or `any` (`or()`), where it does not.
    pub(crate) all: bool,
    /// The selection's door refused nothing although a subject was undecided (the first cause
    /// `undefined`, which `refuseUndecided` reads as none; finding 5711): the subject is left out,
    /// as `partition` leaves it out, whichever way a `not(…)` above would turn it.
    dropped: std::sync::atomic::AtomicBool,
}

/// One asking of a predicate written by hand: what the host answered of the subjects it was asked
/// of. The reading that asks it ends at a subject outside TypeScript's program that reaches it and
/// may throw at a read after it (finding 5900, `judge::host_order`): eess-ts reads past that
/// subject only where it does not throw, which turns on the answer, so the asking is of the
/// subjects up to it ([`Asking::cut`]), and a subject after it that reaches the predicate is asked
/// in the next asking ([`Asking::then`], finding 5913).
#[derive(Default)]
pub(crate) struct Asking {
    kept: std::sync::OnceLock<crate::host_view::Kept>,
    /// The subjects its `undecided` gave causes for (ADR-021), by file and key: answered with
    /// `kept`, empty when it declares no `undecided`.
    undecided: std::sync::OnceLock<crate::host_view::Causes>,
    /// The subject (its file and key) the reading ended at: asked of the subjects up to it only.
    pub(crate) cut: std::sync::OnceLock<(String, (u32, u32))>,
    /// The asking of the subjects after [`Asking::cut`].
    pub(crate) then: std::sync::OnceLock<Box<Asking>>,
}

impl Asking {
    /// Whether the host answered it.
    pub(crate) fn answered(&self) -> bool {
        self.kept.get().is_some()
    }
    /// The asking after it, where one was made.
    pub(crate) fn next(&self) -> Option<&Asking> {
        self.then.get().map(|next| &**next)
    }
    /// Whether the reading ended at the subject `key` of the file `path` in it.
    pub(crate) fn cut_at(&self, path: &str, key: Option<(u32, u32)>) -> bool {
        self.cut
            .get()
            .is_some_and(|(p, k)| p == path && Some(*k) == key)
    }
}

/// How the context that reads a hand-written predicate asks the host for its answer (`"read"`,
/// findings 5712, 5713).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    /// Not marked by a context that reads it: the host is not asked, the rule declines
    /// (`host_view::tested`, finding 5738).
    Unsaid,
    /// `test()`'s truthiness: a two-valued selection's `every`, `and()`'s and `or()`'s without an
    /// input that has `undecided`.
    Two,
    /// `membership`'s `judge` and its spread of a value that is not a boolean.
    Three,
    /// `not()`'s input: its causes where it has `undecided`, else `test()`'s truthiness.
    Not,
}

impl Read {
    /// The host's name for it.
    pub(crate) fn asked(self) -> &'static str {
        match self {
            Read::Unsaid => "unsaid",
            Read::Two => "two",
            Read::Three => "three",
            Read::Not => "not",
        }
    }
}

impl HostPred {
    /// Whether it holds for the subject `key` of the file `path`: every subject until answered; an
    /// undecided one so that the selection keeps it.
    fn holds(&self, path: &str, key: (u32, u32)) -> bool {
        if self.waits() {
            return true;
        }
        if self.kept(path, key) {
            return true;
        }
        // Left out once the door refused nothing: a `not(…)` above turns a `true` here out.
        let dropped = self.dropped.load(std::sync::atomic::Ordering::Relaxed);
        self.negated == dropped && self.causes(path, key).is_some()
    }
    /// Its askings, in order.
    fn askings(&self) -> impl Iterator<Item = &Asking> {
        std::iter::successors(Some(&self.asked), |asking| asking.next())
    }
    /// Its last asking.
    fn last(&self) -> &Asking {
        let mut last = &self.asked;
        while let Some(next) = last.next() {
            last = next;
        }
        last
    }
    /// Its first asking ([`Asking`]).
    pub(crate) fn first(&self) -> &Asking {
        &self.asked
    }
    /// Whether an asking of it waits for the host's answer.
    pub(crate) fn waits(&self) -> bool {
        !self.last().answered()
    }
    /// Whether a cut asking of it may be asked again: its last ended at a subject.
    pub(crate) fn cut(&self) -> bool {
        self.last().cut.get().is_some()
    }
    /// The asking the host is asked next: the one that waits, or the one after the last cut.
    pub(crate) fn again(&self) -> &Asking {
        let last = self.last();
        if last.answered() {
            last.then.get_or_init(Box::default)
        } else {
            last
        }
    }
    /// Whether the host kept the subject `key` of the file `path`, in any asking.
    pub(crate) fn kept(&self, path: &str, key: (u32, u32)) -> bool {
        self.askings().any(|asking| {
            asking
                .kept
                .get()
                .and_then(|kept| kept.get(path))
                .is_some_and(|keys| keys.contains(&key))
        })
    }
    /// Answered without being asked: no subject reaches it in eess-ts's order, so eess-ts calls it
    /// of none, and it holds for none (finding 4431, `judge::host_order`).
    fn answered_with_nothing(&self) {
        let last = self.last();
        let _ = last.kept.set(crate::host_view::Kept::new());
        let _ = last.undecided.set(crate::host_view::Causes::new());
    }
    /// How a query that turns on it unanswered names it (finding 5851).
    fn named(&self) -> String {
        format!(
            "predicate `{}`, written by hand, which the host has not answered",
            self.description
        )
    }
    /// The causes its `undecided` gave for the subject, if any.
    fn causes(
        &self,
        path: &str,
        key: (u32, u32),
    ) -> Option<&Vec<eess_kernel::undecided::Undecided>> {
        self.askings()
            .find_map(|asking| asking.undecided.get()?.get(path)?.get(&key))
    }
}

/// Whether a predicate has `undecided` as eess-ts's combinators read it: a hand-written one's as
/// the host says, `not()`'s, `and()`'s and `or()`'s where an input has (finding 5712).
fn can_be_undecided(pred: &Pred) -> bool {
    match pred {
        Pred::Host(host) => host.has_undecided,
        Pred::Not(inner) => can_be_undecided(inner),
        Pred::Or(list) | Pred::And(list) => list.iter().any(can_be_undecided),
        _ => false,
    }
}

/// Sets [`HostPred::read`] and [`HostPred::all`] for each predicate written by hand, by the
/// context that reads it (findings 5712, 5713): the list `preds` read as a `membership` that is
/// `all` (a selection, `and()`) or `any` (`or()`), three-valued where one of them has `undecided`.
fn mark_reading(preds: &mut [Pred], all: bool) {
    let read = if preds.iter().any(can_be_undecided) {
        Read::Three
    } else {
        Read::Two
    };
    for pred in preds {
        mark_read(pred, read, all);
    }
}

fn mark_read(pred: &mut Pred, read: Read, all: bool) {
    match pred {
        Pred::Host(host) => {
            host.read = read;
            host.all = all;
        }
        Pred::Not(inner) => mark_read(inner, Read::Not, true),
        Pred::And(list) => mark_reading(list, true),
        Pred::Or(list) => mark_reading(list, false),
        _ => {}
    }
}

/// Sets [`HostPred::negated`] for each predicate written by hand, by the `not(…)` above it.
fn mark_negated(pred: &mut Pred, negated: bool) {
    match pred {
        Pred::Host(host) => host.negated = negated,
        Pred::Not(inner) => mark_negated(inner, !negated),
        Pred::Or(list) | Pred::And(list) => list.iter_mut().for_each(|p| mark_negated(p, negated)),
        _ => {}
    }
}

pub(crate) enum Body {
    Call(&'static str),
    Read(&'static str),
    TypeAssertion,
    NonNull,
    New(String),
    /// `new Function(...)` and `Function(...)`: every `new` first, then every call.
    FunctionConstructor,
    /// A matcher by its index, and what kind of node its matches are.
    Matcher(usize, crate::match_identity::NodeKind),
}

enum Cond {
    /// `reExportsWhatBodyUsesWithAllowlist()` of the eess repository's `scripts/lib/family-re-exports.mjs`,
    /// stood in for: known by the sha256 of that module's text, with the sets it reads from
    /// `kernel-surface.mjs` read as data.
    FamilyReExports {
        description: String,
        skipped: HashSet<String>,
        allowed_for_ts: HashSet<String>,
    },
    NotImportFrom {
        globs: Vec<String>,
        matchers: Vec<Target>,
        ignore_type: bool,
    },
    OnlyImportFrom {
        globs: Vec<String>,
        matchers: Vec<Target>,
        ignore_type: bool,
    },
    DependOn {
        globs: Vec<String>,
        matchers: Vec<Target>,
        ignore_type: bool,
    },
    OnlyBeImportedVia {
        globs: Vec<String>,
        matchers: Vec<PathGlob>,
    },
    BeImported,
    NoUnusedExports,
    MaxMethods(u32),
    MaxClassLines(u32),
    MaxMethodLines(u32),
    PublicMethodsDocumented,
    NoPublicFields,
    NoMagicNumbers(Vec<f64>),
    MaxParameters(u32),
    MaxComplexity(u32),
    NotExist,
    NotContain {
        body: Body,
        description: String,
    },
    SilentCatch,
    /// `satisfy(defineCondition(…))`: a condition the host evaluates, called back with views of the
    /// elements the engine selected (decision record 4340, [`crate::host_view`]).
    Host {
        id: u64,
        description: String,
    },
    Rest(crate::eval_rest::RestCond),
    /// A condition over functions.
    Fn(crate::fn_eval::FnCond),
    /// A condition of `calls()`, with the words the rule's sentence gives it.
    Call(crate::calls::CallCond, String),
    /// One of eess-ts's structural conditions handed to a `calls()` or a `jsxElements()` rule,
    /// which the host marks `structural`: stock throws judging it over a call or a JSX element
    /// (finding 5605; a `functions()` rule's is [`crate::fn_eval::FnCond::Node`]).
    Node(crate::fn_eval::NodeCond),
}

pub struct Rule {
    pub id: String,
    /// The id that `.rule({ id })` gives it. A host asks by a name of its own, which is `id` then.
    named: Option<String>,
    /// What the rule judges: `modules`, `classes` or `functions`.
    pub(crate) head: String,
    /// A rule over slices or a tsconfig: judged whole, not subject by subject.
    pub(crate) whole: Option<crate::eval_rest::Whole>,
    /// Whether the rule names a glob anywhere: a rule that does is told apart when nothing loads.
    pub(crate) globbed: bool,
    /// `.expectNonEmpty()`: read, and it changes nothing while the rule has subjects.
    pub(crate) expect_non_empty: bool,
    /// `.expectEmpty()` was declared (read for `calls()` rules only; elsewhere the rule is declined).
    pub(crate) expect_empty: bool,
    /// `functions(p, options)`: whether class members and object-literal functions are collected.
    fn_options: (bool, bool),
    /// `identifiedByArg(index)`: the argument a call's findings name it by.
    identify: Option<usize>,
    /// The globs the selector declares, predicate by predicate.
    trees: Vec<crate::vacuity::Tree>,
    /// The rule file it was written in, as the report names it.
    pub rule_file: String,
    project_key: String,
    pub(crate) preds: Vec<Pred>,
    conds: Vec<Cond>,
    /// `.excluding()`, each argument with what it says of itself in `silent()`.
    exclusions: Vec<(Exclusion, Silence)>,
    /// `.expectAllExcluded()`: the exclusions may suppress every finding (eess bug 0233).
    expect_all_excluded: bool,
    /// `.expectMissing()`: what the rule names and says is not there (plan 1248).
    pub(crate) missing: Vec<eess_kernel::missing::Missing>,
    /// `.asSeverity(level)`
    pub(crate) severity: Option<Severity>,
    pub(crate) sentence: String,
    pub(crate) because: Option<String>,
    pub(crate) suggestion: Option<String>,
    pub(crate) docs: Option<String>,
    /// `rule({ imperative })`: the rule as an instruction, in its author's words.
    pub(crate) imperative: Option<String>,
    /// How the rule's author would declare it empty (`rule({ declarationSpelling })`, which a preset sets); `.expectEmpty()` when unset.
    pub(crate) declaration: Option<String>,
    /// The chain reached `.should()`: which of the two things an assertion-less rule is told.
    pub(crate) reached_should: bool,
    /// `asSeverity('warn', { accepted })`: the subjects that stay warnings; every other finding is an error.
    pub(crate) accepted: Option<Vec<String>>,
    /// The predicates written after `.should()`, in the rule's words: they filter, and the rule is told so.
    pub(crate) misplaced: Vec<String>,
    /// `within(calls(p)…).functions()`: the predicates that select the calls whose callbacks are judged.
    pub(crate) within: Option<Vec<Pred>>,
    /// `crossProject(p)…`: the two sides and what is asked of them.
    pub(crate) cross: Option<crate::cross_project::Cross>,
    /// `smells.inconsistentSiblings(p)…`.
    pub(crate) siblings: Option<crate::smells::Siblings>,
    /// `smells.duplicateBodies(p)…`.
    pub(crate) duplicates: Option<crate::smells::Duplicates>,
    /// The predicates and the conditions, each in the rule's words, in the order written (what
    /// eess-ts's `describeRule()` joins): set for a rule read subject by subject, empty otherwise.
    pub(crate) words: (Vec<String>, Vec<String>),
    /// `condition.evaluate(elements)`: judged on exactly these subjects, with no gate about the
    /// selection (see [`crate::elements_only`]).
    pub(crate) only: Option<crate::elements_only::Only>,
    /// `schemaFromSDL(…)…` or `resolvers(p, glob)…` (see [`crate::graphql`]).
    pub(crate) graphql: Option<crate::graphql::Family>,
    /// Each `expression()` matcher the rule holds, in the plan's order: eess-ts warns once per
    /// matcher, on its first match attempt (`helpers/matchers.ts`, `warned`).
    pub(crate) broad: Vec<Broad>,
    /// What the host answered for each of the rule's hand-written conditions, by its marker
    /// ([`crate::host_view::answer`]): set before the rule is judged for its receipt.
    pub(crate) hosted: std::sync::OnceLock<HashMap<String, Vec<Violation>>>,
    /// Whether a host's TypeScript checker answers this rule's type reads (decision 4344).
    pub(crate) checker: bool,
    /// What the host's checker answered for `noAnyProperties()`: by file and class number, each
    /// of `getProperties()`'s `getType().getText()`, for the classes whose declared properties do
    /// not tell ([`property_reads`]).
    pub(crate) property_types: std::sync::OnceLock<HashMap<(String, usize), Vec<String>>>,
    /// Judged for a query (`subjects()`, `select()`, `examinedUnits()`), which eess-ts reads off
    /// `filterElements()`: the rule run's gates about its globs are not run, so its reads are asked
    /// as the query asks them ([`for_query`], finding 5852).
    pub(crate) queried: bool,
}

/// An `expression()` matcher: the warning it writes, and whether it has.
pub(crate) struct Broad {
    warning: String,
    warned: std::sync::atomic::AtomicBool,
}

/// `[eess] expression(…) is a broad matcher. …`, as eess-ts writes it for `expression(text)` and
/// `expression(regex)`; `None` for an argument of neither form.
pub(crate) fn broad_warning(step: &Value) -> Option<String> {
    let shown = match args(step).first()? {
        Value::String(text) => format!("'{text}'"),
        regex => {
            let source = regex.get("regex")?.as_str()?;
            let flags = regex
                .get("flags")
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!("/{source}/{flags}")
        }
    };
    Some(format!(
        "[eess] expression({shown}) is a broad matcher. Prefer call(), access(), or newExpr() for precise matching."
    ))
}

/// The `expression()` matchers a plan makes, depth first in the order written.
fn broad_matchers(value: &Value, out: &mut Vec<Broad>) {
    match value {
        Value::Array(list) => list.iter().for_each(|v| broad_matchers(v, out)),
        Value::Object(map) => {
            if map.get("name").and_then(Value::as_str) == Some("expression")
                && map.get("from").is_some()
                && let Some(warning) = broad_warning(value)
            {
                out.push(Broad {
                    warning,
                    warned: std::sync::atomic::AtomicBool::new(false),
                });
            }
            map.values().for_each(|v| broad_matchers(v, out));
        }
        _ => {}
    }
}

/// Which of the rule's `expression()` matchers have written their warning.
pub fn broad_warned(rule: &Rule) -> Vec<bool> {
    use std::sync::atomic::Ordering::Relaxed;
    rule.broad.iter().map(|b| b.warned.load(Relaxed)).collect()
}

/// Set which of the rule's `expression()` matchers have written their warning: after a run whose
/// writes were thrown away, as they were before it.
pub fn set_broad_warned(rule: &Rule, warned: &[bool]) {
    use std::sync::atomic::Ordering::Relaxed;
    for (broad, was) in rule.broad.iter().zip(warned) {
        broad.warned.store(*was, Relaxed);
    }
}

/// How many `expression()` matchers the rule holds.
pub fn broad_count(rule: &Rule) -> usize {
    rule.broad.len()
}

/// Mark which of the rule's `expression()` matchers were asked before this rule ran (as one
/// instance used by an earlier rule of the process was): those write no warning. `asked` is in
/// the plan's order; `Err` when it does not name each matcher.
pub fn broad_asked_before(rule: &Rule, asked: &[bool]) -> Result<(), String> {
    if asked.len() != rule.broad.len() {
        return Err(format!(
            "{} expression() matcher(s) in the plan, {} said asked or not",
            rule.broad.len(),
            asked.len()
        ));
    }
    for (broad, before) in rule.broad.iter().zip(asked) {
        broad
            .warned
            .store(*before, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

/// Every condition of the rule is one whose green state IS zero subjects (`notExist()`, which
/// eess-ts marks with `marksAssertsCardinality`, and so freezes).
pub(crate) fn asserts_absence(rule: &Rule) -> bool {
    let absence = |c: &Cond| {
        matches!(
            c,
            Cond::NotExist
                | Cond::Fn(
                    crate::fn_eval::FnCond::NotExist
                        | crate::fn_eval::FnCond::Node(crate::fn_eval::NodeCond::NotExist)
                )
                | Cond::Call(crate::calls::CallCond::NotExist, _)
                | Cond::Node(crate::fn_eval::NodeCond::NotExist)
        ) || matches!(c, Cond::Rest(r) if r.asserts_cardinality())
    };
    !rule.conds.is_empty() && rule.conds.iter().all(absence)
}

impl Rule {
    /// The predicates' and the conditions' words, in the order written.
    pub fn words(&self) -> (&[String], &[String]) {
        (&self.words.0, &self.words.1)
    }
    /// Takes in what one `.expectMissing()` declares.
    pub(crate) fn declares_missing(&mut self, step: &Value) -> Result<(), String> {
        let read = eess_kernel::missing::Missing::read(args(step), &TYPESCRIPT)?;
        self.missing.extend(read);
        Ok(())
    }
    /// Whether the rule declares missing what it names `text`.
    pub(crate) fn says_missing(&self, text: &str) -> bool {
        self.missing.iter().any(|missing| missing.text == text)
    }
}

pub(crate) fn steps(value: &Value) -> Option<&Vec<Value>> {
    value.get("chain")?.as_array()
}
pub(crate) fn name(step: &Value) -> &str {
    step.get("name").and_then(Value::as_str).unwrap_or_default()
}
pub(crate) fn args(step: &Value) -> &[Value] {
    step.get("args")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// A count a rule wrote (a threshold, a limit), `missing` where it wrote none. This engine counts
/// to 4,294,967,295: a larger count is refused by name, never cut short (finding 5024).
pub(crate) fn count_arg(value: Option<&Value>, missing: &str) -> Result<u32, String> {
    let count = value
        .and_then(Value::as_u64)
        .ok_or_else(|| missing.to_string())?;
    u32::try_from(count).map_err(|_| {
        format!(
            "a count of {count}, more than this engine counts to ({})",
            u32::MAX
        )
    })
}

/// `(...globs)` or `([globs], { ignoreTypeImports })`.
pub(crate) fn glob_args(args: &[Value]) -> (Vec<String>, bool) {
    if let Some(list) = args.first().and_then(Value::as_array) {
        let ignore = args
            .get(1)
            .and_then(|o| o.get("ignoreTypeImports"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        return (
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect(),
            ignore,
        );
    }
    (
        args.iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        false,
    )
}
/// `importTargetMatcher`'s `picomatch(glob, { dot: true })`: a leading `!` negates a glob
/// (finding 5655).
pub(crate) fn targets(globs: &[String]) -> Result<Vec<Target>, String> {
    globs.iter().map(|g| Target::import(g)).collect()
}

/// An import target's glob (finding 6139), and what of it names a module (bug 1279) or the folder of a package (bug 1281).
pub struct Target {
    glob: eess_kernel::path_universe::PathGlob,
    modules: crate::node_names::Modules,
    folders: crate::package_names::Folders,
}

impl Target {
    /// A glob as written, `!`s included; an error names a glob the reader cannot compile.
    pub(crate) fn import(glob: &str) -> Result<Target, String> {
        Ok(Target {
            glob: eess_kernel::path_universe::PathGlob::import(glob)?,
            modules: crate::node_names::Modules::of(eess_kernel::glob::negation(glob).0)?,
            folders: crate::package_names::Folders::of(eess_kernel::glob::negation(glob).0)?,
        })
    }
    /// Whether it holds for an import that is written `text` and leads to no file.
    pub(crate) fn finds(&self, text: &str) -> bool {
        self.glob.target(None, [text]).is_some()
    }
    /// Whether it holds for an import of the installed `package` by the package's folder (bug 1281).
    pub(crate) fn finds_in_modules(&self, package: &str) -> bool {
        let file = format!("{}/{package}/index.d.ts", crate::package_names::MODULES);
        self.folders.hold(&file)
    }
}

fn pred_of(head: &str, step: &Value) -> Result<(Pred, String), String> {
    let a = args(step);
    let text = |i: usize| {
        a.get(i)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or("a glob was expected")
    };
    let many = |word: &str| -> Result<(Vec<Pred>, String), String> {
        let parts: Vec<(Pred, String)> = a
            .iter()
            .map(|v| pred_value(head, v))
            .collect::<Result<_, _>>()?;
        let wording = parts
            .iter()
            .map(|(_, d)| d.as_str())
            .collect::<Vec<_>>()
            .join(word);
        Ok((parts.into_iter().map(|(p, _)| p).collect(), wording))
    };
    match name(step) {
        "resideInFolder" => Ok((
            Pred::InFolder(folder_glob(&text(0)?)?),
            format!("reside in folder matching \"{}\"", text(0)?),
        )),
        "resideInFile" => Ok((
            Pred::InFile(path_glob(&text(0)?)?),
            format!("reside in file matching \"{}\"", text(0)?),
        )),
        "importFrom" | "importFromWithOptions" => {
            let (globs, ignore_type) = glob_args(a);
            Ok((
                Pred::Imports {
                    globs: targets(&globs)?,
                    written: globs.clone(),
                    ignore_type,
                    negate: false,
                },
                format!("import from {}", quoted(&globs)),
            ))
        }
        "notImportFrom" | "notImportFromWithOptions" | "predicateNotImportFrom" => {
            let (globs, ignore_type) = glob_args(a);
            Ok((
                Pred::Imports {
                    globs: targets(&globs)?,
                    written: globs.clone(),
                    ignore_type,
                    negate: true,
                },
                format!("not import from {}", quoted(&globs)),
            ))
        }
        "not" => {
            let (inner, wording) = pred_value(head, a.first().ok_or("not() takes a predicate")?)?;
            Ok((Pred::Not(Box::new(inner)), format!("not ({wording})")))
        }
        // `atPath(glob, option)` of the presets: `or(resideInFile(glob), resideInFolder(glob))`.
        "atPath" => {
            let glob = text(0)?;
            Ok((
                Pred::Or(vec![
                    Pred::InFile(path_glob(&glob)?),
                    Pred::InFolder(folder_glob(&glob)?),
                ]),
                format!(
                    "reside in file matching \"{glob}\" or reside in folder matching \"{glob}\""
                ),
            ))
        }
        "or" => many(" or ").map(|(list, wording)| (Pred::Or(list), wording)),
        "and" => many(" and ").map(|(list, wording)| (Pred::And(list), wording)),
        "satisfy" => pred_value(head, a.first().ok_or("satisfy() takes a predicate")?),
        other if head == "functions" => match crate::fn_eval::pred_of(step) {
            Some(pred) => pred.map(|pred| {
                (
                    Pred::Fn(pred),
                    crate::fn_eval::describe_pred(step).unwrap_or_else(|| other.to_string()),
                )
            }),
            None => Err(format!("predicate `{other}` is not ported")),
        },
        other if head == "calls" => match crate::calls::pred_of(step) {
            Some(result) => result.map(|(pred, wording)| (Pred::Call(pred), wording)),
            None => Err(format!("predicate `{other}` is not ported")),
        },
        _ => {
            crate::eval_rest::pred_of(head, step).map(|(pred, wording)| (Pred::Rest(pred), wording))
        }
    }
}
fn pred_value(head: &str, value: &Value) -> Result<(Pred, String), String> {
    if let Some(id) = value.get("host").and_then(Value::as_u64) {
        if !matches!(
            head,
            "functions" | "jsxElements" | "modules" | "classes" | "types" | "calls"
        ) {
            return Err(format!(
                "a predicate written as a function, over {head}(): the native view answers one over functions(), jsxElements(), modules(), classes(), types() and calls() only"
            ));
        }
        let description = value["description"].as_str().unwrap_or("").to_string();
        return Ok((
            Pred::Host(HostPred {
                id,
                description: description.clone(),
                asked: Asking::default(),
                negated: false,
                has_undecided: value["undecided"] == Value::Bool(true),
                read: Read::Unsaid,
                all: true,
                dropped: std::sync::atomic::AtomicBool::new(false),
            }),
            description,
        ));
    }
    if value.get("opaque").is_some() {
        return Err("a predicate written as a function".to_string());
    }
    let chain = steps(value).ok_or("a predicate was expected")?;
    if chain.len() != 1 {
        return Err("a predicate built by a chain is not ported".to_string());
    }
    pred_of(head, &chain[0])
}

/// The matchers the rules ask for, numbered after the ones supplied as data.
pub struct Registry {
    pub base: usize,
    pub builtins: Vec<crate::rest::Builtin>,
    /// The body matchers of `functions()` rules, numbered on their own.
    pub functions: crate::fn_eval::Registry,
}

impl Registry {
    pub fn new(base: usize) -> Registry {
        Registry {
            base,
            builtins: Vec::new(),
            functions: crate::fn_eval::Registry::default(),
        }
    }
}

pub(crate) fn matcher_of(
    value: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<(Body, String), String> {
    if value.get("opaque").is_some() {
        let description = value
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default();
        return match sidecar.get(description) {
            Some(index) => Ok((
                Body::Matcher(*index, crate::match_identity::NodeKind::Unknown),
                description.to_string(),
            )),
            None => Err("a matcher written as a function, with no data form supplied".to_string()),
        };
    }
    let chain = steps(value).ok_or("a matcher was expected")?;
    // An empty chain is refused by name, never indexed (finding 4151).
    let step = chain.first().ok_or("a matcher with no calls")?;
    let text = "";
    let _ = text;
    let (builtin, description) = crate::eval_rest::builtin_of(step)?;
    let kind = crate::match_identity::NodeKind::of_builtin(&builtin);
    registry.builtins.push(builtin);
    Ok((
        Body::Matcher(registry.base + registry.builtins.len() - 1, kind),
        description,
    ))
}

fn cond_of(
    head: &str,
    step: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Cond, String> {
    // A hand-written condition is called back over modules(), classes(), types() (finding 5611)
    // and functions() (decision record 4340): anywhere else it is declined by that.
    if name(step) == "satisfy"
        && let Some(value) = args(step).first().filter(|v| v.get("host").is_some())
    {
        let id = value["host"]
            .as_u64()
            .ok_or("a host condition without its number")?;
        // The stand-in a selection is judged with for its predicates alone is never called back.
        if !matches!(head, "modules" | "classes" | "types" | "functions")
            && id != crate::host_view::SUBJECTS
        {
            return Err(format!(
                "a condition written as a function, over {head}(): the native view is built for modules(), classes(), types() and functions() only"
            ));
        }
        let description = value["description"].as_str().unwrap_or("").to_string();
        return Ok(Cond::Host { id, description });
    }
    // A `functions()` rule takes only the function builder's conditions.
    if head == "functions" {
        return match crate::fn_eval::cond_of(step, &mut registry.functions) {
            Some(cond) => cond.map(Cond::Fn),
            None => Err(format!(
                "condition `{}` is not ported for functions()",
                name(step)
            )),
        };
    }
    let a = args(step);
    let body = |body: Body, description: &str| {
        Ok(Cond::NotContain {
            body,
            description: description.to_string(),
        })
    };
    match name(step) {
        "notImportFrom" | "notImportFromWithOptions" | "conditionNotImportFrom" => {
            let (globs, ignore_type) = glob_args(a);
            Ok(Cond::NotImportFrom {
                matchers: targets(&globs)?,
                globs,
                ignore_type,
            })
        }
        "onlyImportFrom" | "onlyImportFromWithOptions" => {
            let (globs, ignore_type) = glob_args(a);
            Ok(Cond::OnlyImportFrom {
                matchers: targets(&globs)?,
                globs,
                ignore_type,
            })
        }
        "dependOn" => {
            let (globs, ignore_type) = glob_args(a);
            Ok(Cond::DependOn {
                matchers: targets(&globs)?,
                globs,
                ignore_type,
            })
        }
        "onlyBeImportedVia" => {
            let (globs, _) = glob_args(a);
            Ok(Cond::OnlyBeImportedVia {
                matchers: globs
                    .iter()
                    .map(|g| path_glob(g))
                    .collect::<Result<_, _>>()?,
                globs,
            })
        }
        "beImported" | "noDeadModules" => Ok(Cond::BeImported),
        "noUnusedExports" | "haveNoUnusedExports" => Ok(Cond::NoUnusedExports),
        "maxMethods"
        | "maxParameters"
        | "maxCyclomaticComplexity"
        | "maxClassLines"
        | "maxMethodLines" => {
            let limit = count_arg(a.first(), "a threshold was expected")?;
            Ok(match name(step) {
                "maxMethods" => Cond::MaxMethods(limit),
                "maxParameters" => Cond::MaxParameters(limit),
                "maxClassLines" => Cond::MaxClassLines(limit),
                "maxMethodLines" => Cond::MaxMethodLines(limit),
                _ => Cond::MaxComplexity(limit),
            })
        }
        "requireJsDocOnPublicMethods" => Ok(Cond::PublicMethodsDocumented),
        "noPublicFields" => Ok(Cond::NoPublicFields),
        "noMagicNumbers" => {
            let allowed = a
                .first()
                .and_then(|o| o.get("allowed"))
                .and_then(Value::as_array)
                .map(|list| list.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_else(|| vec![0.0, 1.0, -1.0, 2.0, 10.0, 100.0]);
            Ok(Cond::NoMagicNumbers(allowed))
        }
        "notExist" if head == "modules" || head == "functions" => Ok(Cond::NotExist),
        // A matcher written by hand is searched for with the host (`RestCond::HostContain`).
        "notContain" | "moduleNotContain"
            if head == "modules"
                && a.get(1).is_none_or(Value::is_null)
                && a.first().is_none_or(|m| m.get("host").is_none()) =>
        {
            let (body, description) = matcher_of(
                a.first().ok_or("notContain() takes a matcher")?,
                sidecar,
                registry,
            )?;
            Ok(Cond::NotContain { body, description })
        }
        "moduleNoConsoleLog" => body(Body::Call("console.log"), "call to 'console.log'"),
        "moduleNoEval" => body(Body::Call("eval"), "call to 'eval'"),
        "moduleNoProcessEnv" => body(Body::Read("process.env"), "access to 'process.env'"),
        "moduleNoTypeAssertions" => body(Body::TypeAssertion, "type assertion"),
        "moduleNoNonNullAssertions" => body(Body::NonNull, "non-null assertion"),
        "moduleNoGenericErrors" => body(Body::New("Error".to_string()), "new 'Error'"),
        "moduleNoFunctionConstructor" => body(Body::FunctionConstructor, "Function constructor"),
        "moduleNoSilentCatch" => Ok(Cond::SilentCatch),
        "satisfy" => {
            let value = a.first().ok_or("satisfy() takes a condition")?;
            if let Some(id) = value.get("host").and_then(Value::as_u64) {
                let description = value["description"].as_str().unwrap_or("").to_string();
                return Ok(Cond::Host { id, description });
            }
            if value.get("opaque").is_some() {
                if let Some(known) = known_condition(head, value) {
                    return known;
                }
                return Err("a condition written as a function".to_string());
            }
            let chain = steps(value).ok_or("a condition was expected")?;
            let first = chain.first().ok_or("a condition with no calls")?;
            // A structural condition the host marks on a rule whose elements are not ts-morph
            // nodes (finding 5605).
            if matches!(head, "calls" | "jsxElements")
                && let Some(node) = crate::fn_eval::node_cond_of(first)
            {
                return node.map(Cond::Node);
            }
            cond_of(head, first, sidecar, registry)
        }
        other if head == "calls" => match crate::calls::cond_of(step) {
            Some(result) => result.map(|(cond, words)| Cond::Call(cond, words)),
            None => Err(format!("condition `{other}` is not ported")),
        },
        _ => crate::eval_rest::cond_of(head, step, sidecar, registry).map(Cond::Rest),
    }
}

/// The rule with each second name for a condition replaced by the condition's own
/// (`rules/dependencies`: `onlyDependOn` is `onlyImportFrom`, and so on).
pub(crate) fn canonical(value: &Value) -> Value {
    match value {
        Value::Array(list) => Value::Array(list.iter().map(canonical).collect()),
        Value::Object(map) => {
            let mut out: serde_json::Map<String, Value> =
                map.iter().map(|(k, v)| (k.clone(), canonical(v))).collect();
            let own = match map.get("name").and_then(Value::as_str) {
                Some("onlyDependOn") => Some("onlyImportFrom"),
                Some("mustNotDependOn") => Some("notImportFrom"),
                Some("typeOnlyFrom") => Some("onlyHaveTypeImportsFrom"),
                _ => None,
            };
            if let (Some(own), true) = (own, map.contains_key("args")) {
                out.insert("name".to_string(), Value::String(own.to_string()));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn names_a_glob(value: &Value) -> bool {
    const GLOBBED: [&str; 18] = [
        "resideInFile",
        "resideInFolder",
        "havePathMatching",
        "importFrom",
        "importFromWithOptions",
        "notImportFrom",
        "notImportFromWithOptions",
        "predicateNotImportFrom",
        "conditionNotImportFrom",
        "onlyImportFrom",
        "onlyImportFromWithOptions",
        "onlyHaveTypeImportsFrom",
        "dependOn",
        "onlyBeImportedVia",
        "conditionResideInFile",
        "conditionResideInFolder",
        "not",
        "or",
    ];
    match value {
        Value::Array(list) => list.iter().any(names_a_glob),
        Value::Object(map) => {
            // A combinator carries its parts' globs as a tree, and is told apart as a glob is.
            let step = map.get("name").and_then(Value::as_str).is_some_and(|n| {
                GLOBBED.contains(&n)
                    || n == "and"
                        && map
                            .get("args")
                            .and_then(Value::as_array)
                            .is_some_and(|a| !a.is_empty())
            });
            step || map.values().any(names_a_glob)
        }
        _ => false,
    }
}

/// Read one recorded rule. `Err` says why this engine does not judge it.
pub fn rule_of(
    id: &str,
    plan: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Rule, String> {
    read_plan(id, plan, sidecar, registry).map_err(|why| why_refused(plan, &TYPESCRIPT, why))
}

/// [`rule_of`], by its reader's own reason.
fn read_plan(
    id: &str,
    plan: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Rule, String> {
    let said_plainly = canonical(plan);
    let plan = &said_plainly;
    let chain = steps(plan).ok_or("not a chain")?;
    let head = chain.first().ok_or("an empty chain")?;
    if name(head) == "smells" {
        // `smells.inconsistentSiblings(p)…`: the namespace, then the detector with the project.
        let detector = chain.get(1).ok_or("smells with no detector")?;
        if !["inconsistentSiblings", "duplicateBodies"].contains(&name(detector)) {
            return Err(format!(
                "rules over `smells.{}` are not ported",
                name(detector)
            ));
        }
        let project = args(detector).first().ok_or("a detector takes a project")?;
        let mut rule = rule_of(
            id,
            &serde_json::json!({ "chain": [{ "name": "modules", "args": [project] }] }),
            sidecar,
            registry,
        )?;
        rule.head = "smells".to_string();
        rule.globbed = false;
        for step in &chain[2..] {
            match name(step) {
                "expectEmpty" => rule.expect_empty = true,
                "expectNonEmpty" => {
                    return Err("`expectNonEmpty` is not ported for smells".to_string());
                }
                _ => {}
            }
        }
        let own: Vec<Value> = chain[2..]
            .iter()
            .filter(|s| name(s) != "expectEmpty")
            .cloned()
            .collect();
        if name(detector) == "duplicateBodies" {
            rule.duplicates = Some(crate::smells::parse_duplicates(&mut rule, &own)?);
            return Ok(rule);
        }
        let mut siblings = crate::smells::parse(&mut rule, &own, registry)?;
        // A subclass's `inertEmitEnabled()`, answered by the host as data (finding 4674).
        siblings.inert_emit = plan.get("inertEmit").and_then(Value::as_bool) == Some(true);
        rule.siblings = Some(siblings);
        return Ok(rule);
    }
    if name(head) == "within" {
        // `within(calls(p).that()…).functions()…`: a functions() rule over the callbacks of the
        // calls the selection matches.
        let selection = args(head)
            .first()
            .ok_or("within() takes a call selection")?;
        let mut selecting = steps(selection)
            .filter(|c| c.first().is_some_and(|h| name(h) == "calls"))
            .ok_or("within() takes calls(…)")?
            .clone();
        if chain.get(1).is_none_or(|s| name(s) != "functions") {
            return Err("within() without functions()".to_string());
        }
        if selecting
            .iter()
            .any(|s| ["should", "andShould"].contains(&name(s)))
        {
            return Err("within() over a call selection that asserts".to_string());
        }
        let project = args(&selecting[0])
            .first()
            .cloned()
            .ok_or("calls() takes a project")?;
        selecting.push(serde_json::json!({ "name": "should", "args": [] }));
        selecting.push(serde_json::json!({ "name": "notExist", "args": [] }));
        let calls = rule_of(
            id,
            &serde_json::json!({ "chain": selecting }),
            sidecar,
            registry,
        )?;
        let mut own = vec![serde_json::json!({ "name": "functions", "args": [project] })];
        own.extend(chain[2..].iter().cloned());
        let mut rule = rule_of(id, &serde_json::json!({ "chain": own }), sidecar, registry)?;
        let mut trees = calls.trees;
        trees.append(&mut rule.trees);
        rule.trees = trees;
        rule.within = Some(calls.preds);
        rule.globbed = names_a_glob(plan);
        return Ok(rule);
    }
    match name(head) {
        "schemaFromSDL" => return crate::graphql::schema_rule(id, chain, sidecar, registry),
        "resolvers" => return crate::graphql::resolvers_rule(id, chain, sidecar, registry),
        _ => {}
    }
    if ![
        "modules",
        "classes",
        "functions",
        "calls",
        "types",
        "jsxElements",
        "slices",
        "tsconfig",
        "crossLayer",
        "crossProject",
    ]
    .contains(&name(head))
    {
        return Err(format!("rules over `{}` are not ported", name(head)));
    }
    let project = args(head).first().ok_or("modules() takes a project")?;
    let option = |key: &str, default: bool| {
        args(head)
            .get(1)
            .and_then(|o| o.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(default)
    };
    let fn_options = (
        option("includeMethods", true),
        option("includeObjectLiteralFunctions", false),
    );
    let of_calls = name(head) == "calls";
    let mut rule = Rule {
        id: id.to_string(),
        named: None,
        head: name(head).to_string(),
        whole: None,
        globbed: names_a_glob(plan),
        expect_non_empty: false,
        expect_empty: false,
        fn_options,
        identify: None,
        trees: Vec::new(),
        rule_file: String::new(),
        project_key: project.to_string(),
        preds: Vec::new(),
        conds: Vec::new(),
        exclusions: Vec::new(),
        expect_all_excluded: false,
        missing: Vec::new(),
        severity: None,
        sentence: String::new(),
        because: None,
        suggestion: None,
        docs: None,
        imperative: None,
        declaration: None,
        reached_should: false,
        accepted: None,
        misplaced: Vec::new(),
        within: None,
        cross: None,
        siblings: None,
        duplicates: None,
        words: (Vec::new(), Vec::new()),
        only: None,
        graphql: None,
        broad: {
            let mut found = Vec::new();
            broad_matchers(plan, &mut found);
            found
        },
        hosted: std::sync::OnceLock::new(),
        checker: registry.functions.checker,
        property_types: std::sync::OnceLock::new(),
        queried: false,
    };
    let (mut selecting, mut asserting): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut judging = false;
    if name(head) == "crossProject" {
        let project = project.clone();
        rule.cross = Some(crate::cross_project::parse(
            &mut rule,
            &chain[1..],
            &project,
            sidecar,
            registry,
        )?);
        return Ok(rule);
    }
    if ["slices", "tsconfig", "crossLayer"].contains(&name(head)) {
        crate::eval_rest::whole_of(&mut rule, &chain[1..])?;
        return Ok(rule);
    }
    let kept = registry.builtins.len();
    let read = (|| -> Result<(), String> {
        for step in &chain[1..] {
            match name(step) {
                "that" => judging = false,
                "should" | "andShould" => {
                    judging = true;
                    rule.reached_should = true;
                }
                "and" if args(step).is_empty() => {}
                "because" => {
                    rule.because = args(step)
                        .first()
                        .and_then(Value::as_str)
                        .map(str::to_string)
                }
                "expectNonEmpty" => rule.expect_non_empty = true,
                "expectEmpty" => rule.expect_empty = true,
                "expectMissing" if name(head) == "modules" => rule.declares_missing(step)?,
                "asSeverity" | "excluding" | "expectAllExcluded" => {
                    step_for_any_builder(&mut rule, step)?
                }
                // A terminal runs the rule where it is written and leaves no builder to export.
                "warn" | "check" => return Err(format!("`{}` is not ported", name(step))),
                "identifiedByArg" if of_calls => {
                    rule.identify = Some(
                        args(step)
                            .first()
                            .and_then(Value::as_u64)
                            .ok_or("identifiedByArg() takes an index")?
                            as usize,
                    );
                }
                "rule" => {
                    let text = |key: &str| {
                        args(step)
                            .first()
                            .and_then(|o| o.get(key))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    };
                    rule.named = text("id").or(rule.named.take());
                    rule.because = text("because").or(rule.because.take());
                    rule.suggestion = text("suggestion");
                    rule.docs = text("docs");
                    rule.imperative = text("imperative");
                    rule.declaration = text("declarationSpelling").or(rule.declaration.take());
                }
                // `satisfy()` takes a hand-written object by its shape, as eess-ts's does: one with
                // `test` is a predicate (`predicate: true`) wherever it is written, so after
                // `.should()` it still filters, as the predicate-only methods below (finding 4833).
                "satisfy"
                    if judging
                        && args(step).first().is_some_and(|v| {
                            v.get("host").is_some() && v["predicate"] == Value::Bool(true)
                        }) =>
                {
                    let (pred, wording) = pred_of(name(head), step)?;
                    rule.preds.push(pred);
                    rule.misplaced.push(wording.clone());
                    selecting.push(wording);
                }
                // A method that is only ever a predicate, written after `.should()`: it still filters.
                other if judging && predicate_only(name(head), other) => {
                    let (pred, wording) = pred_of(name(head), step)?;
                    rule.trees.extend(crate::vacuity::declared(step, &wording));
                    rule.preds.push(pred);
                    rule.misplaced.push(wording.clone());
                    selecting.push(wording);
                }
                _ if judging && of_calls => {
                    // The call builder's own conditions; `notExist` is the calls' one, not the modules'.
                    let cond = match name(step) {
                        "notExist" => {
                            Cond::Call(crate::calls::CallCond::NotExist, "not exist".to_string())
                        }
                        _ => match crate::calls::cond_of(step) {
                            Some(result) => result.map(|(cond, words)| Cond::Call(cond, words))?,
                            None => match cond_of("calls", step, sidecar, registry)? {
                                call @ (Cond::Call(..) | Cond::Node(_)) => call,
                                _ => {
                                    return Err(format!(
                                        "condition `{}` is not one of calls()",
                                        name(step)
                                    ));
                                }
                            },
                        },
                    };
                    asserting.push(describe_cond(step, &cond));
                    rule.conds.push(cond);
                }
                _ if judging => {
                    let cond = cond_of(name(head), step, sidecar, registry)?;
                    asserting.push(describe_cond(step, &cond));
                    rule.conds.push(cond);
                }
                _ => {
                    let (pred, wording) = pred_of(name(head), step)?;
                    rule.trees.extend(crate::vacuity::declared(step, &wording));
                    rule.preds.push(pred);
                    selecting.push(wording);
                }
            }
        }
        // The predicates that read types are numbered after the conditions, or decline the rule
        // where no host's checker answers them.
        crate::type_reads::number_preds(
            &mut rule.preds,
            &mut registry.functions.types,
            registry.functions.checker,
        )?;
        // The reads of `classes()` and `types()` likewise (finding 4682).
        number_element_reads(&rule, registry)?;
        // Asked of the whole rule: what it forbids may be written after what it declares.
        missing::declares_no_package(&rule)?;
        rule.preds.iter_mut().for_each(|p| mark_negated(p, false));
        mark_reading(&mut rule.preds, true);
        Ok(())
    })();
    if let Err(reason) = read {
        // A rule that is not judged leaves no matcher behind for the reader to run.
        registry.builtins.truncate(kept);
        return Err(reason);
    }
    let that = if selecting.is_empty() {
        String::new()
    } else {
        format!("that {} ", selecting.join(" and "))
    };
    rule.sentence = format!("{that}should {}", asserting.join(" and "));
    rule.words = (selecting, asserting);
    Ok(rule)
}

/// The text of `scripts/lib/family-re-exports.mjs` this engine stands in for, by its sha256.
const FAMILY_RE_EXPORTS_SHA256: &str =
    "1a34e1c33351983b480ced2d80b3c294be45584eda05cf2e88f24ebe03ab728f";

/// A hand-written condition this engine knows. The plan says which export of which module made
/// it and the sha256 of that module's text (`madeBy`, written by the gate recorder). `None`: not
/// one it knows by name. `Some(Err)`: the name it knows over a text it does not, or data it
/// cannot read: declined, never judged from a stale copy.
fn known_condition(head: &str, value: &Value) -> Option<Result<Cond, String>> {
    let made = value.get("madeBy")?;
    if made.get("export").and_then(Value::as_str) != Some("reExportsWhatBodyUsesWithAllowlist")
        || head != "modules"
    {
        return None;
    }
    let read = || -> Result<Cond, String> {
        if made.get("sha256").and_then(Value::as_str) != Some(FAMILY_RE_EXPORTS_SHA256) {
            return Err("a condition written as a function (family-re-exports.mjs is not the text this engine knows)".to_string());
        }
        if made
            .get("args")
            .and_then(Value::as_array)
            .is_none_or(|a| !a.is_empty())
        {
            return Err("a condition written as a function (reExportsWhatBodyUsesWithAllowlist takes no argument)".to_string());
        }
        let module = made
            .get("module")
            .and_then(Value::as_str)
            .ok_or("a known condition with no module path")?;
        let surface = Path::new(module).with_file_name("kernel-surface.mjs");
        let text = std::fs::read_to_string(&surface).map_err(|e| {
            format!(
                "a condition written as a function ({}: {e})",
                surface.display()
            )
        })?;
        let set = |name: &str| {
            string_set(&text, name).ok_or_else(|| format!("a condition written as a function (kernel-surface.mjs: `{name}` is not a Set of string literals)"))
        };
        let mut skipped = set("KERNEL_INTERNAL")?;
        skipped.extend(set("KERNEL_PRIVATE_BEFORE_THE_SPLIT")?);
        let description = value
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        Ok(Cond::FamilyReExports {
            description,
            skipped,
            allowed_for_ts: set("FAMILY_ONLY")?,
        })
    };
    Some(read())
}

/// `export const NAME = new Set([ 'a', "b" ])` in a module's text: the strings, when the list
/// holds nothing but string literals, commas, blanks and comments.
fn string_set(text: &str, name: &str) -> Option<HashSet<String>> {
    let declared = format!("export const {name} = new Set(");
    let at = text.find(&declared)?;
    // The name is declared once, at the start of a line.
    if text[at + declared.len()..].contains(&declared) || !(at == 0 || text[..at].ends_with('\n')) {
        return None;
    }
    let mut rest = text[at + declared.len()..].trim_start().strip_prefix('[')?;
    let mut out = HashSet::new();
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.split_once('\n').map_or("", |(_, tail)| tail);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.split_once("*/")?.1;
        } else if let Some(after) = rest.strip_prefix(',') {
            rest = after;
        } else if let Some(after) = rest.strip_prefix(']') {
            return after.trim_start().starts_with(')').then_some(out);
        } else {
            let quote = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
            let end = rest[1..].find(quote)?;
            let literal = &rest[1..1 + end];
            if literal.contains('\\') || literal.contains('\n') {
                return None;
            }
            out.insert(literal.to_string());
            rest = &rest[end + 2..];
        }
    }
}

/// The builder methods that only ever add a predicate (`addPredicate`, never `dualUse`).
fn predicate_only(head: &str, method: &str) -> bool {
    let list: &[&str] = match head {
        "modules" => &[
            "haveNameMatching",
            "importFrom",
            "importFromWithOptions",
            "exportSymbolNamed",
            "havePathMatching",
        ],
        "functions" => &[
            "haveNameStartingWith",
            "haveNameEndingWith",
            "areExported",
            "areNotExported",
            "arePublic",
            "areProtected",
            "arePrivate",
            "areAsync",
            "areNotAsync",
            "areOfKind",
            "areNotOfKind",
            "haveParameterCount",
            "haveParameterCountGreaterThan",
            "haveParameterCountLessThan",
            "haveParameterNamed",
            "haveReturnType",
            "haveRestParameter",
            "haveOptionalParameter",
            "haveParameterOfType",
            "haveParameterNameMatching",
        ],
        "classes" => &[
            "haveNameStartingWith",
            "haveNameEndingWith",
            "areExported",
            "areNotExported",
            "haveDecorator",
            "haveDecoratorMatching",
            "areAbstract",
            "haveMethodMatching",
            "havePropertyNamed",
        ],
        "calls" => &[
            "haveNameMatching",
            "haveNameStartingWith",
            "haveNameEndingWith",
            "resideInFile",
            "resideInFolder",
            "onObject",
            "withMethod",
            "withArgMatching",
            "withStringArg",
        ],
        "types" => &[
            "areInterfaces",
            "areTypeAliases",
            "haveProperty",
            "havePropertyOfType",
            "extendType",
            "areExported",
            "areNotExported",
        ],
        "jsxElements" => &[
            "haveNameMatching",
            "haveNameStartingWith",
            "haveNameEndingWith",
            "resideInFile",
            "resideInFolder",
            "areHtmlElements",
            "areComponents",
            "withAttribute",
            "withAttributeMatching",
        ],
        _ => &[],
    };
    list.contains(&method)
}

/// The steps every builder takes the same way: `asSeverity` and `excluding`.
pub(crate) fn step_for_any_builder(rule: &mut Rule, step: &Value) -> Result<(), String> {
    match name(step) {
        "expectAllExcluded" => rule.expect_all_excluded = true,
        "asSeverity" => {
            rule.severity = match args(step).first().and_then(Value::as_str) {
                Some("warn") => Some(Severity::Warn),
                Some("error") => Some(Severity::Error),
                _ => return Err("asSeverity() takes 'error' or 'warn'".to_string()),
            };
            // `asSeverity('warn', { accepted })`: a deferred warning.
            rule.accepted = None;
            if let Some(options) = args(step).get(1).filter(|o| !o.is_null()) {
                let list = options
                    .get("accepted")
                    .and_then(Value::as_array)
                    .ok_or("asSeverity() options without `accepted`")?;
                if rule.severity != Some(Severity::Warn) {
                    return Err("`accepted` with a severity that is not 'warn'".to_string());
                }
                rule.accepted = Some(
                    list.iter()
                        .map(|v| {
                            v.as_str()
                                .map(str::to_string)
                                .ok_or("an accepted subject that is not text")
                        })
                        .collect::<Result<_, _>>()?,
                );
            }
        }
        _ => {
            for pattern in args(step) {
                // `silent(pattern, reason)` excludes as the pattern does, and declares that it may match nothing.
                let (pattern, silence) = match steps(pattern).and_then(|c| c.first()) {
                    Some(inner) if name(inner) == "silent" => {
                        let given = args(inner);
                        let reason = given.get(1).and_then(Value::as_str);
                        (given.first().unwrap_or(pattern), Silence::stated(reason))
                    }
                    _ => (pattern, Silence::Plain),
                };
                let entry = if let Some(text) = pattern.as_str() {
                    Exclusion::Text(text.to_string())
                } else if let Some(source) = pattern.get("regex").and_then(Value::as_str) {
                    let flags = pattern.get("flags").and_then(Value::as_str).unwrap_or("");
                    Exclusion::pattern(source, flags)?
                } else {
                    continue;
                };
                rule.exclusions.push((entry, silence));
            }
        }
    }
    Ok(())
}

/// `discoverNamedRepository`: the first folder upward that is a repository or a workspace, with
/// the name its package.json gives it; none when that folder has no named package.json.
pub(crate) fn named_repository(start: &str) -> Option<(String, String)> {
    const MARKERS: [&str; 5] = [
        "pnpm-workspace.yaml",
        "pnpm-workspace.yml",
        "lerna.json",
        "rush.json",
        "nx.json",
    ];
    for current in Path::new(start).ancestors() {
        let manifest = || {
            std::fs::read_to_string(current.join("package.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        };
        let marked = current.join(".git").exists()
            || MARKERS.iter().any(|marker| current.join(marker).exists())
            || manifest().is_some_and(|json| {
                json.as_object()
                    .is_some_and(|object| object.contains_key("workspaces"))
            });
        if marked {
            let name = manifest()?
                .get("name")?
                .as_str()
                .filter(|n| !n.is_empty())?
                .to_string();
            return Some((current.to_string_lossy().into_owned(), name));
        }
    }
    None
}

/// `portableTokens`: each `::` token that starts with the repository's folder, said from its name.
fn portable_tokens(subject: &str, repository: &(String, String)) -> String {
    let (root, name) = repository;
    eess_kernel::baseline::portable_tokens(subject, root, name)
}

pub fn project_key(rule: &Rule) -> &str {
    &rule.project_key
}

pub(crate) struct Context<'p> {
    pub(crate) world: &'p crate::rest::World<'p>,
    pub(crate) project: &'p Project,
    pub(crate) repo_root: Option<String>,
    /// The reads of TypeScript's checker (finding 5815) and the predicates written by hand
    /// (finding 5851) a query met before they were answered.
    pub(crate) unanswered: Unanswered,
}

/// A predicate that reads a type holds for every candidate until the host's checker answers it,
/// and one written by hand until the host answers it ([`HostPred`]): only the judgement that names
/// its candidates may read it so. A query that reads a subject through such a predicate
/// ([`Context::kept`]) reads it again with the read not holding; where the two readings differ (or
/// the subject met more than one such read), its answer would turn on a read nobody answered, and
/// the query declines by the read's name ([`Context::declined`]).
#[derive(Default)]
pub(crate) struct Unanswered {
    /// The second reading: an unanswered read does not hold.
    flipped: std::sync::atomic::AtomicBool,
    /// How many unanswered reads the subject being read met.
    met: std::sync::atomic::AtomicUsize,
    /// The first unanswered read met, by its kind and name and who has not answered it
    /// (``predicate `haveReturnType`, a type read TypeScript's checker has not answered``).
    first: std::sync::OnceLock<String>,
    /// A subject's answer turned on an unanswered read.
    decides: std::sync::atomic::AtomicBool,
}

impl Unanswered {
    /// An unanswered read met, `named` as a decline names it: holding on the first reading, not
    /// on the second.
    fn met(&self, named: impl FnOnce() -> String) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        self.met.fetch_add(1, Relaxed);
        if self.first.get().is_none() {
            let _ = self.first.set(named());
        }
        !self.flipped.load(Relaxed)
    }
    /// A predicate under `not(…)` that holds while one of its reads waits ([`first_waiting`]): `None`
    /// where none waits, else whether it holds, the read it waits on met.
    fn waiting(&self, inner: &Pred) -> Option<bool> {
        let waits = first_waiting(inner)?;
        Some(self.met(|| waits.named()))
    }
}

pub(crate) fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
pub(crate) fn under<'t>(root: &str, path: &'t str) -> Option<&'t str> {
    if root == "/" {
        path.strip_prefix('/')
    } else {
        path.strip_prefix(root)?.strip_prefix('/')
    }
}

/// The names an import is matched by ([`Context::import_names`]).
struct ImportNames<'e> {
    specifier: Option<&'e str>,
    /// The other name of a module of Node's own: `node:fs` where `fs` is written (bug 1240). It is asked of a
    /// glob that names a module (bug 1279).
    other: Option<&'static str>,
    /// The path it leads to, that path from the importing module's root, and from the
    /// repository's, each where it is under it.
    leads_to: Option<(&'e str, Option<&'e str>, Option<&'e str>)>,
}

/// `candidatesFor(specifier, resolvedPath, projectRoot)`: the names an import target is matched
/// by. The resolved file first; then the specifier as written, unless it is a path; then the
/// resolved file under the project root.
pub fn candidates_for(specifier: &str, resolved: Option<&str>, root: Option<&str>) -> Vec<String> {
    let Some(resolved) = resolved else {
        return vec![specifier.to_string()];
    };
    let mut out = vec![resolved.to_string()];
    if !(specifier.starts_with('.') || specifier.starts_with('/')) {
        out.push(specifier.to_string());
    }
    if let Some(relative) = root.and_then(|root| under(root, resolved)) {
        out.push(relative.to_string());
    }
    out
}

impl Context<'_> {
    /// Whether a query keeps a subject (`keeps`: its selection's predicates over it), read again
    /// with every unanswered type read it met not holding ([`Unanswered`]): an answer that turns on
    /// one is noted, for the query to decline ([`Context::declined`]).
    pub(crate) fn kept(&self, keeps: impl Fn() -> bool) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let u = &self.unanswered;
        u.met.store(0, Relaxed);
        let kept = keeps();
        let met = u.met.load(Relaxed);
        if met > 0 {
            u.flipped.store(true, Relaxed);
            let other = keeps();
            u.flipped.store(false, Relaxed);
            if met > 1 || other != kept {
                u.decides.store(true, Relaxed);
            }
        }
        kept
    }
    /// The query's decline where a subject it read turned on a type read TypeScript's checker has
    /// not answered (finding 5815), or on a predicate written by hand the host has not (finding
    /// 5851) ([`Context::kept`]): `query` is the builder method asked.
    pub(crate) fn declined(&self, query: &str) -> Result<(), String> {
        let u = &self.unanswered;
        if !u.decides.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(());
        }
        Err(unanswered_decline(
            query,
            u.first.get().map_or("a predicate", String::as_str),
        ))
    }
    /// Whether a type read of an element of the file at `path` throws in eess-ts's own run, and
    /// then what it throws, the first time, as the rule's answer (finding 5704): a JavaScript file
    /// a held project selects where its options take none is outside TypeScript's program, and the
    /// checker asked about a node of it throws a `TypeError` (`thrown`, as stock words it).
    pub(crate) fn throws_outside_program(
        &self,
        path: &str,
        thrown: Option<crate::rest::Thrown>,
    ) -> bool {
        let Some(thrown) = thrown.filter(|_| self.project.takes_js.leaves_out(path)) else {
            return false;
        };
        let _ = self.world.thrown.set(thrown);
        true
    }
    pub(crate) fn root_of(&self, path: &str) -> Option<&str> {
        self.project
            .roots
            .iter()
            .filter(|r| under(r, path).is_some())
            .max_by_key(|r| r.len())
            .map(String::as_str)
    }
    /// `matchesPath`: the glob over the names of `path` it reads (absolute, from `file`'s project
    /// root, from the repository's), a `!` negating over all of them (finding 6138).
    pub(crate) fn matches_path(&self, matcher: &PathGlob, file: &str, path: &str) -> bool {
        let name_under = eess_kernel::path_universe::name_under;
        let from_root = self.root_of(file).and_then(|root| name_under(root, path));
        let from_repo = self
            .repo_root
            .as_deref()
            .and_then(|root| name_under(root, path));
        matcher.path.holds(path, from_root, from_repo)
    }
    /// The names an import of `file` is matched by: the path it leads to with its names from the
    /// importing module's root and from the repository's, whether or not that is a source file (`./a.css`,
    /// bug 1189); and its specifier unless that is the path of one. One with a query or a fragment is a path
    /// and more (`./w?worker`, `./w#one`), and a rule may name it by that (bug 1168). A module of Node's own
    /// has two ([`ModuleEdge::other_name`]). A package has one more, by its folder, that [`Context::target`] asks of the globs that
    /// name such a folder ([`ModuleEdge::by_folder`]).
    fn import_names<'e>(&self, file: &str, edge: &'e ModuleEdge) -> ImportNames<'e> {
        use eess_kernel::path_universe::name_under;
        let leads_to = edge.path();
        let from_root =
            leads_to.and_then(|r| self.root_of(file).and_then(|root| name_under(root, r)));
        let from_repo = leads_to.and_then(|r| {
            self.repo_root
                .as_deref()
                .and_then(|root| name_under(root, r))
        });
        ImportNames {
            other: edge.other_name,
            specifier: Some(edge.specifier.as_str()).filter(|s| {
                edge.resolved_path.is_none()
                    || !(s.starts_with('.') || s.starts_with('/'))
                    || s.contains(['?', '#'])
            }),
            leads_to: leads_to.map(|r| (r, from_root, from_repo)),
        }
    }
    /// Those names in a list, the one the module writes first.
    pub(crate) fn listed_names<'e>(&self, file: &str, edge: &'e ModuleEdge) -> Vec<&'e str> {
        let names = self.import_names(file, edge);
        let paths = names
            .leads_to
            .map(|(path, from_root, from_repo)| [from_root, from_repo, Some(path)]);
        let paths = paths.into_iter().flatten().flatten();
        let texts = names.specifier.into_iter().chain(names.other);
        texts.chain(paths).collect()
    }
    /// The name of an import a message names where one of `globs` holds for it, `None` where none
    /// does (`matchedCandidate`): each glob over every name of the target that it is asked of, a `!` negating over all
    /// of them, and the path it leads to named from the roots it is under, not by the folders the
    /// checkout sits under (finding 6139).
    pub(crate) fn target(&self, file: &str, edge: &ModuleEdge, globs: &[Target]) -> Option<String> {
        use eess_kernel::path_universe::TargetName;
        let ImportNames {
            specifier,
            other,
            leads_to,
        } = self.import_names(file, edge);
        let folders_named = globs.iter().any(|g| !g.folders.is_empty());
        let by_folder = folders_named.then(|| edge.by_folder()).flatten();
        let by_folder = by_folder.as_deref();
        let by = globs
            .iter()
            .filter_map(|g| {
                let ours = |first: &_| self.world.begins_a_path(first);
                let other = other.filter(|name| g.modules.hold(name, ours));
                let texts = specifier.into_iter().chain(other);
                let by = g.glob.target(leads_to, texts.clone());
                let Some(folder) = by_folder.filter(|name| g.folders.hold(name)) else {
                    return by.map(|by| (false, by));
                };
                // One that holds by another name too is told by that, as it was before: a baseline knows a finding by its text.
                let or_by_folder = g.glob.target(leads_to, texts.chain([folder]))?;
                Some(by.map_or((true, or_by_folder), |by| (false, by)))
            })
            .min()?
            .1;
        let (path, from_root) = leads_to.map_or((None, None), |(path, root, _)| (Some(path), root));
        Some(
            match by {
                TargetName::Primary => path.unwrap_or(&edge.specifier),
                TargetName::Specifier => &edge.specifier,
                TargetName::FromRoot => from_root.unwrap_or_default(),
            }
            .to_string(),
        )
    }
    pub(crate) fn candidates(&self, file: &str, edge: &ModuleEdge) -> Vec<String> {
        candidates_for(
            &edge.specifier,
            edge.resolved_path.as_deref(),
            self.root_of(file),
        )
    }
    pub(crate) fn holds(&self, pred: &Pred, file: &File, el: crate::eval_rest::El) -> bool {
        // A type's read TypeScript's checker has not answered: holding, as noted ([`Unanswered`]).
        if matches!(el, crate::eval_rest::El::Type(_))
            && let Some(read) = waiting_element_read(pred)
        {
            return self
                .unanswered
                .met(|| type_read(read.kind(), read.method()));
        }
        match pred {
            Pred::Rest(rest) => crate::eval_rest::holds(self, rest, file, el),
            // Decided per function or per call, by `holds_fn` and `holds_call`.
            Pred::Fn(_) | Pred::Call(_) => false,
            // A JSX element the host's predicate holds for; a function's is `holds_fn`'s.
            Pred::Host(host) => {
                // Each element by the key `host_view::tested` keeps it by: a JSX element's span, a
                // class's or a type's number in the file, a module as the file itself.
                let key = match el {
                    crate::eval_rest::El::Jsx(i) => {
                        file.facts.rest.jsx.get(i).map(|j| (j.start, j.end))
                    }
                    crate::eval_rest::El::Class(i) | crate::eval_rest::El::Type(i) => {
                        u32::try_from(i).ok().map(crate::host_view::class_key)
                    }
                    crate::eval_rest::El::Module => Some(crate::host_view::MODULE_KEY),
                };
                key.is_some_and(|key| self.host_holds(host, &file.path, key))
            }
            Pred::InFile(glob) => self.matches_path(glob, &file.path, &file.path),
            Pred::Discovered(glob) => {
                crate::graphql::discovered(glob, &self.project.config_path, &file.path)
            }
            Pred::InFolder(glob) => {
                let dir = &file.path[..file.path.rfind('/').unwrap_or(0)];
                self.matches_path(glob, &file.path, dir)
            }
            Pred::Imports {
                globs,
                ignore_type,
                negate,
                ..
            } => {
                let any = file
                    .edges
                    .iter()
                    .filter(|e| e.kind != "require" && !(*ignore_type && e.type_only))
                    .any(|e| self.target(&file.path, e, globs).is_some());
                any != *negate
            }
            Pred::Not(inner) => self
                .unanswered
                .waiting(inner)
                .unwrap_or_else(|| !self.holds(inner, file, el)),
            Pred::Or(list) => list.iter().any(|p| self.holds(p, file, el)),
            Pred::And(list) => list.iter().all(|p| self.holds(p, file, el)),
        }
    }
}

impl Context<'_> {
    /// A predicate over one function: what the file decides, and what the function itself does.
    fn holds_fn(
        &self,
        pred: &Pred,
        file: &File,
        function: &crate::functions::FunctionFact,
    ) -> bool {
        match pred {
            Pred::Fn(crate::fn_eval::FnPred::Typed(typed))
                if self.throws_outside_program(&file.path, typed.thrown_outside_program()) =>
            {
                false
            }
            // Holding until TypeScript's checker answers it, as noted ([`Unanswered`]).
            Pred::Fn(crate::fn_eval::FnPred::Typed(typed)) if !typed.read.answered() => {
                self.unanswered.met(|| type_read("predicate", &typed.name))
            }
            Pred::Fn(inner) => inner.holds(function, file),
            Pred::Host(host) => self.host_holds(host, &file.path, (function.start, function.end)),
            Pred::Not(inner) => self
                .unanswered
                .waiting(inner)
                .unwrap_or_else(|| !self.holds_fn(inner, file, function)),
            Pred::Or(list) => list.iter().any(|p| self.holds_fn(p, file, function)),
            Pred::And(list) => list.iter().all(|p| self.holds_fn(p, file, function)),
            other => self.holds(other, file, crate::eval_rest::El::Module),
        }
    }
    /// A predicate over one call: what the file decides, and what the call itself does.
    fn holds_call(&self, pred: &Pred, file: &File, call: &crate::calls::CallFact) -> bool {
        match pred {
            Pred::Call(inner) => crate::calls::holds(inner, call, &file.facts.source),
            // A call the host's predicate holds for, by its span.
            Pred::Host(host) => self.host_holds(host, &file.path, (call.start, call.end)),
            Pred::Not(inner) => self
                .unanswered
                .waiting(inner)
                .unwrap_or_else(|| !self.holds_call(inner, file, call)),
            Pred::Or(list) => list.iter().any(|p| self.holds_call(p, file, call)),
            Pred::And(list) => list.iter().all(|p| self.holds_call(p, file, call)),
            other => self.holds(other, file, crate::eval_rest::El::Module),
        }
    }
    /// Whether a predicate written by hand holds for the subject `key` of the file `path`: as the
    /// host answered, or, unanswered, holding as noted ([`Unanswered`], finding 5851).
    fn host_holds(&self, host: &HostPred, path: &str, key: (u32, u32)) -> bool {
        if host.waits() {
            return self.unanswered.met(|| host.named());
        }
        host.holds(path, key)
    }
}

/// Whether a predicate reads the function or the call itself, anywhere in it.
fn reads_subject(pred: &Pred) -> bool {
    match pred {
        Pred::Fn(_) | Pred::Call(_) | Pred::Host(_) => true,
        Pred::Not(inner) => reads_subject(inner),
        Pred::Or(list) | Pred::And(list) => list.iter().any(reads_subject),
        _ => false,
    }
}

/// How many code lines lie between two lines, both included.
pub(crate) fn code_lines_between(code_lines: &[u32], first: u32, last: u32) -> u32 {
    (code_lines.partition_point(|&l| l <= last) - code_lines.partition_point(|&l| l < first)) as u32
}

/// A number as JavaScript prints it, for the values a source file is likely to hold.
pub(crate) fn js_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e21 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// How a module match is named when no declaration encloses it: by its kind (where this engine
/// tells it). A broad, a property and a comment match are named off the file's walk as ts-morph's
/// (`getElementName` of the node, or of the node a comment is trivia of in the whole file: the
/// search `searchModuleBody` makes), whether or not a declaration encloses it (finding 3925).
#[derive(Clone)]
enum Named {
    Kind(Option<&'static str>),
    Walked(Option<String>),
}

impl Named {
    fn of(
        path: &str,
        source: &str,
        found: &crate::reader::Match,
        kind: crate::match_identity::NodeKind,
    ) -> Named {
        use crate::match_identity::{self as m, NodeKind};
        match kind {
            NodeKind::Broad => Named::Walked(m::matched_node_name(
                path,
                source,
                found.start,
                found.end,
                found.node,
            )),
            NodeKind::Property => {
                Named::Walked(m::property_match_name(path, source, found.start, found.end))
            }
            NodeKind::Comment => Named::Walked(m::comment_owner_name(path, source, found.start)),
            _ => Named::Kind(kind.name(found.rank)),
        }
    }
}

/// `metricViolation`'s identity of a class (`core/metric-violation.ts`): `getElementName` of the
/// class (its name, else the scope around it, else its kind) under the scope around it.
fn class_metric_identity(file: &str, class: &crate::reader::ClassFact, metric: &str) -> String {
    let scope = class.extra.scope.as_deref();
    let own = class
        .name
        .as_deref()
        .or(scope)
        .unwrap_or("ClassDeclaration");
    format!(
        "{file}::{}::{metric}",
        crate::match_identity::metric_name(own, scope)
    )
}

/// `edgeDiscriminator` (`core/module-edges.ts`): an edge's names in code-unit order, or, for an
/// edge that names nothing, its place among the edges of one kind to one module (`''` for the first).
pub(crate) fn edge_discriminator(edge: &crate::project::ModuleEdge) -> String {
    if edge.names.is_empty() {
        return if edge.ordinal == 0 {
            String::new()
        } else {
            format!("#{}", edge.ordinal)
        };
    }
    let mut names: Vec<&str> = edge.names.iter().map(String::as_str).collect();
    names.sort_by(|a, b| eess_kernel::js::compare(a, b));
    names.join(",")
}

/// `edgeViolation`'s identity (`conditions/dependency.ts`): the file, the edge's kind, its first
/// candidate (the resolved path, else the specifier) and what tells it from its siblings.
pub(crate) fn edge_identity(
    file: &str,
    edge: &crate::project::ModuleEdge,
    primary: &str,
) -> String {
    format!(
        "{file}::{}::{primary}::{}",
        edge.kind,
        edge_discriminator(edge)
    )
}

pub(crate) fn verb(kind: &str) -> &'static str {
    match kind {
        "import" => "imports",
        "reexport" => "re-exports",
        "dynamic" => "dynamically imports",
        "type-expression" => "references the type from",
        _ => "requires",
    }
}

pub fn needs_exports(rule: &Rule) -> bool {
    rule.conds
        .iter()
        .any(|c| matches!(c, Cond::NoUnusedExports))
}

/// How many units a detector or a rule judged whole examined, and the files they are in; `None` where they are in none of the
/// project's (a tsconfig's options).
#[derive(Clone, Default)]
pub(crate) struct Units {
    pub(crate) count: usize,
    pub(crate) files: Option<std::collections::BTreeSet<String>>,
}

impl Units {
    /// `count` units, which are in `files`.
    pub(crate) fn of<'f>(count: usize, files: impl IntoIterator<Item = &'f File>) -> Self {
        let held: std::collections::BTreeSet<&str> =
            files.into_iter().map(|f| f.path.as_str()).collect();
        Self {
            count,
            files: Some(held.into_iter().map(str::to_owned).collect()),
        }
    }
}

/// Units that are in no file of the project, or in none that is known.
impl From<usize> for Units {
    fn from(count: usize) -> Self {
        Self { count, files: None }
    }
}

/// What the engine knows of a rule's evidence when it has judged it.
#[derive(Default)]
struct Counted {
    /// How many subjects the rule examined; `None` where this engine does not count them.
    examined: Option<usize>,
    /// The rule asserts absence over nothing, or declares `.expectEmpty()` over nothing.
    declared_empty: bool,
    /// The files that hold a subject the rule examined; `None` where they are not known.
    files: Option<std::collections::BTreeSet<String>>,
    /// How many each side holds, of a rule that compares two.
    sides: [usize; 2],
    /// The rule in words, where judging it made them ([`crate::eval_rest::JudgedWhole::words`]).
    words: Option<String>,
}

impl Counted {
    /// So many examined, by a rule whose words judging it does not make.
    fn of(examined: impl Into<Units>, declared_empty: bool) -> Counted {
        let Units { count, files } = examined.into();
        Counted {
            examined: Some(count),
            declared_empty,
            files,
            ..Counted::default()
        }
    }
}

/// The subjects a selection matches, as a finding about each would name it and as a key reads it.
fn subjects_of(
    rule: &Rule,
    project: &Project,
    context: &Context,
) -> Vec<crate::cross_project::Subject> {
    use crate::cross_project::Subject;
    use crate::eval_rest::El;
    let by_subject = rule.head == "functions" || rule.head == "calls";
    let (of_subject, of_file): (Vec<&Pred>, Vec<&Pred>) = rule
        .preds
        .iter()
        .partition(|p| by_subject && reads_subject(p));
    let mut out = Vec::new();
    for file in &project.files {
        match rule.head.as_str() {
            "classes" => {
                for (i, class) in file.facts.classes.iter().enumerate() {
                    if !context
                        .kept(|| of_file.iter().all(|p| context.holds(p, file, El::Class(i))))
                    {
                        continue;
                    }
                    let shown = class
                        .name
                        .clone()
                        .or_else(|| class.extra.scope.clone())
                        .unwrap_or_else(|| "ClassDeclaration".to_string());
                    out.push(Subject {
                        element: shown,
                        file: file.path.clone(),
                        line: class.line,
                        name: class
                            .name
                            .clone()
                            .unwrap_or_else(|| "<anonymous>".to_string()),
                        args: Vec::new(),
                        properties: class.extra.properties.clone(),
                        // Its number in the file, by which a host's key function answered it.
                        at: u32::try_from(i).map_or((0, 0), crate::host_view::class_key),
                    });
                }
            }
            "functions" => {
                if !of_file.iter().all(|p| context.holds(p, file, El::Module)) {
                    continue;
                }
                let (methods, literals) = rule.fn_options;
                for function in file
                    .functions()
                    .iter()
                    .filter(|f| (methods || !f.member) && (literals || !f.objlit))
                {
                    if !context.kept(|| {
                        of_subject
                            .iter()
                            .all(|p| context.holds_fn(p, file, function))
                    }) {
                        continue;
                    }
                    let shown = function
                        .name
                        .clone()
                        .unwrap_or_else(|| "<anonymous>".to_string());
                    out.push(Subject {
                        element: shown.clone(),
                        file: file.path.clone(),
                        line: function.line,
                        name: shown,
                        args: Vec::new(),
                        properties: Vec::new(),
                        // Its span, by which a host's key function answered it.
                        at: (function.start, function.end),
                    });
                }
            }
            _ => {
                if !of_file.iter().all(|p| context.holds(p, file, El::Module)) {
                    continue;
                }
                for call in file.facts.call_list.iter().filter(|c| {
                    context.kept(|| of_subject.iter().all(|p| context.holds_call(p, file, c)))
                }) {
                    // `getElementName(callNode)`: the declarations around it, else its kind.
                    let mut parts: Vec<&str> = Vec::new();
                    for frame in file.facts.rest.frames.iter().rev().filter(|f| {
                        f.start <= call.start
                            && call.end <= f.end
                            && !(f.start == call.start && f.end == call.end)
                    }) {
                        if let Some(name) = &frame.name {
                            parts.insert(0, name);
                        }
                        if frame.top {
                            break;
                        }
                    }
                    let element = if parts.is_empty() {
                        "CallExpression".to_string()
                    } else {
                        parts.join(".")
                    };
                    let args = call
                        .args
                        .iter()
                        .map(|a| file.facts.source[a.start as usize..a.end as usize].to_string())
                        .collect();
                    out.push(Subject {
                        element,
                        file: file.path.clone(),
                        line: call.line,
                        name: call.name(&file.facts.source),
                        args,
                        properties: Vec::new(),
                        at: (call.start, call.end),
                    });
                }
            }
        }
    }
    out
}

fn context_of<'p>(project: &'p Project, world: &'p crate::rest::World<'p>) -> Context<'p> {
    let primary_root = project.roots.first().map_or("", String::as_str);
    // `discoverIdentityRoot`: a `.git`, a workspace marker or a package.json that names workspaces,
    // else the nearest package.json, else the project's own folder; searched on the disk once per
    // world, where a request's checks and its test each made a context (finding 5691).
    let repo_root = world.identity_root_of(primary_root, || {
        Path::new(primary_root)
            .is_absolute()
            .then(|| crate::vacuity::identity_root(Path::new(primary_root)))
    });
    Context {
        world,
        project,
        repo_root,
        unanswered: Unanswered::default(),
    }
}

/// Reads, in parallel, what the rule's matchers match in each file its selection's path predicates
/// keep (`resideInFolder`, `resideInFile`, `havePathMatching`, `haveNameMatching`, `resolvers`'s
/// glob): the files the rule looks into, of a project [`crate::project::with_matchers`] made, read
/// before the rule is judged so the reads run side by side (finding 4542). Any other file a rule
/// looks into is read when it asks; none is read here that a predicate of the rule leaves out.
pub fn read_matched(rule: &Rule, project: &Project, world: &crate::rest::World) {
    /// Whether the predicate reads only the file's path.
    fn by_path(pred: &Pred) -> bool {
        match pred {
            Pred::InFolder(_) | Pred::InFile(_) | Pred::Discovered(_) => true,
            Pred::Rest(rest) => matches!(
                rest,
                crate::eval_rest::RestPred::PathMatching(_)
                    | crate::eval_rest::RestPred::ModuleName(_)
            ),
            Pred::Not(inner) => by_path(inner),
            Pred::Or(list) | Pred::And(list) => list.iter().all(by_path),
            _ => false,
        }
    }
    let context = context_of(project, world);
    let kept: Vec<&Pred> = rule.preds.iter().filter(|p| by_path(p)).collect();
    crate::pool::map(&project.files, |file| {
        if kept
            .iter()
            .all(|p| context.holds(p, file, crate::eval_rest::El::Module))
        {
            file.read_matched();
        }
    });
}

/// Whether the rule is refused when judged: it hands a structural condition to a `functions()`,
/// `calls()` or `jsxElements()` rule (finding 5560; [`crate::rest::World::thrown`]).
pub fn may_throw(rule: &Rule) -> bool {
    rule.conds
        .iter()
        .any(|c| matches!(c, Cond::Fn(crate::fn_eval::FnCond::Node(_)) | Cond::Node(_)))
}

/// Why the command line cannot give a rule's answer once its judgement set
/// [`crate::rest::World::thrown`]: eess-ts's own run throws there, and only a host throws what
/// eess-ts throws (finding 5606).
pub fn thrown_by_stock(thrown: &crate::rest::Thrown) -> String {
    if thrown.subject.is_some() {
        return format!(
            "the rule is refused ({}: {}), which `--fix` does not port (check and baseline report it as a rule file that could not be evaluated, finding 5560)",
            thrown.name, thrown.message
        );
    }
    format!(
        "eess-ts throws judging it here ({}: {}), which the command line does not report",
        thrown.name, thrown.message
    )
}

/// Why a rule this engine reads cannot be judged on this project after all: its answer turns on
/// a function the engine cannot run. Asked once the project is loaded, before `evaluate`.
pub fn cannot_judge(rule: &Rule, project: &Project, world: &crate::rest::World) -> Option<String> {
    cannot_judge_on(rule, project, world, None).or_else(|| waivers_unread(project))
}

/// Why the waivers of a file of the project are not read as eess-ts reads them, where one's are
/// not (finding 5862): its findings' verdicts turn on them.
fn waivers_unread(project: &Project) -> Option<String> {
    project.files.iter().find_map(|file| {
        let why = file.facts.waivers_unread.as_ref()?;
        Some(format!("{}: {why}", file.path))
    })
}

/// [`cannot_judge`], over the given classes only where a condition reads each class
/// (`noAnyProperties()`); `None`: every class of the project.
pub(crate) fn cannot_judge_on(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    classes: Option<&[(&crate::project::File, usize)]>,
) -> Option<String> {
    // An export this engine cannot tell unused, for a module handed on as a value (finding 3851).
    if needs_exports(rule)
        && let Some(reason) = crate::unused::undecided(project)
    {
        return Some(reason);
    }
    let context = context_of(project, world);
    // With a host's checker, a property the declared form does not tell is asked of it instead
    // ([`property_reads`]).
    if !rule.checker
        && rule
            .conds
            .iter()
            .any(|c| matches!(c, Cond::Rest(crate::eval_rest::RestCond::NoAnyProperties)))
    {
        let every: Vec<(&crate::project::File, usize)>;
        let classes = match classes {
            Some(given) => given,
            None => {
                every = project
                    .files
                    .iter()
                    .flat_map(|f| (0..f.facts.classes.len()).map(move |i| (f, i)))
                    .collect();
                &every
            }
        };
        if let Some(reason) = crate::eval_rest::any_undecided(&context, classes) {
            return Some(reason);
        }
    }
    if let Some(siblings) = &rule.siblings
        && siblings.pattern.is_some()
        && !project.files.is_empty()
        && crate::smells::misread_folders(&context, rule, &siblings.folders).is_empty()
        && let Err(reason) = crate::smells::detect(&context, rule, siblings)
    {
        return Some(reason);
    }
    if let Some(duplicates) = &rule.duplicates
        && !project.files.is_empty()
        && crate::smells::misread_folders(&context, rule, &duplicates.folders).is_empty()
    {
        match crate::smells::detect_duplicates(&context, rule, duplicates) {
            Err(reason) => return Some(reason),
            Ok((_, examined)) if examined.count > 0 && rule.expect_empty => return Some("expectEmpty() over function bodies that exist (the expired declaration is not ported for smells)".to_string()),
            Ok(_) => {}
        }
    }
    if let Some(reason) = crate::graphql::cannot_judge(rule, project) {
        return Some(reason);
    }
    crate::eval_rest::needs_a_function(&context, rule)
}

/// Judge the rule on exactly the subjects `only` names: every function among them, whatever the
/// rule's `functions()` options would leave out.
pub(crate) fn restrict(rule: &mut Rule, only: crate::elements_only::Only) {
    rule.fn_options = (true, true);
    rule.only = Some(only);
}

/// `condition.evaluate(elements, context)` of a rule [`restrict`]ed to those elements: what the
/// condition returns, before any filter and with no severity.
pub(crate) fn evaluate_only(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Vec<Violation> {
    let counted = std::cell::Cell::new(Counted::default());
    let found = judge(rule, project, world, unused, &counted);
    let frame = |file: &str, line: u32| {
        project
            .files
            .iter()
            .find(|f| f.path == file)
            .and_then(|f| eess_kernel::code_frame::code_frame(&f.facts.source, line))
    };
    found
        .into_iter()
        .map(|f| f.into_violation(rule, &frame))
        .collect()
}

/// `predicate.test(subject)`: whether every predicate the rule selects with holds of this subject.
pub(crate) fn test_on(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    file: &File,
    subject: &crate::elements_only::Tested,
) -> bool {
    tests_on(rule, project, world)(file, subject)
}

/// [`test_on`] of many subjects of one project: its context (the repository's root, found on the
/// disk) made once, not once per subject (finding 5647).
pub(crate) fn tests_on<'p>(
    rule: &'p Rule,
    project: &'p Project,
    world: &'p crate::rest::World<'p>,
) -> impl Fn(&File, &crate::elements_only::Tested) -> bool + 'p {
    use crate::elements_only::Tested;
    let context = context_of(project, world);
    move |file, subject| {
        rule.preds.iter().all(|p| match subject {
            Tested::El(el) => context.holds(p, file, *el),
            Tested::Function(i) => context.holds_fn(p, file, &file.functions()[*i]),
            Tested::Call(i) => context.holds_call(p, file, &file.facts.call_list[*i]),
        })
    }
}

/// One rule, run: `builder.violations()`.
pub struct Outcome {
    /// What the rule's exclusions and waivers left, stamped with its severity, with the evidence.
    pub receipt: CollectResult,
    /// The findings an `eess-exclude` comment waived.
    pub waived: Vec<Violation>,
    /// Whether the engine counted the rule's subjects: without, `examined` is the findings' count.
    pub counted: bool,
    /// A deferred warning's findings as collected, before its exclusions and severity: what
    /// `deferredWarningAdvice()` reads (`crate::deferred`); empty for any other rule.
    pub collected: Vec<Violation>,
}

/// A project's waiver directives: read when the project was, behind the TypeScript mask.
pub struct ProjectWaivers<'p> {
    pub project: &'p Project,
    pub index: &'p HashMap<&'p str, usize>,
    /// Files the findings name that the project did not load, read from the disk once, as this
    /// dialect reads a file (finding 2403).
    pub others: crate::reader::DiskWaivers,
}

impl WaiverSource for ProjectWaivers<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        match self.index.get(file) {
            Some(&i) => Waivers::Read(self.project.files[i].facts.waivers.clone()),
            None => self.others.waivers(file),
        }
    }

    /// The project's own files that hold a waiver, each by the path a finding names it by (ADR-028
    /// clause 2), whether or not a rule selects them: those its tsconfigs take in, not one that an
    /// import alone brought in (`Project::brought_in`), whose waivers are for the project that takes it
    /// in to answer for, and not a dependency's sources under `node_modules`, though a tsconfig names them.
    fn read_files(&mut self) -> eess_kernel::filters::ReadFiles {
        let own = self.project.files.iter().filter(|f| {
            !f.facts.waivers.exclusions.is_empty()
                && !f.path.split('/').any(|part| part == "node_modules")
                && !self.project.brought_in.contains(&f.path)
        });
        eess_kernel::filters::ReadFiles::Named(own.map(|f| f.path.clone()).collect())
    }
}

/// `emptyProjectAdvice(project)`: what a project that loaded no source file is told, by the path
/// of its tsconfig.
pub fn empty_project_advice(config_path: &str) -> String {
    format!(
        "the project loaded 0 source files ({config_path}), so no glob can match. Check that this tsconfig includes your sources — and if it delegates to project references (\"files\": [] with \"references\"), it loads none of them itself, so the rules need the tsconfig that holds your sources rather than this one"
    )
}

/// `builder.violations()`: judge, then the kernel's filters and the rule's severity.
pub fn evaluate(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    session: &mut Session,
) -> Outcome {
    filtered(rule, project, world, unused, session, true)
}

/// The rule's three terminals (`TerminalBuilder` of eess-ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    Check,
    Warn,
    Violations,
}

/// `builder.check({ format })`, `builder.warn({ format })` or `builder.violations()`: the rule judged
/// and filtered (the filters' notices written), then what the terminal writes, as eess-ts's own
/// `executeCheck`/`executeWarn` (`packages/ts/src/core/execute-rule.ts`) do outside an aggregating
/// caller: `check` stamps the findings `error`, writes them through `writeReport` and throws them;
/// `warn` stamps them `warn`, writes them as warnings and throws only the configuration findings,
/// which `.warn()` cannot soften. A baseline or a diff (`check({ baseline, diff })`) is not taken.
pub fn terminal(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    session: &mut Session,
    terminal: Terminal,
    format: eess_kernel::report::OutputFormat,
) -> Result<CollectResult, eess_kernel::report::RuleError> {
    let options = TerminalOptions {
        format,
        baseline: None,
        diff: None,
        aggregating: false,
    };
    terminal_with(rule, project, world, unused, session, terminal, &options).ended
}

/// What `.check(options)` and `.warn(options)` take, and whether a caller aggregates the run's report
/// (`callerAggregates()`: `eess-ts check` writes one report for every rule file).
pub struct TerminalOptions<'a> {
    pub format: eess_kernel::report::OutputFormat,
    pub baseline: Option<&'a eess_kernel::baseline::dialect::Baseline>,
    pub diff: Option<&'a eess_kernel::diff_aware::DiffFilter>,
    pub aggregating: bool,
}

/// What a terminal did: how it ended, how many findings it wrote (`violationsWritten()`), and
/// whether the engine counted the rule's subjects (a receipt is never made up from the findings).
/// `declined`: why the engine could not end it as eess does (nothing it did is answered).
/// `carrying`: its findings and writes carry half of a surrogate pair alone as stand-ins
/// (`eess_kernel::carried`, finding 5400), each to be written as `\udXXX` in the answer.
pub struct Terminated {
    pub ended: Result<CollectResult, eess_kernel::report::RuleError>,
    pub written: usize,
    pub counted: bool,
    pub declined: Option<String>,
    pub carrying: bool,
}

/// [`terminal`] with the check options: eess-ts's `executeCheck`/`executeWarn` whole. The baseline
/// and then the diff narrow what the filters kept, the diff's notice naming how many files changed
/// and since which branch; an aggregating caller's `check` writes nothing, and its `warn` writes
/// only what is not a configuration finding.
pub fn terminal_with(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    session: &mut Session,
    terminal: Terminal,
    options: &TerminalOptions,
) -> Terminated {
    let stamp = terminal == Terminal::Violations;
    let outcome = filtered(rule, project, world, unused, session, stamp);
    terminal_of(outcome, rule.because.clone(), session, terminal, options)
}

/// The terminal over a rule's [`Outcome`] (filtered, and stamped for `violations()`): what
/// `executeCheck`/`executeWarn` do with it, `reason` the rule's `because`.
pub(crate) fn terminal_of(
    outcome: Outcome,
    reason: Option<String>,
    session: &mut Session,
    terminal: Terminal,
    options: &TerminalOptions,
) -> Terminated {
    let counted = outcome.counted;
    let done = |ended| Terminated {
        ended,
        written: 0,
        counted,
        declined: None,
        carrying: false,
    };
    if terminal == Terminal::Violations {
        return done(Ok(outcome.receipt));
    }
    let mut stamped = outcome.receipt.violations;
    if let Some(baseline) = options.baseline {
        let (said, kept) = baseline.filter_new_said(stamped);
        // A finding of the baseline's own that quotes half of a surrogate pair alone (finding
        // 5360): eess writes it in a report, a thrown error and the host's object, as JavaScript
        // holds it. Carried as stand-ins (finding 5400): the JSON report writes each as
        // `JSON.stringify` does, and the answer as `\udXXX`, which the host's `JSON.parse` makes
        // the half again and Node writes out as U+FFFD.
        let found = if said.iter().any(|s| s.message.ill_formed().is_some()) {
            match carried_said(said, &kept, reason.as_deref(), session, options) {
                Ok(found) => {
                    session.carrying = true;
                    found
                }
                Err(why) => {
                    return Terminated {
                        declined: Some(why),
                        ..done(Ok(CollectResult::bare(Vec::new())))
                    };
                }
            }
        } else {
            said.into_iter().map(|s| s.finding).collect()
        };
        stamped = found.into_iter().chain(kept).collect();
    }
    let (ended, written) = terminal_of_stamped(stamped, reason, session, terminal, options);
    Terminated {
        written,
        carrying: session.carrying,
        ..done(ended)
    }
}

/// The baseline's own findings, each message carried as stand-ins (`eess_kernel::carried`,
/// finding 5400); `Err` (a decline by name) where a text the terminal writes already holds a
/// stand-in's character, which could not be told from one.
fn carried_said(
    said: Vec<eess_kernel::baseline::dialect::Said>,
    kept: &[Violation],
    reason: Option<&str>,
    session: &Session,
    options: &TerminalOptions,
) -> Result<Vec<Violation>, String> {
    use eess_kernel::carried::holds_stand_in;
    let declined = || {
        "eess-native cannot write a finding of the baseline that quotes half of a surrogate pair alone beside a text that holds a character of U+10D800 to U+10DFFF, which carries such a half (finding 5400)".to_string()
    };
    let holds = |v: &Violation| serde_json::to_string(v).map_or(true, |t| holds_stand_in(&t));
    let elsewhere = kept.iter().any(holds)
        || said.iter().any(|s| holds(&s.finding))
        || reason.is_some_and(holds_stand_in)
        || options.diff.is_some_and(|d| holds_stand_in(&d.base_branch))
        || session
            .comment_suppressions()
            .iter()
            .any(|s| holds_stand_in(&s.rule_id) || holds_stand_in(&s.file))
        || session
            .edge_coverage()
            .iter()
            .any(|c| holds_stand_in(&c.rule))
        || holds_stand_in(&session.stdout)
        || holds_stand_in(&session.stderr);
    if elsewhere {
        return Err(declined());
    }
    said.into_iter()
        .map(|s| {
            let message = s.message.carried().ok_or_else(declined)?;
            Ok(Violation {
                message,
                ..s.finding
            })
        })
        .collect()
}

/// [`terminal_of`] after the baseline: the diff, then what the terminal writes and throws.
fn terminal_of_stamped(
    mut stamped: Vec<Violation>,
    reason: Option<String>,
    session: &mut Session,
    terminal: Terminal,
    options: &TerminalOptions,
) -> (Result<CollectResult, eess_kernel::report::RuleError>, usize) {
    use eess_kernel::report::RuleError;
    let done = |ended, written| (ended, written);
    if let Some(diff) = options.diff {
        let before = stamped.len();
        stamped = diff.filter_to_changed(stamped);
        if let Some(notice) = session.active_notice(
            before - stamped.len(),
            Some(diff.size()),
            Some(&diff.base_branch),
        ) {
            session.write_stderr(&notice);
        }
    }
    if stamped.is_empty() {
        return done(Ok(CollectResult::bare(stamped)), 0);
    }
    if terminal == Terminal::Check {
        stamp_severity(&mut stamped, Severity::Error);
        let mut written = 0;
        if !options.aggregating {
            written = stamped.len();
            eess_kernel::report::write_report(
                session,
                &stamped,
                options.format,
                reason.as_deref(),
                &[],
            );
        }
        return done(
            Err(RuleError {
                violations: stamped,
                reason,
                evidence: None,
            }),
            written,
        );
    }
    stamp_severity(&mut stamped, Severity::Warn);
    let advisory: Vec<Violation> = if options.aggregating {
        stamped
            .iter()
            .filter(|v| !v.bypass_filters)
            .cloned()
            .collect()
    } else {
        stamped.clone()
    };
    eess_kernel::terminal::write_warnings(
        session,
        &advisory,
        reason.as_deref(),
        options.format,
        None,
    );
    let configuration: Vec<Violation> = stamped.into_iter().filter(|v| v.bypass_filters).collect();
    let written = advisory.len();
    if configuration.is_empty() {
        return done(Ok(CollectResult::bare(Vec::new())), written);
    }
    done(
        Err(RuleError {
            violations: configuration,
            reason,
            evidence: None,
        }),
        written,
    )
}

/// What `collectWithAssertionGuard()` gives eess-ts's terminals: the rule judged, before any
/// filter, exclusion or severity, with the receipt's evidence (finding 0301). A host's terminal
/// applies its own filters to it, so what it writes is its own. `None` where this engine counts no
/// subjects for the rule: a receipt is never made up from the findings (ADR-025 clause 4).
pub fn collected(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    session: &mut Session,
) -> Option<CollectResult> {
    let counted = std::cell::Cell::new(Counted::default());
    use std::sync::atomic::Ordering::Relaxed;
    world.broad_asked.store(false, Relaxed);
    let found = judge(rule, project, world, unused, &counted);
    if world.broad_asked.swap(false, Relaxed) {
        for broad in &rule.broad {
            if !broad.warned.swap(true, Relaxed) {
                session.write_stderr(&broad.warning);
            }
        }
    }
    let index: HashMap<&str, usize> = project
        .files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.path.as_str(), i))
        .collect();
    let frame = |file: &str, line: u32| match index.get(file) {
        Some(&i) => eess_kernel::code_frame::code_frame(&project.files[i].facts.source, line),
        None => crate::reader::source_text(file)
            .ok()
            .and_then(|text| eess_kernel::code_frame::code_frame(&text, line)),
    };
    let violations: Vec<Violation> = found
        .into_iter()
        .flat_map(|f| hosted_or(f, rule, &frame))
        .collect();
    let counted = counted.take();
    counted.examined?;
    let evidence = looked::evidence(rule, counted, &context_of(project, world), &session.cwd);
    Some(CollectResult::new(violations, evidence))
}

/// The rule judged for a query, as eess-ts reads `subjects()`, `select()` and `examinedUnits()`:
/// its selection, with no dead-selector or dead-discovery gate before it (those are the rule
/// run's, `terminal-execution.ts`), so every read that decides the selection is asked first
/// (finding 5852).
pub(crate) fn for_query(rule: &mut Rule) {
    rule.queried = true;
}

/// Whether the rule holds a condition only a host can evaluate ([`crate::host_view`]).
/// A rule read for its selection alone (`subjects()`, `select()`): its predicates, a predicate
/// written after `.should()` among them, as eess-ts's `filterElements()` reads them; its conditions
/// and the assertion gate are not run, but for the stand-in a selection with a hand-written
/// predicate is judged with (`host_view::SUBJECTS`).
pub(crate) fn selection_only(rule: &mut Rule) {
    rule.misplaced.clear();
    rule.conds
        .retain(|c| matches!(c, Cond::Host { id, .. } if *id == crate::host_view::SUBJECTS));
}

/// Whether the rule asserts anything: a condition, or a rule judged whole.
pub fn has_conditions(rule: &Rule) -> bool {
    !rule.conds.is_empty()
        || rule.whole.is_some()
        || rule.siblings.is_some()
        || rule.duplicates.is_some()
        || rule.cross.is_some()
        || matches!(rule.graphql, Some(crate::graphql::Family::Schema(_)))
}

pub fn needs_host(rule: &Rule) -> bool {
    let keyed = rule.cross.as_ref().is_some_and(|cross| {
        cross.sides.iter().any(|(_, s)| {
            matches!(
                s,
                crate::cross_project::Source::Selection(_, crate::cross_project::KeyFn::Host(_))
            )
        })
    });
    keyed
        || rule.conds.iter().any(|c| {
            matches!(
                c,
                Cond::Host { .. }
                    | Cond::Call(crate::calls::CallCond::HostContaining { .. }, _)
                    | Cond::Rest(crate::eval_rest::RestCond::HostContain { .. })
            )
        })
        || !host_preds(rule).is_empty()
        || !typed_conds(rule).is_empty()
        || !element_reads(rule).is_empty()
        // `noAnyProperties()` asks a host's checker what a declared property does not tell.
        || (rule.checker
            && rule
                .conds
                .iter()
                .any(|c| matches!(c, Cond::Rest(crate::eval_rest::RestCond::NoAnyProperties))))
        || !crate::type_reads::preds(&rule.preds).is_empty()
        || matches!(
            &rule.whole,
            Some(crate::eval_rest::Whole::CrossLayer {
                mapping: crate::eval_rest::Mapping::Host(_),
                ..
            }) | Some(crate::eval_rest::Whole::CrossLayer {
                cond: crate::eval_rest::PairCond::Host { .. }
                    | crate::eval_rest::PairCond::ConsistentExports { .. },
                ..
            })
        )
}

/// The rule's conditions that read types: each asks the host's TypeScript checker for the types
/// of the functions it judges (decision 4344, [`crate::type_reads`]).
pub(crate) fn typed_conds(rule: &Rule) -> Vec<&crate::type_reads::TypedCond> {
    rule.conds
        .iter()
        .filter_map(|c| match c {
            Cond::Fn(crate::fn_eval::FnCond::Typed(t)) => Some(t),
            _ => None,
        })
        .collect()
}

/// What the host's checker answered for the type read numbered `id`, a condition's or a
/// predicate's. `Err` when the rule has no such read waiting.
pub fn set_typed(rule: &Rule, id: u64, answers: crate::type_reads::Answers) -> Result<(), String> {
    typed_conds(rule)
        .into_iter()
        .map(|t| &t.read)
        .chain(
            crate::type_reads::preds(&rule.preds)
                .into_iter()
                .map(|t| &t.read),
        )
        .find(|r| r.id == id && !r.answered())
        .ok_or("the host answered a type read the rule does not wait on")?
        .set(answers)
}

/// The reads of TypeScript's checker the rule's `classes()` and `types()` predicates and
/// conditions judge with ([`crate::element_reads`]): the predicates' first, wherever they stand in
/// its selection, then the conditions'.
pub(crate) fn element_reads(rule: &Rule) -> Vec<&crate::element_reads::ElementRead> {
    fn walk<'r>(p: &'r Pred, out: &mut Vec<&'r crate::element_reads::ElementRead>) {
        match p {
            Pred::Rest(rest) => out.extend(rest.element_read()),
            Pred::Not(inner) => walk(inner, out),
            Pred::Or(list) | Pred::And(list) => list.iter().for_each(|q| walk(q, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    rule.preds.iter().for_each(|p| walk(p, &mut out));
    out.extend(rule.conds.iter().filter_map(|c| match c {
        Cond::Rest(rest) => rest.element_read(),
        _ => None,
    }));
    out
}

/// Numbers the rule's reads of `classes()` and `types()` for the host, or declines the rule by the
/// first one's method where no host's checker answers them: eess-ts reads these through the
/// checker, and the declared text is not what it reads (finding 4682).
fn number_element_reads(rule: &Rule, registry: &mut Registry) -> Result<(), String> {
    for read in element_reads(rule) {
        if !registry.functions.checker {
            return Err(read.decline());
        }
        read.number(registry.functions.types);
        registry.functions.types += 1;
    }
    Ok(())
}

/// What the host's checker answered for the read of `classes()` or `types()` numbered `id`.
/// `Err` when the rule has no such read waiting.
pub fn set_element_read(
    rule: &Rule,
    id: u64,
    answers: crate::element_reads::Answers,
) -> Result<(), String> {
    element_reads(rule)
        .into_iter()
        .find(|r| r.id() == id && !r.answered())
        .ok_or("the host answered a type read the rule does not wait on")?
        .set(answers)
}

/// A marker in the findings' place: what the host is asked before the rule is judged.
pub(crate) fn host_mark(rule: &Rule, message: Value) -> Finding {
    host_mark_text(rule, message.to_string())
}

/// [`host_mark`] of a marker already written as its text.
pub(crate) fn host_mark_text(rule: &Rule, message: String) -> Finding {
    Finding {
        rule: rule.sentence.clone(),
        rule_id: rule.id.clone(),
        severity: "error",
        element: crate::host_view::HOST_MARK.to_string(),
        file: String::new(),
        line: 0,
        kind: "violation",
        message,
        because: None,
        suggestion: None,
        docs: None,
        code_frame: None,
        measured: None,
        related_files: None,
        identity: None,
        framed: false,
        keys: None,
    }
}

/// What the host's key function answered for the side's key numbered `id`. `Err` when the rule
/// has no such key waiting.
pub fn set_keyed(rule: &Rule, id: u64, kept: crate::host_view::Keys) -> Result<(), String> {
    use crate::cross_project::{KeyFn, Source};
    // A cross-layer `haveConsistentExports`' extractor, each file's symbols.
    if let Some(crate::eval_rest::Whole::CrossLayer {
        cond: crate::eval_rest::PairCond::ConsistentExports { left, right },
        ..
    }) = &rule.whole
        && let Some(key) = [left, right]
            .into_iter()
            .find(|k| k.id == id && !k.answered())
    {
        return key.set(kept);
    }
    rule.cross
        .as_ref()
        .and_then(|cross| {
            cross.sides.iter().find_map(|(_, source)| match source {
                Source::Selection(_, KeyFn::Host(host)) if host.id == id && !host.answered() => {
                    Some(host)
                }
                _ => None,
            })
        })
        .ok_or("the host answered a key function the rule does not wait on")?
        .set(kept)
}

/// The pairs a cross-layer rule's `mapping(fn)` kept, as the host answered its `pairs` marker.
pub fn set_paired(
    rule: &Rule,
    id: u64,
    kept: std::collections::HashSet<(String, String)>,
) -> Result<(), String> {
    match &rule.whole {
        Some(crate::eval_rest::Whole::CrossLayer {
            mapping: crate::eval_rest::Mapping::Host(host),
            ..
        }) if host.id == id && !host.answered() => host.set(kept),
        _ => Err("the host answered a mapping the rule does not wait on".to_string()),
    }
}

/// A hand-written matcher's marker: every candidate node under the selected calls' arguments, or
/// why the native view has none to give.
fn host_match_candidates(
    m: &crate::host_view::HostMatcher,
    selected_calls: &[(&File, Vec<&crate::calls::CallFact>)],
) -> String {
    let mut marker = crate::host_view::NodeMarker::new("match", m.id);
    for (file, calls) in selected_calls {
        let tree = match crate::ts_kinds::file_tree(&file.path, &file.facts.source) {
            Ok(tree) => tree,
            Err(reason) => {
                return serde_json::json!({ "match": m.id, "declined": crate::host_view::not_viewed(&file.path, &reason) }).to_string();
            }
        };
        let mut seen: HashSet<usize> = HashSet::new();
        let mut nodes: Vec<usize> = Vec::new();
        for call in calls {
            for a in &call.args {
                let Some((inner, own)) =
                    crate::host_view::candidates(&tree, &m.kinds, a.start, a.end)
                else {
                    return serde_json::json!({ "match": m.id, "declined": format!("{}: an argument at byte {} has no node in the walk", file.path, a.start) }).to_string();
                };
                nodes.extend(inner.into_iter().chain(own).filter(|&i| seen.insert(i)));
            }
        }
        marker.file(&file.path, nodes);
    }
    marker.written()
}

/// The class and module body conditions whose matcher written by hand the host has not answered,
/// each with how much it reads: [`Reach::Class`] with whether `'all-code'` (the not-contain), or
/// [`Reach::Module`] (the whole file, finding 4790).
fn host_searches(rule: &Rule) -> Vec<(&crate::host_view::HostSearch, Reach)> {
    rule.conds
        .iter()
        .filter_map(|c| match c {
            Cond::Rest(crate::eval_rest::RestCond::HostContain {
                search,
                negated,
                module,
                ..
            }) if !search.answered() => Some((
                search,
                if *module {
                    Reach::Module
                } else {
                    Reach::Class(*negated)
                },
            )),
            _ => None,
        })
        .collect()
}

/// How much of an element a body search with a matcher written by hand reads.
#[derive(Clone, Copy)]
enum Reach {
    /// A class's code; `true`: all of it (`'all-code'`), `false`: its members' code.
    Class(bool),
    /// A module's whole file.
    Module,
}

/// The marker a class body condition's matcher written by hand is asked with: every candidate
/// node of the selected classes (`{"match": id, …}` for `matches`, `{"trivia": id, …}` for
/// `matchedTriviaPositions`), or why the classes cannot be searched as eess-ts searches them.
fn host_search_candidates(
    search: &crate::host_view::HostSearch,
    reach: Reach,
    selected: &[(&File, Vec<usize>)],
) -> String {
    let key = if search.trivia { "trivia" } else { "match" };
    let mut marker = crate::host_view::NodeMarker::new(key, search.id);
    for (file, picks) in selected {
        let Some(tree) = crate::match_identity::walk(&file.path, &file.facts.source) else {
            return serde_json::json!({ key: search.id, "declined": crate::host_view::unwalked(&file.path, &file.facts.source) }).to_string();
        };
        let all_code = match reach {
            Reach::Module => {
                marker.file(&file.path, search.module_candidates(&tree));
                continue;
            }
            Reach::Class(all_code) => all_code,
        };
        let classes: Vec<&crate::rest::ClassExtra> = picks
            .iter()
            .filter_map(|&k| file.facts.classes.get(k).map(|c| &c.extra))
            .collect();
        match search.candidates(&tree, &classes, all_code) {
            Ok(nodes) => marker.file(&file.path, nodes),
            Err(reason) => {
                return serde_json::json!({ key: search.id, "declined": format!("{}: {reason}", file.path) }).to_string();
            }
        }
    }
    marker.written()
}

/// What the host's `matchedTriviaPositions` answered for the class matcher numbered `id`: by
/// file and node, the comments' byte positions. `Err` when the rule has no such matcher waiting.
pub fn set_trivia(rule: &Rule, id: u64, kept: crate::host_view::Positions) -> Result<(), String> {
    host_searches(rule)
        .into_iter()
        .find(|(s, _)| s.id == id && s.trivia)
        .ok_or("the host answered a matcher the rule does not wait on")?
        .0
        .set_positions(kept)
}

/// What the host's `matches` answered for the matcher numbered `id`: by file, the nodes it holds
/// for. `Err` when the rule has no such matcher waiting.
pub fn set_matched(
    rule: &Rule,
    id: u64,
    kept: HashMap<String, HashSet<usize>>,
) -> Result<(), String> {
    if let Some((search, _)) = host_searches(rule)
        .into_iter()
        .find(|(s, _)| s.id == id && !s.trivia)
    {
        return search.set_matched(kept);
    }
    let m = rule
        .conds
        .iter()
        .find_map(|c| match c {
            Cond::Call(crate::calls::CallCond::HostContaining { matcher, .. }, _)
                if matcher.id == id && !matcher.answered() =>
            {
                Some(matcher)
            }
            _ => None,
        })
        .ok_or("the host answered a matcher the rule does not wait on")?;
    m.set(kept)
}

/// The rule's predicates the host answers, wherever they stand in its selection.
/// The read of TypeScript's checker a predicate over a type holds by alone while it is unanswered
/// (finding 5815): a type's predicate itself, or one anywhere under a `not(…)`, which holds while
/// it waits ([`first_waiting`]); `None` where the predicate's parts are read one by one.
fn waiting_element_read(pred: &Pred) -> Option<&crate::element_reads::ElementRead> {
    fn within(p: &Pred) -> Option<&crate::element_reads::ElementRead> {
        match p {
            Pred::Rest(rest) => rest.element_read().filter(|r| !r.answered()),
            Pred::Not(inner) => within(inner),
            Pred::Or(list) | Pred::And(list) => list.iter().find_map(within),
            _ => None,
        }
    }
    match pred {
        Pred::Rest(_) | Pred::Not(_) => within(pred),
        _ => None,
    }
}

/// The rule's first read of TypeScript's checker not answered yet, by its kind and name: its
/// predicates' (functions', then classes' and types'), then its conditions'.
pub(crate) fn unanswered_read(rule: &Rule) -> Option<String> {
    let predicate = crate::type_reads::preds(&rule.preds)
        .into_iter()
        .find(|t| !t.read.answered())
        .map(|t| type_read("predicate", &t.name));
    let element = || {
        element_reads(rule)
            .into_iter()
            .find(|r| !r.answered())
            .map(|r| type_read(r.kind(), r.method()))
    };
    let condition = || {
        typed_conds(rule)
            .into_iter()
            .find(|t| !t.read.answered())
            .map(|t| type_read("condition", &t.describe()))
    };
    // `noAnyProperties()`'s property types, asked where the declared form does not tell
    // ([`property_reads`]).
    let properties =
        || waits_on_property_types(rule).then(|| type_read("condition", "noAnyProperties"));
    predicate
        .or_else(element)
        .or_else(condition)
        .or_else(properties)
}

/// A read of TypeScript's checker not answered yet, as a query's decline names it: its kind and
/// name (finding 5815).
fn type_read(kind: &str, name: &str) -> String {
    format!("{kind} `{name}`, a type read TypeScript's checker has not answered")
}

/// The read the rule's judgement stops for, unanswered, before it counts what it examined: a read
/// of TypeScript's checker (finding 5815) or a predicate written by hand (finding 5851), named as
/// a query's decline names it. `None` where every read is answered or the judgement stops for
/// none (a later predicate drops every candidate either way).
pub(crate) fn unanswered_stop(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Option<String> {
    /// A hand-written predicate's marker, by its number (`judge::host_order::next_asked`).
    #[derive(serde::Deserialize)]
    struct Tested {
        test: u64,
    }
    let typed = unanswered_read(rule);
    let pending: Vec<&HostPred> = host_preds(rule).into_iter().filter(|h| h.waits()).collect();
    if typed.is_none() && pending.is_empty() {
        return None;
    }
    host_calls(rule, project, world, unused)
        .iter()
        .find_map(|marker| match crate::host_view::marker_kind(marker)? {
            "types" | "reads" | "props" => typed.clone(),
            "test" => {
                let id = serde_json::from_str::<Tested>(marker).ok()?.test;
                pending.iter().find(|h| h.id == id).map(|h| h.named())
            }
            _ => None,
        })
}

/// A query's decline where its answer would turn on `read`, not answered yet (``predicate
/// `haveReturnType`, a type read TypeScript's checker has not answered``; findings 5815, 5851):
/// the host asks a rule's reads first (`serve`'s stand-in condition), and an engine never counts on
/// one unanswered.
pub(crate) fn unanswered_decline(query: &str, read: &str) -> String {
    format!("{query}() turns on {read}: it is asked before the query, never counted as holding")
}

/// A read a predicate waits on while it is unanswered: one written by hand, or a read of
/// TypeScript's checker of a class's or a type's.
enum Waiting<'p> {
    Host(&'p HostPred),
    Read(&'p crate::element_reads::ElementRead),
}

impl Waiting<'_> {
    /// As a query's decline names it ([`Unanswered`]).
    fn named(&self) -> String {
        match self {
            Waiting::Host(host) => host.named(),
            Waiting::Read(read) => type_read(read.kind(), read.method()),
        }
    }
}

/// The first read a predicate holds that is not answered yet, one written by hand or a type's: while
/// it waits, every subject is its candidate, under `not(…)` too, so the host is asked of each
/// subject the rest of the selection keeps (finding 4683). `None` where none waits.
fn first_waiting(pred: &Pred) -> Option<Waiting<'_>> {
    match pred {
        Pred::Host(host) => host.waits().then_some(Waiting::Host(host)),
        Pred::Rest(rest) => rest
            .element_read()
            .filter(|r| !r.answered())
            .map(Waiting::Read),
        Pred::Not(inner) => first_waiting(inner),
        Pred::Or(list) | Pred::And(list) => list.iter().find_map(first_waiting),
        _ => None,
    }
}

fn host_preds(rule: &Rule) -> Vec<&HostPred> {
    fn walk<'r>(p: &'r Pred, out: &mut Vec<&'r HostPred>) {
        match p {
            Pred::Host(h) => out.push(h),
            Pred::Not(inner) => walk(inner, out),
            Pred::Or(list) | Pred::And(list) => list.iter().for_each(|q| walk(q, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    rule.preds.iter().for_each(|p| walk(p, &mut out));
    out
}

/// What the host's `test` answered for the predicate numbered `id`, of the subjects its asking
/// that waits was asked of: the functions it holds for, by file and span. `Err` when the rule has
/// no such predicate or none of its askings waits.
pub fn set_tested(
    rule: &Rule,
    id: u64,
    kept: crate::host_view::Kept,
    undecided: crate::host_view::Causes,
) -> Result<(), String> {
    let pred = host_preds(rule)
        .into_iter()
        .find(|h| h.id == id && h.waits())
        .ok_or("the host answered a predicate the rule does not wait on")?;
    let asking = pred.last();
    asking
        .kept
        .set(kept)
        .map_err(|_| "a predicate answered twice".to_string())?;
    asking
        .undecided
        .set(undecided)
        .map_err(|_| "a predicate answered twice".to_string())
}

/// A predicate of the rule over one subject, in ADR-021's three values (the kernel's
/// `membership`): a predicate written by hand by what its host answered, every other by
/// `holds`.
struct Tri<'a> {
    pred: &'a Pred,
    holds: &'a dyn Fn(&Pred) -> bool,
    path: &'a str,
    key: (u32, u32),
}

impl Tri<'_> {
    fn of<'b>(&'b self, pred: &'b Pred) -> Tri<'b> {
        Tri {
            pred,
            holds: self.holds,
            path: self.path,
            key: self.key,
        }
    }
    fn combined(
        &self,
        list: &[Pred],
        op: eess_kernel::undecided::Op,
    ) -> Vec<eess_kernel::undecided::Undecided> {
        let parts: Vec<Tri<'_>> = list.iter().map(|p| self.of(p)).collect();
        let dyns: Vec<&dyn eess_kernel::undecided::Predicate<()>> = parts
            .iter()
            .map(|p| p as &dyn eess_kernel::undecided::Predicate<()>)
            .collect();
        match eess_kernel::undecided::membership(&dyns, op, &()) {
            eess_kernel::undecided::Membership::Undecided(causes) => causes,
            _ => Vec::new(),
        }
    }
}

impl eess_kernel::undecided::Predicate<()> for Tri<'_> {
    fn test(&self, _: &()) -> bool {
        match self.pred {
            Pred::Host(host) => host.kept(self.path, self.key),
            Pred::Not(inner) => !self.of(inner).test(&()),
            Pred::And(list) => list.iter().all(|p| self.of(p).test(&())),
            Pred::Or(list) => list.iter().any(|p| self.of(p).test(&())),
            other => (self.holds)(other),
        }
    }
    fn undecided(&self, _: &()) -> Vec<eess_kernel::undecided::Undecided> {
        use eess_kernel::undecided::Op;
        match self.pred {
            Pred::Host(host) => host
                .causes(self.path, self.key)
                .cloned()
                .unwrap_or_default(),
            Pred::Not(inner) => self.combined(std::slice::from_ref(inner.as_ref()), Op::All),
            Pred::And(list) => self.combined(list, Op::All),
            Pred::Or(list) => self.combined(list, Op::Any),
            _ => Vec::new(),
        }
    }
}

/// The marker that asks the host's checker for the property types of the selected classes whose
/// declared properties do not tell `noAnyProperties()` whether they are `any`
/// (`{"props": 0, "elements": [{"file", "class"}…]}`); `None` when none is waiting.
fn property_reads(
    rule: &Rule,
    context: &Context,
    selected: &[(&File, Vec<usize>)],
) -> Option<Value> {
    if !waits_on_property_types(rule) {
        return None;
    }
    // Each with the spans of its property declarations, which the host's checker types (finding
    // 5983); one sent with none, the host declines by name.
    let elements: Vec<Value> = selected
        .iter()
        .flat_map(|(file, picks)| {
            picks
                .iter()
                .filter(|&&k| crate::eval_rest::properties_undecided(context, file, k))
                .map(|&k| {
                    let mut e = crate::host_view::element(file, Some(k));
                    if let Ok(spans) = crate::class_params::property_spans(file, k) {
                        e["props"] = spans;
                    }
                    e
                })
        })
        .collect();
    if elements.is_empty() {
        let _ = rule.property_types.set(HashMap::new());
        return None;
    }
    Some(serde_json::json!({ "props": 0, "elements": elements }))
}

/// Whether the rule waits on `noAnyProperties()`'s property types from a host's checker.
pub(crate) fn waits_on_property_types(rule: &Rule) -> bool {
    rule.checker
        && rule.property_types.get().is_none()
        && rule
            .conds
            .iter()
            .any(|c| matches!(c, Cond::Rest(crate::eval_rest::RestCond::NoAnyProperties)))
}

/// What the host's checker answered for the property types the rule waits on ([`property_reads`]).
pub fn set_property_types(
    rule: &Rule,
    answers: HashMap<(String, usize), Vec<String>>,
) -> Result<(), String> {
    rule.property_types
        .set(answers)
        .map_err(|_| "the host answered property types twice".to_string())
}

/// eess-ts's `TS_RULE` (`undecided-door.ts`): its rule, and its `subjects()`, refuse a subject no
/// predicate could judge.
pub(crate) const TS_RULE: eess_kernel::undecided::Door<'static> = eess_kernel::undecided::Door {
    name: "an eess-ts rule",
    remedy: "or use a predicate that can judge every subject: eess-ts rules refuse an undecided subject rather than report it (ADR-021)",
};

/// `TS_SELECT` (`undecided-door.ts`): `select()` refuses one too.
pub(crate) const TS_SELECT: eess_kernel::undecided::Door<'static> = eess_kernel::undecided::Door {
    name: "select()",
    remedy: TS_RULE.remedy,
};

/// The answer to a request whose selection a predicate written by hand could not judge (the
/// marker [`judge`] leaves, `{"undecided": [cause…]}`): eess-ts's door refusing it, as the
/// `ArchConfigError` the host throws (`{"configError": {"subject", "message"}}`); `None` when no
/// marker says so. `select` names `select()`'s door, else the rule's. As `refuseUndecided` reads
/// its first cause (`const [first] = undecided`, finding 5711): one that is `null` throws the
/// `TypeError` of reading its `element`; one `undefined` refuses nothing, and the rule's undecided
/// subjects are left out ([`HostPred::dropped`]).
pub fn refusal(rule: &Rule, calls: &[String], select: bool) -> Option<Value> {
    let causes: Vec<eess_kernel::undecided::Undecided> = calls.iter().find_map(|c| {
        let v: Value = serde_json::from_str(c).ok()?;
        let list = v.get("undecided")?.as_array()?;
        Some(
            list.iter()
                .filter_map(|u| {
                    Some(eess_kernel::undecided::Undecided {
                        file: u["file"].as_str()?.to_string(),
                        line: u32::try_from(u["line"].as_u64()?).ok()?,
                        element: u["element"].as_str()?.to_string(),
                        message: u["message"].as_str()?.to_string(),
                        advice: None,
                    })
                })
                .collect(),
        )
    })?;
    if let Some(kind) = causes.first().and_then(crate::host_view::absent_cause) {
        if kind == "undefined" {
            for h in host_preds(rule) {
                h.dropped.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            return None;
        }
        return Some(serde_json::json!({
            "judged": true,
            "thrown": { "name": "TypeError", "message": format!("Cannot read properties of {kind} (reading 'element')") },
        }));
    }
    // `${first.element}: ${first.message}` of a member whose template literal throws (finding 5737).
    if let Some((name, message)) = causes.first().and_then(crate::host_view::thrown_writing) {
        return Some(serde_json::json!({
            "judged": true,
            "thrown": { "name": name, "message": message },
        }));
    }
    let door = if select { TS_SELECT } else { TS_RULE };
    let refused = eess_kernel::undecided::refuse_undecided(&causes, door).err()?;
    Some(serde_json::json!({
        "judged": true,
        "configError": { "subject": refused.subject, "message": refused.message },
    }))
}

/// Whether the selection's door refused nothing although a subject was undecided
/// ([`HostPred::dropped`]).
pub fn dropped(rule: &Rule) -> bool {
    host_preds(rule)
        .iter()
        .any(|h| h.dropped.load(std::sync::atomic::Ordering::Relaxed))
}

/// `matchingElements`' causes over the subjects the selection kept (each subject's file, its key
/// as the host's answers hold it, and how the rule's other predicates judge it): what the
/// selection's predicates could not judge, in the subjects' order (ADR-021). Empty when no
/// predicate written by hand declared `undecided` for one.
fn refused_undecided<'s>(
    rule: &Rule,
    subjects: impl Iterator<Item = (&'s str, (u32, u32), Box<dyn Fn(&Pred) -> bool + 's>)>,
) -> Vec<eess_kernel::undecided::Undecided> {
    let undecided = host_preds(rule).iter().any(|h| {
        !h.dropped.load(std::sync::atomic::Ordering::Relaxed)
            && h.askings()
                .any(|a| a.undecided.get().is_some_and(|u| !u.is_empty()))
    });
    if !undecided {
        return Vec::new();
    }
    let mut causes = Vec::new();
    for (path, key, holds) in subjects {
        let parts: Vec<Tri<'_>> = rule
            .preds
            .iter()
            .map(|pred| Tri {
                pred,
                holds: holds.as_ref(),
                path,
                key,
            })
            .collect();
        let dyns: Vec<&dyn eess_kernel::undecided::Predicate<()>> = parts
            .iter()
            .map(|p| p as &dyn eess_kernel::undecided::Predicate<()>)
            .collect();
        if let eess_kernel::undecided::Membership::Undecided(found) =
            eess_kernel::undecided::membership(&dyns, eess_kernel::undecided::Op::All, &())
        {
            causes.extend(found);
        }
    }
    causes
}

/// The calls the rule's hand-written conditions make: the rule judged, each host marker's message.
pub fn host_calls(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
) -> Vec<String> {
    let counted = std::cell::Cell::new(Counted::default());
    let found = judge(rule, project, world, unused, &counted);
    world
        .broad_asked
        .store(false, std::sync::atomic::Ordering::Relaxed);
    found
        .into_iter()
        .filter(|f| f.element == crate::host_view::HOST_MARK)
        .map(|f| f.message)
        .collect()
}

/// A finding as a violation; a host marker as what the host answered for it. A marker the host
/// was not asked about (a rule judged with no host: never by `serve`, which declines it) stands
/// as a configuration finding that says so, never as nothing.
fn hosted_or(
    f: Finding,
    rule: &Rule,
    frame: &dyn Fn(&str, u32) -> Option<String>,
) -> Vec<Violation> {
    if f.element != crate::host_view::HOST_MARK {
        return vec![f.into_violation(rule, frame)];
    }
    if let Some(found) = rule.hosted.get().and_then(|h| h.get(&f.message)) {
        return found.clone();
    }
    let message = format!(
        "a condition written as a function was not evaluated: no host answered it. {}",
        eess_kernel::violation::UNSUPPRESSABLE
    );
    vec![
        Finding {
            element: rule.sentence.clone(),
            file: String::new(),
            line: 0,
            kind: "configuration",
            suggestion: Some(message.clone()),
            message,
            ..f
        }
        .into_violation(rule, frame),
    ]
}

/// Judge, then the kernel's filters, and (`stamp`) the rule's severity and a deferred warning's
/// escalation, as `violations()` gives them.
fn filtered(
    rule: &Rule,
    project: &Project,
    world: &crate::rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    session: &mut Session,
    stamp: bool,
) -> Outcome {
    let counted = std::cell::Cell::new(Counted::default());
    use std::sync::atomic::Ordering::Relaxed;
    world.broad_asked.store(false, Relaxed);
    let covered = |world: &crate::rest::World| {
        std::mem::take(
            &mut *world
                .coverage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    };
    covered(world);
    let found = judge(rule, project, world, unused, &counted);
    // What the dependency conditions tested of their edges (`recordEdgeCoverage`), recorded in the
    // run as each evaluation records it.
    for c in covered(world) {
        session.record_edge_coverage(&c.rule, c.subjects, c.edges, c.reason);
    }
    // An `expression()` matcher asked during the judgement warns, once per matcher, before any
    // filter writes its notices.
    if world.broad_asked.swap(false, Relaxed) {
        for broad in &rule.broad {
            if !broad.warned.swap(true, Relaxed) {
                session.write_stderr(&broad.warning);
            }
        }
    }
    let index: HashMap<&str, usize> = project
        .files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.path.as_str(), i))
        .collect();
    // The source around a finding's line, from the text the project was read from.
    let frame = |file: &str, line: u32| match index.get(file) {
        Some(&i) => eess_kernel::code_frame::code_frame(&project.files[i].facts.source, line),
        None => crate::reader::source_text(file)
            .ok()
            .and_then(|text| eess_kernel::code_frame::code_frame(&text, line)),
    };
    let violations: Vec<Violation> = found
        .into_iter()
        .flat_map(|f| hosted_or(f, rule, &frame))
        .collect();
    let named = rule.id != NO_ID;
    let filtering = Filtering {
        context: RuleContext {
            words: eess_kernel::words::TYPESCRIPT,
            reason: rule.because.clone(),
            describe: Some(if named {
                rule.sentence.clone()
            } else {
                described(rule)
            }),
            id: named.then(|| rule.id.clone()),
            because: None,
            suggestion: rule.suggestion.clone(),
            docs: rule.docs.clone(),
            exclusions: rule.exclusions.iter().map(|(e, _)| e.clone()).collect(),
            expect_all_excluded: rule.expect_all_excluded,
            expect_empty: rule.expect_empty,
            silent: Silence::Stated.places(&rule.exclusions),
            unstated: Silence::Unstated.places(&rule.exclusions),
        },
        accepted: rule.accepted.as_deref(),
        severity: rule.severity,
        root: project.roots.first().map(String::as_str),
    };
    let mut waivers = ProjectWaivers {
        project,
        index: &index,
        others: Default::default(),
    };
    let judged = counted.take();
    let counted = judged.examined.is_some();
    let evidence = looked::evidence(rule, judged, &context_of(project, world), &session.cwd);
    filters(
        session,
        violations,
        &filtering,
        &mut waivers,
        stamp,
        evidence,
        counted,
    )
}

/// What the filters read of a rule (`ExecuteRuleContext`, `.asSeverity(level, { accepted })`), and
/// the folder a deferred warning's repository is discovered from (`path.dirname(tsConfigPath)`).
pub(crate) struct Filtering<'r> {
    pub context: RuleContext,
    pub accepted: Option<&'r [String]>,
    pub severity: Option<Severity>,
    pub root: Option<&'r str>,
}

/// The kernel's filters over a rule's findings as collected, then (`stamp`) the rule's severity
/// and a deferred warning's escalation, as `violations()` gives them; `evidence` is the receipt's,
/// and where the engine did not count subjects (`!counted`) its `examined` is the findings'.
pub(crate) fn filters(
    session: &mut Session,
    violations: Vec<Violation>,
    rule: &Filtering,
    waivers: &mut dyn WaiverSource,
    stamp: bool,
    evidence: Evidence,
    counted: bool,
) -> Outcome {
    let context = &rule.context;
    // A deferred warning (`accepted`): read off the findings as collected, before the filters
    // repair a shared subject with a positional suffix.
    let deferred = rule
        .accepted
        .filter(|_| rule.severity == Some(Severity::Warn))
        .map(|accepted| {
            use eess_kernel::violation::subject_of;
            let mut seen = std::collections::HashSet::new();
            let collision = violations
                .iter()
                .any(|v| !seen.insert(format!("{}::{}", v.rule, subject_of(v))));
            let spells_portable = violations.iter().any(|v| subject_of(v).contains("<root:"));
            let repository = if collision || spells_portable {
                None
            } else {
                rule.root.and_then(named_repository)
            };
            (accepted, collision, repository)
        });
    let collected = if deferred.is_some() {
        violations.clone()
    } else {
        Vec::new()
    };
    // `violations()` may feed a run, which sees every rule; `check()` and `warn()` see this one alone (ADR-028 clause 7).
    let mut sight = if stamp {
        Sight::of(Some(&evidence))
    } else {
        Sight::alone(Some(&evidence))
    };
    sight.examined = sight.examined.filter(|_| counted);
    let of = (Flavor::TS, &sight);
    let mut filtered = apply_filters_with(session, violations, context, waivers, of, None);
    if let Some((accepted, collision, repository)) = deferred.as_ref().filter(|_| stamp) {
        // Only a finding whose subject is in the list stays a warning; anything else is new.
        for v in &mut filtered.kept {
            let subject = eess_kernel::violation::subject_of(v);
            let known = !collision
                && (accepted.contains(&subject)
                    || repository
                        .as_ref()
                        .is_some_and(|r| accepted.contains(&portable_tokens(&subject, r))));
            v.severity = Some(if known {
                Severity::Warn
            } else {
                Severity::Error
            });
        }
    }
    if stamp {
        stamp_severity(&mut filtered.kept, rule.severity.unwrap_or(Severity::Error));
    }
    // Where the engine does not count subjects, the evidence is the findings: none found is
    // taken as examined and clean.
    let mut evidence = evidence;
    if !counted {
        evidence.examined = filtered.kept.len().max(1) as i64;
    }
    Outcome {
        receipt: CollectResult::new(filtered.kept, evidence),
        waived: filtered.waived_by_comment,
        counted,
        collected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A hand-written predicate as a plan names it, with `undecided` as the host says.
    fn host_pred(id: u64, undecided: bool) -> Pred {
        let mut v = json!({ "host": id, "description": "p", "predicate": true });
        if undecided {
            v["undecided"] = json!(true);
        }
        pred_value("classes", &v).map(|(p, _)| p).unwrap()
    }

    fn reads(preds: &[Pred]) -> Vec<(u64, &'static str, bool)> {
        let mut out = Vec::new();
        fn walk(p: &Pred, out: &mut Vec<(u64, &'static str, bool)>) {
            match p {
                Pred::Host(h) => out.push((h.id, h.read.asked(), h.all)),
                Pred::Not(inner) => walk(inner, out),
                Pred::Or(l) | Pred::And(l) => l.iter().for_each(|q| walk(q, out)),
                _ => {}
            }
        }
        preds.iter().for_each(|p| walk(p, &mut out));
        out
    }

    /// Each hand-written predicate is asked as the context that reads it reads it (findings 5712,
    /// 5713): two-valued where no predicate of its list has `undecided`; as `membership` judges it
    /// where one has, `all` for the selection and `and()`, `any` for `or()`; as `not()`'s input.
    #[test]
    fn a_hand_written_predicate_is_asked_as_its_context_reads_it() {
        let mut two = vec![host_pred(0, false), Pred::And(vec![host_pred(1, false)])];
        mark_reading(&mut two, true);
        assert_eq!(reads(&two), [(0, "two", true), (1, "two", true)]);
        let mut three = vec![
            host_pred(0, false),
            host_pred(1, true),
            Pred::Or(vec![host_pred(2, false), host_pred(3, true)]),
            Pred::Not(Box::new(host_pred(4, false))),
        ];
        mark_reading(&mut three, true);
        assert_eq!(
            reads(&three),
            [
                (0, "three", true),
                (1, "three", true),
                (2, "three", false),
                (3, "three", false),
                (4, "not", true),
            ]
        );
    }

    /// `refuseUndecided` reads its first cause (finding 5711): one `null` throws reading its
    /// `element`; one `undefined` refuses nothing, and the undecided subjects are left out.
    #[test]
    fn the_door_reads_a_first_cause_that_is_null_or_undefined_as_stock_does() {
        let marker = |kind: &str| {
            json!({ "undecided": [{ "file": "\u{0}a cause that is ", "line": 0, "element": kind, "message": "" }] })
                .to_string()
        };
        let chain = json!({ "chain": [
            { "name": "classes", "args": [{ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] }] },
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "p", "predicate": true, "undecided": true }] },
            { "name": "should", "args": [] },
            { "name": "beExported", "args": [] },
        ] });
        let rule = rule_of("t/r", &chain, &HashMap::new(), &mut Registry::new(0)).unwrap();
        assert_eq!(reads(&rule.preds), [(0, "three", true)]);
        let thrown = refusal(&rule, &[marker("null")], false).unwrap();
        assert_eq!(
            thrown["thrown"],
            json!({ "name": "TypeError", "message": "Cannot read properties of null (reading 'element')" })
        );
        assert!(!dropped(&rule));
        assert!(refusal(&rule, &[marker("undefined")], false).is_none());
        assert!(dropped(&rule));
    }

    /// A path glob and an import target led by `!` are negated, as `picomatch(glob)` negates them
    /// (finding 5655); a path glob over every name it reads (finding 6138): `'!src/**'` leaves out
    /// `src/a.ts` named from the root, whatever its absolute path.
    #[test]
    fn a_glob_led_by_a_bang_is_negated_as_picomatch_negates_it() {
        let path = path_glob("!src/**").unwrap();
        assert!(!path.path.holds("/w/p/src/a.ts", Some("src/a.ts"), None));
        assert!(path.path.holds("/w/p/test/a.ts", Some("test/a.ts"), None));
        assert!(path.path.reads_root());
        let target = &targets(&["!**/nowhere/**".to_string()]).unwrap()[0];
        assert!(
            target
                .glob
                .target(Some(("/w/.p/src/a.ts", None, None)), None)
                .is_some()
        );
        assert!(
            target
                .glob
                .target(Some(("/w/nowhere/a.ts", None, None)), None)
                .is_none()
        );
    }

    // A plan argument whose chain is empty is refused by name; before finding 4151 both indexed
    // `chain[0]` and aborted the process.
    #[test]
    fn a_matcher_with_no_calls_is_refused_by_name() {
        let refused = matcher_of(
            &json!({ "chain": [] }),
            &HashMap::new(),
            &mut Registry::new(0),
        );
        assert_eq!(refused.err().as_deref(), Some("a matcher with no calls"));
    }

    /// The command line cannot throw what eess-ts throws judging a rule (findings 5513, 5561): a
    /// structural condition on a `functions()` rule may throw, and the command line judges it
    /// ahead to see (finding 5606); the function's own (`functionNotExist()`, an unmarked
    /// `beExported`) and the builder's `.notExist()` never throw.
    #[test]
    fn the_structural_not_exist_on_functions_may_throw() {
        let rule = |should: Vec<Value>| {
            let mut chain = vec![
                json!({ "name": "functions", "args": [{ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] }] }),
                json!({ "name": "should", "args": [] }),
            ];
            chain.extend(should);
            rule_of(
                "t/r",
                &json!({ "chain": chain }),
                &HashMap::new(),
                &mut Registry::new(0),
            )
            .unwrap()
        };
        let with_args = |name: &str, structural: bool, args: Value| {
            let mut step = json!({ "name": name, "from": "@nielspeter/eess-ts", "args": args });
            if structural {
                step["structural"] = json!(true);
            }
            json!({ "name": "withCondition", "args": [{ "chain": [step] }] })
        };
        let token = |name: &str, structural: bool| with_args(name, structural, json!([]));
        for structural in [
            token("notExist", true),
            token("beExported", true),
            with_args(
                "conditionHaveNameMatching",
                true,
                json!([{ "regex": "x", "flags": "" }]),
            ),
            with_args("conditionResideInFile", true, json!(["**/a.ts"])),
            with_args("conditionResideInFolder", true, json!(["**/src"])),
        ] {
            assert!(may_throw(&rule(vec![structural.clone()])), "{structural}");
        }
        assert!(!may_throw(&rule(vec![token("notExist", false)])));
        assert!(!may_throw(&rule(vec![token("beExported", false)])));
        assert!(!may_throw(&rule(vec![token("functionNotExist", false)])));
        assert!(!may_throw(&rule(vec![
            json!({ "name": "notExist", "args": [] })
        ])));
    }

    #[test]
    fn a_condition_with_no_calls_is_refused_by_name() {
        let step = json!({ "name": "satisfy", "args": [{ "chain": [] }] });
        let refused = cond_of("modules", &step, &HashMap::new(), &mut Registry::new(0));
        assert_eq!(refused.err().as_deref(), Some("a condition with no calls"));
    }

    /// The same, where a function rule's matcher or condition, a type matcher or a pair condition
    /// is a chain of no calls: before finding 5022 each indexed `chain[0]` and aborted the process.
    #[test]
    fn every_argument_of_no_calls_is_refused_by_name() {
        let project = json!({ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] });
        let empty = json!({ "chain": [] });
        let rule = |head: &str, before: Vec<Value>, should: Value| {
            let mut chain = vec![json!({ "name": head, "args": [project] })];
            chain.extend(before);
            if head != "crossLayer" {
                chain.push(json!({ "name": "should", "args": [] }));
            }
            chain.push(should);
            let plan = json!({ "chain": chain });
            rule_of("t/r", &plan, &HashMap::new(), &mut Registry::new(0))
                .err()
                .unwrap_or_default()
        };
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        for (head, should, refusal) in [
            (
                "functions",
                step("notContain", json!([empty])),
                "a matcher with no calls",
            ),
            (
                "functions",
                step("satisfy", json!([empty])),
                "a condition with no calls",
            ),
            (
                "classes",
                step("acceptParameterOfType", json!([empty])),
                "a type matcher with no calls",
            ),
        ] {
            let refused = rule(head, Vec::new(), should);
            assert!(refused.contains(refusal), "{head}: {refused}");
        }
        let pairs = vec![
            step("layer", json!(["a", "**/a/**"])),
            step("layer", json!(["b", "**/b/**"])),
            step("forEachPair", json!([])),
        ];
        let refused = rule(
            "crossLayer",
            pairs,
            json!({ "name": "should", "args": [empty] }),
        );
        assert!(
            refused.contains("a pair condition with no calls"),
            "{refused}"
        );
    }

    /// A count above what 32 bits hold is refused by name. Before finding 5024 it was cut:
    /// `maxFunctionLines(2 ** 32)` judged every function against a limit of 0.
    #[test]
    fn a_count_too_large_to_hold_is_refused_not_cut() {
        let project = json!({ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] });
        let refused = |head: &str, condition: &str, count: Value| {
            let plan = json!({ "chain": [
                { "name": head, "args": [project] },
                { "name": "should", "args": [] },
                { "name": condition, "args": [count] },
            ] });
            // With a checker: `maxProperties` reads the checker's properties (finding 4682), and
            // what is asked here is how its count is read.
            let mut registry = Registry::new(0);
            registry.functions.checker = true;
            rule_of("t/r", &plan, &HashMap::new(), &mut registry)
                .err()
                .unwrap_or_default()
        };
        let too_many = json!(4_294_967_296_u64);
        for (head, condition) in [
            ("functions", "maxFunctionLines"),
            ("classes", "maxMethods"),
            ("modules", "haveMaxExports"),
            ("classes", "maxProperties"),
        ] {
            let said = refused(head, condition, too_many.clone());
            assert!(
                said.contains("a count of 4294967296, more than this engine counts to"),
                "{condition}: {said}"
            );
            assert_eq!(refused(head, condition, json!(u32::MAX)), "", "{condition}");
        }
    }

    /// A plan whose argument is not of the kind its step takes is refused by what was expected,
    /// before anything is judged: a predicate's, a condition's, a matcher's or a type matcher's.
    #[test]
    fn an_argument_of_the_wrong_kind_is_refused_by_what_was_expected() {
        let project = json!({ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] });
        let refused = |head: &str, that: Vec<Value>, should: Vec<Value>| {
            let mut chain = vec![json!({ "name": head, "args": [project] })];
            if !that.is_empty() {
                chain.push(json!({ "name": "that", "args": [] }));
                chain.extend(that);
            }
            chain.push(json!({ "name": "should", "args": [] }));
            chain.extend(should);
            if chain.last().is_some_and(|s| s["name"] == "should") {
                chain.push(json!({ "name": "notExist", "args": [] }));
            }
            // With a host's checker to call, as `judgeWith` gives one.
            let mut registry = Registry::new(0);
            registry.functions.checker = true;
            rule_of(
                "t/r",
                &json!({ "chain": chain }),
                &HashMap::new(),
                &mut registry,
            )
            .err()
            .unwrap_or_default()
        };
        let step = |name: &str, args: Value| json!({ "name": name, "args": args });
        let matcher = |name: &str, args: Value| json!({ "chain": [step(name, args)] });
        for (head, that, should, says) in [
            (
                "functions",
                vec![step("areOfKind", json!(["lambda"]))],
                vec![],
                "'lambda' is not a function kind",
            ),
            (
                "functions",
                vec![step("haveNameStartingWith", json!([5]))],
                vec![],
                "a string was expected",
            ),
            (
                "functions",
                vec![],
                vec![step("resideInFile", json!([5]))],
                "a glob was expected",
            ),
            (
                "functions",
                vec![],
                vec![step("notContain", json!([]))],
                "a matcher was expected",
            ),
            (
                "functions",
                vec![],
                vec![step("notContain", json!([matcher("call", json!([]))]))],
                "a matcher's pattern was expected",
            ),
            (
                "functions",
                vec![],
                vec![step("followPattern", json!([]))],
                "followPattern() takes a pattern",
            ),
            (
                "calls",
                vec![step("onObject", json!([5]))],
                vec![],
                "a string was expected",
            ),
            (
                "calls",
                vec![step("withStringArg", json!(["first", "x"]))],
                vec![],
                "an argument index was expected",
            ),
            (
                "modules",
                vec![step("exportSymbolNamed", json!([5]))],
                vec![],
                "a string was expected",
            ),
            (
                "classes",
                vec![],
                vec![step("maxProperties", json!([]))],
                "a count was expected",
            ),
            (
                "classes",
                vec![],
                vec![step(
                    "acceptParameterOfType",
                    json!([matcher("or", json!([matcher("exactly", json!([5]))]))]),
                )],
                "a string was expected",
            ),
        ] {
            let said = refused(head, that, should);
            assert!(said.contains(says), "{head} {says}: {said}");
        }
    }

    /// What the host's checker answered for `noAnyProperties()` is set once: a second answer is
    /// refused, never merged.
    #[test]
    fn property_types_are_answered_once() {
        let plan = json!({ "chain": [
            { "name": "classes", "args": [{ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "chain": [
                { "name": "noAnyProperties", "from": "@nielspeter/eess-ts/rules/typescript", "args": [] },
            ] }] },
        ] });
        let rule = rule_of("t/r", &plan, &HashMap::new(), &mut Registry::new(0)).unwrap();
        assert_eq!(set_property_types(&rule, HashMap::new()), Ok(()));
        assert_eq!(
            set_property_types(&rule, HashMap::new()).err().as_deref(),
            Some("the host answered property types twice")
        );
    }
}
