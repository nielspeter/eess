//! A pattern the engine cannot read, in a rule of a recorded rule file (`rules check <plan>`, this crate's own command
//! line and the one door its rules have): refused by its text and the step it was given to, and no report is printed
//! ([bug 0866](../../../../work/bugs/fixed/0866-a-pattern-the-engine-cannot-read-is-refused-without-being-named.md)).
//!
//!   cargo test --offline -p eess-crossvalidate-native --test refused_pattern
use std::path::Path;
use std::process::Command;

use serde_json::json;

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

#[test]
fn a_pattern_the_engine_cannot_read_is_named_with_its_step() {
    let root = scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."));
    let dir = root.join("crossvalidate-refused-pattern");
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    let plan = json!([{ "id": "r", "plan": { "chain": [
        { "name": "correspondence", "args": [] },
        { "name": "excluding", "args": [{ "regex": "(?P<x>A)", "flags": "" }] },
    ] } }]);
    std::fs::write(dir.join("x.rules.ts.plan.json"), plan.to_string()).expect("the plan");
    let out = Command::new(env!("CARGO_BIN_EXE_eess-crossvalidate-native"))
        .args(["rules", "check", "x.rules.ts.plan.json"])
        .current_dir(&dir)
        .output()
        .expect("the binary runs");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        (out.status.code(), out.stdout.len()),
        (Some(2), 0),
        "{said}"
    );
    assert!(
        said.contains("  - r: excluding(): pattern /(?P<x>A)/ is not read by the native engine: "),
        "{said}"
    );
}
