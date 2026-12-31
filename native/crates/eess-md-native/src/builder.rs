//! The builder terminal every eess-md rule builder shares: the kernel's `TerminalBuilder` and
//! `RuleBuilder` (`packages/core/src/terminal-builder.ts`, `rule-builder.ts`) as eess-md's
//! `CorpusRuleBuilder` (`builders/corpus-rule-builder.ts`) extends them. The chain's state
//! (`.that()`, `.should()`, `.because()`, `.rule({ id, because, suggestion, docs })`,
//! `.excluding()`, `.expectEmpty()`), the rule sentence (`ruleDescriptionOf`), the finding a
//! condition builds (`mdViolation`), the evidence a rule's run hands its terminal, the vacuity and
//! selector-fault findings (`evidencedViolations`), and `violations()`: the kernel's filters.
//!
//! A builder (`link_rule.rs`) owns its predicates and conditions and their texts; this module owns
//! what is the same for all of them.
use crate::num::{i64_of, u32_of};

use eess_kernel::collect_result::{Each, Evidence};
use eess_kernel::filters::{
    Exclusion, Flavor, ReadFiles, RuleContext, Sight, Silence, WaiverSource, Waivers,
    apply_filters_with,
};
use eess_kernel::notes::Looked;
use eess_kernel::terminal::assertion_less_violation_in;
use eess_kernel::vacuity::{self, RuleFacts};
use eess_kernel::words::Words;
use eess_kernel::{Session, Violation};
use serde_json::{Value, json};

/// A finding, with the fix the kernel's `Violation` has no member for (`ArchFix`, as JSON).
#[derive(Clone, Debug)]
pub struct Found {
    pub v: Violation,
    pub fix: Option<Value>,
    /// `citesHeadings`: the lines of headings this finding already names, which the section-name
    /// scan does not report again.
    pub cites: Vec<usize>,
    /// Made as eess-md's `unreadFinding` makes it (ADR-021 rule 5), which writes no `because`,
    /// `docs`, `codeFrame` or `fix` key at all: the host's object leaves them out (finding 4326).
    pub unread: bool,
    /// Returned by a hand-written condition the host evaluated: the keys of the host's own object,
    /// in its order (finding 4501). The host's object has these keys and no others.
    pub given: Option<Vec<String>>,
    /// The members of a hand-written predicate's cause as it wrote them, where they are not text,
    /// text, a line and text (finding 5665): the host's object has them in place of this
    /// engine's (`null` for `undefined`).
    pub written: Option<std::rc::Rc<serde_json::Map<String, Value>>>,
}

impl Found {
    pub fn of(v: Violation) -> Found {
        Found {
            v,
            fix: None,
            cites: Vec::new(),
            unread: false,
            given: None,
            written: None,
        }
    }
}

/// `.rule({ id, because, suggestion, docs })`
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
}

/// One `.excluding()` argument, kept as written so the chain can be copied.
#[derive(Clone, Debug)]
pub enum Excluded {
    Text(String),
    Pattern { source: String, flags: String },
}

/// `ConditionContext`: what a condition stamps on the findings it builds.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub rule: String,
    pub because: Option<String>,
    pub rule_id: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    /// The words a condition's findings are said in: the rule's ([`Terminal::words`]).
    pub words: Words,
}

impl Ctx {
    /// `{ ...ctx, suggestion }`
    pub fn with_suggestion(&self, suggestion: Option<String>) -> Ctx {
        Ctx {
            suggestion,
            ..self.clone()
        }
    }
}

