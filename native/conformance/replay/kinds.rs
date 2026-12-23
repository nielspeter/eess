//! The kind of each step of a dialect's builders, as its engine reads it: a filter, a condition, or either by where it
//! stands (`dual`). The dialect's `steps.json` holds them, written here from the engine's own reading, for the
//! description of the rule-writing API (`native/api/<dialect>.json`, plan 0686, task 82): a TypeScript builder's body
//! does not say it, and a host whose builder has one class for each place in a rule's sentence is generated from it.
//!
//! `EESS_WRITE_STEPS=1` writes `steps.json`, on purpose, after a change to a step.
use std::path::Path;

use serde_json::{Value, json};

/// A step class, the calls that start it, and its own steps with arguments each takes.
pub type Builder = (&'static str, Vec<Value>, Vec<(&'static str, Value)>);

/// The sentence of the rule a chain writes, or why the engine does not read it.
pub type Sentence<'a> = dyn Fn(&[Value]) -> Result<String, String> + 'a;

/// What `step` is after `place` in the rule `head` starts: the rule's sentence says it, `that …` of a filter and
/// `should …` of a condition.
fn read_as(head: &Value, place: &str, step: &Value, sentence: &Sentence<'_>) -> &'static str {
    let chain = [
        head.clone(),
        json!({ "name": place, "args": [] }),
        step.clone(),
    ];
    let sentence = sentence(&chain).unwrap_or_else(|why| panic!("{step} after {place}(): {why}"));
    match sentence.split(' ').next() {
        Some("that") => "filter",
        Some("should") => "condition",
        _ => panic!("{step} after {place}() adds nothing: `{sentence}`"),
    }
}

/// Holds the `steps.json` of the crate in `folder` to what its engine reads of each step of `builders`.
pub fn hold(folder: &str, builders: Vec<Builder>, sentence: &Sentence<'_>) {
    let mut steps = Vec::new();
    for (class, heads, own) in builders {
        for (name, args) in own {
            let step = json!({ "name": name, "args": args });
            let mut kinds: Vec<&str> = heads
                .iter()
                .map(|head| {
                    match (
                        read_as(head, "that", &step, sentence),
                        read_as(head, "should", &step, sentence),
                    ) {
                        (selects, asks) if selects == asks => selects,
                        ("filter", "condition") => "dual",
                        (selects, asks) => panic!(
                            "{class}.{name}() is a {selects} before should() and a {asks} after it"
                        ),
                    }
                })
                .collect();
            kinds.dedup();
            let [kind] = kinds[..] else {
                panic!("{class}.{name}() is {kinds:?}, by the rule it is in")
            };
            steps.push(json!({ "class": class, "name": name, "kind": kind }));
        }
    }
    let written = format!("{:#}\n", json!({ "steps": steps }));
    let path = Path::new(folder).join("steps.json");
    if std::env::var_os("EESS_WRITE_STEPS").is_some()
        && let Err(why) = std::fs::write(&path, &written)
    {
        panic!("{}: {why}", path.display());
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        written,
        "steps.json is not what the engine reads: run with EESS_WRITE_STEPS=1 after changing a step on purpose"
    );
}
