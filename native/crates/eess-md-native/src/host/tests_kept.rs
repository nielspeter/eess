//! What a judgement keeps for the next reading of its rule (`host::kept`), and a caller's anchor
//! rule read through it by `mentions({ resolve })` (bug 1136): what was made of a stand-in, while
//! the host's answer was still wanted, is never served once the answer is there.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{Value, json};

use super::tests_reads::{findings, link_of, rule};
use super::{Host, HostCall};

const FUNCTION: &str = "function";

/// `ids` of the caller's anchor rule, by its place in the plan; its other functions; the caller's
/// predicate and condition over the mentions.
const IDS: u64 = 0;
const KEEPS: u64 = 1;
const PREDICATE: u64 = 2;
const CONDITION: u64 = 3;

/// A mention that links to a heading by GitHub's id of it.
const LINKED: &[(&str, &str)] = &[("a.md", "# A\n\n## Two Words\n\nSee [plan 1](#two-words).\n")];

/// `mentions(c, { pattern: /plan \d/g, resolve })` and `steps`.
fn mentions(resolve: &Value, steps: &[Value]) -> Value {
    let mut chain = vec![json!({ "name": "mentions", "args": [{ "corpus": "t1" },
        { "pattern": { "regex": "plan \\d", "flags": "g" }, "resolve": resolve }] })];
    chain.extend(steps.iter().cloned());
    Value::Array(chain)
}

fn my_anchor_rule() -> Value {
    json!({ "anchorRule": { "name": "mine",
        "ids": { "host": IDS, "as": FUNCTION, "description": "" },
        "keepsHtmlAnchor": { "host": KEEPS, "as": FUNCTION, "description": "" } } })
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

/// `.that().satisfy(<links to no anchor>).should().notExist()`.
fn by_a_predicate() -> Vec<Value> {
    vec![
        step("that", json!([])),
        step(
            "satisfy",
            json!([{ "host": PREDICATE, "as": "predicate", "description": "link to no anchor" }]),
        ),
        step("should", json!([])),
        step("notExist", json!([])),
    ]
}

/// `.should().satisfy(<link to an anchor>)`.
fn by_a_condition() -> Vec<Value> {
    vec![
        step("should", json!([])),
        step(
            "satisfy",
            json!([{ "host": CONDITION, "as": "condition", "description": "link to an anchor" }]),
        ),
    ]
}

/// What a judgement of `chain` said, the times `ids` was called, and the fragment of each target
/// the caller's predicate and condition were handed, in order.
struct Judged {
    said: Value,
    ids: usize,
    handed: Vec<String>,
}

/// The rule judged, `ids` answering `ids`; the predicate and the condition read the fragment of
/// the mention's target, as an author's do.
fn judged(texts: &[(&str, &str)], chain: Value, ids: &Value) -> Judged {
    let mut link = link_of(texts);
    let asked = Cell::new(0);
    let handed = RefCell::new(Vec::new());
    let missed = |mention: &Value| {
        let kind = mention["link"]["target"]["fragment"]["kind"].to_string();
        handed.borrow_mut().push(kind.replace('"', ""));
        kind != "\"found\""
    };
    let mut ask = |text: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let each = |of: &str| call[of].as_array().cloned().unwrap_or_default();
        Ok(match (call["call"].as_str(), call["fn"].as_u64()) {
            (Some("apply"), Some(IDS)) => {
                asked.set(asked.get() + each("args").len());
                json!({ "values": vec![ids.clone(); each("args").len()], "tagged": true })
            }
            (Some("apply"), _) => {
                json!({ "values": vec![json!(false); each("args").len()], "tagged": true })
            }
            (Some("test"), _) => {
                json!({ "values": each("elements").iter().map(missed).collect::<Vec<_>>() })
            }
            _ => json!({ "violations": each("elements").iter().filter(|m| missed(m)).map(|m| {
                json!({ "rule": "r", "element": m["text"], "file": "a.md", "line": m["line"], "message": "a miss" })
            }).collect::<Vec<_>>() }),
        }
        .to_string())
    };
    let ask = Host::new(&mut ask);
    let said = link.answer_with(&rule(chain), Some(&ask));
    Judged {
        said,
        ids: asked.get(),
        handed: handed.into_inner(),
    }
}

/// An `ids` written as documented decides what a mention's link reaches: a finding where the
/// author's rule makes no such id, none where it makes it. Each function is handed the target by
/// the author's rule and no other.
#[test]
fn a_mention_s_target_is_read_by_the_caller_s_anchor_rule() {
    for (ids, fragment, found) in [
        (json!(["h0", "h1"]), "absent", 1),
        (json!(["a", "two-words"]), "found", 0),
    ] {
        for steps in [by_a_predicate(), by_a_condition()] {
            let chain = mentions(&my_anchor_rule(), &steps);
            let j = judged(LINKED, chain, &ids);
            assert_eq!(findings(&j.said).len(), found, "{ids}: {}", j.said);
            assert_eq!(j.ids, 1, "{ids}: called once");
            assert_eq!(j.handed, [fragment], "{ids}: {}", j.said);
        }
    }
}