/// What `TerminalBuilder` and `RuleBuilder` keep beside a builder's predicates and conditions.
#[derive(Clone, Debug, Default)]
pub struct Terminal {
    pub reason: Option<String>,
    pub metadata: Option<Meta>,
    pub exclusions: Vec<(Excluded, Silence)>,
    pub expect_empty: Option<bool>,
    /// `.expectAllExcluded()` (eess bug 0233).
    pub expect_all_excluded: bool,
    /// `_phase === 'condition'`
    pub in_conditions: bool,
    /// `_reachedShould`
    pub reached_should: bool,
    /// `_misplaced`: predicates written after `.should()` (bug 0155).
    pub misplaced: Vec<String>,
    /// The receipt is wanted before the kernel's filters (`evidencedViolations()`), for a caller
    /// that runs the filters itself (`judge.rs`); `violations()` then hands the evidence back as is.
    pub unfiltered: bool,
    /// The words of the host that wrote the rule (plan 0686, task 43): how its findings and its
    /// refusals name a step, an option or a waiver.
    pub words: Words,
}

impl Terminal {
    /// The rule whose words are `sentence`, and its id: what its entry in a run's report names it by.
    pub fn named<'a>(&'a self, sentence: &'a str) -> (&'a str, Option<&'a str>) {
        let id = self.metadata.as_ref().and_then(|meta| meta.id.as_deref());
        (sentence, id)
    }

    /// The rule as the kernel's filters read it, its sentence among it: what they are run with here,
    /// and what the kernel's `terminal` is asked with (`RuleContext::said`). Every member a rule can
    /// say; what this reader refuses (`imperative`) never gets here.
    fn filtered_by(&self, sentence: &str) -> Result<RuleContext, String> {
        let exclusions = self.exclusions.iter().map(|(x, silence)| {
            let entry = match x {
                Excluded::Text(text) => Exclusion::Text(text.clone()),
                Excluded::Pattern { source, flags } => Exclusion::pattern(source, flags)?,
            };
            Ok((entry, *silence))
        });
        let exclusions: Vec<_> = exclusions.collect::<Result<_, String>>()?;
        let m = self.metadata.clone().unwrap_or_default();
        Ok(RuleContext {
            words: self.words.clone(),
            reason: self.reason.clone(),
            describe: Some(sentence.to_string()),
            id: m.id,
            because: m.because,
            suggestion: m.suggestion,
            docs: m.docs,
            silent: Silence::Stated.places(&exclusions),
            unstated: Silence::Unstated.places(&exclusions),
            exclusions: exclusions.into_iter().map(|(entry, _)| entry).collect(),
            expect_all_excluded: self.expect_all_excluded,
            expect_empty: self.expect_empty == Some(true),
        })
    }
    /// `.that()`
    pub fn that(&mut self) {
        self.in_conditions = false;
    }
    /// `.should()`: a fork, whose reason is the metadata's `because` where it has one.
    pub fn should(&mut self) {
        if let Some(b) = self.metadata.as_ref().and_then(|m| m.because.clone()) {
            self.reason = Some(b);
        }
        self.in_conditions = true;
        self.reached_should = true;
    }
    /// `recordPredicate`: a predicate after `.should()` is misplaced.
    pub fn record_predicate(&mut self, description: &str) {
        if self.in_conditions {
            self.misplaced.push(description.to_string());
        }
    }
    /// `.because(reason)`
    pub fn because(&mut self, reason: &str) {
        self.reason = Some(reason.to_string());
    }
    /// `.rule(metadata)`: replaces the metadata; its `because`, when given, is the reason.
    pub fn rule(&mut self, meta: Meta) {
        if let Some(b) = meta.because.as_ref().filter(|b| !b.is_empty()) {
            self.reason = Some(b.clone());
        }
        self.metadata = Some(meta);
    }
    /// `.excluding(...patterns)`
    pub fn excluding(&mut self, patterns: Vec<(Excluded, Silence)>) {
        self.exclusions.extend(patterns);
    }
    pub fn id(&self) -> Option<&str> {
        self.metadata.as_ref().and_then(|m| m.id.as_deref())
    }

    /// `conditionContextFrom`
    pub fn context(&self, sentence: &str) -> Ctx {
        let m = self.metadata.clone().unwrap_or_default();
        Ctx {
            rule: sentence.to_string(),
            because: self.reason.clone(),
            rule_id: m.id,
            suggestion: m.suggestion,
            docs: m.docs,
            words: self.words.clone(),
        }
    }

    /// `assertsSomething()`
    pub fn asserts_something(&self, conditions: usize) -> bool {
        conditions > 0 && self.misplaced.is_empty()
    }

    /// `assertionAdviceFor`
    pub fn advice(&self, conditions: usize) -> String {
        if !self.reached_should {
            return "This rule never reached .should(), so it asserts nothing and can never fail. Add .should() and a condition, or delete the rule.".to_string();
        }
        if !self.misplaced.is_empty() {
            let names = self
                .misplaced
                .iter()
                .map(|d| format!("\"{d}\""))
                .collect::<Vec<_>>()
                .join(", ");
            let one = self.misplaced.len() == 1;
            let verb = if one {
                "is a predicate, which filters"
            } else {
                "are predicates, which filter"
            };
            let it = if one { "it" } else { "them" };
            if conditions > 0 {
                return format!(
                    "This rule's {names} {verb} subjects rather than asserting anything about them, and {} after .should() — so {it} narrowed the selection this rule's conditions are evaluated over, and if that narrowed it to nothing the conditions hold vacuously. Move {it} before .should(), where the filtering is explicit.",
                    if one { "it comes" } else { "they come" }
                );
            }
            return format!(
                "This rule asserts nothing: {names} {verb} subjects rather than asserting anything about them. Move {it} before .should(), then add a condition."
            );
        }
        "This rule reached .should() but no condition follows, so it asserts nothing and can never fail. Add a condition after .should() — or, if this rule is generated from configuration, skip generating it when there is nothing to assert.".to_string()
    }

    /// The assertion-less finding (bug 0155), under the rule's id or its sentence.
    pub fn assertion_less(&self, sentence: &str, conditions: usize) -> Found {
        let id = self.id().map(str::to_string).unwrap_or_else(|| {
            if sentence.is_empty() {
                "unnamed".to_string()
            } else {
                sentence.to_string()
            }
        });
        // The object `assertionLessViolation` makes: its keys, in its order (finding 5474).
        let v = assertion_less_violation_in(&id, &self.advice(conditions), &self.words);
        let given = v
            .keys
            .as_ref()
            .map(|keys| keys.iter().map(std::string::ToString::to_string).collect());
        Found {
            given,
            ..Found::of(v)
        }
    }

    fn facts<'a>(&'a self, sentence: &'a str) -> RuleFacts<'a> {
        RuleFacts {
            words: &self.words,
            rule: Some(sentence),
            id: self.id(),
            class_name: "",
            reason: self.reason.as_deref(),
        }
    }
}

