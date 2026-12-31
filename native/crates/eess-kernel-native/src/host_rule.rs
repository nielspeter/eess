//! The kernel's own rules whose elements are the host's (finding 4630): `correspondence()` and a
//! builder that extends the kernel's `RuleBuilder` or `TerminalBuilder` outside eess. The kernel
//! judges them: the selection, `examined`, the undecided findings, the assertion gate, the matching
//! and the vacuity answers are its own; every function the caller wrote (`getElements()`, a
//! predicate's `test` and `undecided`, a condition's `evaluate`, `identify`, a key, `matchBy`,
//! `suggest`, a relation, an overridden `collectViolations()` or hook) is called back on the host
//! (ADR-025 clause 6). An element is its index in the list the host holds.
//!
//! The plan (`rule`, `correspondence.ts`, `rule-builder.ts`, `terminal-builder.ts`):
//!
//!   {"kind": "rule" | "collected" | "correspondence", "class", "describe": {"rule", "id"?},
//!    "reason"?, "id"?, "suggestion"?, "docs"?, "expectEmpty"?, "hooks": [<name>…],
//!    "rule":  "elements", "predicates": [{"description"}…], "conditions": [{"description",
//!             "cardinality"}…], "reachedShould", "misplaced": [<text>…], "assertsSomething"?,
//!             "advice"?, "context"?
//!    "correspondence": "left"/"right": {"label", "ids": [<identity>…], "sourceEmpty"}, "matchBy",
//!             "suggest": {"left", "right"}, "checks": [{"check": "complete" | "relations",
//!             "direction"}…]}
//!
//! `hooks` names the methods the builder overrides, which are called back when the kernel would
//! call them (`sourceEmpty`, `deadGlob`, `fault`, `cardinality`); every other is the kernel's own.
//! A `RuleBuilder` whose `collectViolations()` is its own (`collected`) has it called back whole.
//!
//! The host's calls: `{"call": "select"}` → `{"admitted": [<element>…], "undecided":
//! [<undecided>…]}`; `{"call": "evaluate", "fn", "elements", "context"}` and `{"call": "collect"}`
//! → `{"violations", "keys", "evidence"?}`, or `{"plain": <n>, "evidence"?}` where every one of
//! the `n` findings is plainly a finding the kernel would read and none bypasses the filters (the
//! kernel reads nothing of them here, so the host sends none, finding 6184); `{"call": "hook",
//! "name"}` → `{"value"}`;
//! `{"call": "identify" | "key" | "relations", "side", "elements"}` → `{"values"}`;
//! `{"call": "match", "pairs": [[l, r]…]}` → `{"values": [bool…]}`; `{"call": "suggest", "side",
//! "element"}` → `{"value"}`. Any of them → `{"threw"}`: the function threw.
//!
//! The answer names each finding as the host's own (`{"host": i}`, the `i`-th finding the host's
//! functions returned, in the order returned, so the host keeps its object; `{"host": i, "to": j}`
//! the `i`-th to the one before the `j`-th, finding 6184) or one the kernel made (`{"violation"}`,
//! with its keys).
//!
//! A host that keeps a rule as the steps it was written with (Python's, plan 1075) has no fields to
//! read those facts from. Its request ([`answer_read`]) holds a correspondence's steps after its
//! head (`"steps"`, in the plan) and asks for the rule's context (`"context": true`), the two
//! together: the kernel reads the steps once ([`written`]) for what the plan otherwise says as
//! facts (its `describe` too) and for what the rule is filtered by, and answers as every dialect's engine answers a
//! request with `context` ([`terminal_answer`]): the receipt before the filters and the rule the
//! kernel's `terminal` filters it by, which the host hands on unread. Its `host` says whose words a
//! finding of the kernel's own is said in.
use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::collect_result::{CollectResult, Evidence, with_source_empty};
use crate::filters::{Exclusion, RuleContext, Silence};
use crate::notes::Looked;
use crate::recorded_rule::{
    ConditionContext, RuleStep, read_rule_steps, stopped_answer, terminal_answer,
};
use crate::terminal::assertion_advice;
use crate::undecided::Undecided;
use crate::vacuity::{
    RuleFacts, cardinality_selector_fault_violation, dead_glob_violation,
    expired_expect_empty_violation, unmet_expect_non_empty_violation, zero_examined_violation,
    zero_loaded_source_violation,
};
use crate::violation::{Violation, from_host, host_answer, member_keys, written_keys};
use crate::words::{TYPESCRIPT, Words};

/// The host the caller's functions are called back on: one JSON value in, one out (`Err`: the host
/// could not answer).
pub type Host<'a> = dyn FnMut(Value) -> Result<Value, String> + 'a;

/// [`Host`], its answer the text the host wrote, which the kernel reads ([`judge_read`]): a call
/// that returns findings is read straight into them (finding 6184).
pub type HostText<'a> = dyn FnMut(Value) -> Result<String, String> + 'a;

/// Why a rule was not judged: refused by name, or a function the caller wrote threw.
#[derive(Debug)]
pub enum Stopped {
    Refused(String),
    Threw(String),
}

/// A finding of the receipt: one the host's functions returned (its index among all they returned),
/// `count` of them from an index that the host answered as plain findings, of which the kernel
/// reads nothing ([`FindingsAnswer::Plain`]), or one the kernel made.
enum Found {
    Host(usize, Violation),
    Plain { from: usize, count: usize },
    Made(Violation),
}

impl Found {
    /// The finding as the kernel read it: none for plain findings, which it does not read.
    fn violation(&self) -> Option<&Violation> {
        match self {
            Found::Host(_, v) | Found::Made(v) => Some(v),
            Found::Plain { .. } => None,
        }
    }
}

/// The answer's findings: each run of the host's own, numbered one after another, as one
/// (`{"host": i, "to": j}`, a single one `{"host": i}`), and each the kernel made as its object.
fn answers(found: &[Found]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    let close = |run: Option<(usize, usize)>, out: &mut Vec<Value>| match run {
        Some((from, to)) if to == from + 1 => out.push(json!({ "host": from })),
        Some((from, to)) => out.push(json!({ "host": from, "to": to })),
        None => {}
    };
    for f in found {
        let (from, count) = match f {
            Found::Host(at, _) => (*at, 1),
            Found::Plain { from, count } => (*from, *count),
            Found::Made(v) => {
                close(run.take(), &mut out);
                out.push(json!({ "violation": host_answer(v) }));
                continue;
            }
        };
        if count == 0 {
            continue;
        }
        run = match run {
            Some((start, to)) if to == from => Some((start, to + count)),
            other => {
                close(other, &mut out);
                Some((from, from + count))
            }
        };
    }
    close(run, &mut out);
    out
}

struct Asker<'h, 'a> {
    host: &'h mut HostText<'a>,
    returned: usize,
}

/// A host's answer to a call that returns findings (`evaluate`, `collect`): read straight into its
/// findings where it is plainly a list of them with their keys, or as any answer is read.
enum FindingsAnswer {
    Read {
        violations: Vec<Violation>,
        keys: Vec<Vec<String>>,
        evidence: Option<Value>,
    },
    /// `{"plain": n}`: `n` findings, each plainly one the kernel reads, none bypassing the filters;
    /// the kernel reads nothing of them at this stage, so the host sent none.
    Plain {
        count: usize,
        evidence: Option<Value>,
    },
    Value(Value),
}

impl FindingsAnswer {
    fn evidence(&self) -> Option<&Value> {
        match self {
            FindingsAnswer::Read { evidence, .. } | FindingsAnswer::Plain { evidence, .. } => {
                evidence.as_ref()
            }
            FindingsAnswer::Value(answer) => answer.get("evidence"),
        }
    }
}

/// An answer of findings as the host writes one: every finding with the keys of its object, and no
/// `threw`. Read straight from the text, a finding costs no `Value` of its own (finding 6184: 100,000
/// findings read into `Value`s, each an `IndexMap`, took most of a rule's time and memory). An answer
/// this does not read (a member the host holds, a finding without its keys, a key given twice) is
/// read as any answer is, so what is read is the same.
#[derive(serde::Deserialize)]
struct PlainFindings {
    #[serde(default)]
    violations: Option<Vec<Violation>>,
    #[serde(default)]
    keys: Option<Vec<Vec<String>>>,
    #[serde(default)]
    plain: Option<usize>,
    #[serde(default)]
    evidence: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    threw: Option<Value>,
}

/// A member that is there, `null` included, as `Some`.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(Some)
}

impl Asker<'_, '_> {
    /// The host's answer to `call`, read: an answer that is not JSON is one the host could not give,
    /// and a `threw` stops the rule.
    fn ask(&mut self, call: Value) -> Result<Value, Stopped> {
        let text = (self.host)(call).map_err(Stopped::Refused)?;
        Self::answer_of(&text)
    }

    fn answer_of(text: &str) -> Result<Value, Stopped> {
        let answer: Value = serde_json::from_str(text)
            .map_err(|e| refused(format!("the host's answer is not JSON: {e}")))?;
        if let Some(threw) = answer.get("threw") {
            return Err(Stopped::Threw(threw.as_str().unwrap_or("").to_string()));
        }
        Ok(answer)
    }

    /// [`Asker::ask`] of a call that returns findings.
    fn ask_findings(&mut self, call: Value) -> Result<FindingsAnswer, Stopped> {
        let text = (self.host)(call).map_err(Stopped::Refused)?;
        match serde_json::from_str::<PlainFindings>(&text) {
            Ok(PlainFindings {
                violations: None,
                keys: None,
                plain: Some(count),
                evidence,
                threw: None,
            }) => Ok(FindingsAnswer::Plain { count, evidence }),
            Ok(PlainFindings {
                violations: Some(violations),
                keys: Some(keys),
                plain: None,
                evidence,
                threw: None,
            }) if keys.len() >= violations.len() => Ok(FindingsAnswer::Read {
                violations,
                keys,
                evidence,
            }),
            _ => Self::answer_of(&text).map(FindingsAnswer::Value),
        }
    }

    /// The findings of a host's answer, each numbered in the order returned.
    fn findings_of(&mut self, answer: FindingsAnswer) -> Result<Vec<Found>, Stopped> {
        match answer {
            FindingsAnswer::Value(answer) => self.findings(&answer),
            FindingsAnswer::Plain { count, .. } => {
                let from = self.returned;
                self.returned += count;
                Ok(vec![Found::Plain { from, count }])
            }
            FindingsAnswer::Read {
                violations, keys, ..
            } => {
                let mut out = Vec::with_capacity(violations.len());
                for (mut violation, keys) in violations.into_iter().zip(keys) {
                    violation.keys = Some(member_keys(keys.iter().map(String::as_str)));
                    out.push(Found::Host(self.returned, violation));
                    self.returned += 1;
                }
                Ok(out)
            }
        }
    }

    /// `values`, one per element asked.
    fn values(&mut self, call: Value, asked: usize) -> Result<Vec<Value>, Stopped> {
        let answer = self.ask(call)?;
        match answer.get("values").and_then(Value::as_array) {
            Some(values) if values.len() == asked => Ok(values.clone()),
            _ => Err(refused(format!(
                "the host answered {asked} elements with something else: {answer}"
            ))),
        }
    }

