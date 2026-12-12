//! What `harness/eess-crossvalidate-native/spec.sh` compares, replayed from recorded cases with no
//! Node (`native/conformance/cases/crossval-spec/spec.json`, schema `eess-run-cases/1`, finding 4102):
//! `eess-ts check spec.rules.ts` (the `check:spec` gate) and its non-vacuity fixture
//! `bad-spec.rules.ts`, on the repository at the pinned commit and on each of spec.sh's edits that
//! make a rule fire, in the three formats, judged by `eess-crossvalidate-native rules` from the
//! stand-in's recording of the rule file. Stdout, stderr (the elapsed time blanked) and exit code
//! are compared with the real eess-ts's. Re-record with `node proto/conformance/record/crossval-spec.mjs`.
//!
//!   cargo test --offline -p eess-crossvalidate-native --test spec_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, EESS_ROOT: see native/conformance/replay/runs.rs)
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

/// The file's `blank` (the elapsed time at the end of the summary line, flags `gm`): every match
/// replaced, a line's end matched under `m`.
fn blank(pattern: &str, flags: &str, replacement: &str, text: &str) -> String {
    let multiline = if flags.contains('m') { "(?m)" } else { "" };
    let re = regex::Regex::new(&format!("{multiline}{pattern}")).expect("the blank pattern");
    if flags.contains('g') {
        re.replace_all(text, regex::NoExpand(replacement))
            .into_owned()
    } else {
        re.replace(text, regex::NoExpand(replacement)).into_owned()
    }
}

#[test]
fn check_spec_replayed() {
    let outcome = runs::replay(
        "crossval-spec",
        "spec",
        env!("CARGO_BIN_EXE_eess-crossvalidate-native"),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}
