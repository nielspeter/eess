//! Two handles judging on two threads at once give the answers each gives alone (finding 4175):
//! what the engines keep process-wide is either the handle's now or safe to share. And a handle
//! that dropped projects past its bound judges them again as before (finding 4164).
use std::path::Path;

use eess_seam::{Engine, PROJECTS_AT_MOST};
use serde_json::{Value, json};

use crate::support::{blank, md_requests, request, scratch, strict_plan, ts_project};

/// One handle's work: every dialect, over its own project and corpus.
fn work(dir: &Path, corpus: &str) -> Vec<String> {
    std::fs::create_dir_all(dir.join("features")).unwrap();
    std::fs::write(
        dir.join("features/a.feature"),
        format!("Feature: {corpus}\n\n  Scenario: one\n    Given x\n"),
    )
    .unwrap();
    let mut requests = vec![
        request(
            "eess-ts",
            "rule",
            Some(dir),
            json!({ "id": "t/strict", "plan": strict_plan() }),
        ),
        request(
            "eess-ts",
            "check",
            Some(dir),
            json!({ "plans": [{ "file": "a.rules.ts", "plan": [{ "id": "t/strict", "plan": strict_plan() }] }] }),
        ),
        request(
            "eess-mermaid",
            "parse",
            None,
            json!({ "grammar": "class", "text": format!("classDiagram\n  class {corpus}") }),
        ),
        request(
            "eess-gherkin",
            "features",
            Some(dir),
            json!({ "roots": ["features/**/*.feature"] }),
        ),
        request(
            "eess-crossvalidate",
            "bindings",
            Some(dir),
            json!({ "cases": [] }),
        ),
    ];
    requests.extend(md_requests(corpus));
    requests.iter().map(Value::to_string).collect()
}

fn answers(engine: &Engine, requests: &[String]) -> Vec<String> {
    requests.iter().map(|r| blank(&engine.judge(r))).collect()
}

