//! The rule cases (plan 0686, task 32; spike 0695 point 12): each recorded rule of
//! `conformance/cases/py-rules` sent as the seam reads a rule request
//! (`eess_py_native::judge::rule_request`, the plan with each interpreter's recorded environment and
//! the case's roots beside it), and the seam's answer and the kernel terminal's verdict compared with
//! the reference evaluator's (`record/py/rules.py`). A rule the evaluator does not judge yet must be
//! refused by name, naming the same step; a case whose verdict is written by hand and still `pending`
//! must be refused naming its task, and once judged it must give that verdict, and its `pending` must
//! go. A set is whole: recorded on each CPython eess-py claims, every rule answered on each, and its
//! `rules.json` and fixture the bytes it was recorded from.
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

use common::{Kind, STACK, json_file};
use eess_kernel::report::OutputFormat;
use eess_kernel::session::Session;
use eess_kernel::terminal;
use eess_py_native::PyVersion;
use eess_py_native::judge;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

/// The kernel's finding for a rule's shape, by the opening of its message (the evaluator writes the
/// kind, not the kernel's words); `None` for a finding that is not the kernel's. A finding that
/// opens as the kernel's assertion-less one but whose advice is none of the three is
/// `unrecognised`, which no recording holds, so it fails the comparison rather than pass as one.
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
        } else if let Some(dead) = message.strip_prefix("this rule examined zero units — ") {
            format!("dead-glob: {dead}")
        } else if let Some((site, why)) = message
            .strip_prefix("this rule's ")
            .and_then(|rest| rest.split_once(" matches no file, so it leaves nothing out — "))
        {
            format!("dead-exclusion: {site} matches no file, so it leaves nothing out — {why}")
        } else if message.starts_with("this rule examined zero units") {
            "zero-examined".to_owned()
        } else if message.contains("selects subjects but asserts nothing") {
            let why = if suggestion.starts_with("This rule never reached .should()") {
                "no should"
            } else if suggestion.starts_with("This rule reached .should() but no condition follows")
            {
                "no condition"
            } else if suggestion.contains("is a predicate, which filters")
                || suggestion.contains("are predicates, which filter")
            {
                "misplaced"
            } else {
                "unrecognised"
            };
            format!("asserts-nothing: {why}")
        } else {
            return None;
        },
    )
}

/// What reds a judged rule, as a hand-written verdict names it: a condition's finding, a cause (an
/// unsuppressable finding that is not the kernel's), or the kernel's configuration finding. Spike
/// 0695 point 7's `target` is told apart by task 36, which builds that finding.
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

/// A finding that is not the kernel's, by what identifies it: the rule and its id, the place, and the message,
/// so a finding of the wrong condition at the right place is not taken for the right one.
fn identity(finding: &Value) -> Value {
    json!({
        "rule": finding["rule"],
        "ruleId": finding["ruleId"],
        "file": finding["file"],
        "element": finding["element"],
        "line": finding["line"],
        "message": finding["message"],
    })
}

/// A folder's bytes as one digest: each entry by its path from the folder (`/`, in byte order), its
/// kind and what it holds (a file's SHA-256, a link's target), links not followed. `rules.py` writes
/// the same.
fn tree_digest(folder: &Path) -> String {
    fn walk(folder: &Path, from: &str, out: &mut Vec<(String, String, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            let path = if from.is_empty() {
                name
            } else {
                format!("{from}/{name}")
            };
            let kind = std::fs::symlink_metadata(entry.path()).unwrap().file_type();
            if kind.is_symlink() {
                let target = std::fs::read_link(entry.path()).unwrap();
                out.push((path, "link".into(), target.to_string_lossy().into_owned()));
            } else if kind.is_dir() {
                out.push((path.clone(), "dir".into(), String::new()));
                walk(&entry.path(), &path, out);
            } else {
                out.push((
                    path,
                    "file".into(),
                    hex(&std::fs::read(entry.path()).unwrap()),
                ));
            }
        }
    }
    let mut entries = Vec::new();
    walk(folder, "", &mut entries);
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut text = String::new();
    for (path, kind, payload) in entries {
        text.push_str(&format!("{path}\0{kind}\0{payload}\n"));
    }
    hex(text.as_bytes())
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One rule sent as the seam reads a rule request, on a thread of [`STACK`]: the answer line, and
/// where it judged, the kernel terminal's verdict over the receipt as collected.
fn judged(case: &Value, environment: &Value, fixture: &Path) -> (Value, Option<bool>) {
    let roots: Vec<Value> = case["roots"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| vec![json!(".")])
        .into_iter()
        .map(|path| json!({ "path": path, "reason": "the case's" }))
        .collect();
    let request = json!({
        "plan": case["plan"],
        "environment": environment,
        "roots": roots,
    });
    let cwd = fixture.to_string_lossy().into_owned();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let answered = judge::rule_request(request.as_object().unwrap(), false, &cwd).unwrap();
            let red = answered.judged.map(|(rule, collected)| {
                terminal::check(
                    &mut Session::new(cwd.clone()),
                    &rule.terminal(),
                    collected,
                    OutputFormat::Json,
                )
                .is_err()
            });
            (answered.said, red)
        })
        .unwrap()
        .join()
        .unwrap()
}