    /// The findings a host's function returned, each numbered in the order returned.
    fn findings(&mut self, answer: &Value) -> Result<Vec<Found>, Stopped> {
        let empty = Vec::new();
        let given = answer
            .get("violations")
            .and_then(Value::as_array)
            .ok_or_else(|| refused(format!("the host returned no findings: {answer}")))?;
        let keys = answer
            .get("keys")
            .and_then(Value::as_array)
            .unwrap_or(&empty);
        let mut out = Vec::with_capacity(given.len());
        for (i, v) in given.iter().enumerate() {
            let violation = from_host(v, keys.get(i)).map_err(Stopped::Refused)?;
            out.push(Found::Host(self.returned, violation));
            self.returned += 1;
        }
        Ok(out)
    }

    fn hook(&mut self, name: &str) -> Result<Value, Stopped> {
        Ok(self
            .ask(json!({ "call": "hook", "name": name }))?
            .get("value")
            .cloned()
            .unwrap_or(Value::Null))
    }
}

/// A number of elements as a receipt counts it (`examined`, `undecided`).
fn count(elements: usize) -> i64 {
    i64::try_from(elements).unwrap_or(i64::MAX)
}

fn refused(detail: impl Into<String>) -> Stopped {
    Stopped::Refused(detail.into())
}

fn text(plan: &Value, key: &str) -> Option<String> {
    plan.get(key).and_then(Value::as_str).map(str::to_string)
}

/// What the terminal reads of the builder: its facts, its declaration, its overridden hooks.
struct Rule {
    class: String,
    describe: String,
    describe_id: Option<String>,
    describe_asked: bool,
    reason: Option<String>,
    id: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
    expect_empty: Option<bool>,
    hooks: HashSet<String>,
    /// The words a finding of the kernel's own is said in: the request's host's.
    words: Words,
}

impl Rule {
    fn of(plan: &Value, words: &Words) -> Self {
        let describe = plan.get("describe").unwrap_or(&Value::Null);
        Rule {
            words: words.clone(),
            class: text(plan, "class").unwrap_or_default(),
            describe: text(describe, "rule").unwrap_or_default(),
            describe_id: text(describe, "id"),
            describe_asked: describe["ask"] == true,
            reason: text(plan, "reason"),
            id: text(plan, "id"),
            suggestion: text(plan, "suggestion"),
            docs: text(plan, "docs"),
            expect_empty: plan.get("expectEmpty").and_then(Value::as_bool),
            hooks: plan
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        }
    }
    fn facts<'a>(&'a self, described: &'a str, id: Option<&'a str>) -> RuleFacts<'a> {
        RuleFacts {
            rule: Some(described),
            id,
            class_name: &self.class,
            reason: self.reason.as_deref(),
            words: &self.words,
        }
    }
    /// `describeRule()`'s `rule` and `id`: the plan's, or, where the plan asks for them
    /// (`{"describe": {"ask": true}}`, finding 6202), the host's `describeRule()` called now.
    fn described(&self, asker: &mut Asker<'_, '_>) -> Result<(String, Option<String>), Stopped> {
        if !self.describe_asked {
            return Ok((self.describe.clone(), self.describe_id.clone()));
        }
        let said = asker.ask(json!({ "call": "describe" }))?;
        Ok((text(&said, "rule").unwrap_or_default(), text(&said, "id")))
    }
    fn overrides(&self, hook: &str) -> bool {
        self.hooks.contains(hook)
    }
}

/// `ConditionContext`, as `conditionContextFrom` makes it (or as an overriding builder made it).
#[derive(Clone, Default)]
struct Context {
    rule: String,
    because: Option<String>,
    rule_id: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
    words: Words,
}

impl Context {
    fn json(&self) -> Value {
        ConditionContext {
            rule: &self.rule,
            because: self.because.as_deref(),
            rule_id: self.rule_id.as_deref(),
            suggestion: self.suggestion.as_deref(),
            docs: self.docs.as_deref(),
        }
        .json()
    }
}

/// What a finding of a correspondence, and its entry in a run's report, call the rule.
const CORRESPONDENCE: &str = "correspondence";

/// `violationFor`'s keys (`correspondence.ts`), in its order.
const VIOLATION_FOR: [&str; 7] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "codeFrame",
];

/// `undecidedViolations(undecided, context, already)`: one unsuppressable finding per cause, but for
/// one an unsuppressable finding of `already` (or an earlier cause) already says.
fn undecided_violations(
    undecided: &[Undecided],
    context: &Context,
    already: &[Found],
) -> Vec<Found> {
    // Plain findings never bypass the filters, so none of them is one this reads.
    let already: Vec<&Violation> = already.iter().filter_map(Found::violation).collect();
    let rule = crate::undecided::RuleOf {
        rule: &context.rule,
        rule_id: context.rule_id.as_deref(),
        because: context.because.as_deref(),
        docs: context.docs.as_deref(),
        words: &context.words,
    };
    crate::undecided::undecided_violations(undecided, &rule, &already)
        .into_iter()
        .map(Found::Made)
        .collect()
}

/// `assertionLessViolation(ruleId, advice)`
fn assertion_less(rule_id: &str, advice: &str) -> Found {
    Found::Made(crate::terminal::assertion_less_violation(rule_id, advice))
}

/// `ruleDescriptionOf(predicates, conditions)`
fn description_of(predicates: &[String], conditions: &[String]) -> String {
    rule_description_of(predicates, conditions, None)
}

/// `ruleDescriptionOf(predicates, conditions, subject?)`: the rule's English sentence from the
/// descriptions it declared, opened by the builder's noun where it has one (`schema`,
/// `resolvers`); an empty list contributes no clause.
pub fn rule_description_of(
    predicates: &[String],
    conditions: &[String],
    subject: Option<&str>,
) -> String {
    let mut parts: Vec<String> = subject.map(str::to_string).into_iter().collect();
    let p = predicates.join(" and ");
    if !p.is_empty() {
        parts.push(format!("that {p}"));
    }
    let c = conditions.join(" and ");
    if !c.is_empty() {
        parts.push(format!("should {c}"));
    }
    parts.join(" ")
}

fn descriptions(plan: &Value, key: &str) -> Vec<String> {
    plan.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| text(p, "description").unwrap_or_default())
        .collect()
}

fn index_list(elements: &[usize]) -> Value {
    Value::from(elements.to_vec())
}

fn undecided_of(value: &Value) -> Result<Undecided, Stopped> {
    let field = |k: &str| {
        value
            .get(k)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| refused(format!("an undecided cause with no `{k}`: {value}")))
    };
    Ok(Undecided {
        file: field("file")?,
        line: value
            .get("line")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| refused(format!("an undecided cause with no line: {value}")))?,
        element: field("element")?,
        message: field("message")?,
        advice: None,
    })
}

/// What `collectViolations()` collected: its findings and its evidence.
type Collected = (Vec<Found>, Evidence);

