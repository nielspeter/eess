//! A condition that is given an empty list (bug 1271), over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};

const FILES: [(&str, &str); 2] = [
    (
        "/p/src/app/a.ts",
        "import { b } from '../infra/b'\nexport const a = b\n",
    ),
    ("/p/src/infra/b.ts", "export const b = 1\n"),
];
const SO: &str = ", so it asks nothing and can never fail. ";

/// The findings of a rule that `head` begins, with `steps`.
#[track_caller]
fn found(head: &str, steps: Vec<Value>) -> Vec<Value> {
    let options = json!({});
    let said = Held::in_memory(&FILES, &options)
        .answered(head, steps, |call| panic!("nothing is asked: {call}"));
    assert_eq!(said["judged"], true, "{said}");
    said["receipt"]["violations"].as_array().unwrap().clone()
}

fn should() -> Value {
    step("should", &json!([]))
}

/// That the finding is the rule's own, says `names`, and refers to the page of a rule that asserts nothing where it is `alone`.
#[track_caller]
fn told(finding: &Value, names: &str, alone: bool) {
    let message = finding["message"].as_str().unwrap();
    assert!(message.starts_with(&format!("{names}{SO}")), "{message}");
    assert_eq!(finding["bypassFilters"], true, "{finding}");
    let list = names.rsplit(' ').next().unwrap();
    let fix = finding["suggestion"].as_str().unwrap();
    assert!(
        fix.starts_with(&format!("Name the {list}s that it is about.")),
        "{fix}"
    );
    let docs = finding["docs"].as_str().unwrap_or_default();
    assert_eq!(
        docs.ends_with("#a-rule-must-assert-something"),
        alone,
        "{finding}"
    );
}

#[test]
fn a_condition_of_imports_with_no_glob_says_so() {
    for (name, args, words) in [
        ("notImportFrom", json!([]), "\"not import from\""),
        (
            "notImportFromWithOptions",
            json!([[], { "ignoreTypeImports": true }]),
            "\"not import from\"",
        ),
        ("mustNotDependOn", json!([]), "\"not import from\""),
        (
            "onlyHaveTypeImportsFrom",
            json!([]),
            "\"only have type imports from\"",
        ),
        ("typeOnlyFrom", json!([]), "\"only have type imports from\""),
    ] {
        let [one] = &found("modules", vec![should(), step(name, &args)])[..] else {
            panic!("one finding of {name}")
        };
        told(one, &format!("{words} names no glob"), true);
    }
}

#[test]
fn a_condition_of_slices_with_no_name_says_so_whatever_defines_them() {
    let matching = step("matching", &json!(["src/*/"]));
    let assigned = step(
        "assignedFrom",
        &json!([{ "app": "src/app/**", "infra": "src/infra/**" }]),
    );
    for slices in [matching, assigned] {
        for name in ["notDependOn", "respectLayerOrder"] {
            let steps = vec![slices.clone(), should(), step(name, &json!([]))];
            let [one] = &found("slices", steps)[..] else {
                panic!("one finding of {name}")
            };
            told(one, &format!("{name}() names no slice"), true);
        }
    }
}

#[test]
fn one_beside_another_condition_is_told_after_what_that_one_finds() {
    let and = || step("andShould", &json!([]));
    let live = step("notImportFrom", &json!(["**/infra/**"]));
    let steps = vec![should(), step("notImportFrom", &json!([])), and(), live];
    let both = found("modules", steps);
    let [of_code, of_rule] = &both[..] else {
        panic!("two findings: {both:?}")
    };
    assert!(of_code["bypassFilters"].is_null(), "{of_code}");
    told(of_rule, "\"not import from\" names no glob", false);
    // Free of cycles, and asked it: the finding is of the order alone.
    let steps = vec![
        step("matching", &json!(["src/*/"])),
        should(),
        step("beFreeOfCycles", &json!([])),
        and(),
        step("respectLayerOrder", &json!([])),
    ];
    let [one] = &found("slices", steps)[..] else {
        panic!("one finding")
    };
    told(one, "respectLayerOrder() names no slice", false);
}

#[test]
fn nothing_is_said_where_the_rule_can_find_something() {
    let nobody = || {
        vec![
            step("that", &json!([])),
            step(
                "haveNameMatching",
                &json!([{ "regex": "^gone$", "flags": "" }]),
            ),
            should(),
        ]
    };
    // Each import is one that is not allowed.
    let steps = vec![should(), step("onlyImportFrom", &json!([]))];
    let [one] = &found("modules", steps)[..] else {
        panic!("one finding")
    };
    assert!(one["bypassFilters"].is_null(), "{one}");
    // The first module that comes is one too many.
    let mut steps = nobody();
    steps.extend([
        step("notImportFrom", &json!([])),
        step("expectEmpty", &json!([])),
    ]);
    assert_eq!(found("modules", steps), Vec::<Value>::new());
}
