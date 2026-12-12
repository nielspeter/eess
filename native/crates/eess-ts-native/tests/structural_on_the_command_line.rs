//! eess-ts's structural conditions (`conditions/structural.ts`) handed to each builder family, on
//! the engine's own command line (findings 5606, 5560): each rule file of
//! `native/conformance/cases/ts-rule-files/written__structural-on-*.json` (recorded from stock by
//! `record/ts-rule-files-written.mjs`) as the plan the host sends for it (a structural condition
//! marked `structural` on the rules whose elements are not ts-morph nodes, as `native-collect.ts`
//! marks it), judged by `eess-ts-native check --format json` in the case's working directory. On a
//! `functions()`, `within(…).functions()`, `calls()` or `jsxElements()` rule the native release
//! refuses the condition by name, over any selection (finding 5560: stock 8595143 throws
//! `node?.getKind is not a function` over a matching element and passes or gives the zero-subjects
//! finding over none): the rule file's one configuration finding names the condition (exit 1).
//! Everywhere else its answer is stock's, exit code, stdout and stderr whole.
//!
//!   cargo test --offline -p eess-ts-native --test structural_on_the_command_line
//!   (EESS_ROOT: the eess clone the cases were recorded from, default `eess-main`)
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const FROM: &str = "@nielspeter/eess-ts";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn eess_root() -> PathBuf {
    std::env::var("EESS_ROOT").map_or_else(
        |_| std::fs::canonicalize(here().join("../../../native/eess-stock")).unwrap(),
        PathBuf::from,
    )
}

/// The text between `open` and the first `close` after it.
fn between<'t>(text: &'t str, open: &str, close: &str) -> &'t str {
    let start = text
        .find(open)
        .unwrap_or_else(|| panic!("no {open} in {text}"))
        + open.len();
    let end = text[start..].find(close).unwrap() + start;
    &text[start..end]
}

/// A condition as the rule file writes it (`beExported()`, `conditionHaveNameMatching(/^x$/)`,
/// `conditionResideInFile('**/a.ts')`), as the host plans it.
fn condition(text: &str, structural: bool) -> Value {
    let open = text.find('(').unwrap();
    let inner = &text[open + 1..text.rfind(')').unwrap()];
    let args = if inner.is_empty() {
        json!([])
    } else if let Some(regex) = inner.strip_prefix('/') {
        json!([{ "regex": &regex[..regex.rfind('/').unwrap()], "flags": "" }])
    } else {
        json!([inner.trim_matches(|c| c == '\'' || c == '"')])
    };
    let mut step = json!({ "name": &text[..open], "from": FROM, "args": args });
    if structural {
        step["structural"] = json!(true);
    }
    step
}

/// The plan the host sends for one written rule file, and the structural condition it hands to a
/// rule whose elements are not ts-morph nodes, by name, where it does.
fn plan_of(rules_file: &str, eess: &str, file: &Path) -> (Value, Option<String>) {
    let rules_file = rules_file.replace("<EESS>", eess);
    let project = json!({ "chain": [{ "name": "project", "from": FROM, "args": [
        serde_json::from_str::<String>(&format!("\"{}\"", between(&rules_file, "project(\"", "\")"))).unwrap(),
    ] }] });
    let pattern: String =
        serde_json::from_str(between(&rules_file, "new RegExp(", ", \"\")")).unwrap();
    let named = json!({ "name": "haveNameMatching", "args": [{ "regex": pattern, "flags": "" }] });
    let that = json!({ "name": "that", "args": [] });
    let (family, mut chain) = if rules_file.contains("within(calls(") {
        (
            "within",
            vec![
                json!({ "name": "within", "from": FROM, "args": [{ "chain": [
                    { "name": "calls", "from": FROM, "args": [project] }, that, named,
                ] }] }),
                json!({ "name": "functions", "args": [] }),
            ],
        )
    } else {
        let family = between(&rules_file, "export default [\n  ", "(project(");
        let head = json!({ "name": family, "from": FROM, "args": [project] });
        (family, vec![head, that, named])
    };
    chain.push(json!({ "name": "should", "args": [] }));
    let (method, written) = if rules_file.contains(".withCondition(") {
        (
            "withCondition",
            between(&rules_file, ".withCondition(", "),\n]"),
        )
    } else {
        ("satisfy", between(&rules_file, ".satisfy(", "),\n]"))
    };
    // `NOT_NODES` of the host's `native-collect.ts` (finding 5605).
    let structural = matches!(family, "functions" | "within" | "calls" | "jsxElements");
    let step = condition(written, structural);
    let refused = structural.then(|| step["name"].as_str().unwrap().to_string());
    chain.push(json!({ "name": method, "args": [{ "chain": [step] }] }));
    (
        json!({ "file": file.display().to_string(), "default": "array", "rules": [{ "plan": { "chain": chain } }] }),
        refused,
    )
}

