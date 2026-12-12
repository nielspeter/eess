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
pub use crate::host_rule::{Host, Stopped};
use crate::violation::{Violation, from_host, host_answer};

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
/// host's object with `keys`, and the evidence beside them.
pub fn receipt_answer(receipt: &CollectResult) -> Value {
    let evidence = receipt.evidence.clone().unwrap_or_default();
    json!({
        "judged": true,
        "findings": receipt.violations.iter().map(host_answer).collect::<Vec<_>>(),
        "examined": evidence.examined,
        "sourceEmpty": evidence.source_empty,
        "declaredEmpty": evidence.declared_empty,
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect_result::Evidence;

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
