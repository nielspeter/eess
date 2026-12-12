//! This program's own answers where eess-ts has none to compare with: the plans and matchers files it
//! reads in place of rule files, and its own commands (`project`, `exports`, `glob`). A plan or
//! matchers file it cannot read ends an eess-ts command (`explain`, `doctor`, `check --watch`) with a
//! decline (`eess-ts-native: <reason>`, exit 2); an own command's bad input ends it with an error
//! (exit 1); a check a watch runs (`EESS_TS_NATIVE_WATCH_RUN`) turns its error into a decline, so
//! the watch ends with it. What the commands answer otherwise is compared with eess-ts by the
//! recorded runs (`cli_commands`, `cli_runs`, `watch_runs`, `serve_runs`).
//!
//!   cargo test --offline -p eess-ts-native --test cli_errors
#![expect(
    clippy::expect_used,
    reason = "an integration test: a file it cannot write or a binary it cannot start stops it"
)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_eess-ts-native");

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

/// A folder of this test's own in its stage, emptied, with these files.
fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = stage_root().join(format!("ts-cli-errors-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    for (rel, text) in files {
        std::fs::write(dir.join(rel), text).expect("a file");
    }
    dir
}

fn run_in(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(BIN);
    command
        .args(args)
        .current_dir(dir)
        .env_remove("EESS_TS_NATIVE_WATCH_RUN");
    for (k, v) in env {
        command.env(k, v);
    }
    command.output().expect("the binary runs")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Exit `code`, nothing on stdout, and stderr starting `eess-ts-native: <prefix>`.
#[track_caller]
fn ends(out: &Output, code: i32, prefix: &str) {
    assert_eq!(out.status.code(), Some(code), "{}", stderr(out));
    assert!(
        out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let wanted = format!("eess-ts-native: {prefix}");
    assert!(
        stderr(out).starts_with(&wanted),
        "{} (wanted {wanted})",
        stderr(out)
    );
}

const NOT_JSON: &str = "{ not json";
const NO_FILE: &str = "No such file or directory (os error 2)";
/// A rule this engine cannot read: a condition eess-ts's `modules()` does not have.
const UNREAD: &str = r#"[{ "id": "x/unread", "plan": { "chain": [
  { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] }] },
  { "name": "should", "args": [] }, { "name": "frobnicate", "args": [] }
] } }]"#;
const UNREAD_REASON: &str = "x/unread: condition `frobnicate` is not ported for modules()";
/// A builder written outside eess whose `describeRule()` threw, which eess-ts does not catch.
const MOCKED_THREW: &str = r#"[{ "id": "x/mocked", "mocked": { "kind": "object", "describable": true,
  "describeRule": [{ "threw": { "error": true, "class": "Error", "name": "Error", "message": "boom" } }] } }]"#;
/// A rule file whose plan names a preset call at import that its `terminalsAtImport` does not.
const UNNAMED_AT_IMPORT: &str = r#"{ "file": "t.rules.ts", "rules": [],
  "presetsAtImport": [{ "call": { "chain": [{ "name": "recommended", "args": [] }] }, "spread": 1 }],
  "terminalsAtImport": [] }"#;
const UNNAMED_AT_IMPORT_REASON: &str = "t.rules.ts: the plan names a preset call at import (recommended() without report: 'builders') that its terminalsAtImport does not";
/// A rule file whose plan calls a preset at import and holds no rules.
const NO_RULES: &str = r#"{ "file": "n.rules.ts",
  "presetsAtImport": [{ "call": { "chain": [{ "name": "recommended", "args": [] }] }, "spread": 1 }],
  "terminalsAtImport": ["recommended() without report: 'builders'"] }"#;
/// A rule whose `.because()` is handed something that is not text.
const BECAUSE_NOT_TEXT: &str = r#"[{ "id": "x/because", "plan": { "chain": [
  { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] }] },
  { "name": "should", "args": [] }, { "name": "onlyImportFrom", "args": ["**/domain/**"] },
  { "name": "because", "args": [5] }
] } }]"#;

