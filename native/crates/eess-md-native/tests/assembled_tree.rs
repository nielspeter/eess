//! The corpus gate on the two trees it ships against: stock eess 8595143 and the stripped tree
//! `proto/host-glue/assemble.sh` builds from it (the committed full patch over stock). eess's
//! `check:corpus` passes on both: stock's is the recorded baseline of the gate mutations
//! (`native/conformance/cases/gates/corpus.json`), the stripped tree's is one of the gates of its
//! `validate`. The two differ in the pin of `work/fold-audit-2026-08-19.md` in
//! `scripts/lib/record-mention.mjs` (the 5207 patch edited the record and re-pinned it): a port
//! with either pin compiled in fails on the other tree (finding 6123), so the port reads the pins
//! from the tree as the gate imports them. A module it cannot read as data is declined by name.
//!
//! Needs the stock clone (`EESS_ROOT`, default `eess-main/` of this repository) at 8595143.
#![expect(
    clippy::expect_used,
    reason = "an integration test: what it cannot set up stops it"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const STOCK: &str = "8595143";

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Stock eess's tracked files at 8595143 in a fresh folder, with the full patch on top when
/// `stripped`. Where there is no full patch, this repository is eess itself (the crates moved into
/// eess's `native/`, finding 6131), and the stripped tree is its own: its HEAD, whole (its ADRs cite
/// files under `native/`).
fn stage(name: &str, stripped: bool) -> PathBuf {
    let root = repo_root();
    let eess =
        std::env::var_os("EESS_ROOT").map_or_else(|| root.join("native/eess-stock"), PathBuf::from);
    let patch = root.join("proto/host-glue/eess-8595143-stripped-full.patch");
    let own = stripped && !patch.is_file();
    let dir = scratch::scratch(&root).join(format!("assembled-tree-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let mut archive = Command::new("git")
        .arg("-C")
        .arg(if own { &root } else { &eess })
        .args(["archive", "--format=tar"])
        .arg(if own { "HEAD" } else { STOCK })
        .stdout(Stdio::piped())
        .spawn()
        .expect("git archive runs");
    let tar = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(&dir)
        .stdin(archive.stdout.take().expect("git archive's stdout"))
        .status()
        .expect("tar runs");
    assert!(
        archive.wait().expect("git archive ends").success() && tar.success(),
        "cannot stage eess at {STOCK} from {}",
        eess.display()
    );
    if stripped && !own {
        // Its own repository, so `git apply` reads the patch's paths from this folder (the folder
        // is inside this repository's ignored target folder).
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .expect("git runs");
            assert!(
                out.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        git(&["init", "-q"]);
        git(&["apply", patch.to_str().expect("a UTF-8 path")]);
    }
    dir
}

fn gate(root: &Path, format: Option<&str>) -> (Option<i32>, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_eess-md-native"));
    command.arg("corpus").arg(root);
    if let Some(format) = format {
        command.args(["--format", format]);
    }
    let out = command.output().expect("the binary runs");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// eess's verdict on a pass: with `--format json` exit 0 and nothing on stdout or stderr (the
/// recorded baseline), and on the terminal exit 0 with every left-out record as pinned.
fn passes(root: &Path) {
    let (code, stdout, stderr) = gate(root, Some("json"));
    let ids: Vec<String> = serde_json::from_str::<serde_json::Value>(&stdout)
        .ok()
        .and_then(|report| report["violations"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|v| v["ruleId"].as_str().unwrap_or("?").to_string())
        .collect();
    assert!(ids.is_empty(), "findings the gate does not make: {ids:?}");
    assert_eq!((code, stdout.as_str(), stderr.as_str()), (Some(0), "", ""));
    let (code, _, stderr) = gate(root, None);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("fold-era records left out (8 documents, 8 as pinned)"),
        "{stderr}"
    );
}

#[test]
fn the_stock_and_the_stripped_tree_pass_as_check_corpus_passes_them() {
    let stock = stage("stock", false);
    passes(&stock);
    let _ = std::fs::remove_dir_all(&stock);

    let stripped = stage("stripped", true);
    passes(&stripped);

    // The pins are the tree's: a module this port cannot read as data is declined by name, exit 2.
    let module = stripped.join("scripts/lib/record-mention.mjs");
    let text = std::fs::read_to_string(&module).expect("the module");
    let spread = text.replacen(
        "export const LEFT_OUT = [",
        "export const LEFT_OUT = [...[],",
        1,
    );
    assert_ne!(spread, text, "the module's `LEFT_OUT` line moved");
    std::fs::write(&module, spread).expect("the module written");
    let (code, _, stderr) = gate(&stripped, Some("json"));
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("cannot read scripts/lib/record-mention.mjs as data: "),
        "not declined by name: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&stripped);
}
