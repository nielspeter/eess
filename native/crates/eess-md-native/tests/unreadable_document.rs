//! A document the gate's walk found and cannot read fails the gate loudly, by its path and cause,
//! as eess's `readFileSync` throws and the gate exits 1; it is never judged as an empty text
//! (finding 4987). Needs a file its owner cannot read: skipped when it can be read all the same
//! (a run as root).
#![expect(
    clippy::expect_used,
    reason = "an integration test: what it cannot set up stops it"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

/// A repository in the test's stage, its `files` written, `locked` unreadable.
fn repository(name: &str, files: &[(&str, &str)], locked: &str) -> Option<PathBuf> {
    let root = stage_root().join(format!("unreadable-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (rel, text) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("a file in a folder")).expect("a folder");
        fs::write(&path, text).expect("a file");
    }
    let path = root.join(locked);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).expect("permissions");
    if fs::read(&path).is_ok() {
        // Root reads it all the same: nothing to prove here.
        unlock(&root, locked);
        return None;
    }
    Some(root)
}

fn unlock(root: &Path, locked: &str) {
    let _ = fs::set_permissions(root.join(locked), fs::Permissions::from_mode(0o644));
    let _ = fs::remove_dir_all(root);
}

fn gate(command: &str, root: &Path) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_eess-md-native"))
        .arg(command)
        .arg(root)
        .output()
        .expect("the binary runs");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_corpus_gate_fails_on_a_document_it_cannot_read() {
    let files = [
        ("work/a.md", "# A\n"),
        ("adr/a.md", "# A\n"),
        ("docs/a.md", "# A\n"),
    ];
    let Some(root) = repository("corpus", &files, "docs/a.md") else {
        return;
    };
    let (code, stderr) = gate("corpus", &root);
    unlock(&root, "docs/a.md");
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("docs/a.md: Permission denied"), "{stderr}");
}

#[test]
fn the_ledger_gate_fails_on_a_document_it_cannot_read() {
    let lanes = "export const LANES = [{ name: 'bugs', roots: ['work/bugs/**'], doneFolders: ['closed'], boardFiles: [], states: ['Open', 'Fixed'], terminalStates: ['Fixed'] }]\nexport const UNLANED = []\n";
    let files = [
        ("scripts/lib/ledger-lanes.mjs", lanes),
        ("work/bugs/001-a.md", "# 001 A\n\n**State:** Open\n"),
        ("work/bugs/002-b.md", "# 002 B\n\n**State:** Open\n"),
    ];
    let Some(root) = repository("ledger", &files, "work/bugs/002-b.md") else {
        return;
    };
    let (code, stderr) = gate("ledger", &root);
    unlock(&root, "work/bugs/002-b.md");
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("work/bugs/002-b.md: Permission denied"),
        "{stderr}"
    );
}
