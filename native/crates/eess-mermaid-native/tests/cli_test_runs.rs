//! The `run(argv)` calls of eess-mermaid's own command-line tests, replayed with no Node
//! (`native/conformance/cases/mermaid-cli-tests/cli.json`, schema `eess-run-cases/1`): each case is a
//! folder holding what the call's arguments named (the rule files as the test's run read them, the
//! package's fixtures) and the rule files recorded as plans, and `eess-mermaid-native` with the same
//! arguments; exit code, stdout and stderr (the elapsed time blanked) are compared with what the
//! test's own call answered, which the recorder proved the real eess-mermaid CLI answers too. A case
//! names the tests it was recorded from (`tests`): what the scoreboard credits. Re-record with
//! `node proto/conformance/record/mermaid-cli-tests.mjs <recording dir>` (finding 2500).
//!
//!   cargo test --offline -p eess-mermaid-native --test cli_test_runs -- --nocapture
//!   RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, CONFORMANCE_REPORT: see
//!   native/conformance/replay/runs.rs.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

/// A recorded blank (a JavaScript pattern and flags), by regress, as `String.replace` applies it.
fn blank(pattern: &str, flags: &str, replacement: &str, text: &str) -> String {
    let re = regress::Regex::with_flags(pattern, flags).expect("the blank pattern");
    match re.find(text) {
        Some(m) => {
            let r = m.range();
            let group = |i: usize| m.group(i).map(|g| text[g].to_string());
            format!(
                "{}{}{}",
                &text[..r.start],
                runs::expand(replacement, &group),
                &text[r.end..]
            )
        }
        None => text.to_string(),
    }
}

#[test]
fn mermaid_cli_tests_replayed() {
    let outcome = runs::replay(
        "mermaid-cli-tests",
        "cli",
        env!("CARGO_BIN_EXE_eess-mermaid-native"),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}
