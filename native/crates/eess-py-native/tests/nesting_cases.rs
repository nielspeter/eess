//! The nesting cases (plan 0686, task 4): how deep Python source may nest, as CPython 3.12, 3.13
//! and 3.14 answer (`conformance/cases/py-parse/nesting/cases.json`, recorded by
//! `conformance/record/py/parse.py` on the inputs `record/py/nesting_inputs.py` writes), replayed
//! through `parse` for each version, each parse on a thread of 512 KiB.
//!
//! CPython's answer and native's are compared as: valid; a syntax error by its message, line and
//! 1-based column (CPython's `offset`; `IndentationError` is a `SyntaxError`, and `Parse` does not
//! carry the class); and CPython's "too complex to parse" (`MemoryError`) as eess-py's decline
//! `nested-too-deeply`. A case that differs fails unless `known-differences.json` names it, with
//! its cause.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::fs;
use std::path::{Path, PathBuf};

use eess_py_native::{Declined, Parse, PyVersion, parse};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The known list (finding 0014) and decided answers, shared with the other crates' case runners.
#[path = "../../../conformance/replay/known.rs"]
#[expect(
    dead_code,
    reason = "shared with the other runners; this one has no decided answers"
)]
mod known;

/// The stack each parse runs on: below the 2 MiB of the seam pool's threads and of a test's, and
/// above the 291 KiB the worst input took in the release profile (finding 6224 of the eess-rust
/// lab), so the guard's budget is pinned with room for this lighter-optimised build.
const STACK: usize = 512 << 10;

fn set() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/py-parse/nesting")
}

fn json_file(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The input `file`, checked against the bytes it was recorded on.
fn input(case: &Value) -> String {
    let file = case["file"].as_str().unwrap();
    let bytes = fs::read(set().join("inputs").join(file)).unwrap();
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        (bytes.len(), sha256.as_str()),
        (
            usize::try_from(case["bytes"].as_u64().unwrap()).unwrap(),
            case["sha256"].as_str().unwrap()
        ),
        "{file}: not the input its answers were recorded on: record it again (record/py/parse.py)"
    );
    String::from_utf8(bytes).unwrap()
}

fn version(name: &str) -> PyVersion {
    PyVersion::ALL
        .into_iter()
        .find(|v| v.name() == name)
        .unwrap_or_else(|| panic!("recorded on CPython {name}, which eess-py does not claim"))
}

/// `source` parsed on a thread of [`STACK`].
fn parse_on_small_stack(source: String, version: PyVersion) -> Parse {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || parse(&source, version))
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
        "MemoryError" => json!({ "declined": Declined::NestedTooDeeply.code() }),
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

#[test]
fn the_nesting_cases_answer_as_cpython_does() {
    let doc = json_file(&set().join("cases.json"));
    let known_list = json_file(&set().join("known-differences.json"));
    let listed = known_list["cases"].as_object().unwrap();
    let mut known = known::KnownUse::new(
        "cases/py-parse/nesting/known-differences.json",
        listed.keys().cloned(),
        &set(),
        &["cases"],
    );
    let mut failures = Vec::new();
    let mut compared = 0;
    for case in doc["cases"].as_array().unwrap() {
        let file = case["file"].as_str().unwrap();
        let source = input(case);
        let answers = case["answers"].as_object().unwrap();
        assert_eq!(
            answers.len(),
            PyVersion::ALL.len(),
            "{file}: not recorded on each CPython eess-py claims"
        );
        for (name, answer) in answers {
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
    eprintln!("py-parse/nesting: {compared} comparisons");
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from CPython:\n{}",
        failures.len(),
        failures.join("\n")
    );
    known.check(true);
}

/// The guard bounds the stack a nested source takes, the drop of its tree included: the input of the spike
/// that took the most (149 nested f-strings around 5,000 unary minus signs, 291 KiB in the release
/// profile) is declined on a thread of 512 KiB.
#[test]
fn the_deepest_recorded_input_parses_on_a_512_kib_thread() {
    let source = fs::read_to_string(set().join("inputs/worst-stack.py")).unwrap();
    assert_eq!(
        parse_on_small_stack(source, PyVersion::Py314),
        Parse::Declined {
            reason: Declined::NestedTooDeeply
        }
    );
}

#[test]
fn the_decline_names_its_reason_and_the_guards_depth() {
    assert_eq!(Declined::NestedTooDeeply.code(), "nested-too-deeply");
    assert_eq!(
        Declined::NestedTooDeeply.message(),
        "nested more than 100 levels deep; eess-py does not judge it"
    );
}