/// `ruleDescriptionOf(predicates, conditions)`: the rule as a sentence.
pub fn sentence(predicates: &[String], conditions: &[String]) -> String {
    let mut parts = Vec::new();
    if !predicates.is_empty() {
        parts.push(format!("that {}", predicates.join(" and ")));
    }
    if !conditions.is_empty() {
        parts.push(format!("should {}", conditions.join(" and ")));
    }
    parts.join(" ")
}

/// `mdViolation`: `source` is the document's text when the finding carries a code frame.
pub fn md_violation(
    ctx: &Ctx,
    element: &str,
    file: &str,
    line: usize,
    message: &str,
    source: Option<&str>,
    fix: Option<Value>,
) -> Found {
    Found {
        v: Violation {
            rule: ctx.rule.clone(),
            rule_id: ctx.rule_id.clone(),
            element: element.to_string(),
            file: file.to_string(),
            line: u32_of(line),
            message: message.to_string(),
            because: ctx.because.clone(),
            suggestion: ctx.suggestion.clone(),
            docs: ctx.docs.clone(),
            code_frame: source.map(|t| crate::mention::code_frame(t, line)),
            ..Violation::default()
        },
        fix,
        cites: Vec::new(),
        unread: false,
        given: None,
        written: None,
    }
}

/// `unreadFinding` (ADR-021 rule 5): unsuppressable, under its own id.
pub fn unread_finding(
    rule_id: &str,
    element: &str,
    file: &str,
    line: usize,
    message: &str,
    suggestion: &str,
) -> Found {
    Found {
        unread: true,
        ..Found::of(Violation {
            rule: rule_id.to_string(),
            rule_id: Some(rule_id.to_string()),
            element: element.to_string(),
            file: file.to_string(),
            line: u32_of(line),
            message: message.to_string(),
            suggestion: Some(suggestion.to_string()),
            bypass_filters: true,
            ..Violation::default()
        })
    }
}

