//! The `serve` command (one request per line on stdin, one answer per line on stdout; what
//! `harness/eess-ts-native/serve-check.mjs` drives), against eess-ts's recorded answers:
//!
//!   - every rule of the recorded loader cases (`native/conformance/cases/ts-loader/loader.json`,
//!     recorded by `record/ts-loader.mjs` from eess-ts's CLI): judged, with as many findings as
//!     eess-ts reported for that rule id, all rules of a case down one process (its projects and
//!     exports stay loaded between them);
//!   - `{ expand: <a preset's call> }` for every call eess-ts's tests made of `layeredArchitecture`
//!     and `agentGuardrails` (`native/conformance/cases/presets/eess-ts/`, recorded by
//!     `record/presets-setup.mjs`): what this engine builds is eess-ts's `built`, rule for rule;
//!   - what serve answers by itself: a line that is not JSON, a rule whose project does not load
//!     and a preset call it cannot read are answered `judged: false` (or `expanded: false`) with the
//!     reason, and the next line is still answered.
//!
//!   cargo test --offline -p eess-ts-native --test serve_runs -- --nocapture
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_eess-ts-native");

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132). A case's project is judged as TypeScript loads
/// it, and TypeScript reads above it: under `nodenext` the nearest `package.json`'s `type` decides
/// whether `import 'bar'` may resolve to `bar/index.d.ts`, so a stage inside eess's checkout (whose
/// `package.json` says `module`) answered `nodenext-type-roots` otherwise than recorded.
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `serve` in `cwd` with these lines on stdin: one answer per line.
fn serve(cwd: &Path, lines: &[String]) -> Vec<Value> {
    let mut child = Command::new(BIN)
        .arg("serve")
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("serve starts");
    {
        let mut stdin = child.stdin.take().expect("stdin");
        for line in lines {
            writeln!(stdin, "{line}").expect("a request");
        }
    }
    let out = child.wait_with_output().expect("serve ends");
    assert!(
        out.status.success(),
        "serve: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let answers: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).expect("an answer is JSON"))
        .collect();
    assert_eq!(answers.len(), lines.len(), "one answer per request");
    answers
}

/// A case's files written under `root`, its `<ROOT>` token made `root`.
fn stage(case: &Value, root: &Path) {
    let _ = std::fs::remove_dir_all(root);
    for (rel, file) in case["files"].as_object().expect("files") {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        let text = file["text"].as_str().expect("a text file");
        std::fs::write(&path, text.replace("<ROOT>", &root.to_string_lossy())).expect("the file");
    }
}

#[test]
fn every_recorded_loader_rule_is_judged_with_eess_ts_finding_count() {
    let cases = read_json(&conformance().join("cases/ts-loader/loader.json"));
    // A rule the replay lists as declined by name (findings 5777 and 5778, left by 3850 and 3851:
    // its entry says the engine declines or refuses) is declined here too, by a reason naming a
    // finding its entry names (the open one first, then the one whose words the engine prints). A listed difference of what a judged rule reports (findings 5701, 5702: the same count,
    // other findings) is judged here with the recorded count.
    let known = read_json(&conformance().join("cases/ts-loader/known-differences.json"));
    let known = known["suites"]["ts-loader"]
        .as_object()
        .expect("the suite's list");
    let declined = |label: &str, id: &str| -> Option<Vec<String>> {
        let why = known
            .get(&format!("{label} · check · {id}"))
            .or_else(|| known.get(&format!("{label} · check")))?
            .as_str()?;
        if !(why.contains("declines") || why.contains("refuses")) {
            return None;
        }
        let named: Vec<String> = why
            .match_indices("finding ")
            .filter_map(|(at, _)| why.get(at..at + 12))
            .map(str::to_string)
            .collect();
        (!named.is_empty()).then_some(named)
    };
    // A rule whose answer the native release corrects on purpose (a stock bug it does not copy) has
    // its answer pinned in `decided.json` (finding 6127): judged here, its count the pinned one, not
    // stock's.
    let decided = read_json(&conformance().join("cases/ts-loader/decided.json"));
    let pinned = |label: &str, id: &str| {
        decided["suites"]["ts-loader"]
            .get(format!("{label} · check · {id}"))
            .map(|d| (d["answer"]["count"].clone(), d["record"].clone()))
    };
    let scratch = stage_root().join("serve-loader");
    let mut rules = 0;
    for case in cases["cases"].as_array().expect("cases") {
        let label = case["label"].as_str().expect("label");
        let root = scratch.join(label);
        stage(case, &root);
        let check = case["runs"]
            .as_array()
            .expect("runs")
            .iter()
            .find(|r| r["name"] == "check")
            .expect("a check run");
        let plan_path = root.join("plans/loader.rules.ts.plan.json");
        let plan = read_json(&plan_path);
        let requests: Vec<String> = plan
            .as_array()
            .expect("a plan is a list of rules")
            .iter()
            .map(|r| {
                json!({ "id": r["id"], "plan": r["plan"], "cwd": root, "where": true }).to_string()
            })
            .collect();
        let answers = serve(&root, &requests);
        for (rule, answer) in plan.as_array().expect("rules").iter().zip(&answers) {
            let id = rule["id"].as_str().expect("id");
            let wanted = &check["rules"][id]["count"];
            if let Some(named) = declined(label, id) {
                assert_eq!(answer["judged"], false, "{label} {id}: {answer}");
                let reason = answer["reason"].as_str().unwrap_or_default();
                assert!(
                    named.iter().any(|f| reason.contains(f.as_str())),
                    "{label} {id}: {answer}"
                );
                continue;
            }
            assert_eq!(answer["judged"], true, "{label} {id}: {answer}");
            if let Some((count, record)) = pinned(label, id) {
                assert_eq!(
                    answer["findings"], count,
                    "{label} {id}, decided by {record}: {answer}"
                );
                continue;
            }
            assert_eq!(&answer["findings"], wanted, "{label} {id}: {answer}");
            // the files with findings, each once
            let found = answer["where"].as_array().expect("where").len();
            assert_eq!(found == 0, wanted == 0, "{label} {id}: {answer}");
            rules += 1;
        }
    }
    assert!(rules >= 7, "{rules} rules compared");
}

/// eess-main, where the preset cases' `<EESS>` files are.
fn eess_root() -> PathBuf {
    let root = std::env::var_os("EESS_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../native/eess-stock"),
        PathBuf::from,
    );
    std::fs::canonicalize(&root).unwrap_or(root)
}

