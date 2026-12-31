//! What a dialect's recorded rule needs of the kernel beside its own builder (the seam's
//! `{"op": "rule"}`, ADR-025 clauses 4 and 6): one call to the host the adopter's functions are
//! called back on, a hand-written predicate asked over a selection, a hand-written condition's
//! context and findings, and the seam's answer. eess-gherkin-native and eess-mermaid-native each
//! judge their own elements with these; an element is its index in the list the dialect holds.
//!
//! The host's calls:
//!
//!   {"call": "test", "fn": id, "elements": [index, …]}  → {"values": [bool, …]}
//!   {"call": "evaluate", "fn": id, "elements": [index, …], "context": {…}}
//!       → {"violations": [finding, …], "keys": [[key, …], …]}
//!   either → {"threw": "<message>"}: the function threw, and the rule throws it
use serde_json::{Map, Value, json};

use crate::collect_result::CollectResult;
use crate::filters::{Exclusion, RuleContext, Silence};
pub use crate::host_rule::{Host, Stopped};
use crate::jsre::why_refused;
use crate::violation::{Violation, from_host, host_answer};
use crate::words::{TYPESCRIPT, Words};

/// One call to `host`: its answer, or what the function threw (`Err`: the host could not answer,
/// or the function threw).
pub fn ask(host: &mut Host<'_>, call: Value) -> Result<Value, Stopped> {
    let answer = host(call).map_err(Stopped::Refused)?;
    if let Some(threw) = answer.get("threw") {
        return Err(Stopped::Threw(threw.as_str().unwrap_or("").to_string()));
    }
    Ok(answer)
}

/// [`ask`] of a rule that may have no host: a function the caller wrote with none to call it on is
/// refused by name.
pub fn ask_if(host: &mut Option<&mut Host<'_>>, call: Value) -> Result<Value, Stopped> {
    match host.as_mut() {
        Some(host) => ask(host, call),
        None => Err(Stopped::Refused(
            "a function the caller wrote, and no host to call it on".to_string(),
        )),
    }
}

/// `.satisfy(predicate)` over `kept`, the elements the predicates before it admitted, as `every()`
/// hands an element on: those the predicate `id` holds for, in order. Nothing kept is nothing
/// asked; a value the host left out admits nothing.
pub fn admitted(
    host: &mut Option<&mut Host<'_>>,
    id: u64,
    kept: &[usize],
) -> Result<Vec<usize>, Stopped> {
    if kept.is_empty() {
        return Ok(Vec::new());
    }
    let answer = ask_if(host, json!({ "call": "test", "fn": id, "elements": kept }))?;
    let values = answer["values"].as_array().cloned().unwrap_or_default();
    Ok(kept
        .iter()
        .zip(
            values
                .iter()
                .map(|v| v.as_bool() == Some(true))
                .chain(std::iter::repeat(false)),
        )
        .filter_map(|(i, keep)| keep.then_some(*i))
        .collect())
}

/// `ConditionContext`, as `conditionContextFrom` makes it: the rule's sentence and the metadata it
/// has.
#[derive(Clone, Copy, Default)]
pub struct ConditionContext<'a> {
    pub rule: &'a str,
    pub because: Option<&'a str>,
    pub rule_id: Option<&'a str>,
    pub suggestion: Option<&'a str>,
    pub docs: Option<&'a str>,
}

impl ConditionContext<'_> {
    /// The context as the host's condition is handed it: an absent member is left out.
    pub fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("rule".into(), json!(self.rule));
        for (key, value) in [
            ("because", self.because),
            ("ruleId", self.rule_id),
            ("suggestion", self.suggestion),
            ("docs", self.docs),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), json!(value));
            }
        }
        Value::Object(out)
    }
}

/// `condition.evaluate(elements, context)` of the condition `id` the adopter wrote, called back on
/// `host`: its findings, each with its object's own keys. A host that returned none returned none.
pub fn evaluated(
    host: &mut Option<&mut Host<'_>>,
    id: u64,
    elements: &[usize],
    context: &ConditionContext<'_>,
) -> Result<Vec<Violation>, Stopped> {
    let answer = ask_if(
        host,
        json!({ "call": "evaluate", "fn": id, "elements": elements, "context": context.json() }),
    )?;
    let found = answer["violations"].as_array().cloned().unwrap_or_default();
    found
        .iter()
        .enumerate()
        .map(|(i, v)| from_host(v, answer["keys"].get(i)).map_err(Stopped::Refused))
        .collect()
}

