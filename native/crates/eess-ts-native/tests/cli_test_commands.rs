//! The `run(argv)`, `runCheck`, `runBaseline`, `runDoctor` and `runExplain` calls of eess-ts's own
//! tests, replayed with no Node (`native/conformance/cases/eess-ts-cli-tests/commands.json`, schema
//! `eess-run-cases/1`): each case is the command line the call is, run by `eess-ts-native` in the
//! repository at the commit (`e`, working directory `e/packages/ts`, as the tests run) beside the
//! test's temporary folder as it was before (`p`), with each rule file given as its recorded plan.
//! Stdout, stderr (the summary's time blanked) and the exit code are compared with what the test's
//! own call answered, which the recorder proved the real eess-ts CLI answers too; a case that names
//! a file compares it after the run. A case names the tests it was recorded from (`tests`): what
//! the scoreboard credits. Re-record with `node proto/conformance/record/ts-cli-tests.mjs <shadow
//! out dir>`.
//!
//!   cargo test --offline -p eess-ts-native --test cli_test_commands -- --nocapture
//!   RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, EESS_ROOT, CONFORMANCE_REPORT: see
//!   native/conformance/replay/runs.rs.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

/// The recorded blanks (the summary's time, explain's time stamp, a path that climbs out of the
/// case's folder: JavaScript patterns and flags), by regress, as `String.replace` applies them:
/// the first match, or every match under the `g` flag (regress takes the other flags).
fn blank(pattern: &str, flags: &str, replacement: &str, text: &str) -> String {
    let global = flags.contains('g');
    let flags: String = flags.chars().filter(|&c| c != 'g').collect();
    let re = regress::Regex::with_flags(pattern, flags.as_str()).expect("the blank pattern");
    let mut out = String::new();
    let mut at = 0;
    for m in re.find_iter(text) {
        let r = m.range();
        let group = |i: usize| m.group(i).map(|g| text[g].to_string());
        out.push_str(&text[at..r.start]);
        out.push_str(&runs::expand(replacement, &group));
        at = r.end;
        if !global {
            break;
        }
    }
    out.push_str(&text[at..]);
    out
}

#[test]
fn ts_cli_test_commands_replayed() {
    let outcome = runs::replay(
        "eess-ts-cli-tests",
        "commands",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}
