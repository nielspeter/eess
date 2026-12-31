//! An eess-md rule whose request says itself what its plan's corpora are (`corpora`), and is answered
//! what the kernel's `terminal` takes (`context`): plan 0686, task 82. No verdict hangs on what a
//! handle was told before, on which process counted the ticket, or on what a host makes of the answer.
use std::sync::{Mutex, MutexGuard, PoisonError};

use eess_seam::{Declined, Engine};
use serde_json::{Value, json};

use crate::support::request;

/// The store of loaded corpora is the process's: a test that counts it, or that asks for a ticket it
/// gave back, runs alone among these.
static STORE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn answered(engine: &Engine, r: &Value) -> Value {
    serde_json::from_str(&engine.judge(&r.to_string())).unwrap()
}

pub(crate) fn said(engine: &Engine, r: &Value) -> Value {
    let answer = answered(engine, r);
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

/// A text corpus of one document, loaded: what a request names it by.
pub(crate) fn loaded(engine: &Engine, root: &str, text: &str) -> Value {
    let body = json!({ "root": root, "options": {}, "texts": { "a.md": text } });
    let answer = said(
        engine,
        &request("eess-md", "load", Some("/".as_ref()), body),
    );
    assert_eq!(answer["ok"], true, "{answer}");
    json!({ "ticket": answer["ticket"], "key": answer["key"] })
}

fn release(engine: &Engine, named: &Value) {
    let body = json!({ "ticket": named["ticket"] });
    said(engine, &request("eess-md", "release", None, body));
}

/// Every link of `c0` resolves, and what `more` writes after it.
fn links(corpora: &Value, more: &[Value]) -> Value {
    let mut chain = vec![
        json!({ "name": "links", "args": [{ "corpus": "c0" }] }),
        json!({ "name": "should", "args": [] }),
        json!({ "name": "resolve", "args": [] }),
    ];
    chain.extend(more.iter().cloned());
    let body =
        json!({ "kind": "rule", "context": true, "corpora": corpora, "plan": { "chain": chain } });
    request("eess-md", "judge", None, body)
}

fn elements(said: &Value) -> Vec<&str> {
    let list = said["receipt"]["violations"].as_array().unwrap();
    list.iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect()
}

#[test]
fn a_name_is_what_its_request_says_whatever_handle_answers() {
    let _alone = alone();
    let (one, two) = (Engine::new(), Engine::new());
    let broken = loaded(&one, "/named-1", "# A\n\n[b](missing.md)\n");
    let whole = loaded(&two, "/named-2", "# A\n\n[a](a.md)\n");
    // Each handle is asked of both, under one name, in turn: neither answers by what it was asked last.
    for engine in [&one, &two, &one, &two] {
        let found = said(engine, &links(&json!({ "c0": broken }), &[]));
        assert_eq!(elements(&found).len(), 1, "{found}");
        let found = said(engine, &links(&json!({ "c0": whole }), &[]));
        assert_eq!(elements(&found), Vec::<&str>::new(), "{found}");
        assert_eq!(found["receipt"]["evidence"]["examined"], 1, "{found}");
    }
    // A corpus handed over under that name is not what the request names either.
    let body = json!({ "id": "c0", "ticket": whole["ticket"] });
    assert_eq!(
        said(&one, &request("eess-md", "corpus", None, body))["ok"],
        true
    );
    let found = said(&one, &links(&json!({ "c0": broken }), &[]));
    assert_eq!(elements(&found).len(), 1, "{found}");
    release(&one, &broken);
    release(&one, &whole);
}

#[test]
fn a_corpus_that_is_not_there_is_refused_by_name() {
    let _alone = alone();
    let engine = Engine::new();
    let mine = loaded(&engine, "/named-3", "# A\n\n[a](a.md)\n");
    let refused = |corpora: Value, by: Declined, words: &str| {
        let answer = answered(&engine, &links(&corpora, &[]));
        assert_eq!(answer["declined"], by.code(), "{answer}");
        let detail = answer["detail"].as_str().unwrap();
        assert!(detail.contains(words), "{detail}");
    };
    // Another process's ticket is one this process counted too, for another corpus.
    refused(
        json!({ "c0": { "ticket": mine["ticket"], "key": "of-another" } }),
        Declined::CorpusOfAnotherProcess,
        "the corpus `c0` is another one here",
    );
    refused(
        json!({ "c0": { "ticket": 1_000_000, "key": mine["key"] } }),
        Declined::CorpusReleased,
        "the corpus `c0` is not held here",
    );
    // A host that says too little is not believed for the rest.
    for corpora in [
        json!({ "c0": { "ticket": mine["ticket"] } }),
        json!({ "c0": { "key": mine["key"] } }),
        json!({ "c0": mine["ticket"] }),
    ] {
        refused(
            corpora,
            Declined::OperationNotRead,
            "the ticket and the key",
        );
    }
    refused(
        json!({}),
        Declined::OperationNotRead,
        "names the corpus `c0`",
    );
    refused(
        json!({ "c1": mine }),
        Declined::OperationNotRead,
        "names the corpus `c0`",
    );
    refused(json!(null), Declined::OperationNotRead, "not an object");
    // Judged, then given back, to another handle: gone here too.
    said(&engine, &links(&json!({ "c0": mine }), &[]));
    release(&Engine::new(), &mine);
    refused(
        json!({ "c0": mine }),
        Declined::CorpusReleased,
        "the corpus `c0` is not held here",
    );
}

/// The receipt and the rule go to the kernel's `terminal` as they were answered.
#[test]
fn what_the_judge_answers_is_what_the_terminal_reads() {
    let _alone = alone();
    let engine = Engine::new();
    let text = "# A\n\n[b](one.md) [c](two.md) [d](three.md)\n";
    let corpus = json!({ "c0": loaded(&engine, "/named-4", text) });
    let told = |more: &[Value]| {
        let judged = said(&engine, &links(&corpus, more));
        assert!(judged.get("findings").is_none(), "{judged}");
        let mut body = json!({ "terminal": "violations", "receipt": judged["receipt"], "rule": judged["rule"] });
        let registry = json!({ "roots": [["/named-4", [["a.md", text]]]] });
        body["registry"] = registry;
        let kept = said(
            &engine,
            &request("eess", "terminal", Some("/".as_ref()), body),
        );
        (judged, kept)
    };
    let meta = json!({ "name": "rule", "args": [{ "id": "t/links", "because": "a reader follows them", "suggestion": "fix it", "docs": "d.md" }] });
    let (judged, kept) = told(std::slice::from_ref(&meta));
    assert_eq!(judged["rule"]["id"], "t/links", "{judged}");
    assert_eq!(judged["rule"]["reason"], "a reader follows them");
    assert_eq!(judged["rule"]["suggestion"], "fix it");
    assert_eq!(judged["rule"]["docs"], "d.md");
    assert_eq!(kept["result"]["violations"][0]["at"], 0, "{kept}");
    assert_eq!(kept["result"]["violations"][0]["to"], 3, "{kept}");
    assert_eq!(kept["result"]["evidence"]["examined"], 3, "{kept}");
    // One is excluded by its words and one by a pattern: the reader's exclusions are the terminal's.
    let excluded = json!({ "name": "excluding", "args": ["a.md → one.md", { "regex": "THREE", "flags": "i" }] });
    let (judged, kept) = told(&[meta.clone(), excluded]);
    assert_eq!(elements(&judged).len(), 3, "before the filters: {judged}");
    let left = &kept["result"]["violations"];
    assert_eq!(
        (left.as_array().unwrap().len(), &left[0]["at"]),
        (1, &json!(1)),
        "{kept}"
    );
    // A rule with no id is known by its sentence.
    let (judged, _) = told(&[]);
    assert_eq!(
        judged["rule"]["describe"], judged["receipt"]["violations"][0]["rule"],
        "{judged}"
    );
    assert!(judged["rule"].get("id").is_none(), "{judged}");
    // What the reader refuses reaches no terminal: no receipt, no rule.
    let refused =
        json!({ "name": "rule", "args": [{ "id": "t/links", "imperative": "Mend the link" }] });
    let judged = said(&engine, &links(&corpus, &[refused]));
    assert_eq!(judged["judged"], false, "{judged}");
    assert!(
        judged.get("receipt").is_none() && judged.get("rule").is_none(),
        "{judged}"
    );
    release(&engine, &corpus["c0"]);
}

/// A rule that examined nothing says so in the receipt, and the finding is one no exclusion takes.
#[test]
fn a_finding_no_filter_takes_is_one_still_at_the_terminal() {
    let _alone = alone();
    let engine = Engine::new();
    let corpus = json!({ "c0": loaded(&engine, "/named-5", "# No link\n") });
    let every = json!({ "name": "excluding", "args": [{ "regex": ".", "flags": "" }] });
    let judged = said(&engine, &links(&corpus, &[every]));
    let evidence = &judged["receipt"]["evidence"];
    assert_eq!(evidence["examined"], 0, "{judged}");
    assert_eq!(evidence["looked"][0]["of"], 0, "{judged}");
    assert!(evidence.get("declaredEmpty").is_none(), "{judged}");
    assert_eq!(
        judged["receipt"]["violations"][0]["bypassFilters"], true,
        "{judged}"
    );
    let body = json!({ "terminal": "check", "receipt": judged["receipt"], "rule": judged["rule"] });
    let kept = said(
        &engine,
        &request("eess", "terminal", Some("/".as_ref()), body),
    );
    assert_eq!(kept["threw"]["violations"][0]["at"], 0, "{kept}");
    release(&engine, &corpus["c0"]);
}
