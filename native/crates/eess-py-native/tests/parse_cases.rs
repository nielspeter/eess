//! The parse cases: Python sources valid or not as CPython 3.12 to 3.15 answer
//! (`conformance/cases/py-parse/<set>/cases.json`, recorded by `conformance/record/py/parse.py`),
//! replayed through `parse` for each version, each parse on a thread of 512 KiB. The sets:
//! `nesting`, how deep a source may nest (plan 0686, task 4; its inputs written by
//! `record/py/nesting_inputs.py`), and `forms`, the forms Ruff's parser accepts and CPython refuses,
//! with the valid forms beside them (task 5, lab finding 4127); and `chains`, the
//! chains the parser builds in a loop, whose links count toward the depth guard (bug 0688; its
//! inputs written by `record/py/chain_inputs.py`); `escapes`, the escapes a string may hold, the
//! character names of each version's Unicode among them (task 6); and `encodings`, what a source's
//! bytes are in (task 8; its inputs written by `record/py/encoding_inputs.py`); `grammar`, the
//! forms one version has and another does not, tabs and spaces, and brackets never closed (task 7);
//! `compile`, what CPython parses and its compiler refuses, each beside its nearest form that runs
//! (task 7; its inputs written by `record/py/compile_inputs.py`);
//! and two corpora: `ruff`, the sources Ruff's own parser is tested on, valid and not (tasks 9 and
//! 10; copied by `record/py/ruff_inputs.py`), and `cpython`, what CPython's own tests of its grammar
//! and compiler give to it (task 7; taken by `record/py/cpython_sources.py`).
//!
//! CPython's answer and native's are compared as: valid; a syntax error by its message, line and
//! 1-based column (CPython's `offset`; `IndentationError` is a `SyntaxError`, and `Parse` does not
//! carry the class), or by its message alone where CPython gives no place; and CPython's "too complex
//! to parse" (`MemoryError`) and a tree too deep for it to build (`RecursionError`) as eess-py's
//! decline `nested-too-deeply`. A source CPython parses and does not compile is that error (`compiled`;
//! bug 0694). A source in an encoding eess-py does not read is its decline whatever
//! CPython answers (`declined_by_decision`). The corpora are compared by the line of a syntax error
//! alone ([`Compared::ByLine`]). A case that differs fails unless `known-differences.json` names it,
//! with its cause.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::collections::BTreeMap;

use eess_py_native::{Declined, Parse, PyVersion, facts, parse, text};
use serde_json::{Value, json};

mod common;
use common::{Kind, STACK, json_file, place, version};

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

/// The source of these bytes read and parsed on a thread of [`STACK`]; where it parses, its facts
/// are read on that thread too, so the walk over the tree is held to the same stack as the parse and
/// the drop (plan 0686, task 11), and give the same answer.
fn parse_on_small_stack(source: Vec<u8>, version: PyVersion) -> Parse {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let source = match text(&source, version) {
                Ok(source) => source,
                Err(answer) => return answer,
            };
            let answer = parse(source, version);
            if matches!(answer, Parse::Module { .. }) {
                assert!(
                    facts(source, version).is_ok(),
                    "parsed, and its facts were not read"
                );
            }
            answer
        })
        .unwrap()
        .join()
        .unwrap()
}

/// The decline decision 3 of plan 0686 makes of a source (ADR-026 clause 5), whatever CPython
/// answers: its cookie names a codec (`codec`, as CPython's registry names it) that is neither UTF-8
/// nor ASCII, or its bytes are not UTF-8 and no cookie says what they are. CPython refuses a source
/// with a NUL byte, and one whose cookie contradicts its byte-order mark, whatever the codec, so
/// there its own answer stands.
fn declined_by_decision(source: &[u8], answer: &Value) -> Option<Declined> {
    let marked = source.starts_with(b"\xef\xbb\xbf");
    let codec = answer["codec"].as_str();
    if source.contains(&0) || marked && codec.is_some_and(|_| answer["valid"] != json!(true)) {
        return None;
    }
    match codec {
        None | Some("utf-8" | "utf-8-sig") => std::str::from_utf8(source)
            .is_err()
            .then_some(Declined::NotUtf8),
        Some("ascii") => None,
        Some(codec) => Some(Declined::Encoding(codec.to_owned())),
    }
}

/// What of a syntax error a set compares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Compared {
    /// Its message, line and column: a set of what eess-py itself refuses, in CPython's words.
    Whole,
    /// Its line: a corpus, whose errors are the parser's own, in Ruff's words at Ruff's column. That
    /// both refuse is the verdict, and the line is the finding's; the words are bug 0860's.
    ByLine,
}

