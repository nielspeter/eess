//! A panic faults its handle and nothing else (ADR-025 clause 15, finding 6077): the handle that
//! faulted refuses every later request, while another handle, made before or after it, on this
//! thread or another, judges as a fresh one does. And finding 6077's document, which panicked the
//! Markdown parser, is judged.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::{blank, md_requests, request};

/// An ordered step whose code fence is never closed, then a bullet at a lower indent (finding 6077).
const UNCLOSED: &str = "1. Run:\n   ```sh\n   npm test\n- see `missing.ts:1`\n";

/// `pointers(corpus).that().areLive().should().resolve()` over a text corpus of `docs/a.md`.
fn pointer_requests(id: &str, text: &str) -> Vec<Value> {
    vec![
        request(
            "eess-md",
            "corpus",
            None,
            json!({ "id": id, "root": format!("/__eess_text_corpus__/{id}"), "documents": [["docs/a.md", false, text]],
                "fileIndex": ["docs/a.md"], "roots": ["docs/**"], "ignore": [], "texts": { "docs/a.md": text } }),
        ),
        request(
            "eess-md",
            "judge",
            None,
            json!({ "kind": "rule", "plan": { "chain": [
                { "name": "pointers", "args": [{ "corpus": id }] }, { "name": "that", "args": [] },
                { "name": "areLive", "args": [] }, { "name": "should", "args": [] },
                { "name": "resolve", "args": [] }, { "name": "rule", "args": [{ "id": "t/pointers" }] },
            ] } }),
        ),
    ]
}

fn answers(engine: &Engine, requests: &[Value]) -> Vec<String> {
    requests
        .iter()
        .map(|r| blank(&engine.judge(&r.to_string())))
        .collect()
}

#[test]
fn a_fence_left_open_in_an_ordered_item_before_a_bullet_is_judged() {
    let work = md_requests("faulted-fresh");
    let fresh = answers(&Engine::new(), &work);
    let unclosed = answers(&Engine::new(), &pointer_requests("faulted-6077", UNCLOSED));
    // Whatever that handle answered, the next one judges as a fresh one does.
    assert_eq!(answers(&Engine::new(), &work), fresh);
    for answer in &unclosed {
        assert!(answer.starts_with(r#"{"stdout""#), "judged: {answer}");
    }
    // Stock eess reads the bullet as inside the fence (eess bug 0289), so the rule examines no
    // pointer: its one finding says so (`cases/host/eess-md.json` holds stock's whole answer).
    assert!(
        unclosed[1].contains("examined zero units"),
        "{}",
        unclosed[1]
    );
}

#[test]
fn a_panic_faults_its_handle_and_no_other() {
    let work = md_requests("faulted-other");
    let before = Engine::new();
    let fresh = answers(&before, &work);
    let faulted = Engine::new();
    let panic = json!({ "version": "eess-plan/1", "dialect": "eess-seam", "op": "panic" });
    let said: Value = serde_json::from_str(&faulted.judge(&panic.to_string())).unwrap();
    assert_eq!(said["fault"], "panic", "{said}");
    // The handle that faulted refuses every later request until it is dropped …
    for answer in answers(&faulted, &work) {
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["fault"], "earlier-panic", "{answer}");
    }
    // … and every other handle judges as before: one made before the panic, one made after it on
    // this thread, and one on another thread.
    assert_eq!(answers(&before, &work), fresh);
    assert_eq!(answers(&Engine::new(), &work), fresh);
    let elsewhere = std::thread::scope(|s| s.spawn(|| answers(&Engine::new(), &work)).join());
    assert_eq!(elsewhere.unwrap(), fresh);
}
