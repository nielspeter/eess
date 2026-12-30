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
mod written;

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
        if let Some((_, why)) = message
            .strip_prefix("this rule's source loaded zero units")
            .and_then(|rest| {
                rest.split_once("fix the project/source configuration, not the rule. ")
            })
        {
            format!("zero-loaded: {why}")
        } else if message.starts_with("this rule declared .expectNonEmpty()") {
            "unmet-expect-non-empty".to_owned()
        } else if message.starts_with("this rule declared .expectEmpty()") {
            "expired-expect-empty".to_owned()
        } else if let Some((origin, cause)) = message
            .strip_prefix("This absence rule examined nothing because its selector ")
            .and_then(|rest| rest.split_once(" is broken: "))
        {
            let cause = cause
                .strip_suffix(". It has not been enforcing anything. Correct the selector; do not delete the rule.")
                .unwrap_or("(not the kernel's words)");
            format!("selector-fault: {origin}: {cause}")
        } else if let Some(dead) = message.strip_prefix("this rule examined zero units — ") {
            format!("dead-glob: {dead}")
        } else if let Some((site, why)) = message
            .strip_prefix("this rule's ")
            .and_then(|rest| rest.split_once(" matches no file, so it leaves nothing out — "))
        {
            format!("dead-exclusion: {site} matches no file, so it leaves nothing out — {why}")
        } else if let Some(why) = message.strip_suffix(", so this rule checked nothing") {
            // What it says to do, but for the declaration every such finding offers and what does not suppress it.
            let mend = suggestion
                .strip_prefix("If that is how it should be, add .expectEmpty(). If not, ")
                .and_then(|rest| rest.split_once(". This finding cannot be suppressed"))
                .map_or("(no advice)", |(mend, _)| mend);
            format!("zero-examined: {why}; {mend}")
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

/// What reds a judged rule, as a hand-written verdict names it: the kernel's configuration finding; a
/// target of the rule that names nothing, or a `.expectMissing()` that has expired (spike 0695, point
/// 7), eess-py's own words about the rule; a cause (any other unsuppressable finding); or a
/// condition's finding.
fn verdict_kind(findings: &[Value]) -> &'static str {
    let target = |f: &Value| {
        let message = f["message"].as_str().unwrap_or_default();
        f["bypassFilters"] == true
            && (message.starts_with("this rule's target ")
                || message.starts_with("this rule's .expectMissing("))
    };
    // The kernel says it of a whole glob, and eess-py of one half of a glob's braces (bug 1241).
    let half = |f: &Value| {
        let message = f["message"].as_str().unwrap_or_default();
        f["bypassFilters"] == true
            && message.starts_with("this rule's ")
            && message.contains(" matches no file, so it selects nothing — ")
    };
    if findings.iter().any(|f| kernel_kind(f).is_some() || half(f)) {
        "config"
    } else if findings.iter().any(target) {
        "target"
    } else if findings.iter().any(|f| f["bypassFilters"] == true) {
        "cause"
    } else if findings.is_empty() {
        "none"
    } else {
        "violation"
    }
}

/// `said` without what a syntax error says in its parentheses, up to what to do about it, where the text goes on to say that: the
/// parser's own words, which CPython's are not.
fn without_the_parsers_words(said: &str) -> String {
    let error = ", which runs these rules";
    match said.split_once(&format!("{error} (")) {
        Some((file, words)) if !words.is_empty() => {
            let to_do = words
                .find("); correct it")
                .map_or("", |at| &words[at + 1..]);
            format!("{file}{error}{to_do}")
        }
        _ => said.to_owned(),
    }
}

