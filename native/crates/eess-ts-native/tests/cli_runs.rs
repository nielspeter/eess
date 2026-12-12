//! What `harness/eess-ts-native/kernel/run-all.sh` compares, replayed from recorded cases with no
//! Node (`native/conformance/cases/eess-ts-cli/cli.json`, schema `eess-run-cases/1`): `eess-ts check`
//! in the terminal, json and github formats on the repository's own rule files (clean, and with
//! planted violations), waivers, exclusions, severities, the receipt at the CLI's door, baselines
//! written (the file compared, its time of writing blanked) and read, and `--changed` on a git
//! fixture. The built binary judges the recorded plans; its stdout, stderr (the elapsed time blanked)
//! and exit code are compared with the real CLI's. Re-record with `node proto/conformance/record/ts-cli.mjs`.
//!
//!   cargo test --offline -p eess-ts-native --test cli_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, EESS_ROOT: see native/conformance/replay/runs.rs)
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
fn ts_cli_replayed() {
    let outcome = runs::replay(
        "eess-ts-cli",
        "cli",
        env!("CARGO_BIN_EXE_eess-ts-native"),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}