/// An `ids` of another kind, or of another length than the headings, refuses the rule through
/// `mentions({ resolve })` as through `links().resolve()`, and no function is handed a target read
/// by GitHub's ids in the meantime.
#[test]
fn an_ids_that_breaks_its_contract_refuses_a_rule_over_mentions() {
    for (ids, key, opens) in [
        (
            json!(false),
            "reason",
            "value-not-data: `ids` of the mine anchor rule",
        ),
        (
            json!(null),
            "reason",
            "value-not-data: `ids` of the mine anchor rule",
        ),
        (
            json!(["a", null]),
            "reason",
            "value-not-data: `ids` of the mine anchor rule",
        ),
        (
            json!(["h0"]),
            "refused",
            "anchors: the mine rule gave 1 ids for the 2 headings of a.md",
        ),
    ] {
        for steps in [by_a_predicate(), by_a_condition()] {
            let chain = mentions(&my_anchor_rule(), &steps);
            let j = judged(LINKED, chain, &ids);
            assert!(
                j.said[key]
                    .as_str()
                    .is_some_and(|said| said.starts_with(opens)),
                "{ids}: {}",
                j.said
            );
            assert_eq!(j.handed, Vec::<String>::new(), "{ids}");
        }
    }
}

/// The cost, as a count of makings (each builds the one document's anchors): a rule read three
/// times, for `ids`, then for a predicate inside `not()`, makes its mentions' views twice, of the
/// stand-in and of the answer, and is served them the third time.
#[test]
fn the_views_are_made_again_for_an_answer_that_was_wanted_and_for_no_other_reading() {
    let mut steps = vec![step("that", json!([]))];
    let missed =
        json!({ "host": PREDICATE, "as": "predicate", "description": "link to no anchor" });
    steps.push(step(
        "satisfy",
        json!([{ "chain": [{ "name": "not", "args": [missed] }] }]),
    ));
    steps.extend(by_a_condition());
    let before = crate::resolve::anchor_sets_built();
    let j = judged(
        LINKED,
        mentions(&my_anchor_rule(), &steps),
        &json!(["a", "two-words"]),
    );
    assert_eq!(findings(&j.said).len(), 0, "{}", j.said);
    // The predicate, then the condition over what it left.
    assert_eq!(j.handed, ["found", "found"], "{}", j.said);
    assert_eq!(crate::resolve::anchor_sets_built() - before, 2);
}

/// A value made, in a frame's readings: each `Some(id)` makes it of what the function `id` answers.
fn made(times: &Cell<usize>, of: Option<&HostCall>) -> Rc<String> {
    let make = || -> Result<String, ()> {
        times.set(times.get() + 1);
        Ok(match of.map(|f| f.want(&json!("x"))) {
            None => "nothing asked".into(),
            Some(None) => "a stand-in".into(),
            Some(Some(answer)) => answer.to_string(),
        })
    };
    super::kept("k".into(), make).unwrap_or_default()
}

/// What was made while an answer was wanted is made again by the next reading, and kept once it
/// was made of the answer: made twice for three readings.
#[test]
fn what_was_made_while_an_answer_was_wanted_is_made_again_and_then_kept() {
    let mut ask = |_: &str| Ok(json!({ "values": ["the answer"], "tagged": true }).to_string());
    let host = Host::new(&mut ask);
    let times = Cell::new(0);
    super::open_frame();
    let f = HostCall::registered(7);
    super::start_reading();
    assert_eq!(*made(&times, Some(&f)), "a stand-in");
    f.prefetch(Some(&host), &[json!("x")]).unwrap();
    super::start_reading();
    assert_eq!(*made(&times, Some(&f)), "\"the answer\"");
    super::start_reading();
    assert_eq!(*made(&times, Some(&f)), "\"the answer\"");
    super::close_frame();
    assert_eq!(times.get(), 2);
}

/// What is made of no answer is made once, whatever the reading around it waits for: the cost
/// `kept` is there to save (finding 4861).
#[test]
fn what_asks_nothing_is_kept_in_a_reading_that_waits_for_something_else() {
    let times = Cell::new(0);
    super::open_frame();
    let f = HostCall::registered(7);
    for _ in 0..3 {
        super::start_reading();
        assert!(f.want(&json!("another reader's")).is_none());
        assert_eq!(*made(&times, None), "nothing asked");
        assert!(super::pending());
    }
    super::close_frame();
    assert_eq!(times.get(), 1);
}

/// A refusal noted while a value was made is noted again by the next reading, which starts with
/// none: the value is made again, so the refusal is not lost with it.
#[test]
fn a_refusal_noted_while_a_value_was_made_is_noted_by_every_reading() {
    super::open_frame();
    for _ in 0..3 {
        super::start_reading();
        let kept = super::kept("k".into(), || -> Result<(), ()> {
            super::decline("value-not-data: no list".into());
            Ok(())
        });
        assert!(kept.is_ok());
        assert_eq!(
            super::take_outcome(),
            Some(super::Outcome::Decline("value-not-data: no list".into()))
        );
    }
    super::close_frame();
}
