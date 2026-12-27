//! How a value of a plan is written (`plan-value` in `eess-plan-1.schema.json`; plan 0686, task 80;
//! ADR-027 clause 4), whatever host wrote it: every recorded plan is one the schema takes, and the
//! three forms TypeScript shaped (a pattern, a caller's function, an argument left out) are held to
//! what the schema says of them, by the schema where a shape can say it and by each engine where
//! only it can.
use std::path::{Path, PathBuf};

use crate::py::environment;
use crate::support::schema::Schema;
use crate::support::{request, scratch, ts_project};
use eess_seam::Engine;
use serde_json::{Value, json};

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

fn schema() -> Schema {
    Schema::read(&conformance().join("eess-plan-1.schema.json"))
}

/// Every JSON file under a folder.
fn json_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            json_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "json") {
            found.push(path);
        }
    }
}

/// Each outermost chain of named steps a recorded value holds.
fn chains<'a>(value: &'a Value, found: &mut Vec<&'a Value>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| chains(v, found)),
        Value::Object(fields) => match fields.get("chain") {
            Some(chain @ Value::Array(steps)) if steps.iter().all(|s| s["name"].is_string()) => {
                found.push(chain);
            }
            _ => fields.values().for_each(|v| chains(v, found)),
        },
        _ => {}
    }
}

#[test]
fn every_recorded_plan_is_written_as_the_schema_says() {
    let schema = schema();
    let mut files = Vec::new();
    json_files(&conformance().join("cases"), &mut files);
    let (mut read, mut outside) = (0, Vec::new());
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        if !text.contains("\"chain\"") {
            continue;
        }
        let recorded: Value = serde_json::from_str(&text).unwrap();
        let mut found = Vec::new();
        chains(&recorded, &mut found);
        read += found.len();
        for chain in found {
            if let Err(why) = schema.check("plan-chain", chain) {
                outside.push(format!("{}: {why}", file.display()));
            }
        }
    }
    assert!(read > 8_000, "{read} recorded chains read");
    assert!(
        outside.is_empty(),
        "{} of {read} outside the schema:\n{}",
        outside.len(),
        outside[..outside.len().min(5)].join("\n")
    );
}

#[test]
fn a_pattern_is_ecmascripts_text_and_flags_and_nothing_else() {
    let schema = schema();
    for flags in ["", "i", "g", "gi", "dg", "gv", "u", "dgimsuy"] {
        let pattern = json!({ "regex": "^Foo$", "flags": flags });
        schema.check("plan-value", &pattern).unwrap();
    }
    for (pattern, why) in [
        (json!({ "regex": "Foo" }), "a pattern that names no flags"),
        (
            json!({ "regex": "Foo", "flags": "x" }),
            "Python's verbose flag",
        ),
        (
            json!({ "regex": "Foo", "flags": "I" }),
            "a flag as another host spells it",
        ),
        (json!({ "regex": "Foo", "flags": 2 }), "flags as a number"),
        (json!({ "regex": "Foo", "flags": "ii" }), "one flag twice"),
        (json!({ "regex": "Foo", "flags": "uv" }), "u and v together"),
        (
            json!({ "regex": "Foo", "flags": "", "dialect": "python" }),
            "a pattern in another language's syntax, said beside it",
        ),
        (json!({ "regex": ["Foo"], "flags": "" }), "no text"),
    ] {
        assert!(
            schema.check("plan-value", &pattern).is_err(),
            "taken: {why}"
        );
    }
}

#[test]
fn a_callers_function_is_its_number_and_its_source_is_optional() {
    let schema = schema();
    for function in [
        json!({ "host": 0 }),
        json!({ "host": 0, "description": "are reviewed", "as": "predicate" }),
        json!({ "host": 1, "as": "function", "description": "", "source": null }),
        json!({ "host": 1, "as": "function", "description": "", "source": "() => []" }),
    ] {
        schema.check("plan-value", &function).unwrap();
    }
    for (function, why) in [
        (json!({ "host": "0" }), "a function named by a text"),
        (json!({ "host": -1 }), "a number no host counts from"),
        (
            json!({ "host": 0, "source": 1 }),
            "a source that is no text",
        ),
        (
            json!({ "host": 0, "as": "lambda" }),
            "a kind no engine asks for",
        ),
        (
            json!({ "host": 0, "python": "lambda e: True" }),
            "a text in another language, under its own name",
        ),
    ] {
        assert!(
            schema.check("plan-value", &function).is_err(),
            "taken: {why}"
        );
    }
}

