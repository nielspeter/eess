//! The facts cases (plan 0686, task 12): Python modules and the facts CPython 3.12, 3.13 and 3.14
//! give them (`conformance/cases/py-facts/<set>/cases.json`, recorded by
//! `conformance/record/py/facts.py` from `ast` and `tokenize`), replayed through `facts` for each
//! version, each on a thread of 512 KiB. The five lists (imports, definitions, calls, changes of
//! `__all__`, comments) are compared fact for fact, in order; a case that differs fails unless
//! `known-differences.json` names it, with its cause.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use eess_py_native::facts::to_json;
use eess_py_native::{PyVersion, facts};
use serde_json::{Value, json};

/// The known list (finding 0014) and decided answers, shared with the other crates' case runners.
#[path = "../../../conformance/replay/known.rs"]
#[expect(
    dead_code,
    reason = "shared with the other runners; this one has no decided answers"
)]
mod known;

mod common;
use common::{Kind, STACK, json_file, version};

const FACTS: Kind = Kind {
    folder: "py-facts",
    recorder: "record/py/facts.py",
};

/// The sets the tests below replay.
const SETS: [&str; 1] = ["facts"];

/// The five lists, as CPython's recorder names them.
const LISTS: [&str; 5] = ["imports", "defs", "calls", "all", "comments"];

/// The facts of `source`, read on a thread of [`STACK`], as compared: the five lists, or why there
/// are none.
fn facts_on_small_stack(source: String, version: PyVersion) -> Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || match facts(&source, version) {
            Ok(facts) => {
                let mut read = to_json("", &facts);
                if let Value::Object(lists) = &mut read {
                    lists.shift_remove("file");
                }
                read
            }
            Err(answer) => json!({ "not read": format!("{answer:?}") }),
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Where native's facts first differ from CPython's: the list and the fact.
fn first_difference(want: &Value, got: &Value) -> String {
    for list in LISTS {
        let (Some(want), Some(got)) = (want[list].as_array(), got[list].as_array()) else {
            return format!("{list}: native {}", got.get(list).unwrap_or(got));
        };
        if let Some((at, (w, g))) = want.iter().zip(got).enumerate().find(|(_, (w, g))| w != g) {
            return format!("{list}[{at}]: CPython {w}, native {g}");
        }
        if want.len() != got.len() {
            return format!("{list}: CPython {} facts, native {}", want.len(), got.len());
        }
    }
    "the lists agree, and the answer has more".to_owned()
}

/// Replays the set `name`; a set with no `known-differences.json` lists none.
fn replay(name: &str) {
    let dir = FACTS.set(name);
    let doc = json_file(&dir.join("cases.json"));
    FACTS.check_the_set_is_whole(name, &dir, &doc);
    let list = dir.join("known-differences.json");
    let known_list = if list.exists() {
        json_file(&list)
    } else {
        json!({ "cases": {} })
    };
    let listed = known_list["cases"].as_object().unwrap();
    let mut known = known::KnownUse::new(
        &format!("cases/py-facts/{name}/known-differences.json"),
        listed.keys().cloned(),
        &dir,
        &["cases"],
    );
    let (mut failures, mut compared, mut facts) = (Vec::new(), 0, 0);
    for case in doc["cases"].as_array().unwrap() {
        let file = case["file"].as_str().unwrap();
        let source = FACTS.input(&dir, case);
        for (name, want) in case["answers"].as_object().unwrap() {
            let got = facts_on_small_stack(source.clone(), version(name));
            let key = format!("{file} · {name}");
            let differs = *want != got;
            known.saw(&key, Ok(differs), &|| got.clone());
            if differs && !listed.contains_key(&key) {
                failures.push(format!("  {key}: {}", first_difference(want, &got)));
            }
            compared += 1;
            facts += LISTS
                .iter()
                .map(|list| want[list].as_array().map_or(0, Vec::len))
                .sum::<usize>();
        }
    }
    eprintln!("py-facts/{name}: {compared} comparisons of {facts} facts");
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from CPython:\n{}",
        failures.len(),
        failures.join("\n")
    );
    known.check(true);
}

/// Every set recorded under `cases/py-facts` is one the tests replay.
#[test]
fn every_recorded_set_is_replayed() {
    assert_eq!(FACTS.recorded_sets(), SETS);
}

#[test]
fn the_facts_cases_answer_as_cpython_does() {
    replay(SETS[0]);
}
