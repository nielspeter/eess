//! Requests the seam cannot judge as asked, each answered by its reason: a field a dialect's
//! operation needs and was not given, a fix that is not one, a rule whose functions need a host the
//! request did not bring, and a host whose answer is not JSON. The seam is the native engines' own
//! door, so these are pinned here, not recorded from eess.
use std::path::Path;

use crate::support::schema::Schema;
use crate::support::{request, scratch};
use eess_seam::Engine;
use serde_json::{Value, json};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

/// `text` read as JSON, checked against the schema's `answer`.
fn answer(schema: &Schema, text: &str) -> Value {
    let answer: Value = serde_json::from_str(text).unwrap();
    schema
        .check("answer", &answer)
        .unwrap_or_else(|e| panic!("an answer outside the schema: {e}\n{answer}"));
    answer
}

/// A kernel rule whose predicate is a function the caller wrote.
fn rule() -> Value {
    json!({ "plan": {
        "kind": "rule", "class": "WidgetRules", "describe": { "rule": "that named /^a/ should not exist", "id": "w/none" },
        "id": "w/none", "hooks": [], "elements": 1,
        "predicates": [{ "description": "named /^a/" }],
        "conditions": [{ "description": "not exist", "cardinality": true }],
        "reachedShould": true, "misplaced": [],
    } })
}

#[test]
fn a_request_missing_what_its_operation_reads_is_declined_by_its_reason() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("refused-declined");
    let fix = |f: Value| json!({ "fixes": [f], "write": false });
    for (dialect, op, body, detail) in [
        (
            "eess-gherkin",
            "parse",
            json!({ "file": "a.feature", "relPath": "a.feature" }),
            "a parse request with no text `text`",
        ),
        (
            "eess-mermaid",
            "diagram",
            json!({}),
            "a diagram request with no input",
        ),
        (
            "eess",
            "apply-fixes",
            fix(
                json!({ "file": "a.md", "start": -1, "end": 1, "replacement": "x", "describe": "d" }),
            ),
            r#"a fix whose start is not a whole number: {"file":"a.md","start":-1,"end":1,"replacement":"x","describe":"d"}"#,
        ),
        (
            "eess",
            "apply-fixes",
            fix(json!({ "file": 1, "start": 0, "end": 1, "replacement": "x", "describe": "d" })),
            r#"a fix whose file is not a string: {"file":1,"start":0,"end":1,"replacement":"x","describe":"d"}"#,
        ),
        ("eess", "hold", json!({}), "a hold with no value"),
        (
            "eess",
            "release",
            json!({ "held": "x" }),
            "a release that names no held value",
        ),
        (
            "eess-mermaid",
            "parse",
            json!({ "grammar": "class" }),
            "a parse request with no text",
        ),
        (
            "eess-mermaid",
            "read",
            json!({ "text": "classDiagram" }),
            "a read request with no text",
        ),
        (
            "eess-mermaid",
            "function",
            json!({ "name": "mermaidVerdicts", "texts": [] }),
            "a mermaidVerdicts request with no texts or facts",
        ),
        (
            "eess-mermaid",
            "function",
            json!({ "text": "classDiagram" }),
            "a function request with no name or text",
        ),
    ] {
        let r = request(dialect, op, Some(&dir), body);
        let a = answer(&schema, &engine.judge(&r.to_string()));
        assert_eq!(
            a,
            json!({ "declined": "operation-not-read", "detail": detail }),
            "{r}"
        );
    }
}

#[test]
fn a_rule_that_needs_a_host_it_has_not_got_or_cannot_read_is_not_judged() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("refused-host");
    let r = request("eess", "rule", Some(&dir), rule());
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let line = |a: Value| -> Value {
        assert_eq!((&a["stderr"], &a["exit"]), (&json!(""), &json!(0)), "{a}");
        let line: Value = serde_json::from_str(a["stdout"].as_str().unwrap()).unwrap();
        schema
            .check("eess-kernel-rule-said", &line)
            .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
        line
    };
    let no_host = line(answer(&schema, &engine.judge(&r.to_string())));
    assert_eq!(
        no_host,
        json!({ "judged": false, "reason": "a function the caller wrote, and no host to call it on" })
    );
    let not_json = line(answer(
        &schema,
        &engine.judge_with(&r.to_string(), &mut |_| Ok("not json".to_string())),
    ));
    assert_eq!(
        not_json,
        json!({ "judged": false, "reason": "the host's answer is not JSON: expected ident at line 1 column 2" })
    );
}