/// An argument the author did not give is absent, never `null` (ADR-027 clause 4): said by the schema of
/// a plan eess-py's host sends, and by the engine, naming the step.
#[test]
fn an_argument_left_out_is_absent_and_never_null() {
    let schema = schema();
    let rule = |args: Value| {
        request(
            "eess-py",
            "rule",
            Some(Path::new("/")),
            json!({ "describe": true, "plan": { "chain": [
                { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{}] }] }] },
                { "name": "should", "args": [] },
                { "name": "beFreeOfCycles", "args": args },
            ] } }),
        )
    };
    let absent = rule(json!([]));
    schema.check("request", &absent).unwrap();
    let absent = said_by(&Engine::new(), &absent);
    assert_ne!(absent["judged"], false, "{absent}");
    let null = rule(json!([null]));
    assert!(schema.check("request", &null).is_err(), "null taken");
    let said = said_by(&Engine::new(), &null);
    assert_eq!(said["judged"], false, "{said}");
    let reason = said["reason"].as_str().unwrap();
    assert!(
        reason.contains("null") && reason.contains("by leaving it out"),
        "{reason}"
    );
}

/// What `engine` answers a request.
fn said_by(engine: &Engine, request: &Value) -> Value {
    let answer: Value = serde_json::from_str(&engine.judge(&request.to_string())).unwrap();
    serde_json::from_str(
        answer["stdout"]
            .as_str()
            .unwrap_or_else(|| panic!("{answer}")),
    )
    .unwrap()
}

/// What each dialect's engine says of a rule whose chain ends with `steps`: the refusal is the engine's, `steps` taken
/// by the schema or not (`written`).
fn by_each_engine(dir: &Path, steps: &Value, written: bool) -> Vec<(&'static str, Value)> {
    let schema = schema();
    let answered = |engine: &Engine, request: &Value| {
        assert_eq!(
            schema.check("request", request).is_ok(),
            written,
            "{request}"
        );
        said_by(engine, request)
    };
    ts_project(dir, 1, true);
    std::fs::write(dir.join("d.mmd"), "classDiagram\n  class Foo\n").unwrap();
    let chain = |first: Value| {
        let mut chain = vec![first, json!({ "name": "that", "args": [] })];
        chain.extend(steps.as_array().unwrap().iter().cloned());
        chain.push(json!({ "name": "should", "args": [] }));
        chain.push(json!({ "name": "notExist", "args": [] }));
        json!({ "chain": chain })
    };
    let made = |package: &str, name: &str, by: &str, given: &str| json!({ "name": name, "from": package, "args": [{ "chain": [{ "name": by, "from": package, "args": [given] }] }] });
    let ts = chain(made(
        "@nielspeter/eess-ts",
        "modules",
        "project",
        "tsconfig.json",
    ));
    let mermaid = chain(made(
        "@nielspeter/eess-mermaid",
        "classes",
        "diagram",
        "d.mmd",
    ));
    vec![
        (
            "eess-ts",
            answered(
                &Engine::new(),
                &request(
                    "eess-ts",
                    "rule",
                    Some(dir),
                    json!({ "id": "r", "plan": ts, "collect": true }),
                ),
            ),
        ),
        (
            "eess-mermaid",
            answered(
                &Engine::new(),
                &request(
                    "eess-mermaid",
                    "rule",
                    Some(dir),
                    json!({ "plan": mermaid }),
                ),
            ),
        ),
        ("eess-md", {
            let engine = Engine::new();
            let corpus = json!({ "id": "c", "root": "/__eess_text_corpus__/c", "documents": [["Foo.md", false, "# Foo\n"]],
                "fileIndex": ["Foo.md"], "roots": ["*.md"], "ignore": [], "texts": { "Foo.md": "# Foo\n" } });
            let held = said_by(&engine, &request("eess-md", "corpus", None, corpus));
            assert_eq!(held["ok"], true, "{held}");
            let docs = chain(
                json!({ "name": "docs", "from": "@nielspeter/eess-md", "args": [{ "corpus": "c" }] }),
            );
            answered(
                &engine,
                &request(
                    "eess-md",
                    "judge",
                    None,
                    json!({ "kind": "rule", "plan": docs }),
                ),
            )
        }),
    ]
}

