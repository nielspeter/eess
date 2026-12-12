//! The binary's own errors, which eess has no counterpart of (it is this program's command line, not
//! eess-gherkin's): a request it cannot read ends with `eess-gherkin-native: <reason>` on stderr and
//! exit code 1, and no command (or an unknown one) prints the usage and exits 2. What the commands
//! answer is compared with eess by `gherkin_runs` (the recorded harness runs).
//!
//!   cargo test --offline -p eess-gherkin-native --test cli_errors
#![expect(
    clippy::expect_used,
    reason = "an integration test: a request it cannot write or a binary it cannot start stops it"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_eess-gherkin-native");

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

/// A folder of this test's own in its stage, emptied.
fn scratch(name: &str) -> PathBuf {
    let dir = stage_root().join(format!("gherkin-cli-errors-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("the binary runs")
}

/// `rule <spec>` over one feature file, with these steps.
fn rule(name: &str, steps: serde_json::Value) -> Output {
    let dir = scratch(name);
    std::fs::write(
        dir.join("a.feature"),
        "Feature: A\n  Scenario: same\n  Scenario: same\n",
    )
    .expect("the feature file");
    let spec = serde_json::json!({
        "cwd": dir, "roots": ["*.feature"], "steps": steps, "terminal": "violations",
    });
    let file = dir.join("spec.json");
    std::fs::write(&file, spec.to_string()).expect("the spec");
    run(&["rule", file.to_str().expect("a UTF-8 path")])
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn an_unknown_step_is_an_error_naming_it() {
    let out = rule(
        "unknown-step",
        serde_json::json!([["should"], ["haveNoTitles"]]),
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        "eess-gherkin-native: the builder step `haveNoTitles()` is not read natively\n"
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn an_excluding_pattern_the_matcher_cannot_compile_is_an_error() {
    let out = rule(
        "bad-pattern",
        serde_json::json!([["excluding", { "regex": "(", "flags": "" }], ["should"], ["haveUniqueTitles"]]),
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr(&out).starts_with("eess-gherkin-native: "),
        "{}",
        stderr(&out)
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn no_command_prints_the_usage_and_exits_2() {
    for args in [&[][..], &["frobnicate"][..]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&out).starts_with("usage: eess-gherkin-native parse <file> <relPath>"),
            "{}",
            stderr(&out)
        );
    }
}

/// A command without its operands prints the usage and exits 2; it used to index past the
/// arguments and abort (finding 5002).
#[test]
fn a_command_without_its_operands_prints_the_usage_and_exits_2() {
    for args in [
        &["parse"][..],
        &["parse", "a.feature"],
        &["parse-list"],
        &["load"],
        &["rule"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {}", stderr(&out));
        assert!(
            stderr(&out).starts_with("usage: eess-gherkin-native "),
            "{}",
            stderr(&out)
        );
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn a_list_entry_with_no_file_is_an_error_naming_the_field() {
    let dir = scratch("parse-list-no-file");
    let list = dir.join("list.json");
    std::fs::write(&list, r#"[{ "rel": "a.feature" }]"#).expect("the list");
    let out = run(&["parse-list", list.to_str().expect("a UTF-8 path")]);
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(
        err.starts_with("eess-gherkin-native: ") && err.contains("file"),
        "{err}"
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn one_failing_spec_in_a_list_fails_the_whole_request() {
    let dir = scratch("rule-list");
    std::fs::write(dir.join("a.feature"), "Feature: A\n  Scenario: one\n")
        .expect("the feature file");
    let spec = |steps: serde_json::Value| serde_json::json!({ "cwd": dir, "roots": ["*.feature"], "steps": steps, "terminal": "violations" });
    let specs = serde_json::json!([
        spec(serde_json::json!([["should"], ["haveUniqueTitles"]])),
        spec(serde_json::json!([["should"], ["haveNoTitles"]])),
    ]);
    let file = dir.join("specs.json");
    std::fs::write(&file, specs.to_string()).expect("the specs");
    let out = run(&["rule", file.to_str().expect("a UTF-8 path")]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stderr(&out),
        "eess-gherkin-native: the builder step `haveNoTitles()` is not read natively\n"
    );
    assert!(out.stdout.is_empty());
}
