//! A corpus a host loaded is held by ticket (finding 4313): the host keeps no text, model or tree of
//! it, and reads a document's parts when its code asks. A host's function the engine calls back runs
//! while the handle that judges is held, so it reads through another handle: the loaded corpora are
//! the process's, not a handle's.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::{request, scratch};

fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

fn read(engine: &Engine, ticket: u64, doc: usize, part: &str) -> Value {
    let r = request(
        "eess-md",
        "read",
        None,
        json!({ "ticket": ticket, "doc": doc, "part": part }),
    );
    said(&engine.judge(&r.to_string()))
}

#[test]
fn a_document_is_read_through_another_handle_while_one_judges() {
    let dir = scratch("loaded");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/a.md"), "# A\n\nreviewed\n").unwrap();
    std::fs::write(dir.join("docs/b.md"), "# B\n").unwrap();
    let (judging, reading) = (Engine::new(), Engine::new());
    let load = request(
        "eess-md",
        "load",
        Some(&dir),
        // `corpus({ cwd, roots, frozen })` as eess-md's host asks it (findings 5302 and 5618).
        json!({ "root": dir.to_string_lossy(), "fileIndex": ["docs/a.md", "docs/b.md"],
            "options": { "roots": ["docs/**"], "frozen": ["docs/b.md"] }, "texts": null }),
    );
    let loaded = said(&judging.judge(&load.to_string()));
    assert_eq!(loaded["ok"], true, "{loaded}");
    let ticket = loaded["ticket"].as_u64().unwrap();
    // The files may go once loaded: the engine holds what it read.
    std::fs::remove_dir_all(&dir).unwrap();
    let corpus = request(
        "eess-md",
        "corpus",
        None,
        json!({ "id": "c1", "ticket": ticket }),
    );
    assert_eq!(said(&judging.judge(&corpus.to_string()))["ok"], true);
    let rule = request(
        "eess-md",
        "judge",
        None,
        json!({ "kind": "rule", "unfiltered": true, "plan": { "chain": [
            { "name": "docs", "args": [{ "corpus": "c1" }] },
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are reviewed", "as": "predicate" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "be short", "as": "condition" }] },
            { "name": "rule", "args": [{ "id": "t/reviewed" }] },
        ] } }),
    );
    let order = ["docs/a.md", "docs/b.md"];
    let answer = judging.judge_with(&rule.to_string(), &mut |call: String| {
        let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
        // Each element's text, read through the other handle while this one judges.
        let texts: Vec<(String, String)> = call["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|rel| {
                let doc = order.iter().position(|o| *o == rel).unwrap();
                let text = read(&reading, ticket, doc, "text");
                (rel.to_string(), text["value"].as_str().unwrap().to_string())
            })
            .collect();
        Ok(match call["call"].as_str() {
            Some("test") => json!({ "values": texts.iter().map(|(_, t)| t.contains("reviewed")).collect::<Vec<_>>() }),
            _ => json!({ "violations": texts.iter().filter(|(_, t)| t.len() > 4).map(|(rel, t)| json!({
                "rule": call["context"]["rule"], "element": rel, "file": rel, "line": 1,
                "message": format!("{rel} is {} bytes", t.len()) })).collect::<Vec<_>>() }),
        }
        .to_string())
    });
    let judged = said(&answer);
    assert_eq!(judged["judged"], true, "{judged}");
    let findings = judged["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{judged}");
    assert_eq!(findings[0]["message"], "docs/a.md is 14 bytes", "{judged}");
    // Every part, on any handle; then the ticket given back, on any handle.
    let model = read(&reading, ticket, 0, "model");
    assert_eq!(model["value"]["sections"][0]["name"], "A", "{model}");
    assert_eq!(read(&judging, ticket, 1, "fm")["value"]["type"], "root");
    let release = request("eess-md", "release", None, json!({ "ticket": ticket }));
    assert_eq!(said(&reading.judge(&release.to_string()))["ok"], true);
    assert_eq!(read(&judging, ticket, 0, "text")["ok"], false);
    // The corpus made from it before is the handle's own, and stays.
    let again = said(&judging.judge(&rule.to_string()));
    assert_eq!(
        again["judged"], false,
        "a host function, and no host: {again}"
    );
    assert!(
        again["reason"]
            .as_str()
            .is_some_and(|r| !r.contains("no longer holds")),
        "{again}"
    );
}
