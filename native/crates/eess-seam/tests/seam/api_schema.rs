//! The API schema `eess-api/1` (plan 0686, task 75; ADR-027 clause 2) against the descriptions: each
//! `native/api/<dialect>.json` validates as the schema's `description`, and the schema refuses a
//! description a generator could not read. What a description says is held to the TypeScript, and
//! each generated builder to its description, by `npm run check:api`.
use std::path::{Path, PathBuf};

use crate::support::schema::Schema;
use serde_json::{Value, json};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../api")
}

fn schema() -> Schema {
    Schema::read(&folder().join("eess-api-1.schema.json"))
}

/// Each checked-in description, by its file's name.
fn descriptions() -> Vec<(String, Value)> {
    let mut found: Vec<(String, Value)> = std::fs::read_dir(folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| !path.to_string_lossy().ends_with(".schema.json"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, serde_json::from_str(&text).unwrap())
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[test]
fn every_description_is_the_schemas_and_every_dialect_has_one() {
    let schema = schema();
    let mut dialects = schema.enum_of("description", "dialect");
    dialects.sort();
    let found = descriptions();
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names, dialects,
        "one file for each dialect the schema names"
    );
    for (name, description) in &found {
        assert_eq!(description["format"], schema.id(), "{name}");
        assert_eq!(description["dialect"], name.as_str());
        schema
            .check("description", description)
            .unwrap_or_else(|e| panic!("{name} is outside the schema: {e}"));
    }
}

/// `method` as the one method of the one class of a description.
fn with_method(method: Value) -> Value {
    json!({
        "format": "eess-api/1", "dialect": "eess-py", "package": "p", "source": "s",
        "classes": [{ "name": "C", "methods": [method] }], "functions": [], "options": [],
    })
}

#[test]
fn a_description_a_generator_could_not_read_is_refused() {
    let schema = schema();
    let step = || json!({ "name": "m", "role": "step", "params": [], "returns": { "self": true } });
    schema.check("description", &with_method(step())).unwrap();
    let param = |more: Value| {
        let mut p = json!({ "name": "p", "type": { "is": "text" } });
        for (key, value) in more.as_object().unwrap() {
            p[key] = value.clone();
        }
        json!([p])
    };
    // Each way a parameter's type is said (plan 0686, tasks 77 and 78).
    for taken in [
        json!({ "ts": "string | RegExp", "is": "text", "either": [{ "is": "text" }, { "is": "pattern" }] }),
        json!({ "list": { "is": "number" }, "written": "set" }),
        json!({ "map": { "values": { "is": "text" }, "keys": ["a"] } }),
        json!({ "function": { "params": [{ "name": "e", "type": { "is": "anything" } }], "returns": { "is": "flag" } } }),
    ] {
        let mut method = step();
        method["params"] = param(json!({ "type": taken }));
        schema.check("description", &with_method(method)).unwrap();
    }
    // What is changed in a step the schema takes, and why no generator could read it.
    let refused = [
        ("role", json!("helper"), "a role no generator knows"),
        ("kind", json!("predicate"), "a kind of another vocabulary"),
        ("returns", json!({}), "a type that says nothing"),
        ("returns", json!("Self"), "a type that is a text"),
        (
            "params",
            param(json!({ "type": { "is": "txt" } })),
            "a word the vocabulary lacks",
        ),
        (
            "params",
            param(json!({ "keyword": true })),
            "a key the format does not have",
        ),
        (
            "params",
            param(json!({ "optional": false })),
            "an optional said to be none",
        ),
        (
            "params",
            param(json!({ "type": { "oneOf": [] } })),
            "one of no texts",
        ),
        (
            "params",
            param(json!({ "type": { "ts": "string | RegExp" } })),
            "a parameter TypeScript alone can read",
        ),
        (
            "params",
            param(json!({ "type": { "options": [{ "name": "f", "type": { "ts": "string" } }] } })),
            "an option TypeScript alone can read",
        ),
        (
            "params",
            param(
                json!({ "type": { "function": { "params": [], "returns": { "ts": "boolean" } } } }),
            ),
            "a caller's function whose answer TypeScript alone can read",
        ),
        (
            "params",
            param(json!({ "type": { "either": [{ "is": "text" }] } })),
            "either of one type",
        ),
        (
            "params",
            param(json!({ "type": { "map": { "keys": ["a"] } } })),
            "a map of no type",
        ),
        (
            "params",
            param(json!({ "type": { "list": { "is": "text" }, "written": "list" } })),
            "a list written in a form no plan has",
        ),
        (
            "overloads",
            json!([{ "params": [], "returns": { "self": true } }, { "params": [], "returns": { "self": true } }]),
            "one signature, and overloads beside it",
        ),
    ];
    for (key, value, why) in refused {
        let mut method = step();
        method[key] = value;
        assert!(
            schema.check("description", &with_method(method)).is_err(),
            "taken: {why}"
        );
    }
    let mut no_signature = step();
    no_signature.as_object_mut().unwrap().remove("returns");
    assert!(
        schema
            .check("description", &with_method(no_signature))
            .is_err()
    );
}
