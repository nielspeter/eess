//! The rule cases (plan 0686, task 32; spike 0695 point 12): each recorded rule of
//! `conformance/cases/py-rules` replayed through `eess_py_native::plan::judge` on every interpreter's
//! environment, and its receipt and the kernel terminal's verdict compared with the reference
//! evaluator's (`record/py/rules.py`). A rule the evaluator does not judge yet must be refused by name,
//! naming the same step; a case whose verdict is written by hand and still `pending` must be refused
//! naming its task, and once judged it must give that verdict, and its `pending` must go.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use std::path::Path;

use common::{Kind, STACK, json_file, version};
use eess_kernel::report::OutputFormat;
use eess_kernel::session::Session;
use eess_kernel::terminal;
use eess_py_native::plan;
use eess_py_native::resolve::Root;
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

/// The kernel's finding for a rule's shape, by the opening of its message (the evaluator writes the
/// kind, not the kernel's words); `None` for a finding of the rule's own conditions.
fn kernel_kind(finding: &Value) -> Option<String> {
    let message = finding["message"].as_str().unwrap_or_default();
    let suggestion = finding["suggestion"].as_str().unwrap_or_default();
    Some(
        if message.starts_with("this rule's source loaded zero units") {
            "zero-loaded".to_owned()
        } else if message.starts_with("this rule declared .expectNonEmpty()") {
            "unmet-expect-non-empty".to_owned()
        } else if message.starts_with("this rule declared .expectEmpty()") {
            "expired-expect-empty".to_owned()
        } else if message.starts_with("this rule examined zero units") {
            "zero-examined".to_owned()
        } else if message.contains("selects subjects but asserts nothing") {
            let why = if suggestion.contains("never reached .should()") {
                "no should"
            } else if suggestion.contains("no condition follows") {
                "no condition"
            } else {
                "misplaced"
            };
            format!("asserts-nothing: {why}")
        } else {
            return None;
        },
    )
}

/// What reds a judged rule, as a hand-written verdict names it: a condition's finding, a cause (an
/// unsuppressable finding that is not the kernel's), or the kernel's configuration finding.
fn verdict_kind(findings: &[Value]) -> &'static str {
    if findings.iter().any(|f| kernel_kind(f).is_some()) {
        "config"
    } else if findings.iter().any(|f| f["bypassFilters"] == true) {
        "cause"
    } else if findings.is_empty() {
        "none"
    } else {
        "violation"
    }
}

/// One rule judged as the engine judges it, on a thread of [`STACK`].
fn judged(case: &Value, fixture: &Path, minor: &str) -> Result<(Value, bool), String> {
    let plan = case["plan"].clone();
    let roots: Vec<Root> = case["roots"]
        .as_array()
        .map(|r| r.iter().map(|p| p.as_str().unwrap().to_owned()).collect())
        .unwrap_or_else(|| vec![".".to_owned()])
        .into_iter()
        .map(|p| Root {
            path: fixture.join(p).components().collect(),
            reason: "the case's".to_owned(),
        })
        .collect();
    let cwd = fixture.to_string_lossy().into_owned();
    let read_as = version(minor);
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let (rule, collected, project) = plan::judge(&plan, &cwd, read_as, &roots)?;
            let receipt = terminal::evidenced(&rule.terminal(), collected.clone());
            let mut said = eess_kernel::recorded_rule::receipt_answer(&receipt);
            said["leftOut"] = json!(project.left_out);
            let red = terminal::check(
                &mut Session::new(cwd.clone()),
                &rule.terminal(),
                collected,
                OutputFormat::Json,
            )
            .is_err();
            Ok((said, red))
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn the_rule_cases_answer_as_the_reference_evaluator_does() {
    let (mut compared, mut refused, mut pending) = (0, 0, 0);
    let mut failures = Vec::new();
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let doc = json_file(&dir.join("cases.json"));
        let rules = json_file(&dir.join("rules.json"));
        let fixture = dir.join("fixture").canonicalize().unwrap();
        // The set is whole: every rule of `rules.json` was recorded, and nothing else.
        let names: Vec<&Value> = rules["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| &r["name"])
            .collect();
        let recorded: Vec<&Value> = doc["rules"].as_array().unwrap().iter().collect();
        assert_eq!(
            names, recorded,
            "{set}: rules.json and its recording differ: record it again"
        );
        for (minor, answer) in doc["answers"].as_object().unwrap() {
            for case in rules["rules"].as_array().unwrap() {
                let name = case["name"].as_str().unwrap();
                let want = &answer["rules"][name];
                let at = format!("{set} · {name} · {minor}");
                let got = judged(case, &fixture, minor);
                if let Some(task) = case["pending"].as_str() {
                    // A hand-written verdict the engine does not judge yet: refused, naming its task.
                    pending += 1;
                    match &got {
                        Err(reason) if reason.contains(task) => {}
                        Err(reason) => failures.push(format!(
                            "{at}: pending on {task}, refused for another reason: {reason}"
                        )),
                        Ok(_) => failures.push(format!(
                            "{at}: judged now; check its verdict and remove `pending: {task}`"
                        )),
                    }
                    continue;
                }
                if let Some(step) = want["notJudged"].as_str() {
                    refused += 1;
                    match &got {
                        Err(reason) if reason.contains(step) => {}
                        other => failures.push(format!("{at}: the evaluator does not judge {step}, the engine answered {other:?}")),
                    }
                    continue;
                }
                if let Some(task) = want["refusedFor"].as_str() {
                    refused += 1;
                    let path = want["path"].as_str().unwrap();
                    match &got {
                        Err(reason) if reason.contains(task) && reason.contains(path) => {}
                        other => failures.push(format!(
                            "{at}: refused for {task} at {path} expected, got {other:?}"
                        )),
                    }
                    continue;
                }
                let (said, red) = match got {
                    Ok(said) => said,
                    Err(reason) => {
                        failures.push(format!("{at}: refused: {reason}"));
                        continue;
                    }
                };
                compared += 1;
                let findings = said["findings"].as_array().cloned().unwrap_or_default();
                let mut kinds: Vec<String> = findings.iter().filter_map(kernel_kind).collect();
                let mut wanted: Vec<String> = want["kernel"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| k.as_str().unwrap().to_owned())
                    .collect();
                kinds.sort();
                wanted.sort();
                let got_view = json!({
                    "examined": said["examined"],
                    "sourceEmpty": said["sourceEmpty"].as_bool().unwrap_or(false),
                    "kernel": kinds,
                    "red": red,
                    "leftOut": said["leftOut"],
                });
                let want_view = json!({
                    "examined": want["examined"],
                    "sourceEmpty": want["sourceEmpty"],
                    "kernel": wanted,
                    "red": want["red"],
                    "leftOut": want["leftOut"],
                });
                if got_view != want_view {
                    failures.push(format!(
                        "{at}:\n      evaluator {want_view}\n      engine    {got_view}"
                    ));
                }
                if let Some(verdict) = case.get("verdict") {
                    let kind = verdict_kind(&findings);
                    if verdict["red"] != json!(red) || verdict["kind"] != json!(kind) {
                        failures.push(format!("{at}: the verdict written by hand is {verdict}, the engine's is red {red}, {kind}"));
                    }
                }
            }
        }
    }
    eprintln!(
        "py-rules: {compared} rules judged and compared, {refused} refused by name, {pending} pending on their task"
    );
    assert!(
        compared > 0 && refused > 0 && pending > 0,
        "nothing compared"
    );
    assert!(
        failures.is_empty(),
        "{} rule cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
