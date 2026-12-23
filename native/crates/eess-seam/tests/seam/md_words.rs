//! What eess-md's engine says of a rule, of a step as it is written, of a preset and of a corpus is
//! said in the words of the host its request names (`host`; plan 0686, tasks 82 and 114). Without
//! one it says what it said before a second host wrote rules, which the recorded cases hold.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::{loaded, said};
use crate::support::request;

/// Python, as eess-md's builder says it, with the names these sentences hold.
fn python() -> Value {
    json!({
        "language": "python",
        "comment": "<!--",
        "spelling": {
            "agreeWithFolder": "agree_with_folder", "agreeWithPath": "agree_with_path", "anchorRule": "anchor_rule",
            "areInternal": "are_internal", "expectEmpty": "expect_empty", "expectEmptyRoots": "expect_empty_roots",
            "haveField": "have_field", "haveNameMatching": "have_name_matching", "honestyAtClose": "honesty_at_close",
            "inDocuments": "in_documents", "resolveDirectories": "resolve_directories", "taskItems": "task_items",
            "terminalStates": "terminal_states",
        }
    })
}

const TEXT: &str = "# A\n\n**Status:** Open\n\n[a](a.md#nowhere)\n[dir](sub/)\n\n- [-] two\n";

/// The request that asks `kind` of `chain`, over the corpus `c0` of `corpora`, as `host` writes it.
fn asked(kind: &str, corpora: &Value, chain: &Value, host: Option<&Value>) -> Value {
    let mut body = json!({ "kind": kind, "corpora": corpora, "plan": { "chain": chain } });
    if let (Some(host), Some(body)) = (host, body.as_object_mut()) {
        body.insert("host".into(), host.clone());
    }
    request("eess-md", "judge", None, body)
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

fn over(entry: &str) -> Value {
    step(entry, json!([{ "corpus": "c0" }]))
}

#[test]
fn each_sentence_names_a_step_as_its_requests_host_writes_it() {
    let engine = Engine::new();
    // `sub/` is a folder, for a text stands in it.
    let texts = json!({ "root": "/md-words", "options": {}, "texts": { "a.md": TEXT, "sub/b.md": "# B\n" } });
    let c0 = said(
        &engine,
        &request("eess-md", "load", Some("/".as_ref()), texts),
    );
    assert_eq!(c0["ok"], true, "{c0}");
    let c0 = json!({ "ticket": c0["ticket"], "key": c0["key"] });
    let corpora = json!({ "c0": c0 });
    let field = json!({ "label": "Status", "forms": ["bold"] });
    let should = step("should", json!([]));
    // What is asked, its chain, and what each host reads of it.
    let cases = [
        (
            "rule",
            json!([over("links"), should, step("resolve", json!([]))]),
            [
                "pass its rule as `anchorRule`",
                "runs with resolveDirectories off",
            ],
            [
                "pass its rule as `anchor_rule`",
                "runs with resolve_directories off",
            ],
        ),
        (
            "rule",
            json!([over("taskItems"), should, step("notExist", json!([]))]),
            [
                "passed to taskItems() or honestyAtClose(): { '-': 'open' } if",
                "'done' only if",
            ],
            [
                r#"passed to task_items() or honesty_at_close(): {"-": "open"} if"#,
                r#""done" only if"#,
            ],
        ),
        (
            "rule",
            json!([
                over("links"),
                step("that", json!([])),
                step(
                    "satisfy",
                    json!([{ "chain": [step("inDocuments", json!([{ "chain": [
                    step("haveNameMatching", json!([{ "regex": "^zzz$", "flags": "" }]))] }]))] }])
                ),
                should,
                step("resolve", json!([]))
            ]),
            ["inDocuments(", "declare .expectEmpty() if"],
            ["in_documents(", "declare .expect_empty() if"],
        ),
        (
            "rule",
            json!([
                over("docs"),
                step("that", json!([])),
                step("haveNameMatching", json!(["x"])),
                should,
                step("haveTitle", json!([]))
            ]),
            ["`haveNameMatching()` without a pattern", ""],
            ["`have_name_matching()` without a pattern", ""],
        ),
        (
            "validate",
            json!([
                over("docs"),
                should,
                step(
                    "haveField",
                    json!([{ "label": "Status", "forms": ["bold"], "region": "footer" }])
                )
            ]),
            [
                "haveField: region must be 'header' or { section, depth? }, got",
                "",
            ],
            [
                r#"have_field: region must be "header" or {"section": …}"#,
                "",
            ],
        ),
        (
            "rule",
            json!([
                over("docs"),
                should,
                step(
                    "agreeWithFolder",
                    json!([{ "field": field, "groups": [], "direction": "both" }])
                )
            ]),
            ["agreeWithFolder: groups is empty", ""],
            ["agree_with_folder: groups is empty", ""],
        ),
        (
            "preset",
            json!([step(
                "honestyAtClose",
                json!([{ "corpus": "c0" }, { "states": ["Open"] }])
            )]),
            [
                "honestyAtClose was given `states` without `terminalStates`",
                "states: [",
            ],
            [
                "honesty_at_close was given `states` without `terminal_states`",
                "states=[",
            ],
        ),
    ];
    for (kind, chain, typescript, in_python) in &cases {
        for (host, expected) in [(None, typescript), (Some(python()), in_python)] {
            let told = said(&engine, &asked(kind, &corpora, chain, host.as_ref())).to_string();
            // As the answer's JSON writes the quotes of a sentence.
            for part in expected.map(|p| p.replace('"', "\\\"")) {
                assert!(told.contains(&part), "{host:?}: `{part}` is not in {told}");
            }
        }
    }
}

/// What is refused of a corpus's options is said so too, where no rule is there yet.
#[test]
fn a_corpus_is_refused_in_its_hosts_words() {
    let engine = Engine::new();
    let load = |host: Option<Value>| {
        // One root of two is dead: a corpus with no other is loaded, and each rule over it is red.
        let mut body = json!({ "root": "/md-words-2", "options": { "roots": ["*", "nowhere/**"] }, "texts": { "a.md": "# A\n" } });
        if let (Some(host), Some(body)) = (host, body.as_object_mut()) {
            body.insert("host".into(), host);
        }
        said(
            &engine,
            &request("eess-md", "load", Some("/".as_ref()), body),
        )
        .to_string()
    };
    assert!(load(None).contains("expectEmptyRoots"), "{}", load(None));
    let in_python = load(Some(python()));
    assert!(in_python.contains("expect_empty_roots"), "{in_python}");
    assert!(!in_python.contains("expectEmptyRoots"), "{in_python}");
}

/// A host the engine does not know is not taken for TypeScript: nothing is judged or read for it.
#[test]
fn a_host_that_is_none_is_refused_by_name() {
    let engine = Engine::new();
    let c0 = loaded(&engine, "/md-words-3", TEXT);
    let chain = json!([
        over("docs"),
        step("should", json!([])),
        step("haveTitle", json!([]))
    ]);
    let nobody = json!({ "language": "cobol" });
    let judged = said(
        &engine,
        &asked("rule", &json!({ "c0": c0 }), &chain, Some(&nobody)),
    );
    assert_eq!(judged["judged"], false, "{judged}");
    assert!(
        judged["reason"].as_str().unwrap().contains("cobol"),
        "{judged}"
    );
    let body = json!({ "root": "/t", "options": {}, "texts": { "a.md": "# A\n" }, "host": nobody });
    let read = said(
        &engine,
        &request("eess-md", "load", Some("/".as_ref()), body),
    );
    assert_eq!(read["ok"], false, "{read}");
    assert!(read.to_string().contains("cobol"), "{read}");
}
