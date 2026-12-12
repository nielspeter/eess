//! The corpus gate's two other refusals to start carry their rule ids, as `corpus/frozen-scope`'s
//! does (eess bug 0675, finding 6117): a root in `ROOTS` classified as neither site nor repo-native
//! (`corpus/unclassified-root`), and a site profile that resolves directories
//! (`corpus/site-resolves-directories`). On the terminal the id before the refusal's text, with
//! `--format json` a finding under that id on stdout; exit 1 both ways. Each is reached by the gate's
//! own sabotage switch, as eess's non-vacuity rows reach it by editing a copy of the script.
#![expect(
    clippy::expect_used,
    reason = "an integration test: what it cannot set up stops it"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

fn gate(name: &str, sabotage: &str, format: Option<&str>) -> (Option<i32>, String, String) {
    let root = stage_root().join(format!("start-up-{name}-{}", std::process::id()));
    // A document in each root and under each frozen glob that must mark one, so the corpus is read
    // as far as the site profile's check (an empty root or frozen glob refuses first).
    for doc in [
        "work/a.md",
        "adr/a.md",
        "docs/a.md",
        "work/completed/a.md",
        "work/fixed/a.md",
        "work/spikes/a.md",
    ] {
        let path = root.join(doc);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, "# A\n").expect("a file");
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_eess-md-native"));
    command.args(["corpus", "--sabotage", sabotage]).arg(&root);
    if let Some(format) = format {
        command.args(["--format", format]);
    }
    let out = command.output().expect("the binary runs");
    let _ = std::fs::remove_dir_all(&root);
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The refusal on the terminal and as `--format json`'s one finding.
fn refused_under(name: &str, sabotage: &str, rule_id: &str, element: &str, text: &str) {
    let (code, _, stderr) = gate(name, sabotage, None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains(&format!("{rule_id}: {text}")), "{stderr}");
    let (code, stdout, stderr) = gate(name, sabotage, Some("json"));
    assert_eq!(code, Some(1), "{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("a JSON report");
    let found = report["violations"].as_array().expect("violations");
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["ruleId"], rule_id);
    assert_eq!(found[0]["element"], element);
    assert_eq!(found[0]["file"], "scripts/check-corpus.mjs");
    // Unsuppressable (`bypassFilters`), which the JSON report writes as its kind.
    assert_eq!(found[0]["kind"], "configuration");
    assert!(
        found[0]["message"]
            .as_str()
            .is_some_and(|m| m.starts_with(text)),
        "{stdout}"
    );
}

#[test]
fn an_unclassified_root_is_refused_under_its_rule_id() {
    refused_under(
        "unclassified",
        "roots:add-root=mystery/**",
        "corpus/unclassified-root",
        "mystery/",
        "check:corpus: mystery/ in ROOTS but not classified as site or repo-native",
    );
}

#[test]
fn a_site_that_resolves_directories_is_refused_under_its_rule_id() {
    refused_under(
        "site-opts",
        "site-opts:resolve-directories",
        "corpus/site-resolves-directories",
        "SITE_OPTS.resolveDirectories",
        "check:corpus: SITE_OPTS.resolveDirectories is true",
    );
}
