//! What `harness/run-all.sh mermaid` compares, replayed from recorded cases with no Node
//! (`native/conformance/cases/mermaid/*.json`, schema `eess-run-cases/1`): the diagram model on the
//! repository's diagrams, the package's fixtures and the adversarial texts (`model`); every builder,
//! the clean gate, the 48 mutations of the gate and the CLI's own surface (`cli`: the real CLI's
//! stdout, stderr with the elapsed time blanked, and exit code). `fromDiagram()`'s cases
//! (`bridge.json`) are retired with it: the native release removed it (finding 6075,
//! `cases/removed-api.json`). The built binary runs each case. Re-record with
//! `node proto/conformance/record/mermaid.mjs` when eess changes.
//!
//!   cargo test --offline -p eess-mermaid-native --test mermaid_runs -- --nocapture
//!   (RUNS_BIN, RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE: see native/conformance/replay/runs.rs)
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

fn check(name: &str) {
    let outcome = runs::replay(
        "mermaid",
        name,
        env!("CARGO_BIN_EXE_eess-mermaid-native"),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}

#[test]
fn mermaid_model_replayed() {
    check("model");
}

#[test]
fn mermaid_cli_replayed() {
    check("cli");
}