#[test]
fn explain_declines_a_plan_or_matchers_file_it_cannot_read() {
    let dir = scratch(
        "explain",
        &[
            ("bad.plan.json", NOT_JSON),
            ("empty.plan.json", "[]"),
            ("bad-matchers.json", NOT_JSON),
            ("unread.plan.json", UNREAD),
            ("mocked.plan.json", MOCKED_THREW),
            ("because.plan.json", BECAUSE_NOT_TEXT),
            ("unnamed.plan.json", UNNAMED_AT_IMPORT),
            ("no-rules.plan.json", NO_RULES),
        ],
    );
    let run = |args: &[&str]| run_in(&dir, args, &[]);
    ends(
        &run(&["explain", "unnamed.plan.json"]),
        2,
        UNNAMED_AT_IMPORT_REASON,
    );
    ends(
        &run(&["explain", "no-rules.plan.json"]),
        2,
        "n.rules.ts: the plan has no rules",
    );
    ends(
        &run(&["explain", "mocked.plan.json"]),
        2,
        "mocked: x/mocked: a describeRule() that threw, which eess-ts does not catch",
    );
    ends(
        &run(&["explain", "because.plan.json"]),
        2,
        "because: x/because: `.because()` with 5: not text",
    );
    ends(
        &run(&["explain", "missing.plan.json"]),
        2,
        &format!("the plan missing.plan.json: {NO_FILE}"),
    );
    ends(
        &run(&["explain", "bad.plan.json"]),
        2,
        "the plan bad.plan.json: ",
    );
    ends(
        &run(&["explain", "--matchers", "missing.json", "empty.plan.json"]),
        2,
        &format!("the matchers file: {NO_FILE}"),
    );
    ends(
        &run(&[
            "explain",
            "--matchers",
            "bad-matchers.json",
            "empty.plan.json",
        ]),
        2,
        "the matchers file: ",
    );
    ends(
        &run(&["explain", "unread.plan.json"]),
        2,
        &format!("unread: {UNREAD_REASON}"),
    );
}

