//! The command line's declines: what this program does not port ends it with
//! `eess-mermaid-native: not ported: <reason>` on stderr and exit code 3, before anything is written to
//! stdout (`cli::refuse`). eess-mermaid has no counterpart of these (they are about the recorded plans
//! this program reads in place of the rule files, and the options it leaves to JavaScript), so each is
//! pinned here by its reason; what the CLI answers otherwise is compared with eess by `cli_test_runs`.
//!
//!   cargo test --offline -p eess-mermaid-native --test cli_declines
#![expect(
    clippy::expect_used,
    reason = "an integration test: a file it cannot write or a binary it cannot start stops it"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_eess-mermaid-native");
const RULES: &str = "x.rules.ts";
const DIAGRAM: &str = "classDiagram\n  class A";

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

/// A folder of this test's own in its stage, emptied, with a `plans` folder in it.
fn scratch(name: &str) -> PathBuf {
    let dir = stage_root().join(format!("mermaid-declines-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plans")).expect("the scratch folder");
    dir
}

/// The binary in `dir` with these arguments and no `EESS_MERMAID_PLANS`: exit code, stdout, stderr.
fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .env_remove("EESS_MERMAID_PLANS")
        .output()
        .expect("the binary runs");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// `<command> x.rules.ts --plans plans` over this plan text (none: no plan recorded).
fn with_plan(name: &str, command: &str, plan: Option<&str>) -> (Option<i32>, String, String) {
    let dir = scratch(name);
    if let Some(text) = plan {
        std::fs::write(dir.join("plans").join(format!("{RULES}.plan.json")), text)
            .expect("the plan");
    }
    run(&dir, &[command, RULES, "--plans", "plans"])
}

/// A plan with one recorded `diagram()` call and this default export.
fn plan(default: Value) -> String {
    json!({ "diagrams": [[DIAGRAM]], "resolved": RULES, "file": RULES, "default": default })
        .to_string()
}

