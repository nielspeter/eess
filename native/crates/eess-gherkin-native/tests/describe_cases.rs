//! What eess-gherkin's builders say of a rule as declared (`describeRule()`,
//! `native/conformance/cases/dialect-describe/describe.json`, schema `eess-dialect-describe/1`,
//! recorded by `proto/conformance/record/dialect-describe.mjs` from stock 8595143, finding 6053),
//! replayed through the seam's answer (`plan::describe_answer`): each case's steps after
//! `scenarios(features(…))` written into a plan as the host's recorder writes it, and the answer's
//! `described` (its members in order) must be what stock's `describeRule()` returned; where stock
//! threw while the rule was made, the answer must be a refusal by a named reason.
//!
//!   cargo test --offline -p eess-gherkin-native --test describe_cases
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

/// A step's argument as the host's recorder writes it into a plan (core's `toPlan`): a function the
/// adopter wrote is named by its index, with its description and what `satisfy()` reads it as.
fn planned(arg: &Value, hosts: &mut u64) -> Value {
    let host = |description: &Value, hosts: &mut u64, kind: &str| {
        *hosts += 1;
        json!({ "host": *hosts - 1, "description": description, "as": kind })
    };
    match arg {
        Value::Object(o) if o.contains_key("object") => o["object"].clone(),
        Value::Object(o) if o.contains_key("predicate") => {
            host(&o["predicate"], hosts, "predicate")
        }
        Value::Object(o) if o.contains_key("condition") => {
            host(&o["condition"], hosts, "condition")
        }
        other => other.clone(),
    }
}

/// A value as JSON writes it: its members in their order, which equality of values does not read.
fn written(v: &Value) -> String {
    v.to_string()
}

#[test]
fn every_declaration_is_described_as_stock_describes_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/dialect-describe/describe.json");
    let recorded: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("the recorded cases"))
            .expect("JSON");
    assert_eq!(recorded["schema"], "eess-dialect-describe/1");
    assert!(
        recorded["eess"]["commit"]
            .as_str()
            .is_some_and(|c| c.starts_with("8595143")),
        "recorded from stock 8595143"
    );
    let cases: Vec<&Value> = recorded["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|c| c["dialect"] == "eess-gherkin")
        .collect();
    assert!(
        cases.len() >= 10,
        "the cases of eess-gherkin: {}",
        cases.len()
    );
    let mut differing = Vec::new();
    for case in &cases {
        let mut hosts = 0;
        let mut chain = vec![
            json!({ "name": "scenarios", "from": "@nielspeter/eess-gherkin", "args": [{ "chain": [{ "name": "features", "from": "@nielspeter/eess-gherkin", "args": [{ "cwd": "/nowhere", "roots": ["**/*.feature"] }] }] }] }),
        ];
        for step in case["steps"].as_array().expect("steps") {
            let call = step.as_array().expect("a step");
            let args: Vec<Value> = call[1..].iter().map(|a| planned(a, &mut hosts)).collect();
            chain.push(json!({ "name": call[0], "args": args }));
        }
        let answer = eess_gherkin_native::plan::describe_answer(&json!({ "chain": chain }));
        // A builder call stock throws on while the rule is made has no description: the engine
        // refuses the plan by a named reason (finding 6063).
        if let Some(threw) = case["answer"].get("threw") {
            if answer["judged"] != false || !answer["reason"].is_string() {
                differing.push(format!(
                    "{}: {answer} where stock threw {threw}",
                    case["label"]
                ));
            }
            continue;
        }
        let want = &case["answer"]["value"];
        if answer["judged"] != true || written(&answer["described"]) != written(want) {
            differing.push(format!("{}: {answer} where stock {want}", case["label"]));
        }
    }
    assert!(
        differing.is_empty(),
        "{} of {} differ:\n{}",
        differing.len(),
        cases.len(),
        differing.join("\n")
    );
}