/// A finding that is not the kernel's, by what identifies it: the rule and its id, the place, the message,
/// so a finding of the wrong condition at the right place is not taken for the right one, why the rule is
/// and what to do, which is what an agent acts on; and whether nothing suppresses it.
fn identity(finding: &Value) -> Value {
    let message = without_the_parsers_words(finding["message"].as_str().unwrap_or_default());
    let mut out = json!({
        "rule": finding["rule"],
        "ruleId": finding["ruleId"],
        "file": finding["file"],
        "element": finding["element"],
        "line": finding["line"],
        "message": message,
        "because": finding["because"],
        "docs": finding["docs"],
        "suggestion": finding["suggestion"],
    });
    if finding["bypassFilters"] == true {
        out["unsuppressable"] = json!(true);
    }
    out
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

/// One rule sent as the seam reads a rule request, on a thread of [`STACK`]: the answer line, each finding's file and each selected element's
/// as the report writes it ([`written::as_the_report_writes`]), and where it judged, the kernel terminal's verdict over the
/// receipt as collected.
fn judged(case: &Value, environment: &Value, fixture: &Path) -> (Value, Option<bool>) {
    // What the case says its environment holds otherwise than the interpreter's own.
    let mut environment = environment.clone();
    for (key, value) in case["environment"].as_object().into_iter().flatten() {
        environment[key] = value.clone();
    }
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
    let select = case["select"] == true;
    let cwd = fixture.to_string_lossy().into_owned();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let answered = judge::rule_request(request.as_object().unwrap(), select, &cwd).unwrap();
            let red = answered.judged.map(|(rule, collected, _)| {
                terminal::check(
                    &mut Session::new(cwd.clone()),
                    &rule.terminal(),
                    collected,
                    OutputFormat::Json,
                )
                .is_err()
            });
            let mut said = answered.said;
            written::as_the_report_writes(&mut said, &cwd);
            (said, red)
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
        let verdict = &case["verdict"];
        if set == "breaks" || case.get("pending").is_some() || !verdict.is_null() {
            assert!(
                verdict["red"].is_boolean() && verdict["kind"].is_string(),
                "{set} · {}: a case written by hand, or pending, carries its verdict",
                case["name"]
            );
            assert!(
                verdict["red"] == true || verdict["leftOut"].is_array(),
                "{set} · {}: a green verdict says what was left out (`leftOut`), as a pass rests on it",
                case["name"]
            );
            // Its subject and its reason; the kernel's finding of a rule's shape may have the reason alone.
            let least = if verdict["kind"] == "config" { 1 } else { 2 };
            let says = |why: &Value| {
                why["says"]
                    .as_array()
                    .is_some_and(|says| says.len() >= least)
            };
            assert!(
                verdict["red"] == false
                    || case.get("pending").is_some()
                    || verdict["because"]
                        .as_array()
                        .is_some_and(|all| !all.is_empty() && all.iter().all(says)),
                "{set} · {}: a red verdict says why (`because`): each finding's file and line, and what it says of its subject and its reason",
                case["name"]
            );
        }
    }
}

