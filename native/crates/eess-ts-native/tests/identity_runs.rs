//! What a baseline knows a finding by, replayed from recorded cases with no Node
//! (`native/conformance/cases/ts-identity/identity.json`, schema `eess-run-cases/1`): per case, the
//! findings of a rule file (compare `rules`), and a check against the baseline eess-ts wrote for
//! them (compare `exact`): a finding whose identity differs from eess-ts's is reported as new
//! there. The cases are the identity branches no recorded rule case pins (finding 3927): an import
//! edge that names nothing and is not the first to its module, `dependOn` with its globs out of
//! order. Re-record with `node proto/conformance/record/ts-identity.mjs`.
//!
//!   cargo test --offline -p eess-ts-native --test identity_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_KEEP, RUNS_STAGE: see native/conformance/replay/runs.rs)
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

#[test]
fn ts_identity_replayed() {
    let outcome = runs::replay(
        "ts-identity",
        "identity",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        None,
    );
    runs::assert_clean(&outcome);
}
