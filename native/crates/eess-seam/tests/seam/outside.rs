//! A builder class written outside eess-ts on eess-ts's own `RuleBuilder` (`plan.outside`), driven
//! from Rust: a closure is the host. The request is the schema's `request`, every call the engine
//! makes its `eess-ts-outside-host-call`, the line its `eess-ts-outside-said`; the selection is the
//! host predicate's, the findings the host condition's, and `check()` is eess-ts's terminal.
use std::path::Path;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::schema::Schema;
use crate::support::{request, scratch};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

const NAMES: [&str; 3] = ["UserService", "Helper", "OrderService"];

fn said(engine: &Engine, schema: &Schema, body: Value, calls: &mut Vec<Value>) -> Value {
    let dir = scratch("outside");
    let r = request("eess-ts", "rule", Some(&dir), body);
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let text = engine.judge_with(&r.to_string(), &mut |call: String| {
        let call: Value = serde_json::from_str(&call).unwrap();
        schema
            .check("eess-ts-outside-host-call", &call)
            .unwrap_or_else(|e| panic!("a host call outside the schema: {e}\n{call}"));
        let at: Vec<usize> = call["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| i.as_u64().unwrap() as usize)
            .collect();
        let answer = match call["call"].as_str() {
            Some("elements") => json!({ "count": NAMES.len() }),
            Some("judge") => {
                json!({ "values": at.iter().map(|i| NAMES[*i].ends_with("Service")).collect::<Vec<_>>() })
            }
            Some("evaluate") => json!({
                "violations": at.iter().map(|i| json!({ "rule": call["context"]["rule"], "element": NAMES[*i], "file": "src/a.ts", "line": 1, "message": format!("violated: {}", NAMES[*i]) })).collect::<Vec<_>>(),
                "keys": at.iter().map(|_| json!(["rule", "element", "file", "line", "message"])).collect::<Vec<_>>(),
            }),
            other => panic!("not asked: {other:?}"),
        };
        calls.push(call);
        Ok(answer.to_string())
    });
    let answer: Value = serde_json::from_str(&text).unwrap();
    schema.check("answer", &answer).unwrap();
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    schema
        .check("eess-ts-outside-said", &line)
        .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
    line
}

#[test]
fn a_builder_written_outside_eess_ts_is_judged_through_its_host() {
    let (schema, engine) = (schema(), Engine::new());
    let outside = json!({
        "base": "RuleBuilder", "class": "TestRuleBuilder", "hooks": [], "id": "svc/none",
        "expectEmpty": false, "requireNonEmpty": false, "exclusions": ["UserService"], "silent": [],
        "project": { "tsConfigPath": "/stub/tsconfig.json", "loaded": 2 },
        "predicates": [{ "description": "name matches /Service$/" }],
        "conditions": [{ "description": "always fails", "cardinality": false }],
        "misplaced": [], "reachedShould": true, "globs": false,
    });
    let mut calls = Vec::new();
    let line = said(
        &engine,
        &schema,
        json!({ "id": "svc/none", "plan": { "outside": outside }, "collect": true }),
        &mut calls,
    );
    assert_eq!(line["judged"], true, "{line}");
    assert_eq!(line["receipt"]["examined"], 2, "{line}");
    assert_eq!(line["receipt"]["violations"].as_array().unwrap().len(), 2);
    assert_eq!(calls[2]["elements"], json!([0, 2]));
    assert_eq!(calls[2]["context"]["ruleId"], "svc/none");
    // `check()`: the exclusion drops one finding, the other is stamped and thrown.
    let mut calls = Vec::new();
    let line = said(
        &engine,
        &schema,
        json!({ "id": "svc/none", "plan": { "outside": outside }, "collect": true, "terminal": "check" }),
        &mut calls,
    );
    let threw = line["terminal"]["threw"]["violations"].as_array().unwrap();
    assert_eq!(threw.len(), 1, "{line}");
    assert_eq!(threw[0]["element"], "OrderService");
    assert_eq!(threw[0]["severity"], "error");
}