/// The seam's answer for a judged rule: its evidenced receipt before the filters, each finding the
/// host's object with `keys`, and the evidence beside them: `undecided`, `deadGlob` and `looked` only where
/// the receipt has them, as [`Evidence`](crate::collect_result::Evidence) writes them (spike 0695,
/// point 9).
pub fn receipt_answer(receipt: &CollectResult) -> Value {
    let evidence = receipt.evidence.clone().unwrap_or_default();
    let mut answer = json!({
        "judged": true,
        "findings": receipt.violations.iter().map(host_answer).collect::<Vec<_>>(),
        "examined": evidence.examined,
        "sourceEmpty": evidence.source_empty,
        "declaredEmpty": evidence.declared_empty,
    });
    if evidence.undecided != 0 {
        answer["undecided"] = evidence.undecided.into();
    }
    if let Some(dead_glob) = evidence.dead_glob {
        answer["deadGlob"] = dead_glob.into();
    }
    if let Some(looked) = evidence.looked {
        answer["looked"] = json!(looked);
    }
    answer
}

/// The seam's answer for a judged rule as the kernel's `terminal` takes it (`"context": true`): the
/// receipt before the filters and the rule they filter by, which the host hands on unread, so that a
/// verdict hangs on nothing the host took apart (plan 0686, task 82).
pub fn terminal_answer(receipt: &CollectResult, rule: &RuleContext) -> Value {
    json!({ "judged": true, "receipt": receipt, "rule": rule.said() })
}

/// The seam's answer for a judged rule as its `request` takes it: with `"context": true`
/// [`terminal_answer`], of the rule `filtered_by` says, and [`receipt_answer`] without.
pub fn asked_answer(
    request: &Map<String, Value>,
    receipt: &CollectResult,
    filtered_by: impl FnOnce() -> RuleContext,
) -> Value {
    if request.get("context") == Some(&Value::Bool(true)) {
        terminal_answer(receipt, &filtered_by())
    } else {
        receipt_answer(receipt)
    }
}

/// The seam's answer to a `request` that carries a `plan`: what `judge` makes of it, in the words of
/// the request's `host`, or why not. One for every dialect that reads its rule off the plan alone.
pub fn plan_answer(
    request: &Map<String, Value>,
    judge: impl FnOnce(&Value, Words) -> Result<Value, Stopped>,
) -> Value {
    Words::of_host(request.get("host"))
        .map_err(Stopped::Refused)
        .and_then(|words| judge(request.get("plan").unwrap_or(&Value::Null), words))
        .unwrap_or_else(stopped_answer)
}

/// The seam's answer for `.select()`: the indices of the elements every predicate admits, and
/// whether the source loaded nothing.
pub fn selection_answer(elements: &[usize], source_empty: bool) -> Value {
    json!({ "judged": true, "elements": elements, "sourceEmpty": source_empty })
}

