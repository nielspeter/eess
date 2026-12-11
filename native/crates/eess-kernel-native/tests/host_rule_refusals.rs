//! A host rule (`host_rule::judge`) whose plan or whose host's answer is not what the kernel asked
//! is refused by name, never judged on a guess (finding 5954): the kernel's own protocol with its
//! host, which stock does not have (its rule objects are the caller's code, not a plan and calls
//! back), so these are written here, not recorded. Each refusal says what was missing.
use eess_kernel::host_rule::judge;
use serde_json::{Value, json};

/// A rule over three elements with one predicate and one condition.
fn rule() -> Value {
    json!({ "kind": "rule", "class": "WidgetRules", "describe": { "rule": "widgets" },
            "elements": 3, "predicates": [{ "description": "are widgets" }],
            "conditions": [{ "description": "be gone", "cardinality": false }],
            "reachedShould": true, "misplaced": [] })
}

/// A correspondence of two sides of two elements each, matched by key, checked for completeness.
fn correspondence() -> Value {
    json!({ "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "pairs" },
            "left": { "label": "Left", "ids": [1, 2] }, "right": { "label": "Right", "ids": [3, 4] },
            "matchBy": false, "suggest": { "left": false, "right": false },
            "checks": [{ "check": "complete" }] })
}

/// A host that answers each call from `answers`, by its name and side (`key:left`) or by its name
/// (`key`), and anything else as a throw no test expects.
fn host(answers: Value) -> impl FnMut(Value) -> Result<Value, String> {
    move |call: Value| {
        let name = call["call"].as_str().unwrap_or_default().to_string();
        let sided = format!("{name}:{}", call["side"].as_str().unwrap_or_default());
        Ok(answers
            .get(&sided)
            .or_else(|| answers.get(&name))
            .cloned()
            .unwrap_or_else(|| json!({ "threw": format!("not asked: {sided}") })))
    }
}

/// `judge`'s answer is a refusal whose reason holds `why`.
fn refused(plan: &Value, answers: Value, why: &str) {
    let said = judge(plan, &mut host(answers));
    assert!(
        said["judged"] == false && said["reason"].as_str().is_some_and(|r| r.contains(why)),
        "not refused by {why:?}: {said}"
    );
}

#[test]
fn a_plan_that_is_not_a_kernel_rule_is_refused() {
    let mut plan = rule();
    plan["kind"] = json!("table");
    refused(&plan, json!({}), "not a kernel rule");
    let mut plan = rule();
    plan.as_object_mut().map(|p| p.remove("elements"));
    refused(&plan, json!({}), "a rule with no element count");
}

#[test]
fn an_undecided_cause_without_its_fields_is_refused() {
    let select = |cause: Value| json!({ "select": { "admitted": [], "undecided": [cause] } });
    refused(
        &rule(),
        select(json!({ "line": 1, "element": "e", "message": "m" })),
        "an undecided cause with no `file`",
    );
    refused(
        &rule(),
        select(json!({ "file": "a.ts", "element": "e", "message": "m" })),
        "an undecided cause with no line",
    );
}

#[test]
fn a_condition_that_answers_no_findings_is_refused() {
    refused(
        &rule(),
        json!({ "select": { "admitted": [0], "undecided": [] }, "evaluate": { "found": [] } }),
        "the host returned no findings",
    );
}

#[test]
fn a_correspondence_without_its_sides_is_refused() {
    let mut plan = correspondence();
    plan.as_object_mut().map(|p| p.remove("right"));
    refused(&plan, json!({}), "a correspondence with no right side");
    let mut plan = correspondence();
    plan["left"].as_object_mut().map(|s| s.remove("ids"));
    refused(&plan, json!({}), "a left side with no elements");
}

#[test]
fn a_correspondences_keys_identities_and_relations_that_are_not_what_was_asked_are_refused() {
    let plan = correspondence();
    refused(
        &plan,
        json!({ "key": { "values": ["a"] } }),
        "the host answered 2 elements with something else",
    );
    refused(
        &plan,
        json!({ "key": { "values": [1, 2] } }),
        "a key that is not a string",
    );
    refused(
        &plan,
        json!({ "key:left": { "values": ["a", "b"] }, "key:right": { "values": ["c", "d"] },
                "identify": { "values": [{ "file": "a.ts" }, { "name": "b" }] } }),
        "an identify() that named no string",
    );
    let mut suggesting = correspondence();
    suggesting["suggest"]["left"] = json!(true);
    refused(
        &suggesting,
        json!({ "key:left": { "values": ["a", "b"] }, "key:right": { "values": ["c", "d"] },
                "identify": { "values": [{ "name": "a" }, { "name": "b" }] }, "suggest": { "value": 3 } }),
        "a suggest() that answered no string",
    );
    let mut related = correspondence();
    related["checks"] = json!([{ "check": "relations", "fn": 0 }]);
    refused(
        &related,
        json!({ "key": { "values": ["a", "b"] }, "relations": { "values": ["x", "y"] } }),
        "relations that are not a list",
    );
}