#[test]
fn the_command_line_refuses_a_structural_condition_by_name_and_answers_stock_elsewhere() {
    let eess = eess_root();
    let eess_text = eess.display().to_string();
    let cases = here().join("../../conformance/cases/ts-rule-files");
    let dir = stage_root::temp_dir().join(format!("eess-ts-structural-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("case.rules.mjs");
    let plan = dir.join("case.rules.mjs.plan.json");
    let (mut answered, mut refused, mut wrong) = (0, 0, Vec::new());
    for name in ["structural-on-functions", "structural-on-builders"] {
        let text = std::fs::read_to_string(cases.join(format!("written__{name}.json"))).unwrap();
        let data: Value = serde_json::from_str(&text).unwrap();
        for case in data["cases"].as_array().unwrap() {
            let key = format!("{name}#{}", case["key"].as_str().unwrap());
            let rules_file = case["rulesFile"].as_str().unwrap();
            std::fs::write(&rules, rules_file.replace("<EESS>", &eess_text)).unwrap();
            let (planned, structural) = plan_of(rules_file, &eess_text, &rules);
            std::fs::write(&plan, planned.to_string()).unwrap();
            let cwd = case["cwd"].as_str().unwrap().replace("<EESS>", &eess_text);
            let run = |args: &[&str]| {
                Command::new(env!("CARGO_BIN_EXE_eess-ts-native"))
                    .args(args)
                    .arg(&plan)
                    .current_dir(&cwd)
                    .env("NO_COLOR", "1")
                    .output()
                    .unwrap()
            };
            let out = run(&["check", "--format", "json"]);
            let blank = |s: &[u8]| {
                String::from_utf8_lossy(s)
                    .replace(&dir.display().to_string(), "<RULES>")
                    .replace(&eess_text, "<EESS>")
            };
            let (stdout, stderr) = (blank(&out.stdout), blank(&out.stderr));
            let recorded = &case["answer"];
            let same = if let Some(condition) = structural {
                refused += 1;
                let found: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
                let message = format!(
                    "{condition} is misconfigured in this rule file, so its rules enforced nothing in this run: {condition}() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it."
                );
                out.status.code() == Some(1)
                    && stderr.is_empty()
                    && found["violations"].as_array().map(Vec::len) == Some(1)
                    && found["violations"][0]["kind"] == "configuration"
                    && found["violations"][0]["element"] == condition.as_str()
                    && found["violations"][0]["message"]
                        .as_str()
                        .is_some_and(|m| m.starts_with(&message))
            } else {
                answered += 1;
                out.status.code() == recorded["exit"].as_i64().map(|c| c as i32)
                    && stdout == recorded["stdout"].as_str().unwrap()
                    && stderr == recorded["stderr"].as_str().unwrap()
            };
            if !same {
                wrong.push(format!(
                    "{key}: exit {:?}\n--- stdout\n{stdout}--- stderr\n{stderr}--- recorded\n{recorded}",
                    out.status.code()
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        wrong.is_empty(),
        "{} of {}:\n{}",
        wrong.len(),
        answered + refused,
        wrong.join("\n")
    );
    // Every case over functions(), within(…).functions(), calls() and jsxElements() is refused:
    // the 12 functions() cases and 48 of the 84 builder cases.
    assert_eq!((answered, refused), (36, 60));
}
