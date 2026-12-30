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
    // Settled, so the read is kept by its stamps alone (of files just written, `one_read_held.rs`).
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

/// The rules of one handle make the runs of pytest of a request once while the project's read holds (spike
/// 0800): each run's resolver and what it keeps of the modules depend on what the runs were made from and on
/// no rule, so every later rule is handed them, and answers as a fresh handle does. Runs made from other
/// roots are made again: the runs in another order, and the same roots run as one.
#[test]
fn one_handle_makes_the_runs_once_for_its_rules() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-runs-once-{}", std::process::id()));
    workspace(&dir);
    // Settled, so the read is kept by its stamps alone (of files just written, `one_read_held.rs`).
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let made = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut held = judge::Held::default();
            for member in MEMBERS {
                let (kept, fresh) = both(&mut held, &cwd, member, &environment);
                assert_eq!(kept, fresh, "{member}");
            }
            let once = held.runs_made();
            // The same rule with the members' runs in another order: other runs, made again.
            let mut asked = request(rule("beta"), &environment);
            asked["runs"].as_array_mut().unwrap().reverse();
            let kept = judge::rule_request_held(asked.as_object().unwrap(), false, &cwd, &mut held);
            let fresh = judge::rule_request(asked.as_object().unwrap(), false, &cwd);
            assert_eq!(kept.unwrap().said, fresh.unwrap().said, "the runs reversed");
            // The same roots, every member's tests in the project's one run: three `conftest`s on its path, so
            // what `import conftest` is turns on their order, which each member's own run does not.
            let mut asked = request(rule("beta"), &environment);
            let tests: Vec<Value> = asked["runs"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|run| run["roots"].as_array().unwrap().clone())
                .collect();
            asked["runs"] = json!([{ "folder": ".", "reason": "the test's", "roots": tests }]);
            let kept = judge::rule_request_held(asked.as_object().unwrap(), false, &cwd, &mut held);
            let fresh = judge::rule_request(asked.as_object().unwrap(), false, &cwd);
            let (kept, fresh) = (kept.unwrap().said, fresh.unwrap().said);
            assert_eq!(kept, fresh, "one run of every member's tests");
            let apart = judge::rule_request(
                request(rule("beta"), &environment).as_object().unwrap(),
                false,
                &cwd,
            );
            assert_ne!(
                fresh,
                apart.unwrap().said,
                "the two ways to run them answer alike"
            );
            (once, held.runs_made(), held.reads())
        })
        .unwrap()
        .join()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        made,
        (1, 3, 1),
        "(runs made for three rules, and after two other runs; reads)"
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
/// handle within its bound keeps both, and reads a project again only once a file of it changed (plan
/// 0795, piece 4; bug 0718's bound, never a stale answer). Each half can fail: an eviction that does not
/// happen reads too few times, a kept read handed out after its file changed answers stale.
#[test]
fn a_read_let_go_over_the_bound_is_read_again_never_answered_stale() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let base = std::env::temp_dir().join(format!("eess-py-bound-{}", std::process::id()));
    let (one, two) = (base.join("one"), base.join("two"));
    workspace(&one);
    workspace(&two);
    // Settled, so a read is kept by its stamps alone (of files just written, `one_read_held.rs`).
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let at = |dir: &std::path::Path| dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let (one, two) = (at(&one), at(&two));
    let run = move |bound: usize, edit: bool| {
        let (one, two, environment) = (one.clone(), two.clone(), environment.clone());
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let mut held = judge::Held::bounded(bound);
                let mut answers = Vec::new();
                for (cwd, member) in [(&one, "beta"), (&two, "gamma"), (&one, "beta")] {
                    if edit && answers.len() == 2 {
                        // beta's util imports gamma now: a finding beta's rule did not have.
                        let util = std::path::Path::new(cwd).join("packages/beta/src/beta/util.py");
                        std::fs::write(util, "import gamma\n").unwrap();
                        std::thread::sleep(std::time::Duration::from_millis(2200));
                    }
                    let (kept, fresh) = both(&mut held, cwd, member, &environment);
                    assert_eq!(
                        kept, fresh,
                        "{cwd} {member}: the held handle answers as a fresh one"
                    );
                    answers.push(kept);
                }
                let asked = held.asked();
                let of = |cwd: &str| asked.iter().any(|(path, _, _)| path.starts_with(cwd));
                (held.reads(), of(&one), of(&two), answers)
            })
            .unwrap()
            .join()
            .unwrap()
    };
    let bounded = run(1, false);
    let within = run(judge::HELD_AT_MOST, false);
    let edited = run(judge::HELD_AT_MOST, true);
    let _ = std::fs::remove_dir_all(&base);
    assert_eq!(
        (bounded.0, bounded.1, bounded.2),
        (3, true, false),
        "over the bound: the earlier read let go, read again, only the last kept"
    );
    assert_eq!(
        (within.0, within.1, within.2),
        (2, true, true),
        "within the bound: both kept, read once each"
    );
    assert_eq!(edited.0, 3, "a file changed: read again");
    assert_ne!(
        edited.3[2], edited.3[0],
        "and answered as it is now, not as it was"
    );
}

/// The enforcement review of #396, its B1: in a folder that can be listed but not searched (mode
/// `r--`), CPython cannot import `lib.y` (`stat` of each entry fails); the engine must not say the import
/// names `lib/y.py` from the folder's listing, so a rule that allows only `ok/**` and `lib/**` stays red
/// with what it cannot know, as it was before the listing answered kinds. Run as root, `stat` succeeds
/// there, so the test cannot make the case: it fails rather than pass without having seen it.
#[cfg(unix)]
#[test]
fn a_folder_listed_but_not_searched_resolves_no_import() {
    use std::os::unix::fs::PermissionsExt;
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-unsearched-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in [
        ("app/b.py", "import lib.y\n"),
        ("lib/y.py", ""),
        ("ok/z.py", ""),
    ] {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    let mode = |m| std::fs::set_permissions(dir.join("lib"), std::fs::Permissions::from_mode(m));
    mode(0o444).unwrap();
    let reachable_anyway = std::fs::metadata(dir.join("lib/y.py")).is_ok();
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let allowed = json!({ "chain": [{ "name": "files", "args": ["ok/**", "lib/**"] }] });
    let asked = json!({
        "plan": { "chain": [
            { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] },
            { "name": "that", "args": [] },
            { "name": "resideIn", "args": ["app/**"] },
            { "name": "should", "args": [] },
            { "name": "onlyImport", "args": [allowed] },
        ] },
        "environment": environment,
        "roots": [{ "path": ".", "reason": "the test's" }],
    });
    let said = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            judge::rule_request(asked.as_object().unwrap(), false, &cwd)
                .unwrap()
                .said
        })
        .unwrap()
        .join()
        .unwrap();
    mode(0o755).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !reachable_anyway,
        "an entry of a folder of mode r-- can be stat'd here (root?)"
    );
    let findings = said["findings"].as_array().map_or(0, Vec::len);
    assert!(findings > 0, "a red became green: {said}");
}
