//! The rule-id registry (`src/rule_ids.rs`) is the only place a `corpus/…` or `ledger/…` id is
//! spelled: an emit site that writes its id as a literal would emit an id `--rule-ids` does not list,
//! and the non-vacuity audit would never ask for a fixture for it. This reds on any such literal.
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::path::Path;

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_gate_id_comes_from_the_registry() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 10, "read {} source files", files.len());
    let mut found = Vec::new();
    for file in &files {
        if file.ends_with("rule_ids.rs") {
            continue;
        }
        let text = std::fs::read_to_string(file).expect("read");
        for (n, line) in text.lines().enumerate() {
            for quote in ["\"corpus/", "\"ledger/"] {
                if line.contains(quote) {
                    found.push(format!(
                        "{}:{}: {}",
                        file.strip_prefix(&src).unwrap().display(),
                        n + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a gate id written outside src/rule_ids.rs:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_registry_is_not_empty_and_has_no_duplicate() {
    use eess_md_native::rule_ids::{corpus, ledger};
    for (prefix, all) in [("corpus/", corpus::ALL), ("ledger/", ledger::ALL)] {
        assert!(!all.is_empty(), "{prefix}: no id");
        let mut seen = std::collections::HashSet::new();
        for id in all {
            assert!(id.starts_with(prefix), "{id} is not a {prefix} id");
            assert!(seen.insert(*id), "{id} twice");
        }
    }
}
