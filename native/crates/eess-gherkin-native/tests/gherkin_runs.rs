//! What `harness/run-all.sh gherkin` compares, replayed from recorded cases with no Node
//! (`native/conformance/cases/gherkin/gherkin.json`, schema `eess-run-cases/1`): `parseFeature` on
//! every feature file of the repository, the package's fixtures and the adversarial set, and on one
//! file by the single-file form (`parse <file> <relPath>`); the loader
//! (`features({ cwd, roots })`) over the harness's 25 sets, the extglob set among them; and the
//! scenario builder's 50 chains (`.excluding()`, `.that()` after `.should()` and the reason's keeping among them) under four terminals. One staged directory holds the repository at
//! the pinned commit and the adversarial files; the built binary answers each run as JSON, compared
//! with the real eess-gherkin's answer. Re-record with `node proto/conformance/record/gherkin.mjs`.
//!
//!   cargo test --offline -p eess-gherkin-native --test gherkin_runs -- --nocapture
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
fn gherkin_parse_load_rules_replayed() {
    let outcome = runs::replay(
        "gherkin",
        "gherkin",
        env!("CARGO_BIN_EXE_eess-gherkin-native"),
        None,
    );
    runs::assert_clean(&outcome);
}
