//! A `mapping()` that keeps no pair (bug 1262), over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};

const FILES: [(&str, &str); 5] = [
    ("/p/src/app/a.ts", "export const a = 1\n"),
    ("/p/src/app/b.ts", "export const b = 1\n"),
    ("/p/src/infra/a.ts", "export const a = 1\n"),
    ("/p/src/infra/c.ts", "export const c = 1\n"),
    ("/p/src/sdk/z.ts", "export const z = 1\n"),
];

const NONE: &str = "mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept: ";

/// The messages of a rule over the folders `layers` of `src`, with `missing` declared. The host's `mapping()` keeps the pairs
/// that `keeps` says, and its condition finds `finds`.
#[track_caller]
fn found(layers: &[&str], missing: &[&str], keeps: bool, finds: &Value) -> Vec<Value> {
    let options = json!({});
    let mut steps: Vec<Value> = layers
        .iter()
        .map(|name| step("layer", &json!([name, format!("src/{name}/**")])))
        .collect();
    let own =
        json!({ "host": 1, "description": "pair up", "ownsEmpty": true, "emptyByEngine": true });
    steps.extend([
        step("mapping", &json!([{ "host": 0 }])),
        step("forEachPair", &json!([])),
        step("should", &json!([own])),
    ]);
    steps.extend(
        missing
            .iter()
            .map(|name| step("expectMissing", &json!([name]))),
    );
    let said = Held::in_memory(&FILES, &options).answered("crossLayer", steps, |call| {
        let call: Value = serde_json::from_str(&call).unwrap();
        let elements = call["elements"].as_array().unwrap().len();
        Ok(if call["call"] == "pairs" {
            json!({ "results": vec![keeps; elements / 2] })
        } else {
            json!({ "violations": finds })
        }
        .to_string())
    });
    assert_eq!(said["judged"], true, "{said}");
    said["receipt"]["violations"].as_array().unwrap().clone()
}

/// That the one finding is the rule's own, and starts with what the pairs of layers `could` have kept.
#[track_caller]
fn told(found: &[Value], could: &str) {
    let [one] = found else {
        panic!("one finding: {found:?}")
    };
    assert_eq!(one["message"], format!("{NONE}{could}."));
    assert_eq!(one["bypassFilters"], true, "{one}");
    let rule = one["rule"].as_str().unwrap();
    assert!(rule.starts_with("cross-layer [app, infra"), "{rule}");
    let fix = one["suggestion"].as_str().unwrap();
    assert!(fix.starts_with("Mend mapping()"), "{fix}");
    assert!(fix.contains(".expectMissing('infra')"), "{fix}");
    assert!(
        fix.contains("keep every pair and let the condition find them"),
        "{fix}"
    );
    assert!(!fix.contains("expectEmpty"), "{fix}");
}

#[test]
fn each_two_layers_are_named_with_the_pairs_they_have() {
    let none = json!([]);
    told(
        &found(&["app", "infra"], &[], false, &none),
        "4 between the layers \"app\" and \"infra\"",
    );
    told(
        &found(&["app", "infra", "sdk"], &[], false, &none),
        "4 between the layers \"app\" and \"infra\", 2 between the layers \"infra\" and \"sdk\"",
    );
}

#[test]
fn two_layers_with_one_that_is_declared_are_not_named() {
    let none = json!([]);
    told(
        &found(&["app", "infra", "data"], &["data"], false, &none),
        "4 between the layers \"app\" and \"infra\"",
    );
    let quiet: Vec<Value> = Vec::new();
    assert_eq!(
        found(&["app", "data", "infra"], &["data"], false, &none),
        quiet
    );
}

#[test]
fn a_rule_that_keeps_a_pair_or_finds_something_is_as_it_was() {
    let quiet: Vec<Value> = Vec::new();
    assert_eq!(found(&["app", "infra"], &[], true, &json!([])), quiet);
    let own = json!([{ "rule": "r", "element": "app", "file": "/p/src/app/a.ts", "line": 1, "message": "none" }]);
    let found = found(&["app", "infra"], &[], false, &own);
    let messages: Vec<&Value> = found.iter().map(|v| &v["message"]).collect();
    assert_eq!(messages, ["none"]);
}
