//! What `harness/eess-ts-native/run-everything.sh` compares, replayed from recorded cases with no
//! Node (`native/conformance/cases/ts-projects/projects.json`, schema `eess-run-cases/1`, compare
//! `rules`): the `functions`, `calls` and `rest` rule files over ky, hono, zod, eess and the planted
//! fixtures. Each case pins the projects it reads (a clone's commit and working-tree state, or a
//! folder's files) and keeps, per rule id, the count and sha256 of eess-ts's findings; the built
//! binary judges the recorded plan, and a difference names the rule. Re-record with
//! `harness/eess-ts-native/run-everything.sh` then `node proto/conformance/record/ts-projects.mjs`.
//!
//! The adopter's cases are never in this repository: `.harness-data/slices/adopter-cases/ts-projects.json`
//! is replayed when present; a case whose adopter project is absent is not replayed and is counted
//! by name ("not replayed: adopter project absent"); anything else not as recorded fails.
//!
//! In both, a checkout a case reads by its commit (the adopter's, ky, hono, zod, eess) that has moved
//! from the commit it was recorded at fails the test once, before any case, by name: "<name>
//! (<path>) was recorded at X, the checkout is at Y: re-record", with the recording to run, in place
//! of a difference per case (finding 6067).
//!
//!   cargo test --offline -p eess-ts-native --test project_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE: see native/conformance/replay/runs.rs;
//!   RUNS_ADOPTER_CASES: another adopter case file)
//!
//! The binary reads the types a `classes()` or `types()` rule reads through TypeScript's checker
//! (finding 4682): each run is given one, `native/conformance/replay/ts-checker.mjs` through Node
//! (`EESS_TS_CHECKER`), as an adopter's process gives the engine its own.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

/// TypeScript's checker each run calls back: `ts-checker.mjs` through Node.
fn checker() -> Vec<(String, String)> {
    let script = runs::repo_root().join("native/conformance/replay/ts-checker.mjs");
    vec![(
        "EESS_TS_CHECKER".to_string(),
        format!("node {}", script.display()),
    )]
}

#[test]
fn ts_projects_replayed() {
    let path = runs::repo_root().join("native/conformance/cases/ts-projects/projects.json");
    if let Some(why) = moved_checkouts(
        &path,
        "`node proto/conformance/record/ts-projects.mjs` (eess-ts asked afresh for every case)",
    ) {
        panic!("ts-projects: {why}");
    }
    let outcome = runs::replay_with_env(
        "ts-projects",
        "projects",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        None,
        &checker(),
    );
    runs::assert_clean(&outcome);
}

/// Where a checkout the cases read by its commit (a `git` pin: the adopter's, ky, hono, zod, eess)
/// has moved from the commit they were recorded at: one message that names each such checkout, both
/// commits and the recording to run again (`record`), in place of a difference per case (each case
/// reads the checkout as recorded, so every one of them would fail on it). An absent checkout is left
/// to the replay, which counts or fails it.
fn moved_checkouts(path: &std::path::Path, record: &str) -> Option<String> {
    let file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let cases = file["cases"].as_array()?;
    let mut recorded: Vec<(&str, &str, &str)> = Vec::new();
    for pin in cases
        .iter()
        .flat_map(|c| c["pins"].as_array().into_iter().flatten())
    {
        let (Some(name), Some(checkout), Some(commit)) = (
            pin["name"].as_str(),
            pin["path"].as_str(),
            pin["git"]["commit"].as_str(),
        ) else {
            continue;
        };
        if !recorded.contains(&(name, checkout, commit)) {
            recorded.push((name, checkout, commit));
        }
    }
    let moved: Vec<String> = recorded
        .iter()
        .filter_map(|(name, checkout, commit)| {
            let head = std::process::Command::new("git")
                .args(["-C", checkout, "rev-parse", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())?;
            let head = String::from_utf8_lossy(&head.stdout).trim().to_string();
            (head != *commit).then(|| {
                format!("{name} ({checkout}) was recorded at {commit}, the checkout is at {head}")
            })
        })
        .collect();
    (!moved.is_empty()).then(|| {
        format!(
            "{}: re-record. Its {} cases ({}) are stale, not different: record them again from stock eess at the checkout's commit (read-only in the checkout) with {record}, then replay",
            moved.join("; "),
            cases.len(),
            file["adopterAt"]["recorded"]
                .as_str()
                .map_or_else(|| "recorded before the date was kept".to_string(), |d| format!("recorded {d}")),
        )
    })
}

#[test]
fn ts_adopter_projects_replayed() {
    let path = std::env::var_os("RUNS_ADOPTER_CASES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            runs::repo_root().join("native/.scratch/slices/adopter-cases/ts-projects.json")
        });
    if let Some(why) = moved_checkouts(
        &path,
        "`node proto/conformance/record/ts-projects.mjs --adopter` (about an hour of eess-ts)",
    ) {
        panic!("ts-projects-adopter: {why}");
    }
    let outcome = runs::replay_path(
        &path,
        env!("CARGO_BIN_EXE_eess-ts-native"),
        None,
        &checker(),
    );
    if outcome.cases == 0 || outcome.not_replayed.len() == outcome.cases {
        // nothing of the adopter's here: said loudly above, not a failure
        assert!(outcome.failures.is_empty(), "{}", outcome.summary);
        return;
    }
    runs::assert_clean(&outcome);
}

/// The guard names a checkout that moved from its recorded commit, and is silent where it has not.
#[test]
fn a_moved_checkout_fails_by_name() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("moved-checkout");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(["-c", "commit.gpgsign=false", "-C"])
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "recorded"]);
    let recorded = git(&["rev-parse", "HEAD"]);
    git(&["commit", "-q", "--allow-empty", "-m", "moved"]);
    let head = git(&["rev-parse", "HEAD"]);
    let case_file = |commit: &str| {
        let path = dir.join(format!("cases-{commit}.json"));
        let pin = serde_json::json!({ "name": "ky", "path": dir, "git": { "commit": commit, "state": "clean" } });
        let file = serde_json::json!({ "cases": [{ "pins": [pin] }, { "pins": [pin] }] });
        std::fs::write(&path, file.to_string()).unwrap();
        path
    };
    let why = moved_checkouts(&case_file(&recorded), "`the recorder`").unwrap();
    assert!(
        why.starts_with(&format!(
            "ky ({}) was recorded at {recorded}, the checkout is at {head}: re-record. Its 2 cases",
            dir.display()
        )),
        "{why}"
    );
    assert!(why.contains("with `the recorder`, then replay"), "{why}");
    assert_eq!(moved_checkouts(&case_file(&head), "`the recorder`"), None);
}