/// Why a native run gives no receipt: what this layer does not take (the case is declined), or
/// the `ArchConfigError` eess-md throws when the rule runs (the case is judged on its message).
#[derive(Clone, Debug)]
pub enum RunError {
    Unsupported(String),
    Config(String),
}

impl From<String> for RunError {
    fn from(s: String) -> RunError {
        RunError::Unsupported(s)
    }
}

/// A rule's receipt: its findings and the evidence (`CollectResult`).
#[derive(Clone, Debug, Default)]
pub struct Receipt {
    pub found: Vec<Found>,
    pub examined: usize,
    pub source_empty: bool,
    pub declared_empty: bool,
    pub dead_glob: Option<String>,
    /// `undecided`, zero where the receipt has none.
    pub undecided: usize,
    /// The files of the documents that hold an element the rule examined; `None` where they are not known.
    pub files: Option<std::collections::BTreeSet<String>>,
    /// How much each of its rules looked at (plan 1285).
    pub looked: Vec<Looked>,
    /// What the rule says to the kernel's `terminal`, which filters and reports this receipt:
    /// written by the reader that judged it ([`Terminal::filtered_by`]), or why it has no such form,
    /// where the receipt is handed over before its filters. `None` where they ran here, and for a
    /// preset, which has no one rule.
    pub rule: Option<Result<Value, String>>,
    /// The findings its waiver comments removed, where the filters ran here: for a preset, whose rules are ended here and
    /// whose host is told of what they waived.
    pub waived: Vec<eess_kernel::session::Suppression>,
}

/// `SelectorFault`: why an absence rule's selector cannot select anything.
#[derive(Clone, Debug)]
pub struct SelectorFault {
    pub origin: String,
    pub cause: String,
    pub remedy: String,
}

/// `TerminalBuilder.evidencedViolations()`: the vacuity findings for a selection that examined
/// nothing, the expired `.expectEmpty()`, and `declaredEmpty`. `fault` is asked only for an
/// absence rule that examined nothing over a source that loaded (`selectorFaultWhenEmpty`).
pub fn evidenced(
    t: &Terminal,
    sentence: &str,
    collected: Receipt,
    asserts_cardinality: bool,
    fault: impl FnOnce() -> Option<SelectorFault>,
) -> Receipt {
    let Receipt {
        mut found,
        examined,
        source_empty,
        dead_glob,
        undecided,
        files,
        looked,
        ..
    } = collected;
    let fault = if examined != 0 || source_empty || !asserts_cardinality {
        None
    } else {
        fault()
    };
    let declared_empty = fault.is_none()
        && undecided == 0
        && (t.expect_empty == Some(true) || (examined == 0 && asserts_cardinality));
    let facts = t.facts(sentence);
    if examined == 0 {
        // `zeroExaminedFinding`
        let zero = if source_empty {
            Some(vacuity::zero_loaded_source_violation(&facts, None))
        } else if let Some(f) = &fault {
            Some(vacuity::cardinality_selector_fault_violation(
                &facts, &f.origin, &f.cause, &f.remedy,
            ))
        } else if t.expect_empty == Some(true) {
            None
        } else if t.expect_empty == Some(false) {
            Some(vacuity::unmet_expect_non_empty_violation(&facts))
        } else if asserts_cardinality {
            None
        } else if let Some(d) = &dead_glob {
            Some(vacuity::dead_glob_violation(&facts, d))
        } else if undecided != 0 {
            None
        } else {
            Some(vacuity::zero_examined_violation(&facts))
        };
        found.extend(zero.map(Found::of));
    } else if t.expect_empty == Some(true) {
        found.push(Found::of(vacuity::expired_expect_empty_violation(
            &facts,
            i64_of(examined),
        )));
    }
    Receipt {
        found,
        examined,
        source_empty,
        declared_empty,
        dead_glob,
        undecided,
        files,
        looked,
        rule: None,
        waived: Vec::new(),
    }
}