/// `partition(getElements(), predicates)`: the elements every predicate admits, and the causes of
/// those no predicate could judge, asked of the host whole (`{"call": "select"}`, finding 5586). The
/// host's `partition` runs the kernel's instruction list for it (`undecided::list`, as JavaScript,
/// ADR-025 amendment 3), which calls the caller's functions element by element, in stock's order and
/// number, so a predicate that throws, counts or logs its calls sees what it sees under stock eess.
fn partition(
    plan: &Value,
    asker: &mut Asker<'_, '_>,
) -> Result<(Vec<usize>, Vec<Undecided>), Stopped> {
    let elements = plan
        .get("elements")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| refused("a rule with no element count"))?;
    let answer = asker.ask(json!({ "call": "select" }))?;
    let list = |key: &str| {
        answer
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| refused(format!("the host selected with no `{key}`: {answer}")))
    };
    let admitted = list("admitted")?
        .iter()
        .map(|v| {
            v.as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n < elements)
                .ok_or_else(|| refused(format!("the host admitted no element of the rule: {v}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let undecided = list("undecided")?
        .iter()
        .map(undecided_of)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((admitted, undecided))
}

/// `RuleBuilder.collectViolations()`, the kernel's own, over the host's `getElements()`.
fn collect_rule(
    rule: &Rule,
    plan: &Value,
    asker: &mut Asker<'_, '_>,
) -> Result<Collected, Stopped> {
    let (filtered, undecided) = partition(plan, asker)?;
    let predicates = descriptions(plan, "predicates");
    let condition_names = descriptions(plan, "conditions");
    let examined = count(filtered.len());
    let description = description_of(&predicates, &condition_names);
    let context = context_of(rule, plan, &description);
    let unread = undecided_violations(&undecided, &context, &[]);
    // Nothing was admitted: `examined` is 0, the default, in both receipts below.
    if filtered.is_empty() {
        if !unread.is_empty() {
            let n = unread.len();
            return Ok(receipt(unread, 0, n));
        }
        return nothing_selected(rule, asker);
    }
    let misplaced: Vec<String> = plan
        .get("misplaced")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let asserts_something = plan
        .get("assertsSomething")
        .and_then(Value::as_bool)
        .unwrap_or(!condition_names.is_empty() && misplaced.is_empty());
    if !asserts_something && rule.expect_empty.is_none() {
        let n = unread.len();
        let mut out = vec![asserts_nothing(
            rule,
            plan,
            &description,
            &misplaced,
            condition_names.len(),
        )];
        out.extend(unread);
        return Ok(receipt(out, examined, n));
    }
    let mut violations: Vec<Found> = Vec::new();
    for fn_at in 0..condition_names.len() {
        let answer = asker.ask_findings(json!({
            "call": "evaluate",
            "fn": fn_at,
            "elements": index_list(&filtered),
            "context": context.json(),
        }))?;
        // The first condition's findings are the list itself, not copied into an empty one.
        let found = asker.findings_of(answer)?;
        if violations.is_empty() {
            violations = found;
        } else {
            violations.extend(found);
        }
    }
    let fresh = undecided_violations(&undecided, &context, &violations);
    let n = fresh.len();
    violations.extend(fresh);
    Ok(receipt(violations, examined, n))
}

/// What a receipt holds: its findings, `examined`, and how many subjects were undecided.
fn receipt(found: Vec<Found>, examined: i64, undecided: usize) -> Collected {
    (
        found,
        Evidence {
            examined,
            undecided: count(undecided),
            ..Evidence::default()
        },
    )
}

/// The `ConditionContext` the conditions are evaluated with: the one the plan carries (an
/// overriding builder made it), or `conditionContextFrom` the rule.
fn context_of(rule: &Rule, plan: &Value, description: &str) -> Context {
    match plan.get("context") {
        Some(given) if given.is_object() => Context {
            rule: text(given, "rule").unwrap_or_default(),
            because: text(given, "because"),
            rule_id: text(given, "ruleId"),
            suggestion: text(given, "suggestion"),
            docs: text(given, "docs"),
            words: rule.words.clone(),
        },
        _ => Context {
            rule: description.to_string(),
            because: rule.reason.clone(),
            rule_id: rule.id.clone(),
            suggestion: rule.suggestion.clone(),
            docs: rule.docs.clone(),
            words: rule.words.clone(),
        },
    }
}

/// A selection that admitted nothing and left nothing undecided: no finding, and what the
/// builder's own hooks say of its source (`sourceEmpty`, then `deadGlob`).
fn nothing_selected(rule: &Rule, asker: &mut Asker<'_, '_>) -> Result<Collected, Stopped> {
    let source_empty = rule.overrides("sourceEmpty") && asker.hook("sourceEmpty")? == true;
    let dead_glob = if source_empty || !rule.overrides("deadGlob") {
        None
    } else {
        asker.hook("deadGlob")?.as_str().map(str::to_string)
    };
    Ok((
        Vec::new(),
        Evidence {
            source_empty,
            dead_glob,
            ..Evidence::default()
        },
    ))
}

/// `assertionLessViolation` for a rule that selects subjects and asserts nothing about them, named
/// by its id or its description, with the plan's advice or `assertionAdviceFor`'s.
fn asserts_nothing(
    rule: &Rule,
    plan: &Value,
    description: &str,
    misplaced: &[String],
    conditions: usize,
) -> Found {
    let rule_id = rule.id.clone().unwrap_or_else(|| {
        if description.is_empty() {
            "unnamed".to_string()
        } else {
            description.to_string()
        }
    });
    let advice = text(plan, "advice").unwrap_or_else(|| {
        assertion_advice(
            plan.get("reachedShould").and_then(Value::as_bool) == Some(true),
            misplaced,
            conditions,
        )
    });
    assertion_less(&rule_id, &advice)
}

/// An overridden `collectViolations()`, called back whole: its findings and its evidence.
fn collect_host(asker: &mut Asker<'_, '_>) -> Result<Collected, Stopped> {
    let answer = asker.ask_findings(json!({ "call": "collect" }))?;
    let evidence: Evidence = match answer.evidence() {
        Some(e) if e.get("examined").is_some_and(Value::is_number) => {
            serde_json::from_value(e.clone()).map_err(|e| refused(e.to_string()))?
        }
        _ => {
            return Err(refused(
                "a collectViolations() the caller wrote returned no receipt (no `examined`)",
            ));
        }
    };
    Ok((asker.findings_of(answer)?, evidence))
}

/// One side of a correspondence.
struct Side {
    name: &'static str,
    label: String,
    /// Each element's identity: equal for the same object given twice.
    ids: Vec<u64>,
    source_empty: bool,
}

impl Side {
    /// What a run calls it: its label, or which side it is where its author gave it none.
    fn called(&self) -> &str {
        if self.label.is_empty() {
            self.name
        } else {
            &self.label
        }
    }

    fn of(plan: &Value, name: &'static str) -> Result<Self, Stopped> {
        let side = plan
            .get(name)
            .ok_or_else(|| refused(format!("a correspondence with no {name} side")))?;
        Ok(Side {
            name,
            label: text(side, "label").unwrap_or_default(),
            ids: side
                .get("ids")
                .and_then(Value::as_array)
                .ok_or_else(|| refused(format!("a {name} side with no elements")))?
                .iter()
                .map(|i| i.as_u64().unwrap_or(0))
                .collect(),
            source_empty: side.get("sourceEmpty").and_then(Value::as_bool) == Some(true),
        })
    }
}

/// `ElementInfo`: `identify(element)`.
#[derive(Clone)]
struct Info {
    name: String,
    file: Option<String>,
    line: Option<u32>,
}

/// What the host's functions answered of a correspondence, each asked once.
struct Asked {
    infos: HashMap<(&'static str, usize), Info>,
}

impl Asked {
    fn identify(
        &mut self,
        asker: &mut Asker<'_, '_>,
        side: &Side,
        elements: &[usize],
    ) -> Result<(), Stopped> {
        let wanted: Vec<usize> = elements
            .iter()
            .copied()
            .filter(|e| !self.infos.contains_key(&(side.name, *e)))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let values = asker.values(
            json!({ "call": "identify", "side": side.name, "elements": index_list(&wanted) }),
            wanted.len(),
        )?;
        for (e, v) in wanted.into_iter().zip(values) {
            let name = v
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| refused(format!("an identify() that named no string: {v}")))?;
            self.infos.insert(
                (side.name, e),
                Info {
                    name: name.to_string(),
                    file: v.get("file").and_then(Value::as_str).map(str::to_string),
                    line: v
                        .get("line")
                        .and_then(Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok()),
                },
            );
        }
        Ok(())
    }
    fn info(&self, side: &Side, element: usize) -> Info {
        self.infos
            .get(&(side.name, element))
            .cloned()
            .unwrap_or(Info {
                name: String::new(),
                file: None,
                line: None,
            })
    }
}

/// `matchSelections(left, right, …)`: the pairs, in order, and which elements of each side are
/// unmatched or (left) ambiguous. A set is by identity, as JavaScript's `Set` of objects is.
type Matched = crate::matching::Paired;

/// The reason a refusal opens with where a function of the caller's answered another kind than its
/// place takes (ADR-025 clause 5's `value-not-data`, as a text that says why in one piece names its
/// reason: `rule_file.rs`); a host declines the rule by it.
const NOT_DATA: &str = "value-not-data";

/// What a function of the caller's is to answer, by its place in a correspondence.
const A_KEY: &str = "`keyBy` answers a text for each element, as `identify` answers its `name`";
const A_MATCH: &str = "`matchBy` answers true or false of each pair";
const RELATIONS: &str = "each function of `preserveRelations()` answers a list of texts for each element, an empty one for an element related to nothing";

/// A function of the caller's answered `what`, which its place does not take (bugs 1076 and 1077,
/// as bug 1040 for eess-crossvalidate's): refused by name, and never read as no key, no match or no
/// relation, for the rule would then be judged by what no function said. `takes` says what it
/// answers.
fn not_taken(what: impl std::fmt::Display, takes: &str) -> Stopped {
    refused(format!(
        "{NOT_DATA}: {what}. In a correspondence, {takes}. An answer of another kind is not read as none, since the rule would be judged without what it was asked of: correct the function."
    ))
}

/// A value a function answered, as a refusal shows it: by its kind, and what it says where that is short.
fn shown(value: &Value) -> String {
    match value {
        Value::String(_) => format!("the text {value}"),
        Value::Number(number) => format!("the number {number}"),
        Value::Array(_) => "a list".to_owned(),
        Value::Object(_) => "an object".to_owned(),
        other => other.to_string(),
    }
}

fn strings(values: Vec<Value>, what: &str, takes: &str) -> Result<Vec<String>, Stopped> {
    values
        .into_iter()
        .map(|v| match v {
            Value::String(s) => Ok(s),
            other => Err(not_taken(
                format_args!("{what} that is not a string: {other}"),
                takes,
            )),
        })
        .collect()
}

/// Whether each pair matches, as the host answered it: `true` or `false`, and nothing else. A host
/// that reads its caller's answer by its truth (TypeScript's) sends these; any other value is a
/// function's answer of another kind, and read as "no match" it left a rule of relations alone with
/// nothing to compare, which is a pass (bug 1076).
fn matches(values: &[Value]) -> Result<Vec<bool>, Stopped> {
    values
        .iter()
        .map(|v| {
            v.as_bool().ok_or_else(|| {
                not_taken(
                    format_args!("a match that is neither true nor false: {}", shown(v)),
                    A_MATCH,
                )
            })
        })
        .collect()
}

fn match_sides(
    asker: &mut Asker<'_, '_>,
    left: &Side,
    right: &Side,
    match_by: bool,
) -> Result<Matched, Stopped> {
    let (nl, nr) = (left.ids.len(), right.ids.len());
    if match_by {
        let mut asked = Vec::with_capacity(nl * nr);
        for l in 0..nl {
            for r in 0..nr {
                asked.push(json!([l, r]));
            }
        }
        let values = asker.values(json!({ "call": "match", "pairs": asked }), nl * nr)?;
        let matched = matches(&values)?;
        return Ok(crate::matching::pair_by_predicate(
            &left.ids, &right.ids, &matched,
        ));
    }
    let keys = |asker: &mut Asker<'_, '_>, side: &Side| -> Result<Vec<String>, Stopped> {
        let all: Vec<usize> = (0..side.ids.len()).collect();
        let values = asker.values(
            json!({ "call": "key", "side": side.name, "elements": index_list(&all) }),
            all.len(),
        )?;
        strings(values, "a key", A_KEY)
    };
    let left_keys = keys(asker, left)?;
    let right_keys = keys(asker, right)?;
    Ok(crate::matching::pair_by_keys(&left_keys, &right_keys))
}

fn correspondence_violation(info: &Info, message: String, rule_id: Option<&str>) -> Found {
    let mut v = Violation {
        rule: CORRESPONDENCE.to_string(),
        rule_id: rule_id.map(str::to_string),
        element: info.name.clone(),
        file: info
            .file
            .clone()
            .unwrap_or_else(|| "<selection>".to_string()),
        line: info.line.unwrap_or(0),
        message,
        ..Violation::default()
    };
    v.keys = Some(written_keys(&VIOLATION_FOR, &v));
    Found::Made(v)
}

#[derive(Clone, Copy, PartialEq)]
enum Direction {
    LeftToRight,
    RightToLeft,
    Both,
}

fn direction_of(check: &Value) -> Result<Direction, Stopped> {
    match check.get("direction").and_then(Value::as_str) {
        None | Some("both") => Ok(Direction::Both),
        Some("left-to-right") => Ok(Direction::LeftToRight),
        Some("right-to-left") => Ok(Direction::RightToLeft),
        // `completeness` compares to the two one-way names only: any other reads as both.
        Some(_) => Ok(Direction::Both),
    }
}

/// `CorrespondenceBuilder.collectViolations()`: each check over the two sides, summed, and a side
/// whose source loaded nothing outranking what the join examined.
fn collect_correspondence(
    rule: &Rule,
    plan: &Value,
    asker: &mut Asker<'_, '_>,
) -> Result<Collected, Stopped> {
    let match_by = plan.get("matchBy").and_then(Value::as_bool) == Some(true);
    let suggests = |side: &str| plan["suggest"][side].as_bool() == Some(true);
    let checks = plan
        .get("checks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut join = Join {
        left: Side::of(plan, "left")?,
        right: Side::of(plan, "right")?,
        suggests: (suggests("left"), suggests("right")),
        rule_id: rule.id.as_deref(),
        asked: Asked {
            infos: HashMap::new(),
        },
        out: Vec::new(),
        examined: 0,
    };
    // The sides are matched once, when the first check asks for it.
    let mut matched: Option<Matched> = None;
    for check in &checks {
        let direction = direction_of(check)?;
        let m = match matched.take() {
            Some(m) => m,
            None => match_sides(asker, &join.left, &join.right, match_by)?,
        };
        match check.get("check").and_then(Value::as_str) {
            Some("complete") => join.complete(asker, &m, direction)?,
            Some("relations") if direction != Direction::RightToLeft => {
                let at = check.get("fn").cloned().unwrap_or(Value::Null);
                join.related(asker, &m, &at)?;
            }
            Some("relations") => {}
            other => return Err(refused(format!("not a correspondence check: {other:?}"))),
        }
        matched = Some(m);
    }
    Ok(join.receipt())
}

/// A correspondence being judged: its two sides, what the host has told of their elements, and
/// the findings and count so far.
struct Join<'r> {
    left: Side,
    right: Side,
    /// Whether each side (left, right) has a `suggest` the host answers.
    suggests: (bool, bool),
    rule_id: Option<&'r str>,
    asked: Asked,
    out: Vec<Found>,
    examined: i64,
}

impl Join<'_> {
    /// `completeness`: an unmatched or ambiguous left element, an unmatched right one, as the
    /// direction asks; every element of a side checked counts as examined.
    fn complete(
        &mut self,
        asker: &mut Asker<'_, '_>,
        m: &Matched,
        direction: Direction,
    ) -> Result<(), Stopped> {
        let (left, right) = (&self.left, &self.right);
        if direction != Direction::RightToLeft {
            let mut wanted = m.left_unmatched.clone();
            wanted.extend(&m.left_ambiguous);
            self.asked.identify(asker, left, &wanted)?;
            for &l in &m.left_unmatched {
                let info = self.asked.info(left, l);
                let extra = suggestion(asker, self.suggests.0, "left", l)?;
                self.out.push(correspondence_violation(
                    &info,
                    format!(
                        "{} \"{}\" has no matching {}{extra}",
                        left.label, info.name, right.label
                    ),
                    self.rule_id,
                ));
            }
            for &l in &m.left_ambiguous {
                let info = self.asked.info(left, l);
                self.out.push(correspondence_violation(
                    &info,
                    format!(
                        "{} \"{}\" matches multiple {}s — the correspondence is ambiguous",
                        left.label, info.name, right.label
                    ),
                    self.rule_id,
                ));
            }
        }
        if direction != Direction::LeftToRight {
            self.asked.identify(asker, right, &m.right_unmatched)?;
            for &r in &m.right_unmatched {
                let info = self.asked.info(right, r);
                let extra = suggestion(asker, self.suggests.1, "right", r)?;
                self.out.push(correspondence_violation(
                    &info,
                    format!(
                        "{} \"{}\" has no matching {}{extra}",
                        right.label, info.name, left.label
                    ),
                    self.rule_id,
                ));
            }
        }
        if direction != Direction::RightToLeft {
            self.examined += count(left.ids.len());
        }
        if direction != Direction::LeftToRight {
            self.examined += count(right.ids.len());
        }
        Ok(())
    }

    /// `relations`, left to right: each relation of a matched left element that none of its right
    /// counterparts has; every left element compared counts as examined.
    fn related(
        &mut self,
        asker: &mut Asker<'_, '_>,
        m: &Matched,
        at: &Value,
    ) -> Result<(), Stopped> {
        let (left, right) = (&self.left, &self.right);
        // The right counterparts of each left element, by identity, in pair order.
        let mut by_left: HashMap<u64, Vec<usize>> = HashMap::new();
        for (l, r) in &m.pairs {
            by_left.entry(left.ids[*l]).or_default().push(*r);
        }
        let compared: Vec<usize> = (0..left.ids.len())
            .filter(|l| by_left.get(&left.ids[*l]).is_some_and(|c| !c.is_empty()))
            .collect();
        if compared.is_empty() {
            return Ok(());
        }
        let rights: Vec<usize> = compared
            .iter()
            .flat_map(|l| by_left[&left.ids[*l]].iter().copied())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let right_relations = relations(asker, at, "right", &rights)?;
        let left_relations = relations(asker, at, "left", &compared)?;
        self.asked.identify(asker, left, &compared)?;
        for (k, l) in compared.iter().enumerate() {
            self.examined += 1;
            let theirs: HashSet<&str> = by_left[&left.ids[*l]]
                .iter()
                .filter_map(|r| rights.iter().position(|x| x == r))
                .flat_map(|i| right_relations[i].iter().map(String::as_str))
                .collect();
            let info = self.asked.info(left, *l);
            for rel in &left_relations[k] {
                if !theirs.contains(rel.as_str()) {
                    self.out.push(correspondence_violation(
                        &info,
                        format!(
                            "{} \"{}\" relates to \"{rel}\" but its {} counterpart does not",
                            left.label, info.name, right.label
                        ),
                        self.rule_id,
                    ));
                }
            }
        }
        Ok(())
    }

    /// How much was compared: each side with how many it holds, for the sum of two does not say that one has come to one. The
    /// rule is named as its findings name it.
    fn evidence(&self) -> Evidence {
        let side = |side: &'_ Side| (side.called().to_owned(), side.ids.len());
        let (left, right) = (side(&self.left), side(&self.right));
        let looked = Looked::at_part((CORRESPONDENCE, self.rule_id), 0, None, "");
        Evidence::looked(Looked {
            examined: u64::try_from(self.examined).unwrap_or(0),
            ..looked.of_sides([(&left.0, left.1), (&right.0, right.1)])
        })
    }

    /// The joined findings and count, a side whose source loaded nothing outranking them.
    fn receipt(mut self) -> Collected {
        let joined = CollectResult::new(
            // A correspondence's findings are all the kernel's own.
            self.out
                .iter()
                .filter_map(Found::violation)
                .cloned()
                .collect(),
            self.evidence(),
        );
        let merged = with_source_empty(self.left.source_empty || self.right.source_empty, joined);
        // `withSourceEmpty` keeps the joined findings first, in order, and may append its own.
        let added: Vec<Found> = merged.violations[self.out.len()..]
            .iter()
            .cloned()
            .map(Found::Made)
            .collect();
        self.out.extend(added);
        (self.out, merged.evidence.unwrap_or_default())
    }
}

fn suggestion(
    asker: &mut Asker<'_, '_>,
    given: bool,
    side: &str,
    element: usize,
) -> Result<String, Stopped> {
    if !given {
        return Ok(String::new());
    }
    let answer = asker.ask(json!({ "call": "suggest", "side": side, "element": element }))?;
    match answer.get("value") {
        Some(Value::String(s)) => Ok(format!("\n  {s}")),
        other => Err(refused(format!(
            "a suggest() that answered no string: {other:?}"
        ))),
    }
}

fn relations(
    asker: &mut Asker<'_, '_>,
    at: &Value,
    side: &str,
    elements: &[usize],
) -> Result<Vec<Vec<String>>, Stopped> {
    let values = asker.values(
        json!({ "call": "relations", "fn": at, "side": side, "elements": index_list(elements) }),
        elements.len(),
    )?;
    values
        .into_iter()
        .map(|v| match v {
            Value::Array(items) => strings(items, "a relation", RELATIONS),
            other => Err(not_taken(
                format_args!("relations that are not a list: {}", shown(&other)),
                RELATIONS,
            )),
        })
        .collect()
}

/// `TerminalBuilder.evidencedViolations()` over what was collected: the declared-empty precedence
/// and the vacuity findings (ADR-010, ADR-021, bug 0460).
fn evidenced(
    rule: &Rule,
    (mut found, collected): Collected,
    asserts_cardinality: &mut dyn FnMut(&mut Asker<'_, '_>) -> Result<bool, Stopped>,
    asker: &mut Asker<'_, '_>,
) -> Result<(Vec<Found>, Evidence), Stopped> {
    let examined = collected.examined;
    let undecided = collected.undecided != 0;
    let fault = if examined != 0 || collected.source_empty || !asserts_cardinality(asker)? {
        None
    } else if rule.overrides("fault") {
        let given = asker.hook("fault")?;
        given.is_object().then_some(given)
    } else {
        None
    };
    let declared_empty = fault.is_none()
        && !undecided
        && (rule.expect_empty == Some(true) || (examined == 0 && asserts_cardinality(asker)?));
    let evidence = Evidence {
        examined,
        source_empty: collected.source_empty,
        declared_empty,
        not_run: false,
        dead_glob: collected.dead_glob.clone(),
        undecided: collected.undecided,
        declared_missing: collected.declared_missing.clone(),
        looked: collected.looked.clone(),
        why_nothing: None,
        files: None,
    };
    let made = if examined == 0 {
        if collected.source_empty {
            Some(Vacuity::ZeroLoaded)
        } else if let Some(fault) = fault {
            Some(Vacuity::Fault(fault))
        } else if rule.expect_empty == Some(true) {
            None
        } else if rule.expect_empty == Some(false) {
            Some(Vacuity::Unmet)
        } else if asserts_cardinality(asker)? {
            None
        } else if let Some(dead) = &collected.dead_glob {
            Some(Vacuity::DeadGlob(dead))
        } else if undecided {
            None
        } else {
            Some(Vacuity::Zero)
        }
    } else if rule.expect_empty == Some(true) {
        Some(Vacuity::Expired)
    } else {
        None
    };
    if let Some(made) = made {
        // The rule described as the finding is made (`facts.describeRule()`, finding 6202).
        let (described, id) = rule.described(asker)?;
        let facts = rule.facts(&described, id.as_deref());
        found.push(Found::Made(match made {
            Vacuity::ZeroLoaded => zero_loaded_source_violation(&facts, None),
            Vacuity::Fault(fault) => {
                let part = |k: &str| fault.get(k).and_then(Value::as_str).unwrap_or("");
                cardinality_selector_fault_violation(
                    &facts,
                    part("origin"),
                    part("cause"),
                    part("remedy"),
                )
            }
            Vacuity::Unmet => unmet_expect_non_empty_violation(&facts),
            Vacuity::DeadGlob(dead) => dead_glob_violation(&facts, dead),
            Vacuity::Zero => zero_examined_violation(&facts),
            Vacuity::Expired => expired_expect_empty_violation(&facts, examined),
        }));
    }
    Ok((found, evidence))
}

/// Which vacuity finding a rule's evidence makes ([`evidenced`]).
enum Vacuity<'a> {
    ZeroLoaded,
    Fault(Value),
    Unmet,
    DeadGlob(&'a str),
    Zero,
    Expired,
}

/// The rule `plan` describes, judged: the answer line (`eess-kernel-rule-said`). With `"select":
/// true`, `RuleBuilder.select()`'s door instead: the elements every predicate admits, or, when one
/// could not be judged, `refuseUndecided`'s configuration error (`{"subject", "message"}`). With
/// `"collect": true`, what `collectViolations()` collects, with no evidence gate.
pub fn judge(plan: &Value, host: &mut Host<'_>) -> Value {
    judge_read(plan, &mut |call| {
        host(call).map(|answer| answer.to_string())
    })
}

/// [`judge`], the host's answers its texts, which the kernel reads: a call that returns findings is
/// read straight into them (finding 6184).
pub fn judge_read(plan: &Value, host: &mut HostText<'_>) -> Value {
    judge_in(plan, &TYPESCRIPT, host)
}

/// The members of a plan that its `steps` say, which a plan with steps therefore has none of: its
/// sentence and id (`describe`) among them, for the kernel's own findings are named by those and the
/// context by the steps'.
const SAID_BY_STEPS: [&str; 7] = [
    "describe",
    "reason",
    "id",
    "suggestion",
    "docs",
    "expectEmpty",
    "checks",
];

/// What a rule's steps say it is filtered by: each `.excluding(…)`, with what it says in `silent()`, and
/// `.expectAllExcluded()`.
struct Filters {
    exclusions: Vec<(Exclusion, Silence)>,
    expect_all_excluded: bool,
}

/// One check of a correspondence as its step writes it: `beComplete({ direction? })`, or
/// `preserveRelations({ left, right, direction? })`, each of whose two functions the host holds.
/// What the step was given beyond that is read by nothing, so it is refused.
fn check_of(name: &str, args: &[Value]) -> Result<Value, String> {
    let (check, takes): (&str, &[&str]) = match name {
        "beComplete" => ("complete", &["direction"]),
        "preserveRelations" => ("relations", &["left", "right", "direction"]),
        other => {
            return Err(format!(
                "the step `{other}()` is not read of a correspondence"
            ));
        }
    };
    let none = Map::new();
    let options = match args {
        [] => &none,
        [Value::Object(options)] => options,
        _ => return Err(format!("{name}() takes one object, and was given {args:?}")),
    };
    if let Some(unread) = options.keys().find(|key| !takes.contains(&key.as_str())) {
        return Err(format!(
            "{name}() was given `{unread}`, which it does not read"
        ));
    }
    let mut made = json!({ "check": check });
    match options.get("direction") {
        None => {}
        Some(Value::String(direction)) => made["direction"] = json!(direction),
        Some(other) => {
            return Err(format!(
                "{name}() was given the direction {other}, which is no text"
            ));
        }
    }
    if check == "relations" {
        for side in ["left", "right"] {
            let held = options.get(side).and_then(|function| function.get("host"));
            if !held.is_some_and(Value::is_u64) {
                return Err(format!(
                    "preserveRelations() without a function of the host's for its {side} side"
                ));
            }
        }
    }
    Ok(made)
}

/// The plan of a correspondence whose host keeps it as steps, as [`judged`] reads one (its facts and
/// its checks, where its `steps` stood), and what the steps say it is filtered by; `None` for a plan
/// with no steps that is asked without its context, which is judged as it is. `context`: whether
/// the request asks for the rule's context. The steps and the context go together, and a fact is
/// said once: anything else is refused by name, for a step read by nobody is an exclusion, or a
/// declaration, lost in silence.
fn written(plan: &Value, context: bool) -> Result<Option<(Value, Filters)>, Stopped> {
    let Some(steps) = plan.get("steps") else {
        return if context {
            Err(refused(
                "a rule asked with its context, whose plan holds no `steps` to say what it is filtered by",
            ))
        } else {
            Ok(None)
        };
    };
    if !context {
        return Err(refused(
            "a plan with `steps`, asked without its context: what they exclude would be read by nobody",
        ));
    }
    let (Some(steps), Some(members)) = (steps.as_array(), plan.as_object()) else {
        return Err(refused(format!("`steps` that are no list: {steps}")));
    };
    let kind = plan.get("kind").and_then(Value::as_str);
    if kind != Some("correspondence") {
        return Err(refused(format!(
            "`steps` are read of a correspondence alone, and this plan is {kind:?}"
        )));
    }
    if let Some(door) = ["select", "collect"]
        .into_iter()
        .find(|door| members.contains_key(*door))
    {
        return Err(refused(format!(
            "a plan with `steps` and `{door}`, which answers no receipt for its context"
        )));
    }
    if let Some(said) = SAID_BY_STEPS
        .into_iter()
        .find(|said| members.contains_key(*said))
    {
        return Err(refused(format!(
            "a plan that says `{said}` beside the `steps` that say it"
        )));
    }
    // `should()` and `andShould()` are a correspondence's markers, which change nothing
    // (`correspondence.ts`); `that()` and `and()` are a rule builder's, and no step of this one.
    let mut own = Vec::with_capacity(steps.len());
    for step in steps {
        match step.get("name").and_then(Value::as_str) {
            Some("should" | "andShould") => {}
            Some(other @ ("that" | "and")) => {
                return Err(refused(format!(
                    "the step `{other}()` is not read of a correspondence"
                )));
            }
            _ => own.push(step.clone()),
        }
    }
    let read = read_rule_steps(&own, &mut check_of).map_err(Stopped::Refused)?;
    let mut plan = members.clone();
    plan.remove("steps");
    let mut checks = Vec::new();
    for step in read.steps {
        if let RuleStep::Dialect(mut check) = step {
            check["fn"] = checks.len().into();
            checks.push(check);
        }
    }
    plan.insert("checks".into(), Value::Array(checks));
    for (name, said) in [
        ("reason", &read.because),
        ("id", &read.id),
        ("suggestion", &read.suggestion),
        ("docs", &read.docs),
    ] {
        plan.extend(said.as_ref().map(|said| (name.to_owned(), json!(said))));
    }
    plan.extend(
        read.expect_empty
            .map(|empty| ("expectEmpty".to_owned(), empty.into())),
    );
    // `TerminalBuilder.describeRule()`: `metadata.id ?? 'unnamed'`, and the id beside it.
    let mut described = json!({ "rule": read.id.as_deref().unwrap_or("unnamed") });
    if let Some(id) = &read.id {
        described["id"] = json!(id);
    }
    plan.insert("describe".into(), described);
    let filters = Filters {
        exclusions: read.exclusions,
        expect_all_excluded: read.expect_all_excluded,
    };
    Ok(Some((Value::Object(plan), filters)))
}

/// The kernel's `rule` as a request asks it: its `plan` judged ([`judge`]) in the words of its
/// `host`; or, with `"context": true` and the plan's `steps` ([`written`]), the answer every
/// dialect's engine gives a request with its context ([`terminal_answer`]): the receipt before the
/// filters, and the rule as the kernel's `terminal` takes it.
pub fn answer(request: &Map<String, Value>, host: &mut Host<'_>) -> Value {
    answer_read(request, &mut |call| {
        host(call).map(|answer| answer.to_string())
    })
}

/// [`answer`], the host's answers its texts ([`judge_read`]).
pub fn answer_read(request: &Map<String, Value>, host: &mut HostText<'_>) -> Value {
    let plan = request.get("plan").unwrap_or(&Value::Null);
    let context = request.get("context") == Some(&Value::Bool(true));
    let asked = Words::of_host(request.get("host"))
        .map_err(Stopped::Refused)
        .and_then(|words| Ok((written(plan, context)?, words)));
    match asked {
        Ok((None, words)) => judge_in(plan, &words, host),
        Ok((Some((plan, filters)), words)) => {
            with_context(&plan, filters, &words, host).unwrap_or_else(stopped_answer)
        }
        Err(stopped) => stopped_answer(stopped),
    }
}

/// The rule `plan` describes, judged, and answered with what its steps say it is `filtered` by.
fn with_context(
    plan: &Value,
    filtered: Filters,
    words: &Words,
    host: &mut HostText<'_>,
) -> Result<Value, Stopped> {
    let mut asker = Asker { host, returned: 0 };
    let (found, evidence) = judged(plan, words, &mut asker)?;
    let rule = Rule::of(plan, words);
    let (described, _) = rule.described(&mut asker)?;
    let mut violations = Vec::with_capacity(found.len());
    for one in &found {
        match one.violation() {
            Some(violation) => violations.push(violation.clone()),
            // A correspondence's findings are the kernel's own; one the host kept to itself has no
            // place in a receipt that is handed on whole.
            None => return Err(refused("a finding the host answered by its count alone")),
        }
    }
    let silent = Silence::Stated.places(&filtered.exclusions);
    let unstated = Silence::Unstated.places(&filtered.exclusions);
    let context = RuleContext {
        reason: rule.reason,
        describe: Some(described),
        id: rule.id,
        suggestion: rule.suggestion,
        docs: rule.docs,
        exclusions: filtered.exclusions.into_iter().map(|(e, _)| e).collect(),
        silent,
        unstated,
        expect_all_excluded: filtered.expect_all_excluded,
        expect_empty: rule.expect_empty == Some(true),
        words: words.clone(),
        ..RuleContext::default()
    };
    let receipt = CollectResult::new(violations, evidence);
    Ok(terminal_answer(&receipt, &context))
}

/// [`judge_read`], a finding of the kernel's own said in `words`.
fn judge_in(plan: &Value, words: &Words, host: &mut HostText<'_>) -> Value {
    let mut asker = Asker { host, returned: 0 };
    if plan.get("select").and_then(Value::as_bool) == Some(true) {
        return match partition(plan, &mut asker) {
            Ok((admitted, undecided)) => {
                match crate::undecided::refuse_undecided(
                    &undecided,
                    crate::undecided::Door::named("select()"),
                ) {
                    Ok(()) => json!({ "judged": true, "elements": admitted }),
                    Err(e) => json!({
                        "judged": false,
                        "configError": { "subject": e.subject, "message": e.message },
                    }),
                }
            }
            Err(stopped) => stopped_answer(stopped),
        };
    }
    // `"collect": true`: the builder's own `collectViolations()` (a correspondence's checks), what it
    // collects as it is, without the evidence gate of a terminal (finding 5291).
    let said = if plan.get("collect").and_then(Value::as_bool) == Some(true) {
        collected(&Rule::of(plan, words), plan, &mut asker)
    } else {
        judged(plan, words, &mut asker)
    };
    match said {
        Ok((found, evidence)) => json!({
            "judged": true,
            "violations": answers(&found),
            "evidence": evidence,
        }),
        Err(stopped) => stopped_answer(stopped),
    }
}

/// What the builder's `collectViolations()` collects, before the terminal's evidence gate.
fn collected(rule: &Rule, plan: &Value, asker: &mut Asker<'_, '_>) -> Result<Collected, Stopped> {
    match plan.get("kind").and_then(Value::as_str) {
        Some("rule") => collect_rule(rule, plan, asker),
        Some("collected") => collect_host(asker),
        Some("correspondence") => collect_correspondence(rule, plan, asker),
        other => Err(refused(format!("not a kernel rule: {other:?}"))),
    }
}

/// `CorrespondenceBuilder.assertsCardinality()`: a correspondence is satisfied by an empty side when
/// it has checks and every one is an absence assertion (`beComplete()`: no element lacks a
/// counterpart; `preserveRelations()`: no matched pair disagrees). A check the kernel did not make
/// (`null`) is not one; no checks assert nothing yet.
pub fn correspondence_asserts_cardinality(checks: &[Value]) -> bool {
    !checks.is_empty()
        && checks.iter().all(|c| {
            matches!(
                c.get("check").and_then(Value::as_str),
                Some("complete" | "relations")
            )
        })
}

fn judged(
    plan: &Value,
    words: &Words,
    asker: &mut Asker<'_, '_>,
) -> Result<(Vec<Found>, Evidence), Stopped> {
    let rule = Rule::of(plan, words);
    let kind = plan.get("kind").and_then(Value::as_str);
    let collected = collected(&rule, plan, asker)?;
    // `assertsCardinality()`: the builder's own when it overrides it, asked once; otherwise the
    // kernel's: every condition (or every correspondence check) asserts cardinality, and there is one.
    let native = match kind {
        Some("rule") => {
            let flags: Vec<bool> = plan
                .get("conditions")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|c| c.get("cardinality").and_then(Value::as_bool) == Some(true))
                .collect();
            !flags.is_empty() && flags.iter().all(|f| *f)
        }
        Some("correspondence") => correspondence_asserts_cardinality(
            plan.get("checks")
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
        ),
        _ => false,
    };
    let overridden = rule.overrides("cardinality");
    let mut known: Option<bool> = None;
    let mut asserts = |asker: &mut Asker<'_, '_>| -> Result<bool, Stopped> {
        if let Some(k) = known {
            return Ok(k);
        }
        let k = if overridden {
            asker.hook("cardinality")? == true
        } else {
            native
        };
        known = Some(k);
        Ok(k)
    };
    evidenced(&rule, collected, &mut asserts, asker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::violation::UNSUPPRESSABLE;

    /// The elements a host call names, by index.
    fn elements_of(call: &Value) -> Vec<usize> {
        call["elements"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_u64)
                    .filter_map(|n| usize::try_from(n).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A host over `names`, each predicate `test` a prefix, each condition flagging every element.
    fn widgets(names: &'static [&'static str]) -> impl FnMut(Value) -> Result<Value, String> {
        move |call: Value| {
            let elements = elements_of(&call);
            Ok(match call["call"].as_str() {
                Some("select") => json!({
                    "admitted": (0..names.len()).filter(|e| names[*e].starts_with('a')).collect::<Vec<_>>(),
                    "undecided": [],
                }),
                Some("evaluate") => json!({
                    "violations": elements.iter().map(|e| json!({ "rule": call["context"]["rule"], "element": names[*e], "file": "w.ts", "line": 1, "message": "no" })).collect::<Vec<_>>(),
                }),
                _ => json!({ "threw": "not asked" }),
            })
        }
    }

    fn plan(conditions: Value) -> Value {
        json!({ "kind": "rule", "class": "WidgetRules", "describe": { "rule": "that start with a" },
                "elements": 3, "predicates": [{ "description": "start with a" }],
                "conditions": conditions, "reachedShould": true, "misplaced": [] })
    }

    #[test]
    fn a_rule_over_host_elements_selects_evaluates_and_names_the_hosts_findings() {
        let mut host = widgets(&["alpha", "beta", "apex"]);
        let said = judge(
            &plan(json!([{ "description": "be gone", "cardinality": false }])),
            &mut host,
        );
        assert_eq!(said["judged"], true, "{said}");
        assert_eq!(said["evidence"], json!({ "examined": 2 }));
        assert_eq!(said["violations"], json!([{ "host": 0, "to": 2 }]));
    }

    /// The answer names each run of the host's findings, one after another, as one, a single one
    /// as itself, and each the kernel made as its object, in order (finding 6184).
    #[test]
    fn the_hosts_findings_are_answered_as_runs() {
        let made = Violation {
            rule: "made".to_string(),
            ..Violation::default()
        };
        let found = vec![
            Found::Plain { from: 0, count: 3 },
            Found::Host(3, Violation::default()),
            Found::Plain { from: 4, count: 0 },
            Found::Plain { from: 4, count: 2 },
            Found::Made(made.clone()),
            Found::Host(6, Violation::default()),
            Found::Host(8, Violation::default()),
            Found::Made(made.clone()),
        ];
        let made = json!({ "violation": host_answer(&made) });
        assert_eq!(
            answers(&found),
            vec![
                json!({ "host": 0, "to": 6 }),
                made.clone(),
                json!({ "host": 6 }),
                json!({ "host": 8 }),
                made,
            ]
        );
        assert!(answers(&[]).is_empty());
    }

    /// `{"plain": n}` is `n` findings the kernel reads nothing of, numbered on from those before;
    /// with findings beside it, or a throw, it is read as any answer is.
    #[test]
    fn a_plain_answer_is_a_count_of_findings() {
        let read = |answer: &'static str| {
            let mut host = |_: Value| Ok(answer.to_string());
            let mut asker = Asker {
                host: &mut host,
                returned: 2,
            };
            let said = asker.ask_findings(json!({ "call": "collect" }));
            let evidence = said.as_ref().ok().and_then(|a| a.evidence().cloned());
            (
                said.and_then(|a| asker.findings_of(a))
                    .map(|found| answers(&found)),
                evidence,
                asker.returned,
            )
        };
        let (found, evidence, returned) = read(r#"{"plain":3,"evidence":{"examined":1}}"#);
        assert_eq!(found.unwrap(), vec![json!({ "host": 2, "to": 5 })]);
        assert_eq!(evidence, Some(json!({ "examined": 1 })));
        assert_eq!(returned, 5);
        // With findings beside it, read as any answer is: its findings.
        let (found, _, _) = read(r#"{"plain":1,"violations":[],"keys":[]}"#);
        assert_eq!(found.unwrap(), Vec::<Value>::new());
        let (found, _, _) = read(r#"{"plain":1,"threw":"no"}"#);
        assert_eq!(format!("{:?}", found.err()), r#"Some(Threw("no"))"#);
        let (found, _, _) = read(r#"{"plain":-1}"#);
        assert!(found.is_err(), "a count that is none");
    }

    #[test]
    fn a_rule_with_no_condition_is_one_assertion_less_finding_and_an_empty_one_is_zero_examined() {
        let mut host = widgets(&["alpha", "beta", "apex"]);
        let said = judge(&plan(json!([])), &mut host);
        let made = &said["violations"][0]["violation"];
        assert_eq!(made["element"], "that start with a");
        assert_eq!(made["bypassFilters"], true);
        let mut none = widgets(&["beta"]);
        let mut empty = plan(json!([{ "description": "be gone", "cardinality": false }]));
        empty["elements"] = json!(1);
        let said = judge(&empty, &mut none);
        assert_eq!(said["evidence"]["examined"], 0);
        let message = said["violations"][0]["violation"]["message"]
            .as_str()
            .unwrap_or("");
        assert!(
            message.starts_with("this rule examined zero units"),
            "{said}"
        );
        // A condition that asserts cardinality is satisfied by emptiness: declared, no finding.
        empty["conditions"][0]["cardinality"] = json!(true);
        let said = judge(&empty, &mut none);
        assert_eq!(said["violations"], json!([]));
        assert_eq!(
            said["evidence"],
            json!({ "examined": 0, "declaredEmpty": true })
        );
    }

    #[test]
    fn an_undecided_subject_is_one_unsuppressable_finding_and_a_throw_stops_the_rule() {
        let mut host = |call: Value| -> Result<Value, String> {
            Ok(match call["call"].as_str() {
                Some("select") => {
                    json!({ "admitted": [], "undecided": [{ "file": "x.ts", "line": 2, "element": "x", "message": "cannot read x" }] })
                }
                _ => json!({ "threw": "boom" }),
            })
        };
        let mut p = plan(json!([{ "description": "be gone", "cardinality": false }]));
        p["elements"] = json!(2);
        let said = judge(&p, &mut host);
        assert_eq!(said["evidence"], json!({ "examined": 0, "undecided": 1 }));
        assert_eq!(
            said["violations"][0]["violation"]["message"],
            "cannot read x"
        );
        let mut throws = |_: Value| -> Result<Value, String> { Ok(json!({ "threw": "boom" })) };
        assert_eq!(
            judge(&p, &mut throws),
            json!({ "judged": false, "threw": "boom" })
        );
    }

    #[test]
    fn select_answers_the_admitted_elements_or_refuses_an_undecided_one() {
        let mut host = widgets(&["alpha", "beta", "apex"]);
        let mut p = plan(json!([]));
        p["select"] = json!(true);
        assert_eq!(
            judge(&p, &mut host),
            json!({ "judged": true, "elements": [0, 2] })
        );
        let mut unread = |_: Value| -> Result<Value, String> {
            Ok(
                json!({ "admitted": [1], "undecided": [{ "file": "x.ts", "line": 2, "element": "x", "message": "cannot read x" }] }),
            )
        };
        let said = judge(&p, &mut unread);
        assert_eq!(said["configError"]["subject"], "select()");
        assert!(
            said["configError"]["message"]
                .as_str()
                .is_some_and(|m| m.starts_with("select() cannot answer: ")),
            "{said}"
        );
    }

    /// How many each side of the judged correspondence holds, as its entry says.
    fn counts(said: &Value) -> Vec<u64> {
        let sides = said["evidence"]["looked"][0]["sides"].as_array();
        let counts = sides.into_iter().flatten().map(|side| &side["count"]);
        counts.filter_map(Value::as_u64).collect()
    }

    #[test]
    fn a_correspondence_matches_by_key_and_reports_each_unmatched_side() {
        let left = ["A", "B"];
        let right = ["B", "C", "C"];
        let mut host = move |call: Value| -> Result<Value, String> {
            let side = if call["side"] == "left" {
                &left[..]
            } else {
                &right[..]
            };
            let elements = elements_of(&call);
            Ok(match call["call"].as_str() {
                Some("key") => {
                    json!({ "values": elements.iter().map(|e| side[*e]).collect::<Vec<_>>() })
                }
                Some("identify") => {
                    json!({ "values": elements.iter().map(|e| json!({ "name": side[*e] })).collect::<Vec<_>>() })
                }
                _ => json!({ "threw": "not asked" }),
            })
        };
        let said = judge(
            &json!({ "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "unnamed" },
                     "left": { "label": "class", "ids": [0, 1] }, "right": { "label": "table", "ids": [2, 3, 4] },
                     "checks": [{ "check": "complete", "direction": "both" }] }),
            &mut host,
        );
        let messages: Vec<&str> = said["violations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["violation"]["message"].as_str())
            .collect();
        assert_eq!(
            messages,
            [
                "class \"A\" has no matching table",
                "table \"C\" has no matching class",
                "table \"C\" has no matching class"
            ]
        );
        assert_eq!(
            said["evidence"],
            json!({ "examined": 5, "looked": [{
                "rule": "correspondence", "ruleId": null, "examined": 5, "unit": "subjects",
                "sides": [{ "label": "class", "count": 2 }, { "label": "table", "count": 3 }],
            }] })
        );
        assert_eq!(said["violations"][0]["violation"]["file"], "<selection>");
    }

    /// Finding 5586: the selection is asked of the host whole, once, and an admitted element the
    /// rule does not have is refused.
    #[test]
    fn the_selection_is_asked_of_the_host_whole() {
        let mut calls = Vec::new();
        let mut host = |call: Value| -> Result<Value, String> {
            calls.push(call.clone());
            Ok(json!({ "admitted": [1, 2], "undecided": [] }))
        };
        let mut p = plan(json!([]));
        p["select"] = json!(true);
        assert_eq!(
            judge(&p, &mut host),
            json!({ "judged": true, "elements": [1, 2] })
        );
        assert_eq!(calls, vec![json!({ "call": "select" })]);
        let mut past =
            |_: Value| -> Result<Value, String> { Ok(json!({ "admitted": [3], "undecided": [] })) };
        let said = judge(&p, &mut past);
        assert_eq!(said["judged"], false, "{said}");
    }

    /// Finding 5291: `"collect": true` answers what the checks collect, before the evidence gate
    /// that declares an empty correspondence empty.
    #[test]
    fn collect_answers_what_the_checks_collect_without_the_evidence_gate() {
        let mut none = |_: Value| -> Result<Value, String> { Ok(json!({ "values": [] })) };
        let plan = json!({ "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "unnamed" },
                           "left": { "label": "l", "ids": [] }, "right": { "label": "r", "ids": [] },
                           "checks": [{ "check": "complete", "direction": "both" }], "collect": true });
        let said = judge(&plan, &mut none);
        assert_eq!(
            (&said["judged"], &said["violations"]),
            (&json!(true), &json!([]))
        );
        assert_eq!(said["evidence"]["examined"], 0);
        assert!(said["evidence"].get("declaredEmpty").is_none(), "{said}");
    }

    /// The element indices a call asks about.
    fn asked(call: &Value) -> Vec<usize> {
        call["elements"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_u64())
                    .map(|n| n as usize)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The message of each finding the kernel made, in order.
    fn made_messages(said: &Value) -> Vec<String> {
        said["violations"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["violation"]["message"].as_str())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn a_host_that_answers_a_selection_with_no_admitted_elements_is_refused() {
        let mut short =
            |_: Value| -> Result<Value, String> { Ok(json!({ "values": [true, true] })) };
        let said = judge(&plan(json!([])), &mut short);
        assert_eq!(said["judged"], false, "{said}");
        assert!(
            said["reason"]
                .as_str()
                .is_some_and(|r| r.starts_with("the host selected with no `admitted`")),
            "{said}"
        );
    }

    #[test]
    fn an_undecided_finding_carries_the_rules_name_id_line_reason_and_docs() {
        let mut host = |call: Value| -> Result<Value, String> {
            Ok(match call["call"].as_str() {
                Some("select") => {
                    json!({ "admitted": [1], "undecided": [{ "file": "x.ts", "line": 7, "element": "x", "message": "cannot read x" }] })
                }
                Some("evaluate") => json!({ "violations": [] }),
                _ => json!({ "threw": "not asked" }),
            })
        };
        let mut p = plan(json!([{ "description": "be gone", "cardinality": false }]));
        p["id"] = json!("widgets/gone");
        p["reason"] = json!("widgets go");
        p["docs"] = json!("https://example.org/gone");
        p["suggestion"] = json!("the rule's own, never an undecided finding's");
        let said = judge(&p, &mut host);
        assert_eq!(said["evidence"], json!({ "examined": 1, "undecided": 1 }));
        assert_eq!(
            said["violations"],
            json!([{ "violation": {
                "rule": "that start with a should be gone",
                "ruleId": "widgets/gone",
                "element": "x",
                "file": "x.ts",
                "line": 7,
                "message": "cannot read x",
                "because": "widgets go",
                "suggestion": format!("Fix the cause the message names, so the rule can judge this subject. {UNSUPPRESSABLE}"),
                "docs": "https://example.org/gone",
                "bypassFilters": true,
                "keys": ["rule", "ruleId", "element", "file", "line", "message", "because", "suggestion", "docs", "bypassFilters"],
            } }])
        );
    }

    #[test]
    fn the_assertion_advice_names_what_the_rule_lacks() {
        let advice = |reached: bool, misplaced: Value, conditions: Value| {
            let mut p = plan(conditions);
            p["reachedShould"] = json!(reached);
            p["misplaced"] = misplaced;
            let said = judge(&p, &mut widgets(&["alpha", "beta", "apex"]));
            said["violations"][0]["violation"]["suggestion"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        assert!(
            advice(false, json!([]), json!([]))
                .starts_with("This rule never reached .should(), so it asserts nothing"),
        );
        assert!(
            advice(true, json!([]), json!([]))
                .starts_with("This rule reached .should() but no condition follows")
        );
        let after = advice(
            true,
            json!(["start with b"]),
            json!([{ "description": "be gone", "cardinality": false }]),
        );
        assert!(
            after.starts_with("This rule's \"start with b\" is a predicate, which filters subjects rather than asserting anything about them, and it comes after .should() — so it narrowed"),
            "{after}"
        );
        let alone = advice(true, json!(["start with b", "end with c"]), json!([]));
        assert!(
            alone.starts_with("This rule asserts nothing: \"start with b\", \"end with c\" are predicates, which filter subjects rather than asserting anything about them. Move them before .should(), then add a condition."),
            "{alone}"
        );
    }

    #[test]
    fn an_assertion_less_rule_counts_its_undecided_subjects() {
        let mut host = |_: Value| -> Result<Value, String> {
            Ok(
                json!({ "admitted": [1, 2], "undecided": [{ "file": "x.ts", "line": 2, "element": "x", "message": "cannot read x" }] }),
            )
        };
        let said = judge(&plan(json!([])), &mut host);
        assert_eq!(said["evidence"], json!({ "examined": 2, "undecided": 1 }));
        assert_eq!(
            made_messages(&said)[1..],
            ["cannot read x".to_string()],
            "{said}"
        );
    }

    #[test]
    fn an_empty_selection_asks_the_builders_own_source_empty_and_dead_glob() {
        let run = |source_empty: bool| {
            let mut host = move |call: Value| -> Result<Value, String> {
                Ok(match (call["call"].as_str(), call["name"].as_str()) {
                    (Some("select"), _) => json!({ "admitted": [], "undecided": [] }),
                    (Some("hook"), Some("sourceEmpty")) => json!({ "value": source_empty }),
                    (Some("hook"), Some("deadGlob")) => {
                        json!({ "value": "src/**/*.w matched no file" })
                    }
                    _ => json!({ "threw": "not asked" }),
                })
            };
            let mut p = plan(json!([{ "description": "be gone", "cardinality": false }]));
            p["hooks"] = json!(["sourceEmpty", "deadGlob"]);
            judge(&p, &mut host)
        };
        let dead = run(false);
        assert_eq!(
            dead["evidence"],
            json!({ "examined": 0, "deadGlob": "src/**/*.w matched no file" })
        );
        assert_eq!(
            made_messages(&dead),
            ["this rule examined zero units — src/**/*.w matched no file"]
        );
        let empty = run(true);
        assert_eq!(
            empty["evidence"],
            json!({ "examined": 0, "sourceEmpty": true })
        );
        assert!(
            made_messages(&empty)[0].starts_with("this rule's source loaded zero units"),
            "{empty}"
        );
    }

    #[test]
    fn an_overridden_collect_violations_is_judged_by_the_receipt_it_returns() {
        let collected = |evidence: Value| {
            let mut host = move |call: Value| -> Result<Value, String> {
                Ok(match call["call"].as_str() {
                    Some("collect") => json!({
                        "violations": [{ "rule": "r", "element": "e", "file": "f.ts", "line": 1, "message": "m" }],
                        "evidence": evidence,
                    }),
                    _ => json!({ "threw": "not asked" }),
                })
            };
            judge(
                &json!({ "kind": "collected", "class": "OwnRules", "describe": { "rule": "own" } }),
                &mut host,
            )
        };
        assert_eq!(
            collected(json!({ "examined": 4 })),
            json!({ "judged": true, "violations": [{ "host": 0 }], "evidence": { "examined": 4 } })
        );
        for without in [json!({}), json!({ "examined": "4" }), Value::Null] {
            let said = collected(without);
            assert_eq!(
                said["reason"],
                "a collectViolations() the caller wrote returned no receipt (no `examined`)",
                "{said}"
            );
        }
    }

    /// A correspondence host: `left` and `right` are each element's key (or name); `pairs` the
    /// (left, right) pairs `matchBy` admits; `relations` each element's relations, by name.
    fn sides(
        left: &'static [&'static str],
        right: &'static [&'static str],
        pairs: &'static [(usize, usize)],
        relations: &'static [(&'static str, &'static [&'static str])],
    ) -> impl FnMut(Value) -> Result<Value, String> {
        move |call: Value| {
            let side = if call["side"] == "left" { left } else { right };
            let names = |at: &[usize]| at.iter().map(|e| side[*e]).collect::<Vec<_>>();
            Ok(match call["call"].as_str() {
                Some("key") => json!({ "values": names(&asked(&call)) }),
                Some("identify") => json!({ "values": asked(&call).iter().map(|e| json!({
                    "name": side[*e], "file": format!("{}.ts", side[*e]), "line": e + 10,
                })).collect::<Vec<_>>() }),
                Some("match") => {
                    json!({ "values": call["pairs"].as_array().into_iter().flatten().map(|p| {
                    let at = (p[0].as_u64().unwrap_or(99) as usize, p[1].as_u64().unwrap_or(99) as usize);
                    pairs.contains(&at)
                }).collect::<Vec<_>>() })
                }
                Some("relations") => json!({ "values": names(&asked(&call)).iter().map(|n| {
                    relations.iter().find(|(k, _)| k == n).map_or(&[][..], |(_, r)| *r)
                }).collect::<Vec<_>>() }),
                _ => json!({ "threw": "not asked" }),
            })
        }
    }

    fn correspondence(left: Value, right: Value, extra: Value) -> Value {
        let mut p = json!({ "kind": "correspondence", "class": "CorrespondenceBuilder",
                            "describe": { "rule": "unnamed" }, "id": "classes/tables",
                            "left": { "label": "class", "ids": left },
                            "right": { "label": "table", "ids": right } });
        for (k, v) in extra.as_object().into_iter().flatten() {
            p[k] = v.clone();
        }
        p
    }

    #[test]
    fn a_correspondence_matched_by_a_function_finds_unmatched_ambiguous_and_where_each_is() {
        // A matches two, C one (not ambiguous), B and D none; z is matched by nothing.
        let mut host = sides(
            &["A", "B", "C", "D"],
            &["x", "y", "z"],
            &[(0, 0), (0, 1), (2, 1)],
            &[],
        );
        let said = judge(
            &correspondence(
                json!([0, 1, 2, 3]),
                json!([4, 5, 6]),
                json!({ "matchBy": true, "checks": [{ "check": "complete" }] }),
            ),
            &mut host,
        );
        assert_eq!(
            made_messages(&said),
            [
                "class \"B\" has no matching table",
                "class \"D\" has no matching table",
                "class \"A\" matches multiple tables — the correspondence is ambiguous",
                "table \"z\" has no matching class",
            ],
            "{said}"
        );
        let first = &said["violations"][0]["violation"];
        assert_eq!(
            (
                &first["rule"],
                &first["ruleId"],
                &first["element"],
                &first["file"],
                &first["line"]
            ),
            (
                &json!("correspondence"),
                &json!("classes/tables"),
                &json!("B"),
                &json!("B.ts"),
                &json!(11)
            )
        );
        assert_eq!(said["evidence"]["examined"], 7);
    }

    #[test]
    fn a_correspondence_of_relations_compares_each_matched_left_element() {
        let mut host = sides(
            &["A", "B", "C"],
            &["A", "B"],
            &[],
            &[("A", &["r1", "r2"]), ("B", &["r3"]), ("C", &["r4"])],
        );
        let said = judge(
            &correspondence(
                json!([0, 1, 2]),
                json!([3, 4]),
                json!({ "checks": [{ "check": "relations", "fn": 0, "direction": "left-to-right" }] }),
            ),
            &mut host,
        );
        // On the right, A relates to r1 and r2 as well (the host answers by name); C has no
        // counterpart, so it is not compared.
        assert_eq!(made_messages(&said), Vec::<String>::new(), "{said}");
        assert_eq!(said["evidence"]["examined"], 2);
        // Of three there are two with a counterpart: the sides are what they hold, whichever of them were compared.
        assert_eq!(counts(&said), [3, 2]);
        let mut host = sides(
            &["A", "B", "C"],
            &["A2", "B"],
            &[],
            &[("A", &["r1", "r2"]), ("A2", &["r1"]), ("B", &["r3"])],
        );
        let said = judge(
            &correspondence(
                json!([0, 1, 2]),
                json!([3, 4]),
                json!({ "matchBy": true, "checks": [{ "check": "relations", "fn": 0 }] }),
            ),
            &mut host,
        );
        assert_eq!(made_messages(&said), Vec::<String>::new());
        assert_eq!(said["evidence"]["examined"], 0);
        assert_eq!(said["evidence"]["declaredEmpty"], true);
    }

    #[test]
    fn a_left_relation_its_counterpart_lacks_is_a_finding() {
        let mut host = sides(
            &["A", "B"],
            &["a", "b"],
            &[(0, 0), (1, 1)],
            &[
                ("A", &["r1", "r2"]),
                ("a", &["r1"]),
                ("B", &["r3"]),
                ("b", &["r3"]),
            ],
        );
        let said = judge(
            &correspondence(
                json!([0, 1]),
                json!([2, 3]),
                json!({ "matchBy": true, "checks": [{ "check": "relations", "fn": 0 }] }),
            ),
            &mut host,
        );
        assert_eq!(
            made_messages(&said),
            ["class \"A\" relates to \"r2\" but its table counterpart does not"],
            "{said}"
        );
        assert_eq!(said["evidence"]["examined"], 2);
    }

    #[test]
    fn a_correspondence_with_a_side_that_loaded_nothing_says_so() {
        for (left, right) in [(true, false), (false, true)] {
            let mut host = sides(&["A"], &["A"], &[], &[]);
            let mut p = correspondence(
                json!([0]),
                json!([1]),
                json!({ "checks": [{ "check": "complete" }] }),
            );
            p["left"]["sourceEmpty"] = json!(left);
            p["right"]["sourceEmpty"] = json!(right);
            let said = judge(&p, &mut host);
            assert_eq!(
                said["violations"][0]["violation"]["rule"], "emitter/source-empty",
                "{said}"
            );
        }
    }

    #[test]
    fn an_empty_correspondence_is_declared_empty_by_its_checks() {
        let mut host = sides(&[], &[], &[], &[]);
        let said = judge(
            &correspondence(
                json!([]),
                json!([]),
                json!({ "checks": [{ "check": "complete" }] }),
            ),
            &mut host,
        );
        assert_eq!(counts(&said), [0, 0]);
        assert_eq!(
            (&said["judged"], &said["violations"]),
            (&json!(true), &json!([]))
        );
        assert_eq!(
            (
                &said["evidence"]["examined"],
                &said["evidence"]["declaredEmpty"]
            ),
            (&json!(0), &json!(true))
        );
    }

    /// A side its author gave no label is called what it is.
    #[test]
    fn a_side_with_no_label_is_called_by_which_it_is() {
        let mut plan = correspondence(
            json!([0]),
            json!([1]),
            json!({ "checks": [{ "check": "complete" }] }),
        );
        plan["left"]["label"] = json!("");
        let said = judge(&plan, &mut sides(&["A"], &["A"], &[], &[]));
        assert_eq!(
            said["evidence"]["looked"][0]["sides"],
            json!([{ "label": "left", "count": 1 }, { "label": "table", "count": 1 }])
        );
    }

    #[test]
    fn the_builders_own_cardinality_and_fault_are_asked_only_when_nothing_was_examined() {
        // Examined: neither the fault hook nor (with conditions of its own) cardinality is asked,
        // and a host that throws on them changes nothing.
        let mut host = widgets(&["alpha", "beta", "apex"]);
        let mut p = plan(json!([{ "description": "be gone", "cardinality": true }]));
        p["hooks"] = json!(["fault"]);
        let said = judge(&p, &mut host);
        assert_eq!(said["evidence"], json!({ "examined": 2 }), "{said}");
        // Nothing examined and no cardinality asserted: not a selector fault, so not asked.
        let mut none = widgets(&["beta"]);
        let mut empty = plan(json!([{ "description": "be gone", "cardinality": false }]));
        empty["elements"] = json!(1);
        empty["hooks"] = json!(["fault"]);
        let said = judge(&empty, &mut none);
        assert!(
            made_messages(&said)[0].starts_with("this rule examined zero units"),
            "{said}"
        );
        // The builder's own `assertsCardinality()` answers for the rule.
        for (asserts, declared) in [(false, false), (true, true)] {
            let mut host = move |call: Value| -> Result<Value, String> {
                Ok(match (call["call"].as_str(), call["name"].as_str()) {
                    (Some("select"), _) => json!({ "admitted": [], "undecided": [] }),
                    (Some("hook"), Some("cardinality")) => json!({ "value": asserts }),
                    _ => json!({ "threw": "not asked" }),
                })
            };
            let mut own = empty.clone();
            own["hooks"] = json!(["cardinality"]);
            let said = judge(&own, &mut host);
            assert_eq!(
                said["evidence"]["declaredEmpty"] == true,
                declared,
                "{said}"
            );
            assert_eq!(
                said["violations"].as_array().map(Vec::len),
                Some(usize::from(!declared))
            );
        }
    }

    #[test]
    fn an_undecided_cause_an_unsuppressable_finding_already_says_is_not_said_again() {
        let mut host = |call: Value| -> Result<Value, String> {
            Ok(match call["call"].as_str() {
                Some("select") => {
                    json!({ "admitted": [1], "undecided": [{ "file": "x.ts", "line": 2, "element": "x", "message": "cannot read x" }] })
                }
                Some("evaluate") => json!({ "violations": [
                    { "rule": "r", "element": "x", "file": "x.ts", "line": 2, "message": "cannot read x", "bypassFilters": true }
                ] }),
                _ => json!({ "threw": "not asked" }),
            })
        };
        let mut p = plan(json!([{ "description": "be gone", "cardinality": false }]));
        p["elements"] = json!(2);
        let said = judge(&p, &mut host);
        assert_eq!(said["violations"], json!([{ "host": 0 }]), "{said}");
        assert_eq!(said["evidence"], json!({ "examined": 1 }));
    }

    #[test]
    fn a_condition_context_is_the_builders_own_only_when_it_gave_one() {
        let undecided_rule = |context: Value| {
            let mut host = |call: Value| -> Result<Value, String> {
                Ok(match call["call"].as_str() {
                    Some("select") => {
                        json!({ "admitted": [1], "undecided": [{ "file": "x.ts", "line": 2, "element": "x", "message": "cannot read x" }] })
                    }
                    Some("evaluate") => json!({ "violations": [] }),
                    _ => json!({ "threw": "not asked" }),
                })
            };
            let mut p = plan(json!([{ "description": "be gone", "cardinality": false }]));
            p["elements"] = json!(2);
            p["context"] = context;
            let said = judge(&p, &mut host);
            said["violations"][0]["violation"]["rule"].clone()
        };
        assert_eq!(
            undecided_rule(Value::Null),
            "that start with a should be gone"
        );
        assert_eq!(
            undecided_rule(json!("not a context")),
            "that start with a should be gone"
        );
        assert_eq!(
            undecided_rule(json!({ "rule": "the builder's own" })),
            "the builder's own"
        );
    }

    #[test]
    fn an_unmatched_element_carries_the_suggestion_its_side_gives() {
        let mut keys = sides(&["A", "B"], &["A"], &[], &[]);
        let mut host = move |call: Value| -> Result<Value, String> {
            if call["call"] == "suggest" {
                return Ok(
                    json!({ "value": format!("add a table for element {}", call["element"]) }),
                );
            }
            keys(call)
        };
        let mut p = correspondence(
            json!([0, 1]),
            json!([2]),
            json!({ "checks": [{ "check": "complete" }] }),
        );
        p["suggest"] = json!({ "left": true });
        let said = judge(&p, &mut host);
        assert_eq!(
            made_messages(&said),
            ["class \"B\" has no matching table\n  add a table for element 1"],
            "{said}"
        );
    }

    /// The findings a host's answer holds, read straight from its text where it is plainly a list
    /// of them with their keys, are the findings read from its `Value`, numbered alike; any other
    /// answer is read from its `Value` (finding 6184).
    #[test]
    fn a_hosts_findings_read_from_its_text_are_those_read_from_its_value() {
        let answers = [
            // Plain: read straight.
            r#"{"violations":[{"rule":"r","element":"a","file":"","line":1,"message":"m","ruleId":"x/y"},
                {"rule":"r","element":"b","file":"b.ts","line":0,"message":"n","extra":[[1]]}],
                "keys":[["rule","element","file","line","message","ruleId"],["message","rule","nope"]],
                "evidence":{"examined":2}}"#,
            // One that bypasses the filters: read straight too, as a host's finding is read alike.
            r#"{"violations":[{"rule":"r","bypassFilters":true}],"keys":[["rule","bypassFilters"]]}"#,
            // No keys, fewer keys, a key that is no text, a member the host holds, a key twice, a
            // line that is no line, no list: read from the `Value`.
            r#"{"violations":[{"rule":"r","element":"a","line":2}]}"#,
            r#"{"violations":[{"rule":"r"},{"rule":"s"}],"keys":[["rule"]]}"#,
            r#"{"violations":[{"rule":"r"}],"keys":[["rule",3]]}"#,
            r#"{"violations":[{"rule":"r","element":{"$member":{"held":0}}}],"keys":[["rule","element"]]}"#,
            r#"{"violations":[{"rule":"r","rule":"s"}],"keys":[["rule"]]}"#,
            r#"{"violations":[{"rule":"r","line":-1}],"keys":[["rule","line"]]}"#,
            r#"{"violations":3,"keys":[]}"#,
            r#"{"keys":[]}"#,
        ];
        let read = |answer: &str| -> Result<Read, String> {
            let mut host = |_: Value| Ok(answer.to_string());
            let mut asker = Asker {
                host: &mut host,
                returned: 3,
            };
            let said = asker
                .ask_findings(json!({ "call": "evaluate" }))
                .map_err(|e| format!("{e:?}"))?;
            let evidence = said.evidence().cloned();
            let found = asker.findings_of(said).map_err(|e| format!("{e:?}"))?;
            Ok((found.into_iter().map(numbered).collect(), evidence))
        };
        let from_value = |answer: &str| -> Result<Read, String> {
            let value: Value = serde_json::from_str(answer).map_err(|e| e.to_string())?;
            let mut host = |_: Value| Ok(String::new());
            let mut asker = Asker {
                host: &mut host,
                returned: 3,
            };
            let found = asker.findings(&value).map_err(|e| format!("{e:?}"))?;
            Ok((
                found.into_iter().map(numbered).collect(),
                value.get("evidence").cloned(),
            ))
        };
        let straight = |answer: &str| {
            let mut host = |_: Value| Ok(answer.to_string());
            let mut asker = Asker {
                host: &mut host,
                returned: 0,
            };
            matches!(
                asker.ask_findings(json!({ "call": "evaluate" })),
                Ok(FindingsAnswer::Read { .. })
            )
        };
        for (i, answer) in answers.iter().enumerate() {
            assert_eq!(read(answer), from_value(answer), "{answer}");
            assert_eq!(straight(answer), i < 2, "read straight: {answer}");
        }
        let (found, _) = read(answers[0]).unwrap();
        assert_eq!(found[1].1.keys, Some(vec!["message", "rule"]));
        assert_eq!([found[0].0, found[1].0], [3, 4]);
        // A throw is a throw, however the rest reads.
        let threw = read(r#"{"violations":[],"keys":[],"threw":"no"}"#);
        assert_eq!(threw, Err("Threw(\"no\")".to_string()));
    }

    /// The findings an answer was read into, numbered, and its evidence; or why it was not read.
    type Read = (Vec<(usize, Violation)>, Option<Value>);

    fn numbered(found: Found) -> (usize, Violation) {
        match found {
            Found::Host(at, v) => (at, v),
            Found::Made(v) => (usize::MAX, v),
            Found::Plain { from, count } => (
                from,
                Violation {
                    message: format!("{count} plain"),
                    ..Violation::default()
                },
            ),
        }
    }
}
