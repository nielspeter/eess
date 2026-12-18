//! One handle reads each file of a project once and lists each folder once, however many rules and runs
//! of pytest judge it (plan 0795, piece 3; spike 0786): every run's resolver, the walk and the facts read
//! through the project's read, which keeps each answer. Counted through the door itself
//! ([`eess_py_native::disk::Reading::asked`]), on a workspace of several members, each a run of its own,
//! and several rules, each its own request on one handle, as `eess check` and pytest ask them.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use common::{Kind, STACK, json_file};
use eess_py_native::judge;
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

const MEMBERS: [&str; 3] = ["alpha", "beta", "gamma"];

/// A workspace of three members, each a package under `src` with its tests, importing one another.
fn workspace(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
    for member in MEMBERS {
        let base = dir.join("packages").join(member);
        let files = [
            (
                format!("src/{member}/__init__.py"),
                "import json\n".to_owned(),
            ),
            (
                format!("src/{member}/core.py"),
                format!("from {member} import util\nimport alpha\n"),
            ),
            (format!("src/{member}/util.py"), "import os\n".to_owned()),
            (
                format!("tests/test_{member}.py"),
                format!("import {member}.core\nimport conftest\n"),
            ),
            ("tests/conftest.py".to_owned(), String::new()),
        ];
        for (file, text) in files {
            std::fs::create_dir_all(base.join(&file).parent().unwrap()).unwrap();
            std::fs::write(base.join(&file), text).unwrap();
        }
    }
}

/// The rule that `member`'s modules import no other member's files.
fn rule(member: &str) -> Value {
    let others: Vec<String> = MEMBERS
        .iter()
        .filter(|other| **other != member)
        .map(|other| format!("packages/{other}/**"))
        .collect();
    json!({ "chain": [
        { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] },
        { "name": "that", "args": [] },
        { "name": "resideIn", "args": [format!("packages/{member}/**")] },
        { "name": "should", "args": [] },
        { "name": "notImport", "args": [{ "chain": [{ "name": "files", "args": others }] }] },
    ] })
}

/// A request of `plan`: each member's `src` is a root every run shares (installed), and each member is a
/// run of pytest that puts its `tests` on the path; the project's folder is the run of what no other holds.
fn request(plan: Value, environment: &Value) -> Value {
    let root = |path: String| json!({ "path": path, "reason": "the test's" });
    let shared: Vec<Value> = MEMBERS
        .iter()
        .map(|m| root(format!("packages/{m}/src")))
        .collect();
    let mut runs = vec![json!({ "folder": ".", "reason": "the test's", "roots": [] })];
    runs.extend(MEMBERS.iter().map(|m| {
        json!({ "folder": format!("packages/{m}"), "reason": "the test's", "roots": [root(format!("packages/{m}/tests"))] })
    }));
    json!({ "plan": plan, "environment": environment, "roots": shared, "runs": runs })
}

#[test]
fn one_handle_reads_each_file_once_and_lists_each_folder_once() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-reads-once-{}", std::process::id()));
    workspace(&dir);
    // Settled, so the read is kept: one changed less than two seconds before it began never is.
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let (answers, asked, reads) = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut held = judge::Held::default();
            let answers: Vec<Value> = MEMBERS
                .iter()
                .map(|member| {
                    let asked = request(rule(member), &environment);
                    let answer = judge::rule_request_held(
                        asked.as_object().unwrap(),
                        false,
                        &cwd,
                        &mut held,
                    );
                    answer.unwrap().said
                })
                .collect();
            (answers, held.asked(), held.reads())
        })
        .unwrap()
        .join()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    for answer in &answers {
        assert_eq!(answer["judged"], true, "{answer}");
    }
    assert_eq!(reads, 1, "the project read once for its three rules");
    // beta's and gamma's `core.py` import alpha: two findings, so the rules read what they judge.
    let found: usize = answers
        .iter()
        .map(|a| a["findings"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(found, 2, "{answers:?}");
    let ours = |path: &std::path::Path| path.to_string_lossy().contains("eess-py-reads-once-");
    let project: Vec<_> = asked.iter().filter(|(path, _, _)| ours(path)).collect();
    assert!(
        project.len() > 20,
        "the read asked too little of the project to count: {project:?}"
    );
    let twice: Vec<_> = asked.iter().filter(|(_, _, n)| *n > 1).collect();
    assert!(
        twice.is_empty(),
        "asked of the disk more than once: {twice:#?}"
    );
}

/// The answer of `rule(member)` in `cwd` on `held`, and on a fresh handle.
fn both(held: &mut judge::Held, cwd: &str, member: &str, environment: &Value) -> (Value, Value) {
    let asked = request(rule(member), environment);
    let kept = judge::rule_request_held(asked.as_object().unwrap(), false, cwd, held);
    let fresh = judge::rule_request(asked.as_object().unwrap(), false, cwd);
    (kept.unwrap().said, fresh.unwrap().said)
}

/// A handle bounded to less than one project's read lets the earlier read go after each request, never
/// the one the request read: a project asked again is read again, and answers as a fresh handle does. A
/// handle within its bound keeps both (plan 0795, piece 4; bug 0718's bound, never a stale answer).
#[test]
fn a_read_let_go_over_the_bound_is_read_again_never_answered_stale() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let base = std::env::temp_dir().join(format!("eess-py-bound-{}", std::process::id()));
    let (one, two) = (base.join("one"), base.join("two"));
    workspace(&one);
    workspace(&two);
    let at = |dir: &std::path::Path| dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let (one, two) = (at(&one), at(&two));
    let kept_projects = move |bound: usize| {
        let (one, two, environment) = (one.clone(), two.clone(), environment.clone());
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let mut held = judge::Held::bounded(bound);
                for (cwd, member) in [(&one, "beta"), (&two, "gamma"), (&one, "alpha")] {
                    let (kept, fresh) = both(&mut held, cwd, member, &environment);
                    assert_eq!(kept, fresh, "{cwd} {member}");
                }
                let asked = held.asked();
                let of = |cwd: &str| asked.iter().any(|(path, _, _)| path.starts_with(cwd));
                (of(&one), of(&two))
            })
            .unwrap()
            .join()
            .unwrap()
    };
    let bounded = kept_projects(1);
    let within = kept_projects(judge::HELD_AT_MOST);
    let _ = std::fs::remove_dir_all(&base);
    assert_eq!(
        bounded,
        (true, false),
        "over the bound: only the last read is kept"
    );
    assert_eq!(within, (true, true), "within the bound: both are kept");
}
