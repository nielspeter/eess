//! The parse cases: Python sources valid or not as CPython 3.12, 3.13 and 3.14 answer
//! (`conformance/cases/py-parse/<set>/cases.json`, recorded by `conformance/record/py/parse.py`),
//! replayed through `parse` for each version, each parse on a thread of 512 KiB. The sets:
//! `nesting`, how deep a source may nest (plan 0686, task 4; its inputs written by
//! `record/py/nesting_inputs.py`), and `forms`, the forms Ruff's parser accepts and CPython refuses,
//! with the valid forms beside them (task 5, lab finding 4127); and `chains`, the
//! chains the parser builds in a loop, whose links count toward the depth guard (bug 0688; its
//! inputs written by `record/py/chain_inputs.py`).
//!
//! CPython's answer and native's are compared as: valid; a syntax error by its message, line and
//! 1-based column (CPython's `offset`; `IndentationError` is a `SyntaxError`, and `Parse` does not
//! carry the class); and CPython's "too complex to parse" (`MemoryError`) and a tree too deep for
//! it to build (`RecursionError`) as eess-py's decline `nested-too-deeply`. A case that differs fails unless `known-differences.json` names it, with
//! its cause.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use eess_py_native::{Declined, Parse, PyVersion, facts, parse};
use serde_json::{Value, json};

mod common;
use common::{Kind, STACK, json_file, version};

const PARSE: Kind = Kind {
    folder: "py-parse",
    recorder: "record/py/parse.py",
};

/// The known list (finding 0014) and decided answers, shared with the other crates' case runners.
#[path = "../../../conformance/replay/known.rs"]
#[expect(
    dead_code,
    reason = "shared with the other runners; this one has no decided answers"
)]
mod known;

/// `source` parsed on a thread of [`STACK`]; where it parses, its facts are read on that thread
/// too, so the walk over the tree is held to the same stack as the parse and the drop (plan 0686,
/// task 11), and give the same answer.
fn parse_on_small_stack(source: String, version: PyVersion) -> Parse {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let answer = parse(&source, version);
            if matches!(answer, Parse::Module { .. }) {
                assert!(
                    facts(&source, version).is_ok(),
                    "parsed, and its facts were not read"
                );
            }
            answer
        })
        .unwrap()
        .join()
        .unwrap()
}

/// CPython's recorded answer, as compared.
fn expected(answer: &Value) -> Value {
    if answer["valid"] == json!(true) {
        return json!({ "valid": true });
    }
    match answer["error"].as_str().unwrap() {
        // Too complex to parse, or a tree too deep to build.
        "MemoryError" | "RecursionError" => json!({ "declined": Declined::NestedTooDeeply.code() }),
        "SyntaxError" | "IndentationError" | "TabError" => json!({
            "message": answer["message"],
            "line": answer["lineno"],
            "column": answer["offset"],
        }),
        other => panic!("an answer this runner does not compare: {other}"),
    }
}

/// Native's answer, as compared: the line and 1-based column, in characters, of the error's offset.
fn native(answer: &Parse, source: &str) -> Value {
    match answer {
        Parse::Module { .. } => json!({ "valid": true }),
        Parse::Declined { reason } => json!({ "declined": reason.code() }),
        Parse::SyntaxError { message, offset } => {
            let before = &source[..usize::try_from(*offset).unwrap()];
            let line_start = before.rfind('\n').map_or(0, |i| i + 1);
            json!({
                "message": message,
                "line": before.matches('\n').count() + 1,
                "column": before[line_start..].chars().count() + 1,
            })
        }
    }
}

/// Replays the set `name`; a set with no `known-differences.json` lists none.
fn replay(name: &str) {
    let dir = PARSE.set(name);
    let doc = json_file(&dir.join("cases.json"));
    PARSE.check_the_set_is_whole(name, &dir, &doc);
    let list = dir.join("known-differences.json");
    let known_list = if list.exists() {
        json_file(&list)
    } else {
        json!({ "cases": {} })
    };
    let listed = known_list["cases"].as_object().unwrap();
    let mut known = known::KnownUse::new(
        &format!("cases/py-parse/{name}/known-differences.json"),
        listed.keys().cloned(),
        &dir,
        &["cases"],
    );
    let mut failures = Vec::new();
    let mut compared = 0;
    for case in doc["cases"].as_array().unwrap() {
        let file = case["file"].as_str().unwrap();
        let source = PARSE.input(&dir, case);
        for (name, answer) in case["answers"].as_object().unwrap() {
            let parsed = parse_on_small_stack(source.clone(), version(name));
            let (want, got) = (expected(answer), native(&parsed, &source));
            let key = format!("{file} · {name}");
            let differs = want != got;
            known.saw(&key, Ok(differs), &|| got.clone());
            if differs && !listed.contains_key(&key) {
                failures.push(format!("  {key}: CPython {want}, native {got}"));
            }
            compared += 1;
        }
    }
    eprintln!("py-parse/{name}: {compared} comparisons");
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from CPython:\n{}",
        failures.len(),
        failures.join("\n")
    );
    known.check(true);
}

/// The sets the tests below replay.
const SETS: [&str; 3] = ["chains", "forms", "nesting"];

/// Every set recorded under `cases/py-parse` is one the tests replay, so a set added without its
/// test, or a test removed, fails here rather than leave a set unread.
#[test]
fn every_recorded_set_is_replayed() {
    assert_eq!(PARSE.recorded_sets(), SETS);
}

#[test]
fn the_nesting_cases_answer_as_cpython_does() {
    replay(SETS[2]);
}

#[test]
fn the_forms_ruff_accepts_answer_as_cpython_does() {
    replay(SETS[1]);
}

#[test]
fn the_chain_cases_answer_as_cpython_does() {
    replay(SETS[0]);
}

/// The guard bounds the stack a nested source takes, the drop of its tree included: the input of
/// spike 0687 that took the most (149 nested f-strings around 5,000 unary minus signs, 291 KiB in
/// the release profile) is declined on a thread of 512 KiB. Chains: `tests/chains.rs`.
#[test]
fn the_deepest_recorded_input_is_declined_on_a_512_kib_thread() {
    let source =
        std::fs::read_to_string(PARSE.set("nesting").join("inputs/worst-stack.py")).unwrap();
    assert_eq!(
        parse_on_small_stack(source, PyVersion::Py314),
        Parse::Declined {
            reason: Declined::NestedTooDeeply
        }
    );
}