/// The waivers of a file a finding names: from the corpus's own text where the file is one of its
/// documents (or, for a text corpus, one of its files), else from the disk where the corpus is on
/// disk. Its project is the corpus: the files that hold a waiver of the rule `id` are its documents.
pub struct CorpusWaivers<'a> {
    pub corpus: &'a crate::link_rule::MdCorpus,
    pub id: Option<&'a str>,
}

impl WaiverSource for CorpusWaivers<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        Waivers::of_text(self.corpus.text_of_file(file).as_deref(), file)
    }

    fn read_files(&mut self) -> ReadFiles {
        let files = |id| self.corpus.waivers().files_of(id);
        ReadFiles::Named(self.id.map_or_else(Vec::new, files))
    }
}

/// `TerminalBuilder.violations()`: the evidenced receipt through the kernel's `applyFilters`
/// (`.excluding()`, the waiver comments, the metadata stamped where a finding has none).
pub fn violations(
    t: &Terminal,
    sentence: &str,
    evidenced: Receipt,
    waivers: &mut dyn WaiverSource,
) -> Result<Receipt, String> {
    if t.unfiltered {
        return Ok(Receipt {
            rule: Some(
                t.filtered_by(sentence)
                    .map(|rule| rule.said_with(waivers, evidenced.files.as_ref())),
            ),
            ..evidenced
        });
    }
    let ctx = t.filtered_by(sentence)?;
    // Each finding's place in the list is its identity through the filters, so the fix it carries
    // is found again.
    let mut given: Vec<Option<Found>> = Vec::new();
    let mut tagged = Vec::new();
    for (i, f) in evidenced.found.iter().enumerate() {
        let mut v = f.v.clone();
        v.identity = Some(format!("\u{0}{i}"));
        tagged.push(v);
        given.push(Some(f.clone()));
    }
    let mut session = Session::new(String::new());
    // The terminal that ends a rule alone is the kernel's: here a preset's rules are, for its own end.
    let evidence = Evidence::examined(i64_of(evidenced.examined));
    let of = (Flavor::KERNEL, &Sight::of(Some(&evidence)));
    let kept = apply_filters_with(&mut session, tagged, &ctx, waivers, of, None).kept;
    let found = kept
        .into_iter()
        .map(|mut v| {
            let at = v
                .identity
                .as_deref()
                .and_then(|i| i.strip_prefix('\u{0}'))
                .and_then(|i| i.parse::<usize>().ok());
            let original = at.and_then(|i| given.get_mut(i)).and_then(Option::take);
            match original {
                Some(o) => {
                    v.identity = o.v.identity;
                    Found {
                        v,
                        fix: o.fix,
                        cites: o.cites,
                        unread: o.unread,
                        given: o.given,
                        written: o.written,
                    }
                }
                None => Found::of(v),
            }
        })
        .collect();
    Ok(Receipt {
        found,
        waived: session.comment_suppressions().to_vec(),
        ..evidenced
    })
}