/// CPython's recorded answer to `source`, as compared.
fn expected(source: &[u8], answer: &Value) -> Value {
    if let Some(declined) = declined_by_decision(source, answer) {
        return json!({ "declined": declined.code() });
    }
    if answer["valid"] == json!(true) {
        return match &answer["compiled"] {
            Value::Null => json!({ "valid": true }),
            refused => expected(source, refused),
        };
    }
    match answer["error"].as_str().unwrap() {
        // Too complex to parse, or a tree too deep to build.
        "MemoryError" | "RecursionError" => json!({ "declined": Declined::NestedTooDeeply.code() }),
        // Of a block not indented, column 0 is a line's start.
        error @ ("SyntaxError" | "IndentationError" | "TabError")
            if answer["lineno"].as_i64() >= Some(1)
                && answer["offset"].as_i64() >= Some(i64::from(error == "SyntaxError")) =>
        {
            json!({
                "message": answer["message"],
                "line": answer["lineno"],
                "column": answer["offset"],
            })
        }
        // Of a `SystemError`, a fault of CPython's compiler, no line is known: it differs from any
        // answer, and is a known difference.
        // Of a number of too many digits, column 0 is no column: its line is known.
        "SyntaxError" if answer["lineno"].as_i64() >= Some(1) => {
            json!({ "message": answer["message"], "line": answer["lineno"] })
        }
        "SyntaxError" | "UnicodeDecodeError" | "UnicodeEncodeError" | "SystemError" => {
            json!({ "message": answer["message"] })
        }
        other => panic!("an answer this runner does not compare: {other}"),
    }
}

/// Native's answer, as compared: of an error, its words and its place in the source's `text`.
fn native(answer: &Parse, text: &str) -> Value {
    match answer {
        Parse::Module { .. } => json!({ "valid": true }),
        Parse::Declined { reason } => json!({ "declined": reason.code() }),
        Parse::SyntaxError { message, offset } => {
            let (line, column) = place(text, *offset);
            json!({ "message": message, "line": line, "column": column })
        }
    }
}

/// `want` and `got`, CPython's answer and native's, as `compared_as` compares them: whether each reads
/// the source, declines it or refuses it, always; and of an error that both have, what is compared, a
/// place where CPython gives one.
fn as_compared(want: Value, got: Value, compared_as: Compared) -> (Value, Value) {
    let refused = want["message"].is_string();
    let unsaid = ["line", "column"].map(|part| (part, refused && want[part].is_null()));
    let kept = |answer: Value| match answer {
        Value::Object(mut error) if error.contains_key("message") => {
            error.retain(|key, _| {
                let asked = compared_as == Compared::Whole || key == "line";
                asked && !unsaid.contains(&(key.as_str(), true))
            });
            json!({ "refused": error })
        }
        read_or_declined => read_or_declined,
    };
    (kept(want), kept(got))
}

/// Replays the set `name` and gives how many sources it holds; a set with no
/// `known-differences.json` lists none.
fn replay(name: &str, compared_as: Compared) -> usize {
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
    let (mut refused_by_both, mut in_other_words) = (0, 0);
    for case in doc["cases"].as_array().unwrap() {
        let file = case["file"].as_str().unwrap();
        let source = PARSE.input(&dir, case);
        for (name, answer) in case["answers"].as_object().unwrap() {
            let version = version(name);
            let parsed = parse_on_small_stack(source.clone(), version);
            let want = expected(&source, answer);
            let got = native(&parsed, text(&source, version).unwrap_or_default());
            if want["message"].is_string() && got["message"].is_string() {
                refused_by_both += 1;
                in_other_words += usize::from(want["message"] != got["message"]);
            }
            let (want, got) = as_compared(want, got, compared_as);
            let key = format!("{file} · {name}");
            let differs = want != got;
            known.saw(&key, Ok(differs), &|| got.clone());
            // A listed difference is the one listed, on both sides: another is no known one.
            let as_listed = listed
                .get(&key)
                .is_some_and(|listed| listed["cpython"] == want && listed["engine"] == got);
            if differs && !as_listed {
                let otherwise = if listed.contains_key(&key) {
                    ", otherwise than known-differences.json records"
                } else {
                    ""
                };
                failures.push(format!("  {key}: CPython {want}, native {got}{otherwise}"));
            }
            compared += 1;
        }
    }
    eprintln!(
        "py-parse/{name}: {compared} comparisons; {refused_by_both} refused by both, {in_other_words} in other words"
    );
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from CPython:\n{}",
        failures.len(),
        failures.join("\n")
    );
    known.check(true);
    doc["cases"].as_array().unwrap().len()
}

/// A source that CPython refuses and names no place for is still refused: read or declined, it
/// differs, whatever the set compares of an error.
#[test]
fn a_source_refused_with_no_place_and_read_differs() {
    let answers = [
        json!({ "error": "SyntaxError", "message": "m", "lineno": null, "offset": null }),
        json!({ "error": "SyntaxError", "message": "m", "lineno": 0, "offset": -1 }),
        json!({ "valid": true, "compiled": { "error": "SyntaxError", "message": "m", "lineno": 0, "offset": 0 } }),
    ];
    let refused = json!({ "message": "other words", "line": 7, "column": 3 });
    for answer in &answers {
        let differs = |got: &Value, compared_as| {
            let (want, got) = as_compared(expected(b"x", answer), got.clone(), compared_as);
            want != got
        };
        for got in [json!({ "valid": true }), json!({ "declined": "encoding" })] {
            assert!(differs(&got, Compared::Whole), "{answer}, {got}");
            assert!(differs(&got, Compared::ByLine), "{answer}, {got}");
        }
        assert!(
            differs(&refused, Compared::Whole),
            "{answer}: in other words"
        );
        assert!(
            !differs(&refused, Compared::ByLine),
            "{answer}: no line to compare"
        );
    }
}

