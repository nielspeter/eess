//! The facts cases (plan 0686, tasks 12 to 16): Python modules and the facts CPython 3.12, 3.13
//! and 3.14 give them (`conformance/cases/py-facts/<set>/cases.json`, recorded by
//! `conformance/record/py/facts.py` from `ast`, `symtable` and `tokenize`), replayed through
//! `facts` for each version, each on a thread of 512 KiB. The lists (imports, definitions, type
//! aliases, variables, calls, references, `except` handlers, changes of `__all__`, comments) are
//! compared fact for fact, in order; a case that differs fails unless `known-differences.json`
//! names it, with its cause.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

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

/// The lists, as CPython's recorder names them.
const LISTS: [&str; 9] = [
    "imports",
    "defs",
    "type_aliases",
    "variables",
    "calls",
    "references",
    "handlers",
    "all",
    "comments",
];

/// The facts of `source`, read on a thread of [`STACK`], as compared: the five lists, or why there
/// are none.
fn facts_on_small_stack(source: String, version: PyVersion) -> Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || match facts(&source, version) {
            Ok(facts) => serde_json::to_value(facts).unwrap(),
            Err(answer) => json!({ "not read": format!("{answer:?}") }),
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Where native's facts first differ from CPython's: the list and the fact.
fn first_difference(want: &Value, got: &Value) -> String {
    if want["error"].is_string() {
        return format!(
            "CPython's {} ({}), native {}",
            want["error"], want["message"], got
        );
    }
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
    scope_difference(&want["scopes"], &got["scopes"], "scopes")
        .unwrap_or_else(|| "the lists agree, and the answer has more".to_owned())
}

/// Where two scope trees first differ: the scope, by its path, and the symbol or child.
fn scope_difference(want: &Value, got: &Value, at: &str) -> Option<String> {
    let path = format!("{at}/{}", want["name"].as_str().unwrap_or("?"));
    for field in ["kind", "name", "line"] {
        if want[field] != got[field] {
            return Some(format!(
                "{path}: {field} CPython {}, native {}",
                want[field], got[field]
            ));
        }
    }
    if want["symbols"] != got["symbols"] {
        let names = |scope: &Value| -> Vec<Value> {
            scope["symbols"].as_array().cloned().unwrap_or_default()
        };
        let (w, g) = (names(want), names(got));
        let only_cpython: Vec<&Value> = w.iter().filter(|s| !g.contains(s)).collect();
        let only_native: Vec<&Value> = g.iter().filter(|s| !w.contains(s)).collect();
        return Some(format!(
            "{path}: symbols CPython {only_cpython:?}, native {only_native:?}"
        ));
    }
    let empty = Vec::new();
    let (w, g) = (
        want["children"].as_array().unwrap_or(&empty),
        got["children"].as_array().unwrap_or(&empty),
    );
    for (w, g) in w.iter().zip(g) {
        if let Some(difference) = scope_difference(w, g, &path) {
            return Some(difference);
        }
    }
    (w.len() != g.len()).then(|| format!("{path}: {} scopes in it, native {}", w.len(), g.len()))
}

/// Replays the set `name`; a set with no `known-differences.json` lists none.
fn replay(name: &str) {
    let dir = FACTS.set(name);
    let doc = json_file(&dir.join("cases.json"));
    FACTS.check_the_set_is_whole(name, &dir, &doc);
    check_the_set_reaches_each_kind(name, &doc);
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

/// What a set must reach, each at least once in CPython's recorded answers: each list, each
/// context of an import, both kinds of definition and `in_class`, each kind of parameter, each
/// kind of change of `__all__`, and both kinds of comment. A set that stops reaching one, by an
/// input removed or re-recorded, fails, so "the facts agree" never covers a kind it compared none
/// of.
fn check_the_set_reaches_each_kind(name: &str, doc: &Value) {
    let answers: Vec<&Value> = doc["cases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|case| case["answers"].as_object().unwrap().values())
        .collect();
    let facts = |list: &str| -> Vec<&Value> {
        answers
            .iter()
            // A version that cannot parse the source answers its syntax error, and has no facts.
            .flat_map(|answer| answer[list].as_array().map_or(&[][..], Vec::as_slice))
            .collect()
    };
    let mut missing = Vec::new();
    for (what, list, field, value) in [
        ("an import", "imports", "kind", json!("import")),
        ("a from-import", "imports", "kind", json!("from")),
        ("a lazy import", "imports", "lazy", json!(true)),
        (
            "a TYPE_CHECKING import",
            "imports",
            "type_checking",
            json!(true),
        ),
        (
            "an ImportError import",
            "imports",
            "try_import_error",
            json!(true),
        ),
        (
            "an import in a function",
            "imports",
            "function",
            json!(true),
        ),
        ("a class", "defs", "kind", json!("class")),
        ("a function", "defs", "kind", json!("function")),
        ("a definition in a class", "defs", "in_class", json!(true)),
        ("an async function", "defs", "async", json!(true)),
        ("a class field", "variables", "in_class", json!(true)),
        ("a module variable", "variables", "in_class", json!(false)),
        (
            "a variable annotated alone",
            "variables",
            "has_value",
            json!(false),
        ),
        ("a bare handler", "handlers", "type", Value::Null),
        ("an except* handler", "handlers", "star", json!(true)),
        ("a handler that raises", "handlers", "raises", json!(true)),
        ("a handler that calls", "handlers", "calls", json!(true)),
        ("a handler that passes", "handlers", "body", json!("pass")),
        (
            "a handler that continues",
            "handlers",
            "body",
            json!("continue"),
        ),
        ("a handler that breaks", "handlers", "body", json!("break")),
        (
            "a handler that returns a constant",
            "handlers",
            "body",
            json!("return_constant"),
        ),
        ("an `=` of __all__", "all", "op", json!("=")),
        ("a `+=` of __all__", "all", "op", json!("+=")),
        ("an extend of __all__", "all", "op", json!("extend")),
        ("an append to __all__", "all", "op", json!("append")),
        ("a change of __all__ not read", "all", "op", json!("other")),
        ("a type: ignore", "comments", "kind", json!("type_ignore")),
        (
            "an eess-exclude comment",
            "comments",
            "kind",
            json!("eess_exclude"),
        ),
    ] {
        if !facts(list).iter().any(|fact| fact[field] == value) {
            missing.push(what.to_owned());
        }
    }
    for kind in ["posonly", "arg", "vararg", "kwonly", "kwarg"] {
        let params = facts("defs");
        let reached = params.iter().any(|def| {
            def["params"]
                .as_array()
                .is_some_and(|params| params.iter().any(|param| param["kind"] == kind))
        });
        if !reached {
            missing.push(format!("a {kind} parameter"));
        }
    }
    let any = |list: &str, test: &dyn Fn(&Value) -> bool| facts(list).into_iter().any(test);
    let params = |fact: &Value| fact["type_params"].as_array().cloned().unwrap_or_default();
    for (what, reached) in [
        (
            "a dotted reference",
            any("references", &|r| {
                r["parts"].as_array().is_some_and(|p| p.len() > 1)
            }),
        ),
        (
            "a handler catching no dotted name",
            any("handlers", &|h| {
                h["catches"]
                    .as_array()
                    .is_some_and(|c| c.contains(&Value::Null))
            }),
        ),
        (
            "a type parameter's bound",
            any("defs", &|d| params(d).iter().any(|p| !p["bound"].is_null())),
        ),
        (
            "a name qualified through an import",
            any("references", &|r| {
                r["qualified"].is_string()
                    && r["qualified"]
                        != r["parts"]
                            .as_array()
                            .map(|p| {
                                Value::from(
                                    p.iter()
                                        .filter_map(Value::as_str)
                                        .collect::<Vec<_>>()
                                        .join("."),
                                )
                            })
                            .unwrap_or_default()
            }),
        ),
        (
            "a dotted name a local binding shadows",
            any("references", &|r| {
                r["parts"].as_array().is_some_and(|p| p.len() > 1)
                    && r["qualified"].is_null()
                    && r["declined"].is_null()
            }),
        ),
        (
            "a star-import decline",
            any("references", &|r| r["declined"] == "star-import"),
        ),
        (
            "a relative-import decline",
            any("references", &|r| r["declined"] == "relative-import"),
        ),
        (
            "an imported-twice decline",
            any("references", &|r| r["declined"] == "imported-twice"),
        ),
        (
            "an instance-attribute decline",
            any("calls", &|c| c["declined"] == "instance-attribute"),
        ),
        (
            "a type parameter's default",
            any("defs", &|d| {
                params(d).iter().any(|p| !p["default"].is_null())
            }),
        ),
    ] {
        if !reached {
            missing.push(what.to_owned());
        }
    }
    for kind in ["typevar", "typevartuple", "paramspec"] {
        let reached = facts("defs")
            .into_iter()
            .chain(facts("type_aliases"))
            .any(|fact| {
                fact["type_params"]
                    .as_array()
                    .is_some_and(|params| params.iter().any(|param| param["kind"] == kind))
            });
        if !reached {
            missing.push(format!("a {kind} type parameter"));
        }
    }
    for (what, list) in [
        ("a call", "calls"),
        ("a reference", "references"),
        ("a type alias", "type_aliases"),
    ] {
        if facts(list).is_empty() {
            missing.push(what.to_owned());
        }
    }
    assert!(
        missing.is_empty(),
        "py-facts/{name} reaches none of: {}",
        missing.join(", ")
    );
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
