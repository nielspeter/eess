//! A builder class written outside eess-ts on eess-ts's own `RuleBuilder` or `TerminalBuilder`
//! (`class Mine extends RuleBuilder<T> { getElements() { … } }`), judged by this engine: eess-ts's
//! pipeline around it (`collectWithAssertionGuard` of `terminal-execution.ts`,
//! `RuleBuilder.collectViolations()` with its predicate partition and its undecided door, the
//! findings of `vacuity-diagnosis.ts`), then its filters and its terminal, as eess-ts's own builders'
//! are. Every function the caller wrote is called back on the host (ADR-025 clause 6):
//! `getElements()`, a predicate's `test` and `undecided`, a condition's `evaluate`, an overridden
//! `collectViolations()`, and each method of eess-ts's builder the class overrides. An element is
//! its index in the list the host holds.
//!
//! The kernel judges a builder on the kernel's own `RuleBuilder` the same way
//! (`eess_kernel::host_rule`, finding 4630); eess-ts's pipeline is not the kernel's (an undecided
//! subject is refused, not reported; an empty selection is its own finding; its assertion advice,
//! its vacuity findings and its terminal are eess-ts's), so it is this dialect's own.
//!
//! The plan is the request's `plan.outside`:
//!
//!   {"base": "RuleBuilder" | "TerminalBuilder", "class", "hooks": [<method>…],
//!    "id"?, "suggestion"?, "docs"?, "declarationSpelling"?, "reason"?,
//!    "expectEmpty", "requireNonEmpty", "severity"?, "accepted"?,
//!    "exclusions": [<text> | {"regex", "flags"}…], "silent": [<index>…], "unstated": [<index>…],
//!    and for a `RuleBuilder`: "project": {"tsConfigPath", "loaded"} | null (its own `project`),
//!    "predicates": [{"description"}…], "conditions": [{"description", "cardinality"}…],
//!    "misplaced": [<text>…], "reachedShould", "globs" (whether a predicate or condition declares one)}
//!
//! `hooks` names the methods of eess-ts's builder the class overrides; each is called back when
//! eess-ts would call it, once (`filterElements()` as often as eess-ts calls it). The host's calls:
//!
//!   {"call": "elements"}                         → {"count"}: `getElements()`, which the host holds
//!   {"call": "judge", "fn", "elements", "read"}  → {"values": [true | false | [<undecided>…]…]}
//!                                                  (`read`: `two` or `three`, as the partition
//!                                                  asks it: `host_view.rs`' `test`, finding 5712)
//!   {"call": "filtered"}                         → {"count"} | {"count": null, "type"}: the class's
//!                                                  own `filterElements()`, which the host holds
//!   {"call": "evaluate", "fn", "elements" | "filtered": true, "context" | "own": true}
//!                                                → {"violations", "keys"} (`filtered`: the list
//!                                                  the class's `filterElements()` answered)
//!   {"call": "collect"}                          → {"violations", "keys", "evidence" | null}
//!   {"call": "hook", "name", "project"?}         → {"value", "keys"?}
//!
//! and any of them → {"threw"}: the caller's function threw.
use std::collections::{HashMap, HashSet};
use std::time::Instant;

use eess_kernel::Invocation;
use eess_kernel::collect_result::{CollectResult, Evidence};
use eess_kernel::filters::{Exclusion, RuleContext};
use eess_kernel::undecided::{Door, Undecided, refuse_undecided};
use eess_kernel::violation::{
    DECLARE_INSTEAD, Severity, UNSUPPRESSABLE, Violation, from_host, host_answer,
};
use serde_json::{Value, json};

use crate::eval;
use crate::host_view::HostFn;
use crate::shapes::{ASSERTS_NOTHING, INERT, VACUITY};

/// `ASSERTION_DOCS` (`vacuity-diagnosis.ts`).
const ASSERTION_DOCS: &str = "https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#a-rule-must-assert-something";

use crate::eval::{TS_RULE, TS_SELECT};

/// Why a rule was not judged.
#[derive(Debug, PartialEq)]
enum Stopped {
    /// Not judged, by this reason.
    Refused(String),
    /// A function the caller wrote threw: the host throws its own error.
    Threw(String),
    /// eess-ts throws `ArchConfigError(subject, message)` here.
    Config { subject: String, message: String },
    /// JavaScript throws this error here (`name`: `TypeError`; finding 5711).
    Thrown { name: String, message: String },
}

fn refused(detail: impl Into<String>) -> Stopped {
    Stopped::Refused(detail.into())
}

/// `getProject()` as the engine reads it: its tsconfig's path and how many files it loaded.
/// Either is `None` where the host's project has none (no `getSourceFiles()`, no `tsConfigPath`).
#[derive(Clone, Debug)]
struct ProjectFacts {
    config_path: Option<String>,
    loaded: Option<u64>,
}

impl ProjectFacts {
    /// `loadedNothing(project)`: `project.getSourceFiles().length === 0`.
    fn loaded_nothing(&self) -> Result<bool, Stopped> {
        self.loaded
            .map(|n| n == 0)
            .ok_or_else(|| refused("a project with no getSourceFiles(), which eess-ts reads here"))
    }
    /// `${project.tsConfigPath}`
    fn config_path(&self) -> &str {
        self.config_path.as_deref().unwrap_or("undefined")
    }
}

fn project_of(value: &Value) -> Result<Option<ProjectFacts>, Stopped> {
    if value.is_null() {
        return Ok(None);
    }
    if !value.is_object() {
        return Err(refused(format!("a project that is not one: {value}")));
    }
    Ok(Some(ProjectFacts {
        config_path: text(value, "tsConfigPath"),
        loaded: value.get("loaded").and_then(Value::as_u64),
    }))
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn descriptions(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| text(p, "description").unwrap_or_default())
        .collect()
}

/// JavaScript's `a || b` over strings: the first that is not empty.
fn or_else(first: Option<&str>, then: &str) -> String {
    match first {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => then.to_string(),
    }
}

/// `ruleDescriptionOf(predicates, conditions)`: the kernel's.
fn description_of(predicates: &[String], conditions: &[String]) -> String {
    eess_kernel::host_rule::rule_description_of(predicates, conditions, None)
}

/// `singularise(noun, n)` (`vacuity-diagnosis.ts`)
fn singularise(noun: &str, n: i64) -> String {
    if n != 1 {
        return noun.to_string();
    }
    match noun.strip_suffix("ies") {
        Some(stem) => format!("{stem}y"),
        None => noun.strip_suffix('s').unwrap_or(noun).to_string(),
    }
}

/// A finding eess-ts makes, with the keys of its constructor (`shape`).
fn made(shape: &'static [&'static str], v: Violation) -> Violation {
    Violation {
        keys: Some(shape.to_vec()),
        ..v
    }
}

/// What the host's function returned: its findings, each with the keys of the host's object.
fn findings(answer: &Value) -> Result<Vec<Violation>, Stopped> {
    let given = answer
        .get("violations")
        .and_then(Value::as_array)
        .ok_or_else(|| refused(format!("the host returned no findings: {answer}")))?;
    let keys = answer.get("keys").and_then(Value::as_array);
    given
        .iter()
        .enumerate()
        .map(|(i, v)| from_host(v, keys.and_then(|k| k.get(i))).map_err(Stopped::Refused))
        .collect()
}

fn undecided_of(value: &Value) -> Result<Undecided, Stopped> {
    crate::host_view::undecided_cause(value).map_err(Stopped::Refused)
}

/// The builder, as eess-ts's pipeline reads it: its declaration from the plan, every method it
/// overrides asked of the host when read, once.
struct Outside<'p, 'h, 'a> {
    plan: &'p Value,
    /// It extends `RuleBuilder` (else `TerminalBuilder` only).
    rule: bool,
    hooks: HashSet<String>,
    answered: HashMap<&'static str, Value>,
    host: Option<&'h mut HostFn<'a>>,
}