/// Of an error with a line and no column, the line is compared.
#[test]
fn a_source_refused_with_a_line_alone_is_compared_by_it() {
    let answer = json!({ "error": "SyntaxError", "message": "m", "lineno": 2, "offset": 0 });
    for (line, differs) in [(2, false), (3, true)] {
        let got = json!({ "message": "m", "line": line, "column": 3 });
        for compared_as in [Compared::Whole, Compared::ByLine] {
            let (want, got) = as_compared(expected(b"x", &answer), got.clone(), compared_as);
            assert_eq!(want != got, differs, "{want}, {got}");
        }
    }
}

/// The sets the tests below replay.
const SETS: [&str; 9] = [
    "chains",
    "compile",
    "cpython",
    "encodings",
    "escapes",
    "forms",
    "grammar",
    "nesting",
    "ruff",
];

/// Every set recorded under `cases/py-parse` is one the tests replay, so a set added without its
/// test, or a test removed, fails here rather than leave a set unread.
#[test]
fn every_recorded_set_is_replayed() {
    assert_eq!(PARSE.recorded_sets(), SETS);
}

#[test]
fn the_chain_cases_answer_as_cpython_does() {
    let _ = replay(SETS[0], Compared::Whole);
}

// A source and its case taken out together leave a set whole, so the two sets that are copied hold their size.
#[test]
fn cpythons_own_tests_answer_as_cpython_does() {
    assert_eq!(replay(SETS[2], Compared::ByLine), 5363);
}

#[test]
fn the_encodings_answer_as_cpython_and_decision_3_do() {
    let _ = replay(SETS[3], Compared::Whole);
}

/// What CPython's compiler refuses is refused, and its nearest form that runs is read; and there is
/// one of each, so that no check is held by its refusals alone.
#[test]
fn what_cpython_refuses_to_compile_is_refused_and_its_nearest_form_is_read() {
    let _ = replay(SETS[1], Compared::Whole);
    let doc = json_file(&PARSE.set(SETS[1]).join("cases.json"));
    let answers: BTreeMap<&str, &Value> = (doc["cases"].as_array().unwrap().iter())
        .map(|case| (case["file"].as_str().unwrap(), &case["answers"]))
        .collect();
    let runs = |answer: &Value| answer["valid"] == json!(true) && answer["compiled"].is_null();
    let (nearest, refused): (Vec<&str>, Vec<&str>) =
        answers.keys().partition(|file| file.ends_with("-ok.py"));
    assert_eq!(nearest.len(), refused.len());
    for file in refused {
        let nearest = answers[format!("{}-ok.py", file.strip_suffix(".py").unwrap()).as_str()];
        let by_version = answers[file].as_object().unwrap();
        assert!(by_version.values().any(|answer| !runs(answer)), "{file}");
        for (version, answer) in by_version {
            let compared = version == "3.15" || !answer["compiled"].is_null();
            assert!(!compared || runs(&nearest[version]), "{file} · {version}");
        }
    }
}

#[test]
fn the_escapes_answer_as_cpython_does() {
    let _ = replay(SETS[4], Compared::Whole);
}

#[test]
fn the_forms_ruff_accepts_answer_as_cpython_does() {
    let _ = replay(SETS[5], Compared::Whole);
}

#[test]
fn the_grammar_of_each_version_answers_as_cpython_does() {
    let _ = replay(SETS[6], Compared::Whole);
}

#[test]
fn the_nesting_cases_answer_as_cpython_does() {
    let _ = replay(SETS[7], Compared::Whole);
}

#[test]
fn the_parser_corpus_answers_as_cpython_does() {
    assert_eq!(replay(SETS[8], Compared::ByLine), 565);
}

/// The guard bounds the stack a nested source takes, the drop of its tree included: the input of
/// spike 0687 that took the most (149 nested f-strings around 5,000 unary minus signs, 291 KiB in
/// the release profile) is declined on a thread of 512 KiB. Chains: `tests/chains.rs`.
#[test]
fn the_deepest_recorded_input_is_declined_on_a_512_kib_thread() {
    let source = std::fs::read(PARSE.set("nesting").join("inputs/worst-stack.py")).unwrap();
    assert_eq!(
        parse_on_small_stack(source, PyVersion::Py314),
        Parse::Declined {
            reason: Declined::NestedTooDeeply
        }
    );
}