/// The receipt as the kernel's `terminal` reads one: the findings in the kernel's own form, each
/// with the fix it carries, which the kernel does not read and the host keeps, and the evidence.
pub fn terminal_json(r: &Receipt) -> Value {
    let violations: Vec<Value> = r
        .found
        .iter()
        .map(|f| {
            let mut v = json!(f.v);
            if let (Some(fix), Value::Object(members)) = (&f.fix, &mut v) {
                members.insert("fix".into(), fix.clone());
            }
            v
        })
        .collect();
    let evidence = Evidence {
        examined: i64_of(r.examined),
        source_empty: r.source_empty,
        declared_empty: r.declared_empty,
        not_run: false,
        dead_glob: r.dead_glob.clone(),
        undecided: i64_of(r.undecided),
        looked: Each::of(r.looked.clone()),
        ..Default::default()
    };
    json!({ "violations": violations, "evidence": evidence })
}

/// A finding as the recorder writes it: the seventeen members, absent ones `null`.
pub fn finding_json(f: &Found) -> Value {
    recorded_json(f)
}

/// A finding as a host's object has it: as [`finding_json`], but an unread finding leaves out the
/// `because`, `docs`, `codeFrame` and `fix` it has none of, as its constructor never writes them
/// (finding 4326).
pub fn host_json(f: &Found) -> Value {
    if let (Some(keys), Value::Object(mut members)) = (&f.given, recorded_json(f)) {
        let Some(written) = &f.written else {
            return given_json(keys, members);
        };
        // A member as the cause wrote it; `given_json`'s `''` and `0` for a finding with no file
        // are this engine's, not the cause's.
        let mut out = given_json(keys, std::mem::take(&mut members));
        if let Value::Object(o) = &mut out {
            for (key, value) in written.iter() {
                o.insert(key.clone(), value.clone());
            }
        }
        return out;
    }
    let mut out = recorded_json(f);
    if let (true, Value::Object(o)) = (f.unread, &mut out) {
        for key in ["because", "docs", "codeFrame", "fix"] {
            if o.get(key).is_some_and(Value::is_null) {
                o.remove(key);
            }
        }
    }
    out
}

/// A finding a hand-written condition returned, as the host's own object (finding 4501): the keys
/// it had, in its order, then a member a filter stamped on it (`ruleId`, `because`, `suggestion`,
/// `docs`, as the kernel's `applyFilters` assigns them) or another this engine gave a value; with
/// `keys`, the order to write them in ([`eess_kernel::violation::with_keys`]). A key of the host's
/// that is not a member of a finding is not carried across the seam.
fn given_json(keys: &[String], mut members: serde_json::Map<String, Value>) -> Value {
    members.remove("kind");
    let mut out = serde_json::Map::new();
    for key in keys {
        if let Some(value) = members.remove(key.as_str()) {
            // The recorder's form writes a finding with no file as `null` for its file and line;
            // the object has `''` and `0` (a configuration finding's, finding 4640).
            let value = match (key.as_str(), value) {
                ("file", Value::Null) => json!(""),
                ("line", Value::Null) => json!(0),
                (_, value) => value,
            };
            out.insert(key.clone(), value);
        }
    }
    for key in ["ruleId", "because", "suggestion", "docs"] {
        if let Some(value) = members.remove(key).filter(|v| !v.is_null()) {
            out.insert(key.to_string(), value);
        }
    }
    for (key, value) in members {
        if !value.is_null() {
            out.insert(key, value);
        }
    }
    eess_kernel::violation::with_keys(Value::Object(out))
}