#[test]
fn a_preset_call_expands_to_what_eess_ts_built() {
    let eess = eess_root().to_string_lossy().into_owned();
    let untoken = |v: &Value| -> Value {
        serde_json::from_str(&v.to_string().replace("<EESS>", &eess)).expect("JSON")
    };
    let (mut expanded, mut declined) = (0, Vec::new());
    for preset in ["layeredArchitecture", "agentGuardrails"] {
        let file = read_json(&conformance().join(format!("cases/presets/eess-ts/{preset}.json")));
        for case in file["cases"].as_array().expect("cases") {
            let call = json!({ "chain": [{ "name": preset, "from": "@nielspeter/eess-ts", "args": untoken(&case["args"]) }] });
            let cwd = untoken(&case["cwd"]);
            let request = json!({ "expand": call, "cwd": cwd }).to_string();
            let answer = serve(Path::new(cwd.as_str().expect("cwd")), &[request]).remove(0);
            if answer["expanded"] == true {
                assert_eq!(
                    answer["built"],
                    untoken(&case["built"]),
                    "{preset} {}",
                    case["key"]
                );
                expanded += 1;
            } else {
                declined.push(format!("{preset} {}: {}", case["key"], answer["reason"]));
            }
        }
    }
    eprintln!(
        "serve expand: {expanded} expanded as eess-ts built them, {} declined: {declined:?}",
        declined.len()
    );
    assert!(
        expanded >= 10,
        "{expanded} expanded; declined: {declined:?}"
    );
}

#[test]
fn what_serve_cannot_judge_is_answered_with_the_reason() {
    let dir = stage_root().join("serve-reasons");
    std::fs::create_dir_all(&dir).expect("the folder");
    let missing = dir.join("no-such/tsconfig.json");
    let rule = json!({ "id": "r", "plan": { "chain": [
        { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": [missing] }] }] },
        { "name": "should", "args": [] },
        { "name": "notImportFrom", "args": ["**/x/**"] },
    ] } });
    let preset = json!({ "expand": { "chain": [{ "name": "layeredArchitecture", "from": "@nielspeter/eess-ts" }] } });
    let answers = serve(
        &dir,
        &[
            "{ not json".to_string(),
            rule.to_string(),
            preset.to_string(),
        ],
    );
    assert_eq!(answers[0]["judged"], false);
    assert!(
        answers[0]["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("not a request: ")),
        "{}",
        answers[0]
    );
    assert_eq!(answers[1]["judged"], false);
    assert!(
        answers[1]["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with(&format!("{}: ", missing.display()))),
        "{}",
        answers[1]
    );
    assert_eq!(
        answers[2],
        json!({ "expanded": false, "reason": "layeredArchitecture() named but not called" })
    );
}

#[test]
fn a_preset_call_with_options_this_engine_cannot_read_is_declined_by_its_reason() {
    let dir = stage_root().join("serve-preset-reasons");
    std::fs::create_dir_all(&dir).expect("the folder");
    let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] });
    let layers = json!({ "a": "src/a/**" });
    let cases = [
        (
            "layeredArchitecture",
            json!(["not a project"]),
            "layeredArchitecture() of a value that is not a project",
        ),
        (
            "layeredArchitecture",
            json!([project, { "layers": { "a": 1 } }]),
            "the layer a's glob is not text",
        ),
        (
            "layeredArchitecture",
            json!([project, { "layers": layers, "restrictedPackages": { "a": "x" } }]),
            "the packages restricted to a are not a list",
        ),
        (
            "layeredArchitecture",
            json!([project, { "layers": layers, "restrictedPackages": { "a": [1] } }]),
            "a package restricted to a is not text",
        ),
        (
            "layeredArchitecture",
            json!([project, { "layers": layers, "format": "xml" }]),
            "the preset's format \"xml\" is not an output format",
        ),
        (
            "layeredArchitecture",
            json!([project, { "layers": layers, "overrides": { "preset/layered/layer-order": "loud" } }]),
            "the override of preset/layered/layer-order is 'loud', which is not 'error', 'warn' or 'off'",
        ),
        // `src` is read where a rule is built with it: with no rule enabled eess-ts reports that it
        // built nothing (finding 4642), so the refusal needs a rule that reads it.
        (
            "agentGuardrails",
            json!([project, { "noStubs": true }]),
            "the preset's required option src is absent",
        ),
        (
            "agentGuardrails",
            json!([project, { "src": "**", "noInlineLogic": [1] }]),
            "the preset's option noInlineLogic holds a value that is not text",
        ),
    ];
    let requests: Vec<String> = cases
        .iter()
        .map(|(preset, args, _)| {
            json!({ "expand": { "chain": [{ "name": preset, "from": "@nielspeter/eess-ts", "args": args }] } })
                .to_string()
        })
        .collect();
    for ((preset, _, reason), answer) in cases.iter().zip(serve(&dir, &requests)) {
        assert_eq!(
            answer,
            json!({ "expanded": false, "reason": reason }),
            "{preset}"
        );
    }
}