/// `classes(<arg>).should().haveStereotype("s")`, as the recorder writes a chain.
fn classes_of(arg: Value) -> Value {
    json!({ "chain": [
        { "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [arg] },
        { "name": "should", "args": [] },
        { "name": "haveStereotype", "args": ["s"] },
    ] })
}

fn diagram(input: &str) -> Value {
    json!({ "chain": [{ "name": "diagram", "from": "@nielspeter/eess-mermaid", "args": [input] }] })
}

#[track_caller]
fn declined(got: (Option<i32>, String, String), reason: &str) {
    assert_eq!(
        got,
        (
            Some(3),
            String::new(),
            format!("eess-mermaid-native: not ported: {reason}\n")
        )
    );
}

#[test]
fn a_rule_file_with_no_recorded_plan() {
    declined(
        with_plan("no-plan", "check", None),
        "no recorded plan for x.rules.ts at plans/x.rules.ts.plan.json; record it with harness/record.mjs",
    );
}

#[test]
fn a_plan_that_is_not_json() {
    let (code, stdout, stderr) = with_plan("not-json", "check", Some("{ not json"));
    assert_eq!((code, stdout.as_str()), (Some(3), ""));
    assert!(
        stderr.starts_with(
            "eess-mermaid-native: not ported: the recorded plan for x.rules.ts at plans/x.rules.ts.plan.json is not JSON: "
        ),
        "{stderr}"
    );
}

#[test]
fn a_plan_missing_what_the_recorder_writes() {
    let cases = [
        ("{}", "the recorded plan has no list of diagram() calls"),
        (
            r#"{ "diagrams": [[1]] }"#,
            "diagram() was given something other than a string",
        ),
        (
            r#"{ "diagrams": [] }"#,
            "the recorded plan does not name the rule file it resolved",
        ),
        (
            r#"{ "diagrams": [], "resolved": "x.rules.ts", "default": {} }"#,
            "the recorded plan's default export has no entries, chain or type",
        ),
    ];
    for (i, (text, reason)) in cases.iter().enumerate() {
        declined(with_plan(&format!("plan-{i}"), "check", Some(text)), reason);
    }
}

#[test]
fn a_default_export_of_a_type_the_recording_does_not_carry() {
    declined(
        with_plan(
            "default-type",
            "check",
            Some(&plan(
                json!({ "chain": [{ "name": "layers", "args": [] }] }),
            )),
        ),
        "the default export is a value of the eess packages whose type the recording does not carry",
    );
}

#[test]
fn entries_this_program_cannot_read() {
    let cases = [
        (
            json!({ "handRolled": true, "sources": {} }),
            "an entry of the default export is a hand-written object with a violations() function, and its text was not recorded".to_string(),
        ),
        (
            json!({ "handRolled": true, "sources": { "violations": "function () { return [] }" } }),
            "an entry of the default export is a hand-written builder: a violations() function that is not `() => …`".to_string(),
        ),
        (
            json!({}),
            "an entry of the default export was recorded with no call chain".to_string(),
        ),
        (
            classes_of(json!("not a diagram")),
            "classes() was given something other than diagram(…)".to_string(),
        ),
        (
            classes_of(diagram("classDiagram\n  class B")),
            "classes() names a diagram() call that was not recorded".to_string(),
        ),
        (
            json!({ "chain": [{ "name": "layers", "from": "@nielspeter/eess-mermaid", "args": [] }, { "name": "should", "args": [] }] }),
            "an entry that starts with \"layers\", not classes(…)".to_string(),
        ),
    ];
    for (i, (entry, reason)) in cases.iter().enumerate() {
        declined(
            with_plan(
                &format!("entry-{i}"),
                "check",
                Some(&plan(json!({ "entries": [entry] }))),
            ),
            reason,
        );
    }
}

#[test]
fn explain_over_a_hand_written_builder() {
    declined(
        with_plan(
            "explain-hand-written",
            "explain",
            Some(&plan(
                json!({ "entries": [{ "handRolled": true, "sources": { "violations": "() => []" } }] }),
            )),
        ),
        "explain over a hand-written builder (its describe() is the rule file's own)",
    );
}

#[test]
fn options_left_to_javascript() {
    let dir = scratch("options");
    declined(
        run(&dir, &["check", "--config", "c.ts", RULES]),
        "--config: a config file is a module, read with JavaScript",
    );
    declined(
        run(&dir, &["check", "--bogus", RULES]),
        "the option --bogus (node's parseArgs throws on an unknown option)",
    );
    declined(
        run(&dir, &["check", "--watch", RULES, "--plans", "plans"]),
        "--watch: watching the files and running again is not ported",
    );
    declined(
        run(&dir, &["check", RULES]),
        "no plans directory: pass --plans <dir> or set EESS_MERMAID_PLANS",
    );
    std::fs::write(dir.join("eess-mermaid.config.ts"), "export default {}\n").expect("config");
    declined(
        run(&dir, &["check", RULES, "--plans", "plans"]),
        "a config file in the working directory: it is a module, read with JavaScript",
    );
}

/// `--format` with no value, or with one that starts with a dash: node's `parseArgs` throws
/// (`ERR_PARSE_ARGS_INVALID_OPTION_VALUE`), so eess-mermaid exits 1 with its error. It used to run
/// the rules in the `auto` format, or read the next option as the format (finding 5003).
#[test]
fn an_option_without_its_value() {
    let dir = scratch("option-value");
    declined(
        run(&dir, &["check", RULES, "--plans", "plans", "--format"]),
        "--format without a value (node's parseArgs throws on it)",
    );
    declined(
        run(&dir, &["-v", "--format"]),
        "--format without a value (node's parseArgs throws on it)",
    );
    declined(
        run(
            &dir,
            &["check", "--format", "--markdown", RULES, "--plans", "plans"],
        ),
        "--format --markdown: node's parseArgs throws on an option value that starts with a dash",
    );
    declined(
        run(&dir, &["check", RULES, "--plans"]),
        "--plans without a value (node's parseArgs throws on it)",
    );
}

/// A default export recorded as an empty call chain is declined by name; it used to index the
/// chain's first call and abort (finding 5002).
#[test]
fn a_default_export_with_an_empty_chain() {
    declined(
        with_plan("empty-chain", "check", Some(&plan(json!({ "chain": [] })))),
        "the default export is a value of the eess packages whose type the recording does not carry",
    );
}

/// `model` without its operand prints the usage and exits 2; it used to index past the arguments
/// and abort (finding 5002).
#[test]
fn a_command_without_its_operands() {
    let dir = scratch("operands");
    let (code, stdout, stderr) = run(&dir, &["model"]);
    assert_eq!((code, stdout.as_str()), (Some(2), ""), "{stderr}");
    assert!(
        stderr.starts_with("usage: eess-mermaid-native model"),
        "{stderr}"
    );
}

/// A pattern the engine cannot read is named, with the step it was given to (bug 0866).
#[test]
fn a_pattern_the_engine_cannot_read() {
    let mut rule = classes_of(diagram(DIAGRAM));
    let steps = rule["chain"].as_array_mut().expect("the chain");
    steps.push(json!({ "name": "excluding", "args": [{ "regex": "(?P<x>A)", "flags": "" }] }));
    let (code, stdout, stderr) = with_plan(
        "pattern",
        "check",
        Some(&plan(json!({ "entries": [rule] }))),
    );
    assert_eq!((code, stdout.as_str()), (Some(3), ""), "{stderr}");
    assert!(
        stderr.starts_with(
            "eess-mermaid-native: not ported: excluding(): pattern /(?P<x>A)/ is not read by the native engine: "
        ),
        "{stderr}"
    );
}