fn recorded_json(f: &Found) -> Value {
    let v = &f.v;
    let opt = |s: &Option<String>| s.as_deref().map_or(Value::Null, |s| json!(s));
    json!({
        "rule": v.rule, "ruleId": opt(&v.rule_id),
        "severity": v.severity.map(|s| match s { eess_kernel::violation::Severity::Error => "error", eess_kernel::violation::Severity::Warn => "warn" }),
        "element": v.element, "file": if v.file.is_empty() { Value::Null } else { json!(v.file) },
        "line": if v.file.is_empty() { Value::Null } else { json!(v.line) },
        "kind": if v.bypass_filters { "configuration" } else { "violation" }, "message": v.message,
        "because": opt(&v.because), "suggestion": opt(&v.suggestion), "docs": opt(&v.docs), "codeFrame": opt(&v.code_frame),
        "measured": v.measured, "measuredUnit": opt(&v.measured_unit), "relatedFiles": v.related_files, "identity": opt(&v.identity),
        "fix": f.fix.clone().unwrap_or(Value::Null),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host's object for an unread finding has no `because`, `docs`, `codeFrame` or `fix` key, as
    /// eess-md's `unreadFinding` writes none (finding 4326); the recorder's form keeps every member,
    /// and a finding made as `mdViolation` makes it keeps them for the host too.
    #[test]
    fn an_unread_finding_leaves_out_the_keys_its_constructor_never_writes() {
        let unread = unread_finding("md/undeclared-box-mark", "e", "/r/a.md", 3, "m", "s");
        let host = host_json(&unread);
        for key in ["because", "docs", "codeFrame", "fix"] {
            assert!(host.get(key).is_none(), "{key}: {host}");
            assert!(finding_json(&unread)[key].is_null(), "{key}");
        }
        assert_eq!(host["suggestion"], "s");
        let made = Found::of(Violation {
            rule: "r".into(),
            element: "e".into(),
            message: "m".into(),
            ..Violation::default()
        });
        let host = host_json(&made);
        for key in ["because", "docs", "codeFrame", "fix"] {
            assert!(host.get(key).is_some_and(Value::is_null), "{key}: {host}");
        }
    }

    /// A finding a hand-written condition returned is the host's own object: its keys and no others,
    /// in its order, and what a filter stamped after them (finding 4501). Made from the host's answer
    /// as `host::findings` reads it.
    #[test]
    fn a_hand_written_conditions_finding_keeps_the_keys_the_host_gave() {
        let answer = json!({
            "violations": [{ "rule": "r", "ruleId": "x/title", "element": "e", "file": "/r/a.md", "line": 1, "message": "m" }],
            "keys": [["rule", "ruleId", "element", "file", "line", "message"]],
        });
        let mut found = crate::host::findings(&answer).unwrap();
        found[0].v.because = Some("why".into());
        let host = host_json(&found[0]);
        let keys: Vec<&str> = host
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "rule", "ruleId", "element", "file", "line", "message", "because", "keys"
            ],
            "{host}"
        );
        assert_eq!(
            host["keys"],
            json!([
                "rule", "ruleId", "element", "file", "line", "message", "because"
            ])
        );
        // The recorder's form is unchanged: every member, absent ones `null`.
        assert!(finding_json(&found[0])["suggestion"].is_null());
    }

    /// A hand-written condition's finding whose member the host holds (finding 5863) keeps its four
    /// members as written, the held one by its place, and hands it back to the host so.
    #[test]
    fn a_hand_written_conditions_held_member_is_handed_back_by_its_place() {
        let held = json!({ "$member": { "held": 0 } });
        let answer = json!({
            "violations": [{ "rule": "r", "element": "e", "file": "docs/a.md", "line": 1, "message": held, "bypassFilters": true }],
            "keys": [["rule", "element", "file", "line", "message", "bypassFilters"]],
        });
        let found = crate::host::findings(&answer).unwrap();
        assert_eq!(found[0].v.message, "");
        let written = found[0].written.as_deref().unwrap();
        assert_eq!(written["message"], held);
        assert_eq!(written["file"], "docs/a.md");
        assert_eq!(written["line"], 1);
        let host = host_json(&found[0]);
        assert_eq!(host["message"], held, "{host}");
        assert_eq!(host["element"], "e", "{host}");
        // A finding that holds none is read as before.
        let plain = json!({ "violations": [{ "rule": "r", "element": "e", "file": "f", "line": 1, "message": "m" }] });
        assert!(crate::host::findings(&plain).unwrap()[0].written.is_none());
    }
}
