//! The files eess-ts's calls about a node name (bug 0703): a handle keeps each file the host sends
//! by its realm, number and version, and what the engine reads of it, so a call names the file and
//! sends its text once; a handle that does not keep it (cleared, another handle, or one that let it
//! go under its bound) names it back (`heldMissing`), and the host sends it again.
use eess_seam::{Engine, HELD_FILES_AT_MOST};
use serde_json::{Value, json};

use crate::support::request;

const TEXT: &str =
    "export function f(a: number) {\n  if (a && a > 1) return 1\n  return a ?? 2\n}\n";

/// `fn(node)`, the node `f` (or the file, where `kind` is `SourceFile`) of file `id`, version 1,
/// its text sent where it is given.
fn call(function: &str, id: u64, kind: &str, text: Option<&str>) -> String {
    let end = if kind == "SourceFile" {
        text.unwrap_or(TEXT).len()
    } else {
        TEXT.trim_end().len()
    };
    let mut node = json!({ "file": format!("/m/{id}.ts"), "held": { "realm": "r", "id": id, "version": 1 },
        "kind": kind, "start": 0, "end": end });
    if let Some(text) = text {
        node["text"] = json!(text);
    }
    let cwd = std::env::temp_dir();
    request(
        "eess-ts",
        "call",
        Some(&cwd),
        json!({ "function": function, "args": [{ "$node": node }] }),
    )
    .to_string()
}

/// The answer's line.
fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

fn missing(id: u64) -> Value {
    json!({ "heldMissing": [{ "realm": "r", "id": id, "version": 1 }] })
}

#[test]
fn a_file_sent_once_is_named_after_and_sent_again_where_it_is_not_kept() {
    let engine = Engine::new();
    let named = call("getElementName", 1, "FunctionDeclaration", None);
    assert_eq!(said(&engine.judge(&named)), missing(1), "never sent");
    let sent = call("getElementName", 1, "FunctionDeclaration", Some(TEXT));
    assert_eq!(said(&engine.judge(&sent)), json!({ "value": "f" }));
    assert_eq!(said(&engine.judge(&named)), json!({ "value": "f" }));
    let lines = call("linesOfCode", 1, "FunctionDeclaration", None);
    assert_eq!(said(&engine.judge(&lines)), json!({ "value": 4 }));
    // Another handle keeps its own files.
    assert_eq!(said(&Engine::new().judge(&named)), missing(1));
    // A handle cleared keeps none.
    engine.clear().unwrap();
    assert_eq!(said(&engine.judge(&named)), missing(1));
    assert_eq!(said(&engine.judge(&sent)), json!({ "value": "f" }));
}

#[test]
fn a_handle_lets_the_earliest_files_go_past_its_bound_and_is_sent_them_again() {
    let engine = Engine::new();
    // Comment lines: each file's facts are read quickly, and it weighs its text's bytes many times.
    let text = "// a line of a file that weighs\n".repeat(3_200);
    let weight = eess_ts_native::called::weight_of("/m/1.ts".len(), text.len());
    let files = HELD_FILES_AT_MOST / weight + 2;
    let lines = |id: u64, text: Option<&str>| call("linesOfCode", id, "SourceFile", text);
    for id in 1..=files as u64 {
        assert_eq!(
            said(&engine.judge(&lines(id, Some(&text)))),
            json!({ "value": 0 })
        );
    }
    assert_eq!(said(&engine.judge(&lines(1, None))), missing(1), "let go");
    let last = files as u64;
    assert_eq!(
        said(&engine.judge(&lines(last, None))),
        json!({ "value": 0 }),
        "kept"
    );
    assert_eq!(
        said(&engine.judge(&lines(1, Some(&text)))),
        json!({ "value": 0 }),
        "sent again"
    );
    assert_eq!(said(&engine.judge(&lines(1, None))), json!({ "value": 0 }));
}