/// The seam's answer for a rule that was not judged: `{"judged": false, "reason"}` for one refused
/// by name, `{"judged": false, "threw"}` for what a hand-written function threw.
pub fn stopped_answer(stopped: Stopped) -> Value {
    match stopped {
        Stopped::Refused(reason) => json!({ "judged": false, "reason": reason }),
        Stopped::Threw(threw) => json!({ "judged": false, "threw": threw }),
    }
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "describe": true}`: `describeRule()` of
/// the rule `describe` reads off the plan's chain, `{"judged": true, "described": …}`, or
/// `{"judged": false, "reason"}` for a plan with no chain or one the dialect does not read. One
/// answer for every dialect that reads its rule off the chain alone, loading nothing.
pub fn described_answer(
    plan: &Value,
    describe: impl FnOnce(&[Value]) -> Result<Value, String>,
) -> Value {
    let Some(chain) = plan["chain"].as_array() else {
        return stopped_answer(Stopped::Refused("a plan with no chain".to_owned()));
    };
    match describe(chain) {
        Ok(described) => json!({ "judged": true, "described": described }),
        Err(why) => stopped_answer(Stopped::Refused(why_refused(plan, &TYPESCRIPT, why))),
    }
}

/// One step of a rule's chain after its subject, as the steps every builder of the family shares
/// leave it: a phase marker, or a step of the dialect's own.
#[derive(Clone, Debug, PartialEq)]
pub enum RuleStep<T> {
    /// `.that()`: back to the predicate phase.
    That,
    /// `.should()`: the condition phase begins.
    Should,
    /// A step the dialect reads.
    Dialect(T),
}

/// The steps every builder of the family shares, read once for every dialect that reads its rule
/// with [`read_rule_steps`] (spike 0695, point 5): the phases, the rule's metadata and reason as
/// `TerminalBuilder` keeps them, its exclusions and its declarations.
#[derive(Clone, Debug)]
pub struct RuleSteps<T> {
    pub steps: Vec<RuleStep<T>>,
    pub id: Option<String>,
    pub because: Option<String>,
    pub suggestion: Option<String>,
    pub docs: Option<String>,
    pub imperative: Option<String>,
    /// What `.excluding(…)` was given, in order, each with what it says of itself ([`read_exclusion`]).
    pub exclusions: Vec<(Exclusion, Silence)>,
    /// `.expectEmpty()` is `Some(true)`, `.expectNonEmpty()` is `Some(false)`.
    pub expect_empty: Option<bool>,
    pub expect_all_excluded: bool,
}

impl<T> Default for RuleSteps<T> {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            id: None,
            because: None,
            suggestion: None,
            docs: None,
            imperative: None,
            exclusions: Vec::new(),
            expect_empty: None,
            expect_all_excluded: false,
        }
    }
}

/// A text argument as a plan writes one: absent is `None`, never `null` (ADR-027 clause 4).
fn text_arg(value: Option<&Value>, what: &str) -> Result<Option<String>, String> {
    match value {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(Value::Null) => Err(format!(
            "{what} is null, where a plan writes an absent value by leaving it out"
        )),
        Some(other) => Err(format!("{what} is {other}, not a text")),
    }
}

/// `rule({ id, because, suggestion, docs, imperative })`: only those keys, each a text.
fn rule_metadata<T>(
    arg: Option<&Value>,
    into: &mut RuleSteps<T>,
) -> Result<Option<String>, String> {
    let fields = arg
        .and_then(Value::as_object)
        .ok_or("rule() was not given an object")?;
    let mut because = None;
    into.id = None;
    into.suggestion = None;
    into.docs = None;
    into.imperative = None;
    for (key, value) in fields {
        let value = text_arg(Some(value), &format!("rule({{ {key} }})"))?;
        match key.as_str() {
            "id" => into.id = value,
            "because" => because = value,
            "suggestion" => into.suggestion = value,
            "docs" => into.docs = value,
            "imperative" => into.imperative = value,
            other => return Err(format!("the rule() field `{other}` is not read natively")),
        }
    }
    Ok(because)
}

/// One argument of `.excluding(…)`: the element, file or message it waives, as a text or as a pattern; and what it says of
/// itself where it is wrapped in `silent(…)` ([`Silence`]).
pub fn read_exclusion(arg: &Value) -> Result<(Exclusion, Silence), String> {
    let (given, silent) = match arg["chain"].as_array().map(Vec::as_slice) {
        Some([made]) if made["name"] == "silent" => {
            let args = &made["args"];
            (&args[0], Silence::stated(args[1].as_str()))
        }
        _ => (arg, Silence::Plain),
    };
    let exclusion = match (given, given["regex"].as_str(), given["flags"].as_str()) {
        (Value::String(text), ..) => Exclusion::Text(text.clone()),
        (_, Some(source), Some(flags)) => Exclusion::pattern(source, flags)?,
        _ if given.get("regex").is_some() => {
            return Err(format!(
                "excluding() was given a pattern that is not text: {given}"
            ));
        }
        _ => {
            return Err(format!(
                "excluding() was given {arg}: it takes texts and patterns, each an element, a file or a message it waives"
            ));
        }
    };
    Ok((exclusion, silent))
}

/// How a dialect reads one of its own steps, given its name and its arguments, or refuses it by name.
pub type DialectStep<'a, T> = dyn FnMut(&str, &[Value]) -> Result<T, String> + 'a;

/// Reads the steps of a chain after its subject: the steps every builder shares (`that`, `and`,
/// `should`, `andShould`, `because`, `rule`, `excluding`, `expectEmpty`, `expectNonEmpty`,
/// `expectAllExcluded`) here, as `RuleBuilder` and `TerminalBuilder` keep them, and every other step
/// by `dialect`, given its name and its arguments, which reads it or refuses it by name. The reason
/// is `TerminalBuilder`'s: `.because(r)` sets it; `.rule(m)` replaces the metadata and sets it from a
/// non-empty `m.because`; `.should()` takes `m.because` when the metadata gives one (`fork()`).
///
/// This is eess-py's subset of what the family reads, eess-py its one user: eess-gherkin,
/// eess-mermaid, eess-md, eess-ts and eess-crossvalidate read these steps their own way, wider here
/// (`null` read as absent, `satisfy()`), and moving them onto one reader is bug 0738's.
pub fn read_rule_steps<T>(
    steps: &[Value],
    dialect: &mut DialectStep<'_, T>,
) -> Result<RuleSteps<T>, String> {
    let mut rule = RuleSteps::default();
    let mut metadata_because: Option<Option<String>> = None;
    for step in steps {
        let name = step["name"]
            .as_str()
            .ok_or_else(|| format!("a step with no name: {step}"))?;
        let args: &[Value] = match step.get("args") {
            None => &[],
            Some(Value::Array(args)) => args,
            Some(other) => {
                return Err(format!(
                    "{name}() with arguments that are not a list: {other}"
                ));
            }
        };
        if let Some(Value::Null) = args.iter().find(|a| a.is_null()) {
            return Err(format!(
                "{name}() was given null, where a plan writes an absent value by leaving it out"
            ));
        }
        match name {
            "that" => rule.steps.push(RuleStep::That),
            // `RuleBuilder`'s `and()` and `andShould()` return the builder as it is.
            "and" | "andShould" => {}
            "should" => {
                rule.steps.push(RuleStep::Should);
                if let Some(Some(because)) = &metadata_because {
                    rule.because = Some(because.clone());
                }
            }
            "because" => {
                rule.because =
                    Some(text_arg(args.first(), "because()")?.ok_or("because() without a reason")?);
            }
            "rule" => {
                let because = rule_metadata(args.first(), &mut rule)?;
                if let Some(b) = because.as_ref().filter(|b| !b.is_empty()) {
                    rule.because = Some(b.clone());
                }
                metadata_because = Some(because);
            }
            "excluding" => {
                for arg in args {
                    rule.exclusions.push(read_exclusion(arg)?);
                }
            }
            "expectEmpty" => rule.expect_empty = Some(true),
            "expectNonEmpty" => rule.expect_empty = Some(false),
            "expectAllExcluded" => rule.expect_all_excluded = true,
            other => rule.steps.push(RuleStep::Dialect(dialect(other, args)?)),
        }
    }
    Ok(rule)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect_result::Evidence;

    fn read(steps: Value) -> Result<RuleSteps<String>, String> {
        read_rule_steps(
            steps.as_array().map(Vec::as_slice).unwrap_or_default(),
            &mut |name, _| {
                if name == "known" {
                    Ok(name.to_string())
                } else {
                    Err(format!("the builder step `{name}()` is not read natively"))
                }
            },
        )
    }

    fn step(name: &str, args: Value) -> Value {
        json!({ "name": name, "args": args })
    }

    /// All that the filters read of a rule stands in what its terminal is asked with (`context_of` in
    /// the seam reads it back): one member lost there is another verdict, or a finding with no name.
    #[test]
    fn a_rule_is_handed_to_its_terminal_whole() {
        let rule = RuleContext {
            id: Some("a/b".into()),
            reason: Some("why".into()),
            suggestion: Some("do".into()),
            docs: Some("https://d".into()),
            describe: Some("should hold".into()),
            exclusions: vec![
                Exclusion::Text("one".into()),
                Exclusion::pattern("T.O", "i").unwrap(),
                Exclusion::Text("three".into()),
            ],
            expect_all_excluded: true,
            silent: [2, 0].into(),
            unstated: [1].into(),
            ..RuleContext::default()
        };
        let receipt = CollectResult::new(Vec::new(), Evidence::examined(3));
        let answer = terminal_answer(&receipt, &rule);
        assert_eq!(
            answer,
            json!({
                "judged": true,
                "receipt": { "violations": [], "evidence": { "examined": 3 } },
                "rule": {
                    "id": "a/b", "reason": "why", "suggestion": "do", "docs": "https://d", "describe": "should hold",
                    "exclusions": [{ "text": "one" }, { "regex": "T.O", "flags": "i" }, { "text": "three" }],
                    "silent": [0, 2],
                    "unstated": [1],
                    "expectAllExcluded": true,
                },
            })
        );
    }

    /// A request says in whose words its plan is judged, and in which form it takes the receipt.
    #[test]
    fn a_plan_is_answered_as_its_request_asks() {
        let answer = |request: Value| {
            let request = request.as_object().unwrap().clone();
            plan_answer(&request, |plan, words| {
                let named = words.step(plan["step"].as_str().unwrap()).to_owned();
                let rule = RuleContext {
                    id: Some(named),
                    ..RuleContext::default()
                };
                let receipt = CollectResult::new(Vec::new(), Evidence::examined(3));
                Ok(asked_answer(&request, &receipt, || rule))
            })
        };
        let plan = json!({ "step": "expectEmpty" });
        let taken = |host: Value| answer(json!({ "plan": plan, "context": true, "host": host }));
        let python = json!({ "language": "python", "spelling": { "expectEmpty": "expect_empty" } });
        assert_eq!(taken(python)["rule"]["id"], "expect_empty");
        let node = answer(json!({ "plan": plan, "context": true }));
        assert_eq!(node["rule"]["id"], "expectEmpty");
        assert_eq!(taken(json!({ "language": "cobol" }))["judged"], false);
        for unasked in [
            json!({ "plan": plan }),
            json!({ "plan": plan, "context": false }),
        ] {
            let answer = answer(unasked);
            assert_eq!(
                (&answer["examined"], &answer["rule"]),
                (&json!(3), &Value::Null)
            );
        }
    }

    /// The reason and metadata the shared steps leave are `TerminalBuilder`'s, as eess-gherkin reads
    /// them (finding 5001): `rule()` replaces the metadata and sets the reason only from a non-empty
    /// `because`, `.should()` takes the metadata's `because`, and `.because('')` is a reason.
    #[test]
    fn the_shared_steps_keep_the_reason_as_the_terminal_builder_does() {
        let because = |steps: Value| read(steps).unwrap().because;
        assert_eq!(
            because(json!([
                step("because", json!(["first"])),
                step("rule", json!([{ "because": "" }]))
            ]))
            .as_deref(),
            Some("first")
        );
        assert_eq!(
            because(json!([
                step("because", json!(["first"])),
                step("rule", json!([{ "id": "x" }]))
            ]))
            .as_deref(),
            Some("first")
        );
        assert_eq!(
            because(json!([step("because", json!([""]))])).as_deref(),
            Some("")
        );
        assert_eq!(
            because(json!([
                step("rule", json!([{ "because": "meta" }])),
                step("because", json!(["later"])),
                step("should", json!([]))
            ]))
            .as_deref(),
            Some("meta")
        );
        let r = read(json!([
            step("rule", json!([{ "id": "a" }])),
            step("rule", json!([{ "docs": "d" }]))
        ]))
        .unwrap();
        assert_eq!(
            (r.id, r.docs.as_deref()),
            (None, Some("d")),
            "the second rule() replaces the first"
        );
    }

    /// The phases, the exclusions and the declarations are read; every other step is the dialect's.
    #[test]
    fn the_shared_steps_are_read_and_the_rest_handed_to_the_dialect() {
        let r = read(json!([
            step("known", json!([])),
            step("and", json!([])),
            step("should", json!([])),
            step("known", json!([])),
            step("that", json!([])),
            step("excluding", json!(["a", { "regex": "^b", "flags": "i" }])),
            step(
                "excluding",
                json!([
                    { "chain": [{ "name": "silent", "args": ["c", "why"] }] },
                    { "chain": [{ "name": "silent", "args": ["d"] }] }
                ])
            ),
            step("expectNonEmpty", json!([])),
            step("expectAllExcluded", json!([])),
        ]))
        .unwrap();
        assert_eq!(
            r.steps,
            vec![
                RuleStep::Dialect("known".to_string()),
                RuleStep::Should,
                RuleStep::Dialect("known".to_string()),
                RuleStep::That
            ]
        );
        let excluded: Vec<(String, Silence)> = r
            .exclusions
            .iter()
            .map(|(e, silent)| match e {
                Exclusion::Text(text) => (text.clone(), *silent),
                Exclusion::Pattern { display, .. } => (display.clone(), *silent),
            })
            .collect();
        let written = [
            ("a", Silence::Plain),
            ("/^b/i", Silence::Plain),
            ("c", Silence::Stated),
            ("d", Silence::Unstated),
        ];
        assert_eq!(excluded, written.map(|(e, silent)| (e.to_string(), silent)));
        assert_eq!((r.expect_empty, r.expect_all_excluded), (Some(false), true));
    }

    /// What the shared reader does not read is refused by name: an unknown step (by the dialect), a
    /// `null` where a plan leaves a value out (ADR-027 clause 4), an unknown `rule()` field, what is
    /// neither a text nor a pattern in `excluding()`, a step with no name.
    #[test]
    fn what_the_shared_reader_does_not_read_is_refused_by_name() {
        let refused = |steps: Value| read(steps).unwrap_err();
        assert!(refused(json!([step("unknown", json!([]))])).contains("`unknown()`"));
        assert!(refused(json!([step("because", json!([null]))])).contains("null"));
        // A dialect's own step given `null` is refused before the dialect reads it.
        assert!(refused(json!([step("known", json!([null]))])).contains("null"));
        assert!(refused(json!([step("rule", json!([{ "id": null }]))])).contains("null"));
        assert!(refused(json!([step("rule", json!([{ "owner": "x" }]))])).contains("`owner`"));
        for given in [
            json!(5),
            json!({ "chain": [{ "name": "files", "args": ["a"] }] }),
        ] {
            let said = refused(json!([step("excluding", json!([given]))]));
            assert!(said.contains("texts and patterns"), "{said}");
        }
        // No flags is not "no flag": a plan writes them, so the reader guesses none.
        assert!(
            refused(json!([step("excluding", json!([{ "regex": "a" }]))])).contains("not text")
        );
        // Python's own group, and its verbose flag: another pattern's, or none (bug 0865).
        for (source, flags, why) in [
            ("(?P<x>a)", "", " is not read by the native engine: "),
            ("a", "x", ": ECMAScript has no flag `x`"),
        ] {
            let said = refused(json!([step(
                "excluding",
                json!([{ "regex": source, "flags": flags }])
            )]));
            assert!(
                said.starts_with(&format!("pattern /{source}/{flags}{why}")),
                "{said}"
            );
        }
        assert!(refused(json!([{ "args": [] }])).contains("no name"));
        assert!(refused(json!([step("because", json!([]))])).contains("without a reason"));
    }

    #[test]
    fn a_predicate_is_asked_about_what_was_kept_and_admits_what_it_holds_for() {
        let mut calls = Vec::new();
        let mut host = |call: Value| -> Result<Value, String> {
            calls.push(call);
            Ok(json!({ "values": [true, false, "yes"] }))
        };
        {
            let mut some: Option<&mut Host<'_>> = Some(&mut host);
            assert_eq!(admitted(&mut some, 7, &[]).ok(), Some(Vec::new()));
            assert_eq!(admitted(&mut some, 7, &[2, 4, 6, 8]).ok(), Some(vec![2]));
        }
        assert_eq!(
            calls,
            [json!({ "call": "test", "fn": 7, "elements": [2, 4, 6, 8] })],
            "nothing kept is nothing asked; a value left out or not true admits nothing"
        );
    }

    #[test]
    fn no_host_is_refused_by_name_and_what_a_function_threw_or_the_host_said_stops_the_rule() {
        let said = |r: Result<Vec<usize>, Stopped>| match r {
            Ok(kept) => json!({ "kept": kept }),
            Err(stopped) => stopped_answer(stopped),
        };
        assert_eq!(
            said(admitted(&mut None, 0, &[1])),
            json!({ "judged": false, "reason": "a function the caller wrote, and no host to call it on" })
        );
        let mut throws = |_: Value| -> Result<Value, String> { Ok(json!({ "threw": "no" })) };
        assert_eq!(
            said(admitted(&mut Some(&mut throws), 0, &[1])),
            json!({ "judged": false, "threw": "no" })
        );
        let mut threw_nothing = |_: Value| -> Result<Value, String> { Ok(json!({ "threw": 5 })) };
        assert_eq!(
            said(admitted(&mut Some(&mut threw_nothing), 0, &[1])),
            json!({ "judged": false, "threw": "" })
        );
        let mut gone = |_: Value| -> Result<Value, String> { Err("the host went away".into()) };
        assert_eq!(
            said(admitted(&mut Some(&mut gone), 0, &[1])),
            json!({ "judged": false, "reason": "the host went away" })
        );
    }

    /// The condition is handed the elements and the context, its absent members left out, and its
    /// findings come back with their own keys; one that is not a finding is refused.
    #[test]
    fn a_condition_is_handed_its_context_and_its_findings_keep_their_keys() {
        let mut calls = Vec::new();
        let mut host = |call: Value| -> Result<Value, String> {
            calls.push(call);
            Ok(json!({
                "violations": [{ "rule": "r", "element": "e", "file": "f", "line": 3, "message": "m" }],
                "keys": [["rule", "element", "file", "line", "message"]],
            }))
        };
        let context = ConditionContext {
            rule: "r",
            because: Some(""),
            docs: Some("d"),
            ..ConditionContext::default()
        };
        let found = evaluated(&mut Some(&mut host), 3, &[0, 2], &context).unwrap_or_default();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].message, "m");
        assert_eq!(
            host_answer(&found[0])["keys"],
            json!(["rule", "element", "file", "line", "message"])
        );
        assert_eq!(
            calls,
            [
                json!({ "call": "evaluate", "fn": 3, "elements": [0, 2], "context": { "rule": "r", "because": "", "docs": "d" } })
            ]
        );
        let mut none = |_: Value| -> Result<Value, String> { Ok(json!({})) };
        assert!(
            evaluated(&mut Some(&mut none), 3, &[0], &context).is_ok_and(|f| f.is_empty()),
            "a host that returned no findings"
        );
        let mut odd = |_: Value| -> Result<Value, String> { Ok(json!({ "violations": [5] })) };
        assert!(matches!(
            evaluated(&mut Some(&mut odd), 3, &[0], &context),
            Err(Stopped::Refused(_))
        ));
    }

    #[test]
    fn the_seam_is_answered_the_receipt_the_selection_or_why_the_rule_stopped() {
        let receipt = CollectResult::new(
            vec![Violation {
                rule: "r".into(),
                ..Violation::default()
            }],
            Evidence {
                examined: 2,
                declared_empty: true,
                ..Evidence::default()
            },
        );
        let a = receipt_answer(&receipt);
        assert_eq!(
            (
                &a["judged"],
                &a["examined"],
                &a["sourceEmpty"],
                &a["declaredEmpty"]
            ),
            (&json!(true), &json!(2), &json!(false), &json!(true))
        );
        assert_eq!(a["findings"][0]["rule"], "r", "{a}");
        // What a receipt has none of is left out, so no other dialect's answer changes.
        assert!(a.get("undecided").is_none() && a.get("deadGlob").is_none());
        assert!(a.get("looked").is_none(), "{a}");
        let looked = crate::notes::Looked::at_part(("r", None), 1, Some(3), "scenarios");
        let a = receipt_answer(&CollectResult::new(Vec::new(), Evidence::looked(looked)));
        assert_eq!(
            (&a["examined"], &a["looked"]),
            (
                &json!(1),
                &json!([{ "rule": "r", "ruleId": null, "examined": 1, "of": 3, "unit": "scenarios" }])
            )
        );
        let evidence = Evidence {
            undecided: 2,
            dead_glob: Some("`x/**` matches no file".into()),
            ..Evidence::default()
        };
        let a = receipt_answer(&CollectResult::new(Vec::new(), evidence));
        assert_eq!(
            (&a["undecided"], &a["deadGlob"]),
            (&json!(2), &json!("`x/**` matches no file"))
        );
        assert_eq!(
            receipt_answer(&CollectResult::bare(Vec::new()))["examined"],
            0,
            "a receipt with no evidence examined nothing"
        );
        assert_eq!(
            selection_answer(&[1, 3], true),
            json!({ "judged": true, "elements": [1, 3], "sourceEmpty": true })
        );
        assert_eq!(
            stopped_answer(Stopped::Refused("why".into())),
            json!({ "judged": false, "reason": "why" })
        );
    }
}
