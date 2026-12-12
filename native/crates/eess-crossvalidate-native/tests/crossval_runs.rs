//! What `harness/run-all.sh crossvalidate` compares, replayed from recorded cases with no Node
//! (`native/conformance/cases/crossval/crossval.json`, schema `eess-run-cases/1`): `titles` (every
//! call and test title of every package's project and of an adversarial one, and the three title
//! functions over prose and hand-made strings), `bindings` (each binding's receipt and what it
//! prints and throws in each reporting variant, over the repository and inputs built to fail), and
//! `gate` (the `check:crossval` gate on the repository at the pinned commit, four argument sets, its
//! stdout, stderr and exit code). Re-record with `node proto/conformance/record/crossval.mjs`.
//!
//!   cargo test --offline -p eess-crossvalidate-native --test crossval_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, EESS_ROOT: see native/conformance/replay/runs.rs)
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

#[test]
fn crossval_titles_bindings_gate_replayed() {
    let outcome = runs::replay(
        "crossval",
        "crossval",
        env!("CARGO_BIN_EXE_eess-crossvalidate-native"),
        None,
    );
    runs::assert_clean(&outcome);
}
