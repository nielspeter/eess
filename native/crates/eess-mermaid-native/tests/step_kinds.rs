//! The kind of each step of eess-mermaid's builder, as this engine reads it (`native/conformance/replay/kinds.rs`),
//! which `steps.json` holds for the description of the rule-writing API (`native/api/eess-mermaid.json`).
#![expect(
    clippy::panic,
    reason = "an integration test: what it cannot read stops it"
)]

#[path = "../../../conformance/replay/kinds.rs"]
mod kinds;

use eess_mermaid_native::plan;
use serde_json::json;

#[test]
fn each_steps_kind_is_the_engines_own_reading_of_it() {
    let from = "@nielspeter/eess-mermaid";
    let diagram =
        json!({ "chain": [{ "name": "diagram", "from": from, "args": ["classDiagram"] }] });
    let named = || json!(["Repository"]);
    let none = || json!([]);
    let builders = vec![(
        "ClassRuleBuilder",
        vec![json!({ "name": "classes", "from": from, "args": [diagram] })],
        vec![
            ("haveStereotype", named()),
            ("haveNameMatching", json!([{ "regex": "^B", "flags": "" }])),
            ("haveNameStartingWith", named()),
            ("haveNameEndingWith", named()),
            ("haveMemberNamed", named()),
            ("haveMethodNamed", named()),
            ("areAbstract", none()),
            ("haveAtLeastOneMethod", none()),
            ("haveNoMembers", none()),
            ("extendName", named()),
            ("notExtendStereotype", named()),
            ("extend", named()),
            ("notExist", none()),
            ("notHaveStereotype", named()),
            ("dependOn", named()),
            ("notDependOn", named()),
            ("notDependOnStereotype", named()),
        ],
    )];
    kinds::hold(env!("CARGO_MANIFEST_DIR"), builders, &|chain| {
        let described = plan::describe_answer(&json!({ "chain": chain }));
        match described["described"]["rule"].as_str() {
            Some(sentence) => Ok(sentence.to_owned()),
            None => Err(described.to_string()),
        }
    });
}
