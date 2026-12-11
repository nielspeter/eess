//! Bug 0547's claim, natively (finding 4694): a document text is parsed once per process, however
//! many corpora hold it, and a bare read of the same text (eess-md's `findState` reading a text it
//! is handed) parses no document again; clearing a handle's caches forgets every text it kept.
//! Counted by the engine's own count of document parses, so this target runs alone in its process:
//! no other test parses meanwhile.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use eess_seam::Engine;
use serde_json::{Value, json};

/// A request of eess-md over the seam, in the system's temporary folder.
fn request(op: &str, body: Value) -> String {
    let mut r = json!({ "version": "eess-plan/1", "dialect": "eess-md", "op": op,
        "cwd": std::env::temp_dir().to_string_lossy() });
    if let Value::Object(fields) = body {
        for (k, v) in fields {
            r[k] = v;
        }
    }
    r.to_string()
}

/// What eess-md answered (its stdout's JSON line).
fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

/// `corpusFromText(texts)`: the texts loaded under a ticket.
fn load(engine: &Engine, texts: &[(&str, &str)]) -> u64 {
    let by_path: serde_json::Map<String, Value> = texts
        .iter()
        .map(|(p, t)| ((*p).to_string(), json!(t)))
        .collect();
    // As eess-md's host asks it (finding 5302): the engine names the root and chooses the
    // documents (finding 5618).
    let loaded = said(&engine.judge(&request(
        "load",
        json!({ "root": null, "fileIndex": null, "options": { "roots": ["**/*.md"] },
            "texts": by_path }),
    )));
    assert_eq!(loaded["ok"], true, "{loaded}");
    loaded["ticket"].as_u64().unwrap()
}

fn release(engine: &Engine, ticket: u64) {
    said(&engine.judge(&request("release", json!({ "ticket": ticket }))));
}

fn parses() -> u64 {
    eess_md_native::link_rule::document_parses()
}

#[test]
fn a_text_is_parsed_once_per_process_and_forgotten_when_the_caches_are_cleared() {
    let engine = Engine::new();
    // Two corpora and a `findState` read over one text: one parse.
    let text = "# Plan 1\n\n- **State:** Done\n\n- [x] a\n";
    let before = parses();
    let one = load(&engine, &[("a.md", text)]);
    assert_eq!(parses() - before, 1);
    let two = load(&engine, &[("b.md", text), ("c.md", text)]);
    let tree = said(&engine.judge(&request("read", json!({ "text": text, "part": "fm" }))));
    assert_eq!(tree["value"]["children"][0]["type"], "heading", "{tree}");
    assert_eq!(parses() - before, 1);
    release(&engine, one);
    release(&engine, two);

    // Clearing the caches forgets every text: the same text is parsed again.
    let text = "# Cleared\n";
    let first = load(&engine, &[("a.md", text)]);
    release(&engine, first);
    let before = parses();
    let again = load(&engine, &[("a.md", text)]);
    assert_eq!(
        parses() - before,
        0,
        "a text the handle keeps is not parsed again"
    );
    release(&engine, again);
    engine.clear().unwrap();
    let cleared = load(&engine, &[("a.md", text)]);
    assert_eq!(
        parses() - before,
        1,
        "a cleared handle parses the text again"
    );
    release(&engine, cleared);
}
