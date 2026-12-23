//! How a value of a plan is written (`plan-value` in `eess-plan-1.schema.json`; plan 0686, task 80;
//! ADR-027 clause 4), whatever host wrote it: every recorded plan is one the schema takes, and the
//! three forms TypeScript shaped (a pattern, a caller's function, an argument left out) are held to
//! what the schema says of them, by the schema where a shape can say it and by each engine where
//! only it can.
use std::path::{Path, PathBuf};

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
    let absent = answered(&schema, &rule(json!([])));
    assert_ne!(absent["judged"], false, "{absent}");
    let null = rule(json!([null]));
    assert!(schema.check("request", &null).is_err(), "null taken");
    let answer: Value = serde_json::from_str(&Engine::new().judge(&null.to_string())).unwrap();
    let said: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], false, "{said}");
    let reason = said["reason"].as_str().unwrap();
    assert!(
        reason.contains("null") && reason.contains("by leaving it out"),
        "{reason}"
    );
}

/// The answer of a rule's request, which the schema takes: the refusal is the engine's.
fn answered(schema: &Schema, request: &Value) -> Value {
    schema.check("request", request).unwrap();
    let answer: Value = serde_json::from_str(&Engine::new().judge(&request.to_string())).unwrap();
    serde_json::from_str(
        answer["stdout"]
            .as_str()
            .unwrap_or_else(|| panic!("{answer}")),
    )
    .unwrap()
}

/// A request of each dialect whose chain the caller ends with `steps`: what each engine says of it.
fn by_each_engine(schema: &Schema, dir: &Path, steps: &Value) -> Vec<(&'static str, Value)> {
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
                schema,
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
                schema,
                &request(
                    "eess-mermaid",
                    "rule",
                    Some(dir),
                    json!({ "plan": mermaid }),
                ),
            ),
        ),
    ]
}

/// What only an engine can say of a pattern: that its text is not ECMAScript's. The schema takes the
/// request, and the rule is not judged, for a reason that is about the pattern.
#[test]
fn a_pattern_no_engine_can_read_is_refused_and_never_read_as_another_languages() {
    let schema = schema();
    let dir = scratch("plan-values-pattern");
    let named = |regex: &str| json!([{ "name": "haveNameMatching", "args": [{ "regex": regex, "flags": "" }] }]);
    for (dialect, said) in by_each_engine(&schema, &dir, &named("^Foo$")) {
        assert_eq!(said["judged"], true, "{dialect}: {said}");
    }
    // Python's named group, its flags inside the text, a possessive quantifier, an open group.
    for regex in ["(?P<x>Foo)", "(?i)foo", "Fo++", "(Foo"] {
        for (dialect, said) in by_each_engine(&schema, &dir, &named(regex)) {
            assert_eq!(said["judged"], false, "{dialect} judged {regex}: {said}");
            assert!(said["reason"].is_string(), "{dialect}, {regex}: {said}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