#[test]
fn the_rule_cases_answer_as_the_reference_evaluator_does() {
    let (mut compared, mut selected, mut refused, mut pending, mut known) = (0, 0, 0, 0, 0);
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
                let reason = (said["judged"] == false).then(|| {
                    without_the_parsers_words(said["reason"].as_str().unwrap_or_default())
                });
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
                } else if !want["selected"].is_null() {
                    selected += 1;
                    let got = json!({
                        "selected": said["elements"],
                        "sourceEmpty": said["sourceEmpty"],
                        "leftOut": said.get("leftOut").cloned().unwrap_or_else(|| json!([])),
                    });
                    if &got != want {
                        differs.push(format!("\n      evaluator {want}\n      engine    {got}"));
                    }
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
                        "undecided": said["undecided"].as_i64().unwrap_or(0),
                        "kernel": kinds,
                        "findings": others,
                        "red": red,
                        "leftOut": said.get("leftOut").cloned().unwrap_or_else(|| json!([])),
                    });
                    let want_view = json!({
                        "examined": want["examined"],
                        "sourceEmpty": want["sourceEmpty"],
                        "undecided": want["undecided"],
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
        "py-rules: {compared} rules judged and compared, {selected} selections, {refused} refused by name, {pending} pending on their task, {known} differing by a listed cause"
    );
    assert!(
        failures.is_empty(),
        "{} rule cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(compared > 0, "no rule judged and compared");
    assert!(selected > 0, "no selection compared");
    assert!(refused > 0, "no rule refused by name");
}

/// What a finding says, as its author reads it: its message, and of a cause what its fix says to do, the two joined as a verdict
/// by hand writes them (`why; what to do`), without what does not suppress it.
fn words_of(finding: &Value) -> String {
    let [message, fix] =
        ["message", "suggestion"].map(|key| finding[key].as_str().unwrap_or_default());
    let to_do = fix.split(" This finding cannot be suppressed").next();
    let to_do = to_do
        .filter(|_| finding["bypassFilters"] == true)
        .unwrap_or_default();
    let mut letters = to_do.chars();
    let first = letters.next().map(|c| c.to_lowercase().collect::<String>());
    format!(
        "{message}; {}{}",
        first.unwrap_or_default(),
        letters.as_str()
    )
}

/// Whether each finding is one a verdict's `because` writes, and each it writes is a finding: its file, its
/// line, and every fragment of what it says.
fn says_why(because: &[Value], findings: &[Value]) -> bool {
    let is = |why: &Value, finding: &Value| {
        let words = words_of(finding);
        why["file"] == finding["file"]
            && why["line"] == finding["line"]
            && why["says"]
                .as_array()
                .unwrap()
                .iter()
                .all(|part| words.contains(part.as_str().unwrap()))
    };
    let mut left: Vec<&Value> = findings.iter().collect();
    for why in because {
        let Some(at) = left.iter().position(|finding| is(why, finding)) else {
            return false;
        };
        left.remove(at);
    }
    left.is_empty()
}

/// How the engine's answer differs from a verdict written by hand, if it does: red or green, the kind
/// of what reds it, why, finding by finding, and, where the verdict says, what the walk left out, each
/// path with its count.
fn differs_from(verdict: &Value, said: &Value, red: Option<bool>) -> Option<String> {
    let findings = said["findings"].as_array().unwrap();
    let kind = verdict_kind(findings);
    let left_out: Vec<Value> = said["leftOut"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|left| match left.get("files") {
            Some(files) => json!({ "path": left["path"], "files": files }),
            None => json!({ "path": left["path"] }),
        })
        .collect();
    let because = verdict["because"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let holds = verdict["red"] == json!(red)
        && verdict["kind"] == kind
        && says_why(because, findings)
        && (verdict["leftOut"].is_null() || verdict["leftOut"] == json!(left_out));
    (!holds).then(|| {
        let said: Vec<String> = findings
            .iter()
            .map(|f| format!("\n      {}:{} {}", f["file"], f["line"], f["message"]))
            .collect();
        format!(
            "the verdict written by hand is {verdict}, the engine's is red {red:?}, {kind}, left out {}{}",
            json!(left_out),
            said.concat()
        )
    })
}

/// The verdicts written by hand hold, apart from the evaluator: spike 0695's break classes, each red
/// for the kind of finding it names, or green with what was left out, on each interpreter. This is the
/// oracle that sees a mistake the engine and the evaluator share.
#[test]
fn the_verdicts_written_by_hand_hold() {
    let mut held = 0;
    let mut failures = Vec::new();
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let fixture = dir.join("fixture").canonicalize().unwrap();
        let doc = json_file(&dir.join("cases.json"));
        let rules = json_file(&dir.join("rules.json"));
        let cases = rules["rules"].as_array().unwrap().iter();
        for case in cases.filter(|case| case.get("pending").is_none()) {
            let Some(verdict) = case.get("verdict") else {
                continue;
            };
            for (minor, answer) in doc["answers"].as_object().unwrap() {
                let (said, red) = judged(case, &answer["environment"], &fixture);
                let differs = if said["judged"] == true {
                    differs_from(verdict, &said, red)
                } else {
                    Some(format!("not judged: {said}"))
                };
                held += usize::from(differs.is_none());
                failures
                    .extend(differs.map(|d| format!("{set} · {} · {minor}: {d}", case["name"])));
            }
        }
    }
    eprintln!("py-rules: {held} verdicts written by hand held");
    assert!(held > 0, "no verdict written by hand was checked");
    assert!(
        failures.is_empty(),
        "{} verdicts differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// A copy of a folder, its links as they are.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (at, kind) = (to.join(entry.file_name()), entry.file_type().unwrap());
        if kind.is_dir() {
            copy_folder(&entry.path(), &at);
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(entry.path()).unwrap(), at).unwrap();
        } else {
            std::fs::copy(entry.path(), at).unwrap();
        }
    }
}

