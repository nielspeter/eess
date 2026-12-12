//! The `check:crossval` gate on every recorded mutation of the eess repository
//! (`native/conformance/cases/gates/crossval.json`, schema `eess-gate-cases/1`): the repository at the
//! pinned commit with the edit applied, the native gate run on it (the built binary: `gate::run`
//! prints and reads the process's working directory and environment, so it cannot hand back its
//! output in-process), its stdout, stderr and exit code compared with the real JavaScript gate's.
//! No Node. Re-record with `node proto/conformance/record/gates.mjs` when eess changes.
//!
//!   cargo test --offline --profile quick -p eess-crossvalidate-native --test gate_mutations -- --nocapture
//!   (GATE_BIN, GATE_ONLY, GATE_JOBS, GATE_KEEP, GATE_STAGE, EESS_ROOT: see native/conformance/replay/gates.rs)
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
#![expect(
    clippy::too_many_arguments,
    reason = "run_case in the shared native/conformance/replay/gates.rs takes a case's parts one by one; that file is the replay of both gate crates"
)]

#[path = "../../../conformance/replay/gates.rs"]
mod gates;

#[test]
fn crossval_gate_on_every_recorded_mutation() {
    let outcome = gates::replay("crossval", env!("CARGO_BIN_EXE_eess-crossvalidate-native"));
    assert!(outcome.runs > 0, "crossval: no runs replayed");
    assert!(
        outcome.failures.is_empty(),
        "{}\n{}",
        outcome.summary,
        outcome.failures.join("\n")
    );
}