impl Outside<'_, '_, '_> {
    fn ask(&mut self, call: &Value) -> Result<Value, Stopped> {
        let Some(host) = self.host.as_mut() else {
            return Err(refused(
                "a builder written outside eess-ts: its functions are called back, and no host was given to call (judgeWith)",
            ));
        };
        let said = host(call.to_string()).map_err(Stopped::Refused)?;
        let answer: Value = serde_json::from_str(&said)
            .map_err(|e| refused(format!("the host's answer is not JSON: {e}")))?;
        if let Some(threw) = answer.get("threw") {
            return Err(Stopped::Threw(
                threw.as_str().unwrap_or_default().to_string(),
            ));
        }
        Ok(answer)
    }

    /// The overriding method's answer, asked once; `None` where the class does not override it.
    fn hook(&mut self, name: &'static str) -> Result<Option<Value>, Stopped> {
        if !self.hooks.contains(name) {
            return Ok(None);
        }
        if let Some(v) = self.answered.get(name) {
            return Ok(Some(v.clone()));
        }
        let answer = self.ask(&json!({ "call": "hook", "name": name }))?;
        let value = answer.get("value").cloned().unwrap_or(Value::Null);
        self.answered.insert(name, value.clone());
        Ok(Some(value))
    }

    fn bool_hook(&mut self, name: &'static str, own: bool) -> Result<bool, Stopped> {
        Ok(match self.hook(name)? {
            Some(v) => v == true,
            None => own,
        })
    }

    fn text_hook(&mut self, name: &'static str, own: String) -> Result<String, Stopped> {
        Ok(match self.hook(name)? {
            Some(Value::String(s)) => s,
            Some(other) => {
                return Err(refused(format!(
                    "{name}() of a builder written outside eess-ts answered no text: {other}"
                )));
            }
            None => own,
        })
    }

    fn class(&self) -> String {
        text(self.plan, "class").unwrap_or_default()
    }
    fn id(&self) -> Option<String> {
        text(self.plan, "id")
    }
    fn reason(&self) -> Option<String> {
        text(self.plan, "reason")
    }
    fn expect_empty(&self) -> bool {
        self.plan.get("expectEmpty").and_then(Value::as_bool) == Some(true)
    }
    fn require_non_empty(&self) -> bool {
        self.plan.get("requireNonEmpty").and_then(Value::as_bool) == Some(true)
    }
    fn predicates(&self) -> Vec<String> {
        descriptions(self.plan, "predicates")
    }
    fn conditions(&self) -> Vec<String> {
        descriptions(self.plan, "conditions")
    }
    fn misplaced(&self) -> Vec<String> {
        texts(self.plan, "misplaced")
    }

    /// `buildRuleDescription()`
    fn sentence(&self) -> String {
        description_of(&self.predicates(), &self.conditions())
    }

    /// `buildImperative(declared)` (`rule-declaration.ts`): the instruction a `RuleBuilder` derives
    /// when its author wrote none, or what JavaScript throws reading a lone condition's description
    /// that is no text (`cond.replace(…)`; the plan names the type of a description that is not one).
    fn imperative(&self) -> Result<String, Stopped> {
        let conditions = self.plan.get("conditions").and_then(Value::as_array);
        if let Some([only]) = conditions.map(Vec::as_slice)
            && let Some(kind) = only.get("type").and_then(Value::as_str)
        {
            let message = match kind {
                "undefined" | "null" => {
                    format!("Cannot read properties of {kind} (reading 'replace')")
                }
                "number" | "boolean" | "bigint" => "cond.replace is not a function".to_string(),
                other => {
                    return Err(refused(format!(
                        "describeRule() of a rule whose one condition is described by a value of type {other}, whose own members eess-ts would read"
                    )));
                }
            };
            return Err(Stopped::Thrown {
                name: "TypeError".into(),
                message,
            });
        }
        Ok(crate::eval::queries::imperative_from(
            &self.predicates(),
            &self.conditions(),
            &self.sentence(),
        ))
    }

    /// `describeRule()`: its `rule` and its `id`.
    fn describe(&mut self) -> Result<(String, Option<String>), Stopped> {
        if let Some(v) = self.hook("describeRule")? {
            return Ok((text(&v, "rule").unwrap_or_default(), text(&v, "id")));
        }
        let id = self.id();
        // `RuleDeclaration.describeRule()` names the rule by its id, else 'unnamed'.
        let rule = if self.rule {
            self.sentence()
        } else {
            id.clone().unwrap_or_else(|| "unnamed".to_string())
        };
        Ok((rule, id))
    }

    /// `described.id || described.rule || facts.ruleClass.name`
    fn name(&mut self) -> Result<String, Stopped> {
        let (rule, id) = self.describe()?;
        Ok(or_else(id.as_deref(), &or_else(Some(&rule), &self.class())))
    }

    /// `assertsSomething()`
    fn asserts_something(&mut self) -> Result<bool, Stopped> {
        let own = !self.rule || (!self.conditions().is_empty() && self.misplaced().is_empty());
        self.bool_hook("assertsSomething", own)
    }

    /// `assertionAdvice()`: `assertionAdviceOf` (`rule-declaration.ts`) for a `RuleBuilder`.
    fn assertion_advice(&mut self) -> Result<String, Stopped> {
        let own = if !self.rule {
            TERMINAL_ADVICE.to_string()
        } else {
            assertion_advice_of(
                self.plan.get("reachedShould").and_then(Value::as_bool) == Some(true),
                &self.misplaced(),
                self.conditions().len(),
            )
        };
        self.text_hook("assertionAdvice", own)
    }

    /// `getProject()`: a `RuleBuilder`'s own project, none for a `TerminalBuilder`.
    fn get_project(&mut self) -> Result<Option<ProjectFacts>, Stopped> {
        match self.hook("getProject")? {
            Some(v) => project_of(&v),
            None => self.own_project(),
        }
    }

    /// A `RuleBuilder`'s `project`, which its empty-selection finding reads.
    fn own_project(&self) -> Result<Option<ProjectFacts>, Stopped> {
        match self.plan.get("project") {
            Some(v) if self.rule => project_of(v),
            _ => Ok(None),
        }
    }

    /// `globs().length > 0`
    fn declares_globs(&mut self) -> Result<bool, Stopped> {
        Ok(match self.hook("globs")? {
            Some(v) => v.as_u64().is_some_and(|n| n > 0),
            None => self.rule && self.plan.get("globs").and_then(Value::as_bool) == Some(true),
        })
    }

    /// `assertsCardinality()`: every condition asserts cardinality, and there is one.
    fn asserts_cardinality(&mut self) -> Result<bool, Stopped> {
        let flags: Vec<bool> = self
            .plan
            .get("conditions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|c| c.get("cardinality").and_then(Value::as_bool) == Some(true))
            .collect();
        let own = self.rule && !flags.is_empty() && flags.iter().all(|f| *f);
        self.bool_hook("assertsCardinality", own)
    }

    fn declares_empty(&mut self) -> Result<bool, Stopped> {
        let own = self.expect_empty();
        self.bool_hook("declaresEmpty", own)
    }

    fn empty_declaration_advice(&mut self) -> Result<String, Stopped> {
        let own =
            text(self.plan, "declarationSpelling").unwrap_or_else(|| ".expectEmpty()".to_string());
        self.text_hook("emptyDeclarationAdvice", own)
    }

    fn examined_unit_noun(&mut self) -> Result<String, Stopped> {
        self.text_hook("examinedUnitNoun", "subjects".to_string())
    }

    fn narrowing_hint(&mut self) -> Result<Option<String>, Stopped> {
        Ok(match self.hook("narrowingHint")? {
            Some(Value::String(s)) => Some(s),
            _ => None,
        })
    }

    /// `zeroSubjectsAdvice()` (`zeroSubjectsAdviceOf`)
    fn zero_subjects_advice(&mut self) -> Result<String, Stopped> {
        if self.hooks.contains("zeroSubjectsAdvice") {
            return self.text_hook("zeroSubjectsAdvice", String::new());
        }
        let context = match self.get_project()? {
            None => String::new(),
            Some(p) => {
                let loaded = p.loaded.ok_or_else(|| {
                    refused("a project with no getSourceFiles(), which eess-ts reads here")
                })?;
                format!(
                    " (the project loaded {loaded} file{})",
                    if loaded == 1 { "" } else { "s" }
                )
            }
        };
        let counted = format!(
            "This rule examined 0 {}{context}",
            self.examined_unit_noun()?
        );
        let cause = match self.narrowing_hint()? {
            None => " Its own narrowing may have removed them — including any default it applies that you did not write.".to_string(),
            Some(hint) => format!(" {hint}"),
        };
        Ok(format!(
            "{counted}, so it enforces nothing as written today.{cause} Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {} — a declaration is an assertion, not a silencer: it fails the day something does match.",
            self.empty_declaration_advice()?
        ))
    }

    /// `zeroSubjectsViolation(project)`: `which` names the project eess-ts hands it (`getProject`,
    /// or a `RuleBuilder`'s `own`), for an overriding method to be called with.
    fn zero_subjects_violation(
        &mut self,
        which: &str,
        project: Option<&ProjectFacts>,
    ) -> Result<Violation, Stopped> {
        if self.hooks.contains("zeroSubjectsViolation") {
            let answer = self.ask(
                &json!({ "call": "hook", "name": "zeroSubjectsViolation", "project": which }),
            )?;
            let value = answer.get("value").unwrap_or(&Value::Null);
            return from_host(value, answer.get("keys")).map_err(Stopped::Refused);
        }
        if let Some(p) = project
            && p.loaded_nothing()?
        {
            return self.empty_project_violation(p);
        }
        let (_, id) = self.describe()?;
        let name = self.name()?;
        let advice = format!(
            "{} {UNSUPPRESSABLE} {DECLARE_INSTEAD}",
            self.zero_subjects_advice()?
        );
        Ok(made(
            VACUITY,
            Violation {
                rule: name.clone(),
                rule_id: id,
                element: name,
                message: advice.clone(),
                suggestion: Some(advice),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// `emptyProjectViolation(facts, project)`
    fn empty_project_violation(&mut self, project: &ProjectFacts) -> Result<Violation, Stopped> {
        let (_, id) = self.describe()?;
        let name = self.name()?;
        let shared = eval::empty_project_advice(project.config_path());
        let mut chars = shared.chars();
        let capital: String = chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        let advice = format!("{capital}. {UNSUPPRESSABLE}");
        Ok(made(
            VACUITY,
            Violation {
                rule: name.clone(),
                rule_id: id,
                element: name,
                message: advice.clone(),
                suggestion: Some(advice),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// `assertionLessFinding(facts)`
    fn assertion_less(&mut self) -> Result<Violation, Stopped> {
        let (_, id) = self.describe()?;
        let name = self.name()?;
        let advice = format!("{} {UNSUPPRESSABLE}", self.assertion_advice()?);
        Ok(made(
            ASSERTS_NOTHING,
            Violation {
                rule: name.clone(),
                rule_id: id,
                element: name,
                message: advice.clone(),
                suggestion: Some(advice),
                docs: Some(ASSERTION_DOCS.to_string()),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// `expiredDeclarationViolation(facts, examined)`
    fn expired(&mut self, examined: i64) -> Result<Violation, Stopped> {
        let (rule, id) = self.describe()?;
        let name = self.name()?;
        let declaration = self.empty_declaration_advice()?;
        let noun = singularise(&self.examined_unit_noun()?, examined);
        Ok(made(
            VACUITY,
            Violation {
                rule: name.clone(),
                rule_id: id,
                element: or_else(Some(&rule), &name),
                message: format!(
                    "{declaration} asserted this rule examines nothing, and it examined {examined} {noun}."
                ),
                suggestion: Some(format!(
                    "Remove {declaration} and let the rule enforce itself — it has something to check now, whether because the code changed, because the selection widened, or because an upgrade changed what this rule reads. If instead the selection is wider than you meant, narrow it and keep the declaration. The rule's own violations are reported as separate findings under the same rule id. {UNSUPPRESSABLE}"
                )),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// `neverPassesViolation(facts)`
    fn never_passes(&mut self) -> Result<Violation, Stopped> {
        let (_, id) = self.describe()?;
        let name = self.name()?;
        Ok(made(
            VACUITY,
            Violation {
                rule: name.clone(),
                element: id.clone().unwrap_or(name),
                rule_id: id,
                message: "this rule declares .expectNonEmpty() and asserts .notExist(), so it can never pass: a selected subject fails .notExist(), and an empty selection fails the declaration.".to_string(),
                suggestion: Some("Remove .expectNonEmpty(). To catch a glob typo that empties this rule, add a positive rule over the same population beside it — a positive rule over zero subjects is already a finding.".to_string()),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// A glob the builder declares is diagnosed against its project's files and the disk, which
    /// this engine does not do for a project it did not read.
    fn globs_not_ported(&self) -> Stopped {
        refused(format!(
            "a {}, a builder class written outside eess-ts whose globs() declares a glob: its dead-glob diagnosis over a project built outside eess-ts is not ported",
            self.class()
        ))
    }

    /// `collectWithAssertionGuard(run)` (`terminal-execution.ts`)
    fn guarded(&mut self) -> Result<(Vec<Violation>, Evidence), Stopped> {
        if !self.asserts_something()? {
            return Ok((vec![self.assertion_less()?], Evidence::examined(0)));
        }
        // `deadSelectorFindings(facts)`
        if let Some(project) = self.get_project()?
            && !self.asserts_cardinality()?
            && self.declares_globs()?
        {
            if project.loaded_nothing()? {
                let found = self.empty_project_violation(&project)?;
                return Ok((vec![found], Evidence::examined(0)));
            }
            return Err(self.globs_not_ported());
        }
        let (mut violations, collected) = self.collected()?;
        let examined = collected.examined;
        let declared_empty = self.expect_empty()
            || (examined == 0
                && (collected.declared_empty
                    || (self.asserts_cardinality()? && !self.require_non_empty())));
        if let Some(floor) = self.evidence_floor(&violations, examined)? {
            return Ok((
                floor,
                Evidence {
                    examined,
                    source_empty: collected.source_empty,
                    declared_empty,
                    ..Evidence::default()
                },
            ));
        }
        if examined > 0 && self.expect_empty() {
            violations.insert(0, self.expired(examined)?);
            return Ok((violations, Evidence::examined(examined)));
        }
        if examined > 0 && self.asserts_cardinality()? && self.require_non_empty() {
            violations.insert(0, self.never_passes()?);
        }
        Ok((
            violations,
            Evidence {
                examined,
                source_empty: collected.source_empty,
                declared_empty,
                ..Evidence::default()
            },
        ))
    }

    /// `evidenceFloor(facts, violations, examined)`
    fn evidence_floor(
        &mut self,
        violations: &[Violation],
        examined: i64,
    ) -> Result<Option<Vec<Violation>>, Stopped> {
        if !violations.is_empty() || examined != 0 {
            return Ok(None);
        }
        let project = self.get_project()?;
        if let Some(p) = project.as_ref()
            && p.loaded_nothing()?
        {
            return Ok(Some(vec![self.empty_project_violation(p)?]));
        }
        if self.asserts_cardinality()? {
            // `cardinalitySelectorMissedDisk` and the walk's exhaustion read the globs.
            if project.is_some() && self.declares_globs()? {
                return Err(self.globs_not_ported());
            }
            if self.require_non_empty() {
                return Ok(Some(vec![self.never_passes()?]));
            }
            return Ok(Some(Vec::new()));
        }
        if !self.declares_empty()? {
            return Ok(Some(vec![
                self.zero_subjects_violation("getProject", project.as_ref())?,
            ]));
        }
        Ok(None)
    }

    /// `collectViolations()`: a `RuleBuilder`'s own, or the one the class wrote, called back.
    fn collected(&mut self) -> Result<(Vec<Violation>, Evidence), Stopped> {
        if !self.rule || self.hooks.contains("collectViolations") {
            let answer = self.ask(&json!({ "call": "collect" }))?;
            let evidence: Evidence = match answer.get("evidence") {
                Some(e) if e.get("examined").is_some_and(Value::is_number) => {
                    serde_json::from_value(e.clone()).map_err(|e| refused(e.to_string()))?
                }
                _ => {
                    return Err(refused(
                        "a collectViolations() the caller wrote returned no receipt (no `examined`)",
                    ));
                }
            };
            return Ok((findings(&answer)?, evidence));
        }
        self.rule_collected()
    }

    /// `RuleBuilder.collectViolations()` of eess-ts, `collectResult(this.evaluate(), { examined:
    /// this.examinedUnits() })`: the findings of `evaluate()`, then the units `examinedUnits()`
    /// counts. Each of `filterElements()` and `examinedUnits()` the class overrides is called back
    /// where eess-ts calls it (finding 6001); eess-ts's own `examinedUnits()` is
    /// `this.filterElements().length`.
    fn rule_collected(&mut self) -> Result<(Vec<Violation>, Evidence), Stopped> {
        let own_filter = self.hooks.contains("filterElements");
        let (violations, judged) = self.evaluated(own_filter)?;
        let examined = if self.hooks.contains("examinedUnits") {
            let value = self.hook("examinedUnits")?.unwrap_or(Value::Null);
            value.as_i64().ok_or_else(|| {
                refused(format!(
                    "examinedUnits() of a {}, a builder class written outside eess-ts, answered {value}, not a whole number: eess-ts carries what it answers as the units the rule examined, which this engine reads as a whole number",
                    self.class()
                ))
            })?
        } else {
            // eess-ts's own: `this.filterElements().length`, the class's own called again; of its
            // own `filterElements()`, eess-ts asks `getElements()` and each predicate again here,
            // the engine not (finding 6008).
            let units = if own_filter {
                self.own_filtered()?.len()
            } else {
                judged
            };
            units as i64
        };
        Ok((violations, Evidence::examined(examined)))
    }

    /// The class's own `filterElements()`, called back: the elements it answered, which the host
    /// holds as the list it answered (each condition is handed that list itself, as `evaluate()`
    /// hands it).
    fn own_filtered(&mut self) -> Result<Vec<usize>, Stopped> {
        let answer = self.ask(&json!({ "call": "filtered" }))?;
        match answer
            .get("count")
            .and_then(Value::as_u64)
            .and_then(|c| usize::try_from(c).ok())
        {
            Some(count) => Ok((0..count).collect()),
            None => Err(refused(format!(
                "filterElements() of a {}, a builder class written outside eess-ts, answered no array ({}): eess-ts hands what it answers to each condition and reads its length, which this engine does for an array only",
                self.class(),
                answer
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("not a list")
            ))),
        }
    }

    /// `evaluate()` (`rule-builder.ts`): the elements every predicate admits (a subject no predicate
    /// could judge refused, `TS_RULE`), or the class's own `filterElements()`; the empty
    /// selection's finding; the conditions. With how many elements it judged.
    fn evaluated(&mut self, own_filter: bool) -> Result<(Vec<Violation>, usize), Stopped> {
        let filtered = if own_filter {
            self.own_filtered()?
        } else {
            self.matching(TS_RULE)?
        };
        if filtered.is_empty() {
            if self.expect_empty() || self.asserts_cardinality()? {
                return Ok((Vec::new(), 0));
            }
            return Ok((vec![self.empty_selection()?], 0));
        }
        let own = self.hooks.contains("buildConditionContext");
        let context = if own {
            // The context the class builds is its own object: the host hands it over itself.
            self.hook("buildConditionContext")?;
            None
        } else {
            Some(json!({
                "rule": self.sentence(),
                "because": self.reason(),
                "ruleId": self.id(),
                "suggestion": text(self.plan, "suggestion"),
                "docs": text(self.plan, "docs"),
            }))
        };
        let mut violations = Vec::new();
        for at in 0..self.conditions().len() {
            let mut call = if own_filter {
                json!({ "call": "evaluate", "fn": at, "filtered": true })
            } else {
                json!({ "call": "evaluate", "fn": at, "elements": filtered })
            };
            match &context {
                Some(c) => call["context"] = c.clone(),
                None => call["own"] = json!(true),
            }
            let answer = self.ask(&call)?;
            violations.extend(findings(&answer)?);
        }
        Ok((violations, filtered.len()))
    }

    /// `matchingElements(getElements(), predicates, door)`: `partition`, then the door.
    fn matching(&mut self, door: Door<'static>) -> Result<Vec<usize>, Stopped> {
        let answer = self.ask(&json!({ "call": "elements" }))?;
        let count = answer
            .get("count")
            .and_then(Value::as_u64)
            .ok_or_else(|| refused(format!("getElements() answered no count: {answer}")))?
            as usize;
        // ADR-021: each predicate is asked of the elements every predicate before it admitted or
        // could not judge; a `false` settles an element whatever causes came before.
        let mut alive: Vec<usize> = (0..count).collect();
        let mut causes: HashMap<usize, Vec<Undecided>> = HashMap::new();
        // `partition` is three-valued where a predicate has `undecided` (finding 5712): each is
        // asked as `membership` judges it, else by its truthiness.
        let three = self.plan["predicates"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["undecided"] == true));
        let read = if three { "three" } else { "two" };
        for at in 0..self.predicates().len() {
            if alive.is_empty() {
                break;
            }
            let answer =
                self.ask(&json!({ "call": "judge", "fn": at, "elements": alive, "read": read }))?;
            let values = match answer.get("values").and_then(Value::as_array) {
                Some(v) if v.len() == alive.len() => v.clone(),
                _ => {
                    return Err(refused(format!(
                        "the host answered {} elements with something else: {answer}",
                        alive.len()
                    )));
                }
            };
            let mut next = Vec::with_capacity(alive.len());
            for (e, v) in alive.iter().zip(values) {
                match v {
                    Value::Bool(true) => next.push(*e),
                    Value::Bool(false) => {
                        causes.remove(e);
                    }
                    // A spread that made no cause: `membership` goes on to the next predicate.
                    Value::Array(found) if found.is_empty() => next.push(*e),
                    Value::Array(found) => {
                        let list = causes.entry(*e).or_default();
                        for u in &found {
                            list.push(undecided_of(u)?);
                        }
                        next.push(*e);
                    }
                    other => return Err(refused(format!("a predicate answered {other}"))),
                }
            }
            alive = next;
        }
        let mut admitted = Vec::new();
        let mut undecided = Vec::new();
        for e in alive {
            match causes.remove(&e) {
                Some(found) if !found.is_empty() => undecided.extend(found),
                _ => admitted.push(e),
            }
        }
        // As `refuseUndecided` reads its first cause (finding 5711): one `null` throws reading its
        // `element`, one `undefined` refuses nothing.
        if let Some(kind) = undecided.first().and_then(crate::host_view::absent_cause) {
            if kind == "null" {
                return Err(Stopped::Thrown {
                    name: "TypeError".into(),
                    message: "Cannot read properties of null (reading 'element')".into(),
                });
            }
            return Ok(admitted);
        }
        // `${first.element}: ${first.message}` of a member whose template literal throws (finding 5737).
        if let Some((name, message)) = undecided.first().and_then(crate::host_view::thrown_writing)
        {
            return Err(Stopped::Thrown { name, message });
        }
        refuse_undecided(&undecided, door).map_err(|e| Stopped::Config {
            subject: e.subject,
            message: e.message,
        })?;
        Ok(admitted)
    }

    /// `emptySelectionViolation()` (`rule-builder.ts`)
    fn empty_selection(&mut self) -> Result<Violation, Stopped> {
        let description = or_else(Some(&self.sentence()), "selector");
        let project = self.own_project()?;
        let shared = self.zero_subjects_violation("own", project.as_ref())?;
        let id = self.id();
        Ok(made(
            INERT,
            Violation {
                rule: description.clone(),
                element: id.clone().unwrap_or(description),
                rule_id: id,
                message: shared.message,
                suggestion: shared.suggestion,
                because: self.reason(),
                bypass_filters: true,
                ..Violation::default()
            },
        ))
    }

    /// What the filters read of the builder (`filterContext()`), and its severity.
    fn filtering(&mut self) -> Result<Filters, Stopped> {
        let mut exclusions = Vec::new();
        for x in self
            .plan
            .get("exclusions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            exclusions.push(match x {
                Value::String(t) => Exclusion::Text(t.clone()),
                other => match other.get("regex").and_then(Value::as_str) {
                    Some(source) => Exclusion::pattern(
                        source,
                        other.get("flags").and_then(Value::as_str).unwrap_or(""),
                    )
                    .map_err(|e| refused(format!("an exclusion this engine cannot read: {e}")))?,
                    None => {
                        return Err(refused(format!(
                            "an exclusion that is neither text nor a pattern: {x}"
                        )));
                    }
                },
            });
        }
        let places = |of: &str| {
            let listed = self.plan.get(of).and_then(Value::as_array);
            let listed = listed.into_iter().flatten().filter_map(Value::as_u64);
            listed.map(|i| i as usize).collect()
        };
        let (silent, unstated) = (places("silent"), places("unstated"));
        let severity = match self.plan.get("severity").and_then(Value::as_str) {
            Some("warn") => Some(Severity::Warn),
            Some("error") => Some(Severity::Error),
            _ => None,
        };
        let accepted = self
            .plan
            .get("accepted")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            });
        let context = RuleContext {
            words: eess_kernel::words::TYPESCRIPT,
            reason: self.reason(),
            describe: Some(self.describe()?.0),
            id: self.id(),
            because: None,
            suggestion: text(self.plan, "suggestion"),
            docs: text(self.plan, "docs"),
            exclusions,
            expect_all_excluded: self.plan.get("expectAllExcluded") == Some(&Value::Bool(true)),
            expect_empty: self.expect_empty(),
            silent,
            unstated,
        };
        Ok(Filters {
            context,
            severity,
            accepted,
        })
    }
}

/// `filterContext()`, `.asSeverity(level, { accepted })`.
struct Filters {
    context: RuleContext,
    severity: Option<Severity>,
    accepted: Option<Vec<String>>,
}

/// `TerminalBuilder.assertionAdvice()`.
pub(crate) const TERMINAL_ADVICE: &str =
    "this rule asserts nothing, so it can never fail. Add an assertion, or delete the rule.";

/// `assertionAdviceOf(declared)` (`rule-declaration.ts`)
pub(crate) fn assertion_advice_of(
    reached_should: bool,
    misplaced: &[String],
    conditions: usize,
) -> String {
    if !reached_should {
        return "this rule never reached .should(), so it asserts nothing and can never fail. Add .should() and a condition, or delete the rule.".to_string();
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
                "this rule's {names} {verb} subjects rather than asserting anything about them, and {comes} after .should() — so {it} narrowed the selection this rule's conditions are evaluated over, and if that narrowed it to nothing the conditions hold vacuously. Move {it} before .should(), where the filtering is explicit."
            );
        }
        return format!(
            "this rule asserts nothing: {names} {verb} subjects rather than asserting anything about them. Move {it} before .should(), then add a condition."
        );
    }
    "this rule reached .should() but no condition follows, so it asserts nothing and can never fail. Add a condition after .should() — or, if this rule is generated from configuration, skip generating it when there is nothing to assert; if it comes from a preset (ruleId \"preset/...\"), report it to the preset's author.".to_string()
}

/// The answer line for a request whose plan is `{"outside": …}`: the builder judged, then (with
/// `collect` and `terminal`) its terminal whole, as [`crate::serve`] answers eess-ts's own builders.
pub fn answer(
    request: &Value,
    plan: &Value,
    host: Option<&mut HostFn<'_>>,
    run: &Invocation,
    started: Instant,
) -> Value {
    let rule = match plan.get("base").and_then(Value::as_str) {
        Some("RuleBuilder") => true,
        Some("TerminalBuilder") => false,
        other => {
            return json!({ "judged": false, "reason": format!("not a base of eess-ts's builders: {other:?}") });
        }
    };
    let mut outside = Outside {
        plan,
        rule,
        hooks: texts(plan, "hooks").into_iter().collect(),
        answered: HashMap::new(),
        host,
    };
    match judged(request, &mut outside, run) {
        Ok(mut line) => {
            line["ms"] = json!(started.elapsed().as_secs_f64() * 1e3);
            line
        }
        Err(Stopped::Refused(reason)) => json!({ "judged": false, "reason": reason }),
        Err(Stopped::Threw(message)) => json!({ "judged": false, "threw": message }),
        Err(Stopped::Config { subject, message }) => json!({
            "judged": false,
            "configError": { "subject": subject, "message": message },
        }),
        Err(Stopped::Thrown { name, message }) => json!({
            "judged": false,
            "thrown": { "name": name, "message": message },
        }),
    }
}

fn judged(request: &Value, outside: &mut Outside, run: &Invocation) -> Result<Value, Stopped> {
    if let Some(method) = request["base"].as_str() {
        return base_answer(outside, method, &request["project"]);
    }
    // `subjects()` (`filterElements()`) and `select({ label, identify })` of a `RuleBuilder`: the
    // elements every predicate admits, by index, and for `select()` whether its project loaded
    // nothing (`loadedNothing(this.project)`).
    let select = request["select"].as_bool() == Some(true);
    if select || request["subjects"].as_bool() == Some(true) {
        if !outside.rule {
            return Err(refused("a TerminalBuilder has no elements to hand back"));
        }
        let admitted = outside.matching(if select { TS_SELECT } else { TS_RULE })?;
        let mut line = json!({ "judged": true, "elements": admitted });
        if select {
            let source_empty = match outside.own_project()? {
                Some(p) => p.loaded_nothing()?,
                None => {
                    return Err(refused(
                        "select() of a builder with no project, which eess-ts reads here",
                    ));
                }
            };
            line["sourceEmpty"] = json!(source_empty);
        }
        return Ok(line);
    }
    let (violations, evidence) = outside.guarded()?;
    if request["collect"].as_bool() == Some(true) && !request["terminal"].is_null() {
        let Filters {
            context,
            severity,
            accepted,
        } = outside.filtering()?;
        // A deferred warning's repository is discovered from the project's folder.
        let deferred = severity == Some(Severity::Warn) && accepted.is_some();
        let project = if deferred {
            outside.get_project()?
        } else {
            None
        };
        let root = project.as_ref().map(|p| {
            std::path::Path::new(p.config_path())
                .parent()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let reason = context.reason.clone();
        let filtering = eval::Filtering {
            context,
            accepted: accepted.as_deref(),
            severity,
            root: root.as_deref(),
        };
        let terminal =
            crate::serve::terminal_answer_with(request, run, |session, terminal, options| {
                // The findings name the host's files: their waivers are read from the disk, as
                // eess-ts's `applyFilters` reads them.
                let mut waivers = crate::reader::DiskWaivers::default();
                let outcome = eval::filters(
                    session,
                    violations,
                    &filtering,
                    &mut waivers,
                    terminal == eval::Terminal::Violations,
                    evidence,
                    true,
                );
                eval::terminal_of(outcome, reason, session, terminal, options)
            })
            .map_err(Stopped::Refused)?;
        return Ok(json!({ "judged": true, "terminal": terminal }));
    }
    // Each finding as the host's object, its keys in its constructor's order (finding 4496).
    let answered: Vec<Value> = violations.iter().map(host_answer).collect();
    let mut receipt = CollectResult::new(violations, evidence).flat_json();
    receipt["violations"] = Value::Array(answered);
    Ok(json!({ "judged": true, "receipt": receipt }))
}

/// `{"base": <method>, "project"?}`: eess-ts's own method of the builder's base, as an override
/// calls it through `super` (finding 5324) or as it is asked of a class that does not override it
/// (finding 5956's step 8): the base method, the class's override of it not called again.
///
/// - `zeroSubjectsAdvice()`, `zeroSubjectsViolation(project)`: every other method they read (the
///   class's `describeRule()`, `zeroSubjectsAdvice()`, `getProject()`, …) is still the class's own;
///   `project` is the one the override handed on (`{"tsConfigPath", "loaded"}` or `null`).
/// - What a rule as declared says of itself (`rule-declaration.ts`, `RuleDeclaration`'s defaults),
///   which reads no method of the class: `describeRule()` (`{"rule", "imperative"}`: its sentence
///   and the instruction it falls back to, which the host joins with the caller's own metadata as
///   `ruleDescriptionFrom` does), `assertsSomething()`, `assertionAdvice()`, `assertsCardinality()`,
///   `declaresEmpty()` (`_expectEmpty` as the builder holds it), `globs()` of a `TerminalBuilder`
///   (none), and `buildConditionContext()` of a `RuleBuilder` (`{"rule"}`, which the host joins with
///   the metadata as `conditionContextFrom` does).
/// - `collectViolations()` of a `RuleBuilder`: its pipeline ([`Outside::rule_collected`]), every
///   other method it reads the class's own; the receipt, each finding as the host's object.
fn base_answer(outside: &mut Outside, method: &str, project: &Value) -> Result<Value, Stopped> {
    let rule_only = |outside: &Outside, what: &str| -> Result<(), Stopped> {
        if outside.rule {
            Ok(())
        } else {
            Err(refused(format!(
                "{what}() of eess-ts's TerminalBuilder, which declares none"
            )))
        }
    };
    // What a rule as declared says of itself reads none of the class's methods.
    if matches!(
        method,
        "describeRule"
            | "assertsSomething"
            | "assertionAdvice"
            | "assertsCardinality"
            | "declaresEmpty"
            | "globs"
            | "buildConditionContext"
    ) {
        outside.hooks.clear();
    }
    let value = match method {
        "zeroSubjectsAdvice" => {
            outside.hooks.remove(method);
            Value::String(outside.zero_subjects_advice()?)
        }
        "zeroSubjectsViolation" => {
            outside.hooks.remove(method);
            let project = project_of(project)?;
            host_answer(&outside.zero_subjects_violation("", project.as_ref())?)
        }
        "describeRule" if outside.rule => {
            json!({ "rule": outside.sentence(), "imperative": outside.imperative()? })
        }
        // `RuleDeclaration.describeRule()`: named by its id, else `unnamed`; the instruction its
        // reason. The id as the caller gave it.
        "describeRule" => {
            let rule = match outside.plan.get("id") {
                Some(id) if !id.is_null() => id.clone(),
                _ => json!("unnamed"),
            };
            let reason = outside.plan.get("reason").cloned().unwrap_or(Value::Null);
            json!({ "rule": rule, "imperative": reason })
        }
        "assertsSomething" => Value::Bool(outside.asserts_something()?),
        "assertionAdvice" => Value::String(outside.assertion_advice()?),
        "assertsCardinality" => Value::Bool(outside.asserts_cardinality()?),
        "declaresEmpty" => outside
            .plan
            .get("expectEmpty")
            .cloned()
            .unwrap_or(Value::Null),
        "globs" if outside.rule => {
            return Err(refused(
                "globs() of a RuleBuilder: its predicates' and conditions' own trees, which the host reads (declaredGlobsOf)",
            ));
        }
        "globs" => json!([]),
        "buildConditionContext" => {
            rule_only(outside, method)?;
            json!({ "rule": outside.sentence() })
        }
        "collectViolations" => {
            rule_only(outside, method)?;
            outside.hooks.remove(method);
            let (violations, evidence) = outside.rule_collected()?;
            let answered: Vec<Value> = violations.iter().map(host_answer).collect();
            let mut receipt = CollectResult::new(violations, evidence).flat_json();
            receipt["violations"] = Value::Array(answered);
            receipt
        }
        other => {
            return Err(refused(format!(
                "the base {other}() of eess-ts's builders, called through super, is not answered by this engine"
            )));
        }
    };
    Ok(json!({ "judged": true, "value": value }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 3] = ["alpha", "beta", "apex"];

    /// A host over [`NAMES`]: a predicate keeps the names starting with `a`, a condition fails each
    /// element it is handed; every call is kept.
    fn host(calls: &mut Vec<Value>) -> impl FnMut(String) -> Result<String, String> + '_ {
        move |call: String| {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            let at: Vec<usize> = call["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .map(|i| i as usize)
                .collect();
            let answer = match call["call"].as_str() {
                Some("elements") => json!({ "count": NAMES.len() }),
                Some("judge") => {
                    json!({ "values": at.iter().map(|i| NAMES[*i].starts_with('a')).collect::<Vec<_>>() })
                }
                Some("evaluate") => json!({
                    "violations": at.iter().map(|i| json!({ "rule": call["context"]["rule"], "element": NAMES[*i], "file": "src/x.ts", "line": 1, "message": "violated" })).collect::<Vec<_>>(),
                    "keys": at.iter().map(|_| json!(["rule", "element", "file", "line", "message"])).collect::<Vec<_>>(),
                }),
                Some("collect") => json!({
                    "violations": [{ "rule": "r", "element": "e", "file": "", "line": 0, "message": "m" }],
                    "keys": [["rule", "element", "file", "line", "message"]],
                    "evidence": { "examined": 4 },
                }),
                other => json!({ "threw": format!("not asked: {other:?}") }),
            };
            calls.push(call);
            Ok(answer.to_string())
        }
    }

    fn rule_plan(predicate: &str, conditions: Value) -> Value {
        json!({
            "base": "RuleBuilder", "class": "TestRuleBuilder", "hooks": [], "expectEmpty": false,
            "requireNonEmpty": false, "exclusions": [], "silent": [],
            "project": { "tsConfigPath": "/stub/tsconfig.json", "loaded": 2 },
            "predicates": [{ "description": predicate }], "conditions": conditions,
            "misplaced": [], "reachedShould": true, "globs": false,
        })
    }

    fn said(plan: &Value, calls: &mut Vec<Value>) -> Value {
        let request = json!({ "id": "(no id)", "plan": { "outside": plan }, "collect": true });
        let mut asked = host(calls);
        answer(
            &request,
            plan,
            Some(&mut asked),
            &Invocation::at("/"),
            Instant::now(),
        )
    }

    /// eess-ts's `RuleBuilder` over the host's elements: the predicate's partition, the condition
    /// over what it kept with eess-ts's context, the caller's findings with their own keys.
    #[test]
    fn a_rule_builder_written_outside_selects_and_evaluates_through_the_host() {
        let mut calls = Vec::new();
        let plan = rule_plan(
            "name matches /^a/",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        let line = said(&plan, &mut calls);
        assert_eq!(line["judged"], true, "{line}");
        assert_eq!(line["receipt"]["examined"], 2, "{line}");
        let found = line["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[1]["element"], "apex");
        assert_eq!(
            found[0]["rule"],
            "that name matches /^a/ should always fails"
        );
        assert_eq!(calls[2]["elements"], json!([0, 2]));
    }

    /// A selection that kept nothing is eess-ts's empty-selection finding, named by the project's
    /// count of files, never a pass.
    #[test]
    fn an_empty_selection_is_eess_ts_own_finding() {
        let plan = rule_plan(
            "name matches /^z/",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        let mut plan = plan;
        plan["predicates"] = json!([{ "description": "named z" }]);
        let mut calls_z = Vec::new();
        let request = json!({ "id": "(no id)", "plan": { "outside": plan }, "collect": true });
        let mut none = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            calls_z.push(call.clone());
            Ok(match call["call"].as_str() {
                Some("elements") => json!({ "count": 3 }),
                _ => json!({ "values": [false, false, false] }),
            }
            .to_string())
        };
        let line = answer(
            &request,
            &plan,
            Some(&mut none),
            &Invocation::at("/"),
            Instant::now(),
        );
        let found = &line["receipt"]["violations"][0];
        assert_eq!(found["rule"], "that named z should always fails", "{line}");
        assert_eq!(found["bypassFilters"], true);
        let message = found["message"].as_str().unwrap();
        assert!(
            message.starts_with("This rule examined 0 subjects (the project loaded 2 files), so it enforces nothing as written today."),
            "{message}"
        );
        assert_eq!(found["keys"], json!(INERT));
        assert_eq!(line["receipt"]["examined"], 0);
    }

    /// A rule with no condition is told so before anything is asked of the host; a subject no
    /// predicate could judge is refused (`TS_RULE`); a declared glob is refused by name.
    #[test]
    fn the_gate_the_door_and_a_glob() {
        let mut calls = Vec::new();
        let mut plan = rule_plan("name matches /^a/", json!([]));
        plan["reachedShould"] = json!(false);
        let line = said(&plan, &mut calls);
        assert!(calls.is_empty(), "{calls:?}");
        let found = &line["receipt"]["violations"][0];
        assert!(
            found["message"]
                .as_str()
                .unwrap()
                .starts_with("this rule never reached .should()"),
            "{line}"
        );
        assert_eq!(found["docs"], ASSERTION_DOCS);

        let plan = rule_plan(
            "can't tell",
            json!([{ "description": "c", "cardinality": false }]),
        );
        let request = json!({ "id": "(no id)", "plan": { "outside": plan }, "collect": true });
        let mut undecided = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            Ok(match call["call"].as_str() {
                Some("elements") => json!({ "count": 1 }),
                _ => {
                    json!({ "values": [[{ "file": "f.ts", "line": 2, "element": "X", "message": "unread" }]] })
                }
            }
            .to_string())
        };
        let line = answer(
            &request,
            &plan,
            Some(&mut undecided),
            &Invocation::at("/"),
            Instant::now(),
        );
        assert_eq!(line["configError"]["subject"], "an eess-ts rule", "{line}");
        assert!(
            line["configError"]["message"].as_str().unwrap().contains(
                "X: unread. Fix the cause, or use a predicate that can judge every subject"
            )
        );

        let mut plan = rule_plan(
            "in src",
            json!([{ "description": "c", "cardinality": false }]),
        );
        plan["globs"] = json!(true);
        let line = said(&plan, &mut Vec::new());
        assert_eq!(line["judged"], false);
        assert!(
            line["reason"].as_str().unwrap().contains("globs()"),
            "{line}"
        );
    }

    /// A `TerminalBuilder` written outside: its own `collectViolations()`, called back whole, and
    /// eess-ts's terminal over what it returned (`check()` throws the finding, written once).
    #[test]
    fn a_terminal_builder_written_outside_is_collected_by_the_host_and_checked_natively() {
        let plan = json!({
            "base": "TerminalBuilder", "class": "ProjectBuilder", "hooks": [], "expectEmpty": false,
            "requireNonEmpty": false, "exclusions": [], "silent": [], "id": "mine",
        });
        let mut calls = Vec::new();
        let line = said(&plan, &mut calls);
        assert_eq!(line["receipt"]["examined"], 4, "{line}");
        assert_eq!(line["receipt"]["violations"][0]["element"], "e");
        let request = json!({ "id": "mine", "plan": { "outside": plan }, "collect": true, "terminal": "check" });
        let mut asked = host(&mut calls);
        let line = answer(
            &request,
            &plan,
            Some(&mut asked),
            &Invocation::at("/"),
            Instant::now(),
        );
        assert_eq!(line["judged"], true, "{line}");
        let threw = &line["terminal"]["threw"]["violations"];
        assert_eq!(threw[0]["ruleId"], "mine", "{line}");
        assert_eq!(threw[0]["severity"], "error");
        assert_eq!(line["terminal"]["written"], 1);
    }

    /// `subjects()` and `select()`: the admitted elements by index, `select()` with whether the
    /// builder's project loaded nothing; an undecided subject refused by each one's door.
    #[test]
    fn subjects_and_select_hand_back_the_admitted_indices() {
        let plan = rule_plan("p", json!([]));
        for (door, extra) in [("subjects", json!(null)), ("select", json!(false))] {
            let request = json!({ "id": "(no id)", "plan": { "outside": plan }, door: true });
            let mut calls = Vec::new();
            let mut asked = host(&mut calls);
            let line = answer(
                &request,
                &plan,
                Some(&mut asked),
                &Invocation::at("/"),
                Instant::now(),
            );
            assert_eq!(line["elements"], json!([0, 2]), "{line}");
            assert_eq!(line["sourceEmpty"], extra, "{line}");
        }
    }

    /// Without a host, nothing the caller wrote can be called: refused by that.
    #[test]
    fn without_a_host_it_is_refused() {
        let plan = rule_plan("p", json!([{ "description": "c", "cardinality": false }]));
        let line = answer(
            &json!({}),
            &plan,
            None,
            &Invocation::at("/"),
            Instant::now(),
        );
        assert_eq!(line["judged"], false);
        assert!(
            line["reason"].as_str().unwrap().contains("no host"),
            "{line}"
        );
    }

    /// The builders of `proto/conformance/record/ts-outside.mjs`, as the host would hand them over:
    /// the elements are [`NAMES`] (or `alpha` alone), each predicate a test over a name, each
    /// condition passes, fails every element (`violated`) or asserts cardinality and fails every
    /// element (`exists`), each hook the class overrides answers its value.
    struct Stock {
        names: Vec<&'static str>,
        predicates: Vec<fn(&str) -> bool>,
        conditions: Vec<&'static str>,
        hooks: Value,
    }

    fn starts_a(name: &str) -> bool {
        name.starts_with('a')
    }
    fn starts_z(name: &str) -> bool {
        name.starts_with('z')
    }

    impl Stock {
        fn answer(&self, call: &Value) -> Value {
            let at: Vec<usize> = call["elements"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .map(|i| i as usize)
                .collect();
            let n = |v: &Value| v.as_u64().unwrap() as usize;
            match call["call"].as_str() {
                Some("elements") => json!({ "count": self.names.len() }),
                Some("judge") => {
                    let test = self.predicates[n(&call["fn"])];
                    json!({ "values": at.iter().map(|i| test(self.names[*i])).collect::<Vec<_>>() })
                }
                Some("evaluate") => {
                    let message = match self.conditions[n(&call["fn"])] {
                        "pass" => return json!({ "violations": [], "keys": [] }),
                        "fail" => "violated",
                        _ => "exists",
                    };
                    let found: Vec<Value> = at.iter().map(|i| {
                        let name = self.names[*i];
                        json!({ "rule": call["context"]["rule"], "element": name, "file": format!("src/{name}.ts"), "line": 1, "message": message })
                    }).collect();
                    let keys: Vec<Value> = at
                        .iter()
                        .map(|_| json!(["rule", "element", "file", "line", "message"]))
                        .collect();
                    json!({ "violations": found, "keys": keys })
                }
                Some("collect") => {
                    json!({ "violations": [], "keys": [], "evidence": { "examined": 0 } })
                }
                Some("hook") => json!({ "value": self.hooks[call["name"].as_str().unwrap()] }),
                other => json!({ "threw": format!("not asked: {other:?}") }),
            }
        }
    }

    /// A `RuleBuilder` written outside over a project of `loaded` files: its predicates and
    /// conditions by description (a condition `(description, cardinality)`).
    fn stock_plan(predicates: &[&str], conditions: &[(&str, bool)], loaded: u64) -> Value {
        let conditions: Vec<Value> = conditions
            .iter()
            .map(|(d, c)| json!({ "description": d, "cardinality": c }))
            .collect();
        let predicates: Vec<Value> = predicates
            .iter()
            .map(|d| json!({ "description": d }))
            .collect();
        json!({
            "base": "RuleBuilder", "class": "Mine", "hooks": [], "expectEmpty": false,
            "requireNonEmpty": false, "exclusions": [], "silent": [],
            "project": { "tsConfigPath": "/stub/tsconfig.json", "loaded": loaded },
            "predicates": predicates, "conditions": conditions,
            "misplaced": [], "reachedShould": true, "globs": false,
        })
    }

    /// Each recorded case: its plan and its builder. A plan's `hooks` are the keys of the stock
    /// builder's `hooks`.
    fn stock_case(name: &str) -> (Value, Stock) {
        const A: &str = "name matches /^a/";
        const Z: &str = "named z";
        let stock = |names: &[&'static str], predicates: Vec<fn(&str) -> bool>, conditions| Stock {
            names: names.to_vec(),
            predicates,
            conditions,
            hooks: json!({}),
        };
        let (mut plan, mut builder) = match name {
            "expired-2" | "expired-2-entries" => (
                stock_plan(&[A], &[("always passes", false)], 2),
                stock(&NAMES, vec![starts_a], vec!["pass"]),
            ),
            "expired-1" | "expired-1-entries" => (
                stock_plan(&[A], &[("always passes", false)], 2),
                stock(&["alpha"], vec![starts_a], vec!["pass"]),
            ),
            "never-passes" => (
                stock_plan(&[A], &[("not exist", true)], 2),
                stock(&NAMES, vec![starts_a], vec!["absent"]),
            ),
            "never-passes-empty" | "cardinality-empty" => (
                stock_plan(&[Z], &[("not exist", true)], 2),
                stock(&NAMES, vec![starts_z], vec!["absent"]),
            ),
            "empty-project" | "empty-project-unnamed" => (
                stock_plan(&[Z], &[("always fails", false)], 0),
                stock(&NAMES, vec![starts_z], vec!["fail"]),
            ),
            "misplaced-one" => (
                stock_plan(&[A, Z], &[("always fails", false)], 2),
                stock(&NAMES, vec![starts_a, starts_z], vec!["fail"]),
            ),
            "misplaced-two-conditions" => (
                stock_plan(&[A, Z], &[("always fails", false)], 2),
                stock(&NAMES, vec![starts_a, starts_z], vec!["fail"]),
            ),
            "misplaced-two" => (
                stock_plan(&[A, Z], &[], 2),
                stock(&NAMES, vec![starts_a, starts_z], vec![]),
            ),
            "no-condition" => (
                stock_plan(&[A], &[], 2),
                stock(&NAMES, vec![starts_a], vec![]),
            ),
            "hooked-empty" | "advised-empty" | "no-project-empty" | "declares-empty" => (
                stock_plan(&[Z], &[("always fails", false)], 3),
                stock(&NAMES, vec![starts_z], vec!["fail"]),
            ),
            "asserting-hook" => (
                stock_plan(&[A], &[("always fails", false)], 3),
                stock(&NAMES, vec![starts_a], vec!["fail"]),
            ),
            "terminal-zero"
            | "terminal-zero-id"
            | "terminal-zero-expect"
            | "terminal-asserts-nothing" => (
                json!({ "base": "TerminalBuilder", "class": "Terminal", "hooks": [],
                        "expectEmpty": false, "requireNonEmpty": false, "exclusions": [], "silent": [] }),
                stock(&NAMES, vec![], vec![]),
            ),
            "filtered" | "accepted" | "warned" => (
                json!({
                    "base": "RuleBuilder", "class": "Mine", "hooks": [], "expectEmpty": false,
                    "requireNonEmpty": false, "exclusions": [], "silent": [],
                    "project": { "tsConfigPath": "/stub/tsconfig.json", "loaded": 2 },
                    "predicates": [], "conditions": [{ "description": "always fails", "cardinality": false }],
                    "misplaced": [], "reachedShould": true, "globs": false,
                }),
                stock(&NAMES, vec![], vec!["fail"]),
            ),
            other => panic!("no builder for the recorded case {other}"),
        };
        match name {
            "expired-2" | "expired-1" | "expired-1-entries" | "expired-2-entries" => {
                plan["expectEmpty"] = json!(true);
            }
            "never-passes" | "never-passes-empty" => plan["requireNonEmpty"] = json!(true),
            "terminal-zero-expect" => plan["expectEmpty"] = json!(true),
            "misplaced-one" => plan["misplaced"] = json!([Z]),
            "misplaced-two" | "misplaced-two-conditions" => plan["misplaced"] = json!([A, Z]),
            _ => {}
        }
        match name {
            "expired-2-entries" => plan["id"] = json!("mine/entries"),
            "never-passes" => plan["id"] = json!("mine/never"),
            "empty-project" => plan["id"] = json!("mine/empty"),
            "terminal-zero-id" => plan["id"] = json!("mine/terminal"),
            "filtered" => {
                plan["id"] = json!("mine/filtered");
                plan["reason"] = json!("a reason");
                plan["exclusions"] = json!(["beta", { "regex": "^ap", "flags": "i" }]);
            }
            "accepted" => {
                plan["severity"] = json!("warn");
                plan["accepted"] = json!(["alpha::violated"]);
            }
            "warned" => plan["severity"] = json!("warn"),
            _ => {}
        }
        builder.hooks = match name {
            "expired-1-entries" | "expired-2-entries" => json!({
                "examinedUnitNoun": "entries", "emptyDeclarationAdvice": ".expectNoEntries()",
            }),
            "hooked-empty" => json!({
                "describeRule": { "rule": "hooked rule", "id": "hooked/id" },
                "narrowingHint": "Its minLines(5) removed them.",
            }),
            "advised-empty" => json!({ "zeroSubjectsAdvice": "Nothing here." }),
            "asserting-hook" => {
                json!({ "assertsSomething": false, "assertionAdvice": "say something." })
            }
            "no-project-empty" => json!({ "getProject": null }),
            "declares-empty" => json!({ "declaresEmpty": true }),
            "terminal-asserts-nothing" => json!({ "assertsSomething": false }),
            _ => json!({}),
        };
        plan["hooks"] = json!(
            builder
                .hooks
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>()
        );
        (plan, builder)
    }

    /// Every case `proto/conformance/record/ts-outside.mjs` recorded from stock eess-ts: the
    /// expired declaration (its noun singular over one subject, a class's own noun and
    /// declaration), the never-passes finding over a live and an empty selection, the empty
    /// project, the assertion advice of misplaced predicates, each overridable hook, a
    /// `TerminalBuilder` that examined nothing, and the filters (a text and a pattern excluded, an
    /// accepted warning). Each finding is eess-ts's, its keys in eess-ts's order.
    #[test]
    fn every_recorded_builder_written_outside_answers_as_eess_ts() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../conformance/cases/ts-outside/stock.json"
        ))
        .unwrap();
        let cases = recorded["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 25);
        for case in cases {
            let name = case["case"].as_str().unwrap();
            let (plan, builder) = stock_case(name);
            let terminal = plan.get("severity").is_some() || name == "filtered";
            let mut request =
                json!({ "id": "(no id)", "plan": { "outside": plan }, "collect": true });
            if terminal {
                request["terminal"] = json!("violations");
            }
            let mut host = |call: String| {
                Ok(builder
                    .answer(&serde_json::from_str(&call).unwrap())
                    .to_string())
            };
            let line = answer(
                &request,
                &plan,
                Some(&mut host),
                &Invocation::at("/"),
                Instant::now(),
            );
            assert_eq!(line["judged"], true, "{name}: {line}");
            let receipt = if terminal {
                &line["terminal"]["result"]
            } else {
                &line["receipt"]
            };
            assert_eq!(receipt["examined"], case["examined"], "{name}: {line}");
            assert_eq!(
                receipt["declaredEmpty"].as_bool().unwrap_or(false),
                case["declaredEmpty"].as_bool().unwrap_or(false),
                "{name}: {line}"
            );
            let (native, stock) = (
                receipt["violations"].as_array().unwrap(),
                case["violations"].as_array().unwrap(),
            );
            assert_eq!(native.len(), stock.len(), "{name}: {line}");
            for (n, s) in native.iter().zip(stock) {
                assert_eq!(n["keys"], s["keys"], "{name}: {n}");
                for key in s["keys"].as_array().unwrap() {
                    let key = key.as_str().unwrap();
                    assert_eq!(
                        n[key],
                        s.get(key).cloned().unwrap_or(Value::Null),
                        "{name}: {key}"
                    );
                }
            }
        }
    }

    /// `plan` judged by `request` over [`host`], each answer `answered` for the call named
    /// replaced by its replacement (`None`: as [`host`] answers).
    fn judged_with(
        plan: &Value,
        request: Value,
        answered: &dyn Fn(&Value) -> Option<Value>,
    ) -> (Value, Vec<Value>) {
        let mut calls = Vec::new();
        let line = {
            let mut base = host(&mut calls);
            let mut asked = |call: String| -> Result<String, String> {
                let parsed: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
                let stock = base(call)?;
                Ok(match answered(&parsed) {
                    Some(Value::String(raw)) => raw,
                    Some(other) => other.to_string(),
                    None => stock,
                })
            };
            let mut request = request;
            request["plan"] = json!({ "outside": plan });
            answer(
                &request,
                plan,
                Some(&mut asked),
                &Invocation::at("/"),
                Instant::now(),
            )
        };
        (line, calls)
    }

    /// What is asked, of which plan, with which answers replaced, and the reason it is refused by.
    type Refusal = (
        &'static str,
        Value,
        Value,
        Box<dyn Fn(&Value) -> Option<Value>>,
        &'static str,
    );

    /// What the host answers that the engine cannot read, and a plan it cannot judge, are refused
    /// by their reason; a function the caller wrote that threw is the host's to throw.
    #[test]
    fn what_the_engine_cannot_read_is_refused_by_its_reason() {
        let failing = || {
            rule_plan(
                "name matches /^a/",
                json!([{ "description": "always fails", "cardinality": false }]),
            )
        };
        let on = |name: &'static str, with: Value| {
            move |call: &Value| (call["call"] == name).then(|| with.clone())
        };
        let collect = json!({ "collect": true });
        let violations = json!({ "collect": true, "terminal": "violations" });
        let mut cases: Vec<Refusal> = vec![
            (
                "not JSON",
                failing(),
                collect.clone(),
                Box::new(on("elements", json!("{"))),
                "the host's answer is not JSON",
            ),
            (
                "no count",
                failing(),
                collect.clone(),
                Box::new(on("elements", json!({}))),
                "getElements() answered no count: {}",
            ),
            (
                "too few values",
                failing(),
                collect.clone(),
                Box::new(on("judge", json!({ "values": [true] }))),
                "the host answered 3 elements with something else",
            ),
            (
                "a number",
                failing(),
                collect.clone(),
                Box::new(on("judge", json!({ "values": [7, true, true] }))),
                "a predicate answered 7",
            ),
            (
                "an element that is an object",
                failing(),
                collect.clone(),
                Box::new(on(
                    "judge",
                    json!({ "values": [[{ "file": "f", "element": { "x": 1 }, "message": "m" }], true, true] }),
                )),
                "a cause whose `element` is not text",
            ),
            (
                "a message that is a list",
                failing(),
                collect.clone(),
                Box::new(on(
                    "judge",
                    json!({ "values": [[{ "line": 1, "element": "e", "message": [1] }], true, true] }),
                )),
                "a cause whose `message` is not text",
            ),
            (
                "no findings",
                failing(),
                collect.clone(),
                Box::new(on("evaluate", json!({}))),
                "the host returned no findings",
            ),
        ];
        let mut plan = failing();
        plan["base"] = json!("Mixin");
        cases.push((
            "not a base",
            plan,
            collect.clone(),
            Box::new(|_: &Value| None),
            "not a base of eess-ts's builders: Some(\"Mixin\")",
        ));
        let mut plan = failing();
        plan["hooks"] = json!(["getProject"]);
        cases.push((
            "a project that is not one",
            plan,
            collect.clone(),
            Box::new(on("hook", json!({ "value": 5 }))),
            "a project that is not one: 5",
        ));
        let mut plan = failing();
        plan["project"] = json!({ "tsConfigPath": "/stub/tsconfig.json" });
        plan["predicates"] = json!([{ "description": "named z" }]);
        cases.push((
            "no files",
            plan,
            collect.clone(),
            Box::new(on("judge", json!({ "values": [false, false, false] }))),
            "a project with no getSourceFiles(), which eess-ts reads here",
        ));
        let mut plan = failing();
        plan["expectEmpty"] = json!(true);
        plan["hooks"] = json!(["examinedUnitNoun"]);
        plan["conditions"] = json!([{ "description": "always passes", "cardinality": false }]);
        cases.push((
            "a noun that is not text",
            plan,
            collect.clone(),
            Box::new(|call: &Value| match call["call"].as_str() {
                Some("hook") => Some(json!({ "value": 5 })),
                Some("evaluate") => Some(json!({ "violations": [], "keys": [] })),
                _ => None,
            }),
            "examinedUnitNoun() of a builder written outside eess-ts answered no text: 5",
        ));
        let terminal = json!({ "base": "TerminalBuilder", "class": "T", "hooks": [], "expectEmpty": false,
            "requireNonEmpty": false, "exclusions": [], "silent": [] });
        cases.push((
            "no receipt",
            terminal.clone(),
            collect.clone(),
            Box::new(on("collect", json!({ "violations": [] }))),
            "a collectViolations() the caller wrote returned no receipt (no `examined`)",
        ));
        cases.push((
            "a terminal's elements",
            terminal.clone(),
            json!({ "subjects": true }),
            Box::new(|_: &Value| None),
            "a TerminalBuilder has no elements to hand back",
        ));
        let mut plan = failing();
        plan["project"] = Value::Null;
        cases.push((
            "select() with no project",
            plan,
            json!({ "select": true }),
            Box::new(|_: &Value| None),
            "select() of a builder with no project, which eess-ts reads here",
        ));
        let mut plan = failing();
        plan["exclusions"] = json!([{ "regex": "(" }]);
        cases.push((
            "a pattern that does not compile",
            plan,
            violations.clone(),
            Box::new(|_: &Value| None),
            "an exclusion this engine cannot read",
        ));
        let mut plan = failing();
        plan["exclusions"] = json!([5]);
        cases.push((
            "an exclusion of a number",
            plan,
            violations.clone(),
            Box::new(|_: &Value| None),
            "an exclusion that is neither text nor a pattern: 5",
        ));
        let mut plan = failing();
        plan["globs"] = json!(true);
        plan["conditions"] = json!([{ "description": "not exist", "cardinality": true }]);
        plan["predicates"] = json!([{ "description": "named z" }]);
        cases.push((
            "a cardinality rule's glob",
            plan,
            collect.clone(),
            Box::new(on("judge", json!({ "values": [false, false, false] }))),
            "whose globs() declares a glob",
        ));
        for (what, plan, request, answered, reason) in &cases {
            let (line, _) = judged_with(plan, request.clone(), answered.as_ref());
            assert_eq!(line["judged"], false, "{what}: {line}");
            assert!(
                line["reason"].as_str().is_some_and(|r| r.contains(reason)),
                "{what}: {line}"
            );
        }
        let (line, _) = judged_with(
            &failing(),
            collect,
            &on("judge", json!({ "threw": "boom" })),
        );
        assert_eq!(line, json!({ "judged": false, "threw": "boom" }));
    }

    /// The methods a class overrides, each asked when eess-ts calls it: `buildConditionContext()`
    /// (the condition is called with the class's own context), `globs()` over a project that
    /// loaded nothing (eess-ts's empty-project finding before anything is collected), and
    /// `zeroSubjectsViolation(project)` (the class's own finding, its keys as it made them). The
    /// filters read the class's severity and silent findings.
    #[test]
    fn the_methods_a_class_overrides_are_asked_when_eess_ts_calls_them() {
        let mut plan = rule_plan(
            "name matches /^a/",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        plan["hooks"] = json!(["buildConditionContext"]);
        let (line, calls) =
            judged_with(
                &plan,
                json!({ "collect": true }),
                &|call| match call["call"].as_str() {
                    Some("hook") => Some(json!({ "value": {} })),
                    Some("evaluate") => Some(json!({ "violations": [], "keys": [] })),
                    _ => None,
                },
            );
        assert_eq!(line["judged"], true, "{line}");
        let evaluated: Vec<&Value> = calls.iter().filter(|c| c["call"] == "evaluate").collect();
        assert_eq!(evaluated[0]["own"], true, "{calls:?}");
        assert!(evaluated[0].get("context").is_none(), "{calls:?}");

        let mut plan = rule_plan(
            "name matches /^a/",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        plan["hooks"] = json!(["globs"]);
        plan["project"] = json!({ "tsConfigPath": "/stub/tsconfig.json", "loaded": 0 });
        plan["id"] = json!("mine/globs");
        let (line, calls) = judged_with(&plan, json!({ "collect": true }), &|call| {
            (call["call"] == "hook").then(|| json!({ "value": 2 }))
        });
        let found = &line["receipt"]["violations"][0];
        assert_eq!(found["element"], "mine/globs", "{line}");
        assert!(
            found["message"]
                .as_str()
                .unwrap()
                .starts_with("The project loaded 0 source files (/stub/tsconfig.json)"),
            "{line}"
        );
        assert!(calls.iter().all(|c| c["call"] == "hook"), "{calls:?}");

        let mut plan = rule_plan(
            "named z",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        plan["hooks"] = json!(["zeroSubjectsViolation"]);
        let own = json!({ "value": { "rule": "r", "element": "mine", "file": "", "line": 0, "message": "nothing here" },
                          "keys": ["rule", "element", "file", "line", "message"] });
        let (line, calls) =
            judged_with(
                &plan,
                json!({ "collect": true }),
                &|call| match call["call"].as_str() {
                    Some("judge") => Some(json!({ "values": [false, false, false] })),
                    Some("hook") => Some(own.clone()),
                    _ => None,
                },
            );
        assert_eq!(
            line["receipt"]["violations"][0]["message"], "nothing here",
            "{line}"
        );
        let asked = calls.iter().find(|c| c["call"] == "hook").unwrap();
        assert_eq!(asked["project"], "own", "{asked}");

        let mut plan = rule_plan(
            "name matches /^a/",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        plan["severity"] = json!("error");
        plan["silent"] = json!([0]);
        let (line, _) = judged_with(
            &plan,
            json!({ "collect": true, "terminal": "violations" }),
            &|_| None,
        );
        let found = line["terminal"]["result"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 2, "{line}");
        assert_eq!(found[0]["severity"], "error", "{line}");
    }

    /// eess-ts's base `zeroSubjectsViolation(project)` and `zeroSubjectsAdvice()`, as an override
    /// calls them through `super` (finding 5324): the base method, its own override not asked
    /// again, every other override still asked (the base violation reads the class's
    /// `zeroSubjectsAdvice()`); the project the override handed on, one that loaded nothing
    /// giving the empty-project finding. Stock 8595143's answers over the same builders are the
    /// host case `zeroSubjects-base-methods-through-super` (`cases/host/eess-ts.json`).
    #[test]
    fn the_base_zero_subjects_methods_answer_an_override_s_super_call() {
        let mut plan = rule_plan(
            "named z",
            json!([{ "description": "always fails", "cardinality": false }]),
        );
        plan["hooks"] = json!(["zeroSubjectsViolation", "zeroSubjectsAdvice"]);
        let project = json!({ "tsConfigPath": "/stub/tsconfig.json", "loaded": 3 });
        let (line, calls) = judged_with(
            &plan,
            json!({ "base": "zeroSubjectsViolation", "project": project }),
            &|call| (call["call"] == "hook").then(|| json!({ "value": "Mine says." })),
        );
        let v = &line["value"];
        assert_eq!(
            v["message"],
            format!("Mine says. {UNSUPPRESSABLE} {DECLARE_INSTEAD}"),
            "{line}"
        );
        assert_eq!(v["element"], "that named z should always fails", "{line}");
        assert_eq!(v["bypassFilters"], true, "{line}");
        let hooks: Vec<&Value> = calls.iter().map(|c| &c["name"]).collect();
        assert_eq!(hooks, [&json!("zeroSubjectsAdvice")], "{calls:?}");

        let (line, calls) = judged_with(&plan, json!({ "base": "zeroSubjectsAdvice" }), &|_| None);
        assert!(
            line["value"]
                .as_str()
                .unwrap()
                .starts_with("This rule examined 0 subjects (the project loaded 2 files)"),
            "{line}"
        );
        assert!(calls.is_empty(), "{calls:?}");

        let empty = json!({ "tsConfigPath": "/stub/tsconfig.json", "loaded": 0 });
        let (line, _) = judged_with(
            &plan,
            json!({ "base": "zeroSubjectsViolation", "project": empty }),
            &|_| None,
        );
        assert!(
            line["value"]["message"]
                .as_str()
                .unwrap()
                .starts_with("The project loaded 0 source files (/stub/tsconfig.json)"),
            "{line}"
        );
        let (line, _) = judged_with(&plan, json!({ "base": "globs" }), &|_| None);
        assert_eq!(line["judged"], false, "{line}");
    }

    /// What a rule as declared says of itself, of every builder `proto/conformance/record/
    /// ts-outside-declared.mjs` recorded from stock eess-ts (finding 5956's step 8): its declaration
    /// as eess-ts held it, read into a plan as the host reads it, and each fact asked of the base
    /// (`{"base": <method>}`), compared with what eess-ts answered or threw. `describeRule()`'s
    /// instruction is the author's where one was declared, else the engine's; a `RuleBuilder`'s
    /// `globs()` are the host's to read.
    #[test]
    fn what_a_rule_as_declared_says_of_itself_is_eess_ts_s() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../conformance/cases/ts-outside/declared.json"
        ))
        .unwrap();
        let mut asked = 0;
        for case in recorded["cases"].as_array().unwrap() {
            let name = case["case"].as_str().unwrap();
            let Some(declared) = case.get("declared") else {
                continue;
            };
            let rule = declared.get("reachedShould").is_some();
            let metadata = &declared["metadata"];
            let plan = json!({
                "base": if rule { "RuleBuilder" } else { "TerminalBuilder" },
                "class": "Mine", "hooks": [],
                "id": metadata["id"], "reason": declared["reason"],
                "expectEmpty": declared["expectEmpty"],
                "predicates": declared["predicates"], "conditions": declared["conditions"],
                "misplaced": declared["misplaced"], "reachedShould": declared["reachedShould"],
            });
            for fact in [
                "describeRule",
                "globs",
                "assertsSomething",
                "assertionAdvice",
                "assertsCardinality",
                "declaresEmpty",
            ] {
                // A `RuleBuilder`'s globs are the host's to read; the class's own describeRule() is
                // the class's (its base, through super, is the host replay's).
                if (fact == "globs" && rule)
                    || (fact == "describeRule" && name == "super-describeRule")
                {
                    continue;
                }
                asked += 1;
                let stock = &case[fact];
                let request = json!({ "id": "(no id)", "plan": { "outside": plan }, "base": fact });
                let line = answer(&request, &plan, None, &Invocation::at("/"), Instant::now());
                if let Some(threw) = stock.get("threw") {
                    assert_eq!(line["thrown"], *threw, "{name} {fact}: {line}");
                    continue;
                }
                assert_eq!(line["judged"], true, "{name} {fact}: {line}");
                let value = &line["value"];
                let expected = &stock["value"];
                match fact {
                    "describeRule" => {
                        assert_eq!(value["rule"], expected["rule"], "{name}: {line}");
                        let imperative = match &metadata["imperative"] {
                            Value::Null => value["imperative"].clone(),
                            declared => declared.clone(),
                        };
                        assert_eq!(
                            imperative,
                            expected.get("imperative").cloned().unwrap_or(Value::Null),
                            "{name}: {line}"
                        );
                    }
                    "declaresEmpty" if expected.get("undefined").is_some() => {
                        assert_eq!(*value, Value::Null, "{name}: {line}");
                    }
                    _ => assert_eq!(value, expected, "{name} {fact}: {line}"),
                }
            }
        }
        assert_eq!(asked, 174, "facts asked");
    }

    /// A class's own `filterElements()` and `examinedUnits()` are called back where eess-ts's
    /// `collectViolations()` calls them (finding 6001): each condition is handed the list the first
    /// `filterElements()` answered, which the host holds; the units examined are the class's
    /// `examinedUnits()`, else its `filterElements()` asked again; what neither is read as by
    /// eess-ts is refused by its reason.
    #[test]
    fn a_class_s_own_filter_elements_and_examined_units_are_called_back() {
        let failing = || {
            rule_plan(
                "name matches /^a/",
                json!([{ "description": "always fails", "cardinality": false }]),
            )
        };
        let found = |n: usize| {
            json!({
                "violations": (0..n).map(|i| json!({ "rule": "r", "element": format!("e{i}"), "file": "", "line": 1, "message": "m" })).collect::<Vec<_>>(),
                "keys": (0..n).map(|_| json!(["rule", "element", "file", "line", "message"])).collect::<Vec<_>>(),
            })
        };
        // filterElements() only: asked before the conditions and again for the units; no element
        // of getElements() is asked here (the class's own asks them through super).
        let mut plan = failing();
        plan["hooks"] = json!(["filterElements"]);
        let asked = std::cell::Cell::new(0);
        let (line, calls) =
            judged_with(
                &plan,
                json!({ "collect": true }),
                &|call| match call["call"].as_str() {
                    Some("filtered") => {
                        asked.set(asked.get() + 1);
                        Some(json!({ "count": if asked.get() == 1 { 2 } else { 5 } }))
                    }
                    Some("evaluate") => Some(found(2)),
                    _ => None,
                },
            );
        assert_eq!(line["judged"], true, "{line}");
        assert_eq!(line["receipt"]["examined"], 5, "{line}");
        assert_eq!(line["receipt"]["violations"].as_array().unwrap().len(), 2);
        let kinds: Vec<&Value> = calls.iter().map(|c| &c["call"]).collect();
        assert_eq!(kinds, ["filtered", "evaluate", "filtered"], "{calls:?}");
        assert_eq!(calls[1]["filtered"], true, "{calls:?}");
        assert!(calls[1].get("elements").is_none(), "{calls:?}");

        // An empty list: eess-ts's empty selection, its units the list asked again.
        let (line, calls) = judged_with(&plan, json!({ "collect": true }), &|call| {
            (call["call"] == "filtered").then(|| json!({ "count": 0 }))
        });
        assert_eq!(line["receipt"]["examined"], 0, "{line}");
        assert_eq!(
            line["receipt"]["violations"][0]["rule"],
            "that name matches /^a/ should always fails"
        );
        assert_eq!(
            calls.iter().filter(|c| c["call"] == "filtered").count(),
            2,
            "{calls:?}"
        );

        // Each call of a kind named answered as named; `request` the rest of the request.
        let answering = |plan: &Value, request: Value, answers: &[(&str, Value)]| {
            judged_with(plan, request, &|call| {
                answers
                    .iter()
                    .find(|(kind, _)| call["call"] == *kind)
                    .map(|(_, answer)| answer.clone())
            })
        };
        let collect = || json!({ "collect": true });

        // examinedUnits(): the class's own, after the conditions, whatever the selection.
        let mut plan = failing();
        plan["hooks"] = json!(["examinedUnits"]);
        let (line, calls) = answering(
            &plan,
            collect(),
            &[("hook", json!({ "value": 7 })), ("evaluate", found(2))],
        );
        assert_eq!(line["receipt"]["examined"], 7, "{line}");
        assert_eq!(calls.last().unwrap()["name"], "examinedUnits", "{calls:?}");
        assert_eq!(
            calls.iter().filter(|c| c["call"] == "elements").count(),
            1,
            "{calls:?}"
        );

        // Both: the class's examinedUnits() alone counts; filterElements() is asked once.
        plan["hooks"] = json!(["filterElements", "examinedUnits"]);
        let (line, calls) = answering(
            &plan,
            collect(),
            &[
                ("filtered", json!({ "count": 1 })),
                ("hook", json!({ "value": 30 })),
                ("evaluate", found(1)),
            ],
        );
        assert_eq!(line["receipt"]["examined"], 30, "{line}");
        let kinds: Vec<&Value> = calls.iter().map(|c| &c["call"]).collect();
        assert_eq!(kinds, ["filtered", "evaluate", "hook"], "{calls:?}");

        // Through super: the base collectViolations() calls the class's own as eess-ts's does.
        plan["hooks"] = json!(["filterElements", "collectViolations"]);
        let (line, calls) = answering(
            &plan,
            json!({ "base": "collectViolations" }),
            &[("filtered", json!({ "count": 1 })), ("evaluate", found(1))],
        );
        assert_eq!(line["value"]["examined"], 1, "{line}");
        assert!(calls.iter().all(|c| c["call"] != "collect"), "{calls:?}");

        // What eess-ts would read otherwise is refused by its reason.
        for (hooks, kind, answered, reason) in [
            (
                "filterElements",
                "filtered",
                json!({ "count": null, "type": "object" }),
                "answered no array (object)",
            ),
            (
                "examinedUnits",
                "hook",
                json!({ "value": 2.5 }),
                "answered 2.5, not a whole number",
            ),
            (
                "examinedUnits",
                "hook",
                json!({ "value": null }),
                "answered null, not a whole number",
            ),
        ] {
            let mut plan = failing();
            plan["hooks"] = json!([hooks]);
            let (line, _) = answering(
                &plan,
                collect(),
                &[(kind, answered), ("evaluate", found(2))],
            );
            assert_eq!(line["judged"], false, "{line}");
            assert!(
                line["reason"].as_str().unwrap().contains(reason),
                "{reason}: {line}"
            );
        }

        // subjects() and select() are eess-ts's own partition: an override is the host's to call.
        let mut plan = failing();
        plan["hooks"] = json!(["filterElements", "examinedUnits"]);
        let (line, calls) = judged_with(&plan, json!({ "subjects": true }), &|_| None);
        assert_eq!(line["elements"], json!([0, 2]), "{line}");
        assert!(
            calls
                .iter()
                .all(|c| c["call"] == "elements" || c["call"] == "judge"),
            "{calls:?}"
        );
    }
}