/// `case` with what `remedy` changes of the rule: its roots, its environment, its `project()`, and some of its steps, each
/// in the place of the step of its name or after the last.
fn amended(case: &Value, remedy: &Value) -> Value {
    let mut case = case.clone();
    for key in ["roots", "environment"] {
        if !remedy[key].is_null() {
            case[key] = remedy[key].clone();
        }
    }
    let chain = case["plan"]["chain"].as_array_mut().unwrap();
    if !remedy["project"].is_null() {
        chain[0]["args"][0]["chain"][0]["args"] = json!([remedy["project"]]);
    }
    let without = remedy["without"].as_str();
    chain.retain(|step| step["name"].as_str() != without);
    for step in remedy["steps"].as_array().into_iter().flatten() {
        match chain.iter().position(|each| each["name"] == step["name"]) {
            Some(at) => chain[at] = step.clone(),
            None if step["name"] == "doNotResideIn" => chain.insert(2, step.clone()),
            None => chain.push(step.clone()),
        }
    }
    case
}

/// What a finding says to do is tried, and not only written (ADR-009 rule 2): each remedy of `remedies` in a set's `rules.json`
/// is made in a copy of the fixture as the finding says it, and the finding is gone, with no other in its place. That the
/// code still runs, and that mypy accepts it where the rule is about types, the recorder asks of Python (`rules.py`).
#[test]
fn what_a_finding_says_to_do_settles_it() {
    let (mut tried, mut failures) = (0, Vec::new());
    for set in RULES.recorded_sets() {
        let dir = RULES.set(&set);
        let (doc, rules) = (
            json_file(&dir.join("cases.json")),
            json_file(&dir.join("rules.json")),
        );
        let environment = &doc["answers"]["3.12"]["environment"];
        for (number, remedy) in rules["remedies"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            tried += 1;
            let at = format!("{set} · {} · {}", remedy["rule"], remedy["try"]);
            let cases = rules["rules"].as_array().unwrap();
            let case = cases.iter().find(|case| case["name"] == remedy["rule"]);
            let case = case.unwrap_or_else(|| panic!("{at}: no such rule"));
            let folder = std::env::temp_dir().join(format!(
                "eess-py-remedy-{set}-{number}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&folder);
            copy_folder(&dir.join("fixture"), &folder);
            let folder = folder.canonicalize().unwrap();
            let findings = |case: &Value| {
                let said = judged(case, environment, &folder).0;
                assert_eq!(said["judged"], true, "{at}: {said}");
                said["findings"].as_array().unwrap().clone()
            };
            let before = findings(case);
            let it = before.iter().find(|finding| {
                let said = format!("{} {}", words_of(finding), finding["suggestion"]);
                finding["file"] == remedy["file"]
                    && finding["line"] == remedy["line"]
                    && said.contains(remedy["says"].as_str().unwrap())
            });
            if it.is_none() {
                failures.push(format!("{at}: no finding there says so: {before:?}"));
                continue;
            }
            for (path, text) in remedy["write"].as_object().into_iter().flatten() {
                let path = folder.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text.as_str().unwrap()).unwrap();
            }
            for path in remedy["remove"].as_array().into_iter().flatten() {
                std::fs::remove_file(folder.join(path.as_str().unwrap())).unwrap();
            }
            for edit in remedy["edits"].as_array().unwrap() {
                let [file, old, new] = [0, 1, 2].map(|part| edit[part].as_str().unwrap());
                let text = std::fs::read_to_string(folder.join(file)).unwrap();
                assert_eq!(text.matches(old).count(), 1, "{at}: {file}: {old}");
                std::fs::write(folder.join(file), text.replace(old, new)).unwrap();
            }
            let after = findings(&amended(case, remedy));
            let _ = std::fs::remove_dir_all(&folder);
            // Where nothing is left to examine, the kernel says so in its place.
            let own = after
                .iter()
                .filter(|finding| kernel_kind(finding).is_none());
            let causes = |all: &[Value]| all.iter().filter(|f| f["bypassFilters"] == true).count();
            let clears = usize::try_from(remedy["clears"].as_u64().unwrap()).unwrap();
            let is_settled = match remedy["left"].as_str() {
                // What was not known is, and is found.
                Some(_) => causes(&before) == 1 && causes(&after) == 0,
                None => own.count() + clears == before.len(),
            };
            if !is_settled {
                failures.push(format!("{at}: not settled: {after:?}"));
            }
        }
    }
    eprintln!("py-rules: {tried} remedies tried");
    assert!(tried > 30, "only {tried} remedies were tried");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A verdict's reasons hold only where each is a finding's and no finding is left over: a finding at another
/// line, of another file or with other words is none of them.
#[test]
fn a_verdict_holds_for_the_reasons_it_gives() {
    let finding =
        |line: u32, message: &str| json!({ "file": "a.py", "line": line, "message": message });
    let why = |line: u32, says: &[&str]| json!({ "file": "a.py", "line": line, "says": says });
    let found = [
        finding(1, "`import a` imports `a`"),
        finding(1, "`import b` imports `b`"),
    ];
    let (a, b) = (why(1, &["`import a`", "imports"]), why(1, &["`import b`"]));
    assert!(says_why(&[b.clone(), a.clone()], &found));
    for wrong in [
        vec![a.clone()],
        vec![a.clone(), a.clone()],
        vec![a.clone(), why(2, &["`import b`"])],
        vec![a.clone(), why(1, &["`import c`"])],
        vec![a, b, why(1, &["imports"])],
    ] {
        assert!(!says_why(&wrong, &found), "{wrong:?}");
    }
    assert!(!says_why(
        &[json!({ "file": "b.py", "line": 1, "says": ["a"] })],
        &found[..1]
    ));
}

/// The hand-written verdicts are read by kind: the kernel's finding of the rule's shape is `config`
/// (whatever else is there), eess-py's of a target that names nothing `target`, any other unsuppressable finding that is not the kernel's a `cause`, any other
/// finding a `violation`, none `none`.
#[test]
fn a_verdict_is_read_by_the_kind_of_what_reds_the_rule() {
    let kernel = json!({ "message": "none of the 2 functions … passes …, so this rule checked nothing", "bypassFilters": true });
    let cause = json!({ "message": "`a.py` cannot be read", "bypassFilters": true });
    let violation = json!({ "message": "imports myapp.infrastructure", "bypassFilters": false });
    let target = json!({ "message": "this rule's target files('x') names no file: …", "bypassFilters": true });
    let expired = json!({ "message": "this rule's .expectMissing('x') has expired: …", "bypassFilters": true });
    assert_eq!(
        verdict_kind(&[violation.clone(), target.clone(), kernel]),
        "config"
    );
    assert_eq!(
        verdict_kind(&[violation.clone(), cause.clone(), target]),
        "target"
    );
    assert_eq!(verdict_kind(&[expired]), "target");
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
