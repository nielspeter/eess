//! The syntax kinds `smells.duplicateBodies` fingerprints, rebuilt natively, against ts-morph's
//! `body.getDescendants()` as recorded in `native/conformance/cases/duplicate-bodies/body-kinds.json`
//! (`node proto/conformance/body-kinds-gap.mjs --record …`). Every body must come out identical,
//! kind by kind; none may be declined. The binary's `body-kinds <file>` (what body-kinds-gap.mjs
//! compares with) must answer the same for every recorded file, and a body this engine does not
//! rebuild is a row with no kinds and the reason.
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

/// Where this test stages: outside the checkout, in its own folder of the user's cache
/// (`conformance/replay/scratch.rs`, finding 6132).
fn stage_root() -> PathBuf {
    scratch::scratch(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

fn recorded() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/duplicate-bodies/body-kinds.json");
    let text = std::fs::read_to_string(&path).expect("the recorded kinds");
    serde_json::from_str(&text).expect("JSON")
}

/// `eess-ts-native body-kinds <file>` over this text, written under its own name in `folder`.
fn body_kinds(folder: &str, name: &str, text: &str) -> Value {
    let dir = stage_root().join(folder);
    std::fs::create_dir_all(&dir).expect("the folder");
    let file = dir.join(name);
    std::fs::write(&file, text).expect("the file");
    let out = Command::new(env!("CARGO_BIN_EXE_eess-ts-native"))
        .arg("body-kinds")
        .arg(&file)
        .output()
        .expect("the binary runs");
    assert!(
        out.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON rows")
}

#[test]
fn the_body_kinds_command_answers_every_recorded_file_as_ts_morph() {
    let mut bodies = 0;
    for file in recorded()["files"].as_array().expect("files") {
        let name = file["name"].as_str().expect("name");
        let rows = body_kinds(
            "body-kinds-command",
            name,
            file["text"].as_str().expect("text"),
        );
        // `[start, end, kinds, null]` per body, as recorded `[start, end, kinds]`
        let wanted: Vec<Value> = file["bodies"]
            .as_array()
            .expect("bodies")
            .iter()
            .map(|b| serde_json::json!([b[0], b[1], b[2], null]))
            .collect();
        assert_eq!(rows, Value::Array(wanted), "{name}");
        bodies += rows.as_array().map_or(0, Vec::len);
    }
    assert!(bodies > 0, "no body was compared");
}

#[test]
fn a_body_this_engine_does_not_rebuild_is_declined_by_its_reason() {
    let text = "export function f() {\n  namespace N { \"use strict\"; g() }\n  return 1\n}\n";
    let rows = body_kinds("body-kinds-decline", "namespace-directive.ts", text);
    assert_eq!(
        rows,
        serde_json::json!([[20, text.len() - 1, null, "a directive in a module block"]])
    );
}

#[test]
fn every_recorded_body_has_typescripts_kinds() {
    let recorded = recorded();
    let mut bodies = 0;
    for file in recorded["files"].as_array().expect("files") {
        let name = file["name"].as_str().expect("name");
        let source = file["text"].as_str().expect("text");
        let rebuilt = eess_ts_native::ts_kinds::file_bodies(name, source, None);
        let wanted = file["bodies"].as_array().expect("bodies");
        assert_eq!(rebuilt.len(), wanted.len(), "{name}: how many bodies");
        for (body, (span, kinds)) in wanted.iter().zip(&rebuilt) {
            let start = body[0].as_u64().expect("start") as u32;
            let end = body[1].as_u64().expect("end") as u32;
            assert_eq!(*span, (start, end), "{name}: the body's span");
            let kinds: Vec<&str> = match kinds {
                Ok(items) => items.iter().map(|item| item.0).collect(),
                Err(reason) => panic!("{name} {start}..{end} declined: {reason}"),
            };
            let expected: Vec<&str> = body[2]
                .as_array()
                .expect("kinds")
                .iter()
                .map(|k| k.as_str().expect("a kind"))
                .collect();
            if let Some(at) =
                (0..expected.len().max(kinds.len())).find(|&i| expected.get(i) != kinds.get(i))
            {
                panic!(
                    "{name} {start}..{end}: kind {at} is {:?}, ts-morph has {:?} (of {} and {})",
                    kinds.get(at),
                    expected.get(at),
                    kinds.len(),
                    expected.len()
                );
            }
            bodies += 1;
        }
    }
    assert!(bodies > 0, "no body was compared");
}
