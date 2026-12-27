//! The kind of each step of eess-gherkin's builder, as this engine reads it (`native/conformance/replay/kinds.rs`),
//! which `steps.json` holds for the description of the rule-writing API (`native/api/eess-gherkin.json`).
#![expect(
    clippy::panic,
    reason = "an integration test: what it cannot read stops it"
)]

#[path = "../../../conformance/replay/kinds.rs"]
mod kinds;

use eess_gherkin_native::plan;
use serde_json::json;

#[test]
fn each_steps_kind_is_the_engines_own_reading_of_it() {
    let set = json!({ "chain": [{ "name": "features", "args": [{ "roots": ["**"] }] }] });
    let builders = vec![(
        "ScenarioRuleBuilder",
        vec![json!({ "name": "scenarios", "args": [set] })],
        vec![
            ("haveTag", json!(["wip"])),
            ("resideInFeatureFile", json!(["**/a.feature"])),
            ("haveUniqueTitles", json!([])),
        ],
    )];
    kinds::hold(env!("CARGO_MANIFEST_DIR"), builders, &|chain| {
        plan::read(chain).map(|(rule, _)| rule.description())
    });
}
