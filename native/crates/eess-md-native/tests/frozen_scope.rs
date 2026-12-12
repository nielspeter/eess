//! The corpus gate's refusal of a `frozen` glob that names no terminal folder carries its rule id,
//! `corpus/frozen-scope` (eess bug 0675, finding 0801): on the terminal the id before the refusal's
//! text, with `--format json` a finding under that id on stdout; exit 1 both ways. The glob is
//! appended by the gate's own sabotage switch, as eess's non-vacuity row appends it to the script.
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

fn gate(format: Option<&str>) -> (Option<i32>, String, String) {
    let root = stage_root().join(format!("frozen-scope-{}", std::process::id()));
    std::fs::create_dir_all(root.join("work")).expect("a folder");
    std::fs::write(root.join("work/a.md"), "# A\n").expect("a file");
    let mut command = Command::new(env!("CARGO_BIN_EXE_eess-md-native"));
    command
        .args(["corpus", "--sabotage", "frozen:widen-frozen=work/**"])
        .arg(&root);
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

#[test]
fn an_over_broad_freeze_is_refused_under_its_rule_id() {
    let (code, _, stderr) = gate(None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains(
            "corpus/frozen-scope: check:corpus: work/** in `frozen` does not name a terminal folder"
        ),
        "{stderr}"
    );
    let (code, stdout, stderr) = gate(Some("json"));
    assert_eq!(code, Some(1), "{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("a JSON report");
    let found = report["violations"].as_array().expect("violations");
    assert_eq!(found.len(), 1, "{stdout}");
    assert_eq!(found[0]["ruleId"], "corpus/frozen-scope");
    assert_eq!(found[0]["element"], "work/**");
    assert!(
        found[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("does not name a terminal folder")),
        "{stdout}"
    );
}