/// A pattern `RegExp` refuses is refused by every engine, and by its text and its step: the text only an engine can
/// judge, the schema taking the request; the flags the schema turns down too, which no engine reads (bugs 0865 and
/// 0866).
#[test]
fn a_pattern_no_engine_can_read_is_refused_and_never_read_as_another_languages() {
    let dir = scratch("plan-values-pattern");
    let named = |regex: &str, flags: &str| json!([{ "name": "haveNameMatching", "args": [{ "regex": regex, "flags": flags }] }]);
    // `g` and `y` aside: eess-md reads no pattern whose `lastIndex` one test hands to the next.
    for (dialect, said) in by_each_engine(&dir, &named("^Foo$", "dimsu"), true) {
        assert_eq!(said["judged"], true, "{dialect}: {said}");
        assert!(said["refused"].is_null(), "{dialect}: {said}");
    }
    for (regex, flags, written, why) in [
        // Python's named group, its flags inside the text, a possessive quantifier, an open group.
        (
            "(?P<x>Foo)",
            "",
            true,
            " is not read by the native engine: ",
        ),
        ("(?i)foo", "", true, " is not read by the native engine: "),
        ("Fo++", "", true, " is not read by the native engine: "),
        ("(Foo", "i", true, " is not read by the native engine: "),
        // Python's verbose flag, a flag twice, and the two that exclude each other.
        ("Foo", "x", false, ": ECMAScript has no flag `x`"),
        ("Foo", "ii", false, ": the flag `i` is written twice"),
        (
            "Foo",
            "uv",
            false,
            ": the flags `u` and `v` exclude each other",
        ),
    ] {
        for (dialect, said) in by_each_engine(&dir, &named(regex, flags), written) {
            assert_eq!(said["judged"], false, "{dialect} judged {regex}: {said}");
            let reason = said["reason"].as_str().unwrap();
            let start = format!("haveNameMatching(): pattern /{regex}/{flags}{why}");
            assert!(reason.starts_with(&start), "{dialect}: {reason}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A refused pattern is named with the innermost step it was given to, in a rule that is judged and in one that is
/// described, by each dialect whose rules reach the engine as a plan (bug 0866). eess-crossvalidate's do on its own
/// command line alone, as eess-mermaid's do too: `refused_pattern.rs` and `cli_declines.rs` hold those.
#[test]
fn a_refused_pattern_is_named_by_its_innermost_step_judged_or_described() {
    let dir = scratch("plan-values-pattern-step");
    let refused = json!({ "regex": "(?P<x>Foo)", "flags": "" });
    let within = json!([{ "name": "notContain", "args": [{ "chain": [{ "name": "call", "args": [refused] }] }] }]);
    for (dialect, said) in by_each_engine(&dir, &within, true) {
        let reason = said["reason"].as_str().unwrap();
        assert!(
            reason.starts_with("call(): pattern /(?P<x>Foo)/ is not read"),
            "{dialect}: {reason}"
        );
    }
    let schema = schema();
    let rule = |of: &str, within: &str, given: Value| {
        json!({ "chain": [
            { "name": of, "args": [{ "chain": [{ "name": within, "args": [given] }] }] },
            { "name": "should", "args": [] },
            { "name": "notExist", "args": [] },
            { "name": "excluding", "args": [refused] },
        ] })
    };
    std::fs::write(dir.join("a.feature"), "Feature: A\n  Scenario: one\n").unwrap();
    for (dialect, plan) in [
        (
            "eess-gherkin",
            rule("scenarios", "features", json!({ "roots": ["*.feature"] })),
        ),
        ("eess-mermaid", rule("classes", "diagram", json!("d.mmd"))),
        ("eess-py", rule("modules", "project", json!({}))),
    ] {
        // eess-py's engine reads the interpreter from the request, and turns a rule away without it.
        let judged = if dialect == "eess-py" {
            json!({ "plan": plan, "environment": environment(12), "roots": [] })
        } else {
            json!({ "plan": plan })
        };
        for body in [judged, json!({ "plan": plan, "describe": true })] {
            let request = request(dialect, "rule", Some(&dir), body);
            schema.check("request", &request).unwrap();
            let said = said_by(&Engine::new(), &request);
            assert_eq!(said["judged"], false, "{dialect}: {said}");
            let reason = said["reason"].as_str().unwrap();
            assert!(
                reason.starts_with("excluding(): pattern /(?P<x>Foo)/ is not read"),
                "{dialect}: {reason}"
            );
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every pattern of every recorded case, with its flags.
fn patterns(value: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| patterns(v, found)),
        Value::Object(fields) => {
            if let (Some(Value::String(regex)), Some(Value::String(flags))) =
                (fields.get("regex"), fields.get("flags"))
            {
                found.push((regex.clone(), flags.clone()));
            }
            fields.values().for_each(|v| patterns(v, found));
        }
        _ => {}
    }
}

/// What the kernel refuses of a pattern, TypeScript's own `RegExp` refused before it: every pattern the recorded cases
/// hold, as eess-ts, eess-md and eess-mermaid were given it, is read (bug 0865 changes no rule written in TypeScript).
#[test]
fn every_recorded_pattern_is_read() {
    let mut files = Vec::new();
    json_files(&conformance().join("cases"), &mut files);
    let mut found = Vec::new();
    for file in &files {
        // One recorded text holds half a surrogate pair, which serde_json refuses; no pattern does.
        let text = std::fs::read_to_string(file)
            .unwrap()
            .replace("\\udc28", "\\ufffd");
        if text.contains("\"regex\"") {
            patterns(&serde_json::from_str(&text).unwrap(), &mut found);
        }
    }
    let flagged = found.iter().filter(|(_, flags)| !flags.is_empty()).count();
    assert!(
        found.len() > 1700 && flagged > 250,
        "{} patterns, {flagged} with flags",
        found.len()
    );
    for (regex, flags) in found {
        eess_kernel::jsre::compiled(&regex, &flags, None).unwrap();
    }
}