/// The set is whole: recorded on each CPython eess-py claims and answered on each, holding at least
/// one rule, `rules.json` naming exactly the rules recorded, and `rules.json` and the fixture the
/// bytes the recording was made from. Every case written by hand, and every `pending` one, carries
/// its verdict.
fn check_the_set_is_whole(set: &str, dir: &Path, rules: &Value, doc: &Value) {
    let mut pythons: Vec<&str> = doc["pythons"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    pythons.sort_unstable();
    let claimed = PyVersion::ALL.map(PyVersion::name);
    assert_eq!(
        pythons, claimed,
        "{set}: not recorded on each CPython eess-py claims"
    );
    let mut answered: Vec<&str> = doc["answers"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    answered.sort_unstable();
    assert_eq!(answered, claimed, "{set}: not answered on each CPython");
    let names: Vec<&Value> = rules["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["name"])
        .collect();
    assert!(!names.is_empty(), "{set}: the set has no rules");
    let recorded: Vec<&Value> = doc["rules"].as_array().unwrap().iter().collect();
    assert_eq!(
        names, recorded,
        "{set}: rules.json and its recording differ: record it again"
    );
    for minor in &answered {
        for name in &names {
            assert!(
                doc["answers"][minor]["rules"]
                    .get(name.as_str().unwrap())
                    .is_some(),
                "{set}: {name} not answered on {minor}: record it again"
            );
        }
    }
    let inputs = json!({
        "rules.json": hex(&std::fs::read(dir.join("rules.json")).unwrap()),
        "fixture": tree_digest(&dir.join("fixture")),
    });
    assert_eq!(
        doc["inputs"], inputs,
        "{set}: rules.json or the fixture is not what was recorded: record it again ({})",
        RULES.recorder
    );
    for case in rules["rules"].as_array().unwrap() {
        if set == "breaks" || case.get("pending").is_some() {
            assert!(
                case["verdict"]["red"].is_boolean() && case["verdict"]["kind"].is_string(),
                "{set} · {}: a case written by hand, or pending, carries its verdict",
                case["name"]
            );
        }
    }
}

#[test]
fn the_rule_cases_answer_as_the_reference_evaluator_does() {
    let (mut compared, mut refused, mut pending, mut known) = (0, 0, 0, 0);
    let mut failures = Vec::new();
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let doc = json_file(&dir.join("cases.json"));
        let rules = json_file(&dir.join("rules.json"));
        check_the_set_is_whole(&set, &dir, &rules, &doc);
        let fixture = dir.join("fixture").canonicalize().unwrap();
        let differences = dir.join("known-differences.json");
        let listed = if differences.exists() {
            json_file(&differences)["cases"].clone()
        } else {
            json!({})
        };
        let mut seen_listed = Vec::new();
        for (minor, answer) in doc["answers"].as_object().unwrap() {
            for case in rules["rules"].as_array().unwrap() {
                let name = case["name"].as_str().unwrap();
                let want = &answer["rules"][name];
                let at = format!("{set} · {name} · {minor}");
                let (said, red) = judged(case, &answer["environment"], &fixture);
                let reason = (said["judged"] == false)
                    .then(|| said["reason"].as_str().unwrap_or_default().to_owned());
                let mut differs = Vec::new();
                // What the engine answered, whole, as a listed difference records it.
                let engine = said.clone();
                if let Some(task) = case["pending"].as_str() {
                    // A hand-written verdict the engine does not judge yet: refused, naming its task.
                    pending += 1;
                    match &reason {
                        Some(reason) if reason.contains(&format!("{task} judges it")) => {}
                        Some(reason) => failures.push(format!(
                            "{at}: pending on {task}, refused for another reason: {reason}"
                        )),
                        None => failures.push(format!(
                            "{at}: judged now; check its verdict and remove `pending: {task}`"
                        )),
                    }
                    continue;
                }
                if let Some(step) = want["notJudged"].as_str() {
                    refused += 1;
                    match &reason {
                        Some(reason) if reason.contains(step) => {}
                        _ => differs.push(format!(
                            "the evaluator does not judge {step}, the engine answered {said}"
                        )),
                    }
                } else if let Some(what) = want["refusedFor"].as_str() {
                    refused += 1;
                    let path = want["path"].as_str().unwrap();
                    match &reason {
                        Some(reason) if reason.contains(what) && reason.contains(path) => {}
                        _ => differs
                            .push(format!("refused for {what} at {path} expected, got {said}")),
                    }
                } else if let Some(reason) = &reason {
                    differs.push(format!("refused: {reason}"));
                } else {
                    compared += 1;
                    let findings = said["findings"].as_array().cloned().unwrap_or_default();
                    let mut kinds: Vec<String> = findings.iter().filter_map(kernel_kind).collect();
                    let mut others: Vec<Value> = findings
                        .iter()
                        .filter(|f| kernel_kind(f).is_none())
                        .map(identity)
                        .collect();
                    let mut wanted: Vec<String> = want["kernel"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|k| k.as_str().unwrap().to_owned())
                        .collect();
                    let mut wanted_others: Vec<Value> =
                        want["findings"].as_array().unwrap().clone();
                    kinds.sort();
                    wanted.sort();
                    others.sort_by_key(Value::to_string);
                    wanted_others.sort_by_key(Value::to_string);
                    let got_view = json!({
                        "examined": said["examined"],
                        "sourceEmpty": said["sourceEmpty"].as_bool().unwrap_or(false),
                        "kernel": kinds,
                        "findings": others,
                        "red": red,
                        "leftOut": said.get("leftOut").cloned().unwrap_or_else(|| json!([])),
                    });
                    let want_view = json!({
                        "examined": want["examined"],
                        "sourceEmpty": want["sourceEmpty"],
                        "kernel": wanted,
                        "findings": wanted_others,
                        "red": want["red"],
                        "leftOut": want["leftOut"],
                    });
                    if got_view != want_view {
                        differs.push(format!(
                            "\n      evaluator {want_view}\n      engine    {got_view}"
                        ));
                    }
                    if let Some(verdict) = case.get("verdict") {
                        let kind = verdict_kind(&findings);
                        if verdict["red"] != json!(red) || verdict["kind"] != json!(kind) {
                            differs.push(format!(
                                "the verdict written by hand is {verdict}, the engine's is red {red:?}, {kind}"
                            ));
                        }
                    }
                }
                // A difference a listed cause explains is held, and must still be there.
                let key = format!("{name} · {minor}");
                match (listed.get(&key), differs.is_empty()) {
                    (Some(listed), false) if listed["engine"] == engine => {
                        known += 1;
                        seen_listed.push(key);
                    }
                    (Some(listed), false) => {
                        seen_listed.push(key);
                        failures.push(format!(
                            "{at}: differs otherwise than known-differences.json records ({}): the engine now answers {engine}",
                            listed["cause"]
                        ));
                    }
                    (Some(listed), true) => {
                        seen_listed.push(key);
                        failures.push(format!(
                            "{at}: answers as the evaluator does, yet known-differences.json lists it ({}): remove it",
                            listed["cause"]
                        ));
                    }
                    (None, false) => {
                        failures.extend(differs.into_iter().map(|d| format!("{at}: {d}")));
                    }
                    (None, true) => {}
                }
            }
        }
        for key in listed.as_object().unwrap().keys() {
            if !seen_listed.contains(key) {
                failures.push(format!(
                    "{set}: known-differences.json lists {key}, which is no case of the set"
                ));
            }
        }
    }
    eprintln!(
        "py-rules: {compared} rules judged and compared, {refused} refused by name, {pending} pending on their task, {known} differing by a listed cause"
    );
    assert!(compared > 0, "no rule judged and compared");
    assert!(refused > 0, "no rule refused by name");
    assert!(
        failures.is_empty(),
        "{} rule cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The hand-written verdicts are read by kind: the kernel's finding of the rule's shape is `config`
/// (whatever else is there), an unsuppressable finding that is not the kernel's a `cause`, any other
/// finding a `violation`, none `none`.
#[test]
fn a_verdict_is_read_by_the_kind_of_what_reds_the_rule() {
    let kernel = json!({ "message": "this rule examined zero units (…)", "bypassFilters": true });
    let cause = json!({ "message": "`a.py` has no facts", "bypassFilters": true });
    let violation = json!({ "message": "imports myapp.infrastructure", "bypassFilters": false });
    assert_eq!(verdict_kind(&[violation.clone(), kernel]), "config");
    assert_eq!(verdict_kind(&[violation.clone(), cause]), "cause");
    assert_eq!(verdict_kind(&[violation]), "violation");
    assert_eq!(verdict_kind(&[]), "none");
    let garbled = json!({
        "message": "Rule 'x' selects subjects but asserts nothing about them, so it cannot fail and certifies nothing.",
        "suggestion": "something else"
    });
    assert_eq!(
        kernel_kind(&garbled).as_deref(),
        Some("asserts-nothing: unrecognised")
    );
}
