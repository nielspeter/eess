//! A cleared cache makes the next load parse again (finding 4882), as eess-md's parse memo forgets
//! every text on `clearRegisteredCaches`: a corpus loaded after `forget()` shares no parse with one
//! loaded before, while the one loaded before is still held for its host. One test in its own
//! program, since the parse count and the store are the process's.
use std::collections::HashMap;
use std::sync::Arc;

use eess_md_native::cmd::loaded::{forget, load, loaded, prose, release};
use eess_md_native::link_rule::document_parses;
use serde_json::{Value, json};

fn corpus(text: &str) -> Value {
    json!({ "op": "load", "root": null, "options": {}, "texts": { "f.md": text } })
}

/// A load on a link that keeps nothing (as after a handle's `clear()`): its ticket, and the texts
/// it parsed.
fn loaded_now(text: &str) -> (Option<u64>, u64) {
    let before = document_parses();
    let answer = load(
        &corpus(text),
        &eess_kernel::Invocation::default(),
        &mut HashMap::new(),
    );
    (answer["ticket"].as_u64(), document_parses() - before)
}

#[test]
fn a_cleared_cache_makes_the_next_load_parse_again() {
    let text = "# F\n\n```\ncode\n```\n";
    let (first, parsed) = loaded_now(text);
    let first = first.unwrap();
    assert_eq!(parsed, 1);
    let (again, parsed) = loaded_now(text);
    let again = again.unwrap();
    assert_eq!(parsed, 0, "the held corpus is shared");
    assert!(Arc::ptr_eq(
        &loaded(first).unwrap(),
        &loaded(again).unwrap()
    ));

    forget();
    let (after, parsed) = loaded_now(text);
    let after = after.unwrap();
    assert_eq!(parsed, 1, "nothing loaded before is shared");
    assert!(!Arc::ptr_eq(
        &loaded(first).unwrap(),
        &loaded(after).unwrap()
    ));
    assert!(loaded(first).is_some(), "a corpus its host holds stays");

    // `prose` reads the parse of this generation's corpus.
    let before = document_parses();
    let p = prose(
        &json!({ "op": "prose", "text": text, "want": "closed-fences" }),
        &mut HashMap::new(),
    );
    assert_eq!(p["value"], "# F\n\n\n\n\n");
    assert_eq!(document_parses() - before, 0);

    for t in [first, again, after] {
        release(&json!({ "ticket": t }));
    }
}