#[test]
fn doctor_declines_a_plan_or_matchers_file_it_cannot_read() {
    let dir = scratch(
        "doctor",
        &[
            ("bad.plan.json", NOT_JSON),
            ("bad-matchers.json", NOT_JSON),
            ("matchers.json", r#"{ "b": [], "a": [] }"#),
            ("unread.rules.ts.plan.json", UNREAD),
            ("unnamed.plan.json", UNNAMED_AT_IMPORT),
        ],
    );
    let run = |args: &[&str]| run_in(&dir, args, &[]);
    ends(
        &run(&["doctor", "unnamed.plan.json"]),
        2,
        UNNAMED_AT_IMPORT_REASON,
    );
    ends(
        &run(&["doctor", "missing.plan.json"]),
        2,
        &format!("the plan missing.plan.json: {NO_FILE}"),
    );
    ends(
        &run(&["doctor", "bad.plan.json"]),
        2,
        "the plan bad.plan.json: ",
    );
    ends(
        &run(&[
            "doctor",
            "--matchers",
            "missing.json",
            "unread.rules.ts.plan.json",
        ]),
        2,
        &format!("the matchers file: {NO_FILE}"),
    );
    ends(
        &run(&[
            "doctor",
            "--matchers",
            "bad-matchers.json",
            "unread.rules.ts.plan.json",
        ]),
        2,
        "the matchers file: ",
    );
    ends(
        &run(&[
            "doctor",
            "--matchers",
            "matchers.json",
            "unread.rules.ts.plan.json",
        ]),
        2,
        &format!("unread.rules.ts: {UNREAD_REASON}"),
    );
}

#[test]
fn check_watch_declines_a_plan_that_does_not_name_a_rule_file_it_can_watch() {
    let dir = scratch(
        "watch",
        &[
            ("bad.plan.json", NOT_JSON),
            ("bare.rules.ts.plan.json", "[]"),
        ],
    );
    let run = |args: &[&str]| run_in(&dir, args, &[]);
    ends(
        &run(&["check", "--watch", "missing.plan.json"]),
        2,
        &format!("the plan missing.plan.json: {NO_FILE}"),
    );
    ends(
        &run(&["check", "--watch", "bad.plan.json"]),
        2,
        "the plan bad.plan.json: ",
    );
    ends(
        &run(&["check", "--watch", "bare.rules.ts.plan.json"]),
        2,
        "the plan bare.rules.ts.plan.json does not name its rule file (`file`) and bare.rules.ts does not exist, so which file eess-ts would watch is unknown",
    );
    ends(
        &run(&[
            "check",
            "--watch",
            "--config",
            "c.ts",
            "bare.rules.ts.plan.json",
        ]),
        2,
        "--config c.ts: a config file is a module this program cannot load",
    );
}

#[test]
fn a_check_a_watch_runs_declines_where_it_would_fail() {
    let dir = scratch("watch-run", &[]);
    let alone = run_in(&dir, &["check", "missing.plan.json"], &[]);
    let in_watch = run_in(
        &dir,
        &["check", "missing.plan.json"],
        &[("EESS_TS_NATIVE_WATCH_RUN", "1")],
    );
    // the same message: an error alone (exit 1), a decline in a watch (exit 2)
    ends(&alone, 1, "");
    ends(&in_watch, 2, "");
    assert_eq!(stderr(&alone), stderr(&in_watch));
}

#[test]
fn project_and_exports_fail_on_a_tsconfig_they_cannot_read() {
    let dir = scratch("tsconfig", &[("bad.json", NOT_JSON)]);
    let missing = dir.join("missing/tsconfig.json");
    let missing = missing.to_str().expect("a UTF-8 path");
    for command in ["project", "exports"] {
        for how in ["project", "workspace"] {
            ends(
                &run_in(&dir, &[command, how, missing], &[]),
                1,
                &format!("{missing}: {NO_FILE}"),
            );
            ends(
                &run_in(&dir, &[command, how, "bad.json"], &[]),
                1,
                "bad.json: ",
            );
        }
    }
}

/// An own command given no operand fails by name; before finding 5025 it indexed past its
/// arguments and aborted.
#[test]
fn an_own_command_with_no_operand_fails_by_name() {
    let dir = scratch("operands", &[]);
    for (args, said) in [
        (&["project"][..], "project takes workspace or project"),
        (&["exports"][..], "exports takes workspace or project"),
        (
            &["project", "workspace"][..],
            "project takes a tsconfig path",
        ),
        (&["exports", "project"][..], "exports takes a tsconfig path"),
        (&["calls"][..], "calls takes a tsconfig"),
        (&["spans"][..], "spans takes a file"),
        (&["body-kinds"][..], "body-kinds takes a file"),
    ] {
        ends(&run_in(&dir, args, &[]), 1, said);
    }
}

/// `serve` stops with an error on a request line it cannot read; before finding 5025 it ended as if
/// stdin had ended, with exit 0.
#[test]
fn serve_fails_on_a_line_that_is_not_utf8() {
    let mut child = Command::new(BIN)
        .arg("serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary runs");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"\xff\n")
        .expect("the line is written");
    let out = child.wait_with_output().expect("the binary ends");
    ends(&out, 1, "stdin: ");
}

/// `glob` with these cases on stdin.
fn glob(cases: &Value) -> Output {
    let mut child = Command::new(BIN)
        .arg("glob")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("glob starts");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(cases.to_string().as_bytes())
        .expect("the cases");
    child.wait_with_output().expect("glob ends")
}

#[test]
fn the_glob_command_answers_as_the_kernel_glob() {
    let inputs = [
        "src/a.ts",
        "src/deep/b.ts",
        "src/.hidden/c.ts",
        "lib/d.ts",
        ".cache/x",
        "a",
    ];
    let cases: Vec<(&str, bool)> = vec![
        ("src/**/*.ts", false),
        ("src/**/*.ts", true),
        ("**/.cache/**", true),
        ("!lib/**", false),
        ("{src,lib}/*.ts", false),
    ];
    let request = Value::Array(
        cases
            .iter()
            .map(|(g, dot)| json!({ "glob": g, "dot": dot, "inputs": inputs }))
            .collect(),
    );
    let out = glob(&request);
    assert!(out.status.success(), "{}", stderr(&out));
    let answered: Vec<Vec<bool>> = serde_json::from_slice(&out.stdout).expect("JSON");
    let wanted: Vec<Vec<bool>> = cases
        .iter()
        .map(|(g, dot)| {
            let glob = eess_kernel::glob::Glob::new(g, *dot).expect("a glob");
            inputs.iter().map(|i| glob.is_match(i)).collect()
        })
        .collect();
    assert_eq!(answered, wanted);
    assert!(answered.iter().flatten().any(|m| *m) && answered.iter().flatten().any(|m| !*m));
    ends(&glob(&json!([{ "dot": false, "inputs": [] }])), 1, "glob");
}