#[test]
fn two_handles_on_two_threads_answer_as_each_alone() {
    let dir = scratch("two-handles");
    ts_project(&dir.join("a"), 1, false);
    ts_project(&dir.join("b"), 3, true);
    let a = work(&dir.join("a"), "ca");
    let b = work(&dir.join("b"), "cb");
    let alone_a = answers(&Engine::new(), &a);
    let alone_b = answers(&Engine::new(), &b);
    assert_ne!(alone_a, alone_b, "the two handles' work differs");
    for answer in alone_a.iter().chain(&alone_b) {
        assert!(answer.starts_with(r#"{"stdout""#), "judged: {answer}");
    }
    const ROUNDS: usize = 25;
    let (got_a, got_b) = std::thread::scope(|s| {
        let ta = s.spawn(|| {
            let engine = Engine::new();
            (0..ROUNDS)
                .map(|_| answers(&engine, &a))
                .collect::<Vec<_>>()
        });
        let tb = s.spawn(|| {
            let engine = Engine::new();
            (0..ROUNDS)
                .map(|_| answers(&engine, &b))
                .collect::<Vec<_>>()
        });
        (ta.join().unwrap(), tb.join().unwrap())
    });
    for (round, (ga, gb)) in got_a.iter().zip(&got_b).enumerate() {
        assert_eq!(ga, &alone_a, "handle a, round {round}");
        assert_eq!(gb, &alone_b, "handle b, round {round}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A handle shared by two threads judges one request at a time, each answer its own.
#[test]
fn one_handle_shared_by_two_threads_answers_each_as_alone() {
    let dir = scratch("shared-handle");
    ts_project(&dir.join("a"), 1, false);
    ts_project(&dir.join("b"), 2, true);
    let a = work(&dir.join("a"), "sa");
    let b = work(&dir.join("b"), "sb");
    let alone_a = answers(&Engine::new(), &a);
    let alone_b = answers(&Engine::new(), &b);
    let engine = Engine::new();
    std::thread::scope(|s| {
        let ta = s.spawn(|| (0..10).all(|_| answers(&engine, &a) == alone_a));
        let tb = s.spawn(|| (0..10).all(|_| answers(&engine, &b) == alone_b));
        assert!(ta.join().unwrap() && tb.join().unwrap());
    });
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A handle keeps the projects a suite judges its rules over in turn (finding 4541): sixteen
/// projects judged one after another, and again, are each read once while they stay as they were. A
/// file added to the first meanwhile is seen by the second round, which reads that project again and
/// no other (bug 0720; before it, a link that held a project saw no change to it, finding 4379). At
/// eight, the earliest-read went first and each was read again.
#[test]
fn a_handle_keeps_sixteen_projects_judged_round_and_round() {
    let dir = scratch("round");
    let projects: Vec<std::path::PathBuf> = (0..16)
        .map(|i| {
            let project = dir.join(format!("p{i}"));
            ts_project(&project, 1, true);
            std::fs::canonicalize(&project).unwrap()
        })
        .collect();
    let rules: Vec<String> = projects
        .iter()
        .map(|project| {
            request(
                "eess-ts",
                "rule",
                Some(project),
                json!({ "id": "t/strict", "plan": strict_plan() }),
            )
            .to_string()
        })
        .collect();
    let reads = || -> Vec<u64> {
        projects
            .iter()
            .map(|p| {
                let tsconfig = p.join("tsconfig.json").to_string_lossy().into_owned();
                // The number of the read the project is shared from now: one number, one read.
                eess_ts_native::loading::listed(vec![tsconfig], false).map_or(0, |list| list.read)
            })
            .collect()
    };
    // A read of files changed less than two seconds before is never kept.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let engine = Engine::new();
    let first = answers(&engine, &rules);
    let read_once = reads();
    std::fs::write(dir.join("p0/src/added.ts"), "export const added = 1\n").unwrap();
    let again = answers(&engine, &rules);
    let read_again = reads();
    assert_eq!(again[1..], first[1..], "every other project as it was");
    assert_ne!(again[0], first[0], "the changed project read again");
    assert_eq!(
        blank(&eess_seam::judge(&rules[0])),
        again[0],
        "as a fresh read sees the added file"
    );
    // The changed project is read again (more than once while its new file is under two seconds
    // old: a read of it is not kept until then); no other is.
    assert!(read_again[0] > read_once[0], "{read_again:?}");
    assert_eq!(
        read_again[1..],
        read_once[1..],
        "only the changed project read again"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_handle_past_its_bound_judges_the_projects_it_dropped_as_before() {
    let dir = scratch("bound");
    let n = PROJECTS_AT_MOST + 4;
    let rules: Vec<String> = (0..n)
        .map(|i| {
            let project = dir.join(format!("p{i}"));
            ts_project(&project, i + 1, i % 2 == 0);
            request(
                "eess-ts",
                "rule",
                Some(&project),
                json!({ "id": "t/strict", "plan": strict_plan() }),
            )
            .to_string()
        })
        .collect();
    let engine = Engine::new();
    let first = answers(&engine, &rules);
    let again = answers(&engine, &rules);
    assert_eq!(first, again);
    let fresh: Vec<String> = rules.iter().map(|r| blank(&eess_seam::judge(r))).collect();
    assert_eq!(first, fresh, "as a fresh engine judges each");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Bug 0720: a handle's `check` keeps the projects its runs read, and a later run judges on one only
/// while its read holds: a file added after a run is judged by the next run on the same handle, as a
/// fresh handle judges it.
#[test]
fn a_check_on_a_reused_handle_reads_a_changed_project_again() {
    let dir = scratch("check-again");
    ts_project(&dir, 1, true);
    let none = json!({ "chain": [
        { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "should", "args": [] },
        { "name": "notExist", "args": [] },
    ] });
    let check = request(
        "eess-ts",
        "check",
        Some(&dir),
        json!({ "plans": [{ "file": "a.rules.ts", "plan": [{ "id": "t/none", "plan": none }] }] }),
    )
    .to_string();
    // A read of files changed less than two seconds before is never kept.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let engine = Engine::new();
    let one = blank(&engine.judge(&check));
    assert!(one.contains("f0.ts"), "{one}");
    std::fs::write(dir.join("src/added.ts"), "export const added = 1\n").unwrap();
    let again = blank(&engine.judge(&check));
    assert!(again.contains("added.ts"), "the added file judged: {again}");
    assert_eq!(
        again,
        blank(&eess_seam::judge(&check)),
        "as a fresh handle judges it"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
