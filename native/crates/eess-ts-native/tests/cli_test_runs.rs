//! The `runInit` calls of eess-ts's own tests, replayed with no Node
//! (`native/conformance/cases/eess-ts-cli-tests/init.json`, schema `eess-run-cases/1`): each case is
//! the folder a test ran `runInit` in, as it was before, and `eess-ts-native init` with the same
//! options as a command line; stdout, stderr, the exit code and one file after are compared with
//! what the test's own call answered (which the recorder proved the real eess-ts CLI answers too).
//! A case names the tests it was recorded from (`tests`): what the scoreboard credits. Re-record
//! with `node proto/conformance/record/ts-cli-tests.mjs <shadow out dir>`.
//!
//!   cargo test --offline -p eess-ts-native --test cli_test_runs -- --nocapture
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

#[test]
fn ts_cli_tests_replayed() {
    let outcome = runs::replay(
        "eess-ts-cli-tests",
        "init",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        None,
    );
    runs::assert_clean(&outcome);
}
